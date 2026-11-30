//! The first process: component manager and root of the supervision tree.
//!
//! Owns: reading the system generation, starting every component from its
//! compiled manifest in dependency order, applying restart policy (never,
//! on fault, always; backoff; a maximum within a budget window), retiring an
//! exhausted place, and publishing the supervision tree as its state tree.
//!
//! Must not: hold policy of its own, link a driver, or keep state that belongs
//! to a component. If it dies, the system reboots — so it stays small.
//! Status: stub — M1 (`docs/plan/21-roadmap.md`).

fn main() {
    eprintln!("soliton boot: stub (M1) — see docs/plan/21-roadmap.md");
}
