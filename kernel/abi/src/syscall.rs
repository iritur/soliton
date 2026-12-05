// SPDX-License-Identifier: Apache-2.0 OR MIT
//! The syscall surface declared once, in a declarative macro (§3.3 "the
//! syscall surface is an artefact").
//!
//! Every syscall row below carries, in one place: its stable wire id, its
//! handle-ownership class (`&Handle` borrowed / `Handle` consumed /
//! `&mut Handle` produced — §3.3 rule one, enforced by the future dispatcher's
//! signature), the rights each call needs (cross-checked against the
//! per-type vocabularies of [`crate::object`] at table construction), and
//! either the ring operation that replaces it on the hot path or the reason
//! it must exist (§3.3 / F A24). From this one declaration the macro generates
//! the per-syscall modules, the const reference table, and the docs table.
//!
//! The declaration lives exactly here and exactly once: `sol_syscall!` is
//! exported for that single site (its expansion leans on file-local helper
//! macros), and wire ids are dense `1..=SYSCALL_COUNT`, append-only.

use crate::object::{ObjType, Rights};

/// How the call changes the caller's handle state — one class per syscall,
/// describing its handle-bearing *result* (§3.3: "handle ownership is in the
/// type" — per-operand borrow/consume/produce is spelled in the signature
/// itself, so a call that borrows one handle and produces another
/// (`channel_recv`, `handle_duplicate`, `thread_create`, `process_create`)
/// classifies as `Produced`, the handle-bearing result, and its borrowed
/// input stays a `&Handle` operand checked through `requirements`).
#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ownership {
    /// `&Handle`: the call reads handle operands and writes none.
    Borrowed,
    /// `Handle` by value: the call consumes it; the value is dead afterwards
    /// (a generation-carrying value can never name a new object, §3.3).
    Consumed,
    /// `&mut Handle` out-params: the call writes at least one kernel-produced
    /// handle into the caller's slot (`channel_create`, `handle_duplicate`,
    /// `thread_create`, `process_create`, `channel_recv`).
    Produced,
    /// The call has no handle operand (`thread_exit` acts on the caller).
    NoHandle,
}

/// Why a syscall survives ADR-004, in one field: either a ring operation
/// replaces it on the hot path, or the text states why it must exist.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RingNote {
    /// On the data path this syscall is replaced by the named ring operation.
    Replaced(&'static str),
    /// No ring replaces it; the text is the reason it must exist.
    Required(&'static str),
}

/// One rights precondition of a syscall.
///
/// [`RightsRequirement::On`] names the object type and is checked against that
/// type's vocabulary *at table construction* (a rights expression wider than
/// the vocabulary fails to compile); [`RightsRequirement::Any`] applies to a
/// handle operand of whatever type it carries (e.g. `DUPLICATE` on
/// `handle_duplicate`'s source, `TRANSFER` on channel-transferred handles).
///
/// The variants are `#[non_exhaustive]`: requirements may only be minted
/// through [`RightsRequirement::on`] / [`RightsRequirement::any`], the two
/// checked constructors — raw construction from outside this crate would
/// bypass the compile-time vocabulary cross-check and the empty-mask refusal,
/// and dispatch would then trust an unchecked mask.
#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RightsRequirement {
    /// The operand handle, of any type, must carry these rights.
    Any(Rights),
    /// A handle of exactly this type must carry these rights.
    On(ObjType, Rights),
}

impl RightsRequirement {
    /// Requirement on a specific type; compile-time cross-check against the
    /// per-type vocabulary so a syscall can never declare rights the type
    /// does not define.
    ///
    /// # Panics
    ///
    /// Panics (also at const-evaluation time, where the syscall table is
    /// built) if `rights` exceeds `ty`'s vocabulary.
    #[must_use]
    pub const fn on(ty: ObjType, rights: Rights) -> Self {
        if ty.vocabulary().contains(rights) {
            Self::On(ty, rights)
        } else {
            panic!("syscall rights exceed the object type's vocabulary");
        }
    }

