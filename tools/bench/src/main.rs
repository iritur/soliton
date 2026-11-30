//! The benchmark harness and the claims registry.
//!
//! Owns: the workloads behind every efficiency budget, the Linux baselines
//! they are measured against on the same machine (default configuration and
//! feature-matched), the claim files with their baseline, workload and
//! reproduction command, and the refusal to record a time on a machine that is
//! not the named measurement machine.
//!
//! Must not: record a summary where a distribution belongs, lower a threshold,
//! or compare numbers from different machines. A count may gate anywhere; a
//! time gates only on the named machine (ADR-019).
//! Status: stub — M0 (`docs/plan/21-roadmap.md`).

fn main() {
    eprintln!("soliton bench: stub (M0) — see docs/plan/21-roadmap.md");
}
