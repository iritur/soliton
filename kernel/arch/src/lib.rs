//! x86-64 architecture layer.
//!
//! Owns: boot entry, paging and the TLB strategy, interrupt entry, APIC and MSI-X,
//! SMP bring-up, per-CPU storage, timers (TSC-deadline, HPET), and the IOMMU
//! drivers (Intel VT-d, AMD-Vi).
//!
//! Must not: know about any kernel object, or make a policy decision.
//! Every hand-written entry point names `"C"` or `"SysV"` explicitly (ADR-006).
//! Status: stub — M1 (`docs/plan/21-roadmap.md`).

#![no_std]
