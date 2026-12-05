// SPDX-License-Identifier: Apache-2.0 OR MIT
//! The channel pair: the control-plane message pipe with handle transfer
//! (M1 1.3, first slice).
//!
//! A channel is the kernel's only way to move a *handle* between processes
//! (`17-architecture.md` §3.2: "message pipe with handle transfer — control
//! plane"; ADR-003: "Delegation happens only by moving a handle into a
//! channel message"). Bulk data does not travel here — it belongs to a ring
//! (§3.4) — so a message is small by construction: at most
//! [`MAX_MSG_BYTES`] bytes and [`MAX_MSG_HANDLES`] handles (§12 "copy small
//! payloads (below about 1 KiB)").
//!
//! Rules, each of which exists because its absence broke a system:
//!
//! - **One depth budget for both directions.** The pair owns one pool of
//!   `DEPTH` message slots shared by its two queues, so a peer that writes
//!   without reading runs out of slots at a bound the survivor chose — a dead
//!   or runaway peer must not be able to flood it (§3.4 rule one).
//! - **All-or-nothing.** A refused write stores nothing: size, handle count,
//!   the peer's state and the free depth are all checked before a slot is
//!   taken.
//! - **A carried handle is a payload, never interpreted.** The handle record
//!   is generic `H`; this module stores it and hands it back. Which rights a
//!   transfer needs, which table it leaves and enters, are the kernel's
//!   decisions ([`crate::handle`], the dispatcher). And it is *handed back*:
//!   an unread message is only ever removed through [`ChannelPair::read`] or
//!   [`ChannelPair::pop_unread`], so the kernel can release every handle a
//!   discarded message carried. Nothing here drops one silently.
//! - **FIFO per direction.** Messages written from one end are read at the
//!   other in the order they were written; the two directions do not
//!   interleave into one order, because no reader sees both.
//! - **The peer's death is a state, reported in order.** Once the other end
//!   is gone, new writes fail with `PEER_CLOSED`, while reads first drain
//!   what was already queued and only then report `PEER_CLOSED` — a message
//!   the peer managed to send before dying is not lost by that death.
//!
//! Status: M1 1.3 first slice (`docs/plan/21-roadmap.md`).

use core::result::Result;
use sol_abi::{ARGUMENT_INVALID_FIELD, PEER_CLOSED, RESOURCE_RING_FULL, SolError};

use super::arena::Arena;

/// Largest payload of one message in bytes (§12: small payloads are
/// copied). The DISPATCH boundary passes smaller control payloads than
/// this (`dispatch::SysArgs`' 64-byte window) on purpose — bulk data
/// belongs to a registered ring (§3.4) — and the kernel-internal users of
/// this core may use the full width.
pub const MAX_MSG_BYTES: usize = 256;

/// Most handles one message may carry.
pub const MAX_MSG_HANDLES: usize = 8;

/// One end of a channel pair.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    /// The end created first.
    A,
    /// The end created second.
    B,
}

impl Side {
    /// The other end of the pair.
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }

    /// The chain of messages waiting for this end to read them.
    const fn inbox(self) -> usize {
        self as usize
    }
}

/// One message: a small byte payload plus the handles it carries.
///
/// Built only through [`Message::new`], which enforces both size limits, so
/// a message that exists is a message a channel can queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Message<H: Copy> {
    bytes: [u8; MAX_MSG_BYTES],
    byte_len: u16,
    handles: [Option<H>; MAX_MSG_HANDLES],
    handle_len: u8,
}

impl<H: Copy> Message<H> {
    /// A message carrying `bytes` and `handles`.
    ///
    /// # Errors
    ///
    /// `ARGUMENT_INVALID_FIELD` — `detail` is the limit that was exceeded —
    /// when `bytes` is longer than [`MAX_MSG_BYTES`] or `handles` than
    /// [`MAX_MSG_HANDLES`].
    pub fn new(bytes: &[u8], handles: &[H]) -> Result<Self, SolError> {
        if bytes.len() > MAX_MSG_BYTES {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(MAX_MSG_BYTES as u32));
        }
        if handles.len() > MAX_MSG_HANDLES {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(MAX_MSG_HANDLES as u32));
        }
        let mut buffer = [0u8; MAX_MSG_BYTES];
        buffer[..bytes.len()].copy_from_slice(bytes);
        let mut slots = [None; MAX_MSG_HANDLES];
        for (slot, handle) in slots.iter_mut().zip(handles) {
            *slot = Some(*handle);
        }
        Ok(Self {
            bytes: buffer,
            byte_len: bytes.len() as u16,
            handles: slots,
            handle_len: handles.len() as u8,
        })
    }

    /// The payload.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes[..usize::from(self.byte_len)]
    }

    /// The payload's length in bytes.
    #[must_use]
    pub const fn byte_len(&self) -> usize {
        self.byte_len as usize
    }

    /// How many handles the message carries.
    #[must_use]
    pub const fn handle_len(&self) -> usize {
        self.handle_len as usize
    }

    /// The handles the message carries, in the order they were sent. The
    /// kernel's release loop consumes this for every message it discards.
    pub fn carried(&self) -> impl Iterator<Item = H> + '_ {
        self.handles[..self.handle_len as usize]
            .iter()
            .flatten()
            .copied()
    }
}

