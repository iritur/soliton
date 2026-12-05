// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Kernel object identity (§3.2, M1 1.3).
//!
//! Every kernel object — a job, a process, a thread, a channel — is named by
//! a [`KoId`]: an index into the kernel's object table plus the generation of
//! its occupant. The shape is the handle table's, one level up, for the same
//! reason (`handle.rs`): a value that has been destroyed can never name a new
//! object, because re-allocating a slot bumps its generation, and a stale
//! `KoId` then refuses instead of resolving.
//!
//! Generations start at `1`; `0` is unmintable, so a zeroed or forged word
//! can never name a live object, and on `u32` wrap the value `0` is skipped —
//! the hardening `handle.rs` applies to handle generations (the wave-1
//! follow-up), applied to object identity before it can ever wrap in the
//! field.
//!
//! Status: M1 1.3 (`docs/plan/21-roadmap.md`).

/// Identity of one kernel object: where it sits, and which occupant.
///
/// Copyable and comparable, never decoded by callers: the object table is the
/// only authority on what a `KoId` names, exactly as a handle table is the
/// only authority on a [`crate::Handle`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KoId {
    index: u32,
    generation: u32,
}

impl KoId {
    /// Assemble an identity. Crate-internal on purpose: minting is the
    /// object table's job ([`crate::object::ObjectTable::alloc`]), so no
    /// caller can construct a `KoId` that never named anything.
    #[must_use]
    pub(crate) const fn mint(index: u32, generation: u32) -> Self {
        Self { index, generation }
    }

    /// The table slot the identity names.
    #[must_use]
    pub const fn index(self) -> u32 {
        self.index
    }

    /// The occupant generation that minted the identity.
    #[must_use]
    pub const fn generation(self) -> u32 {
        self.generation
    }

    /// Pack into one 64-bit word (generation high, index low) — the shape a
    /// wire encoding or an `ipc::ObjRef` carries.
    #[must_use]
    pub const fn packed(self) -> u64 {
        ((self.generation as u64) << 32) | self.index as u64
    }

    /// Unpack [`KoId::packed`]. Unvalidated by design — the table is the
    /// only authority on what the result names.
    #[must_use]
    pub const fn from_packed(bits: u64) -> Self {
        Self::mint(bits as u32, (bits >> 32) as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identities_round_trip_through_one_word() {
        let id = KoId::mint(3, 7);
        assert_eq!(id.index(), 3);
        assert_eq!(id.generation(), 7);
        assert_eq!(KoId::from_packed(id.packed()), id);
        // Distinct occupants of one slot differ; distinct slots never collide.
        assert_ne!(KoId::mint(3, 8), id);
        assert_ne!(KoId::mint(4, 7), id);
    }

    #[test]
    fn generation_zero_is_representable_but_never_minted_by_the_table() {
        // `from_packed(0)` decodes — it is unvalidated input, like a forged
        // handle value — but the object table never mints a generation of 0
        // (`object::ObjectTable::alloc` starts at 1 and skips 0 on wrap), so
        // a zeroed word can never name a live object. The same contract as
        // the handle table's generation 0 (`handle.rs`).
        let forged = KoId::from_packed(0);
        assert_eq!(forged.index(), 0);
        assert_eq!(forged.generation(), 0);
        assert_ne!(KoId::mint(0, 1), forged);
    }

    #[test]
    fn packed_words_of_the_extremes_round_trip() {
        for (index, generation) in [(0u32, 1u32), (u32::MAX, u32::MAX), (u32::MAX, 1), (0, 2)] {
            let id = KoId::mint(index, generation);
            assert_eq!(KoId::from_packed(id.packed()), id, "{index}/{generation}");
        }
    }
}
