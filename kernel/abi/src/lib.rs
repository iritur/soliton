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
pub mod error_gen;

pub use error::{FLAG_CANCELLED, FLAG_PARTIAL, INTERNAL, MAX_WIRE_DOMAIN, SolError};
pub use error_gen::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_constants_round_trip_and_respect_internal_domain() {
        assert!(INTERNAL_INVARIANT_VIOLATED.is_internal());
        assert_eq!(INTERNAL_INVARIANT_VIOLATED.domain, DOMAIN_INTERNAL);
        assert_eq!(INTERNAL_INVARIANT_VIOLATED.code, 1);

        let quota = RESOURCE_QUOTA_EXHAUSTED.with_detail(1024);
        assert!(!quota.is_internal());
        assert_eq!(quota.detail, 1024);
        assert_eq!(
            SolError::unpack_wire(quota.pack_wire()),
            Some((DOMAIN_RESOURCE, RESOURCE_QUOTA_EXHAUSTED.code))
        );

        let ver = PEER_VERSION_UNSUPPORTED.with_detail(2);
        assert_eq!(
            SolError::unpack_wire(ver.pack_wire()),
            Some((DOMAIN_PEER, PEER_VERSION_UNSUPPORTED.code))
        );
    }
}
