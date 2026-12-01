//! Isolated diagnostic log and trace consumer (ADR-026).
//!
//! Owns: mapping kernel and component `sol-diag` per-CPU SPSC rings read-only,
//! ordering fixed 32-byte `DiagRecord`s by monotonic `(t, cpu)`, merging
//! multi-image `.sol_diag` tables by image hash, writing lossy-tolerant
//! FXT-shaped binary journals into the store, and serving queries for
//! `sol logs` (colored text, `--jsonl`, `--perfetto`) alongside each
//! component's typed state tree.
//!
//! Must not: block any producer, format strings on a producer's thread, hold
//! write capabilities on another component's memory, or run fused with an
//! untrusted domain.
//! Status: stub — M3 (`docs/plan/21-roadmap.md`).

fn main() {
    eprintln!("soliton logs: stub (M3) — see docs/plan/21-roadmap.md");
}
