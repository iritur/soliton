// SPDX-License-Identifier: Apache-2.0 OR MIT
//! The `Policy` trait — the scheduler's whole contract with sol-core (WP 1.3):
//! the kernel hands over [`SchedTask`] values and receives scheduling
//! decisions. It never holds a thread reference, and a profile selects one
//! policy; two policies are never linked at once.
//!
//! [`EevdfPolicy`] is the default: exactly two per-CPU run queues with work
//! stealing between them (ADR-007: no global queue), one refusing real-time
//! admission, and the clock passed in on every call (invariant I6).

use crate::env::SchedEnv;
use crate::queue::{AdvanceOutcome, RunQueue};
use crate::rt::{RtAdmission, RtRequest};
use crate::steal::{StealOutcome, steal_between};
use crate::task::{RtGrant, SchedTask, TaskId};
use sol_abi::{ARGUMENT_INVALID_FIELD, INTERNAL_CORRUPT_STATE, SolError};

/// Exactly two CPUs' worth of queues — the steal domain's size.
const QUEUES: usize = 2;

/// The scheduling policy sol-core talks to.
///
/// Not dyn-compatible (the clock is a generic parameter on every method): a
/// profile names the concrete policy type, keeping the dispatch direct.
pub trait Policy {
    /// Place a runnable task on `cpu`'s queue.
    fn enqueue(&mut self, cpu: usize, task: SchedTask) -> Result<(), SolError>;
    /// Remove a task (blocked or exiting) from `cpu`'s queue.
    fn dequeue(&mut self, cpu: usize, id: TaskId) -> Result<SchedTask, SolError>;
    /// Advance time on `cpu`'s current task and report slice expiry.
    fn tick(&mut self, cpu: usize, env: &impl SchedEnv) -> Result<AdvanceOutcome, SolError>;
    /// Fill `cpu` from its queue (and steal if the domain is imbalanced and
    /// `cpu` ran dry).
    fn pick_next(&mut self, cpu: usize, env: &impl SchedEnv) -> Option<TaskId>;
    /// Admit a real-time reservation (the refusing class).
    fn admit_rt(&mut self, request: RtRequest, now: u64) -> Result<(RtGrant, u64), SolError>;
    /// Return a real-time reservation.
    fn release_rt(&mut self, grant: RtGrant) -> Result<(), SolError>;
}

/// The default policy: EEVDF over exactly two per-CPU queues with stealing.
pub struct EevdfPolicy<const CAP: usize = 64> {
    queues: [RunQueue<CAP>; QUEUES],
    rt: RtAdmission,
}

impl<const CAP: usize> EevdfPolicy<CAP> {
    /// A fresh policy: empty queues, default RT headroom.
    #[must_use]
    pub fn new() -> Self {
        Self {
            queues: core::array::from_fn(|_| RunQueue::new()),
            rt: RtAdmission::new(),
        }
    }
}

