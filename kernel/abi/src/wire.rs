// SPDX-License-Identifier: Apache-2.0 OR MIT
//! The SPSC ring header and its pure access discipline (ADR-004, §3.4).
//!
//! ARCHITECTURE DECISION (m1-1 carve-out): the crate otherwise contains no
//! behaviour, but the ring *wire* — header layout, cursor encoding, epoch and
//! doorbell flag semantics, and the per-access ordering discipline — is shared
//! contract between the kernel and every component. Binding one definition
//! here is what stops two implementations of the same protocol from drifting.
//! What deliberately stays out of this crate is ring *policy*: drain loops,
//! doorbell wake integration, emergency panic lane — that is sol-core (WP 1.3).
//!
//! The discipline encodes the §3.4 rules that are pure: no lock in shared
//! memory (cursors live on their own cache lines), publish with Release and
//! observe with Acquire, a `SeqCst` fence before testing the wake-up flag,
//! copy the entry out then validate, indices never pointers, an epoch in the
//! header, ring the doorbell only when `NEED_WAKEUP` is set. Every ordering
//! is an explicit argument — a caller must name its ordering at each access.

// `loom` swaps its intercepting atomics in under the litmus feature so the
// litmus models below explore the *real* header accessors, not a
// re-implemented copy (roadmap 1.7; the m1-1 carve-out keeps one definition
// of the protocol). Loom's atomic types keep the core layout guarantees the
// const asserts below pin.
#[cfg(not(all(test, feature = "loom")))]
use core::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering, fence};
#[cfg(all(test, feature = "loom"))]
use loom::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering, fence};

/// Ring header magic (`"SOLR"`), immutable after ring construction.
pub const RING_MAGIC: u32 = 0x534F_4C52;

/// Doorbell flag: the consumer armed a wake-up request.
///
/// Only this bit is defined; the rest of `flags` is reserved for the kernel.
pub const NEED_WAKEUP: u32 = 1;

/// Smallest legal `capacity_pow2` (2 entries).
pub const MIN_CAPACITY_POW2: u32 = 1;
/// Largest legal `capacity_pow2` (2³² entries — the cursor math stays exact).
pub const MAX_CAPACITY_POW2: u32 = 32;
/// Smallest legal `entry_bytes_pow2` (32-byte records — one [`crate::diag::DiagRecord`]).
pub const MIN_ENTRY_BYTES_POW2: u32 = 5;
/// Largest legal `entry_bytes_pow2` (64 KiB).
pub const MAX_ENTRY_BYTES_POW2: u32 = 16;

/// One ring cursor on its own cache line (§3.4: "cursors on their own cache
/// lines" — a peer that dies holding a mutex must not be possible, and false
/// sharing between producer and consumer must not re-order through a line).
///
/// The count is the raw entry index, monotonically increasing over `u64`;
/// masking happens at use time ([`RingLayout::slot_of`]), never in storage —
/// a stored masked index cannot distinguish laps.
#[repr(C, align(64))]
pub struct Cursor {
    /// The raw entry index, monotonically increasing over `u64`.
    count: AtomicU64,
    /// Zero padding out to the full cache line, declared so every wire byte
    /// is defined — a stack-constructed cursor copied into shared memory can
    /// never leak uninitialised interior bytes (cf. the explicit padding of
    /// `error.rs` and `diag.rs`).
    _pad: [u8; 56],
}

// Full-coverage proof: count at 0..8, padding 8..64, nothing implicit left.
// Skipped in the loom litmus build: loom's intercepting atomics do not preserve
// the exact core layout — every other configuration (host, kernel, CI) pins it.
#[cfg(not(all(test, feature = "loom")))]
const _: () = assert!(core::mem::size_of::<Cursor>() == 64);
#[cfg(not(all(test, feature = "loom")))]
const _: () = assert!(core::mem::align_of::<Cursor>() == 64);
#[cfg(not(all(test, feature = "loom")))]
const _: () = assert!(core::mem::offset_of!(Cursor, _pad) == 8);

impl Cursor {
    /// A zeroed cursor (ring construction). Non-`const` under the loom litmus
    /// feature only: loom's intercepting `AtomicU64::new` is not callable in
    /// `const fn`, and nothing in the ABI constructs a cursor in `const`
    /// context (ring construction happens once, at mapping time).
    #[cfg(all(test, feature = "loom"))]
    #[must_use]
    pub fn new() -> Self {
        Self {
            count: AtomicU64::new(0),
            _pad: [0; 56],
        }
    }

    /// A zeroed cursor (ring construction).
    #[cfg(not(all(test, feature = "loom")))]
    #[must_use]
    pub const fn new() -> Self {
        Self {
            count: AtomicU64::new(0),
            _pad: [0; 56],
        }
    }

    /// Observe the cursor. The consumer reads the producer cursor with
    /// `Acquire` (pairs with the producer's `Release` publish); the producer
    /// reads the consumer cursor with `Acquire` symmetrically.
    #[must_use]
    pub fn load(&self, ordering: Ordering) -> u64 {
        self.count.load(ordering)
    }

    /// Move the cursor. The producer publishes with `Release` so entry bytes
    /// land before the index that advertises them; the consumer retires with
    /// `Release` so freed slots are visible before the count that frees them.
    pub fn store(&self, value: u64, ordering: Ordering) {
        self.count.store(value, ordering);
    }
}

impl Default for Cursor {
    fn default() -> Self {
        Self::new()
    }
}

