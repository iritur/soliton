// SPDX-License-Identifier: Apache-2.0 OR MIT
//! The 32-byte `DiagRecord` wire framing of `sol-diag` (ADR-026).
//!
//! Tier 2 of ADR-026 emits fixed 32-byte binary records into lockless per-CPU
//! SPSC rings (the ring header and access discipline live in [`crate::wire`]).
//! A record never carries text: level, category, cpu, span and the 8-byte
//! [`SolError`] word are the whole payload; templates, signatures and
//! `file:line` are interned once in the non-loaded `.sol_diag` ELF section,
//! not stored per record. Anything beyond this framing — drain loops, filters'
//! runtime storage, the emergency panic lane — is sol-core policy, not ABI.

use crate::error::SolError;

/// No diagnostics; the compile-time `max_level` floor of ADR-026.
pub const LEVEL_OFF: u8 = 0;
pub const LEVEL_ERROR: u8 = 1;
pub const LEVEL_WARN: u8 = 2;
pub const LEVEL_INFO: u8 = 3;
pub const LEVEL_DEBUG: u8 = 4;
pub const LEVEL_TRACE: u8 = 5;

/// `true` when a record at `level` passes a filter set to `max_level`.
///
/// The compile-time `max_level_*` half of the ADR-026 filter (the atomic
/// per-category bitmask is the other half — see [`DiagRecord::passes`]). `OFF`
/// never passes: a level-0 record is a framing error, not silence.
#[must_use]
pub const fn level_enabled(max_level: u8, level: u8) -> bool {
    level != LEVEL_OFF && level <= max_level
}

/// Closed diagnostic categories (`sol-diag` "1-line category declaration",
/// ADR-026). Indexed, so a category fits a byte and a u32 filter bitmask.
pub const CATEGORY_KERNEL: u8 = 0;
pub const CATEGORY_SCHED: u8 = 1;
pub const CATEGORY_MEM: u8 = 2;
pub const CATEGORY_IPC: u8 = 3;
pub const CATEGORY_DEV: u8 = 4;
pub const CATEGORY_FS: u8 = 5;
pub const CATEGORY_NET: u8 = 6;
pub const CATEGORY_UI: u8 = 7;
pub const CATEGORY_PKG: u8 = 8;
pub const CATEGORY_TEST: u8 = 9;

/// Number of live categories; also the exclusive bound for validity.
pub const CATEGORY_COUNT: u8 = 10;

/// The bit `category` occupies in the per-category filter bitmask.
#[must_use]
pub const fn category_bit(category: u8) -> Option<u32> {
    if category < CATEGORY_COUNT {
        Some(1u32 << category)
    } else {
        None
    }
}

/// Stable category names for the offline decoder (`soliton-logs`), never
/// carried in records.
#[must_use]
pub const fn category_name(category: u8) -> &'static str {
    match category {
        CATEGORY_KERNEL => "kernel",
        CATEGORY_SCHED => "sched",
        CATEGORY_MEM => "mem",
        CATEGORY_IPC => "ipc",
        CATEGORY_DEV => "dev",
        CATEGORY_FS => "fs",
        CATEGORY_NET => "net",
        CATEGORY_UI => "ui",
        CATEGORY_PKG => "pkg",
        CATEGORY_TEST => "test",
        _ => "invalid",
    }
}

/// Record flag: this record marks that records before it were dropped.
///
/// Explicit drop-count records (ADR-026): the ring writes one of these instead
/// of silently advancing past lost entries, so a journal never lies about
/// completeness. The dropped count travels in the `seq` gap, not in a field.
pub const REC_FLAG_DROP_MARK: u32 = 1;

