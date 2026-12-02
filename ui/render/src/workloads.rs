// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Scripted deterministic desktop workloads and the 5-phase [`FrameDriver`]
//! (`docs/plan/19-ui-library.md` §9, `docs/plan/21-roadmap.md` M0.3).
//!
//! Workloads:
//! 1. [`WorkloadKind::TextHeavyDesktop`] — shell bar + dual code/terminal panes + blinking caret.
//! 2. [`WorkloadKind::ScrollingList`] — sidebar + virtualized rows + sliding scrollbar thumb.
//! 3. [`WorkloadKind::ImageGrid`] — toolbar + responsive thumbnail card gallery + selection badge.
//!
//! Each workload runs in both [`RedrawMode::FullRedraw`] and
//! [`RedrawMode::Incremental`] (`<= 5%` damage). Incremental frames touch only
//! mutated nodes in `Layout`, re-shape only dirty text runs in `Shaping`, and
//! clip `Raster`/`Composite`/`Present` strictly to the coalesced damage rects,
//! producing bit-for-bit identical scanout pixels to a full redraw of the same
//! `frame_index`.

use crate::command::{CommandStream, DrawCommand, ReplayReport, ValidationError, ValidationLimits};
use crate::font::{GlyphAtlas, shape_line_run};
use crate::geometry::{PremulRgba8, RectI32, ScaleFactor, coalesce_damage_into, exact_union_area};
use crate::profiler::{FrameProfiler, FrameSample, Phase, ProfileSummary};
use crate::scratch::{FrameScratch, LayoutNode, LayoutRole};
use crate::software::{
    ImageStore, OverlaySpec, RasterResources, SoftwareBackend, composite_damage, present_damage,
};

/// The three scripted desktop workloads specified by `docs/plan/19-ui-library.md` §9.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkloadKind {
    /// Code editor + terminal pane + top shell bar + blinking caret.
    TextHeavyDesktop,
    /// Sidebar + scrollable item list + scrollbar thumb + row status badges.
    ScrollingList,
    /// Gallery toolbar + responsive grid of pre-decoded RGBA8 image thumbnails.
    ImageGrid,
}

impl WorkloadKind {
    /// All three canonical M0.3 desktop workloads.
    pub const ALL: [Self; 3] = [Self::TextHeavyDesktop, Self::ScrollingList, Self::ImageGrid];

    /// Stable CLI/table name.
    #[inline]
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TextHeavyDesktop => "text-heavy-desktop",
            Self::ScrollingList => "scrolling-list",
            Self::ImageGrid => "image-grid",
        }
    }
}

/// Redraw policy exercised by [`FrameDriver`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RedrawMode {
    /// Full-canvas layout, shaping, rasterization, compositing, and scanout conversion.
    FullRedraw,
    /// Incremental dirty-node layout/shaping and damage-clipped (`<= 5%`) redraw.
    Incremental,
}

impl RedrawMode {
    /// Both benchmark redraw modes.
    pub const ALL: [Self; 2] = [Self::FullRedraw, Self::Incremental];

    /// Stable CLI/table label.
    #[inline]
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::FullRedraw => "full",
            Self::Incremental => "inc<=5%",
        }
    }
}

/// Standard target display resolutions for M0.3 benchmarks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Resolution {
    /// 1920x1080 (Full HD, 8.29 MB RGBA8).
    Fhd1080p,
    /// 2560x1440 (QHD, 14.75 MB RGBA8).
    Qhd1440p,
    /// Custom canvas resolution (used by compact unit tests `<= 320x240`).
    Custom(u32, u32),
}

impl Resolution {
    /// The two canonical host benchmark resolutions (`1080p`, `1440p`).
    pub const BENCHMARK_ALL: [Self; 2] = [Self::Fhd1080p, Self::Qhd1440p];

    /// Physical width and height in pixels.
    #[inline]
    #[must_use]
    pub const fn dims(self) -> (u32, u32) {
        match self {
            Self::Fhd1080p => (1920, 1080),
            Self::Qhd1440p => (2560, 1440),
            Self::Custom(w, h) => (w, h),
        }
    }

    /// Stable human-readable label.
    #[inline]
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fhd1080p => "1920x1080",
            Self::Qhd1440p => "2560x1440",
            Self::Custom(_, _) => "custom",
        }
    }
}

/// Configuration for a single benchmark or test run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkloadConfig {
    pub kind: WorkloadKind,
    pub width: u32,
    pub height: u32,
    pub scale: ScaleFactor,
    pub mode: RedrawMode,
}

impl WorkloadConfig {
    /// Constructs a configuration from a named [`Resolution`].
    #[must_use]
    pub const fn new(
        kind: WorkloadKind,
        resolution: Resolution,
        scale: ScaleFactor,
        mode: RedrawMode,
    ) -> Self {
        let (width, height) = resolution.dims();
        Self {
            kind,
            width,
            height,
            scale,
            mode,
        }
    }

    /// Physical canvas bounds rectangle.
    #[inline]
    #[must_use]
    pub const fn canvas_rect(self) -> RectI32 {
        RectI32::from_size(self.width, self.height)
    }

    /// Total physical pixel count.
    #[inline]
    #[must_use]
    pub const fn canvas_pixels(self) -> u64 {
        (self.width as u64) * (self.height as u64)
    }
}

/// Indices of the retained scene's mutable dynamic elements (updated in-place on incremental frames).
#[derive(Debug, Clone, Copy, Default)]
struct DynamicSlots {
    status_text_node: usize,
    status_glyph_run: usize,
    primary_badge_node: usize,
    secondary_badge_node: usize,
    base_logical_w: i32,
    base_logical_h: i32,
    bar_h: i32,
    pane_x: i32,
    pane_y: i32,
    pane_w: i32,
    pane_h: i32,
    grid_card_w: i32,
    grid_card_h: i32,
    grid_cols: i32,
    grid_rows: i32,
    grid_origin_x: i32,
    grid_origin_y: i32,
    grid_gap: i32,
}

/// Stateful 5-phase frame driver executing a [`WorkloadConfig`] over [`FrameScratch`].
pub struct FrameDriver {
    config: WorkloadConfig,
    atlas: GlyphAtlas,
    images: ImageStore,
    initialized: bool,
    slots: DynamicSlots,
    prev_cursor_rect: RectI32,
    last_touched_nodes: usize,
    last_total_nodes: usize,
}

impl FrameDriver {
    /// Creates a new frame driver with pre-decoded procedural thumbnails kept off the frame path.
    #[must_use]
    pub fn new(config: WorkloadConfig) -> Self {
        let images = match config.kind {
            WorkloadKind::ImageGrid => ImageStore::procedural_gallery(8),
            WorkloadKind::TextHeavyDesktop | WorkloadKind::ScrollingList => ImageStore::empty(),
        };
        Self {
            config,
            atlas: GlyphAtlas::new(),
            images,
            initialized: false,
            slots: DynamicSlots::default(),
            prev_cursor_rect: RectI32::EMPTY,
            last_touched_nodes: 0,
            last_total_nodes: 0,
        }
    }

    /// Active workload configuration.
    #[inline]
    #[must_use]
    pub const fn config(&self) -> WorkloadConfig {
        self.config
    }

    /// Number of layout nodes touched on the most recent frame.
    #[inline]
    #[must_use]
    pub const fn last_touched_nodes(&self) -> usize {
        self.last_touched_nodes
    }

    /// Total number of retained layout nodes in the scene tree.
    #[inline]
    #[must_use]
    pub const fn last_total_nodes(&self) -> usize {
        self.last_total_nodes
    }

