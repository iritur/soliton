// SPDX-License-Identifier: Apache-2.0 OR MIT
//! The `CommandStream` seam: `record`, `validate`, `replay`, and damage regions
//! (`docs/plan/19-ui-library.md` §3.1, ADR-011).
//!
//! A stream is treated as untrusted input across process boundaries: callers
//! cannot replay a stream into a [`CommandBackend`] without first validating
//! limits, clip balance, rectangle arithmetic, premultiplied colours, and
//! glyph/image indices into a [`ValidatedStream`] token.

use core::fmt;

use crate::font::GlyphAtlas;
use crate::geometry::{PremulRgba8, RectI32, coalesce_damage_into, exact_union_area};
use crate::scratch::{AllocStats, GlyphRun, TrackedVec};

/// A single self-contained, `Copy` draw command carried across the renderer seam.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DrawCommand {
    /// Clears the active clip/damage region to `color`.
    Clear { color: PremulRgba8 },
    /// Intersects the active clip rectangle with `rect` and pushes it onto the clip stack.
    PushClip { rect: RectI32 },
    /// Pops the top clip rectangle from the clip stack.
    PopClip,
    /// Fills an axis-aligned rectangle with `color` (`SrcOver` if `color.a < 255`).
    FillRect { rect: RectI32, color: PremulRgba8 },
    /// Fills a rounded rectangle with corner radius `radius_px` (in physical pixels).
    FillRoundedRect {
        rect: RectI32,
        radius_px: u16,
        color: PremulRgba8,
    },
    /// Strokes the inner perimeter of `rect` with `width_px` border thickness.
    StrokeRect {
        rect: RectI32,
        width_px: u16,
        color: PremulRgba8,
    },
    /// Draws a shaped glyph run indexed into `FrameScratch::glyph_runs`.
    DrawGlyphRun { run_index: u32 },
    /// Blits a pre-decoded image handle into `dst_rect` with uniform opacity `alpha`.
    BlitImage {
        image_id: u16,
        dst_rect: RectI32,
        alpha: u8,
    },
}

/// Hard upper bound on nested user `PushClip` depth permitted across all back ends
/// (matches `SoftwareBackend`'s stack-allocated clip stack `MAX_STACK_CLIPS - 1`).
pub const MAX_CLIP_DEPTH: usize = 32;

/// Validation bounds enforced before any [`CommandStream`] can be replayed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidationLimits {
    pub canvas_width: u32,
    pub canvas_height: u32,
    pub max_commands: usize,
    pub max_damage_rects: usize,
    pub max_clip_depth: usize,
    pub glyph_run_count: usize,
    pub image_count: usize,
}

impl ValidationLimits {
    /// Hard maximum clip depth enforced regardless of caller configuration.
    pub const MAX_CLIP_DEPTH: usize = MAX_CLIP_DEPTH;

    /// Sensible default limits for a canvas with the given resource counts.
    #[must_use]
    pub const fn for_canvas(
        canvas_width: u32,
        canvas_height: u32,
        glyph_run_count: usize,
        image_count: usize,
    ) -> Self {
        Self {
            canvas_width,
            canvas_height,
            max_commands: 65_536,
            max_damage_rects: 64,
            max_clip_depth: MAX_CLIP_DEPTH,
            glyph_run_count,
            image_count,
        }
    }

    /// Effective clip-depth ceiling capped at [`MAX_CLIP_DEPTH`].
    #[inline]
    #[must_use]
    pub const fn effective_max_clip_depth(&self) -> usize {
        if self.max_clip_depth > MAX_CLIP_DEPTH {
            MAX_CLIP_DEPTH
        } else {
            self.max_clip_depth
        }
    }

    /// Returns a copy of these limits with `max_clip_depth` clamped to [`MAX_CLIP_DEPTH`].
    #[inline]
    #[must_use]
    pub const fn clamped(self) -> Self {
        Self {
            max_clip_depth: self.effective_max_clip_depth(),
            ..self
        }
    }
}

