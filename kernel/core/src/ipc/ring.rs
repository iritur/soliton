// SPDX-License-Identifier: Apache-2.0 OR MIT
//! The kernel's ring adoption policy (ADR-004, `17-architecture.md` §3.4).
//!
//! The ring *wire* — the header layout, the cursor encoding, the epoch and
//! the `NEED_WAKEUP` flag with their per-access ordering discipline — is
//! shared contract and lives in `sol-abi` (`kernel/abi/src/wire.rs`). This
//! module is the *policy* that file deliberately leaves out: what the kernel
//! does to publish, to retire, and to decide whether a doorbell is owed.
//!
//! The one rule everything here follows: **a ring's page is peer-writable
//! shared memory, so the header on it is untrusted at every access, not only
//! at adoption.** What an operation trusts is the kernel's own record of the
//! ring — a [`RingIdentity`]: the geometry and the epoch [`adopt`] found,
//! kept in kernel memory where no peer can reach it. What it checks is the
//! header in front of it *against that record*: magic, epoch, geometry,
//! cursor coherence. A header the peer rewrote since the last call fails the
//! next call, whatever valid-looking values it now carries; it never earns
//! trust from an earlier one.
//!
//! What each operation refuses, and why that code:
//!
//! - a field that is not the adopted ring's — `ARGUMENT_INVALID_FIELD`,
//!   `detail` = the byte offset of the first offending field of the header;
//! - an epoch that moved — `PEER_RESTARTED`, `detail` = the new epoch: the
//!   occupant on the other side is a new one, and every token stamped with
//!   the old epoch is stale (§3.4 rule five);
//! - no free slot — `RESOURCE_RING_FULL`, `detail` = the capacity: the ring
//!   is bounded by the client's own limit, so filling it is the client's own
//!   refusal, not the kernel's failure (§3.4 rule one);
//! - an opcode outside the ring's closed set — `ARGUMENT_UNKNOWN_OPCODE`.
//!   The set stays small — submit, complete, register, notify — and an entry
//!   never carries a handle or a credential: a ring is a transport for work
//!   the owner already holds the authority for, never a second namespace
//!   (§12 "Ring security", ADR-004).
//!
//! The doorbell follows §3.4 rule six: ring it only when the peer armed
//! `NEED_WAKEUP`. A producer that never sees the flag publishes without a
//! single wake-up, so under load the doorbell count goes to zero.
//!
//! This module reads no clock and takes no lock; the three doorbell
//! implementations of §3.4 (polling, an IPI, user-level interrupts) sit behind
//! [`Doorbell`] and arrive with their hardware.
//!
//! Status: M1.3 first slice (`docs/plan/21-roadmap.md`); the exhaustive
//! `herd7`/`loom` litmus verification of the ordering discipline is roadmap
//! 1.7 scope.

use core::sync::atomic::{AtomicU8, Ordering};
use sol_abi::wire::{
    MAX_CAPACITY_POW2, MAX_ENTRY_BYTES_POW2, MIN_CAPACITY_POW2, MIN_ENTRY_BYTES_POW2, NEED_WAKEUP,
    RING_MAGIC, RingHeader, RingLayout,
};
use sol_abi::{
    ARGUMENT_INVALID_FIELD, ARGUMENT_UNKNOWN_OPCODE, PEER_RESTARTED, RESOURCE_RING_FULL, SolError,
};

use super::ObjRef;

// Byte offsets of the header fields, for `detail`. `kernel/abi/src/wire.rs`
// pins the layout with its own asserts; these tie the two files together so a
// layout change that moved a field fails here instead of mislabelling it.
/// Offset of the magic word.
pub const MAGIC_OFFSET: u32 = 0;
/// Offset of `capacity_pow2`.
pub const CAPACITY_OFFSET: u32 = 4;
/// Offset of `entry_bytes_pow2`.
pub const ENTRY_BYTES_OFFSET: u32 = 8;
/// Offset of the producer cursor.
pub const PRODUCER_OFFSET: u32 = 64;
/// Offset of the consumer cursor.
pub const CONSUMER_OFFSET: u32 = 128;

const _: () = assert!(core::mem::offset_of!(RingHeader, magic) as u32 == MAGIC_OFFSET);
const _: () = assert!(core::mem::offset_of!(RingHeader, capacity_pow2) as u32 == CAPACITY_OFFSET);
const _: () =
    assert!(core::mem::offset_of!(RingHeader, entry_bytes_pow2) as u32 == ENTRY_BYTES_OFFSET);
const _: () = assert!(core::mem::offset_of!(RingHeader, producer) as u32 == PRODUCER_OFFSET);
const _: () = assert!(core::mem::offset_of!(RingHeader, consumer) as u32 == CONSUMER_OFFSET);

/// Where a request/completion ring's entries carry their opcode: the first
/// byte. A ring kind whose records are opaque (a diagnostic journal, say) is
/// not adopted through this module's entry validation at all.
pub const CONTROL_OPCODE_OFFSET: usize = 0;

/// The closed opcode set of an adopted ring (§12 "Ring security").
pub mod opcode {
    /// Submit a unit of work.
    pub const SUBMIT: u8 = 1;
    /// Complete a unit of work.
    pub const COMPLETE: u8 = 2;
    /// Register a buffer set with the peer.
    pub const REGISTER: u8 = 3;
    /// Notify the peer without carrying work.
    pub const NOTIFY: u8 = 4;

