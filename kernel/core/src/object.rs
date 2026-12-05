// SPDX-License-Identifier: Apache-2.0 OR MIT
//! The kernel object table: identity, reference counts, and the destroy
//! queue (§3.2, M1 1.3).
//!
//! Every kernel object occupies one slot here and one cell in its kind's
//! pool (the pools live on [`crate::kernel::Kernel`]). The slot holds only
//! identity and bookkeeping — never a payload — because the payloads differ
//! by orders of magnitude (a process carries a whole handle table; a Vmar is
//! empty), and a table of enums would charge every slot for the largest.
//!
//! Three rules make the table safe to reason about:
//!
//! - **A destroyed identity never resolves again.** Re-allocating a slot
//!   bumps its generation (`1..`, `0` skipped on wrap — the same contract as
//!   handle and object generations), so a stale [`KoId`] refuses instead of
//!   naming the new occupant.
//! - **Every reference is counted at one choke point.** `refs` counts the
//!   handle slots naming the object anywhere (including messages in flight)
//!   plus the structural kernel references (a child job holds one on its
//!   parent job; a process holds one on its job and on its root Vmar; a
//!   thread holds one on its process). All mutations go through
//!   [`ObjectTable::add_ref`] / [`ObjectTable::release_ref`] — the kernel's
//!   mint/drop paths, never ad-hoc arithmetic.
//! - **Destruction is queued, never recursive.** When `refs` reaches zero
//!   the slot is marked; the kernel drains marked slots lowest-index-first
//!   iteratively. A destructor that releases more references marks more
//!   slots and the same loop picks them up — a kill cascade of any depth is
//!   a `while let`, not a call stack (the M1.3 exit criterion: no kill
//!   cascade may recurse).
//!
//! The **payer** of each slot — the process charged for the object's
//! existence (§3.6, F A21) — is recorded here so the refund finds its
//! account even if the payer has since exited (its record survives as a
//! tombstone) or was itself destroyed first (the refund is then skipped: a
//! destroyed process has no counter left to credit).
//!
//! Status: M1 1.3 (`docs/plan/21-roadmap.md`).

use core::result::Result;
use sol_abi::{INTERNAL_CORRUPT_STATE, ObjType, RESOURCE_QUOTA_EXHAUSTED, SolError};

use crate::koid::KoId;

/// One object-table slot: identity and bookkeeping, no payload.
#[derive(Clone, Copy)]
struct ObjSlot {
    /// The occupant's generation; `0` never minted, bumped at re-alloc.
    generation: u32,
    /// A live object occupies the slot.
    live: bool,
    /// Set when `refs` reached zero; the kernel's drain destroys it.
    pending: bool,
    /// Handle slots naming the object anywhere, plus structural kernel
    /// references. Zero means nothing can reach the object any more.
    refs: u32,
    /// The table handles naming the object (in any process's table) —
    /// user-space reachability, distinct from `refs`: a channel whose
    /// message queues hold its own records can have `refs > 0` while no
    /// table handle names it anywhere, which makes it unreachable
    /// forever unless reachability, not raw refs, drives destruction.
    handles: u32,
    /// The object's type — the pool the `cell` indexes.
    kind: ObjType,
    /// The object's cell in its kind's pool.
    cell: u32,
    /// The process charged for this object's existence; refunded at destroy.
    payer: KoId,
}

impl ObjSlot {
    const EMPTY: Self = Self {
        generation: 0,
        live: false,
        pending: false,
        refs: 0,
        handles: 0,
        kind: ObjType::PROCESS,
        cell: 0,
        payer: KoId::from_packed(0),
    };
}

/// What one live object looks like, copied out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ObjSnapshot {
    /// The object's type.
    pub kind: ObjType,
    /// The object's cell in its kind's pool.
    pub cell: u32,
    /// Current reference count.
    pub refs: u32,
    /// The process charged for the object.
    pub payer: KoId,
}

/// The outcome of releasing one reference.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Released {
    /// The object is still referenced.
    Alive,
    /// That was the last reference: the object is queued for destruction.
    Final,
}

/// One object the drain must destroy, copied out before any destructor runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PendingDestroy {
    /// The identity being destroyed — what parent lists must delist.
    pub id: KoId,
    /// The table slot to finish.
    pub index: usize,
    /// The object's type — which pool to empty.
    pub kind: ObjType,
    /// The pool cell to empty.
    pub cell: u32,
    /// The process to refund.
    pub payer: KoId,
}

/// A fixed-capacity object table.
pub struct ObjectTable<const N: usize> {
    slots: [ObjSlot; N],
}

