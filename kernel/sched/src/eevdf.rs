// SPDX-License-Identifier: Apache-2.0 OR MIT
//! The EEVDF arithmetic (ADR-007): virtual eligible time, virtual deadline
//! and lag, in weight-normalized integer units.
//!
//! Model (documented so the M1.7 simulator can step it): a task's *virtual
//! runtime* `v` accrues at `WEIGHT_BASE / weight` per tick run, so heavier
//! tasks move slower through virtual time. The queue's virtual time is the
//! weighted average `avg` of its tasks' `v`; a task's *lag* in virtual units
//! is `avg - v` — positive means the task is owed service (eligible), negative
//! means it is a debtor (ineligible). *Eligible time* `ve` and *virtual
//! deadline* `vd` live in virtual units:
//!
//! - `ve(v) = v` compared against `avg` — a task is eligible exactly when
//!   `v <= avg`, i.e. lag >= 0;
//! - `vd(v, slice, weight) = v + slice * WEIGHT_BASE / weight` — the heavier
//!   the task or the shorter the requested slice, the smaller the deadline
//!   increment and the sooner the task runs (latency sensitivity with
//!   fairness, the EEVDF bargain).
//!
//! All arithmetic is integer and saturating; ties break by task id — no
//! floats, no randomness in the ordering (invariant I6).

/// Weight of the reference task — the unit of virtual time.
pub const WEIGHT_BASE: u32 = 1024;

/// Lag in virtual units: `avg - v`. Positive = owed (eligible); negative =
/// debtor (ineligible).
#[must_use]
pub const fn lag_units(vruntime: i64, avg_vruntime: i64) -> i64 {
    // Saturating subtraction keeps the arithmetic total (no wraparound — I6).
    avg_vruntime.saturating_sub(vruntime)
}

/// Eligibility: `v <= avg` (non-negative lag).
#[must_use]
pub const fn is_eligible(vruntime: i64, avg_vruntime: i64) -> bool {
    vruntime <= avg_vruntime
}

/// Virtual deadline increment for a `slice`-tick request at `weight`:
/// `slice * WEIGHT_BASE / weight`, saturating.
#[must_use]
pub const fn deadline_increment(slice: u64, weight: u32) -> i64 {
    let clamped = if weight == 0 { 1 } else { weight };
    let increment = slice as i128 * WEIGHT_BASE as i128 / clamped as i128;
    if increment > i64::MAX as i128 {
        i64::MAX
    } else if increment < i64::MIN as i128 {
        i64::MIN
    } else {
        increment as i64
    }
}

/// The full ordering key of a task in its queue: `(virtual deadline,
/// virtual runtime, id)` — pick order among eligible tasks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EevdfKey {
    /// Virtual deadline: smaller runs first.
    pub virtual_deadline: i64,
    /// Virtual runtime: the lag tie-break (older debt first).
    pub vruntime: i64,
    /// Identity: the final deterministic tie-break.
    pub id: u64,
}

/// Compute the ordering key for a task.
#[must_use]
pub const fn key(vruntime: i64, slice: u64, weight: u32, id: u64) -> EevdfKey {
    EevdfKey {
        virtual_deadline: vruntime.saturating_add(deadline_increment(slice, weight)),
        vruntime,
        id,
    }
}

