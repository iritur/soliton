// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Work stealing between exactly two per-CPU queues (ADR-007: per-CPU queues
//! with stealing, no global queue).
//!
//! The thief is the queue that ran dry; the victim is the other queue. One
//! task moves per steal — the *least urgent* one (largest EEVDF key), so the
//! victim keeps its most urgent work and the thief's next pick stays honest.
//! Real-time tasks are pinned: their reservation is booked against a
//! specific CPU's admission arithmetic, so they are never stolen.

use crate::queue::RunQueue;
use crate::task::TaskId;

/// The result of one steal attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StealOutcome {
    /// A task moved to the thief.
    Stole(TaskId),
    /// Within the imbalance gate — stealing would not help.
    Balanced,
    /// The victim has nothing queued at all.
    VictimEmpty,
}

/// Attempt one steal from `victim` into `thief`, deterministically.
///
/// The imbalance gate: steal only while the victim's queued weight is more
/// than double the thief's queued weight. The factor of two is a model
/// parameter with a reversal condition — it is measured on the tail-latency
/// gate (roadmap M1 efficiency gate) and moves if the data says so.
pub fn steal_between<const CAP: usize>(
    victim: &mut RunQueue<CAP>,
    thief: &mut RunQueue<CAP>,
) -> StealOutcome {
    if victim.is_empty() {
        return StealOutcome::VictimEmpty;
    }
    let victim_weight = victim.total_weight();
    let thief_weight = thief.total_weight();
    if victim_weight <= thief_weight.saturating_mul(2) {
        return StealOutcome::Balanced;
    }
    if thief.is_full() {
        return StealOutcome::Balanced;
    }
    // Pre-check candidate identity before popping so a full thief or duplicate
    // id leaves both queues untouched with linear `SchedTask` ownership.
    let Some(candidate_id) = victim.least_urgent_id() else {
        // Only real-time tasks queued: they are pinned by their reservations.
        return StealOutcome::Balanced;
    };
    if thief.contains(candidate_id) {
        return StealOutcome::Balanced;
    }
    let task = victim
        .pop_least_urgent()
        .expect("least_urgent_id just located a stealable task");
    let id = task.id();
    // Insert re-clamps the credit to the thief's average — a stolen task cannot
    // smuggle credit across queues.
    thief
        .insert(task)
        .expect("thief has capacity, lacks this id, and popped tasks are non-RT");
    StealOutcome::Stole(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task::SchedTask;
    use crate::task::TaskId;

    const A: TaskId = TaskId(1);
    const B: TaskId = TaskId(2);
    const RT: TaskId = TaskId(9);
    type Q = RunQueue<8>;

    #[test]
    fn empty_victim_reports_empty() {
        let mut victim = Q::new();
        let mut thief = Q::new();
        assert_eq!(
            steal_between(&mut victim, &mut thief),
            StealOutcome::VictimEmpty
        );
    }

    #[test]
    fn balance_gate_blocks_mild_imbalance() {
        let mut victim = Q::new();
        let mut thief = Q::new();
        // 2048 <= 1024 * 2: within the gate — stealing would not help yet.
        victim.insert(SchedTask::default_class(A, 10)).unwrap();
        victim.insert(SchedTask::default_class(B, 10)).unwrap();
        thief
            .insert(SchedTask::default_class(TaskId(3), 10))
            .unwrap();
        assert_eq!(
            steal_between(&mut victim, &mut thief),
            StealOutcome::Balanced
        );
        // And an idle thief takes work from any non-empty victim: no gate.
        let mut thief = Q::new();
        assert_eq!(
            steal_between(&mut victim, &mut thief),
            StealOutcome::Stole(B)
        );
    }

    #[test]
    fn steal_moves_the_least_urgent_task() {
        let mut victim = Q::new();
        let mut thief = Q::new();
        // Two urgent-ish tasks and one clearly least-urgent task.
        victim
            .insert(SchedTask::default_class(A, 10).with_vruntime(-100))
            .unwrap();
        victim
            .insert(SchedTask::default_class(B, 10).with_vruntime(500))
            .unwrap();
        assert_eq!(
            steal_between(&mut victim, &mut thief),
            StealOutcome::Stole(B)
        );
        assert_eq!(thief.len(), 1);
        assert_eq!(victim.len(), 1);
        assert_eq!(victim.current_id(), None);
        // The stolen task is picked immediately by the idle thief.
        let env = crate::env::FixedEnv::new(0, 0);
        assert_eq!(thief.pick(&env), Some(B));
    }

    #[test]
    fn stolen_credit_is_re_clamped_to_the_thief_average() {
        let mut victim = Q::new();
        let mut thief = Q::new();
        // The victim is busy running A (huge debt built up offline); B queues
        // with enormous credit that must not smuggle across.
        victim
            .insert(SchedTask::default_class(B, 10).with_vruntime(-100_000))
            .unwrap();
        assert_eq!(
            steal_between(&mut victim, &mut thief),
            StealOutcome::Stole(B)
        );
        // Thief queue was empty (avg 0), so B is clamped to 0 - slice*W/w.
        let env = crate::env::FixedEnv::new(0, 0);
        thief.pick(&env);
        assert!(
            thief.avg_vruntime() > -100_000,
            "credit re-clamped, not smuggled"
        );
    }

    #[test]
    fn rt_tasks_are_never_stolen() {
        let mut admission = crate::rt::RtAdmission::new();
        let (grant, deadline) = admission
            .admit(crate::rt::RtRequest::new(10, 5).unwrap(), 0)
            .unwrap();
        let mut victim = Q::new();
        let mut thief = Q::new();
        victim
            .insert(SchedTask::real_time(RT, grant, deadline))
            .unwrap();
        // The only queued task is RT: pinned, so nothing is stealable.
        assert_eq!(
            steal_between(&mut victim, &mut thief),
            StealOutcome::Balanced
        );
        assert_eq!(victim.len(), 1, "the RT task stays on its CPU");
        assert_eq!(thief.len(), 0);
    }
}
