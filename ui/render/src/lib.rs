// SPDX-License-Identifier: Apache-2.0 OR MIT
//! The command stream, frame-phase profiler, tracked scratch allocator, and CPU back ends.
//!
//! Owns: the [`CommandStream`] trait (`record`, `validate`, `replay`, damage regions),
//! the 5-phase [`FrameProfiler`] (`layout`, `shaping`, `raster`, `composite`, `present`),
//! the 100%-safe [`FrameScratch`] tracked scratch/buffer-pool allocation counter,
//! the M0 pure-Rust software baseline, and (at M3/M5) the `vello_cpu` and `vello_gpu`
//! back ends, glyph atlas, and damage regions.
//!
//! Must not: know what a widget is, use `unsafe` (`unsafe_code = "forbid"` per ADR-001),
//! allocate in tracked scratch pools on a steady-state frame (`R-UI-2`), or let a back end
//! leak into a caller (`R-UI-1`).

pub mod command;
pub mod font;
pub mod geometry;
pub mod profiler;
pub mod scratch;
pub mod software;
pub mod workloads;

pub use command::{
    CommandBackend, CommandStream, DrawCommand, MAX_CLIP_DEPTH, ReplayReport,
    RetainedCommandStream, ValidatedStream, ValidationError, ValidationLimits,
};
pub use font::{ASCII_FIRST, ASCII_LAST, FONT_8X8, GLYPH_COUNT, GlyphAtlas, shape_line_run};
pub use geometry::{
    PremulRgba8, RectI32, ScaleFactor, coalesce_damage_into, div255_round, exact_union_area,
};
pub use profiler::{ActiveFrame, FrameProfiler, FrameSample, Phase, PhaseSummary, ProfileSummary};
pub use scratch::{
    AllocStats, CapacitySnapshot, CollectionCapacity, FrameScratch, GlyphRun, LayoutNode,
    LayoutRole, SteadyStateAllocError, TRACKED_COLLECTION_COUNT, TrackedVec,
};
pub use software::{
    BufferError, ImageData, ImageStore, OverlaySpec, RasterResources, SoftwareBackend,
    composite_damage, present_damage,
};
pub use workloads::{
    FrameDriver, GeometryDryRun, RedrawMode, Resolution, WorkloadConfig, WorkloadKind,
};

/// Declared architectural or measurement gap recorded as a code constant (ADR-020).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeclaredGap {
    pub id: &'static str,
    pub milestone: &'static str,
    pub summary: &'static str,
    pub closure_criterion: &'static str,
}

/// Explicitly declared M0.3 gaps (ADR-020), mirrored in `ui/render/BENCHMARKS.md`.
pub const M0_DECLARED_GAPS: &[DeclaredGap] = &[
    DeclaredGap {
        id: "M0.3-GAP-1",
        milestone: "M3",
        summary: "Comparative host benchmark runs against external crates (`vello_cpu`, `tiny-skia`, Skia CPU, Blend2D) await external dependency unlock at M3; M0.3 measures the pure-Rust zero-dependency baseline and cites Study 14 separately.",
        closure_criterion: "Run the identical 18-cell matrix through `vello_cpu` behind `CommandBackend` once external crates unlock at M3 and record A/B deltas on the named measurement host.",
    },
    DeclaredGap {
        id: "M0.3-GAP-2",
        milestone: "M3-M4",
        summary: "Process-wide global-allocator zero-alloc enforcement (catching untracked transient `Vec::new()`/`Box`/`String` allocations bypassing `FrameScratch`) is deferred because `ui/render` forbids `unsafe` (`unsafe impl GlobalAlloc` is prohibited by ADR-001).",
        closure_criterion: "Gate steady-state desktop frames with RTSan (`-Zsanitizer=realtime`) or Valgrind DHAT per `docs/plan/22-dev-workflow.md:48,99`.",
    },
];
