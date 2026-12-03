// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Real-time: refusing EDF admission and downward-only deadline inheritance
//! (ADR-007).
//!
//! Admission is *refusing*, not best-effort: a reservation the arithmetic
//! cannot meet is declined with `ADMISSION_BUDGET_REFUSED` — never granted
//! late. The arithmetic is utilization in basis points of one CPU; the
//! default capacity holds back 5% for the default class, because a real-time
//! reservation that would sit idle must still lend capacity at the lowest
//! priority (architecture §3.5) — an admission that consumes the whole CPU
//! makes that lending impossible.
//!
//! Inheritance flows downward only: a dependent may take a donor's earlier
//! deadline, and nothing here ever changes a task's class — a default task
//! that inherits a real-time deadline is still scheduled as default.

use crate::task::{RtGrant, SchedTask};
use sol_abi::{ADMISSION_BUDGET_REFUSED, ARGUMENT_INVALID_FIELD, INTERNAL_CORRUPT_STATE, SolError};

/// Basis points of one CPU (10_000 = the whole CPU).
const TOTAL_BP: u32 = 10_000;

/// A real-time reservation request: `budget` ticks every `period` ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RtRequest {
    /// Period in ticks.
    period: u64,
    /// Budget in ticks per period (`1 <= budget <= period`).
    budget: u64,
}

impl RtRequest {
    /// Validate a reservation. Refusals: zero budget, or budget beyond the
    /// period (unimplementable utilization) → `ARGUMENT_INVALID_FIELD`
    /// (detail: the budget).
    pub const fn new(period: u64, budget: u64) -> Result<Self, SolError> {
        if budget == 0 || budget > period {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(budget as u32));
        }
        Ok(Self { period, budget })
    }

    /// Utilization in basis points of one CPU.
    #[must_use]
    pub const fn utilization_bp(&self) -> u32 {
        // Widen to u128 so budgets above u64::MAX / TOTAL_BP cannot wrap and
        // bypass admission; `budget <= period` guarantees the quotient <= TOTAL_BP.
        ((self.budget as u128 * TOTAL_BP as u128) / self.period as u128) as u32
    }
}

/// The per-CPU real-time admission arithmetic.
#[derive(Clone, Copy, Debug)]
pub struct RtAdmission {
    capacity_bp: u32,
    used_bp: u32,
}

impl Default for RtAdmission {
    fn default() -> Self {
        Self::new()
    }
}

impl RtAdmission {
    /// Admission holding back the default 5% headroom.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            capacity_bp: TOTAL_BP - 500,
            used_bp: 0,
        }
    }

    /// Override the capacity ceiling (`<= 10_000` bp).
    pub const fn with_capacity_bp(capacity_bp: u32) -> Result<Self, SolError> {
        if capacity_bp > TOTAL_BP {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(capacity_bp));
        }
        Ok(Self {
            capacity_bp,
            used_bp: 0,
        })
    }

    /// Basis points currently reserved.
    #[must_use]
    pub const fn used_bp(&self) -> u32 {
        self.used_bp
    }

    /// Basis points of capacity.
    #[must_use]
    pub const fn capacity_bp(&self) -> u32 {
        self.capacity_bp
    }

    /// Basis points still admissible.
    #[must_use]
    pub const fn remaining_bp(&self) -> u32 {
        self.capacity_bp - self.used_bp
    }

    /// Admit a reservation at `now`: on success the caller builds the task
    /// with [`SchedTask::real_time`] and the returned absolute deadline
    /// (`now + period` — EDF's first job is due one period out).
    ///
    /// Refusals (the refusing class):
    /// - `now + period` overflows `u64` → `ARGUMENT_INVALID_FIELD` (detail:
    ///   truncated period);
    /// - the utilization does not fit under the capacity →
    ///   `ADMISSION_BUDGET_REFUSED` with the remaining basis points, so the
    ///   caller's next question — "what would fit?" — is answered in the
    ///   error itself.
    pub const fn admit(
        &mut self,
        request: RtRequest,
        now: u64,
    ) -> Result<(RtGrant, u64), SolError> {
        let Some(deadline) = now.checked_add(request.period) else {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(request.period as u32));
        };
        let utilization = request.utilization_bp();
        if utilization > self.remaining_bp() {
            return Err(ADMISSION_BUDGET_REFUSED.with_detail(self.remaining_bp()));
        }
        self.used_bp += utilization;
        Ok((
            RtGrant {
                token: utilization as u64,
            },
            deadline,
        ))
    }

    /// Return a reservation's utilization when its task exits.
    /// Refusal: a double release → `INTERNAL_CORRUPT_STATE`.
    pub const fn release(&mut self, grant: RtGrant) -> Result<(), SolError> {
        match self.used_bp.checked_sub(grant.token as u32) {
            Some(remaining) => {
                self.used_bp = remaining;
                Ok(())
            }
            None => Err(INTERNAL_CORRUPT_STATE.with_detail(grant.token as u32)),
        }
    }
}

