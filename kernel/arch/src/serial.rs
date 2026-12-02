// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Early COM1 16550 UART serial driver (`0x3f8`) using stable inline assembly
//! (`core::arch::asm!`, zero `#![feature]`, ADR-006).
//!
//! Port I/O is abstracted behind [`PortIo`] so initialization sequences, LSR
//! polling, timeout handling, and newline normalization are unit-tested on the
//! host without hardware access.

use core::fmt;

/// Standard x86-64 COM1 base I/O port.
pub const COM1_PORT: u16 = 0x3f8;

/// 16550 register offsets from the UART base port.
pub const REG_DATA: u16 = 0;
pub const REG_INT_ENABLE: u16 = 1;
pub const REG_FIFO_CTRL: u16 = 2;
pub const REG_LINE_CTRL: u16 = 3;
pub const REG_MODEM_CTRL: u16 = 4;
pub const REG_LINE_STATUS: u16 = 5;

/// Number of contiguous I/O ports accessed by [`Uart16550`] (`REG_DATA..=REG_LINE_STATUS`).
pub const UART_PORT_LEN: u16 = REG_LINE_STATUS + 1;

const _: () = {
    assert!(REG_DATA < UART_PORT_LEN);
    assert!(REG_INT_ENABLE < UART_PORT_LEN);
    assert!(REG_FIFO_CTRL < UART_PORT_LEN);
    assert!(REG_LINE_CTRL < UART_PORT_LEN);
    assert!(REG_MODEM_CTRL < UART_PORT_LEN);
    assert!(REG_LINE_STATUS < UART_PORT_LEN);
};

/// Line Control Register: Divisor Latch Access Bit (115200 baud divisor = 1).
pub const LCR_DLAB: u8 = 0x80;
/// Line Control Register: 8 data bits, no parity, 1 stop bit (8N1).
pub const LCR_8N1: u8 = 0x03;
/// FIFO Control Register: enable FIFO, clear RX/TX queues, 14-byte threshold.
pub const FCR_ENABLE_CLEAR_14: u8 = 0xc7;
/// Modem Control Register: DTR + RTS + OUT2.
pub const MCR_DTR_RTS_OUT2: u8 = 0x0b;
/// Line Status Register: Transmitter Holding Register Empty.
pub const LSR_TX_EMPTY: u8 = 0x20;

/// Bounded LSR poll budget so a missing/disconnected UART never hangs boot.
const TX_WAIT_LIMIT: usize = 100_000;

/// Minimal byte-wide x86 I/O port interface.
pub trait PortIo {
    /// Writes `value` to I/O `port`.
    fn outb(&mut self, port: u16, value: u8);
    /// Reads one byte from I/O `port`.
    fn inb(&mut self, port: u16) -> u8;
}

/// Capability-scoped x86-64 hardware I/O port window covering `[base, base + len)`.
///
/// Safe code handed an `&mut X86PortRange` may only access ports inside its
/// validated range; any out-of-range access panics before executing `in`/`out`.
pub struct X86PortRange {
    base: u16,
    len: u16,
}

impl X86PortRange {
    /// Returns `true` when `[base, base + len)` is a non-empty valid range
    /// inside the 16-bit x86 I/O port space (`0x0000..=0xffff`).
    pub const fn is_valid_range(base: u16, len: u16) -> bool {
        match len.checked_sub(1) {
            Some(last_offset) => base.checked_add(last_offset).is_some(),
            None => false,
        }
    }

    /// Constructs a hardware x86-64 I/O port capability for `[base, base + len)`.
    ///
    /// Returns `None` if `len == 0` or `base + (len - 1)` overflows `u16`.
    ///
    /// # Safety
    /// - Must only be constructed in ring 0 (kernel mode) where x86 port I/O
    ///   instructions are permitted.
    /// - The caller must hold exclusive ownership of every port in
    ///   `[base, base + len)` for the lifetime of the returned handle.
    /// - Every port in `[base, base + len)` must be safe to read/write via
    ///   arbitrary byte values without violating Rust memory safety (e.g., must
    ///   not grant DMA controller or memory-corrupting control ports).
    pub const unsafe fn new(base: u16, len: u16) -> Option<Self> {
        if !Self::is_valid_range(base, len) {
            return None;
        }
        Some(Self { base, len })
    }

    /// Returns the first port in this capability window.
    pub const fn base(&self) -> u16 {
        self.base
    }

    /// Returns the number of contiguous ports in this capability window.
    pub const fn len(&self) -> u16 {
        self.len
    }

    /// Returns `true` if the port window has length zero.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns `true` when `port` lies within `[self.base, self.base + self.len)`.
    pub const fn contains(&self, port: u16) -> bool {
        match port.checked_sub(self.base) {
            Some(offset) => offset < self.len,
            None => false,
        }
    }
}

