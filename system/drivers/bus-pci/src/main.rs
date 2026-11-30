//! PCI bus service.
//!
//! Owns: enumerating PCI functions, reading their capabilities, setting up
//! MSI-X, and handing each function to the device manager as a device handle
//! with its base-address registers.
//!
//! Must not: bind a driver, or touch a device register beyond configuration
//! space. It is fused into the platform domain by default.
//! Status: stub — M1 (`docs/plan/21-roadmap.md`).

fn main() {
    eprintln!("soliton bus-pci: stub (M1) — see docs/plan/21-roadmap.md");
}