/// One diagnostic event, exactly 32 bytes, zero padding (ADR-026).
///
/// The field order is the wire order: `u8`s and `u16` pack the first word,
/// the 8-byte [`SolError`] lands on its 4-byte boundary without a hole, the
/// `u64` timestamp stays 8-byte aligned, and the two trailing `u32`s fill the
/// second half-word — 32 bytes with no interior or tail padding, so copying
/// across the boundary never leaks uninitialized bytes.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DiagRecord {
    /// [`LEVEL_ERROR`]..[`LEVEL_TRACE`] (never [`LEVEL_OFF`]).
    pub level: u8,
    /// One of the `CATEGORY_*` constants.
    pub category: u8,
    /// The per-CPU ring this record came from (kernel state is per-CPU).
    pub cpu: u16,
    /// Enclosing span; `0` = no span. Resolved against `.sol_diag` metadata.
    pub span_id: u32,
    /// The structured error word — `code` + `detail` plus domain and flags.
    pub error: SolError,
    /// Frame-clock timestamp; the kernel obtains it only through `Env`.
    pub timestamp: u64,
    /// `REC_FLAG_*` bits.
    pub flags: u32,
    /// Per-CPU sequence number; wrap-unsafe by design — gaps (`seq` jumps)
    /// are how the journal detects loss, so it must count, not wrap cleanly.
    pub seq: u32,
}

const _: () = assert!(core::mem::size_of::<DiagRecord>() == 32);
const _: () = assert!(core::mem::align_of::<DiagRecord>() == 8);
const _: () = assert!(core::mem::offset_of!(DiagRecord, level) == 0);
const _: () = assert!(core::mem::offset_of!(DiagRecord, category) == 1);
const _: () = assert!(core::mem::offset_of!(DiagRecord, cpu) == 2);
const _: () = assert!(core::mem::offset_of!(DiagRecord, span_id) == 4);
const _: () = assert!(core::mem::offset_of!(DiagRecord, error) == 8);
const _: () = assert!(core::mem::offset_of!(DiagRecord, timestamp) == 16);
const _: () = assert!(core::mem::offset_of!(DiagRecord, flags) == 24);
const _: () = assert!(core::mem::offset_of!(DiagRecord, seq) == 28);

impl DiagRecord {
    /// Assemble a record with no flags set.
    #[must_use]
    pub const fn new(
        level: u8,
        category: u8,
        cpu: u16,
        span_id: u32,
        error: SolError,
        timestamp: u64,
        seq: u32,
    ) -> Self {
        Self {
            level,
            category,
            cpu,
            span_id,
            error,
            timestamp,
            flags: 0,
            seq,
        }
    }

    /// `true` when the record is decodable on the wire: a real level, a live
    /// category, and an error word whose domain fits the closed set (the
    /// kernel-only `INTERNAL` domain is legal *here* — diag rings are
    /// kernel-side — but the reserved code `0` never is).
    #[must_use]
    pub const fn is_wellformed(&self) -> bool {
        if self.level == LEVEL_OFF || self.level > LEVEL_TRACE || self.category >= CATEGORY_COUNT {
            return false;
        }
        if self.error.domain > crate::error::MAX_WIRE_DOMAIN || self.error.code == 0 {
            return false;
        }
        true
    }

    /// `true` when the record passes both filter halves of ADR-026: the level
    /// gate and the per-category bitmask.
    #[must_use]
    pub const fn passes(&self, max_level: u8, enabled_categories: u32) -> bool {
        if !level_enabled(max_level, self.level) {
            return false;
        }
        match category_bit(self.category) {
            Some(bit) => enabled_categories & bit != 0,
            None => false,
        }
    }

    /// Pack to the 32 little-endian wire bytes a journal or a cross-image
    /// decoder consumes. Every field is written explicitly; no struct memcpy.
    #[must_use]
    pub const fn pack_wire(&self) -> [u8; 32] {
        let mut out = [0u8; 32];
        out[0] = self.level;
        out[1] = self.category;
        let cpu = self.cpu.to_le_bytes();
        out[2] = cpu[0];
        out[3] = cpu[1];
        let span = self.span_id.to_le_bytes();
        out[4] = span[0];
        out[5] = span[1];
        out[6] = span[2];
        out[7] = span[3];
        out[8] = self.error.domain;
        out[9] = self.error.flags;
        let code = self.error.code.to_le_bytes();
        out[10] = code[0];
        out[11] = code[1];
        let detail = self.error.detail.to_le_bytes();
        out[12] = detail[0];
        out[13] = detail[1];
        out[14] = detail[2];
        out[15] = detail[3];
        let ts = self.timestamp.to_le_bytes();
        out[16] = ts[0];
        out[17] = ts[1];
        out[18] = ts[2];
        out[19] = ts[3];
        out[20] = ts[4];
        out[21] = ts[5];
        out[22] = ts[6];
        out[23] = ts[7];
        let flags = self.flags.to_le_bytes();
        out[24] = flags[0];
        out[25] = flags[1];
        out[26] = flags[2];
        out[27] = flags[3];
        let seq = self.seq.to_le_bytes();
        out[28] = seq[0];
        out[29] = seq[1];
        out[30] = seq[2];
        out[31] = seq[3];
        out
    }

