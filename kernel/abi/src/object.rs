// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Object type identifiers and rights as a per-type mask of methods (ADR-003).
//!
//! A handle is `(object, type, rights)` (`17-architecture.md` §3.2). The object
//! type set is closed — the 22 types of the §3.2 table — and the identifier byte
//! is wire-stable: a handle moving over a channel never carries a string.
//!
//! Rights are not a generic vocabulary: every method bit belongs to one object
//! type's vocabulary, so a mask built for a `Channel` can never grant a
//! `Process` method and a per-type check fails closed. This mirrors Zircon's
//! `ZX_DEFAULT_<TYPE>_RIGHTS` practice, whose generic `READ`/`WRITE` rights it
//! has marked "to be removed" (§3.2, study `11`). Derivation can only narrow;
//! [`Rights::narrow`] fails closed rather than granting a right the parent did
//! not hold.

/// Closed set of kernel object types (`17-architecture.md` §3.2).
///
/// The wire identifier is the discriminant (`1..=` [`ObjType::COUNT`]); `0` is
/// reserved so that a zeroed byte can never decode as a type.
#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum ObjType {
    /// Address space and handle table owner.
    PROCESS = 1,
    /// Resource and policy tree node; parent of processes and other jobs.
    JOB = 2,
    /// One 1:1 kernel thread.
    THREAD = 3,
    /// Page memory (paged, contiguous, physical, pager-backed, COW children).
    VmObject = 4,
    /// Where a `VmObject` is mapped.
    VMAR = 5,
    /// Message pipe with handle transfer — the control plane.
    CHANNEL = 6,
    /// Asynchronous packet waiting.
    PORT = 7,
    /// Signal object.
    EVENT = 8,
    /// One-shot and periodic timer with slack.
    TIMER = 9,
    /// Wait and wake on a word in shared memory — user-space locks.
    FUTEX = 10,
    /// Rate-paced byte queue for audio and video.
    STREAM = 11,
    /// An IRQ as an object.
    INTERRUPT = 12,
    /// A PCI function.
    PciDevice = 13,
    /// A privileged range.
    RESOURCE = 14,
    /// A DMA domain.
    IOMMU = 15,
    /// A device-side address mapping.
    BTI = 16,
    /// A user-space provider of pages for file-backed and swapped memory.
    PAGER = 17,
    /// Scheduling parameters.
    PROFILE = 18,
    /// A kernel-adopted shared-memory queue (§3.4).
    RING = 19,
    /// Registered fixed-size frames moving between driver, stack and application.
    FrameArena = 20,
    /// Fault reporting endpoint.
    ExceptionPort = 21,
    /// Read-only mapping of per-CPU `sol-diag` binary log rings (ADR-026).
    LOG = 22,
}

/// Number of live object types (`Log` is the highest discriminant).
pub const OBJ_TYPE_COUNT: u8 = 22;

impl ObjType {
    /// The wire identifier of this type (never `0`).
    #[must_use]
    pub const fn id(self) -> u8 {
        self as u8
    }

    /// Decode a wire type identifier; `None` for `0` and anything above
    /// [`OBJ_TYPE_COUNT`], so a corrupted byte never decodes as a type.
    #[must_use]
    pub const fn from_id(id: u8) -> Option<Self> {
        match id {
            1 => Some(Self::PROCESS),
            2 => Some(Self::JOB),
            3 => Some(Self::THREAD),
            4 => Some(Self::VmObject),
            5 => Some(Self::VMAR),
            6 => Some(Self::CHANNEL),
            7 => Some(Self::PORT),
            8 => Some(Self::EVENT),
            9 => Some(Self::TIMER),
            10 => Some(Self::FUTEX),
            11 => Some(Self::STREAM),
            12 => Some(Self::INTERRUPT),
            13 => Some(Self::PciDevice),
            14 => Some(Self::RESOURCE),
            15 => Some(Self::IOMMU),
            16 => Some(Self::BTI),
            17 => Some(Self::PAGER),
            18 => Some(Self::PROFILE),
            19 => Some(Self::RING),
            20 => Some(Self::FrameArena),
            21 => Some(Self::ExceptionPort),
            22 => Some(Self::LOG),
            _ => None,
        }
    }

