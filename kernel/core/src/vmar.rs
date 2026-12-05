// SPDX-License-Identifier: Apache-2.0 OR MIT
//! The root Vmar: where a `VmObject` will be mapped (§3.2, M1 1.3).
//!
//! `process_create` returns the process and the root Vmar of its fresh
//! address space — that is the declared signature the ABI pins
//! (`kernel/abi/src/syscall.rs`, row 3) — so the object exists now, empty
//! and honest: an honest empty kernel object of type `VMAR` that carries one
//! structural reference from its process and supports no operation yet.
//!
//! Mappings — `VMAR_MAP`, protection, the page-table work — arrive with
//! address spaces and `sol-mem` integration (wave 2). Nothing here fakes
//! them: an operation this object does not implement is refused by the
//! dispatcher's ledger, not silently accepted by a stub.
//!
//! Status: M1 1.3 (`docs/plan/21-roadmap.md`).

/// One Vmar: empty by construction until address spaces land.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Vmar;

impl Vmar {
    /// The root Vmar of a fresh address space.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}
