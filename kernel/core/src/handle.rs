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
    /// The rights mask, always a subset of `obj`'s vocabulary — kept by
    /// checking every stored mask through `ObjType::valid_rights` at mint.
    rights: Rights,
    /// Derivation parent: the slot this handle was duplicated from, with the
    /// parent's generation at duplicate time. The link stays valid only while
    /// that slot still holds that occupant, which is what makes revocation
    /// reach exactly the descendants and nothing else.
    parent: u32,
    parent_generation: u32,
}

impl Slot {
    /// The empty, never-minted slot a fresh table is filled with. `obj`'s
    /// `PROCESS` placeholder is unreachable: every read is gated on `occupied`.
    const EMPTY: Self = Self {
        generation: 0,
        occupied: false,
        obj: ObjType::PROCESS,
        rights: Rights::EMPTY,
        parent: NO_PARENT,
        parent_generation: 0,
    };
}

/// A fixed-capacity handle table (§3.2). Pure logic over owned storage: the
/// owner picks `CAPACITY` and where the array lives.
///
/// The `unsafe`-free guarantee is module policy (`#![deny(unsafe_code)]`
/// above); the crate itself stays on the ADR-001 allow-list for later slices.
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
    /// stale at once. Generations start at `1`; `0` stays unmintable.
    const fn mint(
        &mut self,
        index: usize,
        obj: ObjType,
        rights: Rights,
        parent: u32,
        parent_gen: u32,
    ) -> Handle {
        self.slots[index].generation += 1;
        self.slots[index].occupied = true;
        self.slots[index].obj = obj;
        self.slots[index].rights = rights;
        self.slots[index].parent = parent;
        self.slots[index].parent_generation = parent_gen;
        Handle::from_raw(index as u32, self.slots[index].generation)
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
        Ok(self.mint(index, obj, rights, NO_PARENT, 0))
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
        let (_, rights) = self.entry(index);
        if !rights.contains(Rights::DUPLICATE) {
            return Err(AUTHORITY_MISSING_RIGHT.with_detail(Rights::DUPLICATE.bits() as u32));
        }
        let Some(narrowed) = rights.narrow(requested) else {
            let missing = Rights::from_bits_retain(requested.bits() & !rights.bits());
            return Err(AUTHORITY_MISSING_RIGHT.with_detail(missing.bits() as u32));
        };
        let slot = self.slots[index];
        let free = self.first_free()?;
        Ok(self.mint(free, slot.obj, narrowed, index as u32, slot.generation))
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

    /// Close one handle, releasing exactly its kernel reference (§3.3).
    ///
    /// Closing does not cascade: derivation children survive, re-linked to
    /// the closed handle's own parent, so they keep their narrowed rights and
    /// a later revoke of any surviving ancestor still reaches them. The
    /// slot's generation is *not* bumped here — it is bumped at re-mint — so
    /// the dead value keeps resolving to "revoked" (never to the next
    /// occupant) for the diagnostics' sake.
    pub fn close(&mut self, handle: Handle) -> Result<(), SolError> {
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
                && child.parent == index as u32
                && child.parent_generation == slot.generation
            {
                self.slots[i].parent = slot.parent;
                self.slots[i].parent_generation = slot.parent_generation;
            }
            i += 1;
        }
        self.slots[index].occupied = false;
        Ok(())
    }

    /// Revoke a handle and every derivation descendant of it (§3.2, F A20).
    ///
    /// Iterative by construction: the root is freed, then full-table waves
    /// free any live handle whose parent link names a slot that died in this
    /// revoke (empty, generation still matching the recorded link — exactly
    /// the slots killed here, since `close` re-links children away and
    /// re-minting bumps the generation). Each wave frees one more derivation
    /// level, so the loop runs at most derivation-depth + 1 times and cannot
    /// recurse. Returns the number of handles revoked (always `>= 1`).
    pub fn revoke(&mut self, root: Handle) -> Result<u32, SolError> {
        let root_index = self.resolve(root)?;
        self.slots[root_index].occupied = false;
        let mut revoked = 1;
        loop {
            let mut freed_a_level = false;
            let mut i = 0;
            while i < CAPACITY {
                let slot = self.slots[i];
                if slot.occupied && slot.parent != NO_PARENT {
                    let parent_index = slot.parent as usize;
                    if let Some(parent) = self.slots.get(parent_index)
                        && !parent.occupied
                        && parent.generation == slot.parent_generation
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