    /// Executes one complete 5-phase frame (`layout` -> `shaping` -> `raster` -> `composite` -> `present`)
    /// and appends its sample to `profiler`.
    pub fn render_frame(
        &mut self,
        frame_index: u64,
        scratch: &mut FrameScratch,
        profiler: &mut FrameProfiler,
    ) -> Result<FrameSample, ValidationError> {
        let Some(canvas) = RectI32::try_from_size(self.config.width, self.config.height) else {
            return Err(ValidationError::InvalidCanvasDimensions {
                width: self.config.width,
                height: self.config.height,
            });
        };
        let canvas_pixels = self.config.canvas_pixels();
        let full_pass = !self.initialized || self.config.mode == RedrawMode::FullRedraw;
        let overlay = self.overlay_for_frame(frame_index);

        let mut active = profiler.begin_frame(frame_index, canvas_pixels, scratch);

        // Phase 1: Layout (full or incremental dirty-node update + damage coalescing)
        active.measure_phase(Phase::Layout, scratch, |sc| {
            sc.ensure_canvas(self.config.width, self.config.height);
            if full_pass {
                self.build_full_layout(frame_index, sc);
                sc.command_stream.set_full_damage(canvas);
                sc.compositor_damage.clear();
                sc.compositor_damage.push(canvas);
                self.initialized = true;
            } else {
                self.apply_incremental_layout(frame_index, sc, overlay.cursor_rect);
            }
        });

        // Phase 2: Shaping (scale-keyed atlas lookup, full or incremental run shaping,
        // command-stream recording, and untrusted stream validation)
        let validation_result = active.measure_phase(Phase::Shaping, scratch, |sc| {
            self.atlas
                .ensure_warmed(self.config.scale, &mut sc.glyph_atlas_pixels);
            if full_pass {
                self.shape_and_record_full(sc);
            } else {
                self.shape_and_record_incremental(frame_index, sc);
            }
            let limits = ValidationLimits::for_canvas(
                self.config.width,
                self.config.height,
                sc.glyph_runs.len(),
                self.images.len(),
            );
            let validated = sc.command_stream.validate(&limits)?;
            validated.validate_glyph_runs(
                sc.glyph_runs.as_slice(),
                sc.text_buffer.as_slice(),
                &self.atlas,
                sc.glyph_atlas_pixels.as_slice(),
            )
        });
        validation_result?;

        // Phase 3: Raster (damage-clipped replay through SoftwareBackend)
        let raster_result = active.measure_phase(Phase::Raster, scratch, |sc| {
            let limits = ValidationLimits::for_canvas(
                self.config.width,
                self.config.height,
                sc.glyph_runs.len(),
                self.images.len(),
            );
            let validated = sc.command_stream.validate(&limits)?;
            let mut backend = SoftwareBackend::new(
                self.config.width,
                self.config.height,
                sc.scene_rgba8.as_mut_slice(),
                RasterResources {
                    glyph_runs: sc.glyph_runs.as_slice(),
                    text_buffer: sc.text_buffer.as_slice(),
                    atlas: &self.atlas,
                    atlas_pixels: sc.glyph_atlas_pixels.as_slice(),
                    images: &self.images,
                },
            )
            .map_err(|_| ValidationError::InvalidCanvasDimensions {
                width: self.config.width,
                height: self.config.height,
            })?;
            Ok::<ReplayReport, ValidationError>(validated.replay_into(&mut backend))
        });
        let replay_report = raster_result?;

        // Phase 4: Composite (scene copy + translucent HUD + pointer sprite over compositor_damage)
        let composite_result = active.measure_phase(Phase::Composite, scratch, |sc| {
            composite_damage(
                self.config.width,
                self.config.height,
                sc.scene_rgba8.as_slice(),
                sc.composite_rgba8.as_mut_slice(),
                sc.compositor_damage.as_slice(),
                &overlay,
            )
        });
        if composite_result.is_err() {
            return Err(ValidationError::InvalidCanvasDimensions {
                width: self.config.width,
                height: self.config.height,
            });
        }

        // Phase 5: Present (RGBA8 -> BGRX8888 scanout conversion over compositor_damage)
        let present_result = active.measure_phase(Phase::Present, scratch, |sc| {
            present_damage(
                self.config.width,
                self.config.height,
                sc.composite_rgba8.as_slice(),
                sc.scanout_bgrx8.as_mut_slice(),
                sc.compositor_damage.as_slice(),
            )
        });
        if present_result.is_err() {
            return Err(ValidationError::InvalidCanvasDimensions {
                width: self.config.width,
                height: self.config.height,
            });
        }

        self.prev_cursor_rect = overlay.cursor_rect;
        let damage_pixels = exact_union_area(scratch.compositor_damage.as_slice());
        Ok(active.finish(profiler, scratch, damage_pixels, replay_report))
    }

    /// Runs `warmup_frames` (unmeasured) followed by `measured_frames` (profiled),
    /// returning the aggregated [`ProfileSummary`].
    pub fn run_benchmark(
        config: WorkloadConfig,
        warmup_frames: usize,
        measured_frames: usize,
    ) -> Result<ProfileSummary, ValidationError> {
        let mut scratch = FrameScratch::with_canvas(config.width, config.height);
        let mut profiler = FrameProfiler::with_capacity(measured_frames.max(warmup_frames).max(4));
        let mut driver = Self::new(config);

        let warm_count = warmup_frames.max(2);
        for i in 0..warm_count {
            driver.render_frame(i as u64, &mut scratch, &mut profiler)?;
        }
        profiler.clear();

        for i in 0..measured_frames {
            driver.render_frame((warm_count + i) as u64, &mut scratch, &mut profiler)?;
        }
        Ok(profiler.summarize())
    }

    /// Computes geometry, command stream, and incremental damage metrics WITHOUT running
    /// multi-megapixel pixel rasterization (used by fast T1 debug tests for 1080p/1440p).
    pub fn dry_run_geometry_and_stream(
        config: WorkloadConfig,
        frame_index: u64,
    ) -> Result<GeometryDryRun, ValidationError> {
        let mut scratch = FrameScratch::new();
        let mut driver = Self::new(config);
        let canvas = config.canvas_rect();

        // Build frame 0 baseline.
        driver.build_full_layout(0, &mut scratch);
        scratch.command_stream.set_full_damage(canvas);
        scratch.compositor_damage.clear();
        scratch.compositor_damage.push(canvas);
        driver
            .atlas
            .ensure_warmed(config.scale, &mut scratch.glyph_atlas_pixels);
        driver.shape_and_record_full(&mut scratch);
        driver.initialized = true;
        driver.prev_cursor_rect = driver.overlay_for_frame(0).cursor_rect;

        // Advance to target frame in configured mode.
        let overlay = driver.overlay_for_frame(frame_index);
        if config.mode == RedrawMode::FullRedraw {
            driver.build_full_layout(frame_index, &mut scratch);
            scratch.command_stream.set_full_damage(canvas);
            scratch.compositor_damage.clear();
            scratch.compositor_damage.push(canvas);
            driver.shape_and_record_full(&mut scratch);
        } else {
            driver.apply_incremental_layout(frame_index, &mut scratch, overlay.cursor_rect);
            driver.shape_and_record_incremental(frame_index, &mut scratch);
        }

        let limits = ValidationLimits::for_canvas(
            config.width,
            config.height,
            scratch.glyph_runs.len(),
            driver.images.len(),
        );
        let validated = scratch.command_stream.validate(&limits)?;
        validated.validate_glyph_runs(
            scratch.glyph_runs.as_slice(),
            scratch.text_buffer.as_slice(),
            &driver.atlas,
            scratch.glyph_atlas_pixels.as_slice(),
        )?;
        let damage_pixels = exact_union_area(scratch.compositor_damage.as_slice());
        let damage_fraction = (damage_pixels as f64) / (config.canvas_pixels() as f64);

        Ok(GeometryDryRun {
            layout_nodes: driver.last_total_nodes,
            touched_nodes: driver.last_touched_nodes,
            glyph_runs: scratch.glyph_runs.len(),
            commands: validated.commands().len(),
            damage_rects: scratch.compositor_damage.len(),
            damage_pixels,
            damage_fraction,
            content_hash: validated.content_hash(),
        })
    }