    /// Stable name for diagnostics and generated tables; never used on the wire.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::PROCESS => "Process",
            Self::JOB => "Job",
            Self::THREAD => "Thread",
            Self::VmObject => "VmObject",
            Self::VMAR => "Vmar",
            Self::CHANNEL => "Channel",
            Self::PORT => "Port",
            Self::EVENT => "Event",
            Self::TIMER => "Timer",
            Self::FUTEX => "Futex",
            Self::STREAM => "Stream",
            Self::INTERRUPT => "Interrupt",
            Self::PciDevice => "PciDevice",
            Self::RESOURCE => "Resource",
            Self::IOMMU => "Iommu",
            Self::BTI => "Bti",
            Self::PAGER => "Pager",
            Self::PROFILE => "Profile",
            Self::RING => "Ring",
            Self::FrameArena => "FrameArena",
            Self::ExceptionPort => "ExceptionPort",
            Self::LOG => "Log",
        }
    }

    /// Every method bit that is legal on a handle of this type.
    ///
    /// The single source of truth for per-type rights: [`Rights::narrow`] and
    /// [`ObjType::valid_rights`] both fail closed against it.
    #[must_use]
    pub const fn vocabulary(self) -> Rights {
        match self {
            Self::PROCESS => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::PROCESS_ENUMERATE.bits()
                    | Rights::PROCESS_CREATE_THREAD.bits()
                    | Rights::PROCESS_TERMINATE.bits(),
            ),
            Self::JOB => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::JOB_CREATE_PROCESS.bits()
                    | Rights::JOB_CREATE_JOB.bits(),
            ),
            Self::THREAD => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::THREAD_START.bits(),
            ),
            Self::VmObject => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::VMO_READ.bits()
                    | Rights::VMO_WRITE.bits()
                    | Rights::VMO_MAP.bits()
                    | Rights::VMO_CHILD.bits(),
            ),
            Self::VMAR => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::VMAR_MAP.bits()
                    | Rights::VMAR_PROTECT.bits(),
            ),
            Self::CHANNEL => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::CHANNEL_SEND.bits()
                    | Rights::CHANNEL_RECEIVE.bits(),
            ),
            Self::PORT => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::PORT_WAIT.bits()
                    | Rights::PORT_QUEUE.bits(),
            ),
            Self::EVENT => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::EVENT_SIGNAL.bits()
                    | Rights::EVENT_WAIT.bits(),
            ),
            Self::TIMER => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::TIMER_SET.bits()
                    | Rights::TIMER_WAIT.bits(),
            ),
            Self::FUTEX => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::FUTEX_WAIT.bits()
                    | Rights::FUTEX_WAKE.bits(),
            ),
            Self::STREAM => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::STREAM_READ.bits()
                    | Rights::STREAM_WRITE.bits()
                    | Rights::STREAM_RATE_SET.bits(),
            ),
            Self::INTERRUPT => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::INTERRUPT_WAIT.bits()
                    | Rights::INTERRUPT_ACK.bits()
                    | Rights::INTERRUPT_BIND.bits(),
            ),
            Self::PciDevice => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::PCI_CONFIG_READ.bits()
                    | Rights::PCI_CONFIG_WRITE.bits(),
            ),
            Self::RESOURCE | Self::IOMMU => {
                // Privileged ranges and DMA domains are governed by derivation
                // in sol-core, not by extra methods of their own.
                Rights::from_bits_retain(
                    Rights::DUPLICATE.bits() | Rights::INSPECT.bits() | Rights::TRANSFER.bits(),
                )
            }
            Self::BTI => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::BTI_PIN.bits(),
            ),
            Self::PAGER => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::PAGER_SUPPLY.bits(),
            ),
            Self::PROFILE => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::PROFILE_APPLY.bits(),
            ),
            Self::RING => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::RING_PUBLISH.bits()
                    | Rights::RING_RETIRE.bits(),
            ),
            Self::FrameArena => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::ARENA_ACQUIRE.bits()
                    | Rights::ARENA_RELEASE.bits(),
            ),
            Self::ExceptionPort => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::EXCP_BIND.bits()
                    | Rights::EXCP_WAIT.bits(),
            ),
            Self::LOG => Rights::from_bits_retain(
                Rights::DUPLICATE.bits()
                    | Rights::INSPECT.bits()
                    | Rights::TRANSFER.bits()
                    | Rights::LOG_READ.bits(),
            ),
        }
    }

    /// The rights a freshly created handle of this type receives.
    ///
    /// Today identical to [`ObjType::vocabulary`] (the Zircon default-rights
    /// model, where creation grants the full default set and only derivation
    /// narrows). If a type ever needs a narrower creation default, give it an
    /// explicit arm here rather than shrinking the vocabulary — the vocabulary
    /// must keep describing everything derivation may still grant.
    #[must_use]
    pub const fn default_rights(self) -> Rights {
        self.vocabulary()
    }

    /// Rights that survive the check: `Some(rights)` iff every bit of `rights`
    /// names a method of this type's vocabulary, else `None`.
    ///
    /// The kernel-side handle table validates every mask it stores through this,
    /// so a mask built for one type can never be smuggled onto another.
    #[must_use]
    pub const fn valid_rights(self, rights: Rights) -> Option<Rights> {
        if self.vocabulary().contains(rights) {
            Some(rights)
        } else {
            None
        }
    }
}