impl<const CAP: usize> Default for EevdfPolicy<CAP> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const CAP: usize> Policy for EevdfPolicy<CAP> {
    fn enqueue(&mut self, cpu: usize, task: SchedTask) -> Result<(), SolError> {
        if cpu >= QUEUES {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(cpu as u32));
        }
        if self.queues.iter().any(|q| q.contains(task.id())) {
            return Err(INTERNAL_CORRUPT_STATE.with_detail(task.id().0 as u32));
        }
        self.queues[cpu].insert(task)
    }

    fn dequeue(&mut self, cpu: usize, id: TaskId) -> Result<SchedTask, SolError> {
        if cpu >= QUEUES {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(cpu as u32));
        }
        self.queues[cpu].dequeue(id)
    }

    fn tick(&mut self, cpu: usize, env: &impl SchedEnv) -> Result<AdvanceOutcome, SolError> {
        if cpu >= QUEUES {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(cpu as u32));
        }
        self.queues[cpu].advance(env)
    }

    fn pick_next(&mut self, cpu: usize, env: &impl SchedEnv) -> Option<TaskId> {
        if cpu >= QUEUES {
            return None;
        }
        if self.queues[cpu].pick(env).is_some() {
            return self.queues[cpu].current_id();
        }
        // The CPU ran dry: steal from the other queue — with exactly two
        // queues the victim is forced and the call deterministic.
        let victim = QUEUES - 1 - cpu;
        if self.queues[victim].is_empty() {
            return None;
        }
        // Split the two-slot array so both queues borrow mutably at once.
        let (first, second) = self.queues.split_at_mut(1);
        let (victim_q, thief_q) = if cpu == 0 {
            (&mut second[0], &mut first[0])
        } else {
            (&mut first[0], &mut second[0])
        };
        if matches!(steal_between(victim_q, thief_q), StealOutcome::Stole(_)) {
            // The stolen task landed through insert's credit clamp; pick it.
            return self.queues[cpu].pick(env);
        }
        None
    }

    fn admit_rt(&mut self, request: RtRequest, now: u64) -> Result<(RtGrant, u64), SolError> {
        self.rt.admit(request, now)
    }

    fn release_rt(&mut self, grant: RtGrant) -> Result<(), SolError> {
        self.rt.release(grant)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::FixedEnv;

    const A: TaskId = TaskId(1);
    const B: TaskId = TaskId(2);
    const C: TaskId = TaskId(3);
    const RT: TaskId = TaskId(9);

    fn env(now: u64) -> FixedEnv {
        FixedEnv::new(now, 0)
    }

    #[test]
    fn the_domain_is_exactly_two_queues() {
        let mut policy = EevdfPolicy::<8>::new();
        assert_eq!(
            policy.enqueue(2, SchedTask::default_class(A, 10)).err(),
            Some(ARGUMENT_INVALID_FIELD.with_detail(2)),
            "cpu 2 does not exist in a two-queue domain"
        );
        assert_eq!(
            policy.dequeue(7, A).err(),
            Some(ARGUMENT_INVALID_FIELD.with_detail(7))
        );
        assert_eq!(policy.pick_next(2, &env(0)), None);
    }

    #[test]
    fn enqueue_pick_tick_flow_runs_a_slice() {
        let mut policy = EevdfPolicy::<8>::new();
        policy.enqueue(0, SchedTask::default_class(A, 100)).unwrap();
        assert_eq!(policy.pick_next(0, &env(10)), Some(A));
        assert_eq!(
            policy.tick(0, &env(50)).unwrap(),
            AdvanceOutcome::Running {
                task: A,
                remaining: 60
            }
        );
        assert_eq!(
            policy.tick(0, &env(110)).unwrap(),
            AdvanceOutcome::SliceExpired { task: A }
        );
        assert_eq!(
            policy.pick_next(0, &env(110)),
            Some(A),
            "requeued and repicked"
        );
    }

    #[test]
    fn a_dry_cpu_steals_from_its_pair() {
        let mut policy = EevdfPolicy::<8>::new();
        // Enough weight on cpu 0 to pass the imbalance gate against cpu 1.
        for id in [A, B, C] {
            policy.enqueue(0, SchedTask::default_class(id, 10)).unwrap();
        }
        // cpu 1 is idle: it steals the least-urgent task (C) and picks it.
        assert_eq!(policy.pick_next(1, &env(0)), Some(C));
        assert_eq!(
            policy.dequeue(1, C).unwrap().id(),
            C,
            "the stolen task is on cpu 1"
        );
        // cpu 0 still holds its two most urgent tasks.
        assert_eq!(policy.pick_next(0, &env(0)), Some(A));
    }

    #[test]
    fn rt_admission_flows_through_the_policy() {
        let mut policy = EevdfPolicy::<8>::new();
        let (grant, deadline) = policy.admit_rt(RtRequest::new(10, 5).unwrap(), 0).unwrap();
        policy
            .enqueue(0, SchedTask::real_time(RT, grant, deadline))
            .unwrap();
        assert_eq!(
            policy.pick_next(0, &env(0)),
            Some(RT),
            "RT runs first on its CPU"
        );
        // …and cpu 1 never touches another CPU's reservation.
        policy.enqueue(1, SchedTask::default_class(A, 10)).unwrap();
        assert_eq!(policy.pick_next(1, &env(0)), Some(A));
        // Linear lifecycle: dequeue the exiting RT task to recover its grant,
        // then release the reservation back to the policy.
        let retired = policy.dequeue(0, RT).unwrap();
        let returned_grant = retired
            .into_rt_grant()
            .expect("admitted RT task owns its grant");
        policy.release_rt(returned_grant).unwrap();
        let (grant2, _) = policy.admit_rt(RtRequest::new(10, 5).unwrap(), 0).unwrap();
        let _ = grant2;
    }

    #[test]
    fn duplicate_task_id_across_cpus_is_refused() {
        let mut policy = EevdfPolicy::<8>::new();
        policy.enqueue(0, SchedTask::default_class(A, 10)).unwrap();
        // Same id on the other CPU while queued on cpu 0 is refused.
        assert_eq!(
            policy.enqueue(1, SchedTask::default_class(A, 10)).err(),
            Some(INTERNAL_CORRUPT_STATE.with_detail(1))
        );
        // Same id on the other CPU while running as current on cpu 0 is refused.
        assert_eq!(policy.pick_next(0, &env(0)), Some(A));
        assert_eq!(
            policy.enqueue(1, SchedTask::default_class(A, 10)).err(),
            Some(INTERNAL_CORRUPT_STATE.with_detail(1))
        );
        // After dequeue from cpu 0, cpu 1 may accept it.
        let task = policy.dequeue(0, A).unwrap();
        policy.enqueue(1, task).unwrap();
        assert_eq!(policy.pick_next(1, &env(0)), Some(A));
    }

    #[test]
    fn identical_operations_on_two_policies_diverge_nowhere() {
        // Determinism (I6): two fresh policies replaying the same seeded
        // sequence produce identical picks.
        let run = || {
            let mut policy = EevdfPolicy::<8>::new();
            policy
                .enqueue(0, SchedTask::default_class(A, 10).with_vruntime(-5))
                .unwrap();
            policy
                .enqueue(0, SchedTask::default_class(B, 10).with_vruntime(-5))
                .unwrap();
            let mut picks = [None; 4];
            let mut now = 0;
            for slot in picks.iter_mut() {
                *slot = policy.pick_next(0, &env(now));
                if slot.is_some() {
                    now += 10; // both tasks request a 10-tick slice
                    let _ = policy.tick(0, &env(now));
                }
            }
            picks
        };
        assert_eq!(run(), run());
    }
}
