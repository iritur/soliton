//! Storage domain: block service, file system and system image.
//!
//! Owns: the block service over the drivers' block endpoints, the root file
//! system (a vendored RedoxFS with the pre-header flush barrier and power-cut
//! tests), page supply to the kernel's pager, and the content-addressed,
//! immutable system image with atomic generation switching.
//!
//! Must not: copy file data through a message — files are page-mapped — or
//! write a format that has not passed the power-cut model test.
//! Status: stub — M2 (`docs/plan/21-roadmap.md`).

fn main() {
    eprintln!("soliton storage: stub (M2) — see docs/plan/21-roadmap.md");
}
