// SPDX-License-Identifier: Apache-2.0 OR MIT
//! 100%-safe tracked scratch/buffer-pool allocation counter and capacity-stability
//! checks across all frame-owned collections (`R-UI-2`, `docs/plan/19-ui-library.md` §9).
//!
//! Because `sol-render` inherits `unsafe_code = "forbid"` from the workspace
//! (`Cargo.toml:68`, ADR-001), an `unsafe impl GlobalAlloc` cannot live in `ui/render/`.
//! Instead, every frame-owned collection lives inside [`FrameScratch`] as a
//! [`TrackedVec`] that records every initial allocation (`allocs`), capacity growth
//! (`reallocs`), and grown byte count (`bytes_grown`), paired with a zero-allocation
//! [`CapacitySnapshot`] audit before and after each frame.
//!
//! Honest scope boundary (declared M0 gap #2, ADR-020): this counter deterministically
//! catches every tracked scratch/buffer-pool allocation and capacity growth, but does
//! NOT intercept untracked transient `Vec::new()`/`Box`/`String` allocations outside
//! `FrameScratch`. Process-wide enforcement uses RTSan (`-Zsanitizer=realtime`) or
//! Valgrind DHAT (`docs/plan/22-dev-workflow.md:48,99`).

use core::fmt;
use core::mem::size_of;
use core::ops::{Index, IndexMut};

use crate::command::{DrawCommand, RetainedCommandStream};
use crate::geometry::{PremulRgba8, RectI32, ScaleFactor};

/// Counts of tracked scratch/buffer-pool heap allocations and capacity growths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AllocStats {
    /// Initial backing-buffer allocations (`old_cap == 0 -> new_cap > 0`).
    pub allocs: u64,
    /// Backing-buffer reallocations/growths (`old_cap > 0 -> new_cap > old_cap`).
    pub reallocs: u64,
    /// Total bytes by which tracked buffer capacities grew.
    pub bytes_grown: u64,
}

impl AllocStats {
    /// Zero allocations and zero bytes grown.
    pub const ZERO: Self = Self {
        allocs: 0,
        reallocs: 0,
        bytes_grown: 0,
    };

    /// Combined number of allocation and reallocation events.
    #[inline]
    #[must_use]
    pub const fn total_events(self) -> u64 {
        self.allocs.saturating_add(self.reallocs)
    }

    /// Returns `true` iff no allocations, reallocations, or byte growths occurred.
    #[inline]
    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.allocs == 0 && self.reallocs == 0 && self.bytes_grown == 0
    }

    /// Computes `self - earlier` (delta between two cumulative snapshots).
    #[inline]
    #[must_use]
    pub const fn delta_since(self, earlier: Self) -> Self {
        Self {
            allocs: self.allocs.saturating_sub(earlier.allocs),
            reallocs: self.reallocs.saturating_sub(earlier.reallocs),
            bytes_grown: self.bytes_grown.saturating_sub(earlier.bytes_grown),
        }
    }

    /// Adds two allocation counts.
    #[inline]
    #[must_use]
    pub const fn add(self, other: Self) -> Self {
        Self {
            allocs: self.allocs.saturating_add(other.allocs),
            reallocs: self.reallocs.saturating_add(other.reallocs),
            bytes_grown: self.bytes_grown.saturating_add(other.bytes_grown),
        }
    }
}

impl fmt::Display for AllocStats {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "allocs={} reallocs={} bytes_grown={}",
            self.allocs, self.reallocs, self.bytes_grown
        )
    }
}

/// Reusable `Vec<T>` wrapper that tracks every initial allocation and capacity growth
/// using 100% safe Rust.
#[derive(Debug, Clone)]
pub struct TrackedVec<T> {
    inner: Vec<T>,
    stats: AllocStats,
}

