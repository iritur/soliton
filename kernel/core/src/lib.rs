//! Kernel core: objects, capabilities, IPC and threads.
//!
//! Owns: the object table and the handle table, rights, capability derivation and
//! iterative revocation, channels, ports, events, futex, threads, processes, jobs,
//! rings and their doorbells, exception ports, the syscall dispatcher.
//!
//! Must not: contain policy. Scheduling is `sol-sched`, memory is `sol-mem`, and
//! hardware is `sol-arch`. Kernel state here is per-CPU; a word shared between
//! cores names its ordering at the access.
//! Status: stub — M1 (`docs/plan/21-roadmap.md`).

#![no_std]
