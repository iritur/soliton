//! `cargo xtask` — build orchestration and policy as code.
//!
//! Owns: `verify` (lint → test → boot, cheapest first), kernel profiles (a
//! profile becomes Cargo features, an inconsistent set is refused with the
//! conflict named), the policy lints and the fixture that must break each one,
//! and the claims lints.
//!
//! Must not: contain a rule that is not also a check, or grow into a single
//! large file — one module per command. Nightly is used only here, where
//! `-Zbuild-std` lives (ADR-006).
//! Status: stub — M0 (`docs/plan/21-roadmap.md`).

fn main() {
    eprintln!("soliton xtask: stub (M0) — see docs/plan/21-roadmap.md");
}
