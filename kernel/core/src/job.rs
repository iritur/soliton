// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Jobs: the resource and policy tree (§3.2, M1 1.3).
//!
//! A job is a node of the tree every kernel object is charged against: it
//! holds child jobs and member processes, and nothing else. Quotas and
//! scheduling policy live above (`sol-sched`, `sol-mem`); what the kernel
//! owns here is the *shape* — a job is created under a parent
//! (`job_create`), holds its members, and is killed with everything below it
//! ([`crate::kernel::Kernel::kill_job`], iterative).
//!
//! Member lists are bounded and fixed-size: a job that cannot hold another
//! member refuses with `RESOURCE_QUOTA_EXHAUSTED` naming the bound, and
//! flooding one job never moves another's limits (F A21's local refusal).
//!
//! Status: M1 1.3 (`docs/plan/21-roadmap.md`).

use core::result::Result;
use sol_abi::{RESOURCE_QUOTA_EXHAUSTED, SolError};

use crate::koid::KoId;

/// Most child jobs one job holds.
pub const JOB_CHILDREN: usize = 16;

/// Most processes one job holds.
pub const JOB_PROCESSES: usize = 16;

/// One job: a parent link and two bounded member lists.
#[derive(Clone, Copy)]
pub struct Job {
    /// The job above this one; the root job has none.
    parent: Option<KoId>,
    /// Child jobs in slot order; a removed member's slot is reused.
    children: [Option<KoId>; JOB_CHILDREN],
    /// Member processes in slot order; a removed member's slot is reused.
    processes: [Option<KoId>; JOB_PROCESSES],
    /// Member processes that have exited while still listed (their record
    /// survives as a tombstone until nothing references it). The job's one
    /// observable "notified" counter: an exit is recorded here, never
    /// delivered asynchronously (§3.7).
    exits_notified: u32,
}

impl Job {
    /// A job under `parent` (the root job: `None`).
    #[must_use]
    pub const fn new(parent: Option<KoId>) -> Self {
        Self {
            parent,
            children: [None; JOB_CHILDREN],
            processes: [None; JOB_PROCESSES],
            exits_notified: 0,
        }
    }

    /// The job above this one.
    #[must_use]
    pub const fn parent(&self) -> Option<KoId> {
        self.parent
    }

    /// Child jobs in slot order (holes skipped).
    pub fn children(&self) -> impl Iterator<Item = KoId> + '_ {
        self.children.into_iter().flatten()
    }

    /// Member processes in slot order (holes skipped).
    pub fn processes(&self) -> impl Iterator<Item = KoId> + '_ {
        self.processes.into_iter().flatten()
    }

    /// Room for one more child job (peek, for check-then-mutate sequences).
    #[must_use]
    pub const fn has_child_room(&self) -> bool {
        count_slots(&self.children) < JOB_CHILDREN
    }

    /// Room for one more member process.
    #[must_use]
    pub const fn has_process_room(&self) -> bool {
        count_slots(&self.processes) < JOB_PROCESSES
    }

    /// Member processes that exited while still referenced.
    #[must_use]
    pub const fn exits_notified(&self) -> u32 {
        self.exits_notified
    }

    /// List a child job. Full list → `RESOURCE_QUOTA_EXHAUSTED`
    /// (`detail` = [`JOB_CHILDREN`]); a duplicate is a kernel bug at the
    /// call sites (a job is listed once at creation), so it refuses too.
    pub fn add_child(&mut self, child: KoId) -> Result<(), SolError> {
        add_slot(&mut self.children, child, JOB_CHILDREN as u32)
    }

    /// Delist a child job (it was destroyed, or moved out of reach).
    pub fn remove_child(&mut self, child: KoId) {
        remove_slot(&mut self.children, child);
    }

    /// List a member process. Full list → `RESOURCE_QUOTA_EXHAUSTED`
    /// (`detail` = [`JOB_PROCESSES`]).
    pub fn add_process(&mut self, process: KoId) -> Result<(), SolError> {
        add_slot(&mut self.processes, process, JOB_PROCESSES as u32)
    }

    /// Delist a member process.
    pub fn remove_process(&mut self, process: KoId) {
        remove_slot(&mut self.processes, process);
    }

    /// Record that a member process exited.
    pub fn note_process_exit(&mut self) {
        self.exits_notified += 1;
    }
}