/// Reason a [`CommandStream`] failed validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationError {
    InvalidCanvasDimensions {
        width: u32,
        height: u32,
    },
    TooManyCommands {
        count: usize,
        max: usize,
    },
    TooManyDamageRects {
        count: usize,
        max: usize,
    },
    InvalidDamageRect {
        index: usize,
        rect: RectI32,
    },
    InvalidRect {
        command_index: usize,
        rect: RectI32,
    },
    InvalidPremulColor {
        command_index: usize,
        color: PremulRgba8,
    },
    ClipStackUnderflow {
        command_index: usize,
    },
    ClipStackOverflow {
        command_index: usize,
        max_depth: usize,
    },
    UnclosedClips {
        remaining: usize,
    },
    GlyphRunOutOfBounds {
        command_index: usize,
        run_index: u32,
        available: usize,
    },
    InvalidGlyphRunClip {
        command_index: usize,
        run_index: u32,
        clip: RectI32,
    },
    InvalidGlyphRunColor {
        command_index: usize,
        run_index: u32,
        color: PremulRgba8,
    },
    GlyphRunTextOutOfBounds {
        command_index: usize,
        run_index: u32,
        text_end: usize,
        available: usize,
    },
    GlyphRunAtlasMismatch {
        command_index: usize,
        run_index: u32,
        run_dims: (u16, u16),
        atlas_dims: (u16, u16),
    },
    GlyphAtlasUnwarmed {
        command_index: usize,
    },
    GlyphAtlasBufferTooShort {
        command_index: usize,
        required_bytes: usize,
        available_bytes: usize,
    },
    ImageOutOfBounds {
        command_index: usize,
        image_id: u16,
        available: usize,
    },
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidCanvasDimensions { width, height } => write!(
                f,
                "canvas dimensions {width}x{height} exceed i32::MAX bounds"
            ),
            Self::TooManyCommands { count, max } => {
                write!(f, "command stream has {count} commands (max {max})")
            }
            Self::TooManyDamageRects { count, max } => {
                write!(f, "command stream has {count} damage rects (max {max})")
            }
            Self::InvalidDamageRect { index, rect } => {
                write!(
                    f,
                    "damage rect #{index} is invalid or out of bounds: {rect:?}"
                )
            }
            Self::InvalidRect {
                command_index,
                rect,
            } => write!(f, "command #{command_index} has invalid rect {rect:?}"),
            Self::InvalidPremulColor {
                command_index,
                color,
            } => write!(
                f,
                "command #{command_index} has non-premultiplied color {color:?}"
            ),
            Self::ClipStackUnderflow { command_index } => {
                write!(f, "command #{command_index} underflowed clip stack")
            }
            Self::ClipStackOverflow {
                command_index,
                max_depth,
            } => write!(
                f,
                "command #{command_index} exceeded max clip depth {max_depth}"
            ),
            Self::UnclosedClips { remaining } => {
                write!(
                    f,
                    "command stream ended with {remaining} unclosed PushClip(s)"
                )
            }
            Self::GlyphRunOutOfBounds {
                command_index,
                run_index,
                available,
            } => write!(
                f,
                "command #{command_index} referenced glyph run {run_index} >= {available}"
            ),
            Self::InvalidGlyphRunClip {
                command_index,
                run_index,
                clip,
            } => write!(
                f,
                "command #{command_index} glyph run {run_index} has invalid clip {clip:?}"
            ),
            Self::InvalidGlyphRunColor {
                command_index,
                run_index,
                color,
            } => write!(
                f,
                "command #{command_index} glyph run {run_index} has non-premultiplied color {color:?}"
            ),
            Self::GlyphRunTextOutOfBounds {
                command_index,
                run_index,
                text_end,
                available,
            } => write!(
                f,
                "command #{command_index} glyph run {run_index} text range ends at {text_end} > {available}"
            ),
            Self::GlyphRunAtlasMismatch {
                command_index,
                run_index,
                run_dims,
                atlas_dims,
            } => write!(
                f,
                "command #{command_index} glyph run {run_index} dims {run_dims:?} != atlas dims {atlas_dims:?}"
            ),
            Self::GlyphAtlasUnwarmed { command_index } => write!(
                f,
                "command #{command_index} referenced glyph run with an unwarmed glyph atlas"
            ),
            Self::GlyphAtlasBufferTooShort {
                command_index,
                required_bytes,
                available_bytes,
            } => write!(
                f,
                "command #{command_index} glyph atlas buffer has {available_bytes} bytes (< required {required_bytes})"
            ),
            Self::ImageOutOfBounds {
                command_index,
                image_id,
                available,
            } => write!(
                f,
                "command #{command_index} referenced image id {image_id} >= {available}"
            ),
        }
    }
}

