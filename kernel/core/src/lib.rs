//! Kernel core: objects, capabilities, IPC and threads.
//!
//! Owns: the object table and the handle table, rights, capability derivation and
//! iterative revocation, channels, ports, events, futex, threads, processes, jobs,
//! rings and their doorbells, exception ports, the syscall dispatcher.
//!
//! Must not: contain policy. Scheduling is `sol-sched`, memory is `sol-mem`, and
//! hardware is `sol-arch`. Kernel state here is per-CPU; a word shared between
//! cores names its ordering at the access.
//! Status: M1 1.3 in progress — the generation-carrying handle table with
//! narrowed derivation and iterative revoke (`docs/plan/21-roadmap.md`).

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

pub use handle::{Handle, HandleTable};
