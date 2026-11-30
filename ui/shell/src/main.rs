//! The shell.
//!
//! Owns: the panel, the dock, the launcher, notifications, the lock screen and
//! the settings application — each a module that can be enabled, disabled or
//! replaced at runtime (R-MOD-2), talking to the compositor in process.
//!
//! Must not: own a widget or a service. A shell module is a component with a
//! manifest; the shell process hosts them and nothing else.
//! Status: stub — M3 (`docs/plan/21-roadmap.md`).

fn main() {
    eprintln!("soliton shell: stub (M3) — see docs/plan/21-roadmap.md");
}