impl<T> Default for TrackedVec<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> TrackedVec<T> {
    /// Creates an empty tracked vector with zero capacity and zero recorded allocations.
    #[inline]
    #[must_use]
    pub const fn new() -> Self {
        Self {
            inner: Vec::new(),
            stats: AllocStats::ZERO,
        }
    }

    /// Creates a tracked vector with at least `capacity` slots, recording the initial allocation.
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        let inner = Vec::with_capacity(capacity);
        let mut this = Self {
            inner,
            stats: AllocStats::ZERO,
        };
        let actual_cap = this.inner.capacity();
        if actual_cap > 0 {
            this.record_growth(0, actual_cap);
        }
        this
    }

    #[inline]
    fn record_growth(&mut self, old_cap: usize, new_cap: usize) {
        if new_cap <= old_cap || size_of::<T>() == 0 {
            return;
        }
        if old_cap == 0 {
            self.stats.allocs = self.stats.allocs.saturating_add(1);
        } else {
            self.stats.reallocs = self.stats.reallocs.saturating_add(1);
        }
        let delta_bytes = ((new_cap - old_cap) as u64).saturating_mul(size_of::<T>() as u64);
        self.stats.bytes_grown = self.stats.bytes_grown.saturating_add(delta_bytes);
    }

    /// Cumulative allocation statistics for this collection.
    #[inline]
    #[must_use]
    pub const fn stats(&self) -> AllocStats {
        self.stats
    }

    /// Current element count.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Returns `true` if `len() == 0`.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Current allocated capacity in elements.
    #[inline]
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.inner.capacity()
    }

    /// Current allocated capacity in bytes.
    #[inline]
    #[must_use]
    pub fn capacity_bytes(&self) -> u64 {
        (self.inner.capacity() as u64).saturating_mul(size_of::<T>() as u64)
    }

    /// Clears all elements while retaining allocated capacity (zero allocations).
    #[inline]
    pub fn clear(&mut self) {
        self.inner.clear();
    }

    /// Truncates the vector to `len` elements without shrinking capacity.
    #[inline]
    pub fn truncate(&mut self, len: usize) {
        self.inner.truncate(len);
    }

    /// Reserves capacity for at least `additional` more elements, tracking any growth.
    pub fn reserve(&mut self, additional: usize) {
        let old_cap = self.inner.capacity();
        self.inner.reserve(additional);
        let new_cap = self.inner.capacity();
        if new_cap > old_cap {
            self.record_growth(old_cap, new_cap);
        }
    }

    /// Pushes `value`, recording any resulting allocation or reallocation.
    #[inline]
    pub fn push(&mut self, value: T) {
        let old_cap = self.inner.capacity();
        self.inner.push(value);
        let new_cap = self.inner.capacity();
        if new_cap > old_cap {
            self.record_growth(old_cap, new_cap);
        }
    }

    /// Pops the last element without changing capacity.
    #[inline]
    pub fn pop(&mut self) -> Option<T> {
        self.inner.pop()
    }

    /// Removes and returns the element at `index`, replacing it with the last element.
    #[inline]
    pub fn swap_remove(&mut self, index: usize) -> T {
        self.inner.swap_remove(index)
    }

    /// Appends every element of `slice`, tracking any backing growth.
    pub fn extend_from_slice(&mut self, slice: &[T])
    where
        T: Copy,
    {
        let old_cap = self.inner.capacity();
        self.inner.extend_from_slice(slice);
        let new_cap = self.inner.capacity();
        if new_cap > old_cap {
            self.record_growth(old_cap, new_cap);
        }
    }

    /// Resizes the vector to `new_len`, filling new slots with `value` and tracking any growth.
    pub fn resize(&mut self, new_len: usize, value: T)
    where
        T: Clone,
    {
        let old_cap = self.inner.capacity();
        self.inner.resize(new_len, value);
        let new_cap = self.inner.capacity();
        if new_cap > old_cap {
            self.record_growth(old_cap, new_cap);
        }
    }

    /// Immutable slice view of the elements.
    #[inline]
    #[must_use]
    pub fn as_slice(&self) -> &[T] {
        self.inner.as_slice()
    }

    /// Mutable slice view of the elements (cannot change capacity).
    #[inline]
    #[must_use]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        self.inner.as_mut_slice()
    }
}

