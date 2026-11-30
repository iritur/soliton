//! The graphics service: the compositor bound to the Wayland wire and to the
//! display drivers.
//!
//! Owns: smithay's protocol state machines over a capability-channel transport,
//! the native output, allocator and input back ends, the seat, and the
//! connection to the display service's endpoints.
//!
//! Must not: contain compositing policy — that is the library. Fused with the
//! display driver, it forms the graphics domain.
//! Status: stub — M3 (`docs/plan/21-roadmap.md`).

fn main() {
    eprintln!("soliton graphics: stub (M3) — see docs/plan/21-roadmap.md");
}
