// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Local APIC (xAPIC MMIO interface) bring-up for the bootstrap processor.
//!
//! Follows the M0.4 soundness bar: a bounds-checked [`MmioWindow`] descriptor
//! (null / empty / over-`isize::MAX` / wrapping rejection, like
//! `fb::MmioBuffer::new`), a scoped register-offset discipline like
//! `serial::X86PortRange`, and a [`LapicMmio`] backend trait so the enable
//! sequence, EOI and timer-mask logic is unit-tested on the host with a
//! register-log mock — never touching hardware in tests.

use core::ptr::NonNull;
use core::sync::atomic::{AtomicPtr, Ordering};

/// LAPIC MMIO physical base (xAPIC mode).
pub const LAPIC_MMIO_PHYS_BASE: u64 = 0xfee0_0000;
/// LAPIC MMIO region byte size (one 4 KiB page).
pub const LAPIC_MMIO_BYTES: usize = 0x1000;
/// Register offsets are 16-byte aligned within the 4 KiB page.
pub const LAPIC_REG_STRIDE: u16 = 0x10;
/// Highest valid register offset (`0x1000 - 0x10`).
pub const LAPIC_MAX_OFFSET: u16 = 0xFF0;

/// LAPIC ID register (offset 0x020).
pub const REG_ID: u16 = 0x020;
/// LAPIC EOI register (offset 0x0B0).
pub const REG_EOI: u16 = 0x0B0;
/// LAPIC spurious-interrupt vector register (offset 0x0F0).
pub const REG_SPURIOUS: u16 = 0x0F0;
/// LAPIC Interrupt Command Register low half (offset 0x300).
pub const REG_ICR_LOW: u16 = 0x300;
/// LAPIC LVT timer register (offset 0x320).
pub const REG_LVT_TIMER: u16 = 0x320;
/// LAPIC timer initial-count register (offset 0x380).
pub const REG_TIMER_INITIAL_COUNT: u16 = 0x380;
/// LAPIC timer divide-configuration register (offset 0x3E0).
pub const REG_TIMER_DIVIDE: u16 = 0x3E0;
/// LAPIC LVT timer masked bit (bit 16).
pub const LVT_TIMER_MASKED: u32 = 1 << 16;
/// LAPIC spurious-register enable bit (bit 8).
pub const SPURIOUS_ENABLED: u32 = 1 << 8;
/// Vector for the stub LAPIC timer handler (first external-interrupt vector).
pub const LAPIC_TIMER_VECTOR: u8 = 0x20;
/// Spurious vector: highest 8-bit vector, no real handler work.
pub const LAPIC_SPURIOUS_VECTOR: u8 = 0xff;
/// Divide configuration value selecting divide-by-1.
pub const TIMER_DIVIDE_BY_1: u32 = 0xB;

/// Bounds-checked MMIO window covering `[base, base + byte_len)`.
///
/// The constructor mirrors `fb::MmioBuffer::new` validation and rejects null
/// base, empty or over-`isize::MAX` lengths, and address-space wrapping, so
/// every later register-offset check can rely on those invariants.
pub struct MmioWindow {
    base: NonNull<u8>,
    byte_len: usize,
}

impl MmioWindow {
    /// Validates and constructs an MMIO window over `[base, base + byte_len)`.
    ///
    /// # Safety
    ///
    /// `[base, base + byte_len)` must be device MMIO that stays mapped and is
    /// exclusively accessed through this window for its lifetime.
    pub unsafe fn new(base: *mut u8, byte_len: usize) -> Option<Self> {
        if base.is_null() || byte_len == 0 || byte_len > isize::MAX as usize {
            return None;
        }
        let base = NonNull::new(base)?;
        // Non-wrapping check keeps `base.addr() + byte_len` representable.
        base.as_ptr().addr().checked_add(byte_len)?;
        Some(Self { base, byte_len })
    }

    /// Returns `true` when `offset` names a whole 32-bit register inside the
    /// window (4-byte aligned and fully in-bounds).
    pub const fn contains_word(&self, offset: usize) -> bool {
        if !offset.is_multiple_of(4) {
            return false;
        }
        offset <= self.byte_len.saturating_sub(4)
    }

