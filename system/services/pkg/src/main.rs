//! Packages and generations.
//!
//! Owns: verifying and installing signed packages into the content-addressed
//! store, composing a system generation, switching to it atomically, and
//! rolling back to the previous one by selection.
//!
//! Must not: modify a generation in place, or reboot the machine — a reboot
//! is needed only when the kernel differs, and that decision belongs to `boot`.
//! Status: stub — M4 (`docs/plan/21-roadmap.md`).

fn main() {
    eprintln!("soliton pkg: stub (M4) — see docs/plan/21-roadmap.md");
}
