//! Kernel core: objects, capabilities, IPC and threads.
//!
//! Owns: the object table and the handle table, rights, capability derivation and
//! iterative revocation, channels, ports, events, futex, threads, processes, jobs,
//! rings and their doorbells, exception ports, the syscall dispatcher.
//!
//! Must not: contain policy. Scheduling is `sol-sched`, memory is `sol-mem`, and
//! hardware is `sol-arch`. Kernel state here is per-CPU; a word shared between
//! cores names its ordering at the access.
//! Status: M1 1.3 first slice complete — the object model (object table,
//! per-kind pools, creator-pays quota, tombstone processes, iterative
//! destroy), cross-table handle lineage with revocation over every table
//! and in-flight record, the syscall dispatcher taking rights from the
//! declaration, and the IPC cores (`ipc`) awaiting their object-kind
//! wiring; the capability negative suite runs on the host
//! (`tests/escapes.rs`, ADR-028) and the guest boots follow with user mode
//! (`docs/plan/21-roadmap.md`).

#![no_std]

// Tests format assert messages, share a ring between threads and use `Vec`.
#[cfg(test)]
extern crate std;

pub mod dispatch;
pub mod handle;
pub mod ipc;
pub mod job;
pub mod kernel;
pub mod koid;
pub mod object;
pub mod process;
pub mod thread;
pub mod vmar;

pub use dispatch::ledger_self_check;
pub use handle::{Handle, HandleTable};
pub use ipc::futex::EXPECTED_FIELD as ipc_expected_field;
// The wire vocabulary travels with the kernel API: every public signature
// here names these types, and the negative suite (an external test crate)
// needs them to pin exact refusals.
pub use sol_abi::{
    ARGUMENT_INVALID_FIELD, ARGUMENT_UNKNOWN_OPCODE, AUTHORITY_MISSING_CAPABILITY,
    AUTHORITY_MISSING_RIGHT, AUTHORITY_REVOKED, INTERNAL_UNIMPLEMENTED, ObjType,
    RESOURCE_QUOTA_EXHAUSTED, Rights, SolError,
};
