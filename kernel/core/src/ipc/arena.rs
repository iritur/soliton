// SPDX-License-Identifier: Apache-2.0 OR MIT
//! A fixed-capacity arena of index-linked FIFO chains: the storage under
//! [`super::wait`] and [`super::channel`].
//!
//! One arena holds every item of every chain, so a capacity limit is a single
//! number the refusal can name — for a channel pair, the combined depth
//! budget of both directions (`17-architecture.md` §3.4 rule one: "a dead
//! peer must not corrupt or hang the survivor"). Items are linked through slot
//! indices, never pointers (§3.4), and an index that falls outside this
//! arena's own arrays is a kernel bug that reports as "not found", never as a
//! dereference.
//!
//! Private to the IPC subtree: nothing outside `ipc/` names this type.

use core::result::Result;
use sol_abi::{RESOURCE_QUOTA_EXHAUSTED, SolError};

/// Chain end and empty free list. `u32::MAX` cannot index a real slot, so a
/// link is always either `NIL` or inside `0..N`.
pub(super) const NIL: u32 = u32::MAX;

/// `N` slots holding the items of `CHAINS` independent FIFO chains plus one
/// free list, all threaded through `link`.
#[derive(Clone, Copy)]
pub(super) struct Arena<T: Copy, const N: usize, const CHAINS: usize> {
    items: [Option<T>; N],
    /// `link[i]` names the next slot of whatever list `i` sits on — its chain,
    /// or the free list while it is unoccupied.
    link: [u32; N],
    /// Per chain: oldest and newest occupied slot, `NIL` while the chain is empty.
    head: [u32; CHAINS],
    tail: [u32; CHAINS],
    count: [u32; CHAINS],
    /// Free-list head, `NIL` when every slot is in use.
    free: u32,
}

impl<T: Copy, const N: usize, const CHAINS: usize> Arena<T, N, CHAINS> {
    /// An empty arena: every slot free and chained `0, 1, …`.
    #[must_use]
    pub(super) const fn new() -> Self {
        let mut link = [NIL; N];
        let mut i = 0;
        while i + 1 < N {
            link[i] = i as u32 + 1;
            i += 1;
        }
        Self {
            items: [None; N],
            link,
            head: [NIL; CHAINS],
            tail: [NIL; CHAINS],
            count: [0; CHAINS],
            free: if N == 0 { NIL } else { 0 },
        }
    }

    /// Take a slot off the free list and fill it with `item`.
    ///
    /// The free list is shared by every chain, so "full" is one condition for
    /// the whole arena: `RESOURCE_QUOTA_EXHAUSTED` with the capacity in
    /// `detail`. The slot is not yet on any chain — pair this with
    /// [`Arena::push_back`].
    pub(super) fn alloc(&mut self, item: T) -> Result<u32, SolError> {
        if self.free == NIL {
            return Err(RESOURCE_QUOTA_EXHAUSTED.with_detail(N as u32));
        }
        let slot = self.free;
        self.free = self.link[slot as usize];
        self.items[slot as usize] = Some(item);
        self.link[slot as usize] = NIL;
        Ok(slot)
    }

    /// Append `slot` as the newest item of `chain`.
    pub(super) fn push_back(&mut self, chain: usize, slot: u32) {
        self.link[slot as usize] = NIL;
        if self.head[chain] == NIL {
            self.head[chain] = slot;
        } else {
            self.link[self.tail[chain] as usize] = slot;
        }
        self.tail[chain] = slot;
        self.count[chain] += 1;
    }

    /// Take the oldest item of `chain`.
    pub(super) fn pop_front(&mut self, chain: usize) -> Option<T> {
        let slot = self.head[chain];
        if slot == NIL {
            return None;
        }
        self.head[chain] = self.link[slot as usize];
        if self.head[chain] == NIL {
            self.tail[chain] = NIL;
        }
        self.count[chain] -= 1;
        self.release(slot)
    }

    /// Remove `slot` from `chain`, wherever it sits; `None` when the slot is
    /// not on that chain (including any index outside the arena).
    pub(super) fn remove(&mut self, chain: usize, slot: u32) -> Option<T> {
        if slot as usize >= N {
            return None;
        }
        let mut cur = self.head[chain];
        let mut prev = NIL;
        while cur != NIL && cur != slot {
            prev = cur;
            cur = self.link[cur as usize];
        }
        if cur != slot {
            return None;
        }
        if prev == NIL {
            self.head[chain] = self.link[slot as usize];
        } else {
            self.link[prev as usize] = self.link[slot as usize];
        }
        if self.tail[chain] == slot {
            self.tail[chain] = prev;
        }
        self.count[chain] -= 1;
        self.release(slot)
    }

    /// Empty `slot` back onto the free list and hand out what it held.
    fn release(&mut self, slot: u32) -> Option<T> {
        let item = self.items[slot as usize].take();
        self.link[slot as usize] = self.free;
        self.free = slot;
        item
    }

    /// Number of items on `chain`.
    #[must_use]
    pub(super) const fn len(&self, chain: usize) -> usize {
        self.count[chain] as usize
    }

    /// The first slot of `chain` whose item satisfies `pred`.
    pub(super) fn find(&self, chain: usize, pred: impl Fn(&T) -> bool) -> Option<u32> {
        let mut cur = self.head[chain];
        while cur != NIL {
            if let Some(item) = self.items[cur as usize]
                && pred(&item)
            {
                return Some(cur);
            }
            cur = self.link[cur as usize];
        }
        None
    }

    /// Walk `chain` oldest to newest.
    pub(super) fn iter(&self, chain: usize) -> ChainIter<'_, T, N, CHAINS> {
        ChainIter {
            arena: self,
            next: self.head[chain],
        }
    }
}

