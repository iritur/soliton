// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Five-phase UI frame profiler (`layout`, `shaping`, `raster`, `composite`, `present`)
//! with tracked scratch allocation deltas and `min/p50/p95/p99/max` distributions
//! (`docs/plan/19-ui-library.md` §9, `docs/plan/21-roadmap.md` M0.3).

use std::time::Instant;

use crate::command::ReplayReport;
use crate::scratch::{AllocStats, CapacitySnapshot, FrameScratch, TrackedVec};

/// The five canonical UI frame phases measured by Soliton (`docs/plan/19-ui-library.md` §9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum Phase {
    Layout = 0,
    Shaping = 1,
    Raster = 2,
    Composite = 3,
    Present = 4,
}

impl Phase {
    /// Number of canonical frame phases.
    pub const COUNT: usize = 5;

    /// All five phases in frame execution order.
    pub const ALL: [Self; Self::COUNT] = [
        Self::Layout,
        Self::Shaping,
        Self::Raster,
        Self::Composite,
        Self::Present,
    ];

    /// Zero-based phase array index.
    #[inline]
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Lowercase metric name used in logs and benchmark tables.
    #[inline]
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Layout => "layout",
            Self::Shaping => "shaping",
            Self::Raster => "raster",
            Self::Composite => "composite",
            Self::Present => "present",
        }
    }
}

/// Complete timing, damage, and tracked allocation sample for a single rendered frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameSample {
    pub frame_index: u64,
    pub phase_ns: [u64; Phase::COUNT],
    pub total_ns: u64,
    pub phase_allocs: [AllocStats; Phase::COUNT],
    pub total_allocs: AllocStats,
    pub damage_pixels: u64,
    pub canvas_pixels: u64,
    pub damage_fraction: f64,
    pub commands_executed: usize,
    pub commands_culled: usize,
    pub capacity_stable: bool,
}

impl FrameSample {
    /// Returns the duration in nanoseconds recorded for `phase`.
    #[inline]
    #[must_use]
    pub const fn phase_duration_ns(&self, phase: Phase) -> u64 {
        self.phase_ns[phase.index()]
    }

    /// Returns the tracked allocation delta recorded for `phase`.
    #[inline]
    #[must_use]
    pub const fn phase_alloc_delta(&self, phase: Phase) -> AllocStats {
        self.phase_allocs[phase.index()]
    }
}

/// Distribution summary (`min/p50/p95/p99/max` + `mean`) in nanoseconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseSummary {
    pub count: usize,
    pub min_ns: u64,
    pub p50_ns: u64,
    pub p95_ns: u64,
    pub p99_ns: u64,
    pub max_ns: u64,
    pub mean_ns: f64,
}

impl PhaseSummary {
    /// Empty summary for zero samples.
    pub const EMPTY: Self = Self {
        count: 0,
        min_ns: 0,
        p50_ns: 0,
        p95_ns: 0,
        p99_ns: 0,
        max_ns: 0,
        mean_ns: 0.0,
    };

    /// Computes exact nearest-rank percentiles from an unsorted slice of nanosecond timings.
    #[must_use]
    pub fn from_samples(samples: &[u64]) -> Self {
        if samples.is_empty() {
            return Self::EMPTY;
        }
        let mut sorted = samples.to_vec();
        sorted.sort_unstable();
        Self::from_sorted(&sorted)
    }

    /// Computes summary statistics from a non-empty sorted slice of nanosecond timings.
    #[must_use]
    pub fn from_sorted(sorted: &[u64]) -> Self {
        if sorted.is_empty() {
            return Self::EMPTY;
        }
        let n = sorted.len();
        let sum: u128 = sorted.iter().map(|&v| v as u128).sum();
        Self {
            count: n,
            min_ns: sorted[0],
            p50_ns: percentile_nearest_rank(sorted, 50, 100),
            p95_ns: percentile_nearest_rank(sorted, 95, 100),
            p99_ns: percentile_nearest_rank(sorted, 99, 100),
            max_ns: sorted[n - 1],
            mean_ns: (sum as f64) / (n as f64),
        }
    }