    fn overlay_for_frame(&self, frame_index: u64) -> OverlaySpec {
        let scale = self.config.scale;
        let (lw, lh) = scale.logical_viewport(self.config.width, self.config.height);
        let bar_h = (lh / 16).clamp(12, 24);
        let hud_bar = scale
            .to_physical_rect(RectI32::new(0, 0, lw, bar_h))
            .intersect(self.config.canvas_rect())
            .unwrap_or(RectI32::EMPTY);

        // Keep cursor proportional on compact test canvases and standard 12x16 logical at desktop res.
        let max_cw = ((self.config.width / 24).max(4)) as i32;
        let max_ch = ((self.config.height / 18).max(5)) as i32;
        let cw = (scale.scale_len(12) as i32).min(max_cw);
        let ch = (scale.scale_len(16) as i32).min(max_ch);

        let step = (frame_index % 16) as i32;
        let base_x = (self.config.width as i32) / 3;
        let base_y = (self.config.height as i32) / 3;
        let step_px = (scale.scale_len(2) as i32).min(2);
        let cx = (base_x + step * step_px).clamp(0, (self.config.width as i32).saturating_sub(cw));
        let cy = (base_y + (step / 2) * step_px)
            .clamp(0, (self.config.height as i32).saturating_sub(ch));

        OverlaySpec {
            hud_bar,
            hud_tint: PremulRgba8::from_straight(18, 24, 38, 36),
            cursor_rect: RectI32::new(cx, cy, cw, ch),
            cursor_fill: PremulRgba8::opaque(244, 246, 252),
            cursor_outline: PremulRgba8::opaque(18, 20, 26),
        }
    }

    fn build_full_layout(&mut self, frame_index: u64, scratch: &mut FrameScratch) {
        scratch.layout_nodes.clear();
        scratch.text_buffer.clear();

        let scale = self.config.scale;
        let canvas = self.config.canvas_rect();
        let (lw, lh) = scale.logical_viewport(self.config.width, self.config.height);
        let bar_h = (lh / 16).clamp(12, 24);
        let pad = (lw / 96).clamp(4, 12);

        self.slots = DynamicSlots {
            base_logical_w: lw,
            base_logical_h: lh,
            bar_h,
            ..DynamicSlots::default()
        };

        // Top shell bar background
        push_node(
            scratch,
            scale,
            canvas,
            LayoutRole::Panel,
            RectI32::new(0, 0, lw, bar_h),
            PremulRgba8::opaque(24, 30, 42),
            PremulRgba8::TRANSPARENT,
            0,
            0,
            0,
            (0, 0),
        );

        // Top-left title label
        let title_bytes: &[u8] = match self.config.kind {
            WorkloadKind::TextHeavyDesktop => b"SOLITON  [1:CODE] [2:TERM]",
            WorkloadKind::ScrollingList => b"SOLITON  FILES /SYSTEM/PKGS",
            WorkloadKind::ImageGrid => b"SOLITON  GALLERY /MEDIA",
        };
        let title_span = scratch.append_text(title_bytes);
        let status_w = (lw / 8).clamp(12, 64);
        push_node(
            scratch,
            scale,
            canvas,
            LayoutRole::TextLine,
            RectI32::new(pad, 2, (lw - status_w - pad * 3).max(8), (bar_h - 4).max(8)),
            PremulRgba8::opaque(218, 226, 242),
            PremulRgba8::TRANSPARENT,
            0,
            0,
            0,
            title_span,
        );

        // Top-right dynamic frame/status counter (fixed 6-byte width so in-place update never reallocates)
        let status_off = scratch.text_buffer.len() as u32;
        write_status_prefix(self.config.kind, scratch);
        scratch.append_u64_padded(frame_index % 10_000, 4);
        let status_len = (scratch.text_buffer.len() as u32 - status_off) as u16;
        let status_rect = RectI32::new(
            (lw - status_w - pad).max(0),
            2,
            status_w,
            (bar_h - 4).max(8),
        );
        self.slots.status_text_node = push_node(
            scratch,
            scale,
            canvas,
            LayoutRole::TextLine,
            status_rect,
            PremulRgba8::opaque(120, 212, 184),
            PremulRgba8::TRANSPARENT,
            0,
            0,
            0,
            (status_off, status_len),
        );

        match self.config.kind {
            WorkloadKind::TextHeavyDesktop => self.build_text_desktop_nodes(frame_index, scratch),
            WorkloadKind::ScrollingList => self.build_scrolling_list_nodes(frame_index, scratch),
            WorkloadKind::ImageGrid => self.build_image_grid_nodes(frame_index, scratch),
        }

        self.last_total_nodes = scratch.layout_nodes.len();
        self.last_touched_nodes = self.last_total_nodes;
    }