/// The ring header: geometry, the epoch, the doorbell flags, and two
/// cache-line-isolated cursors.
///
/// Every shared field is an atomic — including the geometry. The values are
/// immutable after ring construction, but the page they live on is peer-
/// writable shared memory (§3.4: shared memory is untrusted input), so a
/// plain field read concurrent with a hostile peer's write would not merely
/// yield a wrong value: it would be a data race, i.e. undefined. [`Cursor`]
/// fields are the only things producers and consumers move.
#[repr(C, align(64))]
pub struct RingHeader {
    /// [`RING_MAGIC`]; validation fails closed on anything else.
    pub magic: AtomicU32,
    /// log2(capacity); immutable after ring construction.
    pub capacity_pow2: AtomicU32,
    /// log2(entry bytes); immutable after ring construction.
    pub entry_bytes_pow2: AtomicU32,
    /// Ring generation: the owner bumps it when a peer restarts, and every
    /// token stamped with the old epoch is then stale (§3.4).
    pub epoch: AtomicU32,
    /// Doorbell flags; [`NEED_WAKEUP`] is the only ABI-defined bit.
    pub flags: AtomicU32,
    /// Zero padding up to the producer cursor's cache line, declared so every
    /// wire byte is defined — the 192-byte header is constructed on private
    /// storage before it is ever mapped, and uninitialised compiler padding
    /// copied there would leak stack bytes to the peer.
    _pad0: [u8; 44],
    /// Producer cursor, cache line 1.
    pub producer: Cursor,
    /// Consumer cursor, cache line 2.
    pub consumer: Cursor,
}

// Full-coverage proof: every byte of the 192-byte header is named —
// 0..4 magic, 4..8 capacity, 8..12 entry size, 12..16 epoch, 16..20 flags,
// 20..64 `_pad0`, 64..128 producer, 128..192 consumer. Skipped in the loom
// litmus build (loom atomics differ in layout; the real layout is pinned in
// every other configuration).
#[cfg(not(all(test, feature = "loom")))]
const _: () = assert!(core::mem::size_of::<RingHeader>() == 192);
#[cfg(not(all(test, feature = "loom")))]
const _: () = assert!(core::mem::align_of::<RingHeader>() == 64);
#[cfg(not(all(test, feature = "loom")))]
const _: () = assert!(core::mem::offset_of!(RingHeader, epoch) == 12);
#[cfg(not(all(test, feature = "loom")))]
const _: () = assert!(core::mem::offset_of!(RingHeader, flags) == 16);
#[cfg(not(all(test, feature = "loom")))]
const _: () = assert!(core::mem::offset_of!(RingHeader, _pad0) == 20);
#[cfg(not(all(test, feature = "loom")))]
const _: () = assert!(core::mem::offset_of!(RingHeader, producer) == 64);
#[cfg(not(all(test, feature = "loom")))]
const _: () = assert!(core::mem::offset_of!(RingHeader, consumer) == 128);

impl RingHeader {
    /// Construct a header for a fresh ring; panics on geometry outside the
    /// closed ranges so a malformed ring cannot be constructed at all. Non-
    /// `const` under the loom litmus feature only: loom's intercepting
    /// atomic constructors are not callable in `const fn`, and the ABI never
    /// constructs a header in `const` context (it is built on private storage
    /// once, at mapping time).
    ///
    /// # Panics
    ///
    /// Panics if `capacity_pow2` or `entry_bytes_pow2` is outside
    /// [`MIN_CAPACITY_POW2`]..=[`MAX_CAPACITY_POW2`] /
    /// [`MIN_ENTRY_BYTES_POW2`]..=[`MAX_ENTRY_BYTES_POW2`].
    #[cfg(all(test, feature = "loom"))]
    #[must_use]
    pub fn new(capacity_pow2: u32, entry_bytes_pow2: u32, epoch: u32) -> Self {
        Self::check_geometry(capacity_pow2, entry_bytes_pow2);
        Self {
            magic: AtomicU32::new(RING_MAGIC),
            capacity_pow2: AtomicU32::new(capacity_pow2),
            entry_bytes_pow2: AtomicU32::new(entry_bytes_pow2),
            epoch: AtomicU32::new(epoch),
            flags: AtomicU32::new(0),
            _pad0: [0; 44],
            producer: Cursor::new(),
            consumer: Cursor::new(),
        }
    }

    /// Construct a header for a fresh ring; panics on geometry outside the
    /// closed ranges so a malformed ring cannot be constructed at all.
    ///
    /// # Panics
    ///
    /// Panics if `capacity_pow2` or `entry_bytes_pow2` is outside
    /// [`MIN_CAPACITY_POW2`]..=[`MAX_CAPACITY_POW2`] /
    /// [`MIN_ENTRY_BYTES_POW2`]..=[`MAX_ENTRY_BYTES_POW2`].
    #[cfg(not(all(test, feature = "loom")))]
    #[must_use]
    pub const fn new(capacity_pow2: u32, entry_bytes_pow2: u32, epoch: u32) -> Self {
        Self::check_geometry(capacity_pow2, entry_bytes_pow2);
        Self {
            magic: AtomicU32::new(RING_MAGIC),
            capacity_pow2: AtomicU32::new(capacity_pow2),
            entry_bytes_pow2: AtomicU32::new(entry_bytes_pow2),
            epoch: AtomicU32::new(epoch),
            flags: AtomicU32::new(0),
            _pad0: [0; 44],
            producer: Cursor::new(),
            consumer: Cursor::new(),
        }
    }

