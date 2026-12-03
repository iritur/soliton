// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Wire and kernel structured error representation (ADR-026).
//!
//! Every change to this file is an ABI change. `SolError` is an 8-byte `#[repr(C)]`
//! `Copy` value with zero padding bytes:
//! - `domain`: closed set `1..=6` on the wire (`AUTHORITY`, `ADMISSION`, `RESOURCE`,
//!   `PEER`, `ARGUMENT`, `DEVICE`), plus kernel-only `INTERNAL = 0` that must never
//!   cross the wire.
//! - `flags`: completion/in-process modifiers (`FLAG_CANCELLED`, `FLAG_PARTIAL`).
//!   Cancellation and partial completion are flags, never error codes (ADR-026).
//! - `code`: nonzero per-domain `u16` error code (`0` is reserved).
//! - `detail`: per-code `u32` detail word whose contract is documented in
//!   `kernel/abi/errors.toml`.

/// Kernel-only error domain (`0`). Never legal on the wire; `SolError::try_pack_wire`
/// returns `None`, `SolError::pack_wire` panics in all build profiles, and
/// `SolError::unpack_wire` always rejects it.
pub const INTERNAL: u8 = 0;

/// Highest valid wire error domain (`DEVICE = 6`).
pub const MAX_WIRE_DOMAIN: u8 = 6;

/// Completion flag indicating the operation was cancelled (never an error code, ADR-026).
pub const FLAG_CANCELLED: u8 = 1;

/// Completion/in-process modifier indicating partial completion; `detail` carries the
/// explicit count rather than inferring a short result from an error code (ADR-026).
pub const FLAG_PARTIAL: u8 = 2;

/// 8-byte `Copy` structured error shared by the kernel and the wire ABI (ADR-026).
///
/// Layout has no padding bytes (`u8` + `u8` + `u16` + `u32` = 8 bytes, 4-byte aligned)
/// so copying across privilege boundaries never leaks uninitialized padding.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SolError {
    /// Closed error domain (`1..=6` on the wire; `0 = INTERNAL` kernel-only).
    pub domain: u8,
    /// Completion / in-process modifier flags (`FLAG_CANCELLED`, `FLAG_PARTIAL`).
    pub flags: u8,
    /// Nonzero per-domain error code (`0` is reserved).
    pub code: u16,
    /// Per-code detail word answering the caller's next question (e.g., quota limit,
    /// offending capability slot, highest supported protocol version).
    pub detail: u32,
}

const _: () = assert!(core::mem::size_of::<SolError>() == 8);
const _: () = assert!(core::mem::align_of::<SolError>() == 4);

impl SolError {
    /// Construct a `SolError` with zero flags.
    #[must_use]
    pub const fn new(domain: u8, code: u16, detail: u32) -> Self {
        Self {
            domain,
            flags: 0,
            code,
            detail,
        }
    }

    /// Return a copy of this error with the `detail` word replaced.
    #[must_use]
    pub const fn with_detail(self, detail: u32) -> Self {
        Self { detail, ..self }
    }

    /// Return a copy of this error with `flags` set to the given mask.
    #[must_use]
    pub const fn with_flags(self, flags: u8) -> Self {
        Self { flags, ..self }
    }

    /// Try to pack `(domain, code)` into the negative wire return format
    /// `-((domain << 16) | code)`.
    ///
    /// `detail` travels out-of-band (e.g., in `Cqe.ext`), and `flags` stay in-process or
    /// in the completion flags word. Returns `None` in all build profiles when `domain` is
    /// outside `1..=MAX_WIRE_DOMAIN` (including kernel-only `INTERNAL = 0`) or `code == 0`
    /// (reserved), so invalid or internal errors never cross the wire or fail open to `0`.
    #[must_use]
    pub const fn try_pack_wire(self) -> Option<i32> {
        if self.domain == INTERNAL || self.domain > MAX_WIRE_DOMAIN || self.code == 0 {
            return None;
        }
        Some(-(((self.domain as i32) << 16) | (self.code as i32)))
    }