    /// Requirement on an operand of any type (checked at dispatch against the
    /// handle's own rights and type vocabulary).
    ///
    /// # Panics
    ///
    /// Panics (also at const-evaluation time) on [`Rights::EMPTY`]: a
    /// requirement that demands nothing is a declaration bug — it would
    /// vacuously pass every dispatch, so it fails closed here instead.
    #[must_use]
    pub const fn any(rights: Rights) -> Self {
        if rights.is_empty() {
            panic!("RightsRequirement::any: an empty rights mask is a vacuous requirement");
        }
        Self::Any(rights)
    }

    /// The dispatcher's check: does a handle of type `ty` with `rights`
    /// satisfy this requirement?
    ///
    /// Fails closed (§3.2, §3.3): first the handle's own rights must be
    /// within its type's vocabulary — a mask carrying cross-type or undefined
    /// bits is corrupt input, and corrupt input never passes dispatch, not
    /// even when the required bit happens to be set. A raw-constructed
    /// `Any(Rights::EMPTY)` (unmintable through [`RightsRequirement::any`])
    /// also fails, so there is no vacuously-true requirement at all.
    /// (Discriminant compare: derived `PartialEq` is not const.)
    #[must_use]
    pub const fn satisfied_by(self, ty: ObjType, rights: Rights) -> bool {
        if ty.valid_rights(rights).is_none() {
            return false;
        }
        match self {
            Self::Any(required) => !required.is_empty() && rights.contains(required),
            Self::On(required_ty, required) => {
                ty as u8 == required_ty as u8 && rights.contains(required)
            }
        }
    }
}

/// One row of the generated reference table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SyscallInfo {
    /// Stable wire id, dense `1..=SYSCALL_COUNT`, append-only.
    pub id: u32,
    /// The declaration name (`handle_close`).
    pub name: &'static str,
    /// The signature as the dispatcher and wrappers will spell it.
    pub signature: &'static str,
    /// §3.3 handle-ownership class of the call.
    pub ownership: Ownership,
    /// Rights the call needs, per [`RightsRequirement`].
    pub requirements: &'static [RightsRequirement],
    /// Ring replacement or existence rationale (§3.3 / F A24).
    pub note: RingNote,
    /// The declaration's doc comment.
    pub doc: &'static str,
}

/// Map the `ring:` kind ident of a declaration row to its [`RingNote`]
/// variant. File-local: only the `sol_syscall!` expansion uses it.
macro_rules! ring_variant {
    (required) => {
        RingNote::Required
    };
    (replaced) => {
        RingNote::Replaced
    };
}

/// Count declaration rows. File-local: only the `sol_syscall!` expansion
/// uses it.
macro_rules! sol_syscall_count {
    () => {
        0usize
    };
    ($head:ident $(, $rest:ident)*) => {
        1usize + sol_syscall_count!($($rest),*)
    };
}

/// Render one declaration row's rights as a single-line docs cell. File-local:
/// only the `sol_syscall!` expansion uses it. Each requirement is stringified
/// individually (single-line in the declaration), so the cell never carries a
/// line break no matter how the declaration is formatted.
macro_rules! rights_cell {
    [] => {
        "&[]"
    };
    [$head:expr $(, $tail:expr)* $(,)?] => {
        concat!("&[", stringify!($head) $(, ", ", stringify!($tail))*, "]")
    };
}

