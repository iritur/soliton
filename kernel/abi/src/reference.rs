// SPDX-License-Identifier: Apache-2.0 OR MIT
//! The reference-table consumer and its boot-time self-check (§3.3 "the
//! syscall surface is an artefact").
//!
//! Everything here *consumes* [`crate::syscall::TABLE`] — the one
//! `sol_syscall!` declaration is the only source; nothing in this module
//! restates an id, a name, an ownership class or a rights mask. It condenses
//! the declaration into [`ReferenceEntry`] rows (id → name, ownership,
//! required rights) for dispatchers, boot smoke and diagnostics, and provides
//! [`reference_table_self_check`], a `const fn` that re-derives from each row
//! what the declaration already guarantees at table construction:
//!
//! - ids are dense and ordered (`1..=SYSCALL_COUNT`);
//! - the ownership class agrees with the signature's handle operands (§3.3
//!   rule one — "handle ownership is in the type" — read back off the
//!   signature the declaration itself spells);
//! - every entry with a borrowed handle operand (`&Handle` in the signature)
//!   declares at least one rights requirement — the empty-requirement rows of
//!   the surface are exactly the ones without one (`handle_close` consumes,
//!   `channel_create` creates from nothing, `thread_exit` has no operand), so
//!   a future row that borrows a handle and names no requirement fails here
//!   instead of passing dispatch vacuously;
//! - a `NoHandle` row declares no rights requirement;
//! - every requirement is non-vacuous and within its object type's
//!   vocabulary — re-checked independently of the constructor panics, so a
//!   bypass through raw enum construction cannot smuggle an unchecked mask
//!   into the table a dispatcher trusts.
//!
//! The kernel boot smoke runs the check and prints `M1 abi ok`; anything
//! else is a boot failure.

use crate::object::{OBJ_TYPE_COUNT, Rights};
use crate::syscall::{Ownership, RightsRequirement, SYSCALL_COUNT, SyscallInfo, TABLE};

/// One condensed row of the syscall reference table.
///
/// `required_rights` merges every mask the row's requirements demand —
/// [`RightsRequirement::Any`] masks that must sit on whatever handle operand
/// carries them, and [`RightsRequirement::On`] masks bound to one object
/// type. It is a summary for diagnostics and docs: the *typed* dispatch
/// check stays [`RightsRequirement::satisfied_by`], because a merged mask
/// intentionally forgets which operand each bit belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ReferenceEntry {
    /// Stable wire id, dense `1..=SYSCALL_COUNT` (pinned by the self-check).
    pub id: u32,
    /// The declaration name (`handle_close`).
    pub name: &'static str,
    /// §3.3 handle-ownership class.
    pub ownership: Ownership,
    /// Every rights mask the row demands, merged (see the type's caveat).
    pub required_rights: Rights,
}

/// Byte-accurate substring test, `const fn` because the self-check must run
/// in `const` contexts (the boot smoke calls it where formatting and
/// allocation do not exist). `str::contains` is not const.
const fn bytes_contain(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if needle.len() > haystack.len() {
        return false;
    }
    let mut start = 0;
    while start + needle.len() <= haystack.len() {
        let mut offset = 0;
        let mut hit = true;
        while offset < needle.len() {
            if haystack[start + offset] != needle[offset] {
                hit = false;
                break;
            }
            offset += 1;
        }
        if hit {
            return true;
        }
        start += 1;
    }
    false
}

const fn str_contains(haystack: &str, needle: &str) -> bool {
    bytes_contain(haystack.as_bytes(), needle.as_bytes())
}

/// The handle-ownership class a signature spells, read back off its operand
/// text (§3.3 rule one). `&mut Handle` wins over `&Handle` because a row that
/// borrows an input and produces an output classifies as `Produced` — the
/// handle-bearing result is the class (`crate::syscall::Ownership`).
const fn signature_ownership(signature: &str) -> Ownership {
    if str_contains(signature, "&mut Handle") {
        Ownership::Produced
    } else if str_contains(signature, "&Handle") {
        Ownership::Borrowed
    } else if str_contains(signature, "Handle") {
        Ownership::Consumed
    } else {
        Ownership::NoHandle
    }
}

/// Whether the signature takes a handle operand it does not own: a plain
/// `&Handle` parameter. `"&mut Handle"` does not contain `"&Handle"` (the
/// `mut ` sits between), so this is exactly the borrowed-input set.
const fn has_borrowed_handle_input(signature: &str) -> bool {
    str_contains(signature, "&Handle")
}