    /// The closed geometry ranges, checked once at construction.
    const fn check_geometry(capacity_pow2: u32, entry_bytes_pow2: u32) {
        if capacity_pow2 < MIN_CAPACITY_POW2 || capacity_pow2 > MAX_CAPACITY_POW2 {
            panic!("RingHeader::new: capacity_pow2 out of range");
        }
        if entry_bytes_pow2 < MIN_ENTRY_BYTES_POW2 || entry_bytes_pow2 > MAX_ENTRY_BYTES_POW2 {
            panic!("RingHeader::new: entry_bytes_pow2 out of range");
        }
    }

    /// Validate a header found in shared memory and decode its geometry.
    ///
    /// Shared memory is untrusted input (§3.4): the magic, both powers of two,
    /// and cursor coherence (consumer never laps the producer; distance at most
    /// one capacity) are all checked before any entry byte is trusted. Cursor
    /// loads are `Relaxed` — this is a single coherence observation, not a
    /// synchronization point; the ordering discipline lives in the accessors.
    /// The geometry fields load `Relaxed` too: they are immutable after ring
    /// construction, so ordering between them is meaningless — the atomics
    /// exist so a concurrent hostile write cannot be a data race, and any
    /// torn-looking value simply fails the closed validation below.
    #[must_use]
    pub fn validate(&self) -> Option<RingLayout> {
        if self.magic.load(Ordering::Relaxed) != RING_MAGIC {
            return None;
        }
        let layout = RingLayout::from_pows(
            self.capacity_pow2.load(Ordering::Relaxed),
            self.entry_bytes_pow2.load(Ordering::Relaxed),
        )?;
        let producer = self.producer.load(Ordering::Relaxed);
        let consumer = self.consumer.load(Ordering::Relaxed);
        if !layout.distance_ok(producer, consumer) {
            return None;
        }
        Some(layout)
    }

    // ---- cursor access (explicit ordering, §3.4 discipline) ----

    /// Load the producer cursor. The consumer calls this with `Acquire`.
    #[must_use]
    pub fn load_producer(&self, ordering: Ordering) -> u64 {
        self.producer.load(ordering)
    }

    /// Store the producer cursor. The producer publishes with `Release`.
    pub fn store_producer(&self, value: u64, ordering: Ordering) {
        self.producer.store(value, ordering);
    }

    /// Load the consumer cursor. The producer calls this with `Acquire`.
    #[must_use]
    pub fn load_consumer(&self, ordering: Ordering) -> u64 {
        self.consumer.load(ordering)
    }

    /// Store the consumer cursor. The consumer retires with `Release`.
    pub fn store_consumer(&self, value: u64, ordering: Ordering) {
        self.consumer.store(value, ordering);
    }

    // ---- epoch (restart generation) ----

    /// Read the ring generation; a peer compares its stamped token against
    /// this with [`epoch_valid`] before acting on any ring state.
    #[must_use]
    pub fn load_epoch(&self, ordering: Ordering) -> u32 {
        self.epoch.load(ordering)
    }

    /// Re-stamp the generation (ring owner re-init).
    pub fn store_epoch(&self, value: u32, ordering: Ordering) {
        self.epoch.store(value, ordering);
    }

    /// Advance to the next generation and return it; wraps through `u32`
    /// naturally (`fetch_add`), and staleness stays exact across the wrap
    /// because validity is equality, not ordering.
    pub fn bump_epoch(&self) -> u32 {
        self.epoch.fetch_add(1, Ordering::AcqRel).wrapping_add(1)
    }

    // ---- doorbell (NEED_WAKEUP suppression, §3.4) ----

    /// Consumer side: arm the wake-up request before parking. The `SeqCst`
    /// fence sits *after* the arm — the arm itself must be fenced against the
    /// caller's post-arm re-check, or the re-check can sink below the store
    /// and the wake-up is lost. Completed, the two sides exchange a Dekker
    /// store-load barrier: the consumer's
    /// `store flags -> fence(SeqCst) -> load producer(Acquire)` pairs
    /// symmetrically with the producer's
    /// `store producer(Release) -> fence(SeqCst) -> load flags`
    /// ([`RingHeader::request_doorbell`]), so under fence-fence coherence
    /// either the re-check sees the publish or the clear sees the arm — never
    /// both asleep. This is the §3.4 lost-wake-up guard; sleeping on it is
    /// sol-core policy (exhaustive `loom`/`herd7` litmus verification is
    /// roadmap 1.7 scope).
    pub fn arm_need_wakeup(&self) {
        self.flags.fetch_or(NEED_WAKEUP, Ordering::Relaxed);
        fence(Ordering::SeqCst);
    }

    /// Producer side: clear the wake-up request and report whether a doorbell
    /// must now be rung. `true` exactly when the flag was set — so under load,
    /// when the consumer never arms, the doorbell count goes to zero (§3.4),
    /// and a storm of publications rings at most once per arm.
    ///
    /// The `SeqCst` fence puts this clear between the consumer's arm and its
    /// post-arm re-check: either the producer sees the armed flag (and rings),
    /// or the consumer's re-check sees the producer's progress (and does not
    /// sleep). Store is `AcqRel` so the clear itself is a synchronization
    /// edge for the subsequent wake.
    pub fn request_doorbell(&self) -> bool {
        fence(Ordering::SeqCst);
        self.flags.fetch_and(!NEED_WAKEUP, Ordering::AcqRel) & NEED_WAKEUP != 0
    }

