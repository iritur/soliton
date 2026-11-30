//! NVMe driver.
//!
//! Owns: queue-pair creation (one pair per core), submission and completion
//! through rings with registered buffers, MSI-X interrupt moderation, and the
//! admin commands a boot needs.
//!
//! Must not: cache, reorder or retry — that belongs to the storage domain. A
//! block request in flight crosses no boundary and copies no data.
//! Status: stub — M2 (`docs/plan/21-roadmap.md`).

fn main() {
    eprintln!("soliton nvme: stub (M2) — see docs/plan/21-roadmap.md");
}