    /// Pack `(domain, code)` into the negative wire return format `-((domain << 16) | code)`.
    ///
    /// `detail` travels out-of-band (e.g., in `Cqe.ext`), and `flags` stay in-process or
    /// in the completion flags word.
    ///
    /// # Panics
    ///
    /// Panics unconditionally (including in release builds) if `self.domain` is outside
    /// `1..=MAX_WIRE_DOMAIN` (including kernel-only `INTERNAL = 0`) or if `self.code == 0`.
    /// Use [`SolError::try_pack_wire`] when a non-panicking boundary check is needed.
    #[must_use]
    pub const fn pack_wire(self) -> i32 {
        if let Some(packed) = self.try_pack_wire() {
            return packed;
        }
        assert!(
            self.domain != INTERNAL && self.domain <= MAX_WIRE_DOMAIN,
            "SolError::pack_wire: domain must be in 1..=MAX_WIRE_DOMAIN"
        );
        panic!("SolError::pack_wire: code must be nonzero");
    }

    /// Decode a wire `i32` return value into `Some((domain, code))` when it encodes a
    /// valid wire error (`domain` in `1..=6`, nonzero `code`, and zero upper bits).
    ///
    /// Returns `None` for non-negative values (success), `i32::MIN`, `INTERNAL` (`0`),
    /// out-of-range domains (`> 6`), reserved code `0`, or any value with nonzero bits
    /// in `24..31`.
    #[must_use]
    pub const fn unpack_wire(v: i32) -> Option<(u8, u16)> {
        if v >= 0 {
            return None;
        }
        // `unsigned_abs` handles `i32::MIN` without signed negation overflow.
        let raw = v.unsigned_abs();
        let domain = raw >> 16;
        let code = (raw & 0xFFFF) as u16;
        if domain == INTERNAL as u32 || domain > MAX_WIRE_DOMAIN as u32 || code == 0 {
            return None;
        }
        Some((domain as u8, code))
    }

    /// Returns `true` if this error belongs to the kernel-only `INTERNAL` domain.
    #[must_use]
    pub const fn is_internal(self) -> bool {
        self.domain == INTERNAL
    }
}

/// Build a `SolError` at a call site, ADR-026 Tier 1 style.
///
/// The message is **doc-only**: it exists for readers, generated docs and
/// `.sol_diag` tooling, never at runtime — the expansion stores it in an
/// unreferenced `const`, which emits no bytes, so `SolError` stays 8 bytes and
/// hot paths stay free of string storage. `file:line` travel into the diag
/// ring at the emission point (sol-core policy), not into the error value.
///
/// ```text
/// return sol_err!(RESOURCE_QUOTA_EXHAUSTED);
/// return sol_err!(RESOURCE_QUOTA_EXHAUSTED, detail = limit);
/// return sol_err!(RESOURCE_QUOTA_EXHAUSTED, detail = limit, "quota exhausted");
/// ```
#[macro_export]
macro_rules! sol_err {
    ($err:expr $(,)?) => {
        $err
    };
    ($err:expr, detail = $detail:expr $(,)?) => {
        $err.with_detail($detail)
    };
    ($err:expr, $msg:literal $(,)?) => {{
        // Unreferenced `const` items are never emitted: the message costs no
        // runtime bytes (ADR-026: zero runtime string storage).
        const _: &str = $msg;
        $err
    }};
    ($err:expr, detail = $detail:expr, $msg:literal $(,)?) => {{
        const _: &str = $msg;
        $err.with_detail($detail)
    }};
}

impl From<(u8, u16, u32)> for SolError {
    /// Assemble from `(domain, code, detail)` — the wire-adjacent tuple shape
    /// generated tables and FXT journals decode into.
    fn from(parts: (u8, u16, u32)) -> Self {
        let (domain, code, detail) = parts;
        SolError::new(domain, code, detail)
    }
}

