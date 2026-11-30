//! virtio driver: the first driver, and the one every virtual machine has.
//!
//! Owns: the PCI transport, split and packed queues, and the device back ends
//! for block, network, GPU (2D scanout), input, console and RNG. Bulk traffic
//! moves on rings with registered buffers.
//!
//! Must not: know which service consumes its endpoints, or share a queue
//! between two clients (one ring per client).
//! Status: stub — M1 (`docs/plan/21-roadmap.md`).

fn main() {
    eprintln!("soliton virtio: stub (M1) — see docs/plan/21-roadmap.md");
}