    /// Whether `byte` names one of the four operations.
    #[must_use]
    pub const fn is_known(byte: u8) -> bool {
        matches!(byte, SUBMIT | COMPLETE | REGISTER | NOTIFY)
    }
}

/// A refusal whose `detail` was fixed at compile time.
const BAD_GEOMETRY: SolError = ARGUMENT_INVALID_FIELD.with_detail(CAPACITY_OFFSET);

/// What the kernel recorded when it adopted a ring: the geometry and the
/// epoch every later access must still find in the header.
///
/// Built only by [`adopt`], from a header that passed every check — so an
/// identity that exists is a sound one. It lives in kernel memory (the ring
/// object); the header lives on the peer's page. [`validate_now`] trusts this
/// record and checks the header against it, never the reverse.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RingIdentity {
    layout: RingLayout,
    epoch: u32,
}

impl RingIdentity {
    /// The ring's geometry.
    #[must_use]
    pub const fn layout(self) -> RingLayout {
        self.layout
    }

    /// The ring's generation at adoption — what a token must still match.
    #[must_use]
    pub const fn epoch(self) -> u32 {
        self.epoch
    }
}

/// Read the header on the page in front of you and, if it is a sound ring,
/// record what it is.
///
/// Every field loads `Relaxed` but the epoch, which loads `Acquire` to pair
/// with the owner's `bump_epoch`: this is one coherence observation of a page
/// a peer may be writing, not a synchronization point. The atomics exist so
/// the concurrent write is a stale value and not a data race; any value that
/// is not a live ring's fails the closed checks here.
pub fn adopt(header: &RingHeader) -> Result<RingIdentity, SolError> {
    if header.magic.load(Ordering::Relaxed) != RING_MAGIC {
        return Err(ARGUMENT_INVALID_FIELD.with_detail(MAGIC_OFFSET));
    }
    let capacity_pow2 = header.capacity_pow2.load(Ordering::Relaxed);
    if !(MIN_CAPACITY_POW2..=MAX_CAPACITY_POW2).contains(&capacity_pow2) {
        return Err(ARGUMENT_INVALID_FIELD.with_detail(CAPACITY_OFFSET));
    }
    let entry_bytes_pow2 = header.entry_bytes_pow2.load(Ordering::Relaxed);
    if !(MIN_ENTRY_BYTES_POW2..=MAX_ENTRY_BYTES_POW2).contains(&entry_bytes_pow2) {
        return Err(ARGUMENT_INVALID_FIELD.with_detail(ENTRY_BYTES_OFFSET));
    }
    let layout = RingLayout::from_pows(capacity_pow2, entry_bytes_pow2).ok_or(BAD_GEOMETRY)?;
    // The consumer never laps the producer and sits at most one capacity
    // behind. A cursor pair outside that is a corrupt or hostile header;
    // the lap is measured from the consumer, so the consumer is named.
    if !layout.distance_ok(
        header.load_producer(Ordering::Relaxed),
        header.load_consumer(Ordering::Relaxed),
    ) {
        return Err(ARGUMENT_INVALID_FIELD.with_detail(CONSUMER_OFFSET));
    }
    Ok(RingIdentity {
        layout,
        epoch: header.load_epoch(Ordering::Acquire),
    })
}

/// Check that the header on the page is *still exactly* the ring `id`
/// records, and return its geometry. The first step of every operation
/// below — there is no path that trusts the page's geometry over the record.
pub fn validate_now(header: &RingHeader, id: &RingIdentity) -> Result<RingLayout, SolError> {
    let layout = id.layout;
    if header.magic.load(Ordering::Relaxed) != RING_MAGIC {
        return Err(ARGUMENT_INVALID_FIELD.with_detail(MAGIC_OFFSET));
    }
    let epoch = header.load_epoch(Ordering::Acquire);
    // Equality, never ordering: validity must stay exact across the u32 wrap.
    if epoch != id.epoch {
        return Err(PEER_RESTARTED.with_detail(epoch));
    }
    // Geometry is immutable for the life of a ring, so any other value —
    // a valid one included — is a different ring than the one adopted.
    let claimed_capacity = u64::from(header.capacity_pow2.load(Ordering::Relaxed));
    if claimed_capacity > u64::from(MAX_CAPACITY_POW2)
        || (1u64 << claimed_capacity) != layout.capacity()
    {
        return Err(ARGUMENT_INVALID_FIELD.with_detail(CAPACITY_OFFSET));
    }
    let claimed_bytes = u64::from(header.entry_bytes_pow2.load(Ordering::Relaxed));
    if claimed_bytes > u64::from(MAX_ENTRY_BYTES_POW2)
        || (1u64 << claimed_bytes) != layout.entry_bytes()
    {
        return Err(ARGUMENT_INVALID_FIELD.with_detail(ENTRY_BYTES_OFFSET));
    }
    if !layout.distance_ok(
        header.load_producer(Ordering::Relaxed),
        header.load_consumer(Ordering::Relaxed),
    ) {
        return Err(ARGUMENT_INVALID_FIELD.with_detail(CONSUMER_OFFSET));
    }
    Ok(layout)
}

