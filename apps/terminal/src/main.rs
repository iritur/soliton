//! Terminal emulator.
//!
//! Owns: the terminal screen model, the VTE parser (reused from
//! `alacritty_terminal`), incremental redraw, selection, font and colour
//! settings, and the shell session it spawns.
//!
//! Must not: draw a glyph or a cell that did not change (damage), or block its
//! UI thread on the shell.
//! Status: stub — M3 (`docs/plan/21-roadmap.md`).

fn main() {
    eprintln!("soliton terminal: stub (M3) — see docs/plan/21-roadmap.md");
}