/// The weighted average virtual runtime of a queue — its virtual time `avg`.
/// `entries` are `(vruntime, weight)` pairs; an empty queue has no virtual
/// time (0). Saturating i128 accumulation keeps the mean total.
#[must_use]
pub const fn weighted_avg(entries: &[(i64, u32)]) -> i64 {
    if entries.is_empty() {
        return 0;
    }
    let mut total_weight: i128 = 0;
    let mut weighted: i128 = 0;
    let mut i = 0;
    while i < entries.len() {
        let (v, w) = entries[i];
        weighted += v as i128 * w as i128;
        total_weight += w as i128;
        i += 1;
    }
    if total_weight == 0 {
        return 0;
    }
    let avg = weighted / total_weight;
    if avg > i64::MAX as i128 {
        i64::MAX
    } else if avg < i64::MIN as i128 {
        i64::MIN
    } else {
        avg as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lag_signs_match_eligibility() {
        // Owed service: v behind the average → positive lag → eligible.
        assert!(lag_units(100, 150) > 0);
        assert!(is_eligible(100, 150));
        // Debtor: v ahead of the average → negative lag → ineligible.
        assert!(lag_units(200, 150) < 0);
        assert!(!is_eligible(200, 150));
        // Exactly caught up: eligible (lag 0 — the fair share boundary).
        assert_eq!(lag_units(150, 150), 0);
        assert!(is_eligible(150, 150));
    }

    #[test]
    fn heavier_weights_shorten_deadlines() {
        let heavy = deadline_increment(1000, 4096);
        let base = deadline_increment(1000, WEIGHT_BASE);
        let light = deadline_increment(1000, 256);
        assert!(heavy < base, "weight 4096 must run sooner than 1024");
        assert!(base < light, "weight 1024 must run sooner than 256");
        // Exact ratio: double the weight, half the increment.
        assert_eq!(deadline_increment(1024, 2048), 512);
        assert_eq!(deadline_increment(1024, 512), 2048);
    }

    #[test]
    fn shorter_slices_shorten_deadlines() {
        let tight = deadline_increment(250, WEIGHT_BASE);
        let loose = deadline_increment(1000, WEIGHT_BASE);
        assert!(
            tight < loose,
            "a 250-tick request beats a 1000-tick request"
        );
        // The edos E8 scenario: a latency-sensitive 250 µs request must
        // surface well before a default 1 ms slice.
        let tight_key = key(1000, 250, WEIGHT_BASE, 1);
        let loose_key = key(1000, 1000, WEIGHT_BASE, 2);
        assert!(tight_key < loose_key);
    }

    #[test]
    fn key_orders_by_deadline_then_runtime_then_id() {
        let a = key(100, 100, WEIGHT_BASE, 1);
        let b = key(100, 100, WEIGHT_BASE, 2);
        assert!(a < b, "equal deadline and vruntime: smaller id first");

        let older = key(50, 100, WEIGHT_BASE, 9);
        let newer = key(100, 100, WEIGHT_BASE, 1);
        assert!(
            older < newer,
            "older debt (smaller vruntime) wins the tie-break"
        );

        let urgent = key(100, 10, WEIGHT_BASE, 5);
        let patient = key(90, 1000, WEIGHT_BASE, 1);
        assert!(
            urgent < patient,
            "deadline dominates the vruntime tie-break"
        );
    }

    #[test]
    fn weighted_avg_is_the_weighted_mean_and_total_for_extremes() {
        // Two equal-weight tasks at 0 and 2: mean 1.
        assert_eq!(weighted_avg(&[(0, WEIGHT_BASE), (2, WEIGHT_BASE)]), 1);
        // Weights matter: (0, w=3) and (2, w=1) → (0*3 + 2*1)/4 = 0.5 → 0.
        assert_eq!(weighted_avg(&[(0, 3), (2, 1)]), 0);
        // Empty and zero-weight queues have no virtual time.
        assert_eq!(weighted_avg(&[]), 0);
        assert_eq!(weighted_avg(&[(5, 0)]), 0);
        // Saturation, not wraparound.
        assert_eq!(weighted_avg(&[(i64::MAX, 1), (i64::MAX, 1)]), i64::MAX);
    }

    #[test]
    fn zero_weight_is_clamped_not_divided_by() {
        // A zero weight would divide by zero; it is clamped to 1.
        assert_eq!(deadline_increment(1024, 0), 1024 * i64::from(WEIGHT_BASE));
    }

    #[test]
    fn deadline_increment_saturates_instead_of_overflowing() {
        assert_eq!(deadline_increment(u64::MAX, 1), i64::MAX);
        assert_eq!(
            key(i64::MAX, u64::MAX, 1, 1).virtual_deadline,
            i64::MAX,
            "saturating key, not a wrapped one"
        );
    }
}