/// A mask of method bits — rights on a handle of one specific object type.
///
/// Bits are globally named but per-type meaningful: [`ObjType::vocabulary`]
/// decides which bits a given type accepts. `union` cannot be used as an
/// identifier (Rust keyword), so the union operation is [`Rights::merge`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Rights(u64);

impl Rights {
    /// No methods at all. A legal but useless mask; derivation of it stays legal.
    pub const EMPTY: Self = Self(0);

    // Handle-lifecycle methods, shared by every type's vocabulary.
    /// May be duplicated (`handle_duplicate`).
    pub const DUPLICATE: Self = Self(1 << 0);
    /// State may be read through diagnostics and introspection.
    pub const INSPECT: Self = Self(1 << 1);
    /// May be transferred over a channel.
    pub const TRANSFER: Self = Self(1 << 2);

    // Process / Job / Thread.
    /// Enumerate the process's threads and children.
    pub const PROCESS_ENUMERATE: Self = Self(1 << 3);
    /// Create a thread in the process (`thread_create`).
    pub const PROCESS_CREATE_THREAD: Self = Self(1 << 4);
    /// Terminate the process.
    pub const PROCESS_TERMINATE: Self = Self(1 << 5);
    /// Start a thread that exists but has not run.
    pub const THREAD_START: Self = Self(1 << 6);
    /// Create a child process in this job (`process_create`).
    pub const JOB_CREATE_PROCESS: Self = Self(1 << 7);
    /// Create a child job in this job (`job_create`).
    pub const JOB_CREATE_JOB: Self = Self(1 << 42);

    // Memory.
    /// Read the `VmObject`'s contents.
    pub const VMO_READ: Self = Self(1 << 8);
    /// Write the `VmObject`'s contents.
    pub const VMO_WRITE: Self = Self(1 << 9);
    /// Map the `VmObject` through a `Vmar`.
    pub const VMO_MAP: Self = Self(1 << 10);
    /// Create copy-on-write children.
    pub const VMO_CHILD: Self = Self(1 << 11);
    /// Map into this address region.
    pub const VMAR_MAP: Self = Self(1 << 12);
    /// Change protection of existing mappings.
    pub const VMAR_PROTECT: Self = Self(1 << 13);

    // Waiting and signalling.
    /// Send on the channel (`channel_send`).
    pub const CHANNEL_SEND: Self = Self(1 << 14);
    /// Receive from the channel (`channel_recv`).
    pub const CHANNEL_RECEIVE: Self = Self(1 << 15);
    /// Wait for packets (`port_wait`).
    pub const PORT_WAIT: Self = Self(1 << 16);
    /// Enqueue a packet.
    pub const PORT_QUEUE: Self = Self(1 << 17);
    /// Assert the signal (`event_signal`).
    pub const EVENT_SIGNAL: Self = Self(1 << 18);
    /// Wait on the signal.
    pub const EVENT_WAIT: Self = Self(1 << 19);
    /// Set or cancel the timer.
    pub const TIMER_SET: Self = Self(1 << 20);
    /// Wait for the timer to fire.
    pub const TIMER_WAIT: Self = Self(1 << 21);

    // Futex.
    /// Block on the futex word (`futex_wait`).
    pub const FUTEX_WAIT: Self = Self(1 << 22);
    /// Wake waiters on the futex word (`futex_wake`).
    pub const FUTEX_WAKE: Self = Self(1 << 23);

    // Stream.
    /// Drain the stream's bytes.
    pub const STREAM_READ: Self = Self(1 << 24);
    /// Fill the stream's bytes.
    pub const STREAM_WRITE: Self = Self(1 << 25);
    /// Change the pacing rate.
    pub const STREAM_RATE_SET: Self = Self(1 << 26);