    fn build_text_desktop_nodes(&mut self, frame_index: u64, scratch: &mut FrameScratch) {
        let scale = self.config.scale;
        let canvas = self.config.canvas_rect();
        let lw = self.slots.base_logical_w;
        let lh = self.slots.base_logical_h;
        let bar_h = self.slots.bar_h;
        let pad = (lw / 96).clamp(4, 12);
        let content_y = bar_h + pad;
        let content_h = (lh - content_y - pad).max(24);
        let left_w = ((lw - pad * 3) * 58) / 100;
        let right_x = pad * 2 + left_w;
        let right_w = (lw - right_x - pad).max(24);

        self.slots.pane_x = pad;
        self.slots.pane_y = content_y;
        self.slots.pane_w = left_w;
        self.slots.pane_h = content_h;

        // Left code editor window frame
        push_node(
            scratch,
            scale,
            canvas,
            LayoutRole::RoundedCard,
            RectI32::new(pad, content_y, left_w, content_h),
            PremulRgba8::opaque(20, 24, 34),
            PremulRgba8::opaque(56, 68, 92),
            6,
            1,
            0,
            (0, 0),
        );

        // Right terminal/log window frame
        push_node(
            scratch,
            scale,
            canvas,
            LayoutRole::RoundedCard,
            RectI32::new(right_x, content_y, right_w, content_h),
            PremulRgba8::opaque(16, 20, 28),
            PremulRgba8::opaque(50, 62, 82),
            6,
            1,
            0,
            (0, 0),
        );

        let header_h = (lh / 24).clamp(10, 22);
        // Editor header bar
        push_node(
            scratch,
            scale,
            canvas,
            LayoutRole::Panel,
            RectI32::new(pad + 2, content_y + 2, (left_w - 4).max(4), header_h),
            PremulRgba8::opaque(30, 38, 54),
            PremulRgba8::TRANSPARENT,
            0,
            0,
            0,
            (0, 0),
        );
        // Terminal header bar
        push_node(
            scratch,
            scale,
            canvas,
            LayoutRole::Panel,
            RectI32::new(right_x + 2, content_y + 2, (right_w - 4).max(4), header_h),
            PremulRgba8::opaque(26, 34, 48),
            PremulRgba8::TRANSPARENT,
            0,
            0,
            0,
            (0, 0),
        );

        let ed_hdr = scratch.append_text(b"ui/render/src/profiler.rs");
        push_node(
            scratch,
            scale,
            canvas,
            LayoutRole::TextLine,
            RectI32::new(
                pad + 8,
                content_y + 3,
                (left_w - 16).max(4),
                (header_h - 2).max(8),
            ),
            PremulRgba8::opaque(188, 210, 244),
            PremulRgba8::TRANSPARENT,
            0,
            0,
            0,
            ed_hdr,
        );
        let term_hdr = scratch.append_text(b"soliton-logs --follow --ring=ui");
        push_node(
            scratch,
            scale,
            canvas,
            LayoutRole::TextLine,
            RectI32::new(
                right_x + 8,
                content_y + 3,
                (right_w - 16).max(4),
                (header_h - 2).max(8),
            ),
            PremulRgba8::opaque(164, 218, 196),
            PremulRgba8::TRANSPARENT,
            0,
            0,
            0,
            term_hdr,
        );

        // Dense lines of code on left + log lines on right
        let line_h = 14i32;
        let body_y = content_y + header_h + 6;
        let avail_h = (content_h - header_h - 12).max(0);
        let line_count = (avail_h / line_h).clamp(2, 48);

        const CODE_LINES: [&[u8]; 8] = [
            b"01 | pub fn measure_phase(&mut self, phase: Phase) -> u64 {",
            b"02 |     let before = scratch.stats(); // safe TrackedVec",
            b"03 |     let t0 = Instant::now();",
            b"04 |     let out = run_pass(scratch, &limits);",
            b"05 |     debug_assert!(scratch.verify_steady_state().is_ok());",
            b"06 |     self.record_delta(phase, t0.elapsed(), before);",
            b"07 |     out // zero steady-state heap growth (R-UI-2)",
            b"08 | }",
        ];
        const LOG_LINES: [&[u8]; 8] = [
            b"[00:01.042] sol-compositor: damage=1.4% (2 rects, coalesced)",
            b"[00:01.050] sol-render: atlas hit scale=1.5x (95 glyphs)",
            b"[00:01.058] sol-sched: eevdf slice=250us p99=11us core=0",
            b"[00:01.066] sol-render: replay executed=9 culled=114",
            b"[00:01.074] sol-diag: ring drops=0 entries=4096 lockless",
            b"[00:01.082] sol-compositor: present bgrx8 0.34ms ok",
            b"[00:01.090] sol-abi: cap table checks=0 escapes=0",
            b"[00:01.098] sol-render: steady_allocs=0 cap_stable=true",
        ];

        for row in 0..line_count {
            let ly = body_y + row * line_h;
            let code_span = scratch.append_text(CODE_LINES[(row as usize) % CODE_LINES.len()]);
            let code_color = match row % 4 {
                0 => PremulRgba8::opaque(142, 186, 248),
                1 => PremulRgba8::opaque(222, 228, 238),
                2 => PremulRgba8::opaque(158, 222, 168),
                _ => PremulRgba8::opaque(238, 198, 128),
            };
            push_node(
                scratch,
                scale,
                canvas,
                LayoutRole::TextLine,
                RectI32::new(pad + 8, ly, (left_w - 16).max(4), 10),
                code_color,
                PremulRgba8::TRANSPARENT,
                0,
                0,
                0,
                code_span,
            );

            let log_span = scratch.append_text(LOG_LINES[(row as usize) % LOG_LINES.len()]);
            push_node(
                scratch,
                scale,
                canvas,
                LayoutRole::TextLine,
                RectI32::new(right_x + 8, ly, (right_w - 16).max(4), 10),
                PremulRgba8::opaque(176, 196, 206),
                PremulRgba8::TRANSPARENT,
                0,
                0,
                0,
                log_span,
            );
        }

        // Dynamic caret badge (steps smoothly along editor line 0)
        let (caret_rect, caret_color) = self.text_caret_state(frame_index);
        self.slots.primary_badge_node = push_node(
            scratch,
            scale,
            canvas,
            LayoutRole::Badge,
            caret_rect,
            caret_color,
            PremulRgba8::TRANSPARENT,
            0,
            0,
            0,
            (0, 0),
        );

        // Secondary compact activity indicator pill in editor header right
        let (pill_rect, pill_color) = self.text_activity_pill_state(frame_index);
        self.slots.secondary_badge_node = push_node(
            scratch,
            scale,
            canvas,
            LayoutRole::Badge,
            pill_rect,
            pill_color,
            PremulRgba8::TRANSPARENT,
            0,
            0,
            0,
            (0, 0),
        );
    }

    fn build_scrolling_list_nodes(&mut self, frame_index: u64, scratch: &mut FrameScratch) {
        let scale = self.config.scale;
        let canvas = self.config.canvas_rect();
        let lw = self.slots.base_logical_w;
        let lh = self.slots.base_logical_h;
        let bar_h = self.slots.bar_h;
        let pad = (lw / 96).clamp(4, 12);
        let content_y = bar_h + pad;
        let content_h = (lh - content_y - pad).max(24);
        let sidebar_w = ((lw - pad * 3) * 22) / 100;
        let list_x = pad * 2 + sidebar_w;
        let list_w = (lw - list_x - pad).max(28);

        self.slots.pane_x = list_x;
        self.slots.pane_y = content_y;
        self.slots.pane_w = list_w;
        self.slots.pane_h = content_h;

        // Left sidebar
        push_node(
            scratch,
            scale,
            canvas,
            LayoutRole::RoundedCard,
            RectI32::new(pad, content_y, sidebar_w, content_h),
            PremulRgba8::opaque(22, 27, 38),
            PremulRgba8::opaque(52, 62, 84),
            6,
            1,
            0,
            (0, 0),
        );

        const NAV_ITEMS: [&[u8]; 6] = [
            b"Generations",
            b"Components",
            b"Drivers",
            b"Packages",
            b"Telemetry",
            b"Profiles",
        ];
        let nav_step = 20i32;
        for (i, item) in NAV_ITEMS.iter().enumerate() {
            let ny = content_y + 10 + (i as i32) * nav_step;
            if ny + 12 > content_y + content_h - 4 {
                break;
            }
            let span = scratch.append_text(item);
            push_node(
                scratch,
                scale,
                canvas,
                LayoutRole::TextLine,
                RectI32::new(pad + 8, ny, (sidebar_w - 16).max(4), 12),
                if i == 1 {
                    PremulRgba8::opaque(120, 212, 184)
                } else {
                    PremulRgba8::opaque(182, 194, 214)
                },
                PremulRgba8::TRANSPARENT,
                0,
                0,
                0,
                span,
            );
        }

        // Main list container
        push_node(
            scratch,
            scale,
            canvas,
            LayoutRole::RoundedCard,
            RectI32::new(list_x, content_y, list_w, content_h),
            PremulRgba8::opaque(18, 22, 32),
            PremulRgba8::opaque(52, 62, 84),
            6,
            1,
            0,
            (0, 0),
        );

        // Scrollbar track on right edge of list container
        let track_w = (list_w / 48).clamp(4, 8);
        let track_x = list_x + list_w - track_w - 4;
        push_node(
            scratch,
            scale,
            canvas,
            LayoutRole::Panel,
            RectI32::new(track_x, content_y + 6, track_w, (content_h - 12).max(8)),
            PremulRgba8::opaque(34, 42, 58),
            PremulRgba8::TRANSPARENT,
            0,
            0,
            0,
            (0, 0),
        );

        // Visible virtualized list rows
        let row_h = (lh / 22).clamp(18, 34);
        let row_count = ((content_h - 12) / row_h).clamp(2, 32);
        let inner_w = (track_x - list_x - 12).max(16);

        const ROW_TITLES: [&[u8]; 6] = [
            b"sol-compositor  v0.1.0  isolated  active",
            b"sol-driver-nvme v0.1.0  fused     0.12ms",
            b"sol-driver-xhci v0.1.0  isolated  ready",
            b"sol-render      v0.1.0  frame     0 alloc",
            b"soliton-logs    v0.1.0  isolated  fxt",
            b"sol-storage     v0.1.0  fused     cow-ok",
        ];

        for row in 0..row_count {
            let ry = content_y + 6 + row * row_h;
            let row_bg = if row % 2 == 0 {
                PremulRgba8::opaque(24, 30, 44)
            } else {
                PremulRgba8::opaque(20, 26, 38)
            };
            push_node(
                scratch,
                scale,
                canvas,
                LayoutRole::RoundedCard,
                RectI32::new(list_x + 6, ry, inner_w, (row_h - 4).max(10)),
                row_bg,
                PremulRgba8::opaque(40, 48, 66),
                4,
                1,
                0,
                (0, 0),
            );
            // Row colour icon square
            let icon_s = (row_h - 10).clamp(6, 16);
            let icon_col = match row % 4 {
                0 => PremulRgba8::opaque(76, 146, 224),
                1 => PremulRgba8::opaque(82, 186, 148),
                2 => PremulRgba8::opaque(212, 152, 74),
                _ => PremulRgba8::opaque(164, 112, 214),
            };
            push_node(
                scratch,
                scale,
                canvas,
                LayoutRole::Panel,
                RectI32::new(list_x + 12, ry + (row_h - 4 - icon_s) / 2, icon_s, icon_s),
                icon_col,
                PremulRgba8::TRANSPARENT,
                0,
                0,
                0,
                (0, 0),
            );
            let title_span = scratch.append_text(ROW_TITLES[(row as usize) % ROW_TITLES.len()]);
            push_node(
                scratch,
                scale,
                canvas,
                LayoutRole::TextLine,
                RectI32::new(
                    list_x + 18 + icon_s,
                    ry + 2,
                    (inner_w - icon_s - 28).max(4),
                    (row_h - 8).max(8),
                ),
                PremulRgba8::opaque(214, 222, 236),
                PremulRgba8::TRANSPARENT,
                0,
                0,
                0,
                title_span,
            );
        }

        // Dynamic scrollbar thumb (slides smoothly within scrollbar track)
        let (thumb_rect, thumb_col) = self.list_thumb_state(frame_index);
        self.slots.primary_badge_node = push_node(
            scratch,
            scale,
            canvas,
            LayoutRole::Badge,
            thumb_rect,
            thumb_col,
            PremulRgba8::TRANSPARENT,
            0,
            0,
            0,
            (0, 0),
        );

        // Dynamic active-row indicator pill on the focused row's right margin
        let (focus_rect, focus_col) = self.list_focus_badge_state(frame_index);
        self.slots.secondary_badge_node = push_node(
            scratch,
            scale,
            canvas,
            LayoutRole::Badge,
            focus_rect,
            focus_col,
            PremulRgba8::TRANSPARENT,
            0,
            0,
            0,
            (0, 0),
        );
    }