impl<T> Index<usize> for TrackedVec<T> {
    type Output = T;

    #[inline]
    fn index(&self, index: usize) -> &Self::Output {
        &self.inner[index]
    }
}

impl<T> IndexMut<usize> for TrackedVec<T> {
    #[inline]
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.inner[index]
    }
}

/// Visual role of a retained layout node inside a desktop scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutRole {
    /// Solid background or panel rectangle.
    Panel,
    /// Rounded window/card container with optional border.
    RoundedCard,
    /// Single-line text label or code line.
    TextLine,
    /// Thumbnail/image slot referencing an `ImageStore` entry.
    ImageSlot,
    /// Accent badge, scrollbar thumb, or blinking caret.
    Badge,
}

/// Retained layout node owned by [`FrameScratch::layout_nodes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutNode {
    pub id: u32,
    pub role: LayoutRole,
    pub logical: RectI32,
    pub physical: RectI32,
    pub prev_physical: RectI32,
    pub color: PremulRgba8,
    pub border_color: PremulRgba8,
    pub radius_px: u16,
    pub border_px: u16,
    pub image_id: u16,
    pub text_offset: u32,
    pub text_len: u16,
    pub dirty: bool,
}

/// Shaped glyph run referencing UTF-8/ASCII bytes inside [`FrameScratch::text_buffer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlyphRun {
    pub origin_x: i32,
    pub origin_y: i32,
    pub clip: RectI32,
    pub color: PremulRgba8,
    pub scale: ScaleFactor,
    pub text_offset: u32,
    pub text_len: u16,
    pub advance_x: u16,
    pub glyph_w: u16,
    pub glyph_h: u16,
}

/// Capacity snapshot for one named tracked collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollectionCapacity {
    pub name: &'static str,
    pub capacity_elems: usize,
    pub capacity_bytes: u64,
}

/// Number of frame-owned collections audited by [`CapacitySnapshot`].
pub const TRACKED_COLLECTION_COUNT: usize = 10;

/// Stack-allocated snapshot of every frame-owned collection's capacity in [`FrameScratch`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapacitySnapshot {
    pub entries: [CollectionCapacity; TRACKED_COLLECTION_COUNT],
}

impl CapacitySnapshot {
    /// Returns the first collection whose capacity grew between `self` and `after`.
    #[must_use]
    pub fn first_growth(&self, after: &Self) -> Option<(&'static str, usize, usize)> {
        for (before, now) in self.entries.iter().zip(after.entries.iter()) {
            if now.capacity_elems > before.capacity_elems {
                return Some((before.name, before.capacity_elems, now.capacity_elems));
            }
        }
        None
    }

    /// Returns `true` iff every tracked collection kept its exact capacity.
    #[must_use]
    pub fn is_stable_with(&self, after: &Self) -> bool {
        self.entries
            .iter()
            .zip(after.entries.iter())
            .all(|(a, b)| a.capacity_elems == b.capacity_elems)
    }

    /// Total capacity in bytes summed across all tracked collections.
    #[must_use]
    pub fn total_bytes(&self) -> u64 {
        self.entries
            .iter()
            .fold(0u64, |acc, e| acc.saturating_add(e.capacity_bytes))
    }
}

/// Error returned when a steady-state frame triggers any tracked allocation or capacity growth.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteadyStateAllocError {
    pub delta: AllocStats,
    pub grown_collection: Option<(&'static str, usize, usize)>,
}

impl fmt::Display for SteadyStateAllocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "steady-state frame violated zero-alloc gate ({})",
            self.delta
        )?;
        if let Some((name, before, after)) = self.grown_collection {
            write!(f, "; collection `{name}` grew capacity {before} -> {after}")?;
        }
        Ok(())
    }
}