    /// Convenience conversion of `p50_ns` to milliseconds.
    #[inline]
    #[must_use]
    pub fn p50_ms(&self) -> f64 {
        self.p50_ns as f64 / 1_000_000.0
    }

    /// Convenience conversion of `p95_ns` to milliseconds.
    #[inline]
    #[must_use]
    pub fn p95_ms(&self) -> f64 {
        self.p95_ns as f64 / 1_000_000.0
    }

    /// Convenience conversion of `p99_ns` to milliseconds.
    #[inline]
    #[must_use]
    pub fn p99_ms(&self) -> f64 {
        self.p99_ns as f64 / 1_000_000.0
    }

    /// Convenience conversion of `min_ns` to milliseconds.
    #[inline]
    #[must_use]
    pub fn min_ms(&self) -> f64 {
        self.min_ns as f64 / 1_000_000.0
    }

    /// Convenience conversion of `max_ns` to milliseconds.
    #[inline]
    #[must_use]
    pub fn max_ms(&self) -> f64 {
        self.max_ns as f64 / 1_000_000.0
    }
}

/// Deterministic nearest-rank quantile (`num / den`) on a non-empty ascending slice.
#[inline]
#[must_use]
pub const fn percentile_nearest_rank(sorted: &[u64], num: usize, den: usize) -> u64 {
    let n = sorted.len();
    let rank = (n * num).div_ceil(den);
    let idx = if rank == 0 {
        0
    } else if rank >= n {
        n - 1
    } else {
        rank - 1
    };
    sorted[idx]
}

/// Aggregated multi-frame summary produced by [`FrameProfiler::summarize`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProfileSummary {
    pub frames: usize,
    pub phases: [PhaseSummary; Phase::COUNT],
    pub total: PhaseSummary,
    pub mean_damage_fraction: f64,
    pub max_damage_fraction: f64,
    pub phase_allocs: [AllocStats; Phase::COUNT],
    pub total_allocs: AllocStats,
    pub all_capacity_stable: bool,
}

impl ProfileSummary {
    /// Returns the distribution for `phase`.
    #[inline]
    #[must_use]
    pub const fn phase(&self, phase: Phase) -> PhaseSummary {
        self.phases[phase.index()]
    }

    /// Returns `true` iff every recorded frame incurred 0 tracked scratch allocations
    /// and kept every tracked collection capacity stable (`R-UI-2`).
    #[inline]
    #[must_use]
    pub const fn is_zero_alloc_steady_state(&self) -> bool {
        self.frames > 0 && self.total_allocs.is_zero() && self.all_capacity_stable
    }
}

/// In-progress frame timing & scratch-allocation measurement handle.
#[derive(Debug)]
pub struct ActiveFrame {
    frame_index: u64,
    canvas_pixels: u64,
    frame_allocs_start: AllocStats,
    caps_start: CapacitySnapshot,
    phase_ns: [u64; Phase::COUNT],
    phase_allocs: [AllocStats; Phase::COUNT],
    phase_recorded: [bool; Phase::COUNT],
}

impl ActiveFrame {
    /// Executes closure `f` for `phase`, recording exact monotonic nanoseconds and
    /// tracked [`FrameScratch`] allocation deltas for that phase.
    pub fn measure_phase<R, F>(&mut self, phase: Phase, scratch: &mut FrameScratch, f: F) -> R
    where
        F: FnOnce(&mut FrameScratch) -> R,
    {
        let alloc_before = scratch.stats();
        let t0 = Instant::now();
        let out = f(scratch);
        let elapsed_ns = t0.elapsed().as_nanos().min(u64::MAX as u128) as u64;
        let alloc_after = scratch.stats();

        let idx = phase.index();
        self.phase_ns[idx] = self.phase_ns[idx].saturating_add(elapsed_ns);
        self.phase_allocs[idx] = self.phase_allocs[idx].add(alloc_after.delta_since(alloc_before));
        self.phase_recorded[idx] = true;
        out
    }