/// Declare the syscall surface once (§3.3). Rows are
/// `name { id, doc, signature, ownership, rights, ring }` where `rights` is a
/// comma list of [`RightsRequirement`] expressions; expansion emits one module
/// per syscall, the const reference table, and the docs table.
///
/// Requirements are captured one expression each (never one whole slice
/// expression) so the docs cell is a deterministic single line: `stringify!`
/// of a multi-element expression preserves whatever line breaks its source
/// text has.
///
/// Intended to be invoked exactly once, in this module: the expansion refers
/// to file-local helper macros.
#[macro_export]
macro_rules! sol_syscall {
    ( $( $name:ident {
        id: $id:literal,
        doc: $doc:literal,
        signature: $sig:literal,
        ownership: $own:ident,
        rights: [ $($req:expr),* $(,)? ],
        ring: $kind:ident($rtext:literal),
    } ),* $(,)? ) => {
        $(
            #[doc = $doc]
            pub mod $name {
                use super::{Ownership, SyscallInfo};

                /// Stable wire id (dense, append-only).
                pub const ID: u32 = $id;
                /// Declaration name.
                pub const NAME: &'static str = stringify!($name);
                /// §3.3 handle-ownership class.
                pub const OWNERSHIP: Ownership = Ownership::$own;
                /// This syscall's row of the reference table.
                #[must_use]
                pub const fn info() -> SyscallInfo {
                    super::TABLE[(ID - 1) as usize]
                }
            }
        )*
        /// Number of declared syscalls.
        pub const SYSCALL_COUNT: usize = sol_syscall_count!($($name),*);
        /// The reference table, generated from the one declaration.
        pub const TABLE: [SyscallInfo; SYSCALL_COUNT] = [ $(
            SyscallInfo {
                id: $id,
                name: stringify!($name),
                signature: $sig,
                ownership: Ownership::$own,
                requirements: &[ $($req),* ],
                note: ring_variant!($kind)($rtext),
                doc: $doc,
            },
        )* ];
        /// The docs table, generated from the same declaration: one markdown
        /// row per syscall, for `docs/` and tooling to include verbatim.
        pub const REFERENCE_MD: &'static str = concat!(
            "| id | syscall | signature | ownership | required rights | hot path |\n",
            "|----|---------|-----------|-----------|-----------------|----------|\n",
            $( "| ", stringify!($id),
               " | `", stringify!($name), "`",
               " | ", $sig,
               " | ", stringify!($own),
               " | ", rights_cell![$($req),*],
               " | ", stringify!($kind), ": ", $rtext, " |\n", )*
        );
    };
}