    fn build_image_grid_nodes(&mut self, frame_index: u64, scratch: &mut FrameScratch) {
        let scale = self.config.scale;
        let canvas = self.config.canvas_rect();
        let lw = self.slots.base_logical_w;
        let lh = self.slots.base_logical_h;
        let bar_h = self.slots.bar_h;
        let pad = (lw / 96).clamp(4, 12);
        let gap = (lw / 120).clamp(4, 12);
        let origin_x = pad;
        let origin_y = bar_h + pad;
        let avail_w = (lw - pad * 2).max(32);
        let avail_h = (lh - origin_y - pad).max(32);

        let cols = (avail_w / 240).clamp(2, 6);
        let rows = (avail_h / 180).clamp(2, 5);
        let card_w = ((avail_w - gap * (cols - 1)) / cols).max(16);
        let card_h = ((avail_h - gap * (rows - 1)) / rows).max(16);

        self.slots.grid_cols = cols;
        self.slots.grid_rows = rows;
        self.slots.grid_card_w = card_w;
        self.slots.grid_card_h = card_h;
        self.slots.grid_origin_x = origin_x;
        self.slots.grid_origin_y = origin_y;
        self.slots.grid_gap = gap;

        let caption_h = (card_h / 5).clamp(10, 22);
        let img_pad = (card_w / 24).clamp(2, 6);
        let img_count = self.images.len().max(1) as u16;

        const CAPTIONS: [&[u8]; 8] = [
            b"IMG_01_SOLITON.PNG",
            b"IMG_02_KERNEL.PNG",
            b"IMG_03_ATLAS.PNG",
            b"IMG_04_DAMAGE.PNG",
            b"IMG_05_SCANOUT.PNG",
            b"IMG_06_SHADER.PNG",
            b"IMG_07_VELLO.PNG",
            b"IMG_08_HDR10.PNG",
        ];

        for r in 0..rows {
            for c in 0..cols {
                let idx = (r * cols + c) as usize;
                let cx = origin_x + c * (card_w + gap);
                let cy = origin_y + r * (card_h + gap);

                // Card background frame
                push_node(
                    scratch,
                    scale,
                    canvas,
                    LayoutRole::RoundedCard,
                    RectI32::new(cx, cy, card_w, card_h),
                    PremulRgba8::opaque(24, 30, 42),
                    PremulRgba8::opaque(54, 66, 90),
                    6,
                    1,
                    0,
                    (0, 0),
                );

                // Thumbnail image slot
                let img_w = (card_w - img_pad * 2).max(4);
                let img_h = (card_h - caption_h - img_pad * 2).max(4);
                push_node(
                    scratch,
                    scale,
                    canvas,
                    LayoutRole::ImageSlot,
                    RectI32::new(cx + img_pad, cy + img_pad, img_w, img_h),
                    PremulRgba8::opaque(255, 255, 255),
                    PremulRgba8::TRANSPARENT,
                    0,
                    0,
                    (idx as u16) % img_count,
                    (0, 0),
                );

                // Caption line below image
                let cap_span = scratch.append_text(CAPTIONS[idx % CAPTIONS.len()]);
                push_node(
                    scratch,
                    scale,
                    canvas,
                    LayoutRole::TextLine,
                    RectI32::new(
                        cx + img_pad,
                        cy + card_h - caption_h,
                        (card_w - img_pad * 2).max(4),
                        (caption_h - 2).max(8),
                    ),
                    PremulRgba8::opaque(198, 208, 224),
                    PremulRgba8::TRANSPARENT,
                    0,
                    0,
                    0,
                    cap_span,
                );
            }
        }

        // Dynamic selection corner badge on the active card
        let (sel_rect, sel_col) = self.grid_selection_badge_state(frame_index);
        self.slots.primary_badge_node = push_node(
            scratch,
            scale,
            canvas,
            LayoutRole::Badge,
            sel_rect,
            sel_col,
            PremulRgba8::TRANSPARENT,
            0,
            0,
            0,
            (0, 0),
        );

        // Secondary compact focus dot inside top bar
        let (dot_rect, dot_col) = self.grid_toolbar_dot_state(frame_index);
        self.slots.secondary_badge_node = push_node(
            scratch,
            scale,
            canvas,
            LayoutRole::Badge,
            dot_rect,
            dot_col,
            PremulRgba8::TRANSPARENT,
            0,
            0,
            0,
            (0, 0),
        );
    }

    fn text_caret_state(&self, frame_index: u64) -> (RectI32, PremulRgba8) {
        let header_h = (self.slots.base_logical_h / 24).clamp(10, 22);
        let body_y = self.slots.pane_y + header_h + 6;
        let max_col = ((self.slots.pane_w - 24) / 8).clamp(1, 32);
        let col = (frame_index as i32) % max_col;
        let rect = RectI32::new(self.slots.pane_x + 8 + col * 8, body_y, 2, 10);
        let col_rgba = if frame_index.is_multiple_of(2) {
            PremulRgba8::opaque(120, 224, 192)
        } else {
            PremulRgba8::opaque(240, 210, 120)
        };
        (rect, col_rgba)
    }