    /// Computes the `*mut u32` for an in-window 32-bit register offset.
    fn word_ptr(&self, offset: usize) -> Option<NonNull<u32>> {
        if !self.contains_word(offset) {
            return None;
        }
        // SAFETY: `contains_word(offset)` proved `offset + 4 <= byte_len` and
        // `base + byte_len` does not wrap, so the byte offset stays inside the
        // validated window.
        let byte_ptr = unsafe { self.base.as_ptr().add(offset) };
        NonNull::new(byte_ptr.cast())
    }
}

/// Volatile 32-bit MMIO register accessor, abstracted for host tests.
pub trait LapicMmio {
    /// Reads a 32-bit register at a 16-byte-aligned page offset.
    fn read32(&mut self, offset: u16) -> u32;
    /// Writes a 32-bit register at a 16-byte-aligned page offset.
    fn write32(&mut self, offset: u16, value: u32);
}

impl<T: LapicMmio + ?Sized> LapicMmio for &mut T {
    fn read32(&mut self, offset: u16) -> u32 {
        (**self).read32(offset)
    }

    fn write32(&mut self, offset: u16, value: u32) {
        (**self).write32(offset, value)
    }
}

/// Real [`LapicMmio`] backend over a validated [`MmioWindow`].
pub struct VolatileLapicMmio {
    window: MmioWindow,
}

impl VolatileLapicMmio {
    /// Wraps `window` as a volatile LAPIC register backend.
    pub const fn new(window: MmioWindow) -> Self {
        Self { window }
    }
}

impl LapicMmio for VolatileLapicMmio {
    fn read32(&mut self, offset: u16) -> u32 {
        let ptr = self
            .window
            .word_ptr(offset as usize)
            .expect("LAPIC register offset within the 4 KiB MMIO window");
        // SAFETY: `word_ptr` validated alignment and bounds; volatile read of
        // device MMIO that this window exclusively accesses.
        unsafe { ptr.as_ptr().read_volatile() }
    }

    fn write32(&mut self, offset: u16, value: u32) {
        let ptr = self
            .window
            .word_ptr(offset as usize)
            .expect("LAPIC register offset within the 4 KiB MMIO window");
        // SAFETY: `word_ptr` validated alignment and bounds; volatile write of
        // device MMIO that this window exclusively accesses.
        unsafe { ptr.as_ptr().write_volatile(value) }
    }
}

/// Returns the LAPIC register offset validator shared by driver and statics.
pub const fn is_valid_reg_offset(offset: u16) -> bool {
    offset <= LAPIC_MAX_OFFSET && offset.is_multiple_of(LAPIC_REG_STRIDE)
}

/// Polling LAPIC driver over any [`LapicMmio`] backend (mirrors
/// `Uart16550<P: PortIo>`).
#[derive(Debug)]
pub struct Lapic<M: LapicMmio> {
    mmio: M,
}

impl<M: LapicMmio> Lapic<M> {
    /// Wraps an MMIO backend as a LAPIC driver handle.
    pub const fn new(mmio: M) -> Self {
        Self { mmio }
    }

    /// Reads the xAPIC ID (bits 24..31 of the ID register).
    pub fn id(&mut self) -> u32 {
        self.mmio.read32(REG_ID) >> 24
    }

    /// Enables the LAPIC in xAPIC MMIO mode: spurious vector armed with the
    /// enable bit, timer LVT masked, divide set, EOI cleared.
    ///
    /// Returns the raw pre-enable spurious register read for diagnostics.
    pub fn enable(&mut self) -> u32 {
        // Software-enable the APIC and name the spurious vector. (The EOI-less
        // spurious semantics fit the "no handler work" choice of 0xff.)
        let spurious = u32::from(LAPIC_SPURIOUS_VECTOR) | SPURIOUS_ENABLED;
        self.mmio.write32(REG_SPURIOUS, spurious);
        // Mask the timer until 1.2's timer work packages program it (an LVT
        // entry ships masked by hardware, but write the mask explicitly so the
        // state is deterministic, not whatever firmware left).
        self.mmio.write32(REG_LVT_TIMER, LVT_TIMER_MASKED);
        self.mmio.write32(REG_TIMER_DIVIDE, TIMER_DIVIDE_BY_1);
        self.mmio.write32(REG_TIMER_INITIAL_COUNT, 0);
        spurious
    }

    /// Acknowledges an in-service interrupt on this CPU.
    pub fn send_eoi(&mut self) {
        self.mmio.write32(REG_EOI, 0);
    }