    // Devices.
    /// Wait for the IRQ.
    pub const INTERRUPT_WAIT: Self = Self(1 << 27);
    /// Acknowledge the IRQ.
    pub const INTERRUPT_ACK: Self = Self(1 << 28);
    /// Bind the IRQ to a port.
    pub const INTERRUPT_BIND: Self = Self(1 << 29);
    /// Read PCI configuration space.
    pub const PCI_CONFIG_READ: Self = Self(1 << 30);
    /// Write PCI configuration space.
    pub const PCI_CONFIG_WRITE: Self = Self(1 << 31);
    /// Pin pages for DMA through this mapping.
    pub const BTI_PIN: Self = Self(1 << 32);

    // Pager, profile, rings, frames, faults, logs.
    /// Supply pages for pager-backed memory.
    pub const PAGER_SUPPLY: Self = Self(1 << 33);
    /// Apply the scheduling parameters to a thread.
    pub const PROFILE_APPLY: Self = Self(1 << 34);
    /// Publish entries as the ring's producer (`§3.4`).
    pub const RING_PUBLISH: Self = Self(1 << 35);
    /// Retire entries as the ring's consumer (`§3.4`).
    pub const RING_RETIRE: Self = Self(1 << 36);
    /// Acquire a frame from the arena.
    pub const ARENA_ACQUIRE: Self = Self(1 << 37);
    /// Return a frame to the arena.
    pub const ARENA_RELEASE: Self = Self(1 << 38);
    /// Bind this exception port to a process or thread.
    pub const EXCP_BIND: Self = Self(1 << 39);
    /// Wait for fault reports.
    pub const EXCP_WAIT: Self = Self(1 << 40);
    /// Drain the per-CPU diag rings (read-only, ADR-026).
    pub const LOG_READ: Self = Self(1 << 41);

    /// Rebuild a mask from raw bits without validation. Per-type acceptance is
    /// [`ObjType::valid_rights`]'s job — the bit set alone carries no type.
    #[must_use]
    pub const fn from_bits_retain(bits: u64) -> Self {
        Self(bits)
    }

    /// The raw bits, for storing in a handle table entry or on the wire.
    #[must_use]
    pub const fn bits(self) -> u64 {
        self.0
    }

