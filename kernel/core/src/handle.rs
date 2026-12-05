// SPDX-License-Identifier: Apache-2.0 OR MIT
//! The generation-carrying handle table (§3.2/§3.3, M1 1.3 first slice).
//!
//! A handle is `(object, type, rights)`; this slice owns the pure table logic —
//! handle *values* that carry a generation, per-type rights masks minted only
//! through [`sol_abi::ObjType::valid_rights`], duplication that can only
//! narrow ([`sol_abi::Rights::narrow`]), and iterative revocation that reaches
//! every derivation descendant (§3.2 "a revoke reaches every descendant",
//! F A20). Objects themselves are not modeled here: a slot stores the type and
//! the rights mask, nothing more, so the whole module is pure logic over owned
//! structures — no allocator, no hardware, host-testable.
//!
//! Semantics pinned by `17-architecture.md`:
//! - **A handle value carries a generation.** A value that has been closed can
//!   never resolve again — not to the same slot while it sits empty, and never
//!   to a new occupant after the slot is re-minted.
//! - **Deriving can only narrow.** `duplicate` refuses any requested mask the
//!   source does not already hold, and a source without `Rights::DUPLICATE`
//!   cannot derive at all.
//! - **A revoke reaches descendants.** Every handle duplicated from a handle
//!   (transitively) dies with it. `close` removes exactly one handle and
//!   re-links its children to its own parent, so a later revoke still reaches
//!   them; independently closed ancestors never resurrect authority.
//!
//! Reuses the error catalogue of ADR-026 rather than a parallel vocabulary:
//! resolution failures are `AUTHORITY_REVOKED` (a minted value whose
//! capability has died) or `AUTHORITY_MISSING_CAPABILITY` (a value that never
//! named anything — generation `0` is unmintable), out-of-range slot indices
//! are `ARGUMENT_INVALID_FIELD`, widening/unduplicatable derivation is
//! `AUTHORITY_MISSING_RIGHT`, and a full table is `RESOURCE_QUOTA_EXHAUSTED`.
//!
//! Status: M1 1.3 first slice (`docs/plan/21-roadmap.md`).

#![deny(unsafe_code)]
// The crate stays on the `unsafe` allow-list (ADR-001) for later slices, but
// this module is pure logic: re-forbidding `unsafe_code` here makes the
// zero-unsafe guarantee machine-checked instead of review-checked.

use core::result::Result;
use sol_abi::{
    ARGUMENT_INVALID_FIELD, AUTHORITY_MISSING_CAPABILITY, AUTHORITY_MISSING_RIGHT,
    AUTHORITY_REVOKED, ObjType, RESOURCE_QUOTA_EXHAUSTED, Rights, SolError,
};

use crate::koid::KoId;

/// A generation-carrying handle value (§3.3).
///
/// `index` names a slot of one process's table; `generation` names the
/// occupant that minted the value. The value alone is unvalidated input —
/// every use resolves it through a table, which refuses whatever does not
/// name a live, generation-matching occupant, so a closed value can never
/// name a new object.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Handle {
    index: u32,
    generation: u32,
}

impl Handle {
    /// Reassemble a handle value from its halves (wire decode, or a forged
    /// probe in tests). No validation happens here by design — the table is
    /// the only authority on what a value names.
    #[must_use]
    pub const fn from_raw(index: u32, generation: u32) -> Self {
        Self { index, generation }
    }

    /// The table slot the value names.
    #[must_use]
    pub const fn index(self) -> u32 {
        self.index
    }

    /// The occupant generation that minted the value.
    #[must_use]
    pub const fn generation(self) -> u32 {
        self.generation
    }

    /// Pack into one 64-bit word (`generation` high, `index` low) — the shape
    /// a future wire encoding will carry; no component today reads it.
    #[must_use]
    pub const fn packed(self) -> u64 {
        ((self.generation as u64) << 32) | self.index as u64
    }

    /// Unpack [`Handle::packed`].
    #[must_use]
    pub const fn from_packed(bits: u64) -> Self {
        Self::from_raw(bits as u32, (bits >> 32) as u32)
    }
}

/// Parent link meaning "this handle was created, not derived": it has no
/// derivation parent to be revoked through.
const NO_PARENT: u32 = u32::MAX;

/// Where a derivation parent lives: a slot of one table, with that table's
/// occupant generation at duplicate time.
///
/// `owner` is `None` when the parent lives in *this* table — every wave-1
/// link, and every standalone use. The kernel's tables carry `Some(owner)`:
/// a copy made for transfer is a child of the handle it came from (§3.2),
/// and that handle lives in the granting process's table, so a revoke must
/// reach across tables (the kernel's revoke walks them).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Link {
    /// The process whose table holds the parent handle; `None` = this table.
    pub(crate) owner: Option<KoId>,
    /// The parent handle's slot.
    pub(crate) slot: u32,
    /// The parent slot's generation when the link was made.
    pub(crate) generation: u32,
}

impl Link {
    /// A link to slot `slot` of *this* table.
    pub(crate) const fn local(slot: u32, generation: u32) -> Self {
        Self {
            owner: None,
            slot,
            generation,
        }
    }