/// A pair of endpoints over one bounded pool of messages.
///
/// Generic over the in-flight handle record `H` the kernel stores in a
/// message; opaque here.
#[derive(Clone, Copy)]
pub struct ChannelPair<const DEPTH: usize, H: Copy> {
    /// Both inboxes and the free list share these `DEPTH` slots.
    arena: Arena<Message<H>, DEPTH, 2>,
    /// Per end: that endpoint's kernel object is gone.
    closed: [bool; 2],
}

impl<const DEPTH: usize, H: Copy> ChannelPair<DEPTH, H> {
    /// A fresh pair: both ends alive, nothing queued.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            arena: Arena::new(),
            closed: [false; 2],
        }
    }

    /// Queue a message from `from` for the other end to read.
    ///
    /// # Errors
    ///
    /// Checked in this order, and none of them stores anything:
    /// `PEER_CLOSED` when either endpoint is gone; `ARGUMENT_INVALID_FIELD`
    /// (`detail` = the limit exceeded) for an oversize payload or handle list;
    /// `RESOURCE_RING_FULL` (`detail` = the depth budget) when no slot is
    /// free — the budget is shared by both directions.
    pub fn write(&mut self, from: Side, bytes: &[u8], handles: &[H]) -> Result<(), SolError> {
        let inbox = from.other().inbox();
        if self.closed[from.inbox()] || self.closed[inbox] {
            return Err(PEER_CLOSED);
        }
        let message = Message::new(bytes, handles)?;
        // The arena is the pair's whole budget, so its "quota" is the
        // channel's "no free slot" (`errors.toml`: capacity in entries).
        let slot = self
            .arena
            .alloc(message)
            .map_err(|_| RESOURCE_RING_FULL.with_detail(DEPTH as u32))?;
        self.arena.push_back(inbox, slot);
        Ok(())
    }

    /// Read the oldest message waiting for `side`.
    ///
    /// `Ok(None)` when nothing is queued and the peer is alive — the caller
    /// may block. `Err(PEER_CLOSED)` only once the inbox is empty *and* the
    /// other end is gone: what the peer sent before dying is still delivered
    /// first.
    pub fn read(&mut self, side: Side) -> Result<Option<Message<H>>, SolError> {
        if self.closed[side.inbox()] {
            return Err(PEER_CLOSED);
        }
        match self.arena.pop_front(side.inbox()) {
            Some(message) => Ok(Some(message)),
            None if self.closed[side.other().inbox()] => Err(PEER_CLOSED),
            None => Ok(None),
        }
    }

    /// Take the oldest message waiting for `side`, whatever the endpoints'
    /// state. The kernel's cleanup path: when an endpoint dies, every
    /// message it never read is removed through here so the handles they
    /// carry are released — never dropped.
    pub fn pop_unread(&mut self, side: Side) -> Option<Message<H>> {
        self.arena.pop_front(side.inbox())
    }

    /// Every carried handle record of the messages still queued for
    /// `side`, oldest first — what the kernel's reachability sweep walks.
    pub fn carried_unread(&self, side: Side) -> impl Iterator<Item = H> + '_ {
        self.arena
            .iter(side.inbox())
            .flat_map(|message| message.carried())
    }

    /// The oldest message waiting for `side`, without taking it — the
    /// receiver's capacity check runs against this before the message
    /// leaves the queue, so delivery is all-or-nothing.
    #[must_use]
    pub fn front(&self, side: Side) -> Option<&Message<H>> {
        self.arena.iter(side.inbox()).next()
    }

    /// Messages waiting for `side`.
    #[must_use]
    pub const fn unread(&self, side: Side) -> usize {
        self.arena.len(side.inbox())
    }

    /// Record that the endpoint `side` is gone: its object was destroyed.
    ///
    /// From now on the *other* end cannot write, and reads nothing new; what
    /// is already queued on either side stays readable by `pop_unread`.
    pub fn endpoint_closed(&mut self, side: Side) {
        self.closed[side.inbox()] = true;
    }

    /// Whether both `side` and its peer are alive.
    #[must_use]
    pub const fn is_open(&self, side: Side) -> bool {
        !(self.closed[side.inbox()] || self.closed[side.other().inbox()])
    }
}