    fn text_activity_pill_state(&self, frame_index: u64) -> (RectI32, PremulRgba8) {
        // Translucent active-line highlight band across the editor (~2.8% of canvas area).
        let header_h = (self.slots.base_logical_h / 24).clamp(10, 22);
        let body_y = self.slots.pane_y + header_h + 6;
        let pw = (self.slots.pane_w - 12).max(8);
        let ph = ((self.slots.base_logical_h * 5) / 100).max(4);
        let rect = RectI32::new(self.slots.pane_x + 6, body_y, pw, ph);
        let col = if frame_index.is_multiple_of(2) {
            PremulRgba8::from_straight(88, 158, 240, 48)
        } else {
            PremulRgba8::from_straight(92, 198, 160, 48)
        };
        (rect, col)
    }

    fn list_thumb_state(&self, frame_index: u64) -> (RectI32, PremulRgba8) {
        let track_w = (self.slots.pane_w / 48).clamp(4, 8);
        let track_x = self.slots.pane_x + self.slots.pane_w - track_w - 4;
        let track_h = (self.slots.pane_h - 12).max(12);
        let thumb_h = (track_h / 6).clamp(8, 40);
        let max_travel = (track_h - thumb_h).max(1);
        let step = ((frame_index as i32) * 2) % max_travel;
        let rect = RectI32::new(track_x, self.slots.pane_y + 6 + step, track_w, thumb_h);
        (rect, PremulRgba8::opaque(126, 168, 236))
    }

    fn list_focus_badge_state(&self, frame_index: u64) -> (RectI32, PremulRgba8) {
        // Translucent focused-row highlight band across the main list (~2.2% base area,
        // <= 4.6% even when 150%-coalesced with the adjacent sliding scrollbar thumb).
        let track_w = (self.slots.pane_w / 48).clamp(4, 8);
        let bw = (self.slots.pane_w - track_w - 16).max(8);
        let bh = ((self.slots.base_logical_h * 3) / 100).max(4);
        let bx = self.slots.pane_x + 6;
        let by = self.slots.pane_y + 6;
        let col = if frame_index.is_multiple_of(2) {
            PremulRgba8::from_straight(96, 198, 162, 48)
        } else {
            PremulRgba8::from_straight(222, 166, 86, 48)
        };
        (RectI32::new(bx.max(0), by, bw, bh), col)
    }

    fn grid_selection_badge_state(&self, frame_index: u64) -> (RectI32, PremulRgba8) {
        let total_cards = (self.slots.grid_cols * self.slots.grid_rows).max(1);
        let idx = (frame_index as i32) % total_cards;
        let c = idx % self.slots.grid_cols.max(1);
        let r = idx / self.slots.grid_cols.max(1);
        let cx = self.slots.grid_origin_x + c * (self.slots.grid_card_w + self.slots.grid_gap);
        let cy = self.slots.grid_origin_y + r * (self.slots.grid_card_h + self.slots.grid_gap);
        let bw = (self.slots.grid_card_w / 6).clamp(6, 22);
        let bh = (self.slots.grid_card_h / 8).clamp(6, 14);
        let rect = RectI32::new(cx + self.slots.grid_card_w - bw - 4, cy + 4, bw, bh);
        (rect, PremulRgba8::opaque(112, 218, 178))
    }

    fn grid_toolbar_dot_state(&self, frame_index: u64) -> (RectI32, PremulRgba8) {
        // Translucent gallery preview/selection ribbon (~2.8% of canvas area).
        let rw = ((self.slots.base_logical_w * 46) / 100).max(12);
        let rh = ((self.slots.base_logical_h * 6) / 100).max(4);
        let x = self.slots.grid_origin_x;
        let y = (self.slots.base_logical_h - rh - 4).max(self.slots.bar_h + 2);
        let col = if frame_index.is_multiple_of(2) {
            PremulRgba8::from_straight(238, 186, 88, 52)
        } else {
            PremulRgba8::from_straight(116, 184, 246, 52)
        };
        (RectI32::new(x, y, rw, rh), col)
    }

    fn apply_incremental_layout(
        &mut self,
        frame_index: u64,
        scratch: &mut FrameScratch,
        cursor_rect: RectI32,
    ) {
        let scale = self.config.scale;
        let canvas = self.config.canvas_rect();

        scratch.command_stream.clear_damage();
        scratch.compositor_damage.clear();

        // Clear dirty flags only on the 3 dynamic slots from the prior frame, then update them.
        let (p_rect, p_col, s_rect, s_col) = match self.config.kind {
            WorkloadKind::TextHeavyDesktop => {
                let (r1, c1) = self.text_caret_state(frame_index);
                let (r2, c2) = self.text_activity_pill_state(frame_index);
                (r1, c1, r2, c2)
            }
            WorkloadKind::ScrollingList => {
                let (r1, c1) = self.list_thumb_state(frame_index);
                let (r2, c2) = self.list_focus_badge_state(frame_index);
                (r1, c1, r2, c2)
            }
            WorkloadKind::ImageGrid => {
                let (r1, c1) = self.grid_selection_badge_state(frame_index);
                let (r2, c2) = self.grid_toolbar_dot_state(frame_index);
                (r1, c1, r2, c2)
            }
        };

        // 1. Mark status text node dirty (fixed rect, dynamic digits updated in Shaping).
        let st_idx = self.slots.status_text_node;
        if st_idx < scratch.layout_nodes.len() {
            let node = &mut scratch.layout_nodes[st_idx];
            node.prev_physical = node.physical;
            node.dirty = true;
            scratch.command_stream.add_damage(node.physical, canvas);
        }

        // 2. Update primary badge node (old + new physical rect damaged).
        let pb_idx = self.slots.primary_badge_node;
        if pb_idx < scratch.layout_nodes.len() {
            let node = &mut scratch.layout_nodes[pb_idx];
            let prev = node.physical;
            let next = scale
                .to_physical_rect(p_rect)
                .intersect(canvas)
                .unwrap_or(RectI32::EMPTY);
            node.prev_physical = prev;
            node.logical = p_rect;
            node.physical = next;
            node.color = p_col;
            node.dirty = true;
            scratch.command_stream.add_damage(prev, canvas);
            scratch.command_stream.add_damage(next, canvas);
        }

        // 3. Update secondary badge node (old + new physical rect damaged).
        let sb_idx = self.slots.secondary_badge_node;
        if sb_idx < scratch.layout_nodes.len() {
            let node = &mut scratch.layout_nodes[sb_idx];
            let prev = node.physical;
            let next = scale
                .to_physical_rect(s_rect)
                .intersect(canvas)
                .unwrap_or(RectI32::EMPTY);
            node.prev_physical = prev;
            node.logical = s_rect;
            node.physical = next;
            node.color = s_col;
            node.dirty = true;
            scratch.command_stream.add_damage(prev, canvas);
            scratch.command_stream.add_damage(next, canvas);
        }

        // Compositor damage = scene damage unioned with old + new cursor rects.
        for &r in scratch.command_stream.damage() {
            coalesce_damage_into(&mut scratch.compositor_damage, r, canvas);
        }
        coalesce_damage_into(
            &mut scratch.compositor_damage,
            self.prev_cursor_rect,
            canvas,
        );
        coalesce_damage_into(&mut scratch.compositor_damage, cursor_rect, canvas);

        self.last_total_nodes = scratch.layout_nodes.len();
        self.last_touched_nodes = 3;
    }

