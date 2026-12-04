// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Ports: bounded packet queues and the observer bindings that feed them
//! (M1 1.3, first slice).
//!
//! A port is the kernel's one waiting primitive (`17-architecture.md` §3.2:
//! "waiting: asynchronous packets"). A thread that wants to know about several
//! things at once binds each of them to a port and blocks on the port alone;
//! every event reaches it as a [`Packet`] in FIFO order. Nothing is delivered
//! to a component asynchronously (§3.7) — a packet sits in the queue until a
//! `port_wait` drains it.
//!
//! Two halves, stored on two different kernel objects:
//!
//! - [`PacketQueue`] lives on the port. Bounded like every queue, so a storm
//!   of signals is a local `RESOURCE_RING_FULL`, never unbounded kernel
//!   memory.
//! - [`ObserverSet`] lives on each *waitable source* (an event, a channel
//!   end, later a ring): the list of `(port, key, trigger)` bindings armed on
//!   it. Keeping the bindings on the source is what lets a signal change find
//!   its observers without walking every port in the kernel.
//!
//! When a source's signals change, the kernel hands the old and the new mask
//! to [`ObserverSet::on_signals`]; an observer fires exactly when its trigger
//! was not satisfied before the change and is afterwards — re-asserting a
//! signal already asserted is not an edge. A one-shot observer leaves the set
//! as it fires (Zircon's `zx_object_wait_async` rule, `11` §3.4); a
//! persistent one stays armed.
//!
//! Cancellation is a status, never an error (ADR-026): a binding withdrawn by
//! `port_cancel`, displaced by a new binding on the same key, or orphaned by
//! its source's death delivers a [`PacketStatus::Cancelled`] packet, so a
//! thread blocked on the port always wakes and always learns why.
//!
//! Status: M1 1.3 first slice (`docs/plan/21-roadmap.md`).

use core::result::Result;
use sol_abi::{ARGUMENT_INVALID_FIELD, RESOURCE_QUOTA_EXHAUSTED, RESOURCE_RING_FULL, SolError};

use super::{ObjRef, arena::Arena};

/// Zero-based operand ordinal of `trigger` in
/// `port_bind(source, port, key, trigger)` — the `detail` of the refusal.
pub const TRIGGER_FIELD: u32 = 3;

/// The packet's one chain.
const PACKETS: usize = 0;

/// How a packet reached the port.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PacketStatus {
    /// A source's signals satisfied an armed observer's trigger.
    Signalled,
    /// The binding was withdrawn, displaced, or its source died.
    Cancelled,
    /// Queued by a user-space `port_queue`.
    User,
}

/// One queued event: which binding it belongs to, and what happened.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Packet {
    /// The key the observer was armed with — the caller's own name for the
    /// binding, so one port can multiplex many sources.
    pub key: u64,
    /// The source's signals at the moment the packet was queued.
    pub signals: u32,
    /// How the packet reached the port.
    pub status: PacketStatus,
}

impl Packet {
    /// A packet from an observer whose trigger was satisfied.
    #[must_use]
    pub const fn signalled(key: u64, signals: u32) -> Self {
        Self {
            key,
            signals,
            status: PacketStatus::Signalled,
        }
    }

    /// A packet telling the waiter its binding is gone.
    #[must_use]
    pub const fn cancelled(key: u64, signals: u32) -> Self {
        Self {
            key,
            signals,
            status: PacketStatus::Cancelled,
        }
    }

    /// A packet a user-space `port_queue` placed on its own port.
    #[must_use]
    pub const fn user(key: u64, signals: u32) -> Self {
        Self {
            key,
            signals,
            status: PacketStatus::User,
        }
    }
}

/// A bounded FIFO of packets, owned by one port.
#[derive(Clone, Copy)]
pub struct PacketQueue<const N: usize> {
    chain: Arena<Packet, N, 1>,
}