    /// Read the raw flag word (diagnostics only; decisions go through
    /// [`RingHeader::arm_need_wakeup`] / [`RingHeader::request_doorbell`]).
    #[must_use]
    pub fn load_flags(&self, ordering: Ordering) -> u32 {
        self.flags.load(ordering)
    }
}

/// `true` when a token stamped with `token_epoch` still names the current ring
/// generation `header_epoch`.
///
/// Equality, not ordering: after `u32` wrap a simple `>=` comparison would
/// declare every stale token fresh (or every fresh token stale). A restarted
/// peer's stale tokens are discarded exactly because they no longer match.
#[must_use]
pub const fn epoch_valid(header_epoch: u32, token_epoch: u32) -> bool {
    header_epoch == token_epoch
}

/// Decoded ring geometry, valid only as produced by
/// [`RingLayout::from_pows`] / [`RingHeader::validate`].
///
/// The fields are private by design: an instance is only a *valid* geometry
/// when a range-checked constructor made it, so unvalidated construction
/// cannot smuggle in numbers whose products overflow the offset math or the
/// mapping-length guard.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RingLayout {
    /// Number of entries (`1 << capacity_pow2`).
    capacity: u64,
    /// `capacity - 1`; the slot mask.
    mask: u64,
    /// Entry size in bytes (`1 << entry_bytes_pow2`).
    entry_bytes: u64,
}

impl RingLayout {
    /// Number of entries.
    #[must_use]
    pub const fn capacity(&self) -> u64 {
        self.capacity
    }

    /// The slot mask (`capacity - 1`).
    #[must_use]
    pub const fn mask(&self) -> u64 {
        self.mask
    }

    /// Entry size in bytes.
    #[must_use]
    pub const fn entry_bytes(&self) -> u64 {
        self.entry_bytes
    }

    /// Decode geometry from the header's powers of two; `None` outside the
    /// closed ranges so untrusted geometry can never produce a layout.
    #[must_use]
    pub const fn from_pows(capacity_pow2: u32, entry_bytes_pow2: u32) -> Option<Self> {
        if capacity_pow2 < MIN_CAPACITY_POW2 || capacity_pow2 > MAX_CAPACITY_POW2 {
            return None;
        }
        if entry_bytes_pow2 < MIN_ENTRY_BYTES_POW2 || entry_bytes_pow2 > MAX_ENTRY_BYTES_POW2 {
            return None;
        }
        let capacity = 1u64 << capacity_pow2;
        Some(Self {
            capacity,
            mask: capacity - 1,
            entry_bytes: 1u64 << entry_bytes_pow2,
        })
    }

    /// The slot a cursor names: `cursor & mask` — masking at use time keeps
    /// the stored index monotonic and lap-safe ([`Cursor`]).
    #[must_use]
    pub const fn slot_of(&self, cursor: u64) -> u64 {
        cursor & self.mask
    }

    /// Lap distance `producer - consumer`, exact across `u64` wrap: the
    /// subtraction wraps modulo 2⁶⁴, and because the distance never exceeds
    /// one capacity (≤ 2³²), the wrapped difference is still the true count.
    #[must_use]
    pub const fn distance(producer: u64, consumer: u64) -> u64 {
        producer.wrapping_sub(consumer)
    }

    /// `true` when `consumer` is at most one lap behind `producer` — the only
    /// coherent states a live SPSC pair can present. A distance above capacity
    /// means the shared memory is corrupt (§3.4: a dead peer must not corrupt
    /// the survivor's view).
    #[must_use]
    pub const fn distance_ok(&self, producer: u64, consumer: u64) -> bool {
        Self::distance(producer, consumer) <= self.capacity
    }

    /// The byte offset of the entry at `cursor` inside the ring's entry
    /// region; `None` on overflow or if it cannot be represented as a `usize`
    /// (only possible below 2⁶⁴ bytes of mapping, i.e. never on the Soliton
    /// targets — the checked math is belt-and-braces so the guarantee never
    /// depends on a `from_pows` bound holding).
    #[must_use]
    pub const fn byte_offset(&self, cursor: u64) -> Option<usize> {
        let offset = match self.slot_of(cursor).checked_mul(self.entry_bytes) {
            Some(offset) => offset,
            None => return None,
        };
        // `usize::try_from` is not const; compare against the max instead.
        if offset <= usize::MAX as u64 {
            Some(offset as usize)
        } else {
            None
        }
    }