impl std::error::Error for SteadyStateAllocError {}

/// Complete set of reusable, allocation-tracked frame buffers and collections.
///
/// Pre-warmed on frame 0 and reused via `.clear()` (preserving capacity) across
/// steady-state frames so [`FrameScratch::verify_steady_state`] guarantees zero
/// tracked allocations and exact capacity stability (`R-UI-2`).
#[derive(Debug)]
pub struct FrameScratch {
    pub layout_nodes: TrackedVec<LayoutNode>,
    pub text_buffer: TrackedVec<u8>,
    pub glyph_runs: TrackedVec<GlyphRun>,
    pub glyph_atlas_pixels: TrackedVec<u8>,
    pub command_stream: RetainedCommandStream,
    pub compositor_damage: TrackedVec<RectI32>,
    pub scene_rgba8: TrackedVec<u8>,
    pub composite_rgba8: TrackedVec<u8>,
    pub scanout_bgrx8: TrackedVec<u8>,
}

impl FrameScratch {
    /// Creates an empty scratch pool (allocations will be recorded as buffers warm up).
    #[must_use]
    pub fn new() -> Self {
        Self {
            layout_nodes: TrackedVec::new(),
            text_buffer: TrackedVec::new(),
            glyph_runs: TrackedVec::new(),
            glyph_atlas_pixels: TrackedVec::new(),
            command_stream: RetainedCommandStream::new(),
            compositor_damage: TrackedVec::new(),
            scene_rgba8: TrackedVec::new(),
            composite_rgba8: TrackedVec::new(),
            scanout_bgrx8: TrackedVec::new(),
        }
    }

    /// Pre-allocates framebuffers for `width x height` and initial collection capacities.
    ///
    /// All warm-up allocations are recorded in [`Self::stats`], so measuring deltas
    /// on subsequent steady-state frames isolates per-frame allocation regressions.
    #[must_use]
    pub fn with_canvas(width: u32, height: u32) -> Self {
        let fb_bytes = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);
        let mut scene_rgba8 = TrackedVec::with_capacity(fb_bytes);
        scene_rgba8.resize(fb_bytes, 0);
        let mut composite_rgba8 = TrackedVec::with_capacity(fb_bytes);
        composite_rgba8.resize(fb_bytes, 0);
        let mut scanout_bgrx8 = TrackedVec::with_capacity(fb_bytes);
        scanout_bgrx8.resize(fb_bytes, 0);