// The declaration is kept hand-formatted (one rights expression per line) so
// that `stringify!` renders single-line cells into REFERENCE_MD.
#[rustfmt::skip]
sol_syscall! {
    handle_close {
        id: 1,
        doc: "Close a handle, releasing its kernel reference. The handle value \
              is dead afterwards and can never name a new object (§3.3).",
        signature: "handle_close(h: Handle) -> SolError",
        ownership: Consumed,
        rights: [],
        ring: required("handle lifecycle is control-plane work: rare, \
              correctness-sensitive, and not a data path"),
    },
    handle_duplicate {
        id: 2,
        doc: "Duplicate a handle into a child handle; rights can only narrow \
              (§3.2), and the child is revoked with its ancestor.",
        signature: "handle_duplicate(src: &Handle, out: &mut Handle) -> SolError",
        ownership: Produced,
        rights: [RightsRequirement::any(Rights::DUPLICATE)],
        ring: required("lifecycle op preceding every transfer; the derived \
              child is how narrowed rights propagate"),
    },
    process_create {
        id: 3,
        doc: "Create a process in a job; the kernel returns the process \
              handle and the root VMAR of its fresh address space.",
        signature: "process_create(job: &Handle, out_process: &mut Handle, \
              out_vmar: &mut Handle) -> SolError",
        ownership: Produced,
        rights: [RightsRequirement::on(ObjType::JOB, Rights::JOB_CREATE_PROCESS)],
        ring: required("component start is one-shot control-plane work"),
    },
    thread_create {
        id: 4,
        doc: "Create a 1:1 kernel thread in a process, not yet running.",
        signature: "thread_create(process: &Handle, out: &mut Handle) -> SolError",
        ownership: Produced,
        rights: [RightsRequirement::on(ObjType::PROCESS, Rights::PROCESS_CREATE_THREAD)],
        ring: required("thread start is control-plane work"),
    },
    thread_exit {
        id: 5,
        doc: "Exit the calling thread with a result code. No handle operand.",
        signature: "thread_exit(code: u64) -> SolError",
        ownership: NoHandle,
        rights: [],
        ring: required("teardown of the calling thread itself; there is no \
              object operand and no data path"),
    },
    channel_create {
        id: 6,
        doc: "Create the control-plane message pipe with handle transfer.",
        signature: "channel_create(out: &mut Handle) -> SolError",
        ownership: Produced,
        rights: [],
        ring: required("creates the control-plane transport itself; the data \
              path is the Ring the component registers afterwards (§3.4)"),
    },
    channel_send {
        id: 7,
        doc: "Send a control message on a channel, possibly carrying \
              handles; every transferred handle needs TRANSFER.",
        signature: "channel_send(channel: &Handle, msg: MsgRef) -> SolError",
        ownership: Borrowed,
        rights: [RightsRequirement::on(ObjType::CHANNEL, Rights::CHANNEL_SEND), RightsRequirement::any(Rights::TRANSFER)],
        ring: replaced("bulk data moves over a registered Ring publish \
              (RING_PUBLISH); this syscall stays for control messages that \
              carry handles, which a data ring must not touch (ADR-004: a \
              ring operates only on handles its owner already holds)"),
    },
    channel_recv {
        id: 8,
        doc: "Receive a control message, writing a transferred handle into \
              the caller's slot.",
        signature: "channel_recv(channel: &Handle, out: &mut Handle) -> SolError",
        ownership: Produced,
        rights: [RightsRequirement::on(ObjType::CHANNEL, Rights::CHANNEL_RECEIVE)],
        ring: replaced("data-path consumption is Ring retire (RING_RETIRE); \
              this syscall keeps control messages that move handles"),
    },
    port_wait {
        id: 9,
        doc: "Block for a packet on a port, with a deadline.",
        signature: "port_wait(port: &Handle, deadline: Deadline, out: &mut Packet) -> SolError",
        ownership: Borrowed,
        rights: [RightsRequirement::on(ObjType::PORT, Rights::PORT_WAIT)],
        ring: required("this is the blocking API that sits above rings and \
              doorbells (§3.4); its wake integration is sol-core policy, \
              not ABI"),
    },
    event_signal {
        id: 10,
        doc: "Assert signals on an event, waking its waiters.",
        signature: "event_signal(event: &Handle, signals: u32) -> SolError",
        ownership: Borrowed,
        rights: [RightsRequirement::on(ObjType::EVENT, Rights::EVENT_SIGNAL)],
        ring: required("signalling is the doorbell primitive that feeds \
              NEED_WAKEUP (§3.4), not a bulk path"),
    },
    futex_wait {
        id: 11,
        doc: "Block on a futex word until it leaves `expected`, or the \
              deadline passes.",
        signature: "futex_wait(futex: &Handle, expected: u32, deadline: Deadline) -> SolError",
        ownership: Borrowed,
        rights: [RightsRequirement::on(ObjType::FUTEX, Rights::FUTEX_WAIT)],
        ring: required("user-space locks fast-path in lockless shared \
              memory; the syscall is only the sleep slow path"),
    },
    futex_wake {
        id: 12,
        doc: "Wake up to `count` waiters on a futex word.",
        signature: "futex_wake(futex: &Handle, count: u32) -> SolError",
        ownership: Borrowed,
        rights: [RightsRequirement::on(ObjType::FUTEX, Rights::FUTEX_WAKE)],
        ring: required("wake side of the same slow path; the fast path never \
              enters the kernel"),
    },
    job_create {
        id: 13,
        doc: "Create a child job under a parent job — the resource and \
              policy tree grows only downward.",
        signature: "job_create(parent_job: &Handle, out: &mut Handle) -> SolError",
        ownership: Produced,
        rights: [RightsRequirement::on(ObjType::JOB, Rights::JOB_CREATE_JOB)],
        ring: required("resource-tree growth is one-shot control-plane work; \
              every later quota refusal is local to the new subtree"),
    },
    process_exit {
        id: 14,
        doc: "Exit the calling process with a result code. No handle \
              operand; every remaining thread exits with it.",
        signature: "process_exit(code: u64) -> SolError",
        ownership: NoHandle,
        rights: [],
        ring: required("teardown of the calling process itself; there is no \
              object operand and no data path"),
    },
    thread_start {
        id: 15,
        doc: "Start a thread that exists but has not run: `Initial` becomes \
              schedulable.",
        signature: "thread_start(thread: &Handle) -> SolError",
        ownership: Borrowed,
        rights: [RightsRequirement::on(ObjType::THREAD, Rights::THREAD_START)],
        ring: required("waking a not-yet-running thread is control-plane \
              work; the run-queue integration is sol-core policy"),
    },
    event_create {
        id: 16,
        doc: "Create a signal object: a word of user signal bits with no \
              waiter state of its own.",
        signature: "event_create(out: &mut Handle) -> SolError",
        ownership: Produced,
        rights: [],
        ring: required("creates the signalling primitive itself; signalling \
              feeds port observers and ring NEED_WAKEUP, not a bulk path"),
    },
    event_clear {
        id: 17,
        doc: "Withdraw signals from an event.",
        signature: "event_clear(event: &Handle, signals: u32) -> SolError",
        ownership: Borrowed,
        rights: [RightsRequirement::on(ObjType::EVENT, Rights::EVENT_SIGNAL)],
        ring: required("signalling is the doorbell primitive that feeds \
              NEED_WAKEUP (§3.4), not a bulk path"),
    },
    port_create {
        id: 18,
        doc: "Create a port: the bounded packet queue a thread waits on.",
        signature: "port_create(out: &mut Handle) -> SolError",
        ownership: Produced,
        rights: [],
        ring: required("creates the waiting primitive itself; the blocking \
              API sits above rings and doorbells (§3.4)"),
    },
    port_queue {
        id: 19,
        doc: "Queue a user packet on a port.",
        signature: "port_queue(port: &Handle, packet: PacketRef) -> SolError",
        ownership: Borrowed,
        rights: [RightsRequirement::on(ObjType::PORT, Rights::PORT_QUEUE)],
        ring: required("packet enqueue is bounded control-plane traffic; \
              bulk data belongs to a registered Ring (§3.4)"),
    },
    port_bind {
        id: 20,
        doc: "Arm an observer: deliver a packet to a port when the source's \
              signals satisfy the trigger. The source operand is polymorphic \
              (any waitable type); its wait-right policy is a sol-core \
              dispatch decision.",
        signature: "port_bind(source: &Handle, port: &Handle, key: u64, trigger: u32) -> SolError",
        ownership: Borrowed,
        rights: [RightsRequirement::on(ObjType::PORT, Rights::PORT_QUEUE)],
        ring: required("binding a source to a port is control-plane work; \
              the packets it later fires are the wait path"),
    },
    port_cancel {
        id: 21,
        doc: "Withdraw an observer: the key's binding is cancelled and a \
              Cancelled packet is delivered (cancellation is a status, never \
              an error — ADR-026).",
        signature: "port_cancel(port: &Handle, key: u64) -> SolError",
        ownership: Borrowed,
        rights: [RightsRequirement::on(ObjType::PORT, Rights::PORT_QUEUE)],
        ring: required("cancellation is rare control-plane work; the blocked \
              waiter must always learn why it woke"),
    },
    futex_create {
        id: 22,
        doc: "Create a futex object: the sleep side of a user-space lock \
              over a word in shared memory.",
        signature: "futex_create(out: &mut Handle) -> SolError",
        ownership: Produced,
        rights: [],
        ring: required("creates the lock primitive itself; the fast path is \
              a compare-exchange in shared memory that never enters the \
              kernel"),
    },
}

