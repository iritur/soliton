//! Network domain: socket service and TCP/IP stack.
//!
//! Owns: the socket endpoint applications use, the TCP/IP stack behind it
//! (`smoltcp` first, replaceable through a versioned interface), and the
//! rings to the NIC driver with registered buffers.
//!
//! Must not: let a packet cross a boundary on the fast path, or grow a
//! protocol that is not behind the socket interface.
//! Status: stub — M2 (`docs/plan/21-roadmap.md`).

fn main() {
    eprintln!("soliton net: stub (M2) — see docs/plan/21-roadmap.md");
}