    /// Decode wire bytes produced by [`DiagRecord::pack_wire`]; `None` unless
    /// the record is [`DiagRecord::is_wellformed`]. A journal never renders a
    /// record it cannot fully decode.
    #[must_use]
    pub const fn unpack_wire(bytes: &[u8; 32]) -> Option<Self> {
        let record = Self {
            level: bytes[0],
            category: bytes[1],
            cpu: u16::from_le_bytes([bytes[2], bytes[3]]),
            span_id: u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            error: SolError {
                domain: bytes[8],
                flags: bytes[9],
                code: u16::from_le_bytes([bytes[10], bytes[11]]),
                detail: u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]),
            },
            timestamp: u64::from_le_bytes([
                bytes[16], bytes[17], bytes[18], bytes[19], bytes[20], bytes[21], bytes[22],
                bytes[23],
            ]),
            flags: u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]),
            seq: u32::from_le_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]),
        };
        if record.is_wellformed() {
            Some(record)
        } else {
            None
        }
    }
}

impl From<SolError> for DiagRecord {
    /// Seed an error record from a `SolError`: [`LEVEL_ERROR`], the `kernel`
    /// category, cpu/span/timestamp/seq zero (the emitter fills per-CPU context
    /// through the setters of its ring — this conversion only fixes the parts
    /// the error word already knows).
    fn from(error: SolError) -> Self {
        Self::new(LEVEL_ERROR, CATEGORY_KERNEL, 0, 0, error, 0, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{FLAG_CANCELLED, FLAG_PARTIAL, MAX_WIRE_DOMAIN};

    fn sample_record() -> DiagRecord {
        DiagRecord::new(
            LEVEL_WARN,
            CATEGORY_SCHED,
            7,
            0xDEAD_BEEF,
            SolError::new(3, 42, 0xCAFE).with_flags(FLAG_PARTIAL),
            0x0123_4567_89AB_CDEF,
            0x5566_7788,
        )
    }

    #[test]
    fn framing_contract_is_32_bytes_aligned8_without_padding() {
        assert_eq!(core::mem::size_of::<DiagRecord>(), 32);
        assert_eq!(core::mem::align_of::<DiagRecord>(), 8);
        for (field, offset) in [
            (core::mem::offset_of!(DiagRecord, level), 0),
            (core::mem::offset_of!(DiagRecord, category), 1),
            (core::mem::offset_of!(DiagRecord, cpu), 2),
            (core::mem::offset_of!(DiagRecord, span_id), 4),
            (core::mem::offset_of!(DiagRecord, error), 8),
            (core::mem::offset_of!(DiagRecord, timestamp), 16),
            (core::mem::offset_of!(DiagRecord, flags), 24),
            (core::mem::offset_of!(DiagRecord, seq), 28),
        ] {
            assert_eq!(field, offset, "field drifted from the wire offset");
        }
    }

    #[test]
    fn level_filter_gates_off_and_above_max() {
        for max in LEVEL_OFF..=LEVEL_TRACE {
            for level in LEVEL_OFF..=LEVEL_TRACE {
                let expected = level != LEVEL_OFF && level <= max;
                assert_eq!(
                    level_enabled(max, level),
                    expected,
                    "max={max} level={level}"
                );
            }
        }
        // Trace-level records die at every production max level; error passes
        // everywhere except the fully-disabled floor.
        assert!(!level_enabled(LEVEL_TRACE, LEVEL_OFF));
        assert!(!level_enabled(LEVEL_OFF, LEVEL_ERROR));
        assert!(level_enabled(LEVEL_ERROR, LEVEL_ERROR));
    }

    #[test]
    fn category_mask_and_passes_gate_both_halves() {
        let record = sample_record(); // WARN / sched
        let sched = category_bit(CATEGORY_SCHED).unwrap();
        let mem = category_bit(CATEGORY_MEM).unwrap();

        assert!(record.passes(LEVEL_WARN, sched));
        assert!(
            !record.passes(LEVEL_ERROR, sched),
            "level gate below the record"
        );
        assert!(!record.passes(LEVEL_TRACE, mem), "category gate off");
        assert!(record.passes(LEVEL_TRACE, sched | mem));
        assert!(!record.passes(LEVEL_TRACE, 0));

        assert_eq!(category_bit(CATEGORY_COUNT), None, "category out of range");
        assert_eq!(category_bit(CATEGORY_TEST), Some(1 << CATEGORY_TEST));
        assert_eq!(category_name(CATEGORY_COUNT), "invalid");
    }

    #[test]
    fn wire_pack_unpack_round_trips_every_field() {
        let record = sample_record();
        let bytes = record.pack_wire();
        assert_eq!(bytes.len(), 32);
        assert_eq!(DiagRecord::unpack_wire(&bytes), Some(record));

        // Extremes survive the byte round-trip.
        let extreme = DiagRecord::new(
            LEVEL_TRACE,
            CATEGORY_TEST,
            u16::MAX,
            u32::MAX,
            SolError::new(MAX_WIRE_DOMAIN, u16::MAX, u32::MAX).with_flags(FLAG_CANCELLED),
            u64::MAX,
            u32::MAX,
        );
        assert_eq!(DiagRecord::unpack_wire(&extreme.pack_wire()), Some(extreme));
    }

    #[test]
    fn kernel_internal_errors_are_legal_in_diag_records() {
        // The diag ring is kernel-side: INTERNAL (domain 0) records exist.
        let internal = DiagRecord::new(
            LEVEL_ERROR,
            CATEGORY_KERNEL,
            0,
            0,
            SolError::new(crate::error::INTERNAL, 1, 99),
            0,
            0,
        );
        assert!(internal.is_wellformed());
        assert_eq!(
            DiagRecord::unpack_wire(&internal.pack_wire()),
            Some(internal)
        );
    }

    #[test]
    fn unpack_rejects_malformed_records_fail_closed() {
        let good = sample_record().pack_wire();

        // Level OFF and out-of-range levels.
        let mut bad = good;
        bad[0] = LEVEL_OFF;
        assert_eq!(DiagRecord::unpack_wire(&bad), None);
        bad[0] = LEVEL_TRACE + 1;
        assert_eq!(DiagRecord::unpack_wire(&bad), None);

        // Out-of-range category.
        bad = good;
        bad[1] = CATEGORY_COUNT;
        assert_eq!(DiagRecord::unpack_wire(&bad), None);

        // Wire-impossible domain (INTERNAL is fine, > MAX_WIRE_DOMAIN is not).
        bad = good;
        bad[8] = crate::error::MAX_WIRE_DOMAIN + 1;
        assert_eq!(DiagRecord::unpack_wire(&bad), None);

        // Reserved code 0.
        bad = good;
        bad[10] = 0;
        bad[11] = 0;
        assert_eq!(DiagRecord::unpack_wire(&bad), None);
    }

    #[test]
    fn drop_mark_flag_is_the_only_defined_bit() {
        let mut record = sample_record();
        assert_eq!(record.flags, 0);
        record.flags = REC_FLAG_DROP_MARK;
        let round = DiagRecord::unpack_wire(&record.pack_wire()).unwrap();
        assert_eq!(round.flags, REC_FLAG_DROP_MARK);
        assert!(round.is_wellformed());
    }

    #[test]
    fn from_solerror_seeds_error_record_with_zeroed_context() {
        let err = SolError::new(5, 7, 1);
        let record: DiagRecord = err.into();
        assert_eq!(record.level, LEVEL_ERROR);
        assert_eq!(record.category, CATEGORY_KERNEL);
        assert_eq!(record.error, err);
        assert_eq!(record.cpu, 0);
        assert_eq!(record.span_id, 0);
        assert_eq!(record.timestamp, 0);
        assert_eq!(record.seq, 0);
        assert!(record.is_wellformed());
    }
}
