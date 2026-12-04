// SPDX-License-Identifier: Apache-2.0 OR MIT
//! IPC core logic: wait queues, channels, events, ports, futexes and the ring
//! adoption policy (M1 1.3, first slice).
//!
//! Each module here is self-contained logic over fixed-capacity owned storage:
//! no allocator, no hardware, no clock, zero `unsafe` (machine-checked below).
//! Time never enters — a deadline is the caller's number, compared by the
//! caller's injected clock (invariant I6) — so a run of these modules is a pure
//! function of the sequence of calls that reached them.
//!
//! Objects and threads are referenced through opaque ids ([`ObjRef`],
//! [`Waiter`]): the kernel object table, the dispatcher and the wait/deadline
//! glue live in the crate root and the integration slice; nothing in this
//! subtree dereferences an id or knows what a process is. The ids are plain
//! integers so the integration can re-point the aliases without touching a
//! line here.
//!
//! Errors are always [`sol_abi::SolError`] from the generated catalogue
//! (ADR-026, `kernel/abi/errors.toml`). `INTERNAL_*` is reserved for a
//! broken invariant of our own structures; untrusted input — a handle value,
//! a ring header, a peer's cursors — is refused with a wire-domain error,
//! never with an internal one.
//!
//! Status: M1 1.3 first slice (`docs/plan/21-roadmap.md`); the kernel-side
//! wiring (object table, dispatcher arms, port wake-up glue) is the
//! integration slice that embeds these types.

#![deny(unsafe_code)]

mod arena;

pub mod channel;
pub mod event;
pub mod futex;
pub mod port;
pub mod ring;
pub mod wait;

pub use channel::{ChannelPair, MAX_MSG_BYTES, MAX_MSG_HANDLES, Message, Side};
pub use event::{Event, USER_SIGNAL_ALL};
pub use futex::Futex;
pub use port::{Observer, ObserverSet, Packet, PacketQueue, PacketStatus};
pub use ring::{
    CONTROL_OPCODE_OFFSET, Doorbell, NoDoorbell, RingIdentity, adopt, arm_and_recheck, disarm,
    publish, retire, retire_seen, validate_entry, validate_now,
};
pub use wait::WaitQueue;

/// An opaque packed kernel object id, as the crate root mints it.
///
/// Opaque on purpose: copy it, compare it, hand it back — never do
/// arithmetic on it and never decode it here. The integration slice may
/// re-point this alias at its own id type (any `Copy + Eq` type works).
pub type ObjRef = u64;

/// An opaque packed thread id: who is waiting, and who gets woken.
///
/// Opaque for the same reason as [`ObjRef`].
pub type Waiter = u64;
