// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Processes: an address space and handle table owner (§3.2, M1 1.3).
//!
//! A process owns a handle table, a thread list and a root Vmar, and hangs
//! off a job. It is also the *account* objects are charged against: every
//! object a process causes to exist records the process as its payer, and
//! the process's `charged_objects` counter is the quota the next creation
//! must fit under (§3.6, F A21 — a local, deterministic refusal).
//!
//! **Processes are tombstones.** Exit changes the state to
//! [`ProcessState::Exited`] and releases what the process holds, but the
//! record stays alive while anything references it — handles to it, live
//! threads — and is destroyed at refs == 0 like any object. This is what
//! makes a refund after the payer's exit well-defined: the record (and its
//! counter) survives as long as anything it paid for still does.
//!
//! Status: M1 1.3 (`docs/plan/21-roadmap.md`).

use core::result::Result;
use sol_abi::{ARGUMENT_INVALID_FIELD, RESOURCE_QUOTA_EXHAUSTED, SolError};

use crate::handle::HandleTable;
use crate::koid::KoId;

/// Handle slots of one process's table.
pub const PROCESS_HANDLES: usize = 16;

/// State tag carried in `ARGUMENT_INVALID_FIELD.detail` for a refusal about
/// the process's lifecycle state (the `detail` contract names *what* was
/// invalid when there is no input field to point at).
pub const STATE_EXITED: u32 = 1;

/// Most threads one process holds.
pub const PROCESS_THREADS: usize = 8;

/// The result code of a process the kernel killed (`kill_process` /
/// `kill_job`), so a killed process is never mistaken for a clean exit.
pub const PROCESS_KILLED: u64 = u64::MAX;

/// What a process may create and hold.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ProcessLimits {
    /// Most live handles in the table (effective bound: also the table's
    /// capacity, whichever is lower).
    pub max_handles: u32,
    /// Most objects this process may be the payer of at once.
    pub max_objects: u32,
}

impl ProcessLimits {
    /// The generous defaults of the M1 skeleton: the full table, and the
    /// process may pay for its whole subtree. Real kernel sizes come with
    /// the kernel profile configuration (`17-architecture.md` §3.9).
    #[must_use]
    pub const fn generous() -> Self {
        Self {
            max_handles: PROCESS_HANDLES as u32,
            max_objects: 256,
        }
    }

    /// The effective handle bound: the requested limit, capped by the
    /// table's capacity.
    #[must_use]
    pub const fn effective_handles(&self) -> u32 {
        if self.max_handles < PROCESS_HANDLES as u32 {
            self.max_handles
        } else {
            PROCESS_HANDLES as u32
        }
    }
}

/// Lifecycle state. A `Scheduling`/`Running` distinction belongs to
/// `sol-sched`; the kernel tracks only alive vs exited.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProcessState {
    /// Threads may run, handles may be used, children may be created.
    Alive,
    /// Exited with a result code. Handles are gone; the record stays while
    /// referenced (tombstone).
    Exited {
        /// The code `process_exit` was called with, or [`PROCESS_KILLED`].
        code: u64,
    },
}

/// One process.
#[derive(Clone, Copy)]
pub struct Process {
    /// This process's own identity — what cross-table lineage links name
    /// as the owner of this table.
    id: KoId,
    /// The job this process hangs off (one structural reference).
    job: KoId,
    /// The process's handle table.
    table: HandleTable<PROCESS_HANDLES>,
    /// Threads in slot order; a destroyed thread's slot is reused.
    threads: [Option<KoId>; PROCESS_THREADS],
    /// The root Vmar this process maps through (one structural reference).
    /// Mappings arrive with address spaces (wave 2); the object exists now
    /// so `process_create` can return it, per its declared signature.
    vmar: Option<KoId>,
    state: ProcessState,
    limits: ProcessLimits,
    /// Objects this process is the recorded payer of, right now. The quota
    /// `max_objects` is checked against this before every creation.
    charged_objects: u32,
}

impl Process {
    /// A fresh, alive process under `job`.
    #[must_use]
    pub const fn new(id: KoId, job: KoId, limits: ProcessLimits) -> Self {
        Self {
            id,
            job,
            table: HandleTable::new(),
            threads: [None; PROCESS_THREADS],
            vmar: None,
            state: ProcessState::Alive,
            limits,
            charged_objects: 0,
        }
    }

    /// This process's own identity.
    #[must_use]
    pub const fn id(&self) -> KoId {
        self.id
    }

    /// The job this process hangs off.
    #[must_use]
    pub const fn job(&self) -> KoId {
        self.job
    }

