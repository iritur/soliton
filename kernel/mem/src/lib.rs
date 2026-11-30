//! Memory: frames, memory objects and accounts.
//!
//! Owns: the frame allocator (per-CPU caches over a buddy allocator), memory
//! objects and address regions, copy-on-write children, the pager protocol,
//! huge-page policy, and the per-component memory accounts.
//!
//! Must not: touch page tables or the TLB — that is `sol-arch`. Device and user
//! memory is untyped and reachable only through cursor types that never form a
//! reference (ADR-008).
//! Status: stub — M1 (`docs/plan/21-roadmap.md`).

#![no_std]