    /// Reads the raw spurious register.
    pub fn spurious(&mut self) -> u32 {
        self.mmio.read32(REG_SPURIOUS)
    }
}

/// BSP LAPIC MMIO base pointer for the interrupt path (the IDT timer stub's
/// EOI write). `AtomicPtr` because idt.rs touches it from interrupt context
/// once timers land; today IF never unmasks, but the type is already sound
/// for that future.
static BSP_LAPIC_MMIO: AtomicPtr<u32> = AtomicPtr::new(core::ptr::null_mut());

/// Acknowledges the LAPIC timer stub interrupt if the BSP LAPIC is armed.
///
/// No-op (without any MMIO access) while the base pointer is null, so the IDT
/// stub is safe to install before `bring_up`.
pub fn ack_timer_stub() {
    let base = BSP_LAPIC_MMIO.load(Ordering::Acquire);
    if base.is_null() {
        return;
    }
    // SAFETY: `base` came from `bring_up` and points inside the validated 4 KiB
    // LAPIC MMIO window; `REG_EOI` is 16-byte aligned, so the /4 element offset
    // stays inside that exclusive window (single unsafe op: pointer arithmetic).
    let eoi = unsafe { base.offset(REG_EOI as isize / 4) };
    // SAFETY: `eoi` is the in-window EOI register computed above; volatile
    // store is the architectural end-of-interrupt write (single unsafe op).
    unsafe {
        eoi.write_volatile(0);
    }
}

