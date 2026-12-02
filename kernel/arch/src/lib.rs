// SPDX-License-Identifier: Apache-2.0 OR MIT
//! x86-64 architecture layer.
//!
//! Owns: boot entry, Limine boot protocol structures, early COM1 serial and
//! GOP framebuffer boot logging, paging and the TLB strategy, interrupt entry,
//! APIC and MSI-X, SMP bring-up, per-CPU storage, timers (TSC-deadline, HPET),
//! and the IOMMU drivers (Intel VT-d, AMD-Vi).
//!
//! Must not: know about any kernel object, or make a policy decision.
//! Every hand-written entry point names `"sysv64"` or `"C"` explicitly (ADR-006).

#![no_std]

#[cfg(test)]
extern crate std;

pub mod fb;
pub mod font;
pub mod limine;
pub mod serial;