impl std::error::Error for ValidationError {}

/// Proof-carrying borrowed view of a validated command stream.
///
/// Can only be constructed by [`CommandStream::validate`], enforcing that every
/// back end replays only checked streams.
#[derive(Debug, Clone, Copy)]
pub struct ValidatedStream<'a> {
    commands: &'a [DrawCommand],
    damage: &'a [RectI32],
    content_hash: u64,
    limits: ValidationLimits,
}

impl<'a> ValidatedStream<'a> {
    /// Validated draw commands in paint order.
    #[inline]
    #[must_use]
    pub const fn commands(&self) -> &'a [DrawCommand] {
        self.commands
    }

    /// Validated damage rectangles for this frame.
    #[inline]
    #[must_use]
    pub const fn damage(&self) -> &'a [RectI32] {
        self.damage
    }

    /// Deterministic FNV-1a 64-bit content hash of the recorded command sequence.
    #[inline]
    #[must_use]
    pub const fn content_hash(&self) -> u64 {
        self.content_hash
    }

    /// Effective [`ValidationLimits`] under which this stream was validated,
    /// allowing back ends to verify compatibility before replay.
    #[inline]
    #[must_use]
    pub const fn limits(&self) -> ValidationLimits {
        self.limits
    }

    /// Test-only constructor used to exercise back-end defense-in-depth directly.
    #[cfg(test)]
    #[must_use]
    pub(crate) const fn from_raw_for_test(
        commands: &'a [DrawCommand],
        damage: &'a [RectI32],
        limits: ValidationLimits,
    ) -> Self {
        Self {
            commands,
            damage,
            content_hash: FNV_OFFSET_BASIS,
            limits,
        }
    }

    /// Exact covered damage pixel count across [`Self::damage`].
    #[must_use]
    pub fn damage_pixels(&self) -> u64 {
        exact_union_area(self.damage)
    }

    /// Validates every [`DrawCommand::DrawGlyphRun`] in this stream against the
    /// referenced [`GlyphRun`] records, `text_buffer`, and warmed [`GlyphAtlas`].
    pub fn validate_glyph_runs(
        &self,
        glyph_runs: &[GlyphRun],
        text_buffer: &[u8],
        atlas: &GlyphAtlas,
        atlas_pixels: &[u8],
    ) -> Result<(), ValidationError> {
        let mut atlas_checked = false;
        let atlas_dims = (atlas.glyph_w(), atlas.glyph_h());

        for (idx, &cmd) in self.commands.iter().enumerate() {
            let DrawCommand::DrawGlyphRun { run_index } = cmd else {
                continue;
            };
            if !atlas_checked {
                let Some(required_bytes) = atlas.required_bytes() else {
                    return Err(ValidationError::GlyphAtlasUnwarmed { command_index: idx });
                };
                if atlas_pixels.len() < required_bytes {
                    return Err(ValidationError::GlyphAtlasBufferTooShort {
                        command_index: idx,
                        required_bytes,
                        available_bytes: atlas_pixels.len(),
                    });
                }
                atlas_checked = true;
            }
            let Some(&run) = glyph_runs.get(run_index as usize) else {
                return Err(ValidationError::GlyphRunOutOfBounds {
                    command_index: idx,
                    run_index,
                    available: glyph_runs.len(),
                });
            };
            if !run.clip.is_valid() {
                return Err(ValidationError::InvalidGlyphRunClip {
                    command_index: idx,
                    run_index,
                    clip: run.clip,
                });
            }
            if !run.color.is_valid() {
                return Err(ValidationError::InvalidGlyphRunColor {
                    command_index: idx,
                    run_index,
                    color: run.color,
                });
            }
            let run_dims = (run.glyph_w, run.glyph_h);
            if run_dims != atlas_dims {
                return Err(ValidationError::GlyphRunAtlasMismatch {
                    command_index: idx,
                    run_index,
                    run_dims,
                    atlas_dims,
                });
            }
            let text_start = run.text_offset as usize;
            let text_end = text_start.checked_add(run.text_len as usize);
            match text_end {
                Some(end) if end <= text_buffer.len() => {}
                other => {
                    return Err(ValidationError::GlyphRunTextOutOfBounds {
                        command_index: idx,
                        run_index,
                        text_end: other.unwrap_or(usize::MAX),
                        available: text_buffer.len(),
                    });
                }
            }
        }
        Ok(())
    }

    /// Replays this validated stream into `backend`.
    #[inline]
    pub fn replay_into<B: CommandBackend>(&self, backend: &mut B) -> ReplayReport {
        backend.replay_validated(self)
    }
}