impl<const N: usize> PacketQueue<N> {
    /// An empty queue.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            chain: Arena::new(),
        }
    }

    /// Queue `packet` as the newest.
    ///
    /// # Errors
    ///
    /// `RESOURCE_RING_FULL` with the capacity in `detail` when the port's
    /// `N` packets are all waiting: a port is bounded like every queue, so
    /// signalling faster than the waiter drains is a local refusal.
    pub fn push(&mut self, packet: Packet) -> Result<(), SolError> {
        let slot = self
            .chain
            .alloc(packet)
            .map_err(|_| RESOURCE_RING_FULL.with_detail(N as u32))?;
        self.chain.push_back(PACKETS, slot);
        Ok(())
    }

    /// Take the oldest packet.
    pub fn pop(&mut self) -> Option<Packet> {
        self.chain.pop_front(PACKETS)
    }

    /// Packets waiting.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.chain.len(PACKETS)
    }

    /// Whether no packet is waiting.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Walk the queue oldest to newest without taking anything: a
    /// diagnostic's view.
    pub fn iter(&self) -> impl Iterator<Item = Packet> + '_ {
        self.chain.iter(PACKETS).copied()
    }
}

impl<const N: usize> Default for PacketQueue<N> {
    fn default() -> Self {
        Self::new()
    }
}

/// One binding of a source's signals to a port.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Observer {
    /// The port the packet goes to.
    pub port: ObjRef,
    /// The caller's name for the binding, carried in every packet.
    pub key: u64,
    /// The signals that must all be asserted for this observer to fire.
    pub trigger: u32,
    /// `true` to stay armed after firing; `false` to fire once.
    pub persistent: bool,
}

/// The observers a call took out of an [`ObserverSet`], by value: what
/// fired, or what was withdrawn.
///
/// Returned by value rather than through a callback on purpose — the set
/// lives inside a kernel object, and the caller needs the kernel itself
/// (`&mut`) to queue the packets, so the borrow of the set must end first.
#[derive(Clone, Copy)]
pub struct FireReport<const N: usize> {
    fired: [Option<Observer>; N],
    len: u32,
}

impl<const N: usize> FireReport<N> {
    /// No observers.
    const EMPTY: Self = Self {
        fired: [None; N],
        len: 0,
    };

    /// The observers, in the order the set held them.
    pub fn iter(&self) -> impl Iterator<Item = Observer> + '_ {
        self.fired[..self.len as usize].iter().flatten().copied()
    }

    /// How many observers.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len as usize
    }

    /// Whether there are none.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Append one observer; the set never holds more than `N`, so the
    /// report of one call can never overflow.
    fn push(&mut self, observer: Observer) {
        if (self.len as usize) < N {
            self.fired[self.len as usize] = Some(observer);
            self.len += 1;
        }
    }
}

/// The bindings armed on one waitable source: a set of at most `N` observers.
#[derive(Clone, Copy)]
pub struct ObserverSet<const N: usize> {
    slots: [Option<Observer>; N],
}

impl<const N: usize> ObserverSet<N> {
    /// A source nothing is waiting on.
    #[must_use]
    pub const fn new() -> Self {
        Self { slots: [None; N] }
    }

