// SPDX-License-Identifier: Apache-2.0 OR MIT
//! The bounded FIFO wait queue — the kernel's one wake-up order (M1 1.3).
//!
//! Every blocking primitive in sol-core parks its waiters here — a port a
//! thread waits on, a futex word, later a ring doorbell — and every one of
//! them wakes in the same order: first enqueued, first woken. One order for
//! the whole kernel is what lets a run be reproduced from `(seed, commit)`
//! (invariant I6): nothing in this module reads a clock or draws a number. A
//! deadline belongs to the caller, which removes the waiter itself when its
//! injected clock says the wait expired ([`WaitQueue::remove`]).
//!
//! A waiter is an opaque id ([`super::Waiter`]) that this module copies and
//! compares and never dereferences. A thread sits in a queue at most once
//! (`enqueue` refuses a duplicate): waiting on several objects at once is
//! expressed one level up — by binding the objects to a port and waiting on
//! the port — never by double-booking the thread.
//!
//! Capacity is the bound that keeps a flood of waiters local (F A21): a full
//! queue refuses with `RESOURCE_QUOTA_EXHAUSTED` and the capacity in
//! `detail`, and nothing else in the kernel moves.
//!
//! Status: M1 1.3 first slice (`docs/plan/21-roadmap.md`).

use core::result::Result;
use sol_abi::{ARGUMENT_INVALID_FIELD, SolError};

use super::{Waiter, arena::Arena};

/// The single chain of a wait queue.
const WAITERS: usize = 0;

/// A fixed-capacity FIFO of waiters: pure logic over owned storage.
#[derive(Clone, Copy)]
pub struct WaitQueue<const N: usize> {
    chain: Arena<Waiter, N, 1>,
}

impl<const N: usize> WaitQueue<N> {
    /// An empty queue.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            chain: Arena::new(),
        }
    }

    /// Park `waiter` as the newest waiter.
    ///
    /// A waiter already in the queue is refused with `ARGUMENT_INVALID_FIELD`
    /// (`detail` = the low 32 bits of the id): one thread, one wait. A full
    /// queue is refused with `RESOURCE_QUOTA_EXHAUSTED`.
    pub fn enqueue(&mut self, waiter: Waiter) -> Result<(), SolError> {
        if self.contains(waiter) {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(waiter as u32));
        }
        let slot = self.chain.alloc(waiter)?;
        self.chain.push_back(WAITERS, slot);
        Ok(())
    }

    /// Wake the oldest waiter.
    pub fn dequeue(&mut self) -> Option<Waiter> {
        self.chain.pop_front(WAITERS)
    }

    /// Withdraw `waiter` — its deadline passed, or its wait was cancelled.
    /// `true` when it really was queued; a waiter that already left reports
    /// `false`, so a late timeout can never wake a thread twice.
    pub fn remove(&mut self, waiter: Waiter) -> bool {
        self.chain
            .find(WAITERS, |w| *w == waiter)
            .is_some_and(|slot| self.chain.remove(WAITERS, slot).is_some())
    }

    /// Whether `waiter` is parked here.
    #[must_use]
    pub fn contains(&self, waiter: Waiter) -> bool {
        self.chain.find(WAITERS, |w| *w == waiter).is_some()
    }

    /// Number of parked waiters.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.chain.len(WAITERS)
    }

    /// Whether nobody is parked here.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Walk the queue oldest to newest, without waking anyone: what a
    /// diagnostic or a simulator inspects.
    pub fn iter(&self) -> impl Iterator<Item = Waiter> + '_ {
        self.chain.iter(WAITERS).copied()
    }
}

impl<const N: usize> Default for WaitQueue<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sol_abi::DOMAIN_ARGUMENT;
    use std::vec::Vec;

    /// An id that doubles as its own payload: the thread it names.
    const T0: Waiter = 100;
    const T1: Waiter = 101;
    const T2: Waiter = 102;

    type Queue = WaitQueue<3>;

    fn parked(queue: &Queue) -> Vec<Waiter> {
        queue.iter().collect()
    }

    #[test]
    fn waiters_wake_in_the_order_they_parked() {
        let mut queue = Queue::new();
        assert!(queue.is_empty());

        for waiter in [T1, T2, T0] {
            queue.enqueue(waiter).expect("room");
        }
        assert_eq!(parked(&queue), [T1, T2, T0], "oldest first");

        // First enqueued, first woken — three times, so order is not a
        // coincidence of one dequeue.
        assert_eq!(queue.dequeue(), Some(T1));
        assert_eq!(queue.dequeue(), Some(T2));
        assert_eq!(queue.dequeue(), Some(T0));
        assert!(queue.is_empty());
        assert!(
            queue.dequeue().is_none(),
            "waking an empty queue wakes nobody"
        );
    }

    #[test]
    fn a_thread_waits_once() {
        let mut queue = Queue::new();
        queue.enqueue(T1).expect("first");
        let err = queue.enqueue(T1).expect_err("the same thread again");
        assert_eq!(err.domain, DOMAIN_ARGUMENT);
        assert_eq!(err, ARGUMENT_INVALID_FIELD.with_detail(T1 as u32));
        assert_eq!(queue.len(), 1, "the refusal parked nobody");

        // After it left, it may wait again.
        assert_eq!(queue.dequeue(), Some(T1));
        queue.enqueue(T1).expect("a woken thread can wait again");
    }

    #[test]
    fn a_full_queue_refuses_the_next_waiter_and_keeps_its_own() {
        let mut queue = Queue::new();
        for waiter in [T0, T1, T2] {
            queue.enqueue(waiter).expect("fits");
        }
        let err = queue.enqueue(7).expect_err("fourth waiter, three slots");
        assert_eq!(err, sol_abi::RESOURCE_QUOTA_EXHAUSTED.with_detail(3));
        assert_eq!(parked(&queue), [T0, T1, T2]);

        // One wake frees one slot.
        assert_eq!(queue.dequeue(), Some(T0));
        queue.enqueue(7).expect("the freed slot is reusable");
        assert_eq!(parked(&queue), [T1, T2, 7]);
    }

    #[test]
    fn withdraw_reports_whether_the_waiter_was_really_parked() {
        let mut queue = Queue::new();
        for waiter in [T0, T1, T2] {
            queue.enqueue(waiter).expect("fits");
        }

        // The middle waiter times out: the other two keep their order.
        assert!(queue.remove(T1));
        assert!(!queue.contains(T1));
        assert_eq!(parked(&queue), [T0, T2]);

        // Head and tail.
        assert!(queue.remove(T0));
        assert!(queue.remove(T2));
        assert!(queue.is_empty());

        // A late second withdrawal of the same waiter is a no-op that says
        // so — the caller must not wake the thread a second time.
        assert!(!queue.remove(T2));
        assert!(!queue.remove(9), "a thread that never waited");
    }

    #[test]
    fn withdraw_heads_tails_and_a_reused_slot_keep_the_fifo_order() {
        let mut queue = Queue::new();
        queue.enqueue(T0).expect("fits");
        queue.enqueue(T1).expect("fits");
        // Remove the tail, then park another: the new tail must follow the
        // surviving head, not the slot that just left.
        assert!(queue.remove(T1));
        queue.enqueue(T2).expect("fits");
        assert_eq!(parked(&queue), [T0, T2]);

        // Remove the head: the queue must still drain oldest-first.
        assert!(queue.remove(T0));
        assert_eq!(queue.dequeue(), Some(T2));
        assert!(queue.is_empty());
    }
}