    /// True when no method is granted.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// True when every bit of `other` is also in `self`.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Union of two masks of the same type (`union` is a Rust keyword).
    #[must_use]
    pub const fn merge(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Intersection of two masks — the methods granted by both.
    #[must_use]
    pub const fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    /// Derive a child mask: `Some(requested)` only when `requested` is a subset
    /// of `self`, `None` otherwise.
    ///
    /// Fails closed on purpose (§3.2 "deriving can only narrow"): a derivation
    /// that would grant a right the parent does not hold is a bug, not a
    /// clamp-and-continue.
    #[must_use]
    pub const fn narrow(self, requested: Self) -> Option<Self> {
        if self.contains(requested) {
            Some(requested)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_ids_round_trip_and_reject_reserved_zero() {
        for id in 1..=OBJ_TYPE_COUNT {
            let t = ObjType::from_id(id).expect("every id in 1..=COUNT decodes");
            assert_eq!(t.id(), id);
            assert_eq!(t, ObjType::from_id(t.id()).unwrap());
            assert!(!t.name().is_empty());
        }
        assert_eq!(ObjType::from_id(0), None, "zero is reserved");
        assert_eq!(ObjType::from_id(OBJ_TYPE_COUNT + 1), None);
        assert_eq!(ObjType::from_id(u8::MAX), None);
    }

    #[test]
    fn vocabularies_use_only_defined_bits_and_contain_defaults() {
        let defined = [
            Rights::DUPLICATE,
            Rights::INSPECT,
            Rights::TRANSFER,
            Rights::PROCESS_ENUMERATE,
            Rights::PROCESS_CREATE_THREAD,
            Rights::PROCESS_TERMINATE,
            Rights::THREAD_START,
            Rights::JOB_CREATE_PROCESS,
            Rights::JOB_CREATE_JOB,
            Rights::VMO_READ,
            Rights::VMO_WRITE,
            Rights::VMO_MAP,
            Rights::VMO_CHILD,
            Rights::VMAR_MAP,
            Rights::VMAR_PROTECT,
            Rights::CHANNEL_SEND,
            Rights::CHANNEL_RECEIVE,
            Rights::PORT_WAIT,
            Rights::PORT_QUEUE,
            Rights::EVENT_SIGNAL,
            Rights::EVENT_WAIT,
            Rights::TIMER_SET,
            Rights::TIMER_WAIT,
            Rights::FUTEX_WAIT,
            Rights::FUTEX_WAKE,
            Rights::STREAM_READ,
            Rights::STREAM_WRITE,
            Rights::STREAM_RATE_SET,
            Rights::INTERRUPT_WAIT,
            Rights::INTERRUPT_ACK,
            Rights::INTERRUPT_BIND,
            Rights::PCI_CONFIG_READ,
            Rights::PCI_CONFIG_WRITE,
            Rights::BTI_PIN,
            Rights::PAGER_SUPPLY,
            Rights::PROFILE_APPLY,
            Rights::RING_PUBLISH,
            Rights::RING_RETIRE,
            Rights::ARENA_ACQUIRE,
            Rights::ARENA_RELEASE,
            Rights::EXCP_BIND,
            Rights::EXCP_WAIT,
            Rights::LOG_READ,
        ];
        let mut defined_mask = Rights::EMPTY;
        for r in defined {
            defined_mask = defined_mask.merge(r);
        }
        for id in 1..=OBJ_TYPE_COUNT {
            let t = ObjType::from_id(id).unwrap();
            let vocab = t.vocabulary();
            assert!(
                defined_mask.contains(vocab),
                "{}: vocabulary carries an undefined bit",
                t.name()
            );
            assert!(
                t.default_rights().contains(t.vocabulary())
                    && t.vocabulary().contains(t.default_rights()),
                "{}: default rights must equal the vocabulary exactly",
                t.name()
            );
            assert_eq!(
                t.valid_rights(t.default_rights()),
                Some(t.default_rights()),
                "{}: the creation default must pass per-type validation",
                t.name()
            );
        }
    }

    #[test]
    fn cross_type_masks_fail_validation() {
        // A mask built for a Channel must never validate as a Process.
        let channel_mask = ObjType::CHANNEL.vocabulary();
        assert_eq!(ObjType::PROCESS.valid_rights(channel_mask), None);
        assert_eq!(ObjType::PORT.valid_rights(Rights::CHANNEL_SEND), None);

        // Each type accepts its own vocabulary and any subset of it.
        for id in 1..=OBJ_TYPE_COUNT {
            let t = ObjType::from_id(id).unwrap();
            assert_eq!(t.valid_rights(t.vocabulary()), Some(t.vocabulary()));
            assert_eq!(t.valid_rights(Rights::EMPTY), Some(Rights::EMPTY));
        }
    }

    #[test]
    fn narrow_only_shrinks_and_fails_closed() {
        let parent = ObjType::CHANNEL.vocabulary();

        // Narrowing to a subset succeeds and yields exactly the request.
        let keep = Rights::CHANNEL_SEND.merge(Rights::TRANSFER);
        assert_eq!(parent.narrow(keep), Some(keep));
        assert_eq!(parent.narrow(Rights::EMPTY), Some(Rights::EMPTY));
        assert_eq!(parent.narrow(parent), Some(parent));

        // Requesting anything the parent lacks must refuse, never clamp.
        assert_eq!(Rights::CHANNEL_SEND.narrow(parent), None);
        assert_eq!(Rights::EMPTY.narrow(Rights::CHANNEL_SEND), None);

        // Narrow twice in a row (a child of a child) stays monotone: the result
        // is always a subset of the intermediate parent.
        let child = parent.narrow(keep).unwrap();
        let grandchild_request = keep.intersection(Rights::TRANSFER);
        assert_eq!(child.narrow(grandchild_request), Some(grandchild_request));
        assert!(child.contains(grandchild_request));
    }

    #[test]
    fn union_and_intersection_behave_as_bit_sets() {
        let a = Rights::CHANNEL_SEND;
        let b = Rights::CHANNEL_RECEIVE.merge(Rights::TRANSFER);
        let merged = a.merge(b);
        assert!(merged.contains(a) && merged.contains(b));
        assert_eq!(merged.bits(), a.bits() | b.bits());

        let inter = merged.intersection(a);
        assert_eq!(inter, a);
        assert!(merged.intersection(Rights::DUPLICATE).is_empty());
        assert!(a.merge(Rights::EMPTY) == a);
        assert!(a.intersection(Rights::EMPTY).is_empty());
    }

    #[test]
    fn duplicate_is_granted_by_every_type() {
        // handle_duplicate must be expressible on every object type; if a new
        // type forgets the DUPLICATE bit, duplication silently breaks for it.
        for id in 1..=OBJ_TYPE_COUNT {
            let t = ObjType::from_id(id).unwrap();
            assert!(
                t.vocabulary().contains(Rights::DUPLICATE),
                "{}: vocabulary must include DUPLICATE",
                t.name()
            );
            assert_eq!(t.valid_rights(Rights::DUPLICATE), Some(Rights::DUPLICATE));
        }
    }
}