    /// Copy one entry *out* of the ring's shared bytes into private storage
    /// (§3.4: "copy the entry out, then validate every field").
    ///
    /// `ring_bytes` is the entry region (at least `capacity * entry_bytes`
    /// long), `read_cursor` the consumer cursor, `producer` the producer
    /// cursor last observed with `Acquire`. Fails closed — `None` — on an
    /// empty or lapped ring, a short mapping, or a short destination. On
    /// success the entry bytes are in `dst` and the *caller* validates fields
    /// there: this module never hands out a pointer into shared memory, only
    /// copies (indices, never pointers).
    ///
    /// The region is `&[AtomicU8]`, never `&[u8]`: the bytes sit in peer-
    /// writable shared memory a hostile peer may mutate concurrently (§3.4,
    /// §3.6 — shared memory is untyped and never forms references), and a
    /// plain `&[u8]` read racing that write would be undefined, not merely
    /// stale. Each byte is read with its own `Relaxed` atomic load — the
    /// publish ordering is already carried by the caller's `Acquire` cursor
    /// load, so no per-byte ordering is needed; the atomic type is there for
    /// race-freedom alone. A peer that flips bytes mid-copy yields a coherent
    /// mix that the caller's post-copy field validation must reject.
    pub fn copy_entry_out(
        &self,
        ring_bytes: &[AtomicU8],
        read_cursor: u64,
        producer: u64,
        dst: &mut [u8],
    ) -> Option<()> {
        let map_bytes = u64::try_from(ring_bytes.len()).ok()?;
        let region = self.capacity().checked_mul(self.entry_bytes())?;
        if map_bytes < region {
            return None;
        }
        let distance = Self::distance(producer, read_cursor);
        if distance == 0 || distance > self.capacity() {
            // Empty (0) or the producer has lapped us (corrupt) — no read.
            return None;
        }
        let entry_bytes = usize::try_from(self.entry_bytes()).ok()?;
        let offset = self.byte_offset(read_cursor)?;
        let end = offset.checked_add(entry_bytes)?;
        if dst.len() < entry_bytes || ring_bytes.len() < end {
            return None;
        }
        for (byte, cell) in dst[..entry_bytes].iter_mut().zip(&ring_bytes[offset..end]) {
            *byte = cell.load(Ordering::Relaxed);
        }
        Some(())
    }
}

// Sequential and std-thread tests run in the normal build only: under the loom
// feature the atomics are loom's, which refuse to operate outside a
// `loom::model` runtime — the litmus module below covers the protocol there.
#[cfg(all(test, not(feature = "loom")))]
mod tests {
    // loom/herd7 litmus activation is roadmap 1.7 scope.
    use super::*;
    use core::sync::atomic::AtomicBool;
    use std::sync::Barrier;
    use std::vec::Vec;

    #[test]
    fn header_contract_two_cache_lines_per_cursor() {
        assert_eq!(core::mem::size_of::<Cursor>(), 64);
        assert_eq!(core::mem::align_of::<Cursor>(), 64);
        assert_eq!(core::mem::size_of::<RingHeader>(), 192);
        assert_eq!(core::mem::align_of::<RingHeader>(), 64);
        assert_eq!(core::mem::offset_of!(RingHeader, flags), 16);
        assert_eq!(core::mem::offset_of!(RingHeader, producer), 64);
        assert_eq!(core::mem::offset_of!(RingHeader, consumer), 128);
        // Padding is declared, not compiler-inferred: the const asserts pin
        // full coverage, and construction zeroes it so no interior byte can
        // ever carry private stack bytes into the shared mapping.
        let header = RingHeader::new(1, 5, 7);
        assert!(header._pad0.iter().all(|b| *b == 0));
        let cursor = Cursor::new();
        assert!(cursor._pad.iter().all(|b| *b == 0));
    }

    #[test]
    fn layout_decodes_powers_of_two_and_rejects_out_of_range() {
        let layout = RingLayout::from_pows(2, 5).unwrap();
        assert_eq!(layout.capacity(), 4);
        assert_eq!(layout.mask(), 3);
        assert_eq!(layout.entry_bytes(), 32);

        assert_eq!(RingLayout::from_pows(0, 5), None, "capacity below minimum");
        assert_eq!(RingLayout::from_pows(MAX_CAPACITY_POW2 + 1, 5), None);
        assert_eq!(RingLayout::from_pows(2, 4), None, "entry below minimum");
        assert_eq!(RingLayout::from_pows(2, MAX_ENTRY_BYTES_POW2 + 1), None);
    }

    #[test]
    #[should_panic(expected = "capacity_pow2 out of range")]
    fn header_new_refuses_bad_capacity() {
        let _ = RingHeader::new(0, 5, 0);
    }

    #[test]
    #[should_panic(expected = "entry_bytes_pow2 out of range")]
    fn header_new_refuses_bad_entry_size() {
        let _ = RingHeader::new(1, 17, 0);
    }

    #[test]
    fn validate_accepts_fresh_ring_and_rejects_corruption() {
        let fresh = RingHeader::new(1, 5, 7);
        let layout = fresh.validate().expect("fresh ring is valid");
        assert_eq!(layout.capacity(), 2);
        assert_eq!(fresh.load_epoch(Ordering::Relaxed), 7);

        let bad_magic = RingHeader::new(1, 5, 7);
        bad_magic.magic.store(0, Ordering::Relaxed);
        assert_eq!(bad_magic.validate(), None);

        let bad_geometry = RingHeader::new(1, 5, 7);
        bad_geometry.capacity_pow2.store(33, Ordering::Relaxed);
        assert_eq!(bad_geometry.validate(), None);

        // A consumer lapped by the producer: distance 5 over capacity 2.
        // (No `mut`: cursors are atomics and store through &self.)
        let lapped = RingHeader::new(1, 5, 7);
        lapped.store_producer(5, Ordering::Release);
        lapped.store_consumer(0, Ordering::Release);
        assert_eq!(lapped.validate(), None);

        // Exactly full is coherent: distance == capacity.
        let full = RingHeader::new(1, 5, 7);
        full.store_producer(2, Ordering::Release);
        full.store_consumer(0, Ordering::Release);
        assert!(full.validate().is_some());
    }