impl<const N: usize> ObjectTable<N> {
    /// An empty table.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            slots: [ObjSlot::EMPTY; N],
        }
    }

    /// Allocate a slot for a new object of `kind` living in pool cell
    /// `cell`, charged to `payer`.
    ///
    /// The new object holds **no references**: creating it and making it
    /// reachable (a handle, a structural link) are separate steps, and the
    /// kernel's create paths mint the first reference back-to-back. A full
    /// table refuses with `RESOURCE_QUOTA_EXHAUSTED` (`detail` = the
    /// capacity) — local and deterministic (F A21).
    pub fn alloc(&mut self, kind: ObjType, cell: u32, payer: KoId) -> Result<KoId, SolError> {
        let mut i = 0;
        while i < N {
            if !self.slots[i].live {
                let mut generation = self.slots[i].generation.wrapping_add(1);
                if generation == 0 {
                    generation = 1;
                }
                self.slots[i] = ObjSlot {
                    generation,
                    live: true,
                    pending: false,
                    refs: 0,
                    handles: 0,
                    kind,
                    cell,
                    payer,
                };
                return Ok(KoId::mint(i as u32, generation));
            }
            i += 1;
        }
        Err(RESOURCE_QUOTA_EXHAUSTED.with_detail(N as u32))
    }

    /// Whether any slot is free (peek, for check-then-mutate sequences).
    #[must_use]
    pub const fn has_free(&self) -> bool {
        let mut i = 0;
        while i < N {
            if !self.slots[i].live {
                return true;
            }
            i += 1;
        }
        false
    }

    /// Copy out what `id` names; `None` for a stale, forged, or destroyed
    /// identity.
    #[must_use]
    pub const fn snapshot(&self, id: KoId) -> Option<ObjSnapshot> {
        let index = id.index() as usize;
        if index >= N || !self.slots[index].live || self.slots[index].generation != id.generation()
        {
            return None;
        }
        let slot = self.slots[index];
        Some(ObjSnapshot {
            kind: slot.kind,
            cell: slot.cell,
            refs: slot.refs,
            payer: slot.payer,
        })
    }

    /// The type `id` names, or `None`.
    #[must_use]
    pub const fn kind_of(&self, id: KoId) -> Option<ObjType> {
        // (`Option::map` is not const-stable; match explicitly.)
        match self.snapshot(id) {
            Some(snap) => Some(snap.kind),
            None => None,
        }
    }

    /// Count one more table handle naming `id` — called by the kernel's
    /// mint choke point, which is the only path that creates table
    /// handles.
    pub(crate) fn note_table_mint(&mut self, id: KoId) -> Result<(), SolError> {
        if self.snapshot(id).is_none() {
            return Err(INTERNAL_CORRUPT_STATE.with_detail(id.index()));
        }
        self.slots[id.index() as usize].handles += 1;
        #[cfg(test)]
        if self.slots[id.index() as usize].kind == ObjType::CHANNEL {
            std::eprintln!(
                "PROBE mint channel handles={}",
                self.slots[id.index() as usize].handles
            );
        }
        Ok(())
    }

    /// Count one table handle fewer. Returns the remaining count — the
    /// kernel decides what zero reachability means per kind.
    pub(crate) fn note_table_drop(&mut self, id: KoId) -> Result<u32, SolError> {
        if self.snapshot(id).is_none() {
            return Err(INTERNAL_CORRUPT_STATE.with_detail(id.index()));
        }
        let slot = &mut self.slots[id.index() as usize];
        slot.handles = slot.handles.saturating_sub(1);
        #[cfg(test)]
        if slot.kind == ObjType::CHANNEL {
            std::eprintln!("PROBE drop channel handles={}", slot.handles);
        }
        Ok(slot.handles)
    }

    /// Queue an object for destruction regardless of its reference count —
    /// the reachability rule: a channel no table handle names anywhere can
    /// never be reached again (its own in-flight records pin its refs), so
    /// the kernel destroys it and its records' releases ride the drain.
    pub(crate) fn mark_pending(&mut self, id: KoId) -> Result<(), SolError> {
        if self.snapshot(id).is_none() {
            return Err(INTERNAL_CORRUPT_STATE.with_detail(id.index()));
        }
        self.slots[id.index() as usize].pending = true;
        #[cfg(test)]
        std::eprintln!("PROBE mark_pending id={id:?}");
        Ok(())
    }

    /// Live object count — diagnostics and tests. the initial process pays
    /// for itself, and its id did not exist when its slot was allocated).
    pub(crate) fn set_payer(&mut self, id: KoId, payer: KoId) -> Result<(), SolError> {
        if self.snapshot(id).is_none() {
            return Err(INTERNAL_CORRUPT_STATE.with_detail(id.index()));
        }
        self.slots[id.index() as usize].payer = payer;
        Ok(())
    }

    /// Add one reference. Refusing here instead of panicking keeps every
    /// caller on the `Result` path; a call on a dead identity is a kernel
    /// bug (`INTERNAL_CORRUPT_STATE`), never a wire answer.
    pub fn add_ref(&mut self, id: KoId) -> Result<(), SolError> {
        let index = id.index() as usize;
        if index >= N || !self.slots[index].live || self.slots[index].generation != id.generation()
        {
            return Err(INTERNAL_CORRUPT_STATE.with_detail(id.packed() as u32));
        }
        if self.slots[index].refs == u32::MAX {
            // Unreachable with bounded tables and pools: every reference
            // corresponds to a handle slot or a structural link, and both
            // are bounded far below u32::MAX. A different answer would hide
            // a bookkeeping bug, so it fails loudly instead.
            return Err(INTERNAL_CORRUPT_STATE.with_detail(index as u32));
        }
        self.slots[index].refs += 1;
        Ok(())
    }

    /// Release one reference. The last release queues the object for
    /// destruction ([`Released::Final`]); releasing an object that nothing
    /// references is a kernel bug, reported, never ignored.
    pub fn release_ref(&mut self, id: KoId) -> Result<Released, SolError> {
        let index = id.index() as usize;
        if index >= N || !self.slots[index].live || self.slots[index].generation != id.generation()
        {
            return Err(INTERNAL_CORRUPT_STATE.with_detail(id.packed() as u32));
        }
        if self.slots[index].refs == 0 {
            return Err(INTERNAL_CORRUPT_STATE.with_detail(index as u32));
        }
        self.slots[index].refs -= 1;
        if self.slots[index].refs == 0 {
            self.slots[index].pending = true;
            #[cfg(test)]
            if self.slots[index].kind == ObjType::CHANNEL {
                std::eprintln!("PROBE refs-zero channel slot={index}");
            }
            Ok(Released::Final)
        } else {
            Ok(Released::Alive)
        }
    }

    /// Take the lowest-indexed destruction-queued object, if any, clearing
    /// its mark. The drain runs this until it returns `None`; a destructor
    /// that queues more objects (releasing the last reference of a
    /// dependency) is picked up by the same loop.
    pub fn take_pending(&mut self) -> Option<PendingDestroy> {
        let mut i = 0;
        while i < N {
            if self.slots[i].live && self.slots[i].pending {
                self.slots[i].pending = false;
                return Some(PendingDestroy {
                    id: KoId::mint(i as u32, self.slots[i].generation),
                    index: i,
                    kind: self.slots[i].kind,
                    cell: self.slots[i].cell,
                    payer: self.slots[i].payer,
                });
            }
            i += 1;
        }
        None
    }

    /// Finish a taken destruction: the slot is free for re-allocation (the
    /// generation stays until then, so stale ids keep refusing).
    pub fn finish_destroy(&mut self, index: usize) {
        if index < N {
            self.slots[index].live = false;
            self.slots[index].refs = 0;
        }
    }

    /// The table-handle count of a live object (0 when absent).
    #[must_use]
    pub(crate) const fn handles_of(&self, id: KoId) -> u32 {
        let index = id.index() as usize;
        if index >= N || !self.slots[index].live || self.slots[index].generation != id.generation()
        {
            return 0;
        }
        self.slots[index].handles
    }

    /// Live objects of one kind.
    #[must_use]
    pub const fn count_kind(&self, kind: ObjType) -> u32 {
        let mut live = 0;
        let mut i = 0;
        while i < N {
            if self.slots[i].live && self.slots[i].kind as u8 == kind as u8 {
                live += 1;
            }
            i += 1;
        }
        live
    }

    /// Live object count — diagnostics and tests.
    #[must_use]
    pub const fn live_objects(&self) -> u32 {
        let mut live = 0;
        let mut i = 0;
        while i < N {
            if self.slots[i].live {
                live += 1;
            }
            i += 1;
        }
        live
    }
}