/// Execution telemetry returned by [`CommandBackend::replay_validated`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReplayReport {
    pub commands_executed: usize,
    pub commands_culled: usize,
    pub damage_rects_processed: usize,
}

/// Renderer back end capable of replaying a [`ValidatedStream`] without leaking
/// implementation details into callers (`docs/plan/19-ui-library.md` §3.1).
pub trait CommandBackend {
    /// Replays a validated stream onto the back end's active target.
    fn replay_validated(&mut self, stream: &ValidatedStream<'_>) -> ReplayReport;
}

/// The command-stream seam (`record`, `validate`, `replay`, damage rectangles).
pub trait CommandStream {
    type Error;

    /// Resets commands and damage while retaining allocated scratch capacity.
    fn clear(&mut self);

    /// Records a draw command without executing it.
    fn record(&mut self, cmd: DrawCommand);

    /// Adds a damage rectangle (clamped to `bounds` and coalesced with the 150% rule).
    fn add_damage(&mut self, rect: RectI32, bounds: RectI32);

    /// Replaces damage with the full canvas rectangle.
    fn set_full_damage(&mut self, bounds: RectI32);

    /// Recorded draw commands.
    fn commands(&self) -> &[DrawCommand];

    /// Coalesced damage rectangles.
    fn damage(&self) -> &[RectI32];

    /// Deterministic content hash of the recorded command stream.
    fn content_hash(&self) -> u64;

    /// Validates the recorded stream and damage list against `limits`.
    fn validate(&self, limits: &ValidationLimits) -> Result<ValidatedStream<'_>, Self::Error>;

