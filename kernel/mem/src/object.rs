// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Memory objects: the four backing kinds of ADR-008 §3.6 and the
//! copy-on-write snapshot state machine.
//!
//! A memory object is the kernel-side record of a component's memory: what
//! backs it (anonymous paged, contiguous, physical/device, pager-backed), how
//! big it is, and where it sits in the fork/snapshot tree. Writes through a
//! forked parent are refused while snapshots live; a snapshot child gains its
//! write right only through its own copy-on-write detachment. The refusals are
//! deliberate — the copy itself is `sol-arch`'s job and arrives with
//! page-table integration.

use crate::buddy::BUDDY_ORDER_CAP;
use crate::region::FRAME_BYTES;
use sol_abi::{ARGUMENT_INVALID_FIELD, AUTHORITY_MISSING_RIGHT, INTERNAL_CORRUPT_STATE, SolError};

/// Kernel-side identity of a memory object (unique per object table; the table
/// itself is sol-core's, WP 1.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectId(pub u64);

/// Identity of a user-space pager service (ADR-008 demand paging).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PagerId(pub u64);

/// What physically backs a memory object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backing {
    /// Anonymous memory: frames come from the frame allocator on demand, so the
    /// object records only its size.
    Paged {
        /// Object size in frames.
        size_frames: u64,
    },
    /// One physically contiguous run of `1 << order` frames at `base` — taken
    /// whole from the allocator so the run is a buddy block.
    Contiguous {
        /// First frame of the run.
        base: u64,
        /// `log2` of the run length in frames.
        order: u8,
    },
    /// Device or firmware-reserved physical memory, never from the buddy; the
    /// object only describes it (mapping it is sol-arch's job).
    Physical {
        /// Physical byte address of the range start; frame-aligned.
        base: u64,
        /// Length in whole frames.
        frames: u64,
    },
    /// Demand-paged through a user-space [`PagerId`]; pages materialise on
    /// fault, so the object records size and provider only.
    PagerBacked {
        /// The pager service that supplies pages.
        provider: PagerId,
        /// Object size in frames.
        size_frames: u64,
    },
}

impl Backing {
    /// Anonymous object of `size_frames` frames (`>= 1`).
    pub const fn paged(size_frames: u64) -> Result<Self, SolError> {
        if size_frames == 0 {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(0));
        }
        Ok(Self::Paged { size_frames })
    }

    /// Contiguous run of `1 << order` frames starting at frame `base`. The run
    /// must be order-aligned (a whole buddy block) and cannot exceed one
    /// buddy's tree (`order <= BUDDY_ORDER_CAP`).
    pub const fn contiguous(base: u64, order: u8) -> Result<Self, SolError> {
        if order as usize > BUDDY_ORDER_CAP {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(order as u32));
        }
        let run = 1u64 << order;
        if !base.is_multiple_of(run) {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(base as u32));
        }
        Ok(Self::Contiguous { base, order })
    }

    /// Device/reserved physical range at byte `base` (frame-aligned), `frames`
    /// long (`>= 1`). Descriptive only — the buddy never allocated it.
    pub const fn physical(base: u64, frames: u64) -> Result<Self, SolError> {
        if frames == 0 || !base.is_multiple_of(FRAME_BYTES) {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(base as u32));
        }
        Ok(Self::Physical { base, frames })
    }

    /// Pager-backed object of `size_frames` frames (`>= 1`) from `provider`.
    pub const fn pager_backed(provider: PagerId, size_frames: u64) -> Result<Self, SolError> {
        if size_frames == 0 {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(0));
        }
        Ok(Self::PagerBacked {
            provider,
            size_frames,
        })
    }

    /// Size of the object in frames, however it is backed.
    #[must_use]
    pub const fn size_frames(&self) -> u64 {
        match *self {
            Self::Paged { size_frames } => size_frames,
            Self::Contiguous { order, .. } => 1u64 << order,
            Self::Physical { frames, .. } => frames,
            Self::PagerBacked { size_frames, .. } => size_frames,
        }
    }
}