/// Oldest-to-newest cursor over one chain.
pub(super) struct ChainIter<'a, T: Copy, const N: usize, const CHAINS: usize> {
    arena: &'a Arena<T, N, CHAINS>,
    next: u32,
}

impl<'a, T: Copy, const N: usize, const CHAINS: usize> Iterator for ChainIter<'a, T, N, CHAINS> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        let slot = self.next;
        if slot == NIL {
            return None;
        }
        let arena = self.arena;
        // The slot is on a chain, so it is occupied and in range by
        // construction: only `push_back` puts a slot on a chain, and only
        // `alloc` hands out slots.
        self.next = arena.link[slot as usize];
        arena.items[slot as usize].as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    /// Two chains of four slots in all tests: enough to wrap the free list
    /// and to hold a head, a middle and a tail item.
    type Four = Arena<u32, 4, 2>;

    fn push(arena: &mut Four, chain: usize, item: u32) {
        let slot = arena.alloc(item).expect("room");
        arena.push_back(chain, slot);
    }

    fn drain(arena: &mut Four, chain: usize) -> Vec<u32> {
        let mut out = Vec::new();
        while let Some(item) = arena.pop_front(chain) {
            out.push(item);
        }
        out
    }

    #[test]
    fn chains_are_independent_fifos_over_one_pool_of_slots() {
        let mut arena = Four::new();
        push(&mut arena, 0, 10);
        push(&mut arena, 1, 21);
        push(&mut arena, 0, 11);
        push(&mut arena, 1, 22);

        assert_eq!(arena.len(0), 2);
        assert_eq!(arena.len(1), 2);
        assert_eq!(arena.iter(0).copied().collect::<Vec<_>>(), [10, 11]);
        assert_eq!(arena.iter(1).copied().collect::<Vec<_>>(), [21, 22]);

        // Popping one chain never disturbs the other's order.
        assert_eq!(arena.pop_front(1), Some(21));
        assert_eq!(drain(&mut arena, 0), [10, 11]);
        assert_eq!(drain(&mut arena, 1), [22]);
    }

    #[test]
    fn a_full_arena_refuses_every_chain_with_the_capacity_in_detail() {
        let mut arena = Four::new();
        for i in 0..4 {
            push(&mut arena, usize::from(i % 2 == 1), i);
        }
        let err = arena.alloc(99).expect_err("all four slots are taken");
        assert_eq!(err, RESOURCE_QUOTA_EXHAUSTED.with_detail(4));
        assert_eq!(arena.len(0) + arena.len(1), 4, "the refusal stored nothing");
    }

    #[test]
    fn freed_slots_are_reused_and_keep_their_chain_order() {
        let mut arena = Four::new();
        push(&mut arena, 0, 1);
        push(&mut arena, 0, 2);
        assert_eq!(arena.pop_front(0), Some(1));
        // The freed slot is reused; the chain still reads oldest-first.
        push(&mut arena, 0, 3);
        assert_eq!(drain(&mut arena, 0), [2, 3]);
    }

    #[test]
    fn remove_takes_head_middle_and_tail_without_breaking_the_chain() {
        // Head.
        let mut arena = Four::new();
        push(&mut arena, 0, 1);
        push(&mut arena, 0, 2);
        push(&mut arena, 0, 3);
        assert_eq!(
            arena.remove(0, arena.find(0, |i| *i == 1).unwrap()),
            Some(1)
        );
        assert_eq!(drain(&mut arena, 0), [2, 3]);

        // Middle.
        push(&mut arena, 0, 4);
        push(&mut arena, 0, 5);
        push(&mut arena, 0, 6);
        assert_eq!(
            arena.remove(0, arena.find(0, |i| *i == 5).unwrap()),
            Some(5)
        );
        assert_eq!(drain(&mut arena, 0), [4, 6]);

        // Tail: the tail pointer must move back to the new last slot, or the
        // next push lands after a slot that is no longer on the chain.
        push(&mut arena, 0, 7);
        push(&mut arena, 0, 8);
        assert_eq!(
            arena.remove(0, arena.find(0, |i| *i == 8).unwrap()),
            Some(8)
        );
        push(&mut arena, 0, 9);
        assert_eq!(drain(&mut arena, 0), [7, 9]);

        // The last item of all: the chain becomes empty and reusable.
        push(&mut arena, 0, 10);
        let last = arena.find(0, |i| *i == 10).unwrap();
        assert_eq!(arena.remove(0, last), Some(10));
        assert!(arena.iter(0).next().is_none());
        push(&mut arena, 0, 11);
        assert_eq!(drain(&mut arena, 0), [11]);
    }

    #[test]
    fn remove_refuses_slots_that_are_not_on_the_chain() {
        let mut arena = Four::new();
        assert_eq!(arena.remove(0, 0), None, "empty chain");
        push(&mut arena, 1, 5);
        let on_other_chain = arena.find(1, |_| true).unwrap();
        assert_eq!(
            arena.remove(0, on_other_chain),
            None,
            "a slot belongs to exactly one chain"
        );
        assert_eq!(
            arena.remove(0, NIL),
            None,
            "the chain-end sentinel is not a slot"
        );
        assert_eq!(arena.remove(0, 4), None, "past the arena");
        assert_eq!(
            arena.pop_front(1),
            Some(5),
            "the refused calls changed nothing"
        );
    }

    #[test]
    fn an_arena_without_slots_refuses_everything_and_holds_nothing() {
        let mut arena = Arena::<u32, 0, 1>::new();
        assert!(arena.alloc(1).is_err());
        assert!(arena.pop_front(0).is_none());
        assert_eq!(arena.len(0), 0);
        assert!(arena.iter(0).next().is_none());
    }
}