/// Check one entry the ring is about to carry, or has just copied out.
///
/// The opcode must be one of the closed set; `ARGUMENT_UNKNOWN_OPCODE`
/// carries the offending byte in `detail`. Called *before* anything is
/// written on the publish side, and *after* the copy-out on the retire side.
pub fn validate_entry(entry: &[u8], opcode_at: usize) -> Result<(), SolError> {
    match entry.get(opcode_at) {
        Some(&byte) if opcode::is_known(byte) => Ok(()),
        Some(&byte) => Err(ARGUMENT_UNKNOWN_OPCODE.with_detail(u32::from(byte))),
        // An entry shorter than its own opcode field cannot exist in a
        // validated ring (entries are at least 32 bytes); it is the caller's
        // buffer that is short.
        None => Err(ARGUMENT_INVALID_FIELD.with_detail(opcode_at as u32)),
    }
}

/// The mapping must cover the whole entry region before any offset into it
/// is computed — so every later index is inside the mapping by construction.
fn check_region(region: &[AtomicU8], layout: RingLayout) -> Result<(), SolError> {
    let needed = layout.capacity() * layout.entry_bytes();
    if u64::try_from(region.len()).is_ok_and(|have| have >= needed) {
        Ok(())
    } else {
        Err(ARGUMENT_INVALID_FIELD.with_detail(needed.min(u64::from(u32::MAX)) as u32))
    }
}

/// Producer side: write `entry` into the ring and publish it.
///
/// Returns `true` exactly when a doorbell is owed — the consumer armed
/// `NEED_WAKEUP` and no publish has rung it since (§3.4 rule six). The
/// caller rings; this module only decides.
///
/// # Errors
///
/// Nothing below writes a byte before every check has passed:
/// [`validate_now`]'s refusals; `ARGUMENT_INVALID_FIELD` (`detail` = the
/// region's size in bytes, saturated) for a mapping shorter than the entry
/// region; the same code (`detail` = the required size) for an entry whose
/// length is not the ring's entry size; [`validate_entry`]'s refusal;
/// `RESOURCE_RING_FULL` when every slot is waiting to be retired.
pub fn publish(
    header: &RingHeader,
    region: &[AtomicU8],
    id: &RingIdentity,
    opcode_at: usize,
    entry: &[u8],
) -> Result<bool, SolError> {
    let layout = validate_now(header, id)?;
    check_region(region, layout)?;
    if entry.len() != layout.entry_bytes() as usize {
        return Err(ARGUMENT_INVALID_FIELD.with_detail(layout.entry_bytes() as u32));
    }
    validate_entry(entry, opcode_at)?;

    // The consumer's cursor with `Acquire`: it publishes its retirements
    // with `Release`, and the freed slot must be visibly retired before it is
    // overwritten. Our own cursor nobody else writes — `Relaxed` is exact.
    let consumer = header.load_consumer(Ordering::Acquire);
    let producer = header.load_producer(Ordering::Relaxed);
    if RingLayout::distance(producer, consumer) >= layout.capacity() {
        return Err(RESOURCE_RING_FULL.with_detail(layout.capacity() as u32));
    }
    let offset = layout
        .byte_offset(producer)
        .ok_or(ARGUMENT_INVALID_FIELD.with_detail(PRODUCER_OFFSET))?;
    // Plain `Relaxed` stores: the entry bytes need no order among themselves,
    // only before the cursor that advertises them, and the `Release` store
    // below orders every earlier write of this thread. The offset is inside
    // the checked region and the entry is exactly one entry long, so every
    // index here is in bounds — an index, never a pointer into the mapping.
    for (i, byte) in entry.iter().enumerate() {
        region[offset + i].store(*byte, Ordering::Relaxed);
    }
    header.store_producer(producer.wrapping_add(1), Ordering::Release);

    // The publish is complete before the flag is tested: `request_doorbell`
    // fences, then reports whether the consumer had armed.
    Ok(header.request_doorbell())
}

/// Consumer side: copy the oldest entry out into `dst`, validate it, retire it.
///
/// `Ok(None)` when the ring is empty. `Ok(Some(n))` leaves `n` valid bytes at
/// the front of `dst`. The entry is copied into the caller's private buffer
/// before it is looked at — this module never hands back a view into shared
/// memory.
///
/// # Errors
///
/// [`validate_now`]'s refusals; a short mapping (see [`publish`]);
/// `ARGUMENT_INVALID_FIELD` (`detail` = the entry size) when `dst` cannot
/// hold one entry. An entry that fails validation
/// (`ARGUMENT_UNKNOWN_OPCODE`) **is retired**: one bad entry from the peer
/// must not wedge every entry behind it (§3.4 rule one — never hang the
/// survivor). Reversal condition: if a ring protocol ever needs a bad entry
/// to stop its queue, skipping becomes a per-ring-kind policy.
pub fn retire(
    header: &RingHeader,
    region: &[AtomicU8],
    id: &RingIdentity,
    opcode_at: usize,
    dst: &mut [u8],
) -> Result<Option<usize>, SolError> {
    let layout = validate_now(header, id)?;
    check_region(region, layout)?;
    // The producer's cursor with `Acquire`: it publishes with `Release`, so
    // an entry it advertises is complete before we read a byte of it.
    let producer = header.load_producer(Ordering::Acquire);
    retire_seen(header, region, layout, producer, opcode_at, dst)
}

