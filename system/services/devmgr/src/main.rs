//! Device manager.
//!
//! Owns: the list of devices the buses report, matching each device to the
//! driver whose manifest declares it, spawning that driver with the device
//! handle, its interrupts, its DMA mapping and a control channel, and
//! tracking the place it published its endpoints on.
//!
//! Must not: contain a device table of its own — the topology is a function of
//! manifests, never of bus scan order, and never of a list maintained here.
//! Status: stub — M1 (`docs/plan/21-roadmap.md`).

fn main() {
    eprintln!("soliton devmgr: stub (M1) — see docs/plan/21-roadmap.md");
}
