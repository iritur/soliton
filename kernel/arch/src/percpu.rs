// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Per-CPU area registry with GS-base installation.
//!
//! The x86-64 per-CPU pattern: each CPU's `GS.base` points at its own area;
//! kernel code reaches its area through `gs:`-relative access, and `swapgs`
//! (against `IA32_KERNEL_GS_BASE`) does the user/kernel flip at ring changes.
//! Registration logic is host-tested with a mock GS-base backend; the real
//! `wrmsr`/`rdmsr` backend runs at boot.

use core::ptr::NonNull;

/// Upper bound on registered CPUs (roadmap 1.2 targets eight cores).
pub const MAX_CPUS: usize = 64;
/// IA32_GS_BASE — the base used while running in kernel mode.
pub const IA32_GS_BASE: u32 = 0xC000_0101;
/// IA32_KERNEL_GS_BASE — where `swapgs` stashes the kernel base at ring 3.
pub const IA32_KERNEL_GS_BASE: u32 = 0xC000_0102;

/// GS-base register backend, abstracted like `PortIo`/`CpuIdReader`.
pub trait GsBaseOps {
    /// Writes `value` to IA32_GS_BASE.
    fn write_gs_base(&mut self, value: u64);
    /// Reads IA32_GS_BASE.
    fn read_gs_base(&mut self) -> u64;
}

/// Real backend: `wrmsr`/`rdmsr` on IA32_GS_BASE.
pub struct NativeGsBase;

impl GsBaseOps for NativeGsBase {
    fn write_gs_base(&mut self, value: u64) {
        // SAFETY: `wrmsr` to IA32_GS_BASE is ring-0-only and needs no memory
        // operands; eax:edx carry the 64-bit value per the MSR contract.
        unsafe {
            core::arch::asm!(
                "wrmsr",
                in("ecx") IA32_GS_BASE,
                in("eax") value as u32,
                in("edx") (value >> 32) as u32,
                options(nostack),
            );
        }
    }

    fn read_gs_base(&mut self) -> u64 {
        let lo: u32;
        let hi: u32;
        // SAFETY: `rdmsr` on IA32_GS_BASE is ring-0-only, no memory operands.
        unsafe {
            core::arch::asm!(
                "rdmsr",
                in("ecx") IA32_GS_BASE,
                out("eax") lo,
                out("edx") hi,
                options(nostack),
            );
        }
        (u64::from(hi) << 32) | u64::from(lo)
    }
}

/// Parks `value` in `IA32_KERNEL_GS_BASE`, the MSR `swapgs` exchanges
/// with `IA32_GS_BASE`.
///
/// The exchange contract: `swapgs` swaps GS.base and this MSR, so while
/// the kernel runs (GS.base = kernel per-CPU area), this MSR must hold
/// the *user's* base — 0 until a guest exists (`syscall_entry`'s stub
/// swaps at entry to pick the kernel base up, and swaps again at exit /
/// `enter_user` to hand the user side back). Writing the KERNEL base
/// here makes every exchange a no-op and hands ring 3 the kernel's
/// per-CPU base — a total boundary failure with the base inverted from
/// the one the name suggests.
///
/// # Safety
///
/// Ring 0 boot context; exactly once per CPU, before the syscall
/// interface is enabled.
pub unsafe fn write_kernel_gs_base(value: u64) {
    // SAFETY: `wrmsr` to IA32_KERNEL_GS_BASE is ring-0-only, no memory
    // operands.
    unsafe {
        core::arch::asm!(
            "wrmsr",
            in("ecx") IA32_KERNEL_GS_BASE,
            in("eax") value as u32,
            in("edx") (value >> 32) as u32,
            options(nostack),
        );
    }
}

/// Registration failures with distinct meanings for boot diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerCpuError {
    /// `cpu` index beyond [`MAX_CPUS`].
    CpuOutOfRange,
    /// The CPU already owns an area.
    AlreadyRegistered,
    /// The area pointer violates the 8-byte GS alignment floor.
    Misaligned,
}

/// Fixed-capacity CPU-id → GS-base registry.
#[derive(Debug)]
pub struct PerCpuRegistry {
    bases: [Option<u64>; MAX_CPUS],
}

impl PerCpuRegistry {
    /// An empty registry.
    pub const fn new() -> Self {
        Self {
            bases: [None; MAX_CPUS],
        }
    }

    /// Registers `area` for `cpu` and installs its address as GS base via
    /// `gs`, returning a typed handle.
    ///
    /// # Safety
    ///
    /// `area` must point to mapped memory that stays alive (and exclusive to
    /// its CPU once interrupts targeting it can fire) for the kernel's
    /// lifetime.
    pub unsafe fn register<T>(
        &mut self,
        cpu: u32,
        area: NonNull<T>,
        gs: &mut impl GsBaseOps,
    ) -> Result<PerCpuArea<T>, PerCpuError> {
        if cpu as usize >= MAX_CPUS {
            return Err(PerCpuError::CpuOutOfRange);
        }
        if self.bases[cpu as usize].is_some() {
            return Err(PerCpuError::AlreadyRegistered);
        }
        let addr = area.as_ptr() as usize;
        if !addr.is_multiple_of(8) {
            return Err(PerCpuError::Misaligned);
        }
        let base = addr as u64;
        gs.write_gs_base(base);
        self.bases[cpu as usize] = Some(base);
        Ok(PerCpuArea { cpu, ptr: area })
    }

    /// Returns the installed GS base for `cpu`.
    pub const fn gs_base(&self, cpu: u32) -> Option<u64> {
        self.bases[cpu as usize]
    }