#[cfg(target_arch = "x86_64")]
impl PortIo for X86PortRange {
    #[inline]
    fn outb(&mut self, port: u16, value: u8) {
        assert!(
            self.contains(port),
            "port {port:#x} outside X86PortRange ({:#x}, len {})",
            self.base,
            self.len
        );
        // SAFETY: `self.contains(port)` verified `port` is inside the range
        // exclusively granted to `X86PortRange::new` in ring 0. `nomem` is
        // intentionally omitted because port I/O can have device-visible memory
        // side effects or trigger VM exits and must stay ordered after prior
        // MMIO writes.
        unsafe {
            core::arch::asm!(
                "out dx, al",
                in("dx") port,
                in("al") value,
                options(nostack, preserves_flags),
            );
        }
    }

    #[inline]
    fn inb(&mut self, port: u16) -> u8 {
        assert!(
            self.contains(port),
            "port {port:#x} outside X86PortRange ({:#x}, len {})",
            self.base,
            self.len
        );
        let value: u8;
        // SAFETY: `self.contains(port)` verified `port` is inside the range
        // exclusively granted to `X86PortRange::new` in ring 0. `nomem` is
        // intentionally omitted so port reads stay strictly ordered with prior
        // MMIO writes and device state transitions.
        unsafe {
            core::arch::asm!(
                "in al, dx",
                in("dx") port,
                out("al") value,
                options(nostack, preserves_flags),
            );
        }
        value
    }
}

/// Polling 16550 UART driver parameterized over its [`PortIo`] backend.
pub struct Uart16550<P: PortIo> {
    base: u16,
    io: P,
}

impl<P: PortIo> Uart16550<P> {
    /// Creates a UART handle targeting `base` (e.g. [`COM1_PORT`]).
    ///
    /// Returns `None` if `base + REG_LINE_STATUS` would overflow `u16`,
    /// preventing register offsets from wrapping onto low I/O ports.
    pub fn new(base: u16, io: P) -> Option<Self> {
        base.checked_add(REG_LINE_STATUS)?;
        Some(Self { base, io })
    }

    /// Returns the UART base I/O port.
    pub const fn base_port(&self) -> u16 {
        self.base
    }

    #[inline]
    const fn reg(&self, offset: u16) -> u16 {
        debug_assert!(offset <= REG_LINE_STATUS);
        self.base + offset
    }

    /// Configures the 16550 UART for 115200 baud, 8N1, FIFO enabled, polling mode.
    pub fn init(&mut self) {
        self.io.outb(self.reg(REG_INT_ENABLE), 0x00);
        self.io.outb(self.reg(REG_LINE_CTRL), LCR_DLAB);
        self.io.outb(self.reg(REG_DATA), 0x01); // 115200 baud divisor low
        self.io.outb(self.reg(REG_INT_ENABLE), 0x00); // divisor high
        self.io.outb(self.reg(REG_LINE_CTRL), LCR_8N1);
        self.io.outb(self.reg(REG_FIFO_CTRL), FCR_ENABLE_CLEAR_14);
        self.io.outb(self.reg(REG_MODEM_CTRL), MCR_DTR_RTS_OUT2);
    }

    /// Waits for the transmitter holding register to drain and writes `byte`.
    /// Returns `false` if the UART never reports ready within [`TX_WAIT_LIMIT`].
    pub fn write_raw_byte(&mut self, byte: u8) -> bool {
        for _ in 0..TX_WAIT_LIMIT {
            if (self.io.inb(self.reg(REG_LINE_STATUS)) & LSR_TX_EMPTY) != 0 {
                self.io.outb(self.reg(REG_DATA), byte);
                return true;
            }
            core::hint::spin_loop();
        }
        false
    }

    /// Writes a single byte, translating `\n` into `\r\n` for serial terminals.
    pub fn write_byte(&mut self, byte: u8) {
        if byte == b'\n' {
            let _ = self.write_raw_byte(b'\r');
        }
        let _ = self.write_raw_byte(byte);
    }

    /// Consumes the driver and returns the underlying [`PortIo`] backend.
    #[cfg(test)]
    pub(crate) fn into_io(self) -> P {
        self.io
    }
}

impl<P: PortIo> fmt::Write for Uart16550<P> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for byte in s.bytes() {
            self.write_byte(byte);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::fmt::Write as _;
    use std::vec::Vec;

    struct MockPortIo {
        writes: Vec<(u16, u8)>,
        lsr_script: Vec<u8>,
        lsr_reads: usize,
        default_lsr: u8,
    }

    impl MockPortIo {
        fn new(lsr_script: Vec<u8>, default_lsr: u8) -> Self {
            Self {
                writes: Vec::new(),
                lsr_script,
                lsr_reads: 0,
                default_lsr,
            }
        }
    }

    impl PortIo for MockPortIo {
        fn outb(&mut self, port: u16, value: u8) {
            self.writes.push((port, value));
        }

        fn inb(&mut self, port: u16) -> u8 {
            assert_eq!(port, COM1_PORT + REG_LINE_STATUS);
            let idx = self.lsr_reads;
            self.lsr_reads += 1;
            self.lsr_script
                .get(idx)
                .copied()
                .unwrap_or(self.default_lsr)
        }
    }