/// The body of [`retire`] once the header has been validated and the
/// producer cursor observed. Separate so the one refusal that needs a race
/// to reach — the peer lapping us between the look and the copy — can be
/// tested without one.
pub fn retire_seen(
    header: &RingHeader,
    region: &[AtomicU8],
    layout: RingLayout,
    producer: u64,
    opcode_at: usize,
    dst: &mut [u8],
) -> Result<Option<usize>, SolError> {
    let entry_bytes = layout.entry_bytes() as usize;
    if dst.len() < entry_bytes {
        return Err(ARGUMENT_INVALID_FIELD.with_detail(entry_bytes as u32));
    }
    let consumer = header.load_consumer(Ordering::Relaxed);
    if RingLayout::distance(producer, consumer) == 0 {
        return Ok(None);
    }
    if layout
        .copy_entry_out(region, consumer, producer, dst)
        .is_none()
    {
        // Empty after all, or lapped: either way nothing was copied out and
        // nothing is retired.
        return Err(ARGUMENT_INVALID_FIELD.with_detail(PRODUCER_OFFSET));
    }

    // Retire first, then report: the bytes are already out, and whether or
    // not they are a well-formed entry this slot is finished with.
    header.store_consumer(consumer.wrapping_add(1), Ordering::Release);
    validate_entry(&dst[..entry_bytes], opcode_at)?;
    Ok(Some(entry_bytes))
}

/// Consumer side, before sleeping: arm the wake-up request, then look again.
///
/// The arm is `store flags`, followed by a `SeqCst` fence, followed here by
/// the `Acquire` load of the producer cursor — one half of the Dekker
/// store→fence→load pair whose other half is the producer's publish→fence→
/// flag test. Either this re-check sees the publish, or the producer's next
/// flag test sees the arm and rings: never both asleep (§3.4 rule three; the
/// lost-wake-up guard).
///
/// Returns how many entries are waiting, capped at the capacity. The caller
/// sleeps only on `0`; on anything else it keeps retiring and may
/// [`disarm`].
pub fn arm_and_recheck(header: &RingHeader, id: &RingIdentity) -> Result<u64, SolError> {
    let layout = validate_now(header, id)?;
    header.arm_need_wakeup();
    let distance = RingLayout::distance(
        header.load_producer(Ordering::Acquire),
        header.load_consumer(Ordering::Relaxed),
    );
    Ok(distance.min(layout.capacity()))
}

/// Consumer side: withdraw a wake-up request it no longer needs — it armed,
/// then found work. Returns whether the request was still armed.
///
/// Racing the producer's flag test is safe in both directions: if the
/// producer already took the flag it rings a doorbell nobody sleeps on — a
/// spurious wake, harmless; if this clear lands first the producer sees no
/// request and stays silent — correct, since this thread is not sleeping.
pub fn disarm(header: &RingHeader) -> bool {
    header.flags.fetch_and(!NEED_WAKEUP, Ordering::Release) & NEED_WAKEUP != 0
}

/// How a doorbell is rung. [`publish`] decides *when*; the sink decides *how*.
///
/// The three implementations of §3.4 — polling, an inter-processor interrupt,
/// user-level interrupts — each provide this and nothing else of the ring.
pub trait Doorbell {
    /// Wake the peer of `ring`.
    fn ring(&mut self, ring: ObjRef);
}

/// A doorbell that does nothing: the polling implementation, and the one
/// every host test uses.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoDoorbell;

impl Doorbell for NoDoorbell {
    fn ring(&mut self, _ring: ObjRef) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use sol_abi::DOMAIN_ARGUMENT;
    use std::boxed::Box;
    use std::sync::Arc;
    use std::vec::Vec;

    /// The epoch both sides agreed on at adoption.
    const EPOCH: u32 = 7;
    /// Four entries of 32 bytes: small enough to spell out every slot.
    const CAPACITY: u64 = 4;
    const ENTRY_BYTES: usize = 32;
    const REGION_BYTES: u32 = (CAPACITY as usize * ENTRY_BYTES) as u32;
    const AT: usize = CONTROL_OPCODE_OFFSET;

    /// A fresh ring and its entry region, as the owner would map them.
    fn ring(epoch: u32) -> (RingHeader, Vec<AtomicU8>) {
        let layout = RingLayout::from_pows(2, 5).expect("in range");
        let bytes = layout.capacity() * layout.entry_bytes();
        (
            RingHeader::new(2, 5, epoch),
            (0..bytes).map(|_| AtomicU8::new(0)).collect(),
        )
    }

    /// A fresh ring, adopted: header, region, and the kernel's record of it.
    fn adopted() -> (RingHeader, Vec<AtomicU8>, RingIdentity) {
        let (header, region) = ring(EPOCH);
        let id = adopt(&header).expect("a sound header");
        (header, region, id)
    }

    /// A well-formed `SUBMIT` entry whose second byte is `tag`.
    fn submit(tag: u8) -> Vec<u8> {
        let mut entry = [0u8; ENTRY_BYTES];
        entry[AT] = opcode::SUBMIT;
        entry[1] = tag;
        entry.to_vec()
    }

    /// The `tag` byte of the entry at `slot`, read straight from the region.
    fn tag_at(region: &[AtomicU8], slot: u64) -> u8 {
        region[slot as usize * ENTRY_BYTES + 1].load(Ordering::Relaxed)
    }

    /// Retire one entry through a fixed-size destination.
    fn retire_one(
        header: &RingHeader,
        region: &[AtomicU8],
        id: &RingIdentity,
    ) -> Result<Option<[u8; ENTRY_BYTES]>, SolError> {
        let mut dst = [0u8; ENTRY_BYTES];
        let retired = retire(header, region, id, AT, &mut dst)?;
        Ok(retired.map(|_| dst))
    }

