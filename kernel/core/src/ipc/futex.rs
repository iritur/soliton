// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Futex: the slow path of a user-space lock (M1 1.3, first slice).
//!
//! A futex lets code in shared memory take a lock without entering the
//! kernel: the fast path is a compare-exchange on a word both sides map. The
//! kernel is consulted only to *sleep* when the word says "busy"
//! (`futex_wait`) and to *wake* sleepers when it is released (`futex_wake`)
//! (`17-architecture.md` §3.2; the syscall rows in `kernel/abi/src/syscall.rs`).
//!
//! So this core owns no word. The futex word lives in user memory, which is
//! untrusted and may change at any moment; the kernel reads it through a
//! checked copy at the wait site and passes what it saw ([`Futex::wait`]'s
//! `word_now`]). A wait on a word that no longer holds `expected` is refused
//! instead of parked — the classic lost-wake-up: the lock was released
//! between the caller's look and its leap.
//!
//! Waiters are a [`WaitQueue`]: first parked, first woken, and a thread parks
//! on one futex at most once. `wake` reports exactly whom it woke, so the
//! caller can be woken nowhere else.
//!
//! Status: M1 1.3 first slice (`docs/plan/21-roadmap.md`).

use core::result::Result;
use sol_abi::{ARGUMENT_INVALID_FIELD, SolError};

use super::{Waiter, wait::WaitQueue};

/// Zero-based operand ordinal of `expected` in
/// `futex_wait(futex: &Handle, expected: u32, deadline: Deadline)` — the
/// `detail` of the refusal.
pub const EXPECTED_FIELD: u32 = 1;

/// A queue of threads parked on one futex word.
#[derive(Clone, Copy)]
pub struct Futex<const N: usize> {
    waiters: WaitQueue<N>,
}

impl<const N: usize> Futex<N> {
    /// A futex nobody waits on.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            waiters: WaitQueue::new(),
        }
    }

    /// Park `waiter` — but only if the word still says `expected`.
    ///
    /// # Errors
    ///
    /// `ARGUMENT_INVALID_FIELD` (`detail` = [`EXPECTED_FIELD`]) when
    /// `word_now` is not `expected`: the caller must not sleep on a value it
    /// never saw. `ARGUMENT_INVALID_FIELD` (`detail` = the waiter) when the
    /// waiter is already parked here; `RESOURCE_QUOTA_EXHAUSTED` when the
    /// queue is full.
    pub fn wait(&mut self, waiter: Waiter, expected: u32, word_now: u32) -> Result<(), SolError> {
        if word_now != expected {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(EXPECTED_FIELD));
        }
        self.waiters.enqueue(waiter)
    }

    /// Wake up to `count` waiters, oldest first, writing them into `woken`.
    /// Returns how many were written and woken.
    ///
    /// A `woken` buffer shorter than `count` wakes only what fits — never
    /// more waiters are removed from the queue than the caller can be told
    /// about. `count == 0` wakes nobody.
    pub fn wake(&mut self, count: u32, woken: &mut [Waiter]) -> usize {
        let mut woken_count = 0usize;
        while woken_count < count as usize && woken_count < woken.len() {
            if let Some(waiter) = self.waiters.dequeue() {
                woken[woken_count] = waiter;
                woken_count += 1;
            } else {
                break;
            }
        }
        woken_count
    }

    /// The wait timed out or was cancelled: withdraw `waiter`. `false` when
    /// it was not parked — it was already woken — so the caller must not
    /// report a cancellation to a thread that holds a wake-up.
    pub fn cancel(&mut self, waiter: Waiter) -> bool {
        self.waiters.remove(waiter)
    }

    /// Whether `waiter` is parked here.
    #[must_use]
    pub fn is_waiting(&self, waiter: Waiter) -> bool {
        self.waiters.contains(waiter)
    }

    /// Threads parked here.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.waiters.len()
    }

    /// Whether nobody is parked here.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.waiters.is_empty()
    }
}