    #[test]
    fn init_emits_115200_8n1_register_sequence() {
        let mut uart = Uart16550::new(COM1_PORT, MockPortIo::new(Vec::new(), LSR_TX_EMPTY))
            .expect("COM1_PORT fits in u16 port space");
        uart.init();
        let io = uart.into_io();
        assert_eq!(
            io.writes,
            std::vec![
                (COM1_PORT + REG_INT_ENABLE, 0x00),
                (COM1_PORT + REG_LINE_CTRL, LCR_DLAB),
                (COM1_PORT + REG_DATA, 0x01),
                (COM1_PORT + REG_INT_ENABLE, 0x00),
                (COM1_PORT + REG_LINE_CTRL, LCR_8N1),
                (COM1_PORT + REG_FIFO_CTRL, FCR_ENABLE_CLEAR_14),
                (COM1_PORT + REG_MODEM_CTRL, MCR_DTR_RTS_OUT2),
            ]
        );
    }

    #[test]
    fn write_waits_for_lsr_tx_empty_and_translates_newlines() {
        // First two polls report busy, then ready for all remaining bytes.
        let mock = MockPortIo::new(std::vec![0x00, 0x00, LSR_TX_EMPTY], LSR_TX_EMPTY);
        let mut uart = Uart16550::new(COM1_PORT, mock).expect("COM1_PORT fits");
        writeln!(uart, "M0 ok").unwrap();
        let io = uart.into_io();

        let emitted: Vec<u8> = io
            .writes
            .iter()
            .map(|&(port, b)| {
                assert_eq!(port, COM1_PORT + REG_DATA);
                b
            })
            .collect();
        assert_eq!(emitted, b"M0 ok\r\n");
        // 2 busy polls + 7 ready polls (M, 0, ' ', o, k, \r, \n) = 9 LSR reads.
        assert_eq!(io.lsr_reads, 9);
    }

    #[test]
    fn write_raw_byte_bails_when_uart_never_becomes_ready() {
        let mock = MockPortIo::new(Vec::new(), 0x00);
        let mut uart = Uart16550::new(COM1_PORT, mock).expect("COM1_PORT fits");
        assert!(!uart.write_raw_byte(b'X'));
        let io = uart.into_io();
        assert!(io.writes.is_empty());
        assert_eq!(io.lsr_reads, TX_WAIT_LIMIT);
    }

    #[test]
    fn uart_new_rejects_base_port_overflow_above_0xfffa() {
        assert!(Uart16550::new(0xfffb, MockPortIo::new(Vec::new(), 0)).is_none());
        assert!(Uart16550::new(u16::MAX, MockPortIo::new(Vec::new(), 0)).is_none());

        let high_valid = Uart16550::new(0xfffa, MockPortIo::new(Vec::new(), 0))
            .expect("0xfffa + REG_LINE_STATUS == 0xffff");
        assert_eq!(high_valid.base_port(), 0xfffa);
    }

    #[test]
    fn port_range_validates_bounds_and_contains_exclusively_granted_ports() {
        assert!(!X86PortRange::is_valid_range(COM1_PORT, 0));
        assert!(!X86PortRange::is_valid_range(0xffff, 2));
        assert!(!X86PortRange::is_valid_range(0xfffb, UART_PORT_LEN));
        assert!(X86PortRange::is_valid_range(0xffff, 1));
        assert!(X86PortRange::is_valid_range(0xfffa, UART_PORT_LEN));
        assert!(X86PortRange::is_valid_range(COM1_PORT, UART_PORT_LEN));

        let com1 = X86PortRange {
            base: COM1_PORT,
            len: UART_PORT_LEN,
        };
        assert_eq!(com1.base(), COM1_PORT);
        assert_eq!(com1.len(), UART_PORT_LEN);
        assert!(!com1.is_empty());
        assert!(!com1.contains(COM1_PORT - 1));
        assert!(com1.contains(COM1_PORT));
        assert!(com1.contains(COM1_PORT + REG_LINE_STATUS));
        assert!(!com1.contains(COM1_PORT + UART_PORT_LEN));
        assert!(!com1.contains(0x00f4)); // QEMU debug exit
        assert!(!com1.contains(0x0064)); // PS/2 / reset
        assert!(!com1.contains(0x0cf8)); // PCI config

        let top = X86PortRange {
            base: 0xffff,
            len: 1,
        };
        assert!(top.contains(0xffff));
        assert!(!top.contains(0xfffe));
        assert!(!top.contains(0x0000));
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    #[should_panic(expected = "outside X86PortRange")]
    fn port_range_outb_panics_on_out_of_range_port() {
        let mut com1 = X86PortRange {
            base: COM1_PORT,
            len: UART_PORT_LEN,
        };
        com1.outb(0x00f4, 0x10);
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    #[should_panic(expected = "outside X86PortRange")]
    fn port_range_inb_panics_on_out_of_range_port() {
        let mut com1 = X86PortRange {
            base: COM1_PORT,
            len: UART_PORT_LEN,
        };
        let _ = com1.inb(0x0cfc);
    }
}