    /// Validates and replays the stream through `backend`.
    fn replay<B: CommandBackend>(
        &self,
        limits: &ValidationLimits,
        backend: &mut B,
    ) -> Result<ReplayReport, Self::Error> {
        let validated = self.validate(limits)?;
        Ok(backend.replay_validated(&validated))
    }
}

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[inline]
const fn fnv_mix_u64(mut hash: u64, val: u64) -> u64 {
    let bytes = val.to_le_bytes();
    let mut i = 0;
    while i < 8 {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
        i += 1;
    }
    hash
}

#[inline]
const fn hash_rect(hash: u64, r: RectI32) -> u64 {
    let h = fnv_mix_u64(hash, ((r.x as u32 as u64) << 32) | (r.y as u32 as u64));
    fnv_mix_u64(
        h,
        ((r.width as u32 as u64) << 32) | (r.height as u32 as u64),
    )
}

#[inline]
const fn hash_color(hash: u64, c: PremulRgba8) -> u64 {
    let packed = (c.r as u64) | ((c.g as u64) << 8) | ((c.b as u64) << 16) | ((c.a as u64) << 24);
    fnv_mix_u64(hash, packed)
}

#[inline]
const fn hash_command(hash: u64, cmd: DrawCommand) -> u64 {
    match cmd {
        DrawCommand::Clear { color } => hash_color(fnv_mix_u64(hash, 1), color),
        DrawCommand::PushClip { rect } => hash_rect(fnv_mix_u64(hash, 2), rect),
        DrawCommand::PopClip => fnv_mix_u64(hash, 3),
        DrawCommand::FillRect { rect, color } => {
            hash_color(hash_rect(fnv_mix_u64(hash, 4), rect), color)
        }
        DrawCommand::FillRoundedRect {
            rect,
            radius_px,
            color,
        } => {
            let h = hash_rect(fnv_mix_u64(hash, 5), rect);
            hash_color(fnv_mix_u64(h, radius_px as u64), color)
        }
        DrawCommand::StrokeRect {
            rect,
            width_px,
            color,
        } => {
            let h = hash_rect(fnv_mix_u64(hash, 6), rect);
            hash_color(fnv_mix_u64(h, width_px as u64), color)
        }
        DrawCommand::DrawGlyphRun { run_index } => {
            fnv_mix_u64(fnv_mix_u64(hash, 7), run_index as u64)
        }
        DrawCommand::BlitImage {
            image_id,
            dst_rect,
            alpha,
        } => {
            let h = hash_rect(fnv_mix_u64(hash, 8), dst_rect);
            fnv_mix_u64(h, ((image_id as u64) << 8) | (alpha as u64))
        }
    }
}

/// Reusable, allocation-tracked [`CommandStream`] implementation.
#[derive(Debug, Clone)]
pub struct RetainedCommandStream {
    commands: TrackedVec<DrawCommand>,
    damage: TrackedVec<RectI32>,
    hash: u64,
}

impl Default for RetainedCommandStream {
    fn default() -> Self {
        Self::new()
    }
}

impl RetainedCommandStream {
    /// Creates an empty command stream.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            commands: TrackedVec::new(),
            damage: TrackedVec::new(),
            hash: FNV_OFFSET_BASIS,
        }
    }

    /// Creates a pre-allocated command stream with tracked initial capacities.
    #[must_use]
    pub fn with_capacity(commands_cap: usize, damage_cap: usize) -> Self {
        Self {
            commands: TrackedVec::with_capacity(commands_cap),
            damage: TrackedVec::with_capacity(damage_cap),
            hash: FNV_OFFSET_BASIS,
        }
    }

    /// Combined allocation statistics of the command buffer and damage list.
    #[inline]
    #[must_use]
    pub const fn stats(&self) -> AllocStats {
        self.commands.stats().add(self.damage.stats())
    }

    /// Returns `(cmd_cap_elems, cmd_cap_bytes, damage_cap_elems, damage_cap_bytes)`.
    #[inline]
    #[must_use]
    pub fn capacities(&self) -> (usize, u64, usize, u64) {
        (
            self.commands.capacity(),
            self.commands.capacity_bytes(),
            self.damage.capacity(),
            self.damage.capacity_bytes(),
        )
    }

    /// Current recorded command count.
    #[inline]
    #[must_use]
    pub fn commands_len(&self) -> usize {
        self.commands.len()
    }

    /// Reserves additional capacity on the command vector.
    pub fn reserve_commands(&mut self, additional: usize) {
        self.commands.reserve(additional);
    }

    /// Clears commands and damage while keeping capacity.
    #[inline]
    pub fn clear_keep_cap(&mut self) {
        self.clear();
    }

    /// Clears only damage rectangles while retaining recorded draw commands.
    #[inline]
    pub fn clear_damage(&mut self) {
        self.damage.clear();
    }

    /// Pushes a raw command and updates the rolling content hash.
    #[inline]
    pub fn push_raw(&mut self, cmd: DrawCommand) {
        self.record(cmd);
    }
}

impl CommandStream for RetainedCommandStream {
    type Error = ValidationError;

    #[inline]
    fn clear(&mut self) {
        self.commands.clear();
        self.damage.clear();
        self.hash = FNV_OFFSET_BASIS;
    }

    #[inline]
    fn record(&mut self, cmd: DrawCommand) {
        self.hash = hash_command(self.hash, cmd);
        self.commands.push(cmd);
    }

    #[inline]
    fn add_damage(&mut self, rect: RectI32, bounds: RectI32) {
        coalesce_damage_into(&mut self.damage, rect, bounds);
    }

    #[inline]
    fn set_full_damage(&mut self, bounds: RectI32) {
        self.damage.clear();
        if !bounds.is_empty() && bounds.is_valid() {
            self.damage.push(bounds);
        }
    }

    #[inline]
    fn commands(&self) -> &[DrawCommand] {
        self.commands.as_slice()
    }

    #[inline]
    fn damage(&self) -> &[RectI32] {
        self.damage.as_slice()
    }

    #[inline]
    fn content_hash(&self) -> u64 {
        self.hash
    }

    fn validate(&self, limits: &ValidationLimits) -> Result<ValidatedStream<'_>, Self::Error> {
        let effective_limits = limits.clamped();
        let cmds = self.commands.as_slice();
        let dmg = self.damage.as_slice();
        if cmds.len() > effective_limits.max_commands {
            return Err(ValidationError::TooManyCommands {
                count: cmds.len(),
                max: effective_limits.max_commands,
            });
        }
        if dmg.len() > effective_limits.max_damage_rects {
            return Err(ValidationError::TooManyDamageRects {
                count: dmg.len(),
                max: effective_limits.max_damage_rects,
            });
        }