impl<const DEPTH: usize, H: Copy> Default for ChannelPair<DEPTH, H> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sol_abi::DOMAIN_ARGUMENT;
    use std::vec::Vec;

    /// A small pair whose four slots are the whole depth budget.
    type Pair = ChannelPair<4, u32>;

    /// Messages waiting for `side`, oldest first, as `(payload, handles)`.
    fn inbox(pair: &Pair, side: Side) -> Vec<(Vec<u8>, Vec<u32>)> {
        pair.arena
            .iter(side.inbox())
            .map(|m| (m.bytes().to_vec(), m.carried().collect()))
            .collect()
    }

    #[test]
    fn messages_cross_in_both_directions_and_keep_their_own_order() {
        let mut pair = Pair::new();
        assert!(pair.is_open(Side::A) && pair.is_open(Side::B));

        pair.write(Side::A, b"first", &[11]).expect("open");
        pair.write(Side::A, b"second", &[12, 13]).expect("open");
        pair.write(Side::B, b"reply", &[]).expect("open");

        // A's writes are B's inbox and vice versa; neither end reads its own.
        assert_eq!(pair.unread(Side::A), 1);
        assert_eq!(pair.unread(Side::B), 2);

        let reply = pair.read(Side::A).expect("peer alive").expect("queued");
        assert_eq!(reply.bytes(), b"reply");
        assert_eq!(reply.byte_len(), 5);
        assert_eq!(reply.handle_len(), 0);

        let first = pair.read(Side::B).expect("peer alive").expect("queued");
        assert_eq!(first.bytes(), b"first");
        assert_eq!(first.carried().collect::<Vec<_>>(), [11]);
        let second = pair.read(Side::B).expect("peer alive").expect("queued");
        assert_eq!(second.bytes(), b"second");
        assert_eq!(
            second.carried().collect::<Vec<_>>(),
            [12, 13],
            "handle order is kept"
        );

        assert_eq!(
            pair.read(Side::A),
            Ok(None),
            "empty with a live peer: the caller may block"
        );
        assert_eq!(pair.read(Side::B), Ok(None));
    }

    #[test]
    fn the_depth_budget_is_shared_by_both_directions() {
        let mut pair = Pair::new();
        for i in 0..4u32 {
            pair.write(Side::A, b"x", &[i]).expect("fits the budget");
        }
        // B has not read; A's fourth message used the last shared slot, so
        // B's own write is refused too — a peer that never reads cannot be
        // used to queue without bound against it.
        let err = pair
            .write(Side::B, b"y", &[])
            .expect_err("the budget is spent");
        assert_eq!(err, RESOURCE_RING_FULL.with_detail(4));
        assert_eq!(pair.unread(Side::B), 4, "the refusal queued nothing");
        assert_eq!(pair.unread(Side::A), 0);

        // One read frees one slot, for either direction.
        pair.read(Side::B).expect("peer alive").expect("queued");
        pair.write(Side::B, b"y", &[])
            .expect("the freed slot is reusable");
        assert_eq!(pair.unread(Side::A), 1);
    }

    #[test]
    fn oversize_payloads_and_handle_lists_are_refused_before_anything_is_stored() {
        let mut pair = Pair::new();
        let too_many_bytes = [0u8; MAX_MSG_BYTES + 1];
        let err = pair
            .write(Side::A, &too_many_bytes, &[])
            .expect_err("oversize");
        assert_eq!(err.domain, DOMAIN_ARGUMENT);
        assert_eq!(
            err,
            ARGUMENT_INVALID_FIELD.with_detail(MAX_MSG_BYTES as u32)
        );

        let too_many_handles: Vec<u32> = (0..=MAX_MSG_HANDLES as u32).collect();
        let err = pair
            .write(Side::A, b"ok", &too_many_handles)
            .expect_err("too many handles");
        assert_eq!(
            err,
            ARGUMENT_INVALID_FIELD.with_detail(MAX_MSG_HANDLES as u32)
        );
        assert_eq!(pair.unread(Side::B), 0, "a refused write queues nothing");

        // Exactly at both limits is accepted.
        let at_limit: Vec<u8> = (0..MAX_MSG_BYTES as u8).collect();
        let handles: Vec<u32> = (0..MAX_MSG_HANDLES as u32).collect();
        pair.write(Side::A, &at_limit, &handles)
            .expect("at the limits");
        let message = pair.read(Side::B).expect("peer alive").expect("queued");
        assert_eq!(message.bytes(), at_limit.as_slice());
        assert_eq!(message.carried().collect::<Vec<_>>(), handles);
    }

    #[test]
    fn a_write_refused_on_a_full_pair_leaves_the_queue_untouched() {
        let mut pair = Pair::new();
        for i in 0..4u32 {
            pair.write(Side::A, b"kept", &[i]).expect("fits");
        }
        // Refused three ways in a row; each must store nothing and consume
        // no handle: the caller still owns everything it tried to send.
        assert!(pair.write(Side::A, b"no room", &[99]).is_err());
        assert!(
            pair.write(Side::A, &[0u8; MAX_MSG_BYTES + 1], &[98])
                .is_err()
        );
        assert_eq!(
            inbox(&pair, Side::B),
            (0..4u32)
                .map(|i| (b"kept".to_vec(), Vec::from([i])))
                .collect::<Vec<_>>()
        );

        // And the reader still sees exactly the four originals, in order.
        for i in 0..4u32 {
            let message = pair.read(Side::B).expect("peer alive").expect("queued");
            assert_eq!(message.bytes(), b"kept");
            assert_eq!(message.carried().collect::<Vec<_>>(), [i]);
        }
    }

    #[test]
    fn a_dead_peer_refuses_new_writes_and_stores_nothing() {
        let mut pair = Pair::new();
        pair.endpoint_closed(Side::B);
        assert!(!pair.is_open(Side::A), "A's peer is gone");

        let err = pair
            .write(Side::A, b"nobody home", &[7])
            .expect_err("the peer is dead");
        assert_eq!(err, PEER_CLOSED);
        assert_eq!(
            pair.unread(Side::B),
            0,
            "nothing was queued for a dead endpoint"
        );
    }

    #[test]
    fn a_dead_peer_is_reported_only_after_its_last_messages_are_drained() {
        let mut pair = Pair::new();
        pair.write(Side::A, b"before dying", &[1]).expect("open");
        pair.write(Side::A, b"me too", &[]).expect("open");
        pair.endpoint_closed(Side::A);

        // The messages the peer sent before dying are still delivered…
        assert_eq!(
            pair.read(Side::B)
                .expect("still delivering")
                .map(|m| m.byte_len()),
            Some(12)
        );
        assert_eq!(
            pair.read(Side::B)
                .expect("still delivering")
                .map(|m| m.byte_len()),
            Some(6)
        );
        // …and only then does the reader learn the peer is gone.
        assert_eq!(pair.read(Side::B), Err(PEER_CLOSED));

        // Nothing new can arrive from a dead peer.
        assert_eq!(
            pair.read(Side::A),
            Err(PEER_CLOSED),
            "the dead endpoint itself"
        );
    }

    #[test]
    fn unread_messages_hand_back_every_carried_handle_exactly_once() {
        let mut pair = Pair::new();
        pair.write(Side::A, b"one", &[1, 2]).expect("open");
        pair.write(Side::A, b"two", &[3]).expect("open");
        pair.write(Side::B, b"three", &[4, 5, 6]).expect("open");
        // Both ends die with everything unread: the kernel's cleanup drains
        // each side and releases what it finds.
        pair.endpoint_closed(Side::A);
        pair.endpoint_closed(Side::B);

        let mut released = Vec::new();
        for side in [Side::A, Side::B] {
            while let Some(message) = pair.pop_unread(side) {
                released.extend(message.carried());
            }
            assert_eq!(pair.unread(side), 0, "drained on the first pass");
        }
        released.sort_unstable();
        assert_eq!(released, [1, 2, 3, 4, 5, 6], "every handle, once");
        assert!(
            pair.pop_unread(Side::A).is_none(),
            "a second drain finds nothing"
        );
    }

    #[test]
    fn a_pair_without_depth_refuses_every_message() {
        let mut pair = ChannelPair::<0, u32>::new();
        let err = pair.write(Side::A, b"", &[]).expect_err("no slots at all");
        assert_eq!(err, RESOURCE_RING_FULL.with_detail(0));
        assert_eq!(pair.read(Side::B), Ok(None));
    }
}