    /// Returns `true` iff all five phases were measured on this frame.
    #[inline]
    #[must_use]
    pub const fn all_phases_recorded(&self) -> bool {
        self.phase_recorded[0]
            && self.phase_recorded[1]
            && self.phase_recorded[2]
            && self.phase_recorded[3]
            && self.phase_recorded[4]
    }

    /// Finalizes the frame, audits capacity stability, and appends the sample to `profiler`.
    pub fn finish(
        self,
        profiler: &mut FrameProfiler,
        scratch: &FrameScratch,
        damage_pixels: u64,
        report: ReplayReport,
    ) -> FrameSample {
        let total_ns = self
            .phase_ns
            .iter()
            .fold(0u64, |acc, &ns| acc.saturating_add(ns));
        let total_allocs = scratch.stats().delta_since(self.frame_allocs_start);
        let caps_end = scratch.capacity_snapshot();
        let capacity_stable = self.caps_start.is_stable_with(&caps_end);
        let damage_fraction = if self.canvas_pixels == 0 {
            0.0
        } else {
            (damage_pixels as f64) / (self.canvas_pixels as f64)
        };

        let sample = FrameSample {
            frame_index: self.frame_index,
            phase_ns: self.phase_ns,
            total_ns,
            phase_allocs: self.phase_allocs,
            total_allocs,
            damage_pixels,
            canvas_pixels: self.canvas_pixels,
            damage_fraction,
            commands_executed: report.commands_executed,
            commands_culled: report.commands_culled,
            capacity_stable,
        };
        profiler.record_sample(sample);
        sample
    }
}

/// Pre-allocated collector of per-frame 5-phase timings and allocation counts.
#[derive(Debug)]
pub struct FrameProfiler {
    samples: TrackedVec<FrameSample>,
}

impl FrameProfiler {
    /// Creates a profiler with pre-allocated capacity for `expected_frames` samples
    /// so recording measured frames causes zero profiler reallocations.
    #[must_use]
    pub fn with_capacity(expected_frames: usize) -> Self {
        Self {
            samples: TrackedVec::with_capacity(expected_frames),
        }
    }

    /// Clears recorded samples while preserving backing capacity.
    #[inline]
    pub fn clear(&mut self) {
        self.samples.clear();
    }

    /// Starts measuring a new frame against `scratch`.
    #[must_use]
    pub fn begin_frame(
        &self,
        frame_index: u64,
        canvas_pixels: u64,
        scratch: &FrameScratch,
    ) -> ActiveFrame {
        ActiveFrame {
            frame_index,
            canvas_pixels,
            frame_allocs_start: scratch.stats(),
            caps_start: scratch.capacity_snapshot(),
            phase_ns: [0; Phase::COUNT],
            phase_allocs: [AllocStats::ZERO; Phase::COUNT],
            phase_recorded: [false; Phase::COUNT],
        }
    }

    /// Appends a pre-built sample (useful for deterministic unit tests).
    #[inline]
    pub fn record_sample(&mut self, sample: FrameSample) {
        self.samples.push(sample);
    }

    /// All recorded frame samples.
    #[inline]
    #[must_use]
    pub fn samples(&self) -> &[FrameSample] {
        self.samples.as_slice()
    }

    /// Allocation statistics of the profiler's own sample storage.
    #[inline]
    #[must_use]
    pub const fn storage_stats(&self) -> AllocStats {
        self.samples.stats()
    }