    #[test]
    fn cursors_move_through_explicit_orderings_and_wrap_exactly() {
        let header = RingHeader::new(2, 5, 0);
        header.store_producer(7, Ordering::Release);
        assert_eq!(header.load_producer(Ordering::Acquire), 7);
        header.store_consumer(u64::MAX, Ordering::Release);
        assert_eq!(header.load_consumer(Ordering::Acquire), u64::MAX);

        let layout = RingLayout::from_pows(2, 5).unwrap();
        // Masking at use time keeps slots exact across the u64 wrap.
        assert_eq!(layout.slot_of(u64::MAX), 3);
        assert_eq!(layout.slot_of(u64::MAX.wrapping_add(1)), 0);
        assert_eq!(RingLayout::distance(u64::MAX, u64::MAX - 3), 3);
        assert!(
            !layout.distance_ok(u64::MAX, u64::MAX - 5),
            "distance 5 over capacity 4"
        );
        assert!(layout.distance_ok(u64::MAX.wrapping_add(3), u64::MAX));
    }

    #[test]
    fn epoch_wraps_and_staleness_stays_exact_across_the_wrap() {
        let header = RingHeader::new(1, 5, u32::MAX);
        assert_eq!(header.load_epoch(Ordering::Acquire), u32::MAX);
        // fetch_add wraps: MAX -> 0, and validity is equality, not ordering.
        assert_eq!(header.bump_epoch(), 0);
        assert_eq!(header.load_epoch(Ordering::Relaxed), 0);
        assert!(epoch_valid(0, 0));
        assert!(
            !epoch_valid(0, u32::MAX),
            "a pre-restart token must stay stale"
        );
        assert!(
            !epoch_valid(u32::MAX, 0),
            "and symmetrically across the wrap"
        );

        header.store_epoch(3, Ordering::Release);
        assert_eq!(header.bump_epoch(), 4);
    }

    #[test]
    fn doorbell_rings_only_when_need_wakeup_is_set() {
        let header = RingHeader::new(1, 5, 0);
        // Nothing armed: the producer must not ring (suppression under load).
        assert!(!header.request_doorbell());

        // The consumer arms before parking.
        header.arm_need_wakeup();
        assert_eq!(
            header.load_flags(Ordering::Relaxed) & NEED_WAKEUP,
            NEED_WAKEUP
        );
        assert!(
            header.request_doorbell(),
            "armed flag -> exactly one doorbell"
        );
        assert_eq!(
            header.load_flags(Ordering::Relaxed),
            0,
            "flag cleared by the take"
        );

        // Repeated takes do not ring again: at most one doorbell per arm.
        assert!(!header.request_doorbell());
        assert!(!header.request_doorbell());

        // Two arms collapse into one doorbell — the flag is a bit, not a count.
        header.arm_need_wakeup();
        header.arm_need_wakeup();
        assert!(header.request_doorbell());
        assert!(!header.request_doorbell());
    }

    #[test]
    fn doorbell_flag_transitions_preserve_reserved_bits() {
        const RESERVED: u32 = 0xA5A5_0002;
        assert_eq!(RESERVED & NEED_WAKEUP, 0);

        let header = RingHeader::new(1, 5, 0);
        header.flags.store(RESERVED, Ordering::Relaxed);

        // Reserved bits alone do not trigger a doorbell and stay untouched.
        assert!(!header.request_doorbell());
        assert_eq!(header.load_flags(Ordering::Relaxed), RESERVED);

        // `arm_need_wakeup` sets only NEED_WAKEUP (fetch_or then SeqCst fence).
        header.arm_need_wakeup();
        assert_eq!(header.load_flags(Ordering::Relaxed), RESERVED | NEED_WAKEUP);
        header.arm_need_wakeup();
        assert_eq!(header.load_flags(Ordering::Relaxed), RESERVED | NEED_WAKEUP);

        // `request_doorbell` clears only NEED_WAKEUP and leaves reserved bits intact.
        assert!(header.request_doorbell());
        assert_eq!(header.load_flags(Ordering::Relaxed), RESERVED);
        assert!(!header.request_doorbell());
        assert_eq!(header.load_flags(Ordering::Relaxed), RESERVED);
    }

    #[test]
    fn dekker_doorbell_handshake_forbids_lost_wakeup_in_sequential_interleavings() {
        // Every sequential interleaving of consumer (arm_need_wakeup -> load_producer)
        // and producer (store_producer -> request_doorbell) must satisfy the §3.4
        // lost-wake-up invariant: `rung || !parked`.
        #[derive(Clone, Copy)]
        enum Step {
            ConsumerArm,
            ConsumerRecheck,
            ProducerPublish,
            ProducerDoorbell,
        }
        use Step::{ConsumerArm, ConsumerRecheck, ProducerDoorbell, ProducerPublish};

        let schedules: [([Step; 4], bool, bool); 6] = [
            // (schedule, expected_parked, expected_rung)
            (
                [
                    ProducerPublish,
                    ProducerDoorbell,
                    ConsumerArm,
                    ConsumerRecheck,
                ],
                false,
                false,
            ),
            (
                [
                    ProducerPublish,
                    ConsumerArm,
                    ConsumerRecheck,
                    ProducerDoorbell,
                ],
                false,
                true,
            ),
            (
                [
                    ProducerPublish,
                    ConsumerArm,
                    ProducerDoorbell,
                    ConsumerRecheck,
                ],
                false,
                true,
            ),
            (
                [
                    ConsumerArm,
                    ConsumerRecheck,
                    ProducerPublish,
                    ProducerDoorbell,
                ],
                true,
                true,
            ),
            (
                [
                    ConsumerArm,
                    ProducerPublish,
                    ProducerDoorbell,
                    ConsumerRecheck,
                ],
                false,
                true,
            ),
            (
                [
                    ConsumerArm,
                    ProducerPublish,
                    ConsumerRecheck,
                    ProducerDoorbell,
                ],
                false,
                true,
            ),
        ];

        for (idx, (schedule, expected_parked, expected_rung)) in schedules.iter().enumerate() {
            let header = RingHeader::new(1, 5, 0);
            let mut parked = false;
            let mut rung = false;
            for step in schedule {
                match step {
                    ConsumerArm => header.arm_need_wakeup(),
                    ConsumerRecheck => {
                        if header.load_producer(Ordering::Acquire) == 0 {
                            parked = true;
                        }
                    }
                    ProducerPublish => header.store_producer(1, Ordering::Release),
                    ProducerDoorbell => {
                        if header.request_doorbell() {
                            rung = true;
                        }
                    }
                }
            }
            assert_eq!(parked, *expected_parked, "schedule {idx}: parked mismatch");
            assert_eq!(rung, *expected_rung, "schedule {idx}: rung mismatch");
            assert!(
                rung || !parked,
                "schedule {idx}: lost wake-up (parked without doorbell)"
            );
        }
    }

