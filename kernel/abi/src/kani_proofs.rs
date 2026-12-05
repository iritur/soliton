// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Kani proof harnesses for the ABI contracts (roadmap 1.7).
//!
//! This file is only ever compiled by `cargo kani` (`cfg(kani)`); normal
//! builds register it through an empty `#[cfg(kani)] mod` and never even
//! parse the contents. The proofs are *universal* — every input the type can
//! name, not sampled cases — which complements the loom litmus (every
//! *interleaving*, sampled inputs) and the mutation suite (every named escape
//! goes red). F's taxonomy: "Kani proves 5 properties over arbitrary handles".

use crate::error::{INTERNAL, MAX_WIRE_DOMAIN, SolError};
use crate::wire::{MIN_CAPACITY_POW2, MIN_ENTRY_BYTES_POW2, RING_MAGIC, RingHeader, RingLayout};
use core::sync::atomic::Ordering;

/// `unpack_wire` is total over `i32` and fails closed: a decoded pair is
/// always a legal wire domain with a nonzero code, and re-packing it is the
/// identity — no malformed wire word can smuggle a domain, and `i32::MIN`'
/// negation overflow cannot alias a valid error.
#[kani::proof]
fn unpack_wire_is_total_and_fails_closed() {
    let wire: i32 = kani::any();
    if let Some((domain, code)) = SolError::unpack_wire(wire) {
        kani::assert(
            (1..=MAX_WIRE_DOMAIN).contains(&domain),
            "only the six wire domains decode — INTERNAL (0) never does",
        );
        kani::assert(code != 0, "the reserved code never decodes");
        assert_eq!(
            SolError::new(domain, code, 0).try_pack_wire(),
            Some(wire),
            "the encoding is exact: re-packing the decoded pair is the identity"
        );
    }
}

/// `try_pack_wire` fails closed exactly on the invalid set: kernel-only
/// `INTERNAL`, out-of-range domains, and the reserved code `0` pack to `None`
/// in all build profiles (never fail open to wire `0` = success); everything
/// else packs to the exact negative wire form.
#[kani::proof]
fn try_pack_wire_fails_closed_on_exactly_the_invalid_set() {
    let domain: u8 = kani::any();
    let code: u16 = kani::any();
    let detail: u32 = kani::any();
    let packed = SolError::new(domain, code, detail).try_pack_wire();
    if domain == INTERNAL || domain > MAX_WIRE_DOMAIN || code == 0 {
        kani::assert(packed.is_none(), "invalid or internal errors never pack");
    } else {
        kani::assert(
            packed == Some(-(((domain as i32) << 16) | (code as i32))),
            "valid errors pack to the exact negative wire form",
        );
    }
}

/// `validate` fails closed on arbitrary shared-memory words (§3.4: shared
/// memory is untrusted input): a header whose fields a hostile peer may have
/// set to anything validates exactly when the magic matches, the geometry is
/// in range, and the cursors are coherent — and `Some` carries the exact
/// decoded geometry.
#[kani::proof]
fn validate_fails_closed_on_arbitrary_header_words() {
    let magic: u32 = kani::any();
    let capacity_pow2: u32 = kani::any();
    let entry_bytes_pow2: u32 = kani::any();
    let producer: u64 = kani::any();
    let consumer: u64 = kani::any();

    let header = RingHeader::new(MIN_CAPACITY_POW2, MIN_ENTRY_BYTES_POW2, 0);
    header.magic.store(magic, Ordering::Relaxed);
    header.capacity_pow2.store(capacity_pow2, Ordering::Relaxed);
    header
        .entry_bytes_pow2
        .store(entry_bytes_pow2, Ordering::Relaxed);
    header.store_producer(producer, Ordering::Relaxed);
    header.store_consumer(consumer, Ordering::Relaxed);

    match header.validate() {
        Some(layout) => {
            kani::assert(magic == RING_MAGIC, "Some implies the magic matched");
            kani::assert(
                layout.capacity() == 1u64 << capacity_pow2,
                "the decoded geometry is exact",
            );
            kani::assert(
                layout.distance_ok(producer, consumer),
                "the cursors were coherent",
            );
        }
        None => {
            let geometry = RingLayout::from_pows(capacity_pow2, entry_bytes_pow2);
            let incoherent = geometry.is_some_and(|laid| !laid.distance_ok(producer, consumer));
            kani::assert(
                magic != RING_MAGIC || geometry.is_none() || incoherent,
                "None implies one concrete check refused",
            );
        }
    }
}

/// For any geometry `from_pows` accepts, slot masking stays exact across the
/// whole `u64` cursor space (masking at use time keeps laps distinguishable).
#[kani::proof]
fn slot_of_is_exact_modulo_capacity_for_valid_layouts() {
    let capacity_pow2: u32 = kani::any();
    let cursor: u64 = kani::any();
    if let Some(layout) = RingLayout::from_pows(capacity_pow2, MIN_ENTRY_BYTES_POW2) {
        kani::assert(
            layout.slot_of(cursor) == cursor & (layout.capacity() - 1),
            "the slot is the cursor modulo capacity, exactly",
        );
        kani::assert(layout.distance_ok(cursor, cursor), "distance 0 is coherent");
    }
}