    fn shape_and_record_full(&mut self, scratch: &mut FrameScratch) {
        scratch.glyph_runs.clear();
        let saved_damage_len = scratch.command_stream.damage().len();
        let mut saved_damage = [RectI32::EMPTY; 32];
        let copy_len = saved_damage_len.min(saved_damage.len());
        saved_damage[..copy_len].copy_from_slice(&scratch.command_stream.damage()[..copy_len]);

        scratch.command_stream.clear();
        let canvas = self.config.canvas_rect();
        for &r in &saved_damage[..copy_len] {
            scratch.command_stream.add_damage(r, canvas);
        }

        scratch.command_stream.record(DrawCommand::Clear {
            color: PremulRgba8::opaque(14, 18, 26),
        });

        let scale = self.config.scale;
        let nodes_len = scratch.layout_nodes.len();
        for idx in 0..nodes_len {
            let node = scratch.layout_nodes[idx];
            match node.role {
                LayoutRole::Panel | LayoutRole::Badge => {
                    scratch.command_stream.record(DrawCommand::FillRect {
                        rect: node.physical,
                        color: node.color,
                    });
                }
                LayoutRole::RoundedCard => {
                    scratch.command_stream.record(DrawCommand::FillRoundedRect {
                        rect: node.physical,
                        radius_px: scale.scale_len(node.radius_px),
                        color: node.color,
                    });
                    if node.border_px > 0 && !node.border_color.is_transparent() {
                        scratch.command_stream.record(DrawCommand::StrokeRect {
                            rect: node.physical,
                            width_px: scale.scale_len(node.border_px),
                            color: node.border_color,
                        });
                    }
                }
                LayoutRole::TextLine => {
                    let run_index = scratch.glyph_runs.len() as u32;
                    if idx == self.slots.status_text_node {
                        self.slots.status_glyph_run = run_index as usize;
                    }
                    scratch.glyph_runs.push(shape_line_run(
                        node.physical,
                        node.color,
                        scale,
                        node.text_offset,
                        node.text_len,
                    ));
                    scratch
                        .command_stream
                        .record(DrawCommand::DrawGlyphRun { run_index });
                }
                LayoutRole::ImageSlot => {
                    scratch.command_stream.record(DrawCommand::BlitImage {
                        image_id: node.image_id,
                        dst_rect: node.physical,
                        alpha: 255,
                    });
                }
            }
            scratch.layout_nodes[idx].dirty = false;
        }
    }

    fn shape_and_record_incremental(&mut self, frame_index: u64, scratch: &mut FrameScratch) {
        // 1. Update ONLY the dirty status counter digits in-place inside `text_buffer`
        //    and re-shape ONLY its retained `GlyphRun` (zero allocations).
        let st_idx = self.slots.status_text_node;
        if st_idx < scratch.layout_nodes.len() {
            let node = scratch.layout_nodes[st_idx];
            let digit_start = (node.text_offset as usize).saturating_add(2);
            let digit_end = digit_start.saturating_add(4);
            if digit_end <= scratch.text_buffer.len() {
                write_u64_4digits_in_place(
                    &mut scratch.text_buffer.as_mut_slice()[digit_start..digit_end],
                    frame_index % 10_000,
                );
            }
            let run_idx = self.slots.status_glyph_run;
            if run_idx < scratch.glyph_runs.len() {
                scratch.glyph_runs[run_idx] = shape_line_run(
                    node.physical,
                    node.color,
                    self.config.scale,
                    node.text_offset,
                    node.text_len,
                );
            }
            scratch.layout_nodes[st_idx].dirty = false;
        }

        // 2. Re-record command list from retained nodes + retained glyph runs so
        //    `content_hash()` and `commands()` remain bit-identical to `FullRedraw`.
        let saved_damage_len = scratch.command_stream.damage().len();
        let mut saved_damage = [RectI32::EMPTY; 32];
        let copy_len = saved_damage_len.min(saved_damage.len());
        saved_damage[..copy_len].copy_from_slice(&scratch.command_stream.damage()[..copy_len]);

        scratch.command_stream.clear();
        let canvas = self.config.canvas_rect();
        for &r in &saved_damage[..copy_len] {
            scratch.command_stream.add_damage(r, canvas);
        }

        scratch.command_stream.record(DrawCommand::Clear {
            color: PremulRgba8::opaque(14, 18, 26),
        });

        let scale = self.config.scale;
        let mut next_run = 0u32;
        let nodes_len = scratch.layout_nodes.len();
        for idx in 0..nodes_len {
            let node = scratch.layout_nodes[idx];
            match node.role {
                LayoutRole::Panel | LayoutRole::Badge => {
                    scratch.command_stream.record(DrawCommand::FillRect {
                        rect: node.physical,
                        color: node.color,
                    });
                }
                LayoutRole::RoundedCard => {
                    scratch.command_stream.record(DrawCommand::FillRoundedRect {
                        rect: node.physical,
                        radius_px: scale.scale_len(node.radius_px),
                        color: node.color,
                    });
                    if node.border_px > 0 && !node.border_color.is_transparent() {
                        scratch.command_stream.record(DrawCommand::StrokeRect {
                            rect: node.physical,
                            width_px: scale.scale_len(node.border_px),
                            color: node.border_color,
                        });
                    }
                }
                LayoutRole::TextLine => {
                    scratch.command_stream.record(DrawCommand::DrawGlyphRun {
                        run_index: next_run,
                    });
                    next_run += 1;
                }
                LayoutRole::ImageSlot => {
                    scratch.command_stream.record(DrawCommand::BlitImage {
                        image_id: node.image_id,
                        dst_rect: node.physical,
                        alpha: 255,
                    });
                }
            }
            scratch.layout_nodes[idx].dirty = false;
        }
    }
}

/// Result of [`FrameDriver::dry_run_geometry_and_stream`] for fast high-res math tests.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeometryDryRun {
    pub layout_nodes: usize,
    pub touched_nodes: usize,
    pub glyph_runs: usize,
    pub commands: usize,
    pub damage_rects: usize,
    pub damage_pixels: u64,
    pub damage_fraction: f64,
    pub content_hash: u64,
}

#[allow(clippy::too_many_arguments)]
fn push_node(
    scratch: &mut FrameScratch,
    scale: ScaleFactor,
    canvas: RectI32,
    role: LayoutRole,
    logical: RectI32,
    color: PremulRgba8,
    border_color: PremulRgba8,
    radius_px: u16,
    border_px: u16,
    image_id: u16,
    text: (u32, u16),
) -> usize {
    let idx = scratch.layout_nodes.len();
    let physical = scale
        .to_physical_rect(logical)
        .intersect(canvas)
        .unwrap_or(RectI32::EMPTY);
    scratch.layout_nodes.push(LayoutNode {
        id: idx as u32,
        role,
        logical,
        physical,
        prev_physical: physical,
        color,
        border_color,
        radius_px,
        border_px,
        image_id,
        text_offset: text.0,
        text_len: text.1,
        dirty: true,
    });
    idx
}

fn write_status_prefix(kind: WorkloadKind, scratch: &mut FrameScratch) {
    let prefix: &[u8] = match kind {
        WorkloadKind::TextHeavyDesktop => b"F:",
        WorkloadKind::ScrollingList => b"R:",
        WorkloadKind::ImageGrid => b"S:",
    };
    scratch.text_buffer.extend_from_slice(prefix);
}