/// Check one row of the reference table at its `position`; `Err` names the
/// first broken invariant. Internal so the unit tests can probe rows the
/// declaration would never mint.
const fn check_row(info: &SyscallInfo, position: usize) -> Result<(), &'static str> {
    if info.name.is_empty() {
        return Err("a syscall row has an empty name");
    }
    if info.signature.is_empty() {
        return Err("a syscall row has an empty signature");
    }
    if info.id != (position + 1) as u32 {
        return Err("syscall ids are not dense and ordered (id != position + 1)");
    }
    if signature_ownership(info.signature) as u8 != info.ownership as u8 {
        return Err("ownership class disagrees with the signature's handle operands");
    }
    if has_borrowed_handle_input(info.signature) && info.requirements.is_empty() {
        return Err("a borrowed handle operand declares no rights requirement");
    }
    if info.ownership as u8 == Ownership::NoHandle as u8 && !info.requirements.is_empty() {
        return Err("a NoHandle syscall declares a rights requirement");
    }
    let mut index = 0;
    while index < info.requirements.len() {
        match info.requirements[index] {
            RightsRequirement::Any(rights) => {
                if rights.is_empty() {
                    return Err("a requirement's rights mask is empty (vacuous)");
                }
            }
            RightsRequirement::On(ty, rights) => {
                if ty.id() < 1 || ty.id() > OBJ_TYPE_COUNT {
                    return Err("a requirement names an object type outside the closed set");
                }
                // The same vocabulary cross-check `RightsRequirement::on`
                // performs at construction, re-derived here so a table built
                // through raw enum construction still fails the check a
                // dispatcher runs before trusting it.
                if !ty.vocabulary().contains(rights) {
                    return Err("a requirement names rights outside the type's vocabulary");
                }
            }
        }
        index += 1;
    }
    Ok(())
}

/// The full reference table condensed from the one `sol_syscall!`
/// declaration, in declaration (= id) order.
#[must_use]
pub const fn reference_table() -> [ReferenceEntry; SYSCALL_COUNT] {
    let mut rows = [ReferenceEntry {
        id: 0,
        name: "",
        ownership: Ownership::NoHandle,
        required_rights: Rights::EMPTY,
    }; SYSCALL_COUNT];
    let mut position = 0;
    while position < SYSCALL_COUNT {
        let info = TABLE[position];
        let mut merged = Rights::EMPTY;
        let mut index = 0;
        while index < info.requirements.len() {
            merged = match info.requirements[index] {
                RightsRequirement::Any(rights) => merged.merge(rights),
                RightsRequirement::On(_, rights) => merged.merge(rights),
            };
            index += 1;
        }
        rows[position] = ReferenceEntry {
            id: info.id,
            name: info.name,
            ownership: info.ownership,
            required_rights: merged,
        };
        position += 1;
    }
    rows
}

