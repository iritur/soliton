//! xHCI host stack and USB HID class.
//!
//! Owns: the xHCI controller, device enumeration and configuration, interrupt
//! and control transfers, the HID report parser, and the input endpoint that
//! keyboards and mice publish.
//!
//! Must not: be fused with anything — USB devices are untrusted hardware, so
//! this component stays isolated with its own IOMMU domain.
//! Status: stub — M2 (`docs/plan/21-roadmap.md`).

fn main() {
    eprintln!("soliton xhci: stub (M2) — see docs/plan/21-roadmap.md");
}
