//! Scheduling: run queues and policies.
//!
//! Owns: per-CPU run queues with work stealing, the `Policy` trait, the EEVDF
//! default class, the refusing real-time class, background lending, and the
//! admission arithmetic.
//!
//! Must not: touch hardware, or hold a reference to a thread (it sees tasks
//! through `Policy` only). A profile selects the policy; two policies are never
//! linked at once.
//! Status: stub — M1 (`docs/plan/21-roadmap.md`).

#![no_std]