    /// Arm an observer: queue a packet on `port` under `key` when the
    /// source's signals come to satisfy `trigger`.
    ///
    /// Arming a `(port, key)` that is already armed cancels the old binding
    /// and returns it — the caller queues a `Cancelled` packet for it, so a
    /// key is never tracked twice. A zero trigger is refused
    /// (`ARGUMENT_INVALID_FIELD`, `detail` = [`TRIGGER_FIELD`]): it would be
    /// satisfied by every state and fire on the next change of anything. A
    /// full set is refused with `RESOURCE_QUOTA_EXHAUSTED`.
    pub fn arm(
        &mut self,
        port: ObjRef,
        key: u64,
        trigger: u32,
        persistent: bool,
    ) -> Result<Option<Observer>, SolError> {
        if trigger == 0 {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(TRIGGER_FIELD));
        }
        let observer = Observer {
            port,
            key,
            trigger,
            persistent,
        };
        if let Some(slot) = self.slot_of(port, key) {
            return Ok(self.slots[slot].replace(observer));
        }
        for slot in &mut self.slots {
            if slot.is_none() {
                *slot = Some(observer);
                return Ok(None);
            }
        }
        Err(RESOURCE_QUOTA_EXHAUSTED.with_detail(N as u32))
    }

    /// Withdraw the binding `(port, key)` — the `port_cancel` syscall.
    /// `None` when no such binding is armed.
    pub fn cancel(&mut self, port: ObjRef, key: u64) -> Option<Observer> {
        self.slot_of(port, key)
            .and_then(|slot| self.slots[slot].take())
    }

    /// Whether `(port, key)` is armed here.
    #[must_use]
    pub fn contains(&self, port: ObjRef, key: u64) -> bool {
        self.slot_of(port, key).is_some()
    }

    /// Bindings armed here.
    #[must_use]
    pub fn len(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    /// Whether nothing is armed here.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.iter().all(Option::is_none)
    }

    /// The source's signals moved from `old` to `new`: return every observer
    /// whose trigger this change brought into satisfaction.
    ///
    /// One-shot observers leave the set as they fire; persistent ones stay.
    /// An observer whose trigger was already satisfied before does not fire
    /// again — a change is an edge, not a level.
    pub fn on_signals(&mut self, old: u32, new: u32) -> FireReport<N> {
        let mut report = FireReport::EMPTY;
        for slot in &mut self.slots {
            if let Some(observer) = *slot
                && observer.trigger & new == observer.trigger
                && observer.trigger & old != observer.trigger
            {
                report.push(observer);
                if !observer.persistent {
                    *slot = None;
                }
            }
        }
        report
    }

    /// The source is dying: take every binding still armed here. The caller
    /// queues a `Cancelled` packet for each — nothing can fire any more.
    pub fn take_all(&mut self) -> FireReport<N> {
        let mut report = FireReport::EMPTY;
        for slot in &mut self.slots {
            if let Some(observer) = slot.take() {
                report.push(observer);
            }
        }
        report
    }

    /// The port `port` is dying: forget its bindings. No packet is owed —
    /// the port that would have received it no longer exists.
    pub fn remove_port(&mut self, port: ObjRef) -> FireReport<N> {
        let mut report = FireReport::EMPTY;
        for slot in &mut self.slots {
            if slot.is_some_and(|observer| observer.port == port) {
                report.push(slot.take().expect("just checked: the slot is set"));
            }
        }
        report
    }

    /// The slot index of the armed `(port, key)`.
    fn slot_of(&self, port: ObjRef, key: u64) -> Option<usize> {
        self.slots
            .iter()
            .position(|slot| slot.is_some_and(|o| o.port == port && o.key == key))
    }
}

