// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Deterministic CPU & allocation workload for host-portable count gating (ADR-019, ADR-024).
//!
//! Observes ZERO wall-clock time and ZERO ambient randomness: identical input
//! `iters` produces the exact same `checksum`, `ops_completed`, `ring_transfers`,
//! and `bytes_processed` on every machine, and gives `valgrind --tool=callgrind`
//! (instruction count) and `valgrind --tool=dhat` (real heap allocation blocks
//! and bytes, including zero-allocation enforcement for `run_ring_hot_loop`) a
//! stable, reproducible target without requiring `unsafe impl GlobalAlloc`.

use std::collections::BTreeMap;
use std::hint::black_box;

use crate::claim::{
    BaselineProfile, CLAIM_SCHEMA_VERSION, ClaimEntry, ClaimStatus, ClaimSuite, MetricDirection,
    MetricKind,
};
use crate::machine::{MachineIdentity, TuningMetadata};
use crate::stats::Distribution;

pub const DEFAULT_DET_ITERS: u64 = 4_096;
const RING_CAPACITY: usize = 256;
const QUANTILE_SAMPLES: usize = 1_024;
const FIXED_SEED: u64 = 0x5011_7040_cafe_babe;

/// Fixed-capacity SPSC ring buffer mirroring ADR-004 index semantics (zero heap allocs in hot loop).
struct FixedRing {
    slots: [u64; RING_CAPACITY],
    head: usize,
    tail: usize,
}

impl FixedRing {
    const fn new() -> Self {
        Self {
            slots: [0u64; RING_CAPACITY],
            head: 0,
            tail: 0,
        }
    }

    #[inline]
    fn push(&mut self, val: u64) -> bool {
        let next = (self.tail + 1) & (RING_CAPACITY - 1);
        if next == self.head {
            return false;
        }
        self.slots[self.tail] = val;
        self.tail = next;
        true
    }

    #[inline]
    fn pop(&mut self) -> Option<u64> {
        if self.head == self.tail {
            return None;
        }
        let val = self.slots[self.head];
        self.head = (self.head + 1) & (RING_CAPACITY - 1);
        Some(val)
    }
}

#[inline]
fn xorshift64(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

/// Deterministic counts emitted by `run_det_workload`.
///
/// Heap allocation counts are measured externally by `valgrind --tool=dhat` in
/// `tools/scripts/bench.py --count-gate` because `soliton-bench` inherits
/// workspace `#![forbid(unsafe_code)]` and cannot install an `unsafe impl GlobalAlloc`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetWorkloadReport {
    pub iters: u64,
    pub checksum: u64,
    pub ops_completed: u64,
    pub ring_transfers: u64,
    pub bytes_processed: u64,
}

impl DetWorkloadReport {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"iters\": {}, \"checksum\": {}, \"ops_completed\": {}, \"ring_transfers\": {}, \"bytes_processed\": {}}}",
            self.iters,
            self.checksum,
            self.ops_completed,
            self.ring_transfers,
            self.bytes_processed,
        )
    }

    /// Convert deterministic count metrics into ADR-019 host-portable `Count` claim entries.
    pub fn to_claim_entries(&self) -> Vec<ClaimEntry> {
        let make = |id: &str, workload: &str, val: u64, unit: &str| ClaimEntry {
            id: id.into(),
            workload: workload.into(),
            budget_ref: "det_count_gate".into(),
            metric_kind: MetricKind::Count,
            direction: MetricDirection::LowerIsBetter,
            status: ClaimStatus::Ok,
            reason: String::new(),
            distribution: Distribution {
                samples: 1,
                min: val as f64,
                p50: val as f64,
                p95: val as f64,
                p99: val as f64,
                max: val as f64,
                mean: val as f64,
                unit: unit.into(),
            },
            reproduce: format!(
                "cargo run --release -p soliton-bench -- det-workload --iters {} --json",
                self.iters
            ),
        };
        vec![
            make(
                "det_ring_transfers",
                "Deterministic SPSC ring transfers completed",
                self.ring_transfers,
                "transfers",
            ),
            make(
                "det_ops_completed",
                "Deterministic workload total operations completed",
                self.ops_completed,
                "ops",
            ),
            make(
                "det_bytes_processed",
                "Deterministic ring + claim TOML bytes processed",
                self.bytes_processed,
                "bytes",
            ),
        ]
    }
}

/// Phase 1: Fixed-capacity SPSC ring transfers.
///
/// Kept `#[inline(never)]` so `valgrind --tool=dhat` attributes any accidental
/// heap allocation inside this hot loop directly to `run_ring_hot_loop`.
#[inline(never)]
fn run_ring_hot_loop(iters: u64, rng: &mut u64) -> Result<(u64, u64, u64, u64), String> {
    let iters = black_box(iters);
    let mut ring = FixedRing::new();
    let mut checksum: u64 = 0;
    let mut ring_transfers: u64 = 0;
    let mut ops_completed: u64 = 0;
    let mut bytes_processed: u64 = 0;

    let batch = 64u64;
    let mut remaining = iters;
    while remaining > 0 {
        let n = remaining.min(batch);
        for _ in 0..n {
            let v = xorshift64(rng);
            let pushed = ring.push(v);
            debug_assert!(pushed);
            ops_completed += 1;
        }
        for _ in 0..n {
            let v = ring.pop().ok_or_else(|| "ring underflow".to_string())?;
            checksum = checksum.wrapping_mul(6364136223846793005).wrapping_add(v);
            ring_transfers += 1;
            bytes_processed += 8;
            ops_completed += 1;
        }
        remaining -= n;
    }

    Ok(black_box((
        checksum,
        ring_transfers,
        ops_completed,
        bytes_processed,
    )))
}