/// Copy-on-write snapshot state, as a small explicit state machine.
///
/// ```text
/// Exclusive ─fork─▶ Forked { children: 1 }              parent frozen
/// Forked { c } ─fork─▶ Forked { children: c + 1 }       another snapshot
/// Snapshot { copied: false } ─detach─▶ Snapshot { copied: true }
/// Forked { 1 } ─child detached─▶ Exclusive
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CowState {
    /// Sole owner; freely writable.
    Exclusive,
    /// A forked parent: frozen against writes while snapshots exist.
    Forked {
        /// Live snapshots of this parent.
        children: u32,
    },
    /// A snapshot child; writable only after its own CoW detachment.
    Snapshot {
        /// The object this was forked from.
        parent: ObjectId,
        /// Whether this child has performed its copy-on-write copy.
        copied: bool,
    },
}

impl CowState {
    /// Fork the object carrying `self_id`: the parent freezes (or accumulates
    /// another snapshot), the child starts as an uncopied snapshot of
    /// `self_id`. Forking a snapshot re-freezes it as a parent of its own
    /// snapshot — snapshot trees, not a flat parent list.
    #[must_use]
    pub const fn fork(self, self_id: ObjectId) -> (Self, Self) {
        let child_state = Self::Snapshot {
            parent: self_id,
            copied: false,
        };
        let parent_state = match self {
            Self::Exclusive | Self::Snapshot { .. } => Self::Forked { children: 1 },
            Self::Forked { children } => Self::Forked {
                children: children + 1,
            },
        };
        (parent_state, child_state)
    }

    /// The id of the object this snapshot was forked from, if any.
    #[must_use]
    pub const fn parent_of(&self) -> Option<ObjectId> {
        match *self {
            Self::Snapshot { parent, .. } => Some(parent),
            _ => None,
        }
    }

    /// Perform (or confirm) this object's copy-on-write detachment.
    ///
    /// An uncopied snapshot detaches (its copy happens here — the byte-copying
    /// itself is sol-arch's). An exclusive or already-detached object has
    /// nothing to do. A forked *parent* cannot detach: it is frozen while
    /// snapshots exist → `AUTHORITY_MISSING_RIGHT` (detail: live snapshot
    /// count — the write right is suspended, not missing forever).
    pub const fn detach(self) -> Result<Self, SolError> {
        match self {
            Self::Exclusive => Ok(Self::Exclusive),
            Self::Snapshot {
                parent,
                copied: false,
            } => Ok(Self::Snapshot {
                parent,
                copied: true,
            }),
            Self::Snapshot {
                parent,
                copied: true,
            } => Ok(Self::Snapshot {
                parent,
                copied: true,
            }),
            Self::Forked { children } => Err(AUTHORITY_MISSING_RIGHT.with_detail(children)),
        }
    }

    /// The parent learns that one of its snapshots detached (typically after a
    /// CoW fault on the child). The last detachment unfreezes the parent.
    /// Refusal: `INTERNAL_CORRUPT_STATE` when the object is not a forked
    /// parent — this method is only reachable through [`MemoryObject::fork`]
    /// bookkeeping, so a misuse is a kernel bug.
    pub const fn child_detached(self) -> Result<Self, SolError> {
        match self {
            Self::Forked { children: 1 } => Ok(Self::Exclusive),
            Self::Forked { children } => Ok(Self::Forked {
                children: children - 1,
            }),
            _ => Err(INTERNAL_CORRUPT_STATE.with_detail(0)),
        }
    }

    /// Whether a write through this object may proceed right now.
    #[must_use]
    pub const fn is_writable(&self) -> bool {
        matches!(*self, Self::Exclusive | Self::Snapshot { copied: true, .. })
    }

