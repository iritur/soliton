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

/// Real x86-64 hardware I/O port backend using `in`/`out` instructions.
pub struct X86PortIo {
    _private: (),
}

impl X86PortIo {
    /// Constructs a hardware x86-64 I/O port accessor.
    ///
    /// # Safety
    /// Must only be constructed in ring 0 (kernel mode) where x86 port I/O
    /// instructions are permitted and the caller has exclusive ownership of the
    /// I/O ports subsequently passed to [`PortIo::outb`]/[`PortIo::inb`].
    pub const unsafe fn new() -> Self {
        Self { _private: () }
    }
}

#[cfg(target_arch = "x86_64")]
impl PortIo for X86PortIo {
    #[inline]
    fn outb(&mut self, port: u16, value: u8) {
        // SAFETY: `X86PortIo::new` requires ring-0 execution and exclusive
        // ownership of the target I/O port; `out` does not touch memory/stack.
        unsafe {
            core::arch::asm!(
                "out dx, al",
                in("dx") port,
                in("al") value,
                options(nomem, nostack, preserves_flags),
            );
        }
    }

    #[inline]
    fn inb(&mut self, port: u16) -> u8 {
        let value: u8;
        // SAFETY: `X86PortIo::new` requires ring-0 execution and exclusive
        // ownership of the target I/O port; `in` does not touch memory/stack.
        unsafe {
            core::arch::asm!(
                "in al, dx",
                in("dx") port,
                out("al") value,
                options(nomem, nostack, preserves_flags),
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
    pub const fn new(base: u16, io: P) -> Self {
        Self { base, io }
    }

    /// Returns the UART base I/O port.
    pub const fn base_port(&self) -> u16 {
        self.base
    }

    /// Configures the 16550 UART for 115200 baud, 8N1, FIFO enabled, polling mode.
    pub fn init(&mut self) {
        self.io.outb(self.base + REG_INT_ENABLE, 0x00);
        self.io.outb(self.base + REG_LINE_CTRL, LCR_DLAB);
        self.io.outb(self.base + REG_DATA, 0x01); // 115200 baud divisor low
        self.io.outb(self.base + REG_INT_ENABLE, 0x00); // divisor high
        self.io.outb(self.base + REG_LINE_CTRL, LCR_8N1);
        self.io.outb(self.base + REG_FIFO_CTRL, FCR_ENABLE_CLEAR_14);
        self.io.outb(self.base + REG_MODEM_CTRL, MCR_DTR_RTS_OUT2);
    }

    /// Waits for the transmitter holding register to drain and writes `byte`.
    /// Returns `false` if the UART never reports ready within [`TX_WAIT_LIMIT`].
    pub fn write_raw_byte(&mut self, byte: u8) -> bool {
        for _ in 0..TX_WAIT_LIMIT {
            if (self.io.inb(self.base + REG_LINE_STATUS) & LSR_TX_EMPTY) != 0 {
                self.io.outb(self.base + REG_DATA, byte);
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
    pub fn into_io(self) -> P {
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
        let mut uart = Uart16550::new(COM1_PORT, MockPortIo::new(Vec::new(), LSR_TX_EMPTY));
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
        let mut uart = Uart16550::new(COM1_PORT, mock);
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
        let mut uart = Uart16550::new(COM1_PORT, mock);
        assert!(!uart.write_raw_byte(b'X'));
        let io = uart.into_io();
        assert!(io.writes.is_empty());
        assert_eq!(io.lsr_reads, TX_WAIT_LIMIT);
    }
}