    #[test]
    fn adoption_records_the_geometry_and_epoch_of_a_sound_header() {
        let (header, _, id) = adopted();
        assert_eq!(id.layout().capacity(), CAPACITY);
        assert_eq!(id.layout().entry_bytes(), ENTRY_BYTES as u64);
        assert_eq!(id.epoch(), EPOCH);
        assert_eq!(
            adopt(&header),
            Ok(id),
            "a sound header is the same ring every time"
        );
        // The record is trusted: the page is checked against it, and passes.
        assert_eq!(validate_now(&header, &id), Ok(id.layout()));
    }

    #[test]
    fn adoption_names_the_first_offending_field_of_an_untrusted_header() {
        let (header, _) = ring(EPOCH);
        header.magic.store(0, Ordering::Relaxed);
        assert_eq!(
            adopt(&header),
            Err(ARGUMENT_INVALID_FIELD.with_detail(MAGIC_OFFSET))
        );

        let (header, _) = ring(EPOCH);
        header.capacity_pow2.store(0, Ordering::Relaxed);
        assert_eq!(
            adopt(&header),
            Err(ARGUMENT_INVALID_FIELD.with_detail(CAPACITY_OFFSET))
        );
        header
            .capacity_pow2
            .store(MAX_CAPACITY_POW2 + 1, Ordering::Relaxed);
        assert_eq!(
            adopt(&header),
            Err(ARGUMENT_INVALID_FIELD.with_detail(CAPACITY_OFFSET))
        );

        let (header, _) = ring(EPOCH);
        header.entry_bytes_pow2.store(0, Ordering::Relaxed);
        assert_eq!(
            adopt(&header),
            Err(ARGUMENT_INVALID_FIELD.with_detail(ENTRY_BYTES_OFFSET))
        );
        header
            .entry_bytes_pow2
            .store(MAX_ENTRY_BYTES_POW2 + 1, Ordering::Relaxed);
        assert_eq!(
            adopt(&header),
            Err(ARGUMENT_INVALID_FIELD.with_detail(ENTRY_BYTES_OFFSET))
        );

        // A consumer more than one capacity behind: a corrupt or hostile pair.
        let (header, _) = ring(EPOCH);
        header.store_consumer(CAPACITY + 1, Ordering::Relaxed);
        assert_eq!(
            adopt(&header),
            Err(ARGUMENT_INVALID_FIELD.with_detail(CONSUMER_OFFSET))
        );
    }

    #[test]
    fn a_restarted_peer_is_reported_with_its_new_epoch_by_equality_not_order() {
        let (header, region, id) = adopted();
        // The occupant on the other side restarts and re-stamps the ring.
        assert_eq!(header.bump_epoch(), EPOCH + 1);
        assert_eq!(
            publish(&header, &region, &id, AT, &submit(1)),
            Err(PEER_RESTARTED.with_detail(EPOCH + 1))
        );
        assert_eq!(
            retire_one(&header, &region, &id),
            Err(PEER_RESTARTED.with_detail(EPOCH + 1))
        );
        assert_eq!(
            arm_and_recheck(&header, &id),
            Err(PEER_RESTARTED.with_detail(EPOCH + 1))
        );
        assert_eq!(
            header.load_flags(Ordering::Relaxed) & NEED_WAKEUP,
            0,
            "a refused arm_and_recheck arms nothing"
        );

        // The new occupant's ring is a sound ring of its own; adopting it
        // again yields an identity that works.
        let fresh = adopt(&header).expect("sound again");
        assert_eq!(fresh.epoch(), EPOCH + 1);
        assert_eq!(publish(&header, &region, &fresh, AT, &submit(1)), Ok(false));

        // Across the u32 wrap an ordering comparison would call every stale
        // token fresh; equality stays exact.
        let (header, region) = ring(u32::MAX);
        let id = adopt(&header).expect("sound");
        assert_eq!(id.epoch(), u32::MAX);
        assert_eq!(header.bump_epoch(), 0);
        assert_eq!(
            publish(&header, &region, &id, AT, &submit(1)),
            Err(PEER_RESTARTED.with_detail(0)),
            "the pre-restart identity is stale after the wrap"
        );
        let fresh = adopt(&header).expect("sound again");
        assert_eq!(publish(&header, &region, &fresh, AT, &submit(1)), Ok(false));
    }