/// Look a syscall up by wire id. Ids are dense `1..=SYSCALL_COUNT` (pinned by
/// a test), so the table indexes directly.
#[must_use]
pub const fn syscall_at(id: u32) -> Option<SyscallInfo> {
    if id == 0 || id > SYSCALL_COUNT as u32 {
        return None;
    }
    Some(TABLE[(id - 1) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object::OBJ_TYPE_COUNT;
    use std::{format, vec::Vec};

    /// The exact surface this wave must declare, in table order.
    const EXPECTED_NAMES: [&str; 22] = [
        "handle_close",
        "handle_duplicate",
        "process_create",
        "thread_create",
        "thread_exit",
        "channel_create",
        "channel_send",
        "channel_recv",
        "port_wait",
        "event_signal",
        "futex_wait",
        "futex_wake",
        "job_create",
        "process_exit",
        "thread_start",
        "event_create",
        "event_clear",
        "port_create",
        "port_queue",
        "port_bind",
        "port_cancel",
        "futex_create",
    ];

    #[test]
    fn surface_is_exactly_the_declared_syscalls() {
        assert_eq!(SYSCALL_COUNT, 22);
        for (i, expected) in EXPECTED_NAMES.iter().enumerate() {
            let info = TABLE[i];
            assert_eq!(info.name, *expected, "table position {i}");
            assert_eq!(info.id, (i + 1) as u32, "ids are dense 1..=COUNT");
            assert_eq!(syscall_at(info.id), Some(info), "syscall_at finds its row");
            assert!(!info.signature.is_empty());
            assert!(!info.doc.is_empty());
        }
        // Ids outside 1..=COUNT decode to nothing.
        assert_eq!(syscall_at(0), None);
        assert_eq!(syscall_at(SYSCALL_COUNT as u32 + 1), None);
        assert_eq!(syscall_at(u32::MAX), None);
    }

    #[test]
    fn per_syscall_modules_agree_with_the_table() {
        assert_eq!(handle_close::ID, 1);
        assert_eq!(handle_close::NAME, "handle_close");
        assert_eq!(handle_close::OWNERSHIP, Ownership::Consumed);
        assert_eq!(handle_close::info(), syscall_at(1).unwrap());

        assert_eq!(handle_duplicate::OWNERSHIP, Ownership::Produced);
        assert_eq!(channel_create::OWNERSHIP, Ownership::Produced);
        assert_eq!(channel_recv::OWNERSHIP, Ownership::Produced);
        assert_eq!(thread_exit::OWNERSHIP, Ownership::NoHandle);
        assert_eq!(process_exit::OWNERSHIP, Ownership::NoHandle);
        assert_eq!(futex_wake::info(), syscall_at(12).unwrap());
        assert_eq!(job_create::ID, 13);
        assert_eq!(thread_start::ID, 15);
        assert_eq!(port_bind::info(), syscall_at(20).unwrap());
        assert_eq!(port_cancel::info(), syscall_at(21).unwrap());
        assert_eq!(futex_create::ID, 22);
    }

    #[test]
    fn ownership_classes_cover_the_third_section_rules() {
        // handle_close consumes; the out-param calls (duplicate, create,
        // recv) are produced; the rest read their operands only; thread_exit
        // has no handle at all. Every call that writes a produced handle into
        // the caller's slot is Produced regardless of borrowed inputs — the
        // handle-bearing result is the class, so multi-handle calls cannot
        // disagree about what they are.
        let classes = [
            (handle_close::OWNERSHIP, Ownership::Consumed),
            (handle_duplicate::OWNERSHIP, Ownership::Produced),
            (process_create::OWNERSHIP, Ownership::Produced),
            (thread_create::OWNERSHIP, Ownership::Produced),
            (thread_exit::OWNERSHIP, Ownership::NoHandle),
            (channel_create::OWNERSHIP, Ownership::Produced),
            (channel_send::OWNERSHIP, Ownership::Borrowed),
            (channel_recv::OWNERSHIP, Ownership::Produced),
            (port_wait::OWNERSHIP, Ownership::Borrowed),
            (event_signal::OWNERSHIP, Ownership::Borrowed),
            (futex_wait::OWNERSHIP, Ownership::Borrowed),
            (futex_wake::OWNERSHIP, Ownership::Borrowed),
            (job_create::OWNERSHIP, Ownership::Produced),
            (process_exit::OWNERSHIP, Ownership::NoHandle),
            (thread_start::OWNERSHIP, Ownership::Borrowed),
            (event_create::OWNERSHIP, Ownership::Produced),
            (event_clear::OWNERSHIP, Ownership::Borrowed),
            (port_create::OWNERSHIP, Ownership::Produced),
            (port_queue::OWNERSHIP, Ownership::Borrowed),
            (port_bind::OWNERSHIP, Ownership::Borrowed),
            (port_cancel::OWNERSHIP, Ownership::Borrowed),
            (futex_create::OWNERSHIP, Ownership::Produced),
        ];
        for (actual, expected) in classes {
            assert_eq!(actual, expected);
        }
        // The produced class and the signature agree: every Produced call
        // spells an out-handle in its signature, and no Borrowed one does.
        for info in TABLE {
            let produces = info.signature.contains("&mut Handle");
            let is_produced = info.ownership == Ownership::Produced;
            assert_eq!(
                produces, is_produced,
                "{}: ownership class must agree with the signature's out-handle",
                info.name
            );
        }
    }

    #[test]
    fn every_declared_right_is_within_its_types_vocabulary() {
        // RightsRequirement::on already const-asserts this at table
        // construction; the loop documents the contract and guards against a
        // future bypass through raw enum construction.
        for info in TABLE {
            for req in info.requirements {
                match *req {
                    RightsRequirement::On(ty, rights) => {
                        assert!(
                            ty.vocabulary().contains(rights),
                            "{}: rights exceed {}'s vocabulary",
                            info.name,
                            ty.name()
                        );
                    }
                    RightsRequirement::Any(rights) => {
                        assert!(!rights.is_empty(), "{}: empty Any requirement", info.name);
                    }
                }
            }
        }
    }

    #[test]
    fn requirement_checks_fail_closed_at_dispatch() {
        // channel_send needs SEND on the channel and TRANSFER on what moves.
        let send_ok = RightsRequirement::on(ObjType::CHANNEL, Rights::CHANNEL_SEND)
            .satisfied_by(ObjType::CHANNEL, ObjType::CHANNEL.vocabulary());
        assert!(send_ok);
        let send_missing = RightsRequirement::on(ObjType::CHANNEL, Rights::CHANNEL_SEND)
            .satisfied_by(
                ObjType::CHANNEL,
                Rights::CHANNEL_RECEIVE.merge(Rights::TRANSFER),
            );
        assert!(!send_missing);

        // A type mismatch never satisfies an On requirement, even with strong
        // rights: an Event handle cannot stand in for the Port.
        assert!(
            !RightsRequirement::on(ObjType::PORT, Rights::PORT_WAIT)
                .satisfied_by(ObjType::EVENT, ObjType::EVENT.vocabulary())
        );

        // Any(DUPLICATE) is satisfied by any type's full vocabulary — which is
        // exactly what object.rs pins for every one of the 22 types.
        for id in 1..=OBJ_TYPE_COUNT {
            let ty = ObjType::from_id(id).unwrap();
            assert!(
                RightsRequirement::any(Rights::DUPLICATE).satisfied_by(ty, ty.vocabulary()),
                "{}: DUPLICATE must be expressible",
                ty.name()
            );
            // ...but not by a rights mask lacking it.
            let mut without = ty.vocabulary();
            without = Rights::from_bits_retain(without.bits() & !Rights::DUPLICATE.bits());
            assert!(!RightsRequirement::any(Rights::DUPLICATE).satisfied_by(ty, without));
        }
    }

    #[test]
    fn satisfied_by_fails_closed_on_out_of_vocabulary_and_vacuous_masks() {
        // A handle whose rights carry bits outside its own type's vocabulary
        // is corrupt input (a mask smuggled across types); dispatch must
        // refuse it even when the required bit happens to be set.
        let corrupt = Rights::CHANNEL_SEND.merge(Rights::VMO_READ);
        assert!(
            !RightsRequirement::on(ObjType::CHANNEL, Rights::CHANNEL_SEND)
                .satisfied_by(ObjType::CHANNEL, corrupt),
            "out-of-vocabulary bits fail an On requirement"
        );
        assert!(
            !RightsRequirement::any(Rights::DUPLICATE)
                .satisfied_by(ObjType::CHANNEL, Rights::DUPLICATE.merge(Rights::VMO_READ)),
            "out-of-vocabulary bits fail an Any requirement too"
        );
        // A raw-constructed Any(Rights::EMPTY) — unmintable through
        // RightsRequirement::any — must not pass dispatch vacuously.
        assert!(
            !RightsRequirement::Any(Rights::EMPTY)
                .satisfied_by(ObjType::CHANNEL, ObjType::CHANNEL.vocabulary()),
            "an empty required mask never satisfies"
        );
        // An out-of-vocabulary mask on the operand of an On requirement for
        // the *right* type still fails: the vocabulary check precedes the
        // rights compare.
        assert!(
            !RightsRequirement::on(ObjType::PORT, Rights::PORT_WAIT)
                .satisfied_by(ObjType::PORT, corrupt)
        );
    }

    #[test]
    #[should_panic(expected = "empty rights mask is a vacuous requirement")]
    fn any_refuses_the_empty_mask() {
        let _ = RightsRequirement::any(Rights::EMPTY);
    }

    #[test]
    fn every_syscall_names_its_ring_replacement_or_its_reason() {
        for info in TABLE {
            match info.note {
                RingNote::Replaced(text) => {
                    assert!(!text.is_empty(), "{}: empty replacement", info.name);
                    assert!(
                        text.contains("Ring"),
                        "{}: replacement should name the ring op",
                        info.name
                    );
                }
                RingNote::Required(text) => {
                    assert!(!text.is_empty(), "{}: empty rationale", info.name);
                }
            }
        }
        // The two data-path syscalls are exactly the ones rings replace.
        assert!(matches!(channel_send::info().note, RingNote::Replaced(_)));
        assert!(matches!(channel_recv::info().note, RingNote::Replaced(_)));
        assert!(matches!(handle_close::info().note, RingNote::Required(_)));
    }

    #[test]
    fn docs_table_has_one_row_per_syscall_with_all_columns() {
        let lines: Vec<&str> = REFERENCE_MD.lines().collect();
        // Header + separator + 12 rows.
        assert_eq!(lines.len(), SYSCALL_COUNT + 2, "one row per syscall");
        assert!(lines[0].starts_with("| id |"));
        assert!(lines[1].starts_with("|----"));
        for (i, line) in lines[2..].iter().enumerate() {
            let info = TABLE[i];
            assert!(
                line.contains(&format!("| {} ", info.id)),
                "row {i}: id column"
            );
            assert!(line.contains(info.name), "row {i}: name column");
            assert!(line.contains(info.signature), "row {i}: signature column");
            let cell_count = line.matches('|').count();
            assert_eq!(cell_count, 7, "row {i}: six columns need seven pipes");
            assert!(
                line.contains("required: ") || line.contains("replaced: "),
                "row {i}: hot-path column present"
            );
        }
        // The generated table is the docs artefact: it must mention the
        // transfer caveat on channel_send (the ADR-004 boundary).
        assert!(REFERENCE_MD.contains("RING_PUBLISH"));
        assert!(REFERENCE_MD.contains("RING_RETIRE"));
    }
}