/// Execute the deterministic CPU/allocation workload with zero ambient time or randomness.
///
/// Kept `#[inline(never)]` so `valgrind --tool=dhat` attributes workload heap
/// allocations directly to `run_det_workload`.
#[inline(never)]
pub fn run_det_workload(iters: u64) -> Result<DetWorkloadReport, String> {
    let iters = iters.max(1);
    let mut rng = FIXED_SEED;

    // Phase 1: Fixed-capacity SPSC ring transfers — zero heap allocations inside hot loop.
    let (mut checksum, ring_transfers, mut ops_completed, mut bytes_processed) =
        run_ring_hot_loop(iters, &mut rng)?;

    // Phase 2: Deterministic quantile distribution over 1,024 synthetic samples.
    let mut sample_buf = Vec::with_capacity(QUANTILE_SAMPLES);
    for _ in 0..QUANTILE_SAMPLES {
        let v = (xorshift64(&mut rng) % 100_000) as f64 / 100.0;
        sample_buf.push(v);
        ops_completed += 1;
    }
    let dist = Distribution::from_samples(&sample_buf, "ns")?;
    checksum ^= dist.p50.to_bits() ^ dist.p95.to_bits() ^ dist.p99.to_bits();
    bytes_processed += (QUANTILE_SAMPLES * 8) as u64;

    // Phase 3: Deterministic ClaimSuite TOML serialize + parse round-trip.
    let fixture = build_det_fixture(dist);
    let toml_text = fixture.to_toml();
    let parsed = ClaimSuite::from_toml(&toml_text)?;
    if parsed != fixture {
        return Err("deterministic TOML round-trip mismatch".into());
    }
    bytes_processed += (toml_text.len() * 2) as u64;
    ops_completed += parsed.claims.len() as u64;
    checksum ^= (toml_text.len() as u64).rotate_left(17);

    black_box(checksum);

    Ok(DetWorkloadReport {
        iters,
        checksum,
        ops_completed,
        ring_transfers,
        bytes_processed,
    })
}

fn build_det_fixture(dist: Distribution) -> ClaimSuite {
    let mut extra_sysctls = BTreeMap::new();
    extra_sysctls.insert("kernel.randomize_va_space".into(), "2".into());
    ClaimSuite {
        schema_version: CLAIM_SCHEMA_VERSION,
        captured_utc: "2026-12-01T00:00:00Z".into(),
        git_commit: "0000000".into(),
        profile: BaselineProfile::LinuxDefault,
        machine: MachineIdentity {
            hostname: "det-fixture".into(),
            cpu_model: "Deterministic Fixture CPU".into(),
            logical_cores: 4,
            physical_cores: 2,
            ram_mib: 4096,
            kernel: "Linux fixture".into(),
            os: "linux".into(),
            arch: "x86_64".into(),
        },
        tuning: TuningMetadata {
            cpu_affinity: "0-3".into(),
            process_priority: "nice=0".into(),
            io_mode: "buffered".into(),
            net_mode: "default".into(),
            perf_event_paranoid: "0".into(),
            cpu_governor: "performance".into(),
            mitigations: "mitigated=0, not_affected=0, vulnerable=0, other=0".into(),
            transparent_hugepage: "madvise".into(),
            extra_sysctls,
        },
        reproduce: "soliton-bench det-workload --iters 4096 --json".into(),
        claims: vec![ClaimEntry {
            id: "det_synthetic".into(),
            workload: "Deterministic quantile fixture".into(),
            budget_ref: "det_count_gate".into(),
            metric_kind: MetricKind::Count,
            direction: MetricDirection::LowerIsBetter,
            status: ClaimStatus::Ok,
            reason: String::new(),
            distribution: dist,
            reproduce: "soliton-bench det-workload --iters 4096 --json".into(),
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn det_workload_is_bit_for_bit_reproducible() {
        let a = run_det_workload(DEFAULT_DET_ITERS).expect("run A");
        let b = run_det_workload(DEFAULT_DET_ITERS).expect("run B");
        assert_eq!(a, b);
        assert_eq!(a.ring_transfers, DEFAULT_DET_ITERS);
        assert_eq!(a.ops_completed, DEFAULT_DET_ITERS * 2 + 1_024 + 1);
        assert!(a.bytes_processed > DEFAULT_DET_ITERS * 8);
        assert_eq!(a.to_claim_entries().len(), 3);
    }
}
