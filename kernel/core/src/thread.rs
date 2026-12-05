// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Threads: one 1:1 kernel thread (§3.2, M1 1.3).
//!
//! The kernel tracks the lifecycle spine only — created (`Initial`), made
//! schedulable (`Ready`, `thread_start`), gone (`Exited`). Running, waiting
//! and preemption belong to `sol-sched`, which sees tasks through its own
//! `Policy` trait; the wire between them (enqueue on `thread_start`) is the
//! sol-core integration slice, and is named in the unimplemented ledger.
//!
//! A thread holds one structural reference on its process: the process
//! survives as a tombstone while any thread of it is referenced, which is
//! what an exception port or a `process_create` return value can rely on.
//!
//! Status: M1 1.3 (`docs/plan/21-roadmap.md`).

use sol_abi::ARGUMENT_INVALID_FIELD;
use sol_abi::SolError;

use crate::koid::KoId;

/// State tag carried in `ARGUMENT_INVALID_FIELD.detail` for a refusal about
/// the thread's lifecycle state.
pub const STATE_STARTED: u32 = 1;
/// State tag: the thread had exited.
pub const STATE_EXITED: u32 = 2;

/// Lifecycle state of one thread.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThreadState {
    /// Created, not yet started (`thread_create`); `thread_start` moves it
    /// on.
    Initial,
    /// Started and schedulable; the run-queue integration is the sol-core
    /// integration slice (ledger).
    Ready,
    /// Exited with a result code; the record stays while referenced.
    Exited {
        /// The code `thread_exit` was called with, or [`crate::process::PROCESS_KILLED`].
        code: u64,
    },
}

/// One thread: which process it belongs to, and where it is in its spine.
#[derive(Clone, Copy)]
pub struct Thread {
    process: KoId,
    state: ThreadState,
}

impl Thread {
    /// A thread of `process`, not yet started.
    #[must_use]
    pub const fn new(process: KoId) -> Self {
        Self {
            process,
            state: ThreadState::Initial,
        }
    }

    /// The process the thread belongs to.
    #[must_use]
    pub const fn process(&self) -> KoId {
        self.process
    }

    /// The lifecycle state.
    #[must_use]
    pub const fn state(&self) -> ThreadState {
        self.state
    }

    /// Start the thread: `Initial` becomes `Ready`.
    ///
    /// # Errors
    ///
    /// `ARGUMENT_INVALID_FIELD` (`detail` = [`STATE_STARTED`]) when the
    /// thread was already started — starting twice is the `state` escape
    /// (ADR-028 #10) — and (`detail` = [`STATE_EXITED`]) when it had exited.
    pub fn start(&mut self) -> Result<(), SolError> {
        match self.state {
            ThreadState::Initial => {
                self.state = ThreadState::Ready;
                Ok(())
            }
            ThreadState::Ready => Err(ARGUMENT_INVALID_FIELD.with_detail(STATE_STARTED)),
            ThreadState::Exited { .. } => Err(ARGUMENT_INVALID_FIELD.with_detail(STATE_EXITED)),
        }
    }

    /// Exit the thread with a result code. The first code wins; a second
    /// exit (a kill racing a clean exit) changes nothing.
    pub(crate) fn exit(&mut self, code: u64) {
        if !matches!(self.state, ThreadState::Exited { .. }) {
            self.state = ThreadState::Exited { code };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ko(index: u32) -> KoId {
        KoId::mint(index, 1)
    }

    #[test]
    fn the_spine_is_initial_ready_exited() {
        let mut thread = Thread::new(ko(3));
        assert_eq!(thread.process(), ko(3));
        assert_eq!(thread.state(), ThreadState::Initial);

        thread.start().expect("an initial thread starts");
        assert_eq!(thread.state(), ThreadState::Ready);

        thread.exit(9);
        assert_eq!(thread.state(), ThreadState::Exited { code: 9 });
    }

    #[test]
    fn starting_twice_and_starting_a_dead_thread_are_refused_with_state_tags() {
        let mut thread = Thread::new(ko(1));
        thread.start().expect("first start");
        let err = thread.start().expect_err("second start");
        assert_eq!(err, ARGUMENT_INVALID_FIELD.with_detail(STATE_STARTED));
        assert_eq!(
            thread.state(),
            ThreadState::Ready,
            "the refusal changed nothing"
        );

        thread.exit(1);
        let mut dead = thread;
        let err = dead.start().expect_err("a dead thread does not start");
        assert_eq!(err, ARGUMENT_INVALID_FIELD.with_detail(STATE_EXITED));
    }

    #[test]
    fn the_first_exit_code_wins() {
        let mut thread = Thread::new(ko(1));
        thread.exit(5);
        thread.exit(6);
        assert_eq!(thread.state(), ThreadState::Exited { code: 5 });
    }
}