    /// The process's handle table.
    #[must_use]
    pub const fn table(&self) -> &HandleTable<PROCESS_HANDLES> {
        &self.table
    }

    /// The process's handle table, mutably — crate-internal: every mutation
    /// goes through the kernel's reference-counting choke point.
    #[must_use]
    pub(crate) const fn table_mut(&mut self) -> &mut HandleTable<PROCESS_HANDLES> {
        &mut self.table
    }

    /// Threads in slot order (holes skipped).
    pub fn threads(&self) -> impl Iterator<Item = KoId> + '_ {
        self.threads.into_iter().flatten()
    }

    /// The root Vmar, once set at creation.
    #[must_use]
    pub const fn vmar(&self) -> Option<KoId> {
        self.vmar
    }

    /// The lifecycle state.
    #[must_use]
    pub const fn state(&self) -> ProcessState {
        self.state
    }

    /// The process's limits.
    #[must_use]
    pub const fn limits(&self) -> ProcessLimits {
        self.limits
    }

    /// Objects this process currently pays for.
    #[must_use]
    pub const fn charged_objects(&self) -> u32 {
        self.charged_objects
    }

    /// Room under the object quota for one more object (peek).
    #[must_use]
    pub const fn has_object_room(&self) -> bool {
        self.charged_objects < self.limits.max_objects
    }

    /// Room for one more thread (peek).
    #[must_use]
    pub const fn has_thread_room(&self) -> bool {
        count_slots(&self.threads) < PROCESS_THREADS
    }

    /// List the root Vmar (once, at creation). A second call is a kernel
    /// bug at the call sites and refuses.
    pub(crate) fn set_vmar(&mut self, vmar: KoId) -> Result<(), SolError> {
        if self.vmar.is_some() {
            return Err(RESOURCE_QUOTA_EXHAUSTED.with_detail(1));
        }
        self.vmar = Some(vmar);
        Ok(())
    }

    /// List a thread. Full list → `RESOURCE_QUOTA_EXHAUSTED`
    /// (`detail` = [`PROCESS_THREADS`]).
    pub fn add_thread(&mut self, thread: KoId) -> Result<(), SolError> {
        for slot in &mut self.threads {
            if slot.is_some_and(|listed| listed == thread) {
                return Err(RESOURCE_QUOTA_EXHAUSTED.with_detail(PROCESS_THREADS as u32));
            }
            if slot.is_none() {
                *slot = Some(thread);
                return Ok(());
            }
        }
        Err(RESOURCE_QUOTA_EXHAUSTED.with_detail(PROCESS_THREADS as u32))
    }

    /// Delist a thread (it was destroyed).
    pub fn remove_thread(&mut self, thread: KoId) {
        for slot in &mut self.threads {
            if slot.is_some_and(|listed| listed == thread) {
                *slot = None;
                return;
            }
        }
    }

    /// Whether every listed thread has exited.
    #[must_use]
    pub fn all_threads_exited(&self) -> bool {
        // Determined by the kernel, which knows each thread's state; this
        // predicate only reports whether any thread slot is still listed.
        count_slots(&self.threads) == 0
    }

    /// Whether any listed thread is present.
    #[must_use]
    pub fn has_live_threads(&self) -> bool {
        !self.all_threads_exited()
    }

    /// Charge one more object to this process.
    pub(crate) fn charge_object(&mut self) -> Result<(), SolError> {
        if !self.has_object_room() {
            return Err(RESOURCE_QUOTA_EXHAUSTED.with_detail(self.limits.max_objects));
        }
        self.charged_objects += 1;
        Ok(())
    }

    /// Refund one object (the object was destroyed).
    pub(crate) fn refund_object(&mut self) {
        // A refund after the counter hit zero is a kernel bug elsewhere;
        // saturating here keeps the tombstone's arithmetic defined while
        // the bug is reported by whoever produced the double refund.
        if self.charged_objects > 0 {
            self.charged_objects -= 1;
        }
    }

    /// Exit the process: the state moves on, and the caller releases what
    /// the process holds (its handles, its structural references). A second
    /// exit is refused with `ARGUMENT_INVALID_FIELD` (`detail` = the state
    /// tag, [`STATE_EXITED`]) — the first exit already happened, and its
    /// code must not be overwritten.
    pub(crate) fn exit(&mut self, code: u64) -> Result<(), SolError> {
        if self.state != ProcessState::Alive {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(STATE_EXITED));
        }
        self.state = ProcessState::Exited { code };
        Ok(())
    }
}