    /// Validate a write: `Ok` when writable, else `AUTHORITY_MISSING_RIGHT`
    /// with the detail naming the blocker — live snapshot count for a frozen
    /// parent, the snapshot's parent id (low 32 bits) for an uncopied child
    /// that must detach first.
    pub const fn write(self) -> Result<(), SolError> {
        match self {
            Self::Exclusive | Self::Snapshot { copied: true, .. } => Ok(()),
            Self::Forked { children } => Err(AUTHORITY_MISSING_RIGHT.with_detail(children)),
            Self::Snapshot {
                parent,
                copied: false,
            } => Err(AUTHORITY_MISSING_RIGHT.with_detail(parent.0 as u32)),
        }
    }
}

/// A memory object: identity, backing, and snapshot state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryObject {
    id: ObjectId,
    backing: Backing,
    state: CowState,
}

impl MemoryObject {
    /// Anonymous paged object of `size_frames` frames (`>= 1`).
    pub fn paged(id: ObjectId, size_frames: u64) -> Result<Self, SolError> {
        Ok(Self {
            id,
            backing: Backing::paged(size_frames)?,
            state: CowState::Exclusive,
        })
    }

    /// Contiguous object: `1 << order` order-aligned frames at `base`.
    pub fn contiguous(id: ObjectId, base: u64, order: u8) -> Result<Self, SolError> {
        Ok(Self {
            id,
            backing: Backing::contiguous(base, order)?,
            state: CowState::Exclusive,
        })
    }

    /// Device/reserved physical object describing `[base, base + frames*4KiB)`.
    pub fn physical(id: ObjectId, base: u64, frames: u64) -> Result<Self, SolError> {
        Ok(Self {
            id,
            backing: Backing::physical(base, frames)?,
            state: CowState::Exclusive,
        })
    }

    /// Pager-backed object served by `provider`.
    pub fn pager_backed(
        id: ObjectId,
        provider: PagerId,
        size_frames: u64,
    ) -> Result<Self, SolError> {
        Ok(Self {
            id,
            backing: Backing::pager_backed(provider, size_frames)?,
            state: CowState::Exclusive,
        })
    }

    /// The object's id.
    #[must_use]
    pub const fn id(&self) -> ObjectId {
        self.id
    }

    /// What backs the object.
    #[must_use]
    pub const fn backing(&self) -> &Backing {
        &self.backing
    }

    /// Current snapshot state.
    #[must_use]
    pub const fn state(&self) -> CowState {
        self.state
    }

    /// Size in frames, however backed.
    #[must_use]
    pub const fn size_frames(&self) -> u64 {
        self.backing.size_frames()
    }