    /// Aggregates `min/p50/p95/p99/max` distributions across all recorded samples.
    #[must_use]
    pub fn summarize(&self) -> ProfileSummary {
        let samples = self.samples.as_slice();
        let n = samples.len();
        if n == 0 {
            return ProfileSummary {
                frames: 0,
                phases: [PhaseSummary::EMPTY; Phase::COUNT],
                total: PhaseSummary::EMPTY,
                mean_damage_fraction: 0.0,
                max_damage_fraction: 0.0,
                phase_allocs: [AllocStats::ZERO; Phase::COUNT],
                total_allocs: AllocStats::ZERO,
                all_capacity_stable: true,
            };
        }

        let mut phase_buf = Vec::with_capacity(n);
        let mut phases = [PhaseSummary::EMPTY; Phase::COUNT];
        let mut phase_allocs = [AllocStats::ZERO; Phase::COUNT];

        for phase in Phase::ALL {
            phase_buf.clear();
            let idx = phase.index();
            for s in samples {
                phase_buf.push(s.phase_ns[idx]);
                phase_allocs[idx] = phase_allocs[idx].add(s.phase_allocs[idx]);
            }
            phase_buf.sort_unstable();
            phases[idx] = PhaseSummary::from_sorted(&phase_buf);
        }

        phase_buf.clear();
        let mut total_allocs = AllocStats::ZERO;
        let mut sum_dmg = 0.0f64;
        let mut max_dmg = 0.0f64;
        let mut all_capacity_stable = true;

        for s in samples {
            phase_buf.push(s.total_ns);
            total_allocs = total_allocs.add(s.total_allocs);
            sum_dmg += s.damage_fraction;
            if s.damage_fraction > max_dmg {
                max_dmg = s.damage_fraction;
            }
            all_capacity_stable &= s.capacity_stable;
        }
        phase_buf.sort_unstable();
        let total = PhaseSummary::from_sorted(&phase_buf);

        ProfileSummary {
            frames: n,
            phases,
            total,
            mean_damage_fraction: sum_dmg / (n as f64),
            max_damage_fraction: max_dmg,
            phase_allocs,
            total_allocs,
            all_capacity_stable,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_follow_nearest_rank_and_monotonicity() {
        let vals: Vec<u64> = (1..=100).map(|v| v * 1_000).collect();
        let summary = PhaseSummary::from_samples(&vals);
        assert_eq!(summary.count, 100);
        assert_eq!(summary.min_ns, 1_000);
        assert_eq!(summary.p50_ns, 50_000);
        assert_eq!(summary.p95_ns, 95_000);
        assert_eq!(summary.p99_ns, 99_000);
        assert_eq!(summary.max_ns, 100_000);
        assert!((summary.mean_ns - 50_500.0).abs() < 1e-6);
    }

    #[test]
    fn profiler_summarizes_all_five_phases_and_detects_alloc_violations() {
        let mut profiler = FrameProfiler::with_capacity(4);
        for i in 0u64..4 {
            let phase_ns = [
                (i + 1) * 100,
                (i + 1) * 200,
                (i + 1) * 500,
                (i + 1) * 300,
                (i + 1) * 400,
            ];
            let total_ns = phase_ns.iter().sum();
            profiler.record_sample(FrameSample {
                frame_index: i,
                phase_ns,
                total_ns,
                phase_allocs: [AllocStats::ZERO; Phase::COUNT],
                total_allocs: AllocStats::ZERO,
                damage_pixels: 100,
                canvas_pixels: 10_000,
                damage_fraction: 0.01,
                commands_executed: 12,
                commands_culled: 4,
                capacity_stable: true,
            });
        }

        let summary = profiler.summarize();
        assert_eq!(summary.frames, 4);
        assert!(summary.is_zero_alloc_steady_state());
        assert_eq!(summary.phase(Phase::Layout).min_ns, 100);
        assert_eq!(summary.phase(Phase::Present).max_ns, 1_600);
        assert_eq!(summary.total.max_ns, 6_000);

        // Recording a frame with a tracked allocation must flip the steady-state check red.
        profiler.record_sample(FrameSample {
            frame_index: 4,
            phase_ns: [10, 10, 10, 10, 10],
            total_ns: 50,
            phase_allocs: [
                AllocStats {
                    allocs: 0,
                    reallocs: 1,
                    bytes_grown: 256,
                },
                AllocStats::ZERO,
                AllocStats::ZERO,
                AllocStats::ZERO,
                AllocStats::ZERO,
            ],
            total_allocs: AllocStats {
                allocs: 0,
                reallocs: 1,
                bytes_grown: 256,
            },
            damage_pixels: 100,
            canvas_pixels: 10_000,
            damage_fraction: 0.01,
            commands_executed: 1,
            commands_culled: 0,
            capacity_stable: false,
        });
        let after = profiler.summarize();
        assert!(!after.is_zero_alloc_steady_state());
        assert_eq!(after.total_allocs.reallocs, 1);
    }
}