impl<const N: usize> Default for Futex<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sol_abi::DOMAIN_ARGUMENT;

    const T0: Waiter = 50;
    const T1: Waiter = 51;
    const T2: Waiter = 52;

    /// Park three threads on a word that reads `1` ("locked").
    fn three_waiters() -> Futex<3> {
        let mut futex = Futex::new();
        for waiter in [T0, T1, T2] {
            futex.wait(waiter, 1, 1).expect("the word says locked");
        }
        futex
    }

    #[test]
    fn a_wait_on_a_word_that_moved_is_refused_not_parked() {
        let mut futex = Futex::<2>::new();
        // The lock was released between the caller's look and its leap: the
        // word reads 0 ("free") and the caller expected 1 ("locked").
        let err = futex
            .wait(T0, 1, 0)
            .expect_err("the word no longer says locked");
        assert_eq!(err.domain, DOMAIN_ARGUMENT);
        assert_eq!(err, ARGUMENT_INVALID_FIELD.with_detail(EXPECTED_FIELD));
        assert!(futex.is_empty(), "nobody sleeps on a word that moved");
        assert!(!futex.is_waiting(T0));

        // Seeing what it expected parks the thread.
        futex.wait(T0, 1, 1).expect("the word says locked");
        assert!(futex.is_waiting(T0));
    }

    #[test]
    fn a_thread_parks_on_a_futex_once() {
        let mut futex = Futex::<2>::new();
        futex.wait(T0, 2, 2).expect("first");
        let err = futex.wait(T0, 2, 2).expect_err("the same thread again");
        assert_eq!(err, ARGUMENT_INVALID_FIELD.with_detail(T0 as u32));
        assert_eq!(futex.len(), 1);
    }

    #[test]
    fn a_full_futex_refuses_the_next_waiter() {
        let mut futex = Futex::<1>::new();
        futex.wait(T0, 1, 1).expect("fits");
        let err = futex.wait(T1, 1, 1).expect_err("second waiter, one slot");
        assert_eq!(err, sol_abi::RESOURCE_QUOTA_EXHAUSTED.with_detail(1));
        assert!(!futex.is_waiting(T1), "the refusal parked nobody");
    }

    #[test]
    fn wake_takes_the_oldest_waiters_first_and_reports_exactly_whom() {
        let mut futex = three_waiters();
        let mut woken = [0 as Waiter; 3];

        // Two of three: oldest first, the third still asleep.
        assert_eq!(futex.wake(2, &mut woken), 2);
        assert_eq!(woken, [T0, T1, 0], "only the first two slots were written");
        assert!(!futex.is_waiting(T0) && !futex.is_waiting(T1));
        assert!(futex.is_waiting(T2));
        assert_eq!(futex.len(), 1);

        // More than are left wakes what is left.
        assert_eq!(futex.wake(5, &mut woken), 1);
        assert_eq!(woken[0], T2);
        assert!(futex.is_empty());
        assert_eq!(
            futex.wake(1, &mut woken),
            0,
            "waking an empty futex wakes nobody"
        );
    }

    #[test]
    fn wake_never_removes_more_waiters_than_the_buffer_can_report() {
        let mut futex = three_waiters();
        let mut woken = [0 as Waiter; 1];
        // Asked for three, room for one: exactly one leaves the queue.
        assert_eq!(futex.wake(3, &mut woken), 1);
        assert_eq!(woken, [T0]);
        assert_eq!(futex.len(), 2, "the others are still parked");

        // A zero count, or a zero-length buffer, is not a wake.
        assert_eq!(futex.wake(0, &mut woken), 0);
        assert_eq!(futex.wake(1, &mut []), 0);
        assert_eq!(futex.len(), 2);
    }

    #[test]
    fn a_timed_out_waiter_withdraws_and_is_not_woken_afterwards() {
        let mut futex = three_waiters();
        assert!(futex.cancel(T1), "T1's deadline passed");
        assert!(!futex.is_waiting(T1));

        let mut woken = [0 as Waiter; 3];
        assert_eq!(futex.wake(3, &mut woken), 2);
        assert_eq!(woken, [T0, T2, 0], "the withdrawn thread is skipped");

        // Withdrawing it a second time — a late second timeout — says it
        // was not there, so nobody reports a cancellation to a thread that
        // is no longer waiting.
        assert!(!futex.cancel(T1));
        assert!(!futex.cancel(9), "a thread that never waited");
    }
}