    #[test]
    fn a_header_rewritten_after_adoption_is_refused_by_the_next_operation() {
        // This is the `mutate-believed-header` pin. Nothing may trust the
        // page's geometry or epoch over the kernel's record once the peer
        // has touched the page — not even when the new values are valid.
        let (header, region, id) = adopted();

        // The geometry, rewritten to another *valid* ring shape.
        header.capacity_pow2.store(1, Ordering::Relaxed);
        assert_eq!(
            publish(&header, &region, &id, AT, &submit(1)),
            Err(ARGUMENT_INVALID_FIELD.with_detail(CAPACITY_OFFSET))
        );
        header.capacity_pow2.store(6, Ordering::Relaxed);
        assert_eq!(
            validate_now(&header, &id),
            Err(ARGUMENT_INVALID_FIELD.with_detail(CAPACITY_OFFSET))
        );
        // And to an invalid one, and out of shift range.
        header.capacity_pow2.store(0, Ordering::Relaxed);
        assert_eq!(
            validate_now(&header, &id),
            Err(ARGUMENT_INVALID_FIELD.with_detail(CAPACITY_OFFSET))
        );
        header.capacity_pow2.store(200, Ordering::Relaxed);
        assert_eq!(
            validate_now(&header, &id),
            Err(ARGUMENT_INVALID_FIELD.with_detail(CAPACITY_OFFSET))
        );
        header.capacity_pow2.store(2, Ordering::Relaxed);

        header.entry_bytes_pow2.store(6, Ordering::Relaxed);
        assert_eq!(
            retire_one(&header, &region, &id),
            Err(ARGUMENT_INVALID_FIELD.with_detail(ENTRY_BYTES_OFFSET))
        );
        header.entry_bytes_pow2.store(u32::MAX, Ordering::Relaxed);
        assert_eq!(
            validate_now(&header, &id),
            Err(ARGUMENT_INVALID_FIELD.with_detail(ENTRY_BYTES_OFFSET))
        );
        header.entry_bytes_pow2.store(5, Ordering::Relaxed);

        // The magic, and the cursors.
        header.magic.store(0, Ordering::Relaxed);
        assert_eq!(
            publish(&header, &region, &id, AT, &submit(1)),
            Err(ARGUMENT_INVALID_FIELD.with_detail(MAGIC_OFFSET))
        );
        header.magic.store(RING_MAGIC, Ordering::Relaxed);
        header.store_consumer(CAPACITY + 1, Ordering::Relaxed);
        assert_eq!(
            arm_and_recheck(&header, &id),
            Err(ARGUMENT_INVALID_FIELD.with_detail(CONSUMER_OFFSET))
        );
        header.store_consumer(0, Ordering::Relaxed);

        // Every refusal above left the ring exactly as it was…
        assert_eq!(
            header.load_producer(Ordering::Relaxed),
            0,
            "nothing was written"
        );
        assert!(
            region.iter().all(|b| b.load(Ordering::Relaxed) == 0),
            "and not a byte of it"
        );
        assert_eq!(
            header.load_flags(Ordering::Relaxed) & NEED_WAKEUP,
            0,
            "and no wake-up was armed"
        );
        // …so the restored header is still the adopted ring.
        assert_eq!(publish(&header, &region, &id, AT, &submit(1)), Ok(false));
    }

    #[test]
    fn publish_fills_the_ring_in_slot_order_and_then_refuses() {
        let (header, region, id) = adopted();
        for tag in 1..=4u8 {
            assert_eq!(publish(&header, &region, &id, AT, &submit(tag)), Ok(false));
        }
        assert_eq!(header.load_producer(Ordering::Relaxed), 4);
        for slot in 0..CAPACITY {
            assert_eq!(
                tag_at(&region, slot),
                slot as u8 + 1,
                "entry `tag` landed in slot `slot`"
            );
        }

        // Every slot waits to be retired: the fifth publish is the client's
        // own bound, refused with the capacity, and it writes nothing.
        assert_eq!(
            publish(&header, &region, &id, AT, &submit(5)),
            Err(RESOURCE_RING_FULL.with_detail(CAPACITY as u32))
        );
        assert_eq!(header.load_producer(Ordering::Relaxed), 4);
    }

    #[test]
    fn a_wrong_size_or_unknown_opcode_is_refused_before_any_byte_is_written() {
        let (header, region, id) = adopted();

        let err = publish(&header, &region, &id, AT, &[0u8; ENTRY_BYTES - 1]).expect_err("short");
        assert_eq!(err, ARGUMENT_INVALID_FIELD.with_detail(ENTRY_BYTES as u32));
        let err = publish(&header, &region, &id, AT, &[0u8; ENTRY_BYTES + 1]).expect_err("long");
        assert_eq!(err, ARGUMENT_INVALID_FIELD.with_detail(ENTRY_BYTES as u32));

        for bad in [0u8, 5, 255] {
            let mut entry = submit(9);
            entry[AT] = bad;
            let err = publish(&header, &region, &id, AT, &entry).expect_err("unknown opcode");
            assert_eq!(err.domain, DOMAIN_ARGUMENT);
            assert_eq!(err, ARGUMENT_UNKNOWN_OPCODE.with_detail(u32::from(bad)));
        }
        assert_eq!(
            header.load_producer(Ordering::Relaxed),
            0,
            "no refused publish advanced the cursor"
        );
        assert!(
            region.iter().all(|b| b.load(Ordering::Relaxed) == 0),
            "and none wrote a byte"
        );

        // Every opcode of the closed set is accepted.
        for known in [
            opcode::SUBMIT,
            opcode::COMPLETE,
            opcode::REGISTER,
            opcode::NOTIFY,
        ] {
            let mut entry = submit(0);
            entry[AT] = known;
            let (header, region) = ring(EPOCH);
            let id = adopt(&header).expect("sound");
            publish(&header, &region, &id, AT, &entry).expect("a closed-set opcode");
        }
    }

    #[test]
    fn a_mapping_shorter_than_the_entry_region_is_refused_before_any_offset_is_used() {
        let (header, region, id) = adopted();
        let short = &region[..region.len() - 1];
        assert_eq!(
            publish(&header, short, &id, AT, &submit(1)),
            Err(ARGUMENT_INVALID_FIELD.with_detail(REGION_BYTES))
        );
        assert_eq!(
            retire_one(&header, short, &id),
            Err(ARGUMENT_INVALID_FIELD.with_detail(REGION_BYTES))
        );
        assert_eq!(header.load_producer(Ordering::Relaxed), 0);
        assert_eq!(tag_at(&region, 0), 0);
    }

