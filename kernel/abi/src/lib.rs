// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Wire types and the syscall definition shared by the kernel and every component.
//!
//! Owns: object types, rights (a per-type mask of methods), 8-byte `Copy`
//! `SolError` (six closed domains + detail, cancellation as flag, generated
//! from `errors.toml` per ADR-026), 32-byte `DiagRecord` wire framing, the
//! compiled manifest record, and the `sol_syscall!` declaration from which the
//! dispatcher, the user-space wrappers and the reference table are generated.
//!
//! Must not: depend on any other crate, allocate, or contain behaviour.
//! Status: M1 1.1 in progress — `SolError` wire type & catalogue (`docs/plan/21-roadmap.md`).

#![no_std]

#[cfg(test)]
extern crate std;

pub mod error;

pub use error::{FLAG_CANCELLED, FLAG_PARTIAL, INTERNAL, MAX_WIRE_DOMAIN, SolError};