/// Deadline inheritance, downward only.
///
/// `dependent` takes `donor`'s deadline when it makes the dependent's
/// deadline *earlier*; a request that would loosen an existing deadline is
/// refused, and the class is never touched — inheritance can never promote a
/// task into (or out of) the real-time class, and an admitted RT task's
/// grant is left alone. Refusals: a donor without a deadline, or an
/// equal-or-later deadline → `ARGUMENT_INVALID_FIELD` (detail: the donor's
/// deadline, truncated).
pub fn inherit_deadline(dependent: &mut SchedTask, donor: &SchedTask) -> Result<(), SolError> {
    let Some(donor_deadline) = donor.deadline() else {
        return Err(ARGUMENT_INVALID_FIELD.with_detail(0));
    };
    match dependent.deadline() {
        None => {
            dependent.set_deadline_for_inheritance(donor_deadline);
            Ok(())
        }
        Some(existing) if donor_deadline < existing => {
            dependent.set_deadline_for_inheritance(donor_deadline);
            Ok(())
        }
        Some(existing) => Err(ARGUMENT_INVALID_FIELD.with_detail(existing as u32)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task::{Class, TaskId};

    const AUDIO: TaskId = TaskId(1);
    const MIDI: TaskId = TaskId(2);
    const WORKER: TaskId = TaskId(3);

    #[test]
    fn invalid_reservations_are_refused() {
        assert_eq!(
            RtRequest::new(1000, 0).err(),
            Some(ARGUMENT_INVALID_FIELD.with_detail(0))
        );
        assert_eq!(
            RtRequest::new(1000, 1001).err(),
            Some(ARGUMENT_INVALID_FIELD.with_detail(1001)),
            "budget beyond period is unimplementable"
        );
        assert!(RtRequest::new(1000, 1000).is_ok());
    }

    #[test]
    fn utilization_math_is_exact() {
        assert_eq!(RtRequest::new(1000, 1000).unwrap().utilization_bp(), 10_000);
        assert_eq!(RtRequest::new(1000, 250).unwrap().utilization_bp(), 2_500);
        assert_eq!(RtRequest::new(4, 1).unwrap().utilization_bp(), 2_500);
    }

    #[test]
    fn large_budget_and_near_max_clock_do_not_overflow_or_bypass_admission() {
        // Budgets above u64::MAX / 10_000 (~1.84e15) previously overflowed u64
        // multiplication and could wrap to a tiny utilization in release builds.
        let huge_full = RtRequest::new(4_000_000_000_000_000, 4_000_000_000_000_000).unwrap();
        assert_eq!(huge_full.utilization_bp(), 10_000);
        assert_eq!(
            RtRequest::new(u64::MAX, u64::MAX).unwrap().utilization_bp(),
            10_000
        );
        let mut admission = RtAdmission::new();
        assert_eq!(
            admission.admit(huge_full, 0).err(),
            Some(ADMISSION_BUDGET_REFUSED.with_detail(9_500)),
            "a 100% huge-tick reservation must be refused under the 95% ceiling"
        );
        assert_eq!(admission.used_bp(), 0);

        // `now + period` overflow is refused without charging capacity.
        let req = RtRequest::new(100, 10).unwrap();
        assert_eq!(
            admission.admit(req, u64::MAX - 50).err(),
            Some(ARGUMENT_INVALID_FIELD.with_detail(100))
        );
        assert_eq!(admission.used_bp(), 0);
    }

    #[test]
    fn capacity_bounds_are_validated() {
        assert!(RtAdmission::with_capacity_bp(10_000).is_ok());
        assert_eq!(
            RtAdmission::with_capacity_bp(10_001).err(),
            Some(ARGUMENT_INVALID_FIELD.with_detail(10_001))
        );
        assert_eq!(
            RtAdmission::new().capacity_bp(),
            9_500,
            "the default 5% headroom"
        );
    }

    #[test]
    fn admitted_reservations_run_edf_and_refuse_the_unmeetable() {
        let mut admission = RtAdmission::new();
        // Audio: 10 ms period, 5 ms budget = 50%.
        let (audio_grant, audio_deadline) = admission
            .admit(RtRequest::new(10_000, 5_000).unwrap(), 1_000)
            .expect("fits");
        assert_eq!(audio_deadline, 11_000, "first job due one period out");
        assert_eq!(admission.used_bp(), 5_000);

        // MIDI: 5 ms period, 2 ms budget = 40% — together 90%, fits under 95%.
        let (midi_grant, _) = admission
            .admit(RtRequest::new(5_000, 2_000).unwrap(), 1_000)
            .expect("fits");
        assert_eq!(admission.used_bp(), 9_000);

        // A third 50% reservation cannot fit: remaining is 500 bp, and the
        // refusal names it — refused, not granted late.
        let third = RtRequest::new(10_000, 5_000).unwrap();
        assert_eq!(
            admission.admit(third, 1_000).err(),
            Some(ADMISSION_BUDGET_REFUSED.with_detail(500)),
            "remaining capacity, not the request, is the detail"
        );
        assert_eq!(
            admission.used_bp(),
            9_000,
            "a refused admission books nothing"
        );

        // Releasing refunds exactly the reserved utilization.
        admission.release(audio_grant).expect("single release");
        assert_eq!(admission.used_bp(), 4_000);
        admission.release(midi_grant).expect("single release");
        assert_eq!(admission.used_bp(), 0);
        // Double release (even with a synthetic crate-internal token) is a kernel bug.
        assert_eq!(
            admission.release(RtGrant { token: 5_000 }).err(),
            Some(INTERNAL_CORRUPT_STATE.with_detail(5_000))
        );
        let _ = AUDIO;
        let _ = MIDI;
    }

    #[test]
    fn inheritance_moves_deadlines_downward_only() {
        let mut admission = RtAdmission::new();
        // Two admitted RT donors: one due at +10_000, one due at +5_000.
        let (grant, late_deadline) = admission
            .admit(RtRequest::new(10_000, 5_000).unwrap(), 0)
            .expect("fits");
        let late_donor = SchedTask::real_time(AUDIO, grant, late_deadline);
        let (tight_grant, early_deadline) = admission
            .admit(RtRequest::new(5_000, 2_000).unwrap(), 0)
            .expect("fits");
        let early_donor = SchedTask::real_time(MIDI, tight_grant, early_deadline);
        assert!(late_deadline > early_deadline);

        // A default worker with no deadline inherits the RT deadline…
        let mut worker = SchedTask::default_class(WORKER, 1_000);
        inherit_deadline(&mut worker, &late_donor).expect("free deadline adopts the donor's");
        assert_eq!(worker.deadline(), Some(late_deadline));
        // …and stays default: inheritance never promotes a class.
        assert_eq!(worker.class(), Class::Default);
        assert!(
            !worker.is_admitted_rt(),
            "no grant was minted by inheritance"
        );

        // Tightening is allowed (downward): the earlier donor deadline wins.
        inherit_deadline(&mut worker, &early_donor).expect("earlier deadline tightens");
        assert_eq!(worker.deadline(), Some(early_deadline));

        // Loosening (equal or later) is refused, naming the current deadline.
        assert_eq!(
            inherit_deadline(&mut worker, &late_donor).err(),
            Some(ARGUMENT_INVALID_FIELD.with_detail(early_deadline as u32))
        );
        assert_eq!(
            inherit_deadline(&mut worker, &early_donor).err(),
            Some(ARGUMENT_INVALID_FIELD.with_detail(early_deadline as u32)),
            "equal deadlines are refused too — inheritance only tightens"
        );
        assert_eq!(
            worker.deadline(),
            Some(early_deadline),
            "refused inheritance changes nothing"
        );

        // A donor without a deadline has nothing to give.
        let mut plain = SchedTask::default_class(WORKER, 1_000);
        let other = SchedTask::default_class(MIDI, 1_000);
        assert_eq!(
            inherit_deadline(&mut plain, &other).err(),
            Some(ARGUMENT_INVALID_FIELD.with_detail(0))
        );
        let _ = WORKER;
    }
}