    /// "Created, not derived."
    pub(crate) const NONE: Self = Self {
        owner: None,
        slot: NO_PARENT,
        generation: 0,
    };

    /// Whether the link names a real parent (as opposed to [`Link::NONE`]).
    pub(crate) const fn is_linked(self) -> bool {
        self.slot != NO_PARENT
    }
}

/// One handle released from a table: what it named, what it carried, and
/// the derivation lineage it sat on.
///
/// `close` and the kernel's take path both produce this: the kernel needs
/// the object reference and the lineage to keep reference counts and
/// revocation correct across tables; a standalone `close` only discards it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct RemovedHandle {
    /// The kernel object the handle named, when the table knows one
    /// (kernel-minted handles always do; standalone `insert` mints handles
    /// whose object lives outside this table's model).
    pub(crate) obj: Option<KoId>,
    /// The object type every use was checked against.
    pub(crate) ty: ObjType,
    /// The rights mask the handle carried.
    pub(crate) rights: Rights,
    /// The derivation lineage the handle sat on — a child of the handle it
    /// was duplicated from, possibly in another table.
    pub(crate) lineage: Link,
    /// The generation of the slot the handle occupied — what a revoke's
    /// dead-set records, so descendants' links can be matched against the
    /// dying slot exactly.
    pub(crate) slot_generation: u32,
    /// The slot the handle occupied — the absolute location a revoke's
    /// dead-set records alongside the generation.
    pub(crate) slot: u32,
}

/// One table slot. Copy-out, then validate (§3.4): nothing here is shared
/// between cores, and every accessor copies the fields out before deciding.
#[derive(Clone, Copy)]
struct Slot {
    /// Generation of the current occupant while `occupied`, or of the
    /// immediately-past occupant once freed. `0` names a slot that has never
    /// held a handle, so no minted value (generation `>= 1`) can match it.
    generation: u32,
    occupied: bool,
    /// The object type every use of this handle is checked against.
    /// Meaningless while `!occupied` (`EMPTY`'s placeholder is never read).
    obj: ObjType,
    /// The kernel object this handle names, when the table was minted by
    /// the kernel. `None` only for standalone-minted handles
    /// ([`HandleTable::insert`]), whose object is outside this table's
    /// model; the kernel never mints through that path.
    obj_id: Option<KoId>,
    /// The rights mask, always a subset of `obj`'s vocabulary — kept by
    /// checking every stored mask through `ObjType::valid_rights` at mint.
    rights: Rights,
    /// Derivation parent. The link stays valid only while that slot still
    /// holds that occupant, which is what makes revocation reach exactly
    /// the descendants and nothing else.
    parent: Link,
}

impl Slot {
    /// The empty, never-minted slot a fresh table is filled with. `obj`'s
    /// `PROCESS` placeholder is unreachable: every read is gated on `occupied`.
    const EMPTY: Self = Self {
        generation: 0,
        occupied: false,
        obj: ObjType::PROCESS,
        obj_id: None,
        rights: Rights::EMPTY,
        parent: Link::NONE,
    };
}

/// A fixed-capacity handle table (§3.2). Pure logic over owned storage: the
/// owner picks `CAPACITY` and where the array lives.
///
/// The `unsafe`-free guarantee is module policy (`#![deny(unsafe_code)]`
/// above); the crate itself stays on the ADR-001 allow-list for later slices.
#[derive(Clone, Copy)]
pub struct HandleTable<const CAPACITY: usize> {
    slots: [Slot; CAPACITY],
}