    /// Returns the number of registered CPUs.
    pub const fn len(&self) -> usize {
        let mut count = 0;
        let mut i = 0;
        while i < MAX_CPUS {
            if self.bases[i].is_some() {
                count += 1;
            }
            i += 1;
        }
        count
    }

    /// Returns `true` when no CPU is registered.
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Default for PerCpuRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Typed per-CPU area handle from [`PerCpuRegistry::register`].
pub struct PerCpuArea<T> {
    cpu: u32,
    ptr: NonNull<T>,
}

impl<T> PerCpuArea<T> {
    /// The CPU id this area belongs to.
    pub const fn cpu(&self) -> u32 {
        self.cpu
    }

    /// Returns the area's base address (what GS.base was set to).
    pub fn base(&self) -> u64 {
        self.ptr.as_ptr() as usize as u64
    }

    /// Reborrows the area contents.
    ///
    /// # Safety
    ///
    /// Must run on the owning CPU (or before SMP starts): two CPUs holding
    /// `&mut T` to the same area would alias.
    pub unsafe fn with<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        // SAFETY: the pointer is non-null by construction and the caller
        // guarantees CPU exclusivity per the safety contract.
        unsafe {
            f(self
                .ptr
                .as_ptr()
                .as_mut()
                .expect("area pointer is non-null"))
        }
    }
}

/// Convenience: an empty registry plus the native MSR backend, for boot use.
pub const fn native_registry() -> PerCpuRegistry {
    PerCpuRegistry::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    /// Records every GS-base write; returns a scripted GS-base read.
    struct MockGs {
        writes: Vec<u64>,
        readback: u64,
    }

    impl MockGs {
        fn new() -> Self {
            Self {
                writes: Vec::new(),
                readback: 0,
            }
        }
    }

    impl GsBaseOps for MockGs {
        fn write_gs_base(&mut self, value: u64) {
            self.writes.push(value);
            self.readback = value;
        }

        fn read_gs_base(&mut self) -> u64 {
            self.readback
        }
    }

    #[test]
    fn register_installs_gs_base_and_returns_typed_handle() {
        let mut area = 42_u64;
        let mut gs = MockGs::new();
        let mut registry = PerCpuRegistry::new();
        // SAFETY: stack area lives for the whole test.
        let handle = unsafe { registry.register(0, NonNull::from(&mut area), &mut gs) }
            .expect("cpu 0 with an aligned area registers cleanly");
        assert_eq!(handle.cpu(), 0);
        assert_eq!(handle.base(), core::ptr::from_mut(&mut area) as u64);
        assert_eq!(gs.writes, std::vec![core::ptr::from_mut(&mut area) as u64]);
        assert_eq!(
            registry.gs_base(0),
            Some(core::ptr::from_mut(&mut area) as u64)
        );
        assert_eq!(registry.len(), 1);
        // SAFETY: single-threaded test owns the area exclusively.
        let seen = unsafe { handle.with(|a| *a) };
        assert_eq!(seen, 42);
    }

    #[test]
    fn duplicate_and_out_of_range_and_misaligned_registration_rejected() {
        let mut areas = [0_u64; 2];
        // 8-aligned backing so byte 1 is deterministically misaligned.
        let mut backing = [0_u64; 4];
        let mut gs = MockGs::new();
        let mut registry = PerCpuRegistry::new();
        // SAFETY: stack areas live for the whole test; one op per block.
        unsafe {
            registry
                .register(0, NonNull::from(&mut areas[0]), &mut gs)
                .expect("first registration");
        }
        // SAFETY: stack area lives for the whole test.
        let dup = unsafe { registry.register(0, NonNull::from(&mut areas[1]), &mut gs) };
        assert!(matches!(dup, Err(PerCpuError::AlreadyRegistered)));
        // SAFETY: stack area lives for the whole test.
        let far =
            unsafe { registry.register(MAX_CPUS as u32, NonNull::from(&mut areas[1]), &mut gs) };
        assert!(matches!(far, Err(PerCpuError::CpuOutOfRange)));
        // Misaligned area pointer (u64 area must be 8-aligned): one byte past
        // an aligned base, never dereferenced.
        // SAFETY: pure pointer arithmetic inside the same allocation.
        let mis_ptr = unsafe {
            NonNull::from(&mut backing)
                .as_ptr()
                .cast::<u8>()
                .add(1)
                .cast::<u64>()
        };
        // SAFETY: the pointer is non-null by construction (inside `backing`).
        let mis_area = unsafe { NonNull::new_unchecked(mis_ptr) };
        // SAFETY: register rejects before any dereference of the misaligned area.
        let mis = unsafe { registry.register(1, mis_area, &mut gs) };
        assert!(matches!(mis, Err(PerCpuError::Misaligned)));
        // No rejected registration may have touched the GS-base MSR.
        assert_eq!(gs.writes.len(), 1, "only the successful registration wrote");
    }

    #[test]
    fn gs_base_unknown_cpu_reads_none_and_empty_registry_reports_zero() {
        let registry = PerCpuRegistry::new();
        assert_eq!(registry.gs_base(1), None);
        assert!(registry.is_empty());
        assert_eq!(registry.len(), 0);
    }

    #[test]
    fn msr_constants_match_intel_sdm() {
        assert_eq!(IA32_GS_BASE, 0xC000_0101);
        assert_eq!(IA32_KERNEL_GS_BASE, 0xC000_0102);
        assert_eq!(MAX_CPUS, 64);
    }
}