    /// Fork: freeze (or re-count) `self`, return the child snapshot with the
    /// same backing. `child_id` must be fresh and different from `self`'s.
    /// The parent's post-fork state comes from [`Self::forked_parent_state`].
    pub fn fork(&self, child_id: ObjectId) -> Result<Self, SolError> {
        if child_id == self.id {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(child_id.0 as u32));
        }
        let (_parent_state, child_state) = self.state.fork(self.id);
        Ok(Self {
            id: child_id,
            backing: self.backing,
            state: child_state,
        })
    }

    /// The parent's post-fork state — the caller stores it back, keeping the
    /// state machine transitions explicit at the call site.
    #[must_use]
    pub const fn forked_parent_state(&self, child_id: ObjectId) -> CowState {
        debug_assert!(child_id.0 != self.id.0, "an object cannot fork itself");
        self.state.fork(self.id).0
    }

    /// Copy-on-write detachment of this snapshot (see [`CowState::detach`]).
    pub fn detach(&mut self) -> Result<(), SolError> {
        self.state = self.state.detach()?;
        Ok(())
    }

    /// Bookkeeping: one of this parent's snapshots detached (see
    /// [`CowState::child_detached`]).
    pub fn note_child_detached(&mut self) -> Result<(), SolError> {
        self.state = self.state.child_detached()?;
        Ok(())
    }

    /// Validate a write through the object (see [`CowState::write`]).
    pub fn write(&self) -> Result<(), SolError> {
        self.state.write()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: ObjectId = ObjectId(0xA000);
    const B: ObjectId = ObjectId(0xB000);
    const C: ObjectId = ObjectId(0xC000);

    /// Rebuild the parent with its post-fork state — the real caller stores
    /// [`MemoryObject::forked_parent_state`] back into its object table.
    fn restate(obj: MemoryObject, state: CowState) -> MemoryObject {
        MemoryObject {
            id: obj.id(),
            backing: *obj.backing(),
            state,
        }
    }

    #[test]
    fn the_four_backings_validate_and_size() {
        assert_eq!(Backing::paged(16).unwrap().size_frames(), 16);
        assert_eq!(
            Backing::paged(0),
            Err(ARGUMENT_INVALID_FIELD.with_detail(0))
        );

        let contig = Backing::contiguous(512, 9).unwrap();
        assert_eq!(contig.size_frames(), 512);
        assert_eq!(
            Backing::contiguous(513, 9),
            Err(ARGUMENT_INVALID_FIELD.with_detail(513)),
            "513 is not 512-aligned"
        );
        assert_eq!(
            Backing::contiguous(0, (BUDDY_ORDER_CAP + 1) as u8),
            Err(ARGUMENT_INVALID_FIELD.with_detail((BUDDY_ORDER_CAP + 1) as u32)),
            "no contiguous run exceeds one buddy tree"
        );

        let phys = Backing::physical(0x1000_0000, 4).unwrap();
        assert_eq!(phys.size_frames(), 4);
        assert_eq!(
            Backing::physical(0x1001, 4),
            Err(ARGUMENT_INVALID_FIELD.with_detail(0x1001)),
            "device ranges are frame-aligned"
        );
        assert_eq!(
            Backing::physical(0x1000, 0),
            Err(ARGUMENT_INVALID_FIELD.with_detail(0x1000))
        );

        let pager = Backing::pager_backed(PagerId(7), 32).unwrap();
        assert_eq!(pager.size_frames(), 32);
        assert_eq!(
            Backing::pager_backed(PagerId(7), 0),
            Err(ARGUMENT_INVALID_FIELD.with_detail(0))
        );
    }

    #[test]
    fn fork_freezes_the_parent_and_the_child_starts_uncopied() {
        let parent = MemoryObject::paged(A, 8).unwrap();
        assert!(parent.write().is_ok(), "an exclusive object is writable");

        let child = parent.fork(B).unwrap();
        let parent = restate(parent, parent.forked_parent_state(B));
        assert_eq!(parent.state(), CowState::Forked { children: 1 });
        assert_eq!(
            child.state(),
            CowState::Snapshot {
                parent: A,
                copied: false
            }
        );
        assert_eq!(
            child.backing(),
            parent.backing(),
            "the snapshot shares the backing"
        );

        // The parent is frozen while the snapshot lives…
        assert_eq!(
            parent.write(),
            Err(AUTHORITY_MISSING_RIGHT.with_detail(1)),
            "detail names the live snapshot count"
        );
        // …and the child must detach before it may write.
        assert_eq!(
            child.write(),
            Err(AUTHORITY_MISSING_RIGHT.with_detail(0xA000_u64 as u32)),
            "detail names the parent the child must detach from"
        );
    }

    #[test]
    fn snapshot_detach_grants_the_write_right_and_unfreezes_on_last() {
        let parent = MemoryObject::paged(A, 8).unwrap();
        let c1 = parent.fork(B).unwrap();
        let parent = restate(parent, parent.forked_parent_state(B));
        let c2 = parent.fork(C).unwrap();
        let parent = restate(parent, parent.forked_parent_state(C));
        assert_eq!(parent.state(), CowState::Forked { children: 2 });

        // First child detaches: parent still frozen with one snapshot.
        let mut c1 = c1;
        c1.detach().unwrap();
        assert_eq!(
            c1.state(),
            CowState::Snapshot {
                parent: A,
                copied: true
            }
        );
        assert!(c1.write().is_ok());
        let mut parent = parent;
        parent.note_child_detached().unwrap();
        assert_eq!(parent.state(), CowState::Forked { children: 1 });
        assert_eq!(
            parent.write(),
            Err(AUTHORITY_MISSING_RIGHT.with_detail(1)),
            "one snapshot still lives"
        );

        // Second child detaches: the parent unfreezes to exclusive.
        let mut c2 = c2;
        c2.detach().unwrap();
        parent.note_child_detached().unwrap();
        assert_eq!(parent.state(), CowState::Exclusive);
        assert!(
            parent.write().is_ok(),
            "the last detachment unfreezes the parent"
        );
    }

    #[test]
    fn forking_a_snapshot_builds_a_tree() {
        let root = MemoryObject::paged(A, 4).unwrap();
        let mid = root.fork(B).unwrap();
        let root = restate(root, root.forked_parent_state(B));
        // Forking the uncopied snapshot: `mid` becomes a frozen parent itself.
        let leaf = mid.fork(C).unwrap();
        let mid = restate(mid, mid.forked_parent_state(C));
        assert_eq!(mid.state(), CowState::Forked { children: 1 });
        assert_eq!(
            leaf.state(),
            CowState::Snapshot {
                parent: B,
                copied: false
            }
        );
        let _ = root; // still Forked{1} over B
    }

    #[test]
    fn self_fork_and_illegal_transitions_are_refused() {
        let parent = MemoryObject::paged(A, 4).unwrap();
        assert_eq!(
            parent.fork(A),
            Err(ARGUMENT_INVALID_FIELD.with_detail(0xA000_u64 as u32)),
            "an object cannot fork itself"
        );

        // note_child_detached on a non-parent is a kernel bug.
        let mut exclusive = MemoryObject::paged(A, 4).unwrap();
        assert_eq!(
            exclusive.note_child_detached(),
            Err(INTERNAL_CORRUPT_STATE.with_detail(0))
        );

        // Detaching a frozen parent is refused, naming the snapshot count.
        assert_eq!(
            CowState::Forked { children: 3 }.detach().err(),
            Some(AUTHORITY_MISSING_RIGHT.with_detail(3))
        );
    }

    #[test]
    fn detaching_twice_or_exclusively_is_a_no_op() {
        let mut obj = MemoryObject::paged(A, 4).unwrap();
        assert!(obj.detach().is_ok(), "exclusive: nothing to detach");
        assert_eq!(obj.state(), CowState::Exclusive);

        let mut child = MemoryObject::paged(A, 4).unwrap().fork(B).unwrap();
        child.detach().unwrap();
        assert!(child.detach().is_ok(), "already detached: no-op");
        assert_eq!(
            child.state(),
            CowState::Snapshot {
                parent: A,
                copied: true
            }
        );
    }

    #[test]
    fn every_backing_kind_forks_identically() {
        let contig = MemoryObject::contiguous(A, 0, 4).unwrap();
        let child = contig.fork(B).unwrap();
        assert_eq!(*child.backing(), Backing::Contiguous { base: 0, order: 4 });

        let phys = MemoryObject::physical(A, 0x2000_0000, 2).unwrap();
        let child = phys.fork(B).unwrap();
        assert_eq!(
            *child.backing(),
            Backing::Physical {
                base: 0x2000_0000,
                frames: 2
            }
        );

        let pager = MemoryObject::pager_backed(A, PagerId(9), 6).unwrap();
        let child = pager.fork(B).unwrap();
        assert_eq!(
            *child.backing(),
            Backing::PagerBacked {
                provider: PagerId(9),
                size_frames: 6
            }
        );
        assert_eq!(child.state().parent_of(), Some(A));
    }
}