impl<const CAPACITY: usize> HandleTable<CAPACITY> {
    /// An empty table: every slot never-minted.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            slots: [Slot::EMPTY; CAPACITY],
        }
    }

    /// Number of live handles.
    #[must_use]
    pub const fn live_handles(&self) -> u32 {
        let mut live = 0;
        let mut i = 0;
        while i < CAPACITY {
            if self.slots[i].occupied {
                live += 1;
            }
            i += 1;
        }
        live
    }

    /// Resolve a handle value to its live slot index, or refuse.
    ///
    /// The refusal mapping (ADR-026 catalogue):
    /// - index outside the table: `ARGUMENT_INVALID_FIELD`;
    /// - generation `0` — a value this table can never have minted, pointing
    ///   at a slot that may never have been used:
    ///   `AUTHORITY_MISSING_CAPABILITY`;
    /// - anything else that is not live — a minted value whose capability has
    ///   died (closed, revoked, or displaced by a re-minted slot):
    ///   `AUTHORITY_REVOKED`. A forged nonzero generation is indistinguishable
    ///   from a stale one without history tracking, and both must refuse —
    ///   only the diagnostic differs.
    const fn resolve(&self, handle: Handle) -> Result<usize, SolError> {
        let index = handle.index();
        if index >= CAPACITY as u32 {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(index));
        }
        let slot = self.slots[index as usize];
        if slot.occupied && slot.generation == handle.generation() {
            return Ok(index as usize);
        }
        if handle.generation() == 0 {
            Err(AUTHORITY_MISSING_CAPABILITY.with_detail(index))
        } else {
            Err(AUTHORITY_REVOKED.with_detail(index))
        }
    }

    /// Read the type and rights a live handle carries. Copy-out, then the
    /// caller validates against them.
    #[must_use]
    const fn entry(&self, index: usize) -> (ObjType, Rights) {
        (self.slots[index].obj, self.slots[index].rights)
    }

    /// Read everything a live handle carries, including the kernel object it
    /// names. The kernel's dispatch and refcount paths resolve through here;
    /// standalone callers see [`HandleTable::lookup`].
    #[must_use]
    const fn entry_full(&self, index: usize) -> (ObjType, Rights, Option<KoId>) {
        (
            self.slots[index].obj,
            self.slots[index].rights,
            self.slots[index].obj_id,
        )
    }

    /// First free slot, scanned from zero. First-fit keeps the choice
    /// deterministic without an allocator; the reversal condition is the
    /// measured claim: if handle allocation ever shows up in a profile, switch
    /// to a free-list hint before blaming capacity.
    const fn first_free(&self) -> Result<usize, SolError> {
        let mut i = 0;
        while i < CAPACITY {
            if !self.slots[i].occupied {
                return Ok(i);
            }
            i += 1;
        }
        Err(RESOURCE_QUOTA_EXHAUSTED.with_detail(CAPACITY as u32))
    }

    /// Mint a handle in slot `index` for `obj`/`rights`, bumping the slot's
    /// generation first so every value minted by the previous occupant goes
    /// stale at once. Generations start at `1`; `0` stays unmintable — a slot
    /// whose generation has wrapped through `u32::MAX` skips `0` and continues
    /// at `1`, so a value carrying generation `0` can never resolve even after
    /// four billion re-mints.
    const fn mint(
        &mut self,
        index: usize,
        obj: ObjType,
        rights: Rights,
        obj_id: Option<KoId>,
        parent: Link,
    ) -> Handle {
        let mut generation = self.slots[index].generation.wrapping_add(1);
        if generation == 0 {
            generation = 1;
        }
        self.slots[index].generation = generation;
        self.slots[index].occupied = true;
        self.slots[index].obj = obj;
        self.slots[index].obj_id = obj_id;
        self.slots[index].rights = rights;
        self.slots[index].parent = parent;
        Handle::from_raw(index as u32, generation)
    }

    /// Create a root handle (no derivation parent) for `obj` carrying
    /// `rights`.
    ///
    /// The mask is validated against the type's vocabulary before anything is
    /// stored, so a mask built for one type can never be smuggled onto
    /// another (§3.2); the failure carries the offending out-of-vocabulary
    /// bits in `detail` (low 32 bits — the full mask stays at the emission
    /// site in the diag ring).
    pub fn insert(&mut self, obj: ObjType, rights: Rights) -> Result<Handle, SolError> {
        if obj.valid_rights(rights).is_none() {
            let offending = Rights::from_bits_retain(rights.bits() & !obj.vocabulary().bits());
            return Err(AUTHORITY_MISSING_RIGHT.with_detail(offending.bits() as u32));
        }
        let index = self.first_free()?;
        Ok(self.mint(index, obj, rights, None, Link::NONE))
    }

    /// Mint a handle naming the kernel object `obj_id`, sitting on `parent`
    /// — the crate-internal path for handles whose lineage points at a
    /// handle in another table (a copy made for transfer, §3.2). The mask
    /// must already be within the type's vocabulary: the kernel mints
    /// masks it got from the object type's defaults or from an existing
    /// handle, never from raw caller bits.
    pub(crate) fn mint_linked_internal(
        &mut self,
        obj: ObjType,
        rights: Rights,
        obj_id: KoId,
        parent: Link,
    ) -> Result<Handle, SolError> {
        let index = self.first_free()?;
        Ok(self.mint(index, obj, rights, Some(obj_id), parent))
    }

    /// Derive a child handle of `src` naming the kernel object `obj_id,
    /// with `parent` naming the source handle wherever it lives.
    ///
    /// The one derivation path: the public [`HandleTable::duplicate`] calls
    /// it with a local link and no object, the kernel's cross-process paths
    /// pass the source handle's owner. Checks run in this order, and none of
    /// them stores anything: `src` must resolve; the source must carry
    /// `DUPLICATE`; the request must be a subset of the source's mask.
    pub(crate) fn mint_child_internal(
        &mut self,
        src: Handle,
        requested: Rights,
        obj_id: Option<KoId>,
        parent: Link,
    ) -> Result<Handle, SolError> {
        let index = self.resolve(src)?;
        let slot = self.slots[index];
        if !slot.rights.contains(Rights::DUPLICATE) {
            return Err(AUTHORITY_MISSING_RIGHT.with_detail(Rights::DUPLICATE.bits() as u32));
        }
        let Some(narrowed) = slot.rights.narrow(requested) else {
            let missing = Rights::from_bits_retain(requested.bits() & !slot.rights.bits());
            return Err(AUTHORITY_MISSING_RIGHT.with_detail(missing.bits() as u32));
        };
        let free = self.first_free()?;
        Ok(self.mint(free, slot.obj, narrowed, obj_id, parent))
    }

    /// Derive a child handle of `src` carrying `requested` rights.
    ///
    /// Deriving can only narrow (§3.2) and fails closed: a request for any
    /// method the source does not hold is refused with the missing bits in
    /// `detail`, never clamped, and a source without the `DUPLICATE` method
    /// cannot derive at all. The child records its parent, which is what
    /// makes a later revoke of the ancestor reach it. Because every stored
    /// mask is a subset of its type's vocabulary and `requested` must be a
    /// subset of the source's mask, the child's mask is within the vocabulary
    /// by construction — no separate per-type check is needed here.
    pub fn duplicate(&mut self, src: Handle, requested: Rights) -> Result<Handle, SolError> {
        let index = self.resolve(src)?;
        self.mint_child_internal(
            src,
            requested,
            None,
            Link::local(index as u32, self.slots[index].generation),
        )
    }

    /// Read the type and rights a live handle carries.
    ///
    /// Any refusal means the caller does not hold usable authority under this
    /// value; see [`HandleTable::resolve`] for the error mapping.
    pub const fn lookup(&self, handle: Handle) -> Result<(ObjType, Rights), SolError> {
        // (`?` is not yet stable in const fn; match explicitly.)
        match self.resolve(handle) {
            Ok(index) => Ok(self.entry(index)),
            Err(err) => Err(err),
        }
    }

    /// Read the type, rights and kernel object a live handle carries.
    pub(crate) fn lookup_full(
        &self,
        handle: Handle,
    ) -> Result<(ObjType, Rights, Option<KoId>), SolError> {
        let index = self.resolve(handle)?;
        Ok(self.entry_full(index))
    }

    /// Close one handle, releasing exactly its kernel reference (§3.3).
    ///
    /// Closing does not cascade: derivation children survive, re-linked to
    /// the closed handle's own parent, so they keep their narrowed rights and
    /// a later revoke of any surviving ancestor still reaches them. The
    /// slot's generation is *not* bumped here — it is bumped at re-mint — so
    /// the dead value keeps resolving to "revoked" (never to the next
    /// occupant) for the diagnostics' sake.
    pub fn close(&mut self, handle: Handle) -> Result<(), SolError> {
        self.splice_remove(handle)?;
        Ok(())
    }

    /// [`HandleTable::close`], returning what the closed handle named: the
    /// kernel's close path needs the object reference and the lineage. Only
    /// *local* children are re-linked here — a child whose parent lives in
    /// another table is the kernel's business, because this table cannot see
    /// it ([`RemovedHandle::lineage`] carries the link out).
    pub(crate) fn splice_remove(&mut self, handle: Handle) -> Result<RemovedHandle, SolError> {
        let index = self.resolve(handle)?;
        let slot = self.slots[index];
        // Splice the children to their grandparent before the slot dies, so
        // no live slot ever keeps a parent link into a dead slot. Iterative
        // full scan; reversal condition: if tables grow past what a scan can
        // close in budget, weave the child list through the slots (Zircon
        // style) instead of scanning.
        let mut i = 0;
        while i < CAPACITY {
            let child = self.slots[i];
            if child.occupied
                && child.parent.owner.is_none()
                && child.parent.slot == index as u32
                && child.parent.generation == slot.generation
            {
                self.slots[i].parent = slot.parent;
            }
            i += 1;
        }
        self.slots[index].occupied = false;
        Ok(RemovedHandle {
            obj: slot.obj_id,
            ty: slot.obj,
            rights: slot.rights,
            lineage: slot.parent,
            slot_generation: slot.generation,
            slot: index as u32,
        })
    }

    /// Take a live handle out of the table *without* re-linking its local
    /// children — the transfer and revoke path. The handle's slot is dead
    /// from here on; children keep pointing at it, so the kernel's revoke
    /// waves still reach them through [`RemovedHandle::lineage`], and a
    /// `close`-like splice would wrongly detach them from the dying lineage.
    pub(crate) fn take(&mut self, handle: Handle) -> Result<RemovedHandle, SolError> {
        let index = self.resolve(handle)?;
        let slot = self.slots[index];
        self.slots[index].occupied = false;
        Ok(RemovedHandle {
            obj: slot.obj_id,
            ty: slot.obj,
            rights: slot.rights,
            lineage: slot.parent,
            slot_generation: slot.generation,
            slot: index as u32,
        })
    }

    /// The exact handle value of a live slot, or `None` — what tests use
    /// to walk a table without guessing generations.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn live_slot(&self, index: usize) -> Option<Handle> {
        let slot = self.slots.get(index)?;
        slot.occupied
            .then(|| Handle::from_raw(index as u32, slot.generation))
    }

    /// Empty the whole table, returning every live handle as a record — the
    /// process-exit path, where every handle the process holds is released
    /// at once. No splicing: the table dies here, so lineage links are
    /// irrelevant (nothing will resolve them afterwards).
    pub(crate) fn take_all(&mut self) -> (u32, [Option<RemovedHandle>; CAPACITY]) {
        let mut records = [const { None }; CAPACITY];
        let mut n = 0;
        let mut i = 0;
        while i < CAPACITY {
            if self.slots[i].occupied {
                let slot = self.slots[i];
                self.slots[i].occupied = false;
                records[n] = Some(RemovedHandle {
                    obj: slot.obj_id,
                    ty: slot.obj,
                    rights: slot.rights,
                    lineage: slot.parent,
                    slot_generation: slot.generation,
                    slot: i as u32,
                });
                n += 1;
            }
            i += 1;
        }
        (n as u32, records)
    }

    /// Re-parent every live handle whose lineage names `from` (absolute,
    /// with `Link.owner == None` resolved against `table_owner`) onto `to`.
    /// The cross-table splice behind a transfer's landing and unread
    /// death; bounded like every walk here.
    pub(crate) fn relink_children(&mut self, table_owner: KoId, from: Link, to: Link) -> u32 {
        let mut count = 0u32;
        let mut i = 0;
        while i < CAPACITY {
            let slot = self.slots[i];
            if slot.occupied
                && slot.parent.is_linked()
                && slot.parent.owner.or(Some(table_owner)) == from.owner
                && slot.parent.slot == from.slot
                && slot.parent.generation == from.generation
            {
                self.slots[i].parent = to;
                count += 1;
            }
            i += 1;
        }
        count
    }

    /// One wave of a kernel-wide revoke: free every live handle whose
    /// lineage names a dead slot, returning the records via `freed`.
    ///
    /// `table_owner` resolves `Link.owner == None` links (this table) to
    /// their absolute location; `is_dead` answers for absolute
    /// `(owner, slot, generation)` triples. Called in waves by the kernel's
    /// revoke until a wave frees nothing — the loop runs at most
    /// derivation-depth + 1 times and cannot recurse.
    pub(crate) fn reclaim_dead(
        &mut self,
        table_owner: KoId,
        is_dead: &mut impl FnMut(Option<KoId>, u32, u32) -> bool,
        freed: &mut [Option<RemovedHandle>; CAPACITY],
    ) -> u32 {
        let mut count = 0;
        let mut i = 0;
        while i < CAPACITY {
            let slot = self.slots[i];
            if slot.occupied
                && slot.parent.is_linked()
                && is_dead(
                    slot.parent.owner.or(Some(table_owner)),
                    slot.parent.slot,
                    slot.parent.generation,
                )
            {
                self.slots[i].occupied = false;
                freed[count] = Some(RemovedHandle {
                    obj: slot.obj_id,
                    ty: slot.obj,
                    rights: slot.rights,
                    lineage: slot.parent,
                    slot_generation: slot.generation,
                    slot: i as u32,
                });
                count += 1;
            }
            i += 1;
        }
        count as u32
    }

    /// Revoke a handle and every derivation descendant of it (§3.2, F A20).
    ///
    /// Standalone-table logic: the unit tests exercise lineage semantics
    /// here, but the NORMATIVE kernel revoke is
    /// [`crate::kernel::Kernel::revoke`], which walks every table and every
    /// in-flight record with absolute dead-set matching (this occupancy
    /// matching would wrongly reach across a close's splice boundaries).
    ///
    /// Iterative by construction: the root is taken (no splice — the lineage
    /// must stay reachable), then full-table waves free any live handle whose
    /// parent link names a slot that died in this revoke (empty, generation
    /// still matching the recorded link — exactly the slots killed here,
    /// since `close` re-links children away and re-minting bumps the
    /// generation). Each wave frees one more derivation level, so the loop
    /// runs at most derivation-depth + 1 times and cannot recurse. Returns
    /// the number of handles revoked (always `>= 1`). Links into *other*
    /// tables (`owner: Some`) are not this table's to free — the kernel's
    /// revoke walks every table and the in-flight records.
    pub fn revoke(&mut self, root: Handle) -> Result<u32, SolError> {
        self.take(root)?;
        let mut revoked = 1;
        loop {
            let mut freed_a_level = false;
            let mut i = 0;
            while i < CAPACITY {
                let slot = self.slots[i];
                if slot.occupied && slot.parent.is_linked() && slot.parent.owner.is_none() {
                    let parent_index = slot.parent.slot as usize;
                    if let Some(parent) = self.slots.get(parent_index)
                        && !parent.occupied
                        && parent.generation == slot.parent.generation
                    {
                        self.slots[i].occupied = false;
                        revoked += 1;
                        freed_a_level = true;
                    }
                }
                i += 1;
            }
            if !freed_a_level {
                return Ok(revoked);
            }
        }
    }
}