impl<const N: usize> Default for ObserverSet<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sol_abi::DOMAIN_ARGUMENT;
    use std::vec::Vec;

    const PORT: ObjRef = 0x1000;
    const OTHER_PORT: ObjRef = 0x2000;

    /// The observers a report holds, as `(port, key)` pairs.
    fn bindings(report: &FireReport<4>) -> Vec<(ObjRef, u64)> {
        report.iter().map(|o| (o.port, o.key)).collect::<Vec<_>>()
    }

    #[test]
    fn packets_leave_in_the_order_they_arrived_and_a_full_port_refuses() {
        let mut queue = PacketQueue::<2>::new();
        assert!(queue.is_empty());
        queue.push(Packet::user(1, 0)).expect("room");
        queue.push(Packet::signalled(2, 0b10)).expect("room");

        let err = queue
            .push(Packet::user(3, 0))
            .expect_err("two slots, three packets");
        assert_eq!(err, RESOURCE_RING_FULL.with_detail(2));
        assert_eq!(queue.len(), 2, "the refusal queued nothing");

        assert_eq!(queue.pop(), Some(Packet::user(1, 0)));
        assert_eq!(queue.pop(), Some(Packet::signalled(2, 0b10)));
        assert!(queue.pop().is_none());
    }

    #[test]
    fn packet_constructors_name_how_the_packet_arrived() {
        assert_eq!(Packet::signalled(4, 9).status, PacketStatus::Signalled);
        assert_eq!(Packet::cancelled(4, 9).status, PacketStatus::Cancelled);
        assert_eq!(Packet::user(4, 9).status, PacketStatus::User);
        // The key and signals travel unchanged whichever way it came.
        for packet in [
            Packet::signalled(4, 9),
            Packet::cancelled(4, 9),
            Packet::user(4, 9),
        ] {
            assert_eq!((packet.key, packet.signals), (4, 9));
        }
    }

    #[test]
    fn arming_the_same_key_on_the_same_port_displaces_the_old_binding() {
        let mut set = ObserverSet::<4>::new();
        assert_eq!(set.arm(PORT, 7, 0b1, false), Ok(None));
        assert_eq!(
            set.arm(OTHER_PORT, 7, 0b10, false),
            Ok(None),
            "another port may reuse the key"
        );
        assert_eq!(
            set.arm(PORT, 8, 0b100, false),
            Ok(None),
            "another key on the same port"
        );

        // Same port, same key: the old binding is handed back for its
        // Cancelled packet, and only the new trigger remains armed.
        let displaced = set
            .arm(PORT, 7, 0b1000, true)
            .expect("the set has room")
            .expect("the key was armed");
        assert_eq!(displaced.port, PORT);
        assert_eq!(displaced.trigger, 0b1);
        assert_eq!(set.len(), 3, "a displaced binding is replaced, not added");
        let armed = set.cancel(PORT, 7).expect("still armed");
        assert_eq!(armed.trigger, 0b1000);
        assert!(armed.persistent);
    }

    #[test]
    fn a_zero_trigger_and_a_full_set_are_refused() {
        let mut set = ObserverSet::<2>::new();
        let err = set.arm(PORT, 1, 0, false).expect_err("a zero trigger");
        assert_eq!(err.domain, DOMAIN_ARGUMENT);
        assert_eq!(err, ARGUMENT_INVALID_FIELD.with_detail(TRIGGER_FIELD));

        set.arm(PORT, 1, 0b1, false).expect("first");
        set.arm(PORT, 2, 0b10, false).expect("second");
        let err = set.arm(PORT, 3, 0b100, false).expect_err("third of two");
        assert_eq!(err, RESOURCE_QUOTA_EXHAUSTED.with_detail(2));
        assert!(!set.contains(PORT, 3));

        // Re-arming an existing key needs no new slot.
        assert!(set.arm(PORT, 2, 0b1000, false).expect("fits").is_some());
    }

    #[test]
    fn observers_fire_only_when_their_trigger_becomes_satisfied() {
        let mut set = ObserverSet::<4>::new();
        set.arm(PORT, 1, 0b001, false).expect("fits");
        set.arm(PORT, 2, 0b110, false).expect("fits");

        // 000 -> 100: neither trigger (001, 110) is satisfied.
        assert!(set.on_signals(0b000, 0b100).is_empty());
        // 100 -> 101: the first observer's trigger is now fully asserted.
        assert_eq!(bindings(&set.on_signals(0b100, 0b101)), [(PORT, 1)]);
        assert!(
            !set.contains(PORT, 1),
            "a one-shot observer leaves as it fires"
        );
        // 101 -> 111: the second trigger (110) becomes satisfied.
        assert_eq!(bindings(&set.on_signals(0b101, 0b111)), [(PORT, 2)]);
        assert!(set.is_empty());
    }

    #[test]
    fn a_signal_already_satisfied_is_a_level_not_an_edge() {
        let mut set = ObserverSet::<4>::new();
        set.arm(PORT, 1, 0b10, false).expect("fits");

        // The trigger is satisfied on both sides of this change: the bit
        // that moved is not one the observer is waiting for, so nothing
        // fires — re-asserting is not an edge.
        assert!(set.on_signals(0b010, 0b011).is_empty());
        assert!(set.contains(PORT, 1), "not fired, so still armed");

        // Unsatisfied before, satisfied after: that is the edge.
        assert_eq!(bindings(&set.on_signals(0b001, 0b011)), [(PORT, 1)]);
    }

    #[test]
    fn one_shot_observers_fire_once_and_persistent_ones_rearm() {
        let mut set = ObserverSet::<4>::new();
        set.arm(PORT, 0x11, 0b1, false).expect("fits");
        set.arm(PORT, 0x22, 0b1, true).expect("fits");

        // Rising edge: both fire.
        let report = set.on_signals(0b0, 0b1);
        assert_eq!(bindings(&report), [(PORT, 0x11), (PORT, 0x22)]);
        // Falling and rising again: only the persistent one is left to fire.
        assert!(set.on_signals(0b1, 0b0).is_empty());
        assert_eq!(bindings(&set.on_signals(0b0, 0b1)), [(PORT, 0x22)]);
        assert_eq!(set.len(), 1, "only the persistent binding remains");
    }

    #[test]
    fn cancel_withdraws_an_armed_binding_and_says_when_there_is_none() {
        let mut set = ObserverSet::<4>::new();
        assert!(set.cancel(PORT, 1).is_none(), "nothing was armed");

        set.arm(PORT, 1, 0b1, false).expect("fits");
        let withdrawn = set.cancel(PORT, 1).expect("armed");
        assert_eq!((withdrawn.port, withdrawn.key), (PORT, 1));
        assert!(set.is_empty());
        // A second cancel of the same key finds nothing: the caller learns
        // it was already gone and queues no second packet.
        assert!(set.cancel(PORT, 1).is_none());
        // Another port's binding with the same key is untouched.
        set.arm(OTHER_PORT, 1, 0b1, false).expect("fits");
        assert!(set.cancel(PORT, 1).is_none());
        assert!(set.contains(OTHER_PORT, 1));
    }

    #[test]
    fn a_dying_source_hands_back_every_binding_still_armed() {
        let mut set = ObserverSet::<4>::new();
        set.arm(PORT, 1, 0b1, false).expect("fits");
        set.arm(OTHER_PORT, 2, 0b10, true).expect("fits");
        // This one fired earlier and already left the set.
        set.arm(PORT, 3, 0b100, false).expect("fits");
        assert_eq!(set.on_signals(0, 0b100).len(), 1);

        let report = set.take_all();
        let mut taken = bindings(&report);
        taken.sort_unstable();
        assert_eq!(
            taken,
            [(PORT, 1), (OTHER_PORT, 2)],
            "every binding still armed, fired ones excluded"
        );
        assert!(set.is_empty());
        assert!(set.take_all().is_empty(), "a second take finds nothing");
    }

    #[test]
    fn a_dying_port_is_detached_from_the_source() {
        let mut set = ObserverSet::<4>::new();
        set.arm(PORT, 1, 0b1, false).expect("fits");
        set.arm(OTHER_PORT, 2, 0b10, false).expect("fits");
        set.arm(PORT, 3, 0b100, true).expect("fits");

        assert_eq!(bindings(&set.remove_port(PORT)), [(PORT, 1), (PORT, 3)]);
        assert_eq!(set.len(), 1, "the other port's binding survives");
        assert!(set.contains(OTHER_PORT, 2));
        // Afterwards the gone port's key is free to arm again.
        assert_eq!(set.arm(PORT, 1, 0b1000, false), Ok(None));
    }
}