    #[test]
    fn dekker_doorbell_std_threads_never_lose_wakeup() {
        // Std-only two-thread Dekker handshake check exercising the fence-after-store
        // ordering of `arm_need_wakeup` (`fetch_or` then `fence(SeqCst)`) paired with
        // `request_doorbell` (`fence(SeqCst)` then `fetch_and`).
        const ROUNDS: u64 = 512;
        let header = RingHeader::new(1, 5, 0);
        let start = Barrier::new(2);
        let done = Barrier::new(2);
        let parked = AtomicBool::new(false);
        let rung = AtomicBool::new(false);

        std::thread::scope(|scope| {
            let producer = scope.spawn(|| {
                for round in 1..=ROUNDS {
                    start.wait();
                    header.store_producer(round, Ordering::Release);
                    if header.request_doorbell() {
                        rung.store(true, Ordering::Relaxed);
                    }
                    done.wait();
                }
            });

            for round in 1..=ROUNDS {
                header.flags.store(0, Ordering::Relaxed);
                parked.store(false, Ordering::Relaxed);
                rung.store(false, Ordering::Relaxed);
                start.wait();

                header.arm_need_wakeup();
                if header.load_producer(Ordering::Acquire) < round {
                    parked.store(true, Ordering::Relaxed);
                }

                done.wait();
                assert!(
                    rung.load(Ordering::Relaxed) || !parked.load(Ordering::Relaxed),
                    "lost wake-up on round {round}: consumer parked and doorbell never rang"
                );
            }

            producer.join().unwrap();
        });
    }

    /// A ring entry region as shared memory presents it: `AtomicU8` cells,
    /// each slot stamped with one value (a hostile peer may flip any of them
    /// mid-read; the atomic type keeps that a race-free coherent read).
    fn stamped_region(slot_values: &[u8]) -> Vec<AtomicU8> {
        slot_values.iter().map(|b| AtomicU8::new(*b)).collect()
    }

    #[test]
    fn copy_entry_out_copies_then_leaves_validation_to_the_caller() {
        let layout = RingLayout::from_pows(1, 5).unwrap(); // 2 entries x 32 bytes
        let ring = stamped_region(&[[0xA0; 32], [0xA1; 32]].concat());
        let mut dst = [0u8; 32];

        // Normal read of slot 1.
        assert_eq!(layout.copy_entry_out(&ring, 1, 2, &mut dst), Some(()));
        assert_eq!(&dst[..32], &[0xA1; 32]);

        // Wrap: cursor 2 names slot 0 again.
        assert_eq!(layout.copy_entry_out(&ring, 2, 3, &mut dst), Some(()));
        assert_eq!(&dst[..32], &[0xA0; 32]);

        // Empty ring (distance 0): nothing to read.
        assert_eq!(layout.copy_entry_out(&ring, 3, 3, &mut dst), None);

        // Lapped producer: distance above capacity is corrupt, never read.
        assert_eq!(layout.copy_entry_out(&ring, 1, 4, &mut dst), None);

        // Short destination cannot take a full entry.
        let mut short = [0u8; 16];
        assert_eq!(layout.copy_entry_out(&ring, 0, 1, &mut short), None);

        // Mapping shorter than the geometry is rejected before any read.
        let short_ring = stamped_region(&[0u8; 16]);
        assert_eq!(layout.copy_entry_out(&short_ring, 0, 1, &mut dst), None);
    }

    #[test]
    fn copy_entry_out_takes_a_coherent_race_free_snapshot_of_mutated_bytes() {
        // A hostile peer flipping bytes *during* the copy must stay a
        // race-free, coherent read: the atomic loads yield whatever the peer
        // has published so far, never a torn plain-memory read (§3.4).
        let layout = RingLayout::from_pows(1, 5).unwrap();
        let ring = stamped_region(&[[0x11; 32], [0x22; 32]].concat());
        let mut dst = [0u8; 32];
        assert_eq!(layout.copy_entry_out(&ring, 0, 1, &mut dst), Some(()));
        // Peer "wins" first: every cell flips to 0x77 before the copy.
        for cell in &ring {
            cell.store(0x77, Ordering::Relaxed);
        }
        assert_eq!(layout.copy_entry_out(&ring, 0, 1, &mut dst), Some(()));
        assert!(dst.iter().all(|b| *b == 0x77));
    }