#[inline]
fn write_u64_4digits_in_place(dst: &mut [u8], mut val: u64) {
    for idx in (0..4).rev() {
        dst[idx] = b'0' + (val % 10) as u8;
        val /= 10;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incremental_redraw_matches_full_redraw_pixel_for_pixel_on_compact_canvases() {
        // Compact canvas <= 320x240 keeps debug T1 test execution well under 1 second.
        let compact = Resolution::Custom(240, 180);
        for kind in WorkloadKind::ALL {
            for scale in ScaleFactor::ALL {
                let inc_cfg = WorkloadConfig::new(kind, compact, scale, RedrawMode::Incremental);
                let full_cfg = WorkloadConfig::new(kind, compact, scale, RedrawMode::FullRedraw);

                let mut inc_scratch = FrameScratch::with_canvas(inc_cfg.width, inc_cfg.height);
                let mut inc_prof = FrameProfiler::with_capacity(8);
                let mut inc_driver = FrameDriver::new(inc_cfg);

                // Warm up frame 0 (full) then advance frames 1..=3 incrementally.
                for f in 0u64..=3 {
                    let sample = inc_driver
                        .render_frame(f, &mut inc_scratch, &mut inc_prof)
                        .expect("incremental frame");
                    if f > 0 {
                        assert!(
                            sample.damage_fraction > 0.0 && sample.damage_fraction <= 0.05,
                            "{kind:?} @ {scale:?} frame {f}: damage_fraction={} exceeded 5%",
                            sample.damage_fraction
                        );
                    }
                }

                // Render frame 3 directly from scratch using FullRedraw.
                let mut full_scratch = FrameScratch::with_canvas(full_cfg.width, full_cfg.height);
                let mut full_prof = FrameProfiler::with_capacity(2);
                let mut full_driver = FrameDriver::new(full_cfg);
                full_driver
                    .render_frame(3, &mut full_scratch, &mut full_prof)
                    .expect("full frame");

                assert_eq!(
                    inc_scratch.scanout_bgrx8.as_slice(),
                    full_scratch.scanout_bgrx8.as_slice(),
                    "pixel mismatch between Incremental and FullRedraw for {kind:?} @ {scale:?}"
                );
            }
        }
    }

    #[test]
    fn all_three_workloads_hit_zero_tracked_steady_state_allocs_and_all_five_phases() {
        let compact = Resolution::Custom(240, 180);
        for kind in WorkloadKind::ALL {
            for mode in RedrawMode::ALL {
                let cfg = WorkloadConfig::new(kind, compact, ScaleFactor::OnePointFive, mode);
                let summary = FrameDriver::run_benchmark(cfg, 2, 5).expect("benchmark");
                assert_eq!(summary.frames, 5);
                assert!(
                    summary.is_zero_alloc_steady_state(),
                    "{kind:?} ({mode:?}) had steady-state allocs: {} stable={}",
                    summary.total_allocs,
                    summary.all_capacity_stable
                );
                for phase in Phase::ALL {
                    assert_eq!(summary.phase(phase).count, 5);
                }
                if mode == RedrawMode::Incremental {
                    assert!(
                        summary.max_damage_fraction > 0.0 && summary.max_damage_fraction <= 0.05,
                        "{kind:?} incremental damage={}",
                        summary.max_damage_fraction
                    );
                } else {
                    assert!(
                        (summary.mean_damage_fraction - 1.0).abs() < 1e-9,
                        "{kind:?} full redraw expected 100% damage"
                    );
                }
            }
        }
    }

    #[test]
    fn negative_live_workload_scratch_growth_fails_zero_alloc_gate() {
        let cfg = WorkloadConfig::new(
            WorkloadKind::TextHeavyDesktop,
            Resolution::Custom(160, 120),
            ScaleFactor::One,
            RedrawMode::Incremental,
        );
        let mut scratch = FrameScratch::with_canvas(cfg.width, cfg.height);
        let mut prof = FrameProfiler::with_capacity(8);
        let mut driver = FrameDriver::new(cfg);

        // Warm up 2 frames.
        driver.render_frame(0, &mut scratch, &mut prof).unwrap();
        driver.render_frame(1, &mut scratch, &mut prof).unwrap();
        prof.clear();

        // Confirm steady-state frame passes zero-alloc check.
        let ok_sample = driver.render_frame(2, &mut scratch, &mut prof).unwrap();
        assert!(ok_sample.total_allocs.is_zero() && ok_sample.capacity_stable);

        // Deliberately inject a scratch growth inside a profiled frame (P12 negative test).
        let caps_before = scratch.capacity_snapshot();
        let stats_before = scratch.stats();
        let extra = scratch.layout_nodes.capacity() + 32;
        scratch.layout_nodes.reserve(extra);
        let err = FrameScratch::verify_steady_state(
            stats_before,
            scratch.stats(),
            &caps_before,
            &scratch.capacity_snapshot(),
        )
        .expect_err("deliberate layout_nodes growth must fail steady-state gate");
        assert!(err.delta.reallocs >= 1);
        assert!(err.delta.bytes_grown > 0);
        assert_eq!(
            err.grown_collection.map(|(n, _, _)| n),
            Some("layout_nodes")
        );
    }

    #[test]
    fn full_resolution_18_cell_matrix_geometry_scaling_and_damage_invariants() {
        // Exercises all 1080p/1440p x 1.0x/1.5x/2.0x x 3 workloads geometry & command-stream math
        // without multi-megapixel debug rasterization so T1 stays fast.
        let mut combinations = 0usize;
        for res in Resolution::BENCHMARK_ALL {
            for scale in ScaleFactor::ALL {
                for kind in WorkloadKind::ALL {
                    combinations += 1;
                    let full_cfg = WorkloadConfig::new(kind, res, scale, RedrawMode::FullRedraw);
                    let inc_cfg = WorkloadConfig::new(kind, res, scale, RedrawMode::Incremental);

                    let full = FrameDriver::dry_run_geometry_and_stream(full_cfg, 5)
                        .expect("full dry run");
                    let inc =
                        FrameDriver::dry_run_geometry_and_stream(inc_cfg, 5).expect("inc dry run");

                    assert_eq!(
                        full.content_hash, inc.content_hash,
                        "stream hash diverged between full & incremental for {kind:?} {res:?} {scale:?}"
                    );
                    assert_eq!(full.commands, inc.commands);
                    assert_eq!(full.layout_nodes, inc.layout_nodes);
                    assert!(full.commands > 10);
                    assert!((full.damage_fraction - 1.0).abs() < 1e-9);
                    assert!(
                        inc.touched_nodes * 20 <= inc.layout_nodes.max(60),
                        "{kind:?} {res:?} {scale:?} touched {} / {} nodes",
                        inc.touched_nodes,
                        inc.layout_nodes
                    );

                    // Sweep a multi-frame cycle to catch any frame-dependent damage coalescing spikes.
                    let mut scratch = FrameScratch::new();
                    let mut driver = FrameDriver::new(inc_cfg);
                    let canvas = inc_cfg.canvas_rect();
                    driver.build_full_layout(0, &mut scratch);
                    scratch.command_stream.set_full_damage(canvas);
                    driver
                        .atlas
                        .ensure_warmed(scale, &mut scratch.glyph_atlas_pixels);
                    driver.shape_and_record_full(&mut scratch);
                    driver.initialized = true;
                    driver.prev_cursor_rect = driver.overlay_for_frame(0).cursor_rect;
                    for frame in 1u64..=64 {
                        let overlay = driver.overlay_for_frame(frame);
                        driver.apply_incremental_layout(frame, &mut scratch, overlay.cursor_rect);
                        driver.prev_cursor_rect = overlay.cursor_rect;
                        let dmg_px = exact_union_area(scratch.compositor_damage.as_slice());
                        let dmg_frac = (dmg_px as f64) / (inc_cfg.canvas_pixels() as f64);
                        assert!(
                            dmg_frac > 0.0 && dmg_frac <= 0.05,
                            "{kind:?} {res:?} {scale:?} frame {frame} incremental damage={:.4}% > 5%",
                            dmg_frac * 100.0
                        );
                    }
                }
            }
        }
        assert_eq!(combinations, 18);
    }
}