    #[test]
    fn retire_copies_entries_out_in_order_and_reports_an_empty_ring() {
        let (header, region, id) = adopted();

        // Empty, peer alive: the caller may block.
        assert_eq!(retire_one(&header, &region, &id), Ok(None));

        for tag in 1..=2u8 {
            publish(&header, &region, &id, AT, &submit(tag)).expect("room");
        }
        for tag in 1..=2u8 {
            let entry = retire_one(&header, &region, &id)
                .expect("sound")
                .expect("queued");
            assert_eq!(
                entry[AT],
                opcode::SUBMIT,
                "the entry is in the caller's buffer"
            );
            assert_eq!(entry[1], tag, "oldest first");
        }
        assert_eq!(header.load_consumer(Ordering::Relaxed), 2);
        assert_eq!(retire_one(&header, &region, &id), Ok(None));

        // A destination that cannot hold one entry is refused, not truncated.
        publish(&header, &region, &id, AT, &submit(3)).expect("room");
        let mut tiny = [0u8; ENTRY_BYTES - 1];
        assert_eq!(
            retire(&header, &region, &id, AT, &mut tiny),
            Err(ARGUMENT_INVALID_FIELD.with_detail(ENTRY_BYTES as u32))
        );
        assert_eq!(
            header.load_consumer(Ordering::Relaxed),
            2,
            "nothing was retired"
        );
    }

    #[test]
    fn a_slot_freed_by_retire_is_reused_without_the_cursors_ever_moving_backwards() {
        let (header, region, id) = adopted();
        for tag in 1..=4u8 {
            publish(&header, &region, &id, AT, &submit(tag)).expect("room");
        }
        retire_one(&header, &region, &id)
            .expect("sound")
            .expect("one entry");
        // Slot 0 again — but the producer cursor is 4, and wraps by masking.
        publish(&header, &region, &id, AT, &submit(5)).expect("the freed slot");
        assert_eq!(tag_at(&region, 0), 5);
        assert_eq!(header.load_producer(Ordering::Relaxed), 5);
        for tag in 2..=5u8 {
            let entry = retire_one(&header, &region, &id)
                .expect("sound")
                .expect("queued");
            assert_eq!(entry[1], tag, "the wrapped ring still reads oldest first");
        }
    }

    #[test]
    fn a_bad_entry_from_the_peer_is_retired_and_reported_so_it_cannot_wedge_the_queue() {
        let (header, region, id) = adopted();
        // The peer writes a malformed entry straight into the region, as a
        // hostile or buggy producer would, and publishes it.
        for (i, byte) in submit(0).into_iter().enumerate() {
            let garbage = if i == AT { 0xEE } else { byte };
            region[i].store(garbage, Ordering::Relaxed);
        }
        header.store_producer(1, Ordering::Release);
        publish(&header, &region, &id, AT, &submit(2)).expect("a good one behind it");

        let mut dst = [0u8; ENTRY_BYTES];
        assert_eq!(
            retire(&header, &region, &id, AT, &mut dst),
            Err(ARGUMENT_UNKNOWN_OPCODE.with_detail(0xEE))
        );
        assert_eq!(
            header.load_consumer(Ordering::Relaxed),
            1,
            "the bad entry was retired"
        );

        // The entry behind it is delivered normally.
        assert_eq!(
            retire_one(&header, &region, &id)
                .expect("sound")
                .map(|e| e[1]),
            Some(2)
        );
    }

    #[test]
    fn a_lapped_ring_is_refused_instead_of_read() {
        // Seen by the validation: the cursors are already incoherent, and
        // the lap is named at the cursor it is measured from.
        let (header, region, id) = adopted();
        publish(&header, &region, &id, AT, &submit(1)).expect("room");
        header.store_producer(CAPACITY + 2, Ordering::Release);
        assert_eq!(
            retire_one(&header, &region, &id),
            Err(ARGUMENT_INVALID_FIELD.with_detail(CONSUMER_OFFSET))
        );
        assert_eq!(
            header.load_consumer(Ordering::Relaxed),
            0,
            "nothing was retired"
        );

        // Seen between the look and the copy — the producer cursor observed
        // after the header validated, already a lap ahead.
        let (header, region, id) = adopted();
        publish(&header, &region, &id, AT, &submit(1)).expect("room");
        let mut dst = [0u8; ENTRY_BYTES];
        assert_eq!(
            retire_seen(&header, &region, id.layout(), CAPACITY + 2, AT, &mut dst),
            Err(ARGUMENT_INVALID_FIELD.with_detail(PRODUCER_OFFSET))
        );
        assert_eq!(
            header.load_consumer(Ordering::Relaxed),
            0,
            "nothing was retired"
        );

        // With a coherent cursor the same call retires normally.
        assert_eq!(
            retire_seen(&header, &region, id.layout(), 1, AT, &mut dst),
            Ok(Some(ENTRY_BYTES))
        );
        assert_eq!(dst[1], 1);
    }