impl From<SolError> for (u8, u16, u32) {
    /// Decompose into `(domain, code, detail)`; flags ride with the error
    /// value and are read there (`FLAG_CANCELLED` / `FLAG_PARTIAL`).
    fn from(err: SolError) -> Self {
        (err.domain, err.code, err.detail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_and_alignment_match_abi_contract() {
        assert_eq!(core::mem::size_of::<SolError>(), 8);
        assert_eq!(core::mem::align_of::<SolError>(), 4);
        assert_eq!(core::mem::offset_of!(SolError, domain), 0);
        assert_eq!(core::mem::offset_of!(SolError, flags), 1);
        assert_eq!(core::mem::offset_of!(SolError, code), 2);
        assert_eq!(core::mem::offset_of!(SolError, detail), 4);
    }

    #[test]
    fn pack_and_unpack_round_trip_all_wire_domains() {
        for domain in 1..=MAX_WIRE_DOMAIN {
            for code in [1u16, 2, 42, 0x7FFF, u16::MAX] {
                let err = SolError::new(domain, code, 0xDEAD_BEEF);
                assert!(!err.is_internal());
                let expected = -(((domain as i32) << 16) | (code as i32));
                assert_eq!(err.try_pack_wire(), Some(expected));
                let packed = err.pack_wire();
                assert!(packed < 0);
                assert_eq!(packed, expected);
                assert_eq!(SolError::unpack_wire(packed), Some((domain, code)));
            }
        }
    }

    #[test]
    fn unpack_rejects_non_errors_and_malformed_wire_values() {
        // Non-negative values are success, never errors.
        assert_eq!(SolError::unpack_wire(0), None);
        assert_eq!(SolError::unpack_wire(1), None);
        assert_eq!(SolError::unpack_wire(i32::MAX), None);

        // i32::MIN must not overflow or decode as a valid error.
        assert_eq!(SolError::unpack_wire(i32::MIN), None);

        // INTERNAL (domain 0) must never decode from the wire.
        assert_eq!(SolError::unpack_wire(-1), None);
        assert_eq!(SolError::unpack_wire(-0x0000_FFFF), None);

        // Out-of-range domain (> 6) rejected.
        assert_eq!(SolError::unpack_wire(-((7 << 16) | 1)), None);
        assert_eq!(SolError::unpack_wire(-((255 << 16) | 1)), None);

        // Nonzero upper bits (24..31) must not alias a valid domain via truncation.
        assert_eq!(SolError::unpack_wire(-((1 << 24) | (1 << 16) | 1)), None);

        // Reserved code 0 rejected.
        assert_eq!(SolError::unpack_wire(-(1 << 16)), None);
        assert_eq!(SolError::unpack_wire(-(6 << 16)), None);
    }

    #[test]
    fn internal_and_flags_helpers() {
        let internal = SolError::new(INTERNAL, 1, 7);
        assert!(internal.is_internal());
        assert_eq!(internal.flags, 0);
        assert_eq!(internal.detail, 7);

        let modified = SolError::new(3, 1, 0)
            .with_detail(4096)
            .with_flags(FLAG_PARTIAL);
        assert_eq!(modified.domain, 3);
        assert_eq!(modified.code, 1);
        assert_eq!(modified.detail, 4096);
        assert_eq!(modified.flags, FLAG_PARTIAL);
        assert_eq!(FLAG_CANCELLED, 1);
        assert_eq!(FLAG_PARTIAL, 2);
    }

    #[test]
    fn try_pack_wire_rejects_invalid_and_internal_errors() {
        // (0, 0) must never fail open to wire 0 (success).
        assert_eq!(SolError::new(INTERNAL, 0, 0).try_pack_wire(), None);

        // Kernel-only INTERNAL domain is rejected for every code.
        for code in [0u16, 1, 2, 3, u16::MAX] {
            assert_eq!(SolError::new(INTERNAL, code, 0).try_pack_wire(), None);
        }

        // Out-of-range domains (> MAX_WIRE_DOMAIN) are rejected.
        for domain in [MAX_WIRE_DOMAIN + 1, 8, 127, u8::MAX] {
            assert_eq!(SolError::new(domain, 0, 0).try_pack_wire(), None);
            assert_eq!(SolError::new(domain, 1, 0).try_pack_wire(), None);
        }

        // Reserved code 0 is rejected across all wire domains.
        for domain in 1..=MAX_WIRE_DOMAIN {
            assert_eq!(SolError::new(domain, 0, 0).try_pack_wire(), None);
        }

        // Verify const evaluation preserves fail-closed behavior.
        const ZERO_PACKED: Option<i32> = SolError::new(0, 0, 0).try_pack_wire();
        const INTERNAL_PACKED: Option<i32> = SolError::new(INTERNAL, 1, 0).try_pack_wire();
        assert_eq!(ZERO_PACKED, None);
        assert_eq!(INTERNAL_PACKED, None);
    }

    #[test]
    #[should_panic(expected = "domain must be in 1..=MAX_WIRE_DOMAIN")]
    fn pack_wire_refuses_zero_domain_and_code() {
        let _ = SolError::new(0, 0, 0).pack_wire();
    }

    #[test]
    #[should_panic(expected = "domain must be in 1..=MAX_WIRE_DOMAIN")]
    fn pack_wire_refuses_internal() {
        let _ = SolError::new(INTERNAL, 1, 0).pack_wire();
    }

    #[test]
    #[should_panic(expected = "domain must be in 1..=MAX_WIRE_DOMAIN")]
    fn pack_wire_refuses_domain_above_six() {
        let _ = SolError::new(7, 1, 0).pack_wire();
    }

    #[test]
    #[should_panic(expected = "domain must be in 1..=MAX_WIRE_DOMAIN")]
    fn pack_wire_refuses_domain_u8_max() {
        let _ = SolError::new(u8::MAX, 1, 0).pack_wire();
    }

    #[test]
    #[should_panic(expected = "code must be nonzero")]
    fn pack_wire_refuses_reserved_code_zero() {
        let _ = SolError::new(1, 0, 0).pack_wire();
    }

    #[test]
    fn sol_err_macro_builds_and_details_without_storing_the_message() {
        let base = SolError::new(3, 7, 0);

        // Bare and trailing-comma forms pass the error through unchanged.
        assert_eq!(sol_err!(base), base);
        assert_eq!(sol_err!(base,), base);

        // detail = form replaces the detail word.
        assert_eq!(sol_err!(base, detail = 4096).detail, 4096);
        assert_eq!(sol_err!(base, detail = 4096).domain, 3);

        // Message forms keep the value identical: the literal is doc-only.
        let with_msg = sol_err!(base, detail = 5, "quota exhausted");
        assert_eq!(with_msg, base.with_detail(5));
        let msg_only = sol_err!(base, "quota exhausted");
        assert_eq!(msg_only, base);

        // Const contexts work (table initializers); the message is not stored.
        const DETAILLED: SolError = sol_err!(SolError::new(6, 3, 0), detail = 9, "device busy");
        assert_eq!(DETAILLED, SolError::new(6, 3, 9));
    }

    #[test]
    fn tuple_conversions_round_trip_domain_code_detail() {
        let err = SolError::new(4, 77, 1234).with_flags(FLAG_CANCELLED);
        let tuple: (u8, u16, u32) = err.into();
        assert_eq!(tuple, (4, 77, 1234));

        let rebuilt: SolError = tuple.into();
        assert_eq!(rebuilt.domain, 4);
        assert_eq!(rebuilt.code, 77);
        assert_eq!(rebuilt.detail, 1234);
        assert_eq!(
            rebuilt.flags, 0,
            "tuple conversions carry domain/code/detail only"
        );

        // The kernel-only domain survives too (this is an in-kernel type).
        let internal: SolError = (INTERNAL, 2, 8).into();
        assert!(internal.is_internal());
    }
}