        let Some(canvas) = RectI32::try_from_size(
            effective_limits.canvas_width,
            effective_limits.canvas_height,
        ) else {
            return Err(ValidationError::InvalidCanvasDimensions {
                width: effective_limits.canvas_width,
                height: effective_limits.canvas_height,
            });
        };
        for (idx, &rect) in dmg.iter().enumerate() {
            if !rect.is_valid() || !canvas.contains_rect(rect) {
                return Err(ValidationError::InvalidDamageRect { index: idx, rect });
            }
        }

        let mut clip_depth = 0usize;
        for (idx, &cmd) in cmds.iter().enumerate() {
            match cmd {
                DrawCommand::Clear { color } => {
                    if !color.is_valid() {
                        return Err(ValidationError::InvalidPremulColor {
                            command_index: idx,
                            color,
                        });
                    }
                }
                DrawCommand::PushClip { rect } => {
                    if !rect.is_valid() {
                        return Err(ValidationError::InvalidRect {
                            command_index: idx,
                            rect,
                        });
                    }
                    clip_depth += 1;
                    if clip_depth > effective_limits.max_clip_depth {
                        return Err(ValidationError::ClipStackOverflow {
                            command_index: idx,
                            max_depth: effective_limits.max_clip_depth,
                        });
                    }
                }
                DrawCommand::PopClip => {
                    if clip_depth == 0 {
                        return Err(ValidationError::ClipStackUnderflow { command_index: idx });
                    }
                    clip_depth -= 1;
                }
                DrawCommand::FillRect { rect, color }
                | DrawCommand::FillRoundedRect { rect, color, .. }
                | DrawCommand::StrokeRect { rect, color, .. } => {
                    if !rect.is_valid() {
                        return Err(ValidationError::InvalidRect {
                            command_index: idx,
                            rect,
                        });
                    }
                    if !color.is_valid() {
                        return Err(ValidationError::InvalidPremulColor {
                            command_index: idx,
                            color,
                        });
                    }
                }
                DrawCommand::DrawGlyphRun { run_index } => {
                    if (run_index as usize) >= limits.glyph_run_count {
                        return Err(ValidationError::GlyphRunOutOfBounds {
                            command_index: idx,
                            run_index,
                            available: limits.glyph_run_count,
                        });
                    }
                }
                DrawCommand::BlitImage {
                    image_id, dst_rect, ..
                } => {
                    if !dst_rect.is_valid() {
                        return Err(ValidationError::InvalidRect {
                            command_index: idx,
                            rect: dst_rect,
                        });
                    }
                    if (image_id as usize) >= limits.image_count {
                        return Err(ValidationError::ImageOutOfBounds {
                            command_index: idx,
                            image_id,
                            available: limits.image_count,
                        });
                    }
                }
            }
        }

        if clip_depth != 0 {
            return Err(ValidationError::UnclosedClips {
                remaining: clip_depth,
            });
        }