impl<const N: usize> Default for ObjectTable<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sol_abi::DOMAIN_INTERNAL;

    const PAYER: KoId = KoId::from_packed(1u64 << 32); // index 0, generation 1

    fn job_id(index: u32, generation: u32) -> KoId {
        KoId::mint(index, generation)
    }

    #[test]
    fn alloc_mints_generation_carrying_ids_that_never_repeat_an_occupant() {
        let mut table = ObjectTable::<4>::new();
        let first = table.alloc(ObjType::JOB, 0, PAYER).expect("fresh table");
        assert_eq!(first.index(), 0);
        assert!(first.generation() >= 1);
        assert_eq!(table.live_objects(), 1);

        let snap = table.snapshot(first).expect("live");
        assert_eq!(snap.kind, ObjType::JOB);
        assert_eq!(snap.cell, 0);
        assert_eq!(snap.refs, 0);
        assert_eq!(snap.payer, PAYER);

        // Destroy and re-allocate the same slot: the generation moves.
        table.finish_destroy(first.index() as usize);
        let second = table.alloc(ObjType::JOB, 1, PAYER).expect("reuse");
        assert_eq!(second.index(), 0, "first-fit takes the freed slot");
        assert_ne!(
            second.generation(),
            first.generation(),
            "re-alloc bumps the generation"
        );
        assert_eq!(table.snapshot(first), None, "the stale id names nothing");
        assert_eq!(table.snapshot(second).map(|s| s.cell), Some(1));
    }

    #[test]
    fn a_full_table_refuses_with_the_capacity_in_detail() {
        let mut table = ObjectTable::<2>::new();
        table.alloc(ObjType::JOB, 0, PAYER).expect("1/2");
        table.alloc(ObjType::JOB, 1, PAYER).expect("2/2");
        let err = table.alloc(ObjType::JOB, 0, PAYER).expect_err("full");
        assert_eq!(err, RESOURCE_QUOTA_EXHAUSTED.with_detail(2));
        assert!(!table.has_free());
        assert_eq!(table.live_objects(), 2);
    }

    #[test]
    fn stale_forged_and_destroyed_ids_snapshot_as_none() {
        let mut table = ObjectTable::<4>::new();
        let id = table.alloc(ObjType::PROCESS, 0, PAYER).expect("fresh");

        // A forged generation on a live slot.
        assert_eq!(
            table.snapshot(job_id(id.index(), id.generation() + 7)),
            None
        );
        // Generation 0 never mints.
        assert_eq!(table.snapshot(job_id(id.index(), 0)), None);
        // Outside the table.
        assert_eq!(table.snapshot(job_id(9, 1)), None);
        // Destroyed: gone, though the slot is reusable.
        table.finish_destroy(id.index() as usize);
        assert_eq!(table.snapshot(id), None);
    }

    #[test]
    fn the_last_release_queues_destruction_and_the_drain_takes_lowest_first() {
        let mut table = ObjectTable::<4>::new();
        let a = table.alloc(ObjType::JOB, 0, PAYER).expect("a");
        let b = table.alloc(ObjType::JOB, 1, PAYER).expect("b");
        table.add_ref(a).expect("live");
        table.add_ref(a).expect("live");
        table.add_ref(b).expect("live");

        // Two of three references released: alive.
        assert_eq!(table.release_ref(a), Ok(Released::Alive));
        assert!(table.take_pending().is_none(), "nothing queued yet");
        // The last one queues.
        assert_eq!(table.release_ref(a), Ok(Released::Final));
        let pending = table.take_pending().expect("queued");
        assert_eq!(pending.index, a.index() as usize);
        assert_eq!(pending.payer, PAYER);
        // The slot is not free until the drain finishes it.
        assert_eq!(table.snapshot(a).map(|s| s.refs), Some(0));
        table.finish_destroy(pending.index);
        assert_eq!(table.snapshot(a), None);
        // `b` still holds its reference and stays untouched.
        assert_eq!(table.snapshot(b).map(|s| s.refs), Some(1));
        assert!(table.take_pending().is_none());
    }

    #[test]
    fn refcount_abuse_is_reported_as_a_kernel_bug_not_a_wire_answer() {
        let mut table = ObjectTable::<2>::new();
        let id = table.alloc(ObjType::JOB, 0, PAYER).expect("fresh");

        // Over-release: refs would go negative.
        let err = table.release_ref(id).expect_err("no references to release");
        assert_eq!(err.domain, DOMAIN_INTERNAL);
        assert_eq!(err, INTERNAL_CORRUPT_STATE.with_detail(id.index()));
        // Dead identity.
        table.finish_destroy(id.index() as usize);
        let err = table.add_ref(id).expect_err("the object is gone");
        assert_eq!(err.domain, DOMAIN_INTERNAL);
    }

    #[test]
    fn wrap_skips_generation_zero_so_a_zeroed_word_never_resolves() {
        let mut table = ObjectTable::<1>::new();
        let id = table.alloc(ObjType::JOB, 0, PAYER).expect("fresh");
        // Age the slot to the wrap boundary, destroy, re-allocate: the next
        // generation would be 0, and must continue at 1 instead.
        table.slots[id.index() as usize].generation = u32::MAX;
        table.finish_destroy(id.index() as usize);
        let wrapped = table.alloc(ObjType::JOB, 0, PAYER).expect("reuse");
        assert_eq!(wrapped.generation(), 1, "0 is skipped");
        // The zeroed word names nothing (the slot's generation is 1 now).
        assert_eq!(table.snapshot(job_id(wrapped.index(), 0)), None);
        // And several wraps later it is still true.
        for _ in 0..3 {
            table.finish_destroy(wrapped.index() as usize);
            let next = table.alloc(ObjType::JOB, 0, PAYER).expect("reuse");
            assert!(next.generation() >= 1);
        }
    }
}