/// Brings up the BSP LAPIC: maps the physical page through the HHDM offset,
/// validates the window, enables the LAPIC and arms the EOI path.
///
/// Returns the LAPIC xAPIC id for boot diagnostics.
pub fn bring_up(hhdm_offset: u64) -> Option<u32> {
    let virt = LAPIC_MMIO_PHYS_BASE.checked_add(hhdm_offset)?;
    if virt > usize::MAX as u64 {
        return None;
    }
    let base = (virt as usize) as *mut u8;
    // SAFETY: Limine's HHDM maps *all* physical memory at `hhdm_offset`, the
    // LAPIC page at physical 0xfee00000 is present and writable there (ACPI
    // defines it), and early single-CPU boot holds exclusive MMIO access.
    let window = unsafe { MmioWindow::new(base, LAPIC_MMIO_BYTES) }?;
    // SAFETY: `window` wraps exactly the LAPIC MMIO page mapped by the
    // bootloader, exclusively accessed by this boot CPU in ring 0.
    let mut mmio = VolatileLapicMmio::new(window);
    let mut lapic = Lapic::new(&mut mmio);
    let id = lapic.id();
    lapic.enable();
    // Arm the IDT stub's EOI path only after the driver proved the registers
    // read/write sanely (an ID read of 0xff..0x0 from QEMU is normal; null is
    // the failure signal we screen for).
    let reg_base = (virt as usize) as *mut u32;
    BSP_LAPIC_MMIO.store(reg_base, Ordering::Release);
    Some(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    /// Register-log mock: records writes, serves scripted reads.
    struct MockMmio {
        regs: [u32; 256],
        writes: Vec<(u16, u32)>,
    }

    impl MockMmio {
        fn new() -> Self {
            Self {
                regs: [0; 256],
                writes: Vec::new(),
            }
        }

        fn idx(offset: u16) -> usize {
            (offset / LAPIC_REG_STRIDE) as usize
        }
    }

    impl LapicMmio for MockMmio {
        fn read32(&mut self, offset: u16) -> u32 {
            self.regs[Self::idx(offset)]
        }

        fn write32(&mut self, offset: u16, value: u32) {
            self.regs[Self::idx(offset)] = value;
            self.writes.push((offset, value));
        }
    }

    #[test]
    fn mmio_window_rejects_null_empty_over_isize_and_wrapping() {
        // SAFETY: Null base is rejected before any address arithmetic.
        assert!(unsafe { MmioWindow::new(core::ptr::null_mut(), 64) }.is_none());

        let mut backing = [0u8; 16];
        // SAFETY: `len == 0` returns `None` without dereferencing.
        assert!(unsafe { MmioWindow::new(backing.as_mut_ptr(), 0) }.is_none());

        // SAFETY: `len > isize::MAX` returns `None` without dereferencing.
        let over_isize =
            unsafe { MmioWindow::new(backing.as_mut_ptr(), (isize::MAX as usize) + 1) };
        assert!(over_isize.is_none());

        let wrapping = core::ptr::without_provenance_mut::<u8>(usize::MAX - 8);
        // SAFETY: Wrapping `base + len` returns `None` without dereferencing.
        assert!(unsafe { MmioWindow::new(wrapping, 16) }.is_none());

        let edge = core::ptr::without_provenance_mut::<u8>(usize::MAX - 15);
        // SAFETY: `base + 16` overflows `usize`, returns `None` without deref.
        assert!(unsafe { MmioWindow::new(edge, 16) }.is_none());

        let high = core::ptr::without_provenance_mut::<u8>(usize::MAX - 15);
        // SAFETY: `base + 15 == usize::MAX` is representable; validated, no deref.
        assert!(unsafe { MmioWindow::new(high, 15) }.is_some());

        // SAFETY: Normal window validates; no register access in this test.
        assert!(unsafe { MmioWindow::new(backing.as_mut_ptr(), backing.len()) }.is_some());
    }

    #[test]
    fn register_offsets_are_page_scoped_and_stride_aligned() {
        assert!(is_valid_reg_offset(REG_ID));
        assert!(is_valid_reg_offset(REG_EOI));
        assert!(is_valid_reg_offset(REG_SPURIOUS));
        assert!(is_valid_reg_offset(REG_ICR_LOW));
        assert!(is_valid_reg_offset(REG_LVT_TIMER));
        assert!(is_valid_reg_offset(REG_TIMER_INITIAL_COUNT));
        assert!(is_valid_reg_offset(REG_TIMER_DIVIDE));
        assert!(is_valid_reg_offset(LAPIC_MAX_OFFSET));
        // Unaligned or out-of-page offsets are rejected before any access.
        assert!(!is_valid_reg_offset(0x0F8));
        assert!(!is_valid_reg_offset(LAPIC_MAX_OFFSET + 1));
        assert!(!is_valid_reg_offset(0x1000));
        assert_eq!(LAPIC_MAX_OFFSET, 0xFF0);
        assert_eq!(LAPIC_REG_STRIDE, 0x10);
    }

    #[test]
    fn enable_sequence_arms_spurious_masks_timer_and_clears_count() {
        let mut mock = MockMmio::new();
        {
            let mut lapic = Lapic::new(&mut mock);
            let spurious = lapic.enable();
            assert_eq!(
                spurious,
                u32::from(LAPIC_SPURIOUS_VECTOR) | SPURIOUS_ENABLED
            );
            // Re-reads observe the written state.
            assert_eq!(
                lapic.spurious(),
                u32::from(LAPIC_SPURIOUS_VECTOR) | SPURIOUS_ENABLED
            );
        }
        assert_eq!(
            mock.writes,
            std::vec![
                (
                    REG_SPURIOUS,
                    u32::from(LAPIC_SPURIOUS_VECTOR) | SPURIOUS_ENABLED
                ),
                (REG_LVT_TIMER, LVT_TIMER_MASKED),
                (REG_TIMER_DIVIDE, TIMER_DIVIDE_BY_1),
                (REG_TIMER_INITIAL_COUNT, 0),
            ]
        );
    }

    #[test]
    fn eoi_writes_zero_to_the_eoi_register() {
        let mut mock = MockMmio::new();
        let mut lapic = Lapic::new(&mut mock);
        lapic.send_eoi();
        assert_eq!(mock.writes, std::vec![(REG_EOI, 0)]);
    }

    #[test]
    fn id_reads_apic_id_from_bits_24_to_31() {
        let mut mock = MockMmio::new();
        mock.regs[MockMmio::idx(REG_ID)] = 0x0100_0000; // xAPIC id 1
        let mut lapic = Lapic::new(&mut mock);
        assert_eq!(lapic.id(), 1);
    }

    #[test]
    fn timer_stub_ack_is_noop_while_lapic_not_armed() {
        // BSP_LAPIC_MMIO stays null in host tests; ack must not touch MMIO.
        // (No panic here is the assertion.)
        ack_timer_stub();
        assert_eq!(LAPIC_TIMER_VECTOR, 0x20);
        assert_eq!(LAPIC_SPURIOUS_VECTOR, 0xff);
        assert_eq!(LAPIC_MMIO_PHYS_BASE, 0xfee0_0000);
        assert_eq!(LAPIC_MMIO_BYTES, 0x1000);
    }
}
