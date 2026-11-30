//! Intel display controller driver.
//!
//! Owns: connectors and EDID, pipe and plane configuration, atomic mode
//! setting, page flips with vblank timestamps, and the degamma, colour and
//! gamma lookup tables the compositor needs for HDR.
//!
//! Must not: render, or decide what appears on screen. It publishes the
//! `display` endpoint; the compositor in the graphics domain is its client.
//! Status: stub — M4 (`docs/plan/21-roadmap.md`).

fn main() {
    eprintln!("soliton display-intel: stub (M4) — see docs/plan/21-roadmap.md");
}