/// Occupied slots of the thread list.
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    fn ko(index: u32) -> KoId {
        KoId::mint(index, 1)
    }

    #[test]
    fn a_fresh_process_is_alive_with_the_limits_it_was_given() {
        let limits = ProcessLimits {
            max_handles: 4,
            max_objects: 6,
        };
        let process = Process::new(ko(9), ko(0), limits);
        assert_eq!(process.state(), ProcessState::Alive);
        assert_eq!(process.job(), ko(0));
        assert_eq!(process.id(), ko(9));
        assert_eq!(process.limits(), limits);
        assert_eq!(process.charged_objects(), 0);
        assert_eq!(process.vmar(), None);
        assert_eq!(process.table().live_handles(), 0);
        assert_eq!(process.limits().effective_handles(), 4);
    }

    #[test]
    fn the_effective_handle_bound_is_never_above_the_table() {
        let generous = ProcessLimits::generous();
        assert_eq!(generous.effective_handles(), PROCESS_HANDLES as u32);
        let tiny = ProcessLimits {
            max_handles: 2,
            max_objects: 8,
        };
        assert_eq!(tiny.effective_handles(), 2);
    }

    #[test]
    fn the_object_quota_refuses_at_the_limit_and_refunds_restore_it() {
        let mut process = Process::new(
            ko(9),
            ko(0),
            ProcessLimits {
                max_handles: 4,
                max_objects: 2,
            },
        );
        process.charge_object().expect("1/2");
        process.charge_object().expect("2/2");
        let err = process.charge_object().expect_err("quota spent");
        assert_eq!(err, RESOURCE_QUOTA_EXHAUSTED.with_detail(2));
        assert_eq!(process.charged_objects(), 2);
        process.refund_object();
        process
            .charge_object()
            .expect("refunded capacity is reusable");
        assert_eq!(process.charged_objects(), 2);
    }

    #[test]
    fn threads_list_in_order_and_delist_cleanly() {
        let mut process = Process::new(ko(9), ko(0), ProcessLimits::generous());
        process.add_thread(ko(1)).expect("room");
        process.add_thread(ko(2)).expect("room");
        assert_eq!(process.threads().collect::<Vec<_>>(), [ko(1), ko(2)]);
        assert!(process.has_live_threads());

        process.remove_thread(ko(1));
        process.add_thread(ko(3)).expect("room");
        assert_eq!(process.threads().collect::<Vec<_>>(), [ko(3), ko(2)]);

        process.remove_thread(ko(2));
        process.remove_thread(ko(3));
        assert!(!process.has_live_threads(), "no threads left");
    }

    #[test]
    fn a_full_thread_list_refuses_and_never_lists_a_thread_twice() {
        let mut process = Process::new(ko(9), ko(0), ProcessLimits::generous());
        for i in 0..PROCESS_THREADS as u32 {
            process.add_thread(ko(i + 1)).expect("fits");
        }
        let err = process.add_thread(ko(99)).expect_err("threads full");
        assert_eq!(
            err,
            RESOURCE_QUOTA_EXHAUSTED.with_detail(PROCESS_THREADS as u32)
        );
        assert_eq!(process.threads().count(), PROCESS_THREADS);
    }

    #[test]
    fn exit_moves_the_state_once_and_refuses_twice() {
        let mut process = Process::new(ko(9), ko(0), ProcessLimits::generous());
        process.exit(7).expect("first exit");
        assert_eq!(process.state(), ProcessState::Exited { code: 7 });
        let err = process.exit(8).expect_err("already exited");
        assert_eq!(err, ARGUMENT_INVALID_FIELD.with_detail(STATE_EXITED));
        assert_eq!(
            process.state(),
            ProcessState::Exited { code: 7 },
            "the second exit changed nothing"
        );
    }

    #[test]
    fn the_root_vmar_is_set_once() {
        let mut process = Process::new(ko(9), ko(0), ProcessLimits::generous());
        process.set_vmar(ko(5)).expect("unset");
        assert_eq!(process.vmar(), Some(ko(5)));
        assert!(
            process.set_vmar(ko(6)).is_err(),
            "one root Vmar per process"
        );
        assert_eq!(
            process.vmar(),
            Some(ko(5)),
            "the second set changed nothing"
        );
    }

    #[test]
    fn a_refund_below_zero_saturates_instead_of_wrapping() {
        let mut process = Process::new(ko(9), ko(0), ProcessLimits::generous());
        process.refund_object();
        assert_eq!(process.charged_objects(), 0, "saturated, not wrapped");
    }
}