impl<const CAPACITY: usize> Default for HandleTable<CAPACITY> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHANNEL_FULL: Rights = ObjType::CHANNEL.vocabulary();

    /// A narrowed but still useful channel mask: send + transfer, no receive.
    const SEND_ONLY: Rights = Rights::from_bits_retain(
        Rights::DUPLICATE.bits() | Rights::TRANSFER.bits() | Rights::CHANNEL_SEND.bits(),
    );

    #[test]
    fn insert_mints_generation_carrying_handles_that_round_trip() {
        let mut table = HandleTable::<8>::new();
        let handle = table
            .insert(ObjType::CHANNEL, CHANNEL_FULL)
            .expect("fresh table");

        assert_eq!(handle.index(), 0, "first-fit takes the first slot");
        assert!(handle.generation() >= 1, "minted generations are never 0");
        assert_eq!(table.live_handles(), 1);

        let (obj, rights) = table.lookup(handle).expect("live handle resolves");
        assert_eq!(obj, ObjType::CHANNEL);
        assert_eq!(
            rights, CHANNEL_FULL,
            "creation stores exactly the minted mask"
        );

        // The packed wire shape round trips losslessly.
        assert_eq!(Handle::from_packed(handle.packed()), handle);
        assert_eq!(
            Handle::from_raw(handle.index(), handle.generation()),
            handle
        );
    }

    #[test]
    fn insert_refuses_masks_outside_the_types_vocabulary() {
        let mut table = HandleTable::<8>::new();
        // A channel mask offered as a Process: fails closed, naming the
        // offending bits.
        let smuggled = Rights::CHANNEL_SEND.merge(Rights::CHANNEL_RECEIVE);
        let err = table
            .insert(ObjType::PROCESS, smuggled)
            .expect_err("cross-type masks are refused at mint");
        assert_eq!(err.domain, sol_abi::DOMAIN_AUTHORITY);
        assert_eq!(err.code, AUTHORITY_MISSING_RIGHT.code);
        assert_eq!(err.detail, smuggled.bits() as u32);
        assert_eq!(table.live_handles(), 0, "nothing was stored");
    }

    #[test]
    fn use_after_revoke_is_refused_with_authority_revoked() {
        let mut table = HandleTable::<8>::new();
        let handle = table
            .insert(ObjType::CHANNEL, CHANNEL_FULL)
            .expect("insert");
        let revoked_count = table.revoke(handle).expect("live root");
        assert_eq!(revoked_count, 1);

        let err = table
            .lookup(handle)
            .expect_err("a revoked value never resolves");
        assert_eq!(err.domain, sol_abi::DOMAIN_AUTHORITY);
        assert_eq!(err.code, AUTHORITY_REVOKED.code);
        assert_eq!(err.detail, handle.index());

        // Closing through the dead value is refused the same way.
        let err = table.close(handle).expect_err("revoke already released it");
        assert_eq!(err.code, AUTHORITY_REVOKED.code);
    }

    #[test]
    fn stale_value_after_free_and_realloc_never_names_the_new_occupant() {
        let mut table = HandleTable::<8>::new();
        let old = table
            .insert(ObjType::EVENT, ObjType::EVENT.vocabulary())
            .expect("insert");
        table.close(old).expect("close");

        // The slot is re-minted for a different type: the generation moves.
        let new = table
            .insert(ObjType::FUTEX, ObjType::FUTEX.vocabulary())
            .expect("reuse");
        assert_eq!(new.index(), old.index(), "first-fit takes the freed slot");
        assert_ne!(
            new.generation(),
            old.generation(),
            "re-mint bumps the generation"
        );

        let err = table
            .lookup(old)
            .expect_err("the old value must not name the new occupant");
        assert_eq!(err.code, AUTHORITY_REVOKED.code);

        // The new occupant is genuinely reachable, and by its own value only.
        let (obj, _) = table.lookup(new).expect("the new value resolves");
        assert_eq!(obj, ObjType::FUTEX);
    }

    #[test]
    fn double_free_is_refused() {
        let mut table = HandleTable::<8>::new();
        let handle = table
            .insert(ObjType::PORT, ObjType::PORT.vocabulary())
            .expect("insert");
        table.close(handle).expect("first close");
        let err = table.close(handle).expect_err("second close");
        assert_eq!(err.code, AUTHORITY_REVOKED.code);
        assert_eq!(table.live_handles(), 0);
    }

    #[test]
    fn forged_handles_never_resolve() {
        let mut table = HandleTable::<8>::new();
        let live = table
            .insert(ObjType::CHANNEL, CHANNEL_FULL)
            .expect("insert");

        // Generation 0 is unmintable: such a value names nothing.
        let err = table
            .lookup(Handle::from_raw(live.index(), 0))
            .expect_err("generation 0 never resolves");
        assert_eq!(err.code, AUTHORITY_MISSING_CAPABILITY.code);
        let err = table
            .lookup(Handle::from_raw(5, 0))
            .expect_err("generation 0 on a never-used slot names nothing");
        assert_eq!(err.code, AUTHORITY_MISSING_CAPABILITY.code);

        // A nonzero generation that was never minted into this slot refuses
        // like any stale value: only the diagnostic differs, the refusal is
        // the security property.
        let err = table
            .lookup(Handle::from_raw(live.index(), live.generation() + 7))
            .expect_err("wrong generation on a live slot");
        assert_eq!(err.code, AUTHORITY_REVOKED.code);
    }

    #[test]
    fn invalid_slot_index_is_refused_as_an_argument_error() {
        let mut table = HandleTable::<8>::new();
        let _live = table
            .insert(ObjType::CHANNEL, CHANNEL_FULL)
            .expect("insert");

        for index in [8u32, 9, 100, u32::MAX] {
            let err = table
                .lookup(Handle::from_raw(index, 1))
                .expect_err("outside the table");
            assert_eq!(err.domain, sol_abi::DOMAIN_ARGUMENT);
            assert_eq!(err.code, ARGUMENT_INVALID_FIELD.code);
            assert_eq!(err.detail, index, "detail names the offending index");
        }
    }

    #[test]
    fn duplicate_narrows_rights_and_never_widens() {
        let mut table = HandleTable::<8>::new();
        let parent = table
            .insert(ObjType::CHANNEL, CHANNEL_FULL)
            .expect("insert");

        let child = table.duplicate(parent, SEND_ONLY).expect("subset request");
        let (_, child_rights) = table.lookup(child).expect("child resolves");
        assert_eq!(child_rights, SEND_ONLY);
        assert!(CHANNEL_FULL.contains(child_rights));

        // Requesting one bit the parent lacks fails closed with the missing
        // bits in detail — receive was narrowed away above.
        let widening = SEND_ONLY.merge(Rights::CHANNEL_RECEIVE);
        let err = table
            .duplicate(child, widening)
            .expect_err("derivation cannot widen");
        assert_eq!(err.code, AUTHORITY_MISSING_RIGHT.code);
        assert_eq!(err.detail, Rights::CHANNEL_RECEIVE.bits() as u32);

        // The full vocabulary beyond the child's mask is refused the same
        // way, naming every bit the child lacks (inspect and receive).
        let err = table
            .duplicate(child, CHANNEL_FULL)
            .expect_err("child cannot restore the parent's mask");
        assert_eq!(err.code, AUTHORITY_MISSING_RIGHT.code);
        assert_eq!(
            err.detail,
            Rights::INSPECT.merge(Rights::CHANNEL_RECEIVE).bits() as u32
        );
        assert_eq!(table.live_handles(), 2, "refused derivation stored nothing");
    }

    #[test]
    fn duplicate_requires_the_duplicate_right_on_the_source() {
        let mut table = HandleTable::<8>::new();
        let no_dup = SEND_ONLY.intersection(Rights::CHANNEL_SEND.merge(Rights::TRANSFER));
        let handle = table.insert(ObjType::CHANNEL, no_dup).expect("insert");

        let err = table
            .duplicate(handle, no_dup)
            .expect_err("without DUPLICATE a handle cannot derive");
        assert_eq!(err.code, AUTHORITY_MISSING_RIGHT.code);
        assert_eq!(err.detail, Rights::DUPLICATE.bits() as u32);
    }

    #[test]
    fn derivation_chains_shrink_monotonically() {
        let mut table = HandleTable::<8>::new();
        let a = table
            .insert(ObjType::CHANNEL, CHANNEL_FULL)
            .expect("insert");
        let b = table.duplicate(a, SEND_ONLY).expect("narrow to send");
        let recv_dup =
            Rights::from_bits_retain(Rights::DUPLICATE.bits() | Rights::CHANNEL_RECEIVE.bits());
        // A second child narrows along a different dimension.
        let c = table.duplicate(a, recv_dup).expect("narrow to receive");
        let (_, b_rights) = table.lookup(b).expect("live");
        let (_, c_rights) = table.lookup(c).expect("live");
        assert!(CHANNEL_FULL.contains(b_rights) && CHANNEL_FULL.contains(c_rights));
        assert!(!b_rights.contains(Rights::CHANNEL_RECEIVE));
        assert!(!c_rights.contains(Rights::CHANNEL_SEND));
    }

    #[test]
    fn revoke_reaches_every_transitive_descendant() {
        let mut table = HandleTable::<8>::new();
        let a = table
            .insert(ObjType::CHANNEL, CHANNEL_FULL)
            .expect("insert");
        let b = table.duplicate(a, SEND_ONLY).expect("child");
        let c = table
            .duplicate(b, Rights::CHANNEL_SEND)
            .expect("grandchild");
        let d = table.duplicate(a, SEND_ONLY).expect("second child");

        let revoked = table.revoke(a).expect("live root");
        assert_eq!(revoked, 4, "root plus every descendant dies");

        for handle in [a, b, c, d] {
            let err = table
                .lookup(handle)
                .expect_err("the whole derivation subtree is dead");
            assert_eq!(err.code, AUTHORITY_REVOKED.code);
        }
        assert_eq!(table.live_handles(), 0);
    }

    #[test]
    fn close_does_not_cascade_but_keeps_revocation_reachable() {
        let mut table = HandleTable::<8>::new();
        let a = table
            .insert(ObjType::CHANNEL, CHANNEL_FULL)
            .expect("insert");
        let b = table.duplicate(a, SEND_ONLY).expect("child");
        let c = table
            .duplicate(b, Rights::CHANNEL_SEND)
            .expect("grandchild");

        // Closing the middle handle releases one reference; the grandchild
        // survives with its narrowed rights, re-linked to the root.
        table.close(b).expect("close the middle");
        let (_, c_rights) = table.lookup(c).expect("grandchild survives a close");
        assert_eq!(c_rights, Rights::CHANNEL_SEND);
        assert_eq!(table.live_handles(), 2);

        // ...and the surviving ancestor's revoke still reaches it: the
        // spliced link is what keeps the escape hatch shut.
        let revoked = table.revoke(a).expect("live root");
        assert_eq!(revoked, 2);
        let err = table
            .lookup(c)
            .expect_err("spliced grandchild dies with the root");
        assert_eq!(err.code, AUTHORITY_REVOKED.code);
    }

    #[test]
    fn close_severs_revocation_through_reused_ancestor_slots() {
        let mut table = HandleTable::<8>::new();
        let a = table
            .insert(ObjType::CHANNEL, CHANNEL_FULL)
            .expect("insert");
        let b = table.duplicate(a, SEND_ONLY).expect("child");
        let c = table
            .duplicate(b, Rights::CHANNEL_SEND)
            .expect("grandchild");
        table.close(b).expect("close the middle");
        // `b`'s slot is re-minted for an unrelated object before the revoke.
        let unrelated = table
            .insert(ObjType::EVENT, ObjType::EVENT.vocabulary())
            .expect("reuse");
        assert_eq!(unrelated.index(), b.index());

        // Revoking the root kills `c` (spliced to `a`) and nothing else: the
        // unrelated occupant of the reused slot is untouched.
        let revoked = table.revoke(a).expect("live root");
        assert_eq!(revoked, 2);
        let err = table.lookup(c).expect_err("the spliced grandchild dies");
        assert_eq!(err.code, AUTHORITY_REVOKED.code);
        assert!(
            table.lookup(unrelated).is_ok(),
            "reuse is not collateral damage"
        );
    }

    #[test]
    fn revoking_a_child_leaves_the_ancestry_alive() {
        let mut table = HandleTable::<8>::new();
        let a = table
            .insert(ObjType::CHANNEL, CHANNEL_FULL)
            .expect("insert");
        let b = table.duplicate(a, SEND_ONLY).expect("child");
        let c = table
            .duplicate(b, Rights::CHANNEL_SEND)
            .expect("grandchild");

        let revoked = table.revoke(b).expect("live middle");
        assert_eq!(revoked, 2, "the subtree under `b` dies");
        assert!(table.lookup(a).is_ok(), "authority flows down, not up");
        let err = table.lookup(c).expect_err("the grandchild is below `b`");
        assert_eq!(err.code, AUTHORITY_REVOKED.code);
    }

    #[test]
    fn full_table_refuses_as_quota_exhausted() {
        let mut table = HandleTable::<2>::new();
        let _a = table
            .insert(ObjType::EVENT, ObjType::EVENT.vocabulary())
            .expect("1/2");
        let _b = table
            .insert(ObjType::PORT, ObjType::PORT.vocabulary())
            .expect("2/2");

        let err = table
            .insert(ObjType::CHANNEL, CHANNEL_FULL)
            .expect_err("no free slot");
        assert_eq!(err.domain, sol_abi::DOMAIN_RESOURCE);
        assert_eq!(err.code, RESOURCE_QUOTA_EXHAUSTED.code);
        assert_eq!(err.detail, 2, "detail carries the capacity that was hit");

        let dup_err = table
            .duplicate(_a, Rights::EMPTY)
            .expect_err("derivation needs a slot too");
        assert_eq!(dup_err.code, RESOURCE_QUOTA_EXHAUSTED.code);
    }

    #[test]
    fn wrap_skips_generation_zero_so_a_zeroed_value_never_resolves() {
        let mut table = HandleTable::<2>::new();
        let first = table
            .insert(ObjType::EVENT, ObjType::EVENT.vocabulary())
            .expect("insert");
        table.close(first).expect("close");

        // Age the slot to the wrap boundary, then re-mint: the next
        // generation would be 0, and must continue at 1 — the mutation
        // `mutate-generation` deletes exactly this skip, and this test is
        // its pin.
        table.slots[first.index() as usize].generation = u32::MAX;
        let wrapped = table
            .insert(ObjType::EVENT, ObjType::EVENT.vocabulary())
            .expect("reuse");
        assert_eq!(wrapped.index(), first.index(), "first-fit took the slot");
        assert_eq!(wrapped.generation(), 1, "0 was skipped");

        // The zeroed word names nothing (the slot's generation is 1).
        let err = table
            .lookup(Handle::from_raw(wrapped.index(), 0))
            .expect_err("generation 0 never resolves");
        assert_eq!(err.code, AUTHORITY_MISSING_CAPABILITY.code);
    }

    #[test]
    fn dead_slot_keeps_resolving_as_revoked_until_re_mint() {
        let mut table = HandleTable::<8>::new();
        let handle = table
            .insert(ObjType::CHANNEL, CHANNEL_FULL)
            .expect("insert");
        table.close(handle).expect("close");

        // The generation did not move at close: the dead value keeps naming
        // its revoked capability (never silently "missing", never the next
        // occupant).
        let err = table.lookup(handle).expect_err("closed");
        assert_eq!(err.code, AUTHORITY_REVOKED.code);
        assert_eq!(table.live_handles(), 0);
    }
}
