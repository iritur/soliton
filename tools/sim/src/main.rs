//! The deterministic component simulator.
//!
//! Owns: scenarios over components, rings and modelled devices on the real
//! wire types, virtual time, seeded ordering, sweeps whose oracle does not name
//! the bug, minimisation of a finding to a command line, the append-only
//! corpus, and the mutation switches that must make a sweep fail.
//!
//! Must not: simulate the kernel's instructions (that is what boot tests are
//! for), or accept a seed that is not recorded with its commit.
//! Status: stub — M1 (`docs/plan/21-roadmap.md`).

fn main() {
    eprintln!("soliton sim: stub (M1) — see docs/plan/21-roadmap.md");
}