/// Occupied slots of a member list.
const fn count_slots(list: &[Option<KoId>]) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < list.len() {
        if list[i].is_some() {
            n += 1;
        }
        i += 1;
    }
    n
}

/// Append to a member list at the first hole.
fn add_slot(list: &mut [Option<KoId>], id: KoId, bound: u32) -> Result<(), SolError> {
    for slot in list.iter_mut() {
        if slot.is_some_and(|listed| listed == id) {
            return Err(RESOURCE_QUOTA_EXHAUSTED.with_detail(bound));
        }
        if slot.is_none() {
            *slot = Some(id);
            return Ok(());
        }
    }
    Err(RESOURCE_QUOTA_EXHAUSTED.with_detail(bound))
}

/// Take a member off its list.
fn remove_slot(list: &mut [Option<KoId>], id: KoId) {
    for slot in list.iter_mut() {
        if slot.is_some_and(|listed| listed == id) {
            *slot = None;
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    fn ko(index: u32) -> KoId {
        KoId::mint(index, 1)
    }

    #[test]
    fn members_list_in_creation_order_and_delist_cleanly() {
        let mut job = Job::new(None);
        job.add_child(ko(1)).expect("room");
        job.add_child(ko(2)).expect("room");
        job.add_process(ko(10)).expect("room");
        assert_eq!(job.children().collect::<Vec<_>>(), [ko(1), ko(2)]);
        assert_eq!(job.processes().collect::<Vec<_>>(), [ko(10)]);

        job.remove_child(ko(1));
        job.add_child(ko(3)).expect("room");
        assert_eq!(
            job.children().collect::<Vec<_>>(),
            [ko(3), ko(2)],
            "the freed slot is reused; members list in slot order"
        );
        assert_eq!(job.parent(), None);
    }

    #[test]
    fn full_member_lists_refuse_with_their_own_bound() {
        let mut job = Job::new(None);
        for i in 0..JOB_CHILDREN as u32 {
            job.add_child(ko(i)).expect("fits");
        }
        let err = job.add_child(ko(99)).expect_err("children full");
        assert_eq!(
            err,
            RESOURCE_QUOTA_EXHAUSTED.with_detail(JOB_CHILDREN as u32)
        );
        assert_eq!(job.children().count(), JOB_CHILDREN);

        let mut job = Job::new(None);
        for i in 0..JOB_PROCESSES as u32 {
            job.add_process(ko(i)).expect("fits");
        }
        let err = job.add_process(ko(99)).expect_err("processes full");
        assert_eq!(
            err,
            RESOURCE_QUOTA_EXHAUSTED.with_detail(JOB_PROCESSES as u32)
        );
    }

    #[test]
    fn a_job_is_never_listed_twice() {
        let mut job = Job::new(None);
        job.add_child(ko(1)).expect("first");
        let err = job.add_child(ko(1)).expect_err("already listed");
        assert_eq!(
            err,
            RESOURCE_QUOTA_EXHAUSTED.with_detail(JOB_CHILDREN as u32)
        );
        assert_eq!(job.children().count(), 1, "the duplicate listed nothing");
    }

    #[test]
    fn exits_are_counted_not_delivered() {
        let mut job = Job::new(None);
        job.add_process(ko(1)).expect("room");
        assert_eq!(job.exits_notified(), 0);
        job.note_process_exit();
        job.note_process_exit();
        assert_eq!(job.exits_notified(), 2);
    }
}