    #[test]
    fn the_doorbell_is_owed_only_when_the_consumer_armed_it() {
        let (header, region, id) = adopted();

        // A consumer that never arms gets no doorbell at all, however much
        // is published: under load the doorbell count goes to zero.
        for tag in 1..=3u8 {
            assert_eq!(publish(&header, &region, &id, AT, &submit(tag)), Ok(false));
        }
        assert!(!disarm(&header), "nothing was armed");

        // One arm buys exactly one doorbell…
        assert_eq!(arm_and_recheck(&header, &id), Ok(3));
        assert!(
            disarm(&header),
            "work was found, so the request is withdrawn"
        );
        assert!(!disarm(&header), "…once");
        assert_eq!(arm_and_recheck(&header, &id), Ok(3));
        assert_eq!(
            publish(&header, &region, &id, AT, &submit(4)),
            Ok(true),
            "the arm is rung"
        );
        // (The ring is now full; retire one to show the next publish stays
        // silent — nobody is armed any more.)
        assert_eq!(
            publish(&header, &region, &id, AT, &submit(5)),
            Err(RESOURCE_RING_FULL.with_detail(CAPACITY as u32))
        );
        retire_one(&header, &region, &id)
            .expect("sound")
            .expect("one entry");
        assert_eq!(publish(&header, &region, &id, AT, &submit(5)), Ok(false));
    }

    #[test]
    fn arm_then_recheck_reports_work_that_arrived_before_sleeping() {
        let (header, region, id) = adopted();
        // Empty: the consumer may sleep after arming.
        assert_eq!(arm_and_recheck(&header, &id), Ok(0));
        assert_eq!(
            header.load_flags(Ordering::Relaxed) & NEED_WAKEUP,
            NEED_WAKEUP
        );

        // A publish that lands after the arm owes a doorbell to whoever is
        // armed — the first one rings, the one behind it finds the flag
        // already taken — and the work is visible to the next re-check.
        assert_eq!(publish(&header, &region, &id, AT, &submit(1)), Ok(true));
        assert_eq!(publish(&header, &region, &id, AT, &submit(2)), Ok(false));
        assert_eq!(
            arm_and_recheck(&header, &id),
            Ok(2),
            "re-armed, and the work is visible"
        );
        // Retiring everything leaves nothing to report.
        while retire_one(&header, &region, &id).expect("sound").is_some() {}
        assert_eq!(arm_and_recheck(&header, &id), Ok(0));
    }

    /// The shared page, as two threads see one ring.
    struct Shared {
        header: RingHeader,
        region: Box<[AtomicU8]>,
    }

    #[test]
    fn a_producer_thread_and_a_consumer_thread_pass_every_entry_once_in_order() {
        const TOTAL: u64 = 2000;
        let (header, region) = ring(EPOCH);
        let id = adopt(&header).expect("sound");
        let shared = Arc::new(Shared {
            header,
            region: region.into_boxed_slice(),
        });

        let producer = Arc::clone(&shared);
        let filling = std::thread::spawn(move || {
            let mut entry = submit(0);
            for i in 0..TOTAL {
                entry[8..16].copy_from_slice(&i.to_le_bytes());
                // A full ring is the consumer being behind, not an error:
                // spin until a slot frees. No doorbell is ever armed here.
                while let Err(err) = publish(&producer.header, &producer.region, &id, AT, &entry) {
                    assert_eq!(
                        err,
                        RESOURCE_RING_FULL.with_detail(CAPACITY as u32),
                        "{err:?}"
                    );
                    std::hint::spin_loop();
                }
            }
        });

        let consumer = Arc::clone(&shared);
        let draining = std::thread::spawn(move || {
            let mut dst = [0u8; ENTRY_BYTES];
            let mut seen = 0u64;
            while seen < TOTAL {
                match retire(&consumer.header, &consumer.region, &id, AT, &mut dst) {
                    Ok(Some(_)) => {
                        assert_eq!(dst[AT], opcode::SUBMIT);
                        let mut id_bytes = [0u8; 8];
                        id_bytes.copy_from_slice(&dst[8..16]);
                        assert_eq!(
                            u64::from_le_bytes(id_bytes),
                            seen,
                            "every entry once, in order"
                        );
                        seen += 1;
                    }
                    // Empty: the producer has not caught up yet.
                    Ok(None) => std::hint::spin_loop(),
                    Err(err) => panic!("sound ring, yet refused: {err:?}"),
                }
            }
        });

        filling.join().expect("producer thread");
        draining.join().expect("consumer thread");
        assert_eq!(shared.header.load_producer(Ordering::Relaxed), TOTAL);
        assert_eq!(shared.header.load_consumer(Ordering::Relaxed), TOTAL);
    }

    #[test]
    fn the_doorbell_sink_receives_only_the_decisions_it_is_given() {
        // A sink that counts; the policy returns the decision, the sink is
        // the kernel's choice of how to deliver it.
        #[derive(Default)]
        struct Counting(u32);
        impl Doorbell for Counting {
            fn ring(&mut self, _ring: ObjRef) {
                self.0 += 1;
            }
        }
        let mut doorbell = Counting::default();
        let (header, region, id) = adopted();
        if publish(&header, &region, &id, AT, &submit(1)).expect("room") {
            doorbell.ring(0xABCD);
        }
        assert_eq!(doorbell.0, 0, "nobody armed: the policy said no doorbell");
        arm_and_recheck(&header, &id).expect("sound");
        retire_one(&header, &region, &id).expect("one entry");
        if publish(&header, &region, &id, AT, &submit(2)).expect("room") {
            doorbell.ring(0xABCD);
        }
        assert_eq!(doorbell.0, 1);
        // The polling sink accepts the same decision and does nothing.
        NoDoorbell.ring(0xABCD);
    }
}