        Self {
            layout_nodes: TrackedVec::with_capacity(512),
            text_buffer: TrackedVec::with_capacity(16 * 1024),
            glyph_runs: TrackedVec::with_capacity(256),
            glyph_atlas_pixels: TrackedVec::with_capacity(32 * 1024),
            command_stream: RetainedCommandStream::with_capacity(1024, 32),
            compositor_damage: TrackedVec::with_capacity(32),
            scene_rgba8,
            composite_rgba8,
            scanout_bgrx8,
        }
    }

    /// Ensures the three pixel buffers match `width x height` (allocating only if undersized).
    pub fn ensure_canvas(&mut self, width: u32, height: u32) {
        let fb_bytes = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);
        if self.scene_rgba8.len() != fb_bytes {
            self.scene_rgba8.resize(fb_bytes, 0);
        }
        if self.composite_rgba8.len() != fb_bytes {
            self.composite_rgba8.resize(fb_bytes, 0);
        }
        if self.scanout_bgrx8.len() != fb_bytes {
            self.scanout_bgrx8.resize(fb_bytes, 0);
        }
    }

    /// Appends UTF-8/ASCII bytes to [`Self::text_buffer`] and returns `(offset, len)`.
    pub fn append_text(&mut self, bytes: &[u8]) -> (u32, u16) {
        let offset = self.text_buffer.len() as u32;
        let len = bytes.len().min(u16::MAX as usize);
        self.text_buffer.extend_from_slice(&bytes[..len]);
        (offset, len as u16)
    }

    /// Formats a `u64` in decimal into [`Self::text_buffer`] with zero temporary heap allocation.
    pub fn append_u64(&mut self, mut value: u64) {
        let mut buf = [0u8; 20];
        let mut pos = buf.len();
        if value == 0 {
            pos -= 1;
            buf[pos] = b'0';
        } else {
            while value > 0 {
                pos -= 1;
                buf[pos] = b'0' + (value % 10) as u8;
                value /= 10;
            }
        }
        self.text_buffer.extend_from_slice(&buf[pos..]);
    }

    /// Formats a `u64` zero-padded to `digits` ASCII characters into [`Self::text_buffer`].
    pub fn append_u64_padded(&mut self, mut value: u64, digits: usize) {
        let digits = digits.min(20);
        let mut buf = [b'0'; 20];
        let mut pos = digits;
        while pos > 0 {
            pos -= 1;
            buf[pos] = b'0' + (value % 10) as u8;
            value /= 10;
        }
        self.text_buffer.extend_from_slice(&buf[..digits]);
    }

    /// Sum of cumulative [`AllocStats`] across every tracked collection in this scratch pool.
    #[must_use]
    pub fn stats(&self) -> AllocStats {
        let stream_stats = self.command_stream.stats();
        self.layout_nodes
            .stats()
            .add(self.text_buffer.stats())
            .add(self.glyph_runs.stats())
            .add(self.glyph_atlas_pixels.stats())
            .add(stream_stats)
            .add(self.compositor_damage.stats())
            .add(self.scene_rgba8.stats())
            .add(self.composite_rgba8.stats())
            .add(self.scanout_bgrx8.stats())
    }

    /// Takes a zero-allocation capacity snapshot of all 10 frame-owned collections.
    #[must_use]
    pub fn capacity_snapshot(&self) -> CapacitySnapshot {
        let (cmd_cap, cmd_bytes, dmg_cap, dmg_bytes) = self.command_stream.capacities();
        CapacitySnapshot {
            entries: [
                CollectionCapacity {
                    name: "layout_nodes",
                    capacity_elems: self.layout_nodes.capacity(),
                    capacity_bytes: self.layout_nodes.capacity_bytes(),
                },
                CollectionCapacity {
                    name: "text_buffer",
                    capacity_elems: self.text_buffer.capacity(),
                    capacity_bytes: self.text_buffer.capacity_bytes(),
                },
                CollectionCapacity {
                    name: "glyph_runs",
                    capacity_elems: self.glyph_runs.capacity(),
                    capacity_bytes: self.glyph_runs.capacity_bytes(),
                },
                CollectionCapacity {
                    name: "glyph_atlas_pixels",
                    capacity_elems: self.glyph_atlas_pixels.capacity(),
                    capacity_bytes: self.glyph_atlas_pixels.capacity_bytes(),
                },
                CollectionCapacity {
                    name: "command_stream.commands",
                    capacity_elems: cmd_cap,
                    capacity_bytes: cmd_bytes,
                },
                CollectionCapacity {
                    name: "command_stream.damage",
                    capacity_elems: dmg_cap,
                    capacity_bytes: dmg_bytes,
                },
                CollectionCapacity {
                    name: "compositor_damage",
                    capacity_elems: self.compositor_damage.capacity(),
                    capacity_bytes: self.compositor_damage.capacity_bytes(),
                },
                CollectionCapacity {
                    name: "scene_rgba8",
                    capacity_elems: self.scene_rgba8.capacity(),
                    capacity_bytes: self.scene_rgba8.capacity_bytes(),
                },
                CollectionCapacity {
                    name: "composite_rgba8",
                    capacity_elems: self.composite_rgba8.capacity(),
                    capacity_bytes: self.composite_rgba8.capacity_bytes(),
                },
                CollectionCapacity {
                    name: "scanout_bgrx8",
                    capacity_elems: self.scanout_bgrx8.capacity(),
                    capacity_bytes: self.scanout_bgrx8.capacity_bytes(),
                },
            ],
        }
    }

    /// Verifies that zero tracked allocations and zero capacity growths occurred
    /// between `before` and `after` snapshots.
    pub fn verify_steady_state(
        stats_before: AllocStats,
        stats_after: AllocStats,
        caps_before: &CapacitySnapshot,
        caps_after: &CapacitySnapshot,
    ) -> Result<(), SteadyStateAllocError> {
        let delta = stats_after.delta_since(stats_before);
        let grown = caps_before.first_growth(caps_after);
        if !delta.is_zero() || grown.is_some() {
            Err(SteadyStateAllocError {
                delta,
                grown_collection: grown,
            })
        } else {
            Ok(())
        }
    }

    /// Helper used in negative tests and callers to confirm a scratch pool matches command type.
    #[inline]
    #[must_use]
    pub fn command_count(&self) -> usize {
        self.command_stream.commands_len()
    }

    /// Ensures `command_stream` can hold a known worst-case command burst during warm-up.
    pub fn reserve_commands(&mut self, additional: usize) {
        self.command_stream.reserve_commands(additional);
    }

    /// Pushes a command directly (convenience helper for tests).
    pub fn push_command_raw(&mut self, cmd: DrawCommand) {
        self.command_stream.push_raw(cmd);
    }
}