/// Verify the declared surface against the invariants a dispatcher and the
/// boot smoke rely on; `Ok(())` means the table is dense, ownership-
/// consistent, and every requirement is real and in vocabulary. `const fn`,
/// so both a build-time assertion and the kernel's `M1 abi ok` boot check
/// consume the same verification.
pub const fn reference_table_self_check() -> Result<(), &'static str> {
    if SYSCALL_COUNT == 0 {
        return Err("the syscall surface is empty");
    }
    let mut position = 0;
    while position < SYSCALL_COUNT {
        // (`?` is not yet stable in const fn; match explicitly.)
        match check_row(&TABLE[position], position) {
            Ok(()) => position += 1,
            Err(err) => return Err(err),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object::ObjType;
    use crate::syscall::{RingNote, channel_send, handle_duplicate};

    /// A row the declaration would never mint, for negative self-check
    /// probes. Starts as a legal copy of `handle_duplicate`'s row.
    fn probe_row() -> SyscallInfo {
        SyscallInfo {
            id: handle_duplicate::ID,
            name: handle_duplicate::NAME,
            signature: "handle_duplicate(src: &Handle, out: &mut Handle) -> SolError",
            ownership: handle_duplicate::OWNERSHIP,
            requirements: handle_duplicate::info().requirements,
            note: RingNote::Required("probe"),
            doc: "probe",
        }
    }

    #[test]
    fn self_check_accepts_the_declared_surface() {
        assert_eq!(reference_table_self_check(), Ok(()));
    }

    #[test]
    fn reference_table_mirrors_the_declaration_in_id_order() {
        let rows = reference_table();
        assert_eq!(rows.len(), SYSCALL_COUNT);
        for (position, row) in rows.iter().enumerate() {
            let info = TABLE[position];
            assert_eq!(row.id, info.id);
            assert_eq!(row.id, (position + 1) as u32, "ids are dense 1..=COUNT");
            assert_eq!(row.name, info.name);
            assert_eq!(row.ownership, info.ownership);
        }
    }

    #[test]
    fn merged_required_rights_summarize_each_row() {
        let rows = reference_table();
        assert!(
            rows[handle_duplicate::ID as usize - 1]
                .required_rights
                .contains(Rights::DUPLICATE),
            "handle_duplicate demands DUPLICATE"
        );
        let send = &rows[channel_send::ID as usize - 1];
        assert!(
            send.required_rights.contains(Rights::CHANNEL_SEND)
                && send.required_rights.contains(Rights::TRANSFER),
            "channel_send demands SEND on the channel and TRANSFER on what moves"
        );
        // Rows without requirements merge to the empty mask.
        for info in TABLE {
            if info.requirements.is_empty() {
                assert!(
                    rows[info.id as usize - 1].required_rights.is_empty(),
                    "{}: no requirements, no merged rights",
                    info.name
                );
            }
        }
    }

    #[test]
    fn signature_ownership_detection_matches_every_declared_row() {
        // The decision procedure the self-check relies on must agree with
        // the declaration for the entire surface — or the check itself is
        // checking a fiction.
        for info in TABLE {
            assert_eq!(
                signature_ownership(info.signature),
                info.ownership,
                "{}: signature-derived ownership differs from the declaration",
                info.name
            );
            assert_eq!(
                has_borrowed_handle_input(info.signature),
                str_contains(info.signature, "&Handle"),
                "borrowed-input detection is exactly the &Handle test"
            );
        }
    }

    #[test]
    fn self_check_rejects_undense_or_unordered_ids() {
        let mut row = probe_row();
        row.id = 2;
        assert!(
            check_row(&row, 0).is_err(),
            "id 2 at position 0 is not dense"
        );
        row.id = 0;
        assert!(check_row(&row, 1).is_err(), "reserved id 0 must not pass");
    }

    #[test]
    fn self_check_rejects_ownership_that_disagrees_with_the_signature() {
        let mut row = probe_row();
        row.ownership = Ownership::Borrowed; // signature spells `&mut Handle`
        assert_eq!(
            check_row(&row, 1),
            Err("ownership class disagrees with the signature's handle operands")
        );
        let mut no_operand = probe_row();
        no_operand.signature = "thread_exit(code: u64) -> SolError";
        no_operand.ownership = Ownership::Produced;
        assert_eq!(
            check_row(&no_operand, 1),
            Err("ownership class disagrees with the signature's handle operands")
        );
    }

    #[test]
    fn self_check_rejects_a_borrowed_operand_without_rights_requirement() {
        let mut row = probe_row();
        row.requirements = &[];
        assert_eq!(
            check_row(&row, 1),
            Err("a borrowed handle operand declares no rights requirement")
        );
    }

    #[test]
    fn self_check_rejects_a_no_handle_row_that_declares_requirements() {
        const DUP_REQ: [RightsRequirement; 1] = [RightsRequirement::any(Rights::DUPLICATE)];
        let mut row = probe_row();
        row.signature = "thread_exit(code: u64) -> SolError";
        row.ownership = Ownership::NoHandle;
        row.requirements = &DUP_REQ;
        assert_eq!(
            check_row(&row, 1),
            Err("a NoHandle syscall declares a rights requirement")
        );
    }

    #[test]
    fn self_check_rejects_vacuous_and_out_of_vocabulary_requirements() {
        // A raw Any(Rights::EMPTY) — unmintable through `any`, which is
        // exactly why the check must re-derive the refusal.
        let mut vacuous = probe_row();
        vacuous.requirements = &[RightsRequirement::Any(Rights::EMPTY)];
        assert_eq!(
            check_row(&vacuous, 1),
            Err("a requirement's rights mask is empty (vacuous)")
        );

        // A right the named type does not define.
        let mut smuggled = probe_row();
        smuggled.requirements = &[RightsRequirement::On(ObjType::PORT, Rights::CHANNEL_SEND)];
        assert_eq!(
            check_row(&smuggled, 1),
            Err("a requirement names rights outside the type's vocabulary")
        );

        // A legal row of the same shape still passes.
        const PORT_REQ: [RightsRequirement; 1] =
            [RightsRequirement::on(ObjType::PORT, Rights::PORT_WAIT)];
        let mut legal = probe_row();
        legal.requirements = &PORT_REQ;
        assert_eq!(check_row(&legal, 1), Ok(()));
    }

    #[test]
    fn self_check_rejects_rows_with_empty_name_or_signature() {
        let mut row = probe_row();
        row.name = "";
        assert_eq!(check_row(&row, 1), Err("a syscall row has an empty name"));
        let mut unnamed = probe_row();
        unnamed.signature = "";
        assert_eq!(
            check_row(&unnamed, 1),
            Err("a syscall row has an empty signature")
        );
    }

    #[test]
    fn str_helper_agrees_with_std_contains() {
        // The const byte scanner must never disagree with the real thing.
        for (haystack, needle) in [
            ("handle_close(h: Handle) -> SolError", "&Handle"),
            (
                "handle_duplicate(src: &Handle, out: &mut Handle) -> SolError",
                "&mut Handle",
            ),
            (
                "port_wait(port: &Handle, deadline: Deadline, out: &mut Packet) -> SolError",
                "&mut Handle",
            ),
            (
                "port_wait(port: &Handle, deadline: Deadline, out: &mut Packet) -> SolError",
                "&Handle",
            ),
            ("thread_exit(code: u64) -> SolError", "Handle"),
            ("", "Handle"),
            ("abc", ""),
        ] {
            assert_eq!(
                str_contains(haystack, needle),
                haystack.contains(needle),
                "contains({needle:?}) differs on {haystack:?}"
            );
        }
    }
}
