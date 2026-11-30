//! Wire types and the syscall definition shared by the kernel and every component.
//!
//! Owns: object types, rights (a per-type mask of methods), structured errors, the
//! compiled manifest record, and the `sol_syscall!` declaration from which the
//! dispatcher, the user-space wrappers and the reference table are generated.
//!
//! Must not: depend on any other crate, allocate, or contain behaviour.
//! Status: stub — M1 (`docs/plan/21-roadmap.md`).

#![no_std]