    #[test]
    fn single_thread_walkthrough_publish_observe_copy() {
        // The one-ring walkthrough: producer publishes entry bytes with a
        // Release store; consumer observes with Acquire and copies out. This
        // is the shape sol-core's policy builds on (single-threaded here —
        // weak-memory loom/herd7 model checks are roadmap 1.7 scope).
        let header = RingHeader::new(1, 5, 0); // 2 entries x 32 bytes
        let layout = header.validate().unwrap();
        let ring = stamped_region(&[0u8; 64]);

        let producer_base = header.load_producer(Ordering::Relaxed);
        let entry_at = producer_base & layout.mask();
        let offset = (entry_at * layout.entry_bytes()) as usize;
        for cell in &ring[offset..offset + 32] {
            cell.store(0x5A, Ordering::Relaxed);
        }

        header.store_producer(producer_base + 1, Ordering::Release);

        let observed = header.load_consumer(Ordering::Relaxed);
        let seen = header.load_producer(Ordering::Acquire);
        let mut dst = [0u8; 32];
        assert_eq!(
            layout.copy_entry_out(&ring, observed, seen, &mut dst),
            Some(())
        );
        assert!(dst.iter().all(|b| *b == 0x5A));
        header.store_consumer(observed + 1, Ordering::Release);

        // Ring is empty again; a further read refuses.
        let next = header.load_consumer(Ordering::Acquire);
        let produced = header.load_producer(Ordering::Acquire);
        assert_eq!(layout.copy_entry_out(&ring, next, produced, &mut dst), None);
    }
}

/// Exhaustive `loom` litmus for the §3.4 discipline (roadmap 1.7). Loom
/// enumerates *every* interleaving, so these models prove what the
/// single-threaded and std-thread tests above can only sample. They drive the
/// real accessors through the loom atomics the module alias swaps in — one
/// definition of the protocol, the m1-1 carve-out. `tools/scripts/mutate.py`
/// runs the doorbell model against the fence mutation: removing the SeqCst
/// fence must go red.
#[cfg(all(test, feature = "loom"))]
mod litmus {
    use super::*;
    use loom::sync::Arc;
    use loom::sync::atomic::AtomicBool;
    use loom::thread;
    use std::vec::Vec;

    /// §3.4 lost-wake-up guard: consumer arms, then re-checks the producer
    /// cursor; producer publishes, then clears the doorbell. The re-check must
    /// not see nothing published while the clear sees nothing armed — that
    /// consumer parks forever (`rung || !parked`).
    #[test]
    fn doorbell_never_loses_a_wakeup() {
        loom::model(|| {
            let header = Arc::new(RingHeader::new(1, 5, 0));
            let parked = Arc::new(AtomicBool::new(false));
            let rung = Arc::new(AtomicBool::new(false));

            let consumer = {
                let header = header.clone();
                let parked = parked.clone();
                thread::spawn(move || {
                    header.arm_need_wakeup();
                    // The caller's post-arm re-check: nothing published yet.
                    if header.load_producer(Ordering::Acquire) == 0 {
                        parked.store(true, Ordering::Relaxed);
                    }
                })
            };

            let producer = {
                let header = header.clone();
                let rung = rung.clone();
                thread::spawn(move || {
                    header.store_producer(1, Ordering::Release);
                    rung.store(header.request_doorbell(), Ordering::Relaxed);
                })
            };

            // Loom never auto-joins: without this, the assert can read outcome
            // cells the threads have not written yet (harness bug, not a wake-up loss).
            consumer.join().expect("consumer thread");
            producer.join().expect("producer thread");

            assert!(
                rung.load(Ordering::Relaxed) || !parked.load(Ordering::Relaxed),
                "§3.4: rung || !parked — a parked consumer must have been rung"
            );
        });
    }

    /// Publish ordering: entry bytes written with plain atomic stores become
    /// wholly visible behind the consumer's `Acquire` cursor load — never a
    /// torn mix of a half-written entry ("copy the entry out, then validate").
    #[test]
    fn published_entries_are_observed_whole() {
        loom::model(|| {
            let header = Arc::new(RingHeader::new(1, 5, 0));
            let layout = header.validate().expect("fresh ring is valid");
            let ring: Arc<Vec<AtomicU8>> = Arc::new((0..64).map(|_| AtomicU8::new(0)).collect());
            const PATTERN: u8 = 0xA5;

            let producer = {
                let header = header.clone();
                let ring = ring.clone();
                thread::spawn(move || {
                    // Producer writes the whole entry, then advertises it.
                    for cell in ring[..32].iter() {
                        cell.store(PATTERN, Ordering::Relaxed);
                    }
                    header.store_producer(1, Ordering::Release);
                })
            };

            let consumer = {
                let header = header.clone();
                let ring = ring.clone();
                thread::spawn(move || {
                    let producer = header.load_producer(Ordering::Acquire);
                    if producer == 0 {
                        return; // the publish is not yet visible: nothing to read
                    }
                    let mut dst = [0u8; 32];
                    assert!(
                        layout
                            .copy_entry_out(&ring, 0, producer, &mut dst)
                            .is_some(),
                        "a published entry must be copyable"
                    );
                    assert!(
                        dst.iter().all(|byte| *byte == PATTERN),
                        "the entry must be observed whole, never torn"
                    );
                })
            };

            producer.join().expect("producer thread");
            consumer.join().expect("consumer thread");
        });
    }
}