        Ok(ValidatedStream {
            commands: cmds,
            damage: dmg,
            content_hash: self.hash,
            limits: effective_limits,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct CountingBackend {
        seen_cmds: usize,
        seen_damage: usize,
    }

    impl CommandBackend for CountingBackend {
        fn replay_validated(&mut self, stream: &ValidatedStream<'_>) -> ReplayReport {
            self.seen_cmds = stream.commands().len();
            self.seen_damage = stream.damage().len();
            ReplayReport {
                commands_executed: stream.commands().len(),
                commands_culled: 0,
                damage_rects_processed: stream.damage().len(),
            }
        }
    }

    #[test]
    fn valid_stream_validates_hashes_and_replays() {
        let mut s = RetainedCommandStream::with_capacity(16, 4);
        let bounds = RectI32::from_size(320, 240);
        s.set_full_damage(bounds);
        s.record(DrawCommand::Clear {
            color: PremulRgba8::opaque(16, 20, 28),
        });
        s.record(DrawCommand::PushClip {
            rect: RectI32::new(10, 10, 100, 100),
        });
        s.record(DrawCommand::FillRect {
            rect: RectI32::new(20, 20, 40, 40),
            color: PremulRgba8::from_straight(200, 120, 40, 180),
        });
        s.record(DrawCommand::PopClip);

        let limits = ValidationLimits::for_canvas(320, 240, 0, 0);
        let mut backend = CountingBackend {
            seen_cmds: 0,
            seen_damage: 0,
        };
        let report = s.replay(&limits, &mut backend).expect("valid stream");
        assert_eq!(report.commands_executed, 4);
        assert_eq!(backend.seen_cmds, 4);
        assert_eq!(backend.seen_damage, 1);
        assert_ne!(s.content_hash(), FNV_OFFSET_BASIS);
    }

    #[test]
    fn validation_rejects_untrusted_malformed_streams() {
        let limits = ValidationLimits::for_canvas(100, 100, 2, 1);

        // 1. Clip underflow
        let mut s = RetainedCommandStream::new();
        s.record(DrawCommand::PopClip);
        assert_eq!(
            s.validate(&limits).unwrap_err(),
            ValidationError::ClipStackUnderflow { command_index: 0 }
        );

        // 2. Unclosed clip
        s.clear();
        s.record(DrawCommand::PushClip {
            rect: RectI32::new(0, 0, 50, 50),
        });
        assert_eq!(
            s.validate(&limits).unwrap_err(),
            ValidationError::UnclosedClips { remaining: 1 }
        );

        // 3. Invalid non-premultiplied colour (r > a)
        s.clear();
        s.record(DrawCommand::FillRect {
            rect: RectI32::new(0, 0, 10, 10),
            color: PremulRgba8 {
                r: 200,
                g: 0,
                b: 0,
                a: 100,
            },
        });
        assert!(matches!(
            s.validate(&limits).unwrap_err(),
            ValidationError::InvalidPremulColor {
                command_index: 0,
                ..
            }
        ));

        // 4. Out-of-bounds glyph run index
        s.clear();
        s.record(DrawCommand::DrawGlyphRun { run_index: 2 });
        assert_eq!(
            s.validate(&limits).unwrap_err(),
            ValidationError::GlyphRunOutOfBounds {
                command_index: 0,
                run_index: 2,
                available: 2,
            }
        );

        // 5. Out-of-bounds image handle
        s.clear();
        s.record(DrawCommand::BlitImage {
            image_id: 1,
            dst_rect: RectI32::new(0, 0, 10, 10),
            alpha: 255,
        });
        assert_eq!(
            s.validate(&limits).unwrap_err(),
            ValidationError::ImageOutOfBounds {
                command_index: 0,
                image_id: 1,
                available: 1,
            }
        );

        // 6. Overflowing rect arithmetic
        s.clear();
        s.record(DrawCommand::FillRect {
            rect: RectI32::new(i32::MAX - 5, 0, 10, 10),
            color: PremulRgba8::opaque(1, 2, 3),
        });
        assert!(matches!(
            s.validate(&limits).unwrap_err(),
            ValidationError::InvalidRect {
                command_index: 0,
                ..
            }
        ));

        // 7. Canvas dimensions exceeding i32::MAX
        s.clear();
        let bad_canvas_limits = ValidationLimits::for_canvas(u32::MAX, 100, 0, 0);
        assert_eq!(
            s.validate(&bad_canvas_limits).unwrap_err(),
            ValidationError::InvalidCanvasDimensions {
                width: u32::MAX,
                height: 100,
            }
        );
    }

    #[test]
    fn validate_glyph_runs_rejects_unwarmed_short_and_mismatched_runs() {
        use crate::font::shape_line_run;
        use crate::geometry::ScaleFactor;

        let mut s = RetainedCommandStream::new();
        s.set_full_damage(RectI32::from_size(64, 64));
        s.record(DrawCommand::DrawGlyphRun { run_index: 0 });
        let limits = ValidationLimits::for_canvas(64, 64, 1, 0);
        let validated = s.validate(&limits).expect("stream syntax valid");

        let text = b"hello";
        let good_run = shape_line_run(
            RectI32::new(0, 0, 64, 16),
            PremulRgba8::opaque(255, 255, 255),
            ScaleFactor::One,
            0,
            text.len() as u16,
        );

        // 1. Unwarmed atlas
        let mut atlas = GlyphAtlas::new();
        assert_eq!(
            validated
                .validate_glyph_runs(&[good_run], text, &atlas, &[])
                .unwrap_err(),
            ValidationError::GlyphAtlasUnwarmed { command_index: 0 }
        );

        // 2. Warmed atlas with truncated pixel buffer
        let mut atlas_pixels = TrackedVec::new();
        atlas.ensure_warmed(ScaleFactor::One, &mut atlas_pixels);
        assert!(matches!(
            validated
                .validate_glyph_runs(&[good_run], text, &atlas, &atlas_pixels.as_slice()[..32])
                .unwrap_err(),
            ValidationError::GlyphAtlasBufferTooShort {
                command_index: 0,
                ..
            }
        ));

        // 3. Mismatched glyph_w/glyph_h
        let mut bad_dims = good_run;
        bad_dims.glyph_w = 16;
        bad_dims.glyph_h = 16;
        assert_eq!(
            validated
                .validate_glyph_runs(&[bad_dims], text, &atlas, atlas_pixels.as_slice())
                .unwrap_err(),
            ValidationError::GlyphRunAtlasMismatch {
                command_index: 0,
                run_index: 0,
                run_dims: (16, 16),
                atlas_dims: (8, 8),
            }
        );

        // 4. Invalid clip rect
        let mut bad_clip = good_run;
        bad_clip.clip = RectI32::new(i32::MAX - 2, 0, 10, 10);
        assert!(matches!(
            validated
                .validate_glyph_runs(&[bad_clip], text, &atlas, atlas_pixels.as_slice())
                .unwrap_err(),
            ValidationError::InvalidGlyphRunClip {
                command_index: 0,
                run_index: 0,
                ..
            }
        ));

        // 5. Invalid non-premultiplied color
        let mut bad_color = good_run;
        bad_color.color = PremulRgba8 {
            r: 200,
            g: 0,
            b: 0,
            a: 100,
        };
        assert!(matches!(
            validated
                .validate_glyph_runs(&[bad_color], text, &atlas, atlas_pixels.as_slice())
                .unwrap_err(),
            ValidationError::InvalidGlyphRunColor {
                command_index: 0,
                run_index: 0,
                ..
            }
        ));

        // 6. Out-of-bounds text range
        let mut bad_text = good_run;
        bad_text.text_offset = 3;
        bad_text.text_len = 5;
        assert_eq!(
            validated
                .validate_glyph_runs(&[bad_text], text, &atlas, atlas_pixels.as_slice())
                .unwrap_err(),
            ValidationError::GlyphRunTextOutOfBounds {
                command_index: 0,
                run_index: 0,
                text_end: 8,
                available: 5,
            }
        );

        // Valid run passes.
        assert!(
            validated
                .validate_glyph_runs(&[good_run], text, &atlas, atlas_pixels.as_slice())
                .is_ok()
        );
    }

    #[test]
    fn validation_enforces_hard_max_clip_depth_cap_and_records_limits() {
        let mut limits = ValidationLimits::for_canvas(64, 64, 0, 0);
        limits.max_clip_depth = MAX_CLIP_DEPTH + 16;

        // 32 nested clips succeed and record the hard-capped max_clip_depth.
        let mut s = RetainedCommandStream::new();
        s.set_full_damage(RectI32::from_size(64, 64));
        for _ in 0..MAX_CLIP_DEPTH {
            s.record(DrawCommand::PushClip {
                rect: RectI32::new(0, 0, 32, 32),
            });
        }
        for _ in 0..MAX_CLIP_DEPTH {
            s.record(DrawCommand::PopClip);
        }
        let validated = s.validate(&limits).expect("depth == MAX_CLIP_DEPTH valid");
        assert_eq!(validated.limits().max_clip_depth, MAX_CLIP_DEPTH);

        // 33 nested clips (with an empty inner clip) must fail even when limits.max_clip_depth > 32.
        s.clear();
        s.set_full_damage(RectI32::from_size(64, 64));
        for i in 0..=MAX_CLIP_DEPTH {
            let rect = if i == MAX_CLIP_DEPTH - 1 {
                RectI32::EMPTY
            } else {
                RectI32::new(0, 0, 32, 32)
            };
            s.record(DrawCommand::PushClip { rect });
        }
        for _ in 0..=MAX_CLIP_DEPTH {
            s.record(DrawCommand::PopClip);
        }
        assert_eq!(
            s.validate(&limits).unwrap_err(),
            ValidationError::ClipStackOverflow {
                command_index: MAX_CLIP_DEPTH,
                max_depth: MAX_CLIP_DEPTH,
            }
        );
    }
}