impl Default for FrameScratch {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracked_vec_counts_initial_alloc_and_reallocation() {
        let mut v: TrackedVec<u32> = TrackedVec::new();
        assert!(v.stats().is_zero());

        v.push(1);
        let s1 = v.stats();
        assert_eq!(s1.allocs, 1);
        assert_eq!(s1.reallocs, 0);
        assert!(s1.bytes_grown >= 4);

        let initial_cap = v.capacity();
        for i in 1..=initial_cap {
            v.push(i as u32);
        }
        let s2 = v.stats();
        assert_eq!(s2.allocs, 1);
        assert!(s2.reallocs >= 1);
        assert!(s2.bytes_grown > s1.bytes_grown);

        // Clearing and reusing within capacity triggers zero allocations.
        let before = v.stats();
        v.clear();
        for i in 0..initial_cap {
            v.push(i as u32);
        }
        assert!(v.stats().delta_since(before).is_zero());
    }

    #[test]
    fn negative_deliberate_scratch_growth_fails_zero_alloc_gate() {
        let mut scratch = FrameScratch::with_canvas(64, 64);
        let stats_before = scratch.stats();
        let caps_before = scratch.capacity_snapshot();

        // Steady-state reuse within existing capacity passes the gate.
        scratch.command_stream.clear_keep_cap();
        scratch.push_command_raw(DrawCommand::Clear {
            color: PremulRgba8::opaque(0, 0, 0),
        });
        assert!(
            FrameScratch::verify_steady_state(
                stats_before,
                scratch.stats(),
                &caps_before,
                &scratch.capacity_snapshot(),
            )
            .is_ok()
        );

        // Deliberate growth beyond warmed capacity MUST increment counters and fail the gate (P12).
        let stats_before_grow = scratch.stats();
        let caps_before_grow = scratch.capacity_snapshot();
        let extra = scratch.command_stream.capacities().0 + 64;
        scratch.reserve_commands(extra);

        let err = FrameScratch::verify_steady_state(
            stats_before_grow,
            scratch.stats(),
            &caps_before_grow,
            &scratch.capacity_snapshot(),
        )
        .expect_err("deliberate FrameScratch growth must fail zero-alloc gate");

        assert_eq!(err.delta.reallocs, 1);
        assert!(err.delta.bytes_grown > 0);
        assert_eq!(
            err.grown_collection.map(|(name, _, _)| name),
            Some("command_stream.commands")
        );
    }
}
