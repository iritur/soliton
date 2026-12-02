// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Soliton x86-64 higher-half kernel binary entry point (`soliton-kernel`).
//!
//! Booted by Limine 12.11.1 (base revision 3, ADR-017) with a linear UEFI GOP
//! framebuffer and COM1 16550 serial console.

#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(not(target_os = "none"))]
fn main() {}

#[cfg(target_os = "none")]
mod kernel_entry {
    use core::fmt::Write as _;
    use core::sync::atomic::{Ordering, fence};
    #[cfg(feature = "qemu-exit")]
    use sol_arch::QEMU_DEBUG_EXIT_PORT;
    use sol_arch::fb::{FramebufferConsole, FramebufferInfo, MmioBuffer};
    use sol_arch::limine::{LIMINE_BASE_REVISION, LIMINE_FRAMEBUFFER_REQUEST, markers_intact};
    #[cfg(feature = "qemu-exit")]
    use sol_arch::serial::PortIo as _;
    use sol_arch::serial::{COM1_PORT, UART_PORT_LEN, Uart16550, X86PortRange};
    use sol_arch::{QEMU_DEBUG_EXIT_FAILURE, QEMU_DEBUG_EXIT_SUCCESS, write_boot_banner};

    /// Higher-half kernel entry point invoked directly by Limine 12.11.1
    /// (`ENTRY(_start)` in `kernel/arch/linker-x86_64.ld`, explicit `"sysv64"` ABI,
    /// ADR-006).
    #[unsafe(no_mangle)]
    pub extern "sysv64" fn _start() -> ! {
        // SAFETY: `_start` runs in ring 0 on the bootstrap processor with
        // exclusive ownership of COM1 (`0x3f8..=0x3fd`) during early single-CPU
        // boot; COM1 registers are safe byte-wide serial UART I/O ports.
        let Some(port_io) = (unsafe { X86PortRange::new(COM1_PORT, UART_PORT_LEN) }) else {
            exit_or_halt(QEMU_DEBUG_EXIT_FAILURE);
        };
        let Some(mut serial) = Uart16550::new(COM1_PORT, port_io) else {
            exit_or_halt(QEMU_DEBUG_EXIT_FAILURE);
        };
        serial.init();

        if !markers_intact() || !LIMINE_BASE_REVISION.is_supported() {
            let _ = writeln!(
                serial,
                "Soliton boot error: Limine base revision 3 unsupported"
            );
            exit_or_halt(QEMU_DEBUG_EXIT_FAILURE);
        }

        // SAFETY: Limine populates `LIMINE_FRAMEBUFFER_REQUEST.response` before
        // jumping to `_start`, and the response structure stays alive and
        // immutable for the lifetime of the kernel.
        let fb_resp = unsafe { LIMINE_FRAMEBUFFER_REQUEST.response() };
        let fb_opt = fb_resp.and_then(|resp| {
            // SAFETY: Limine guarantees `framebuffers[0]` points to a valid,
            // aligned `Framebuffer` descriptor when `framebuffer_count > 0`.
            unsafe { resp.first_framebuffer() }
        });

        let gop_dims = fb_opt.map(|fb| (fb.width, fb.height, fb.bpp));

        // Render Soliton banner, profile/feature summary, GOP dimensions, and
        // `M0 ok` to the UEFI GOP framebuffer via volatile MMIO stores before
        // logging to COM1 so any harness watching serial for `M0 ok` sees a
        // completed framebuffer.
        if let Some(fb) = fb_opt
            && let Some(info) = FramebufferInfo::from_limine(fb)
            && let Some((addr, byte_len)) = fb.validated_buffer_bounds()
            && let Some(mmio) = {
                // SAFETY: `validated_buffer_bounds` enforces non-null `addr`,
                // `0 < byte_len <= isize::MAX`, and non-wrapping `addr + byte_len`;
                // Limine maps the GOP framebuffer linearly for `height * pitch`
                // writable MMIO bytes, and single-CPU early boot holds exclusive
                // writer access for the scope of `console`.
                unsafe { MmioBuffer::new(addr, byte_len) }
            }
        {
            let scale = if info.width >= 800 && info.height >= 600 {
                2
            } else {
                1
            };
            let mut console = FramebufferConsole::with_storage(mmio, info)
                .with_scale(scale)
                .with_margins(16, 16);
            console.clear();
            let _ = write_boot_banner(&mut console, gop_dims);
        }

        // Order all GOP MMIO writes (and flush write-combining buffers) strictly
        // ahead of COM1 `M0 ok` and QEMU `isa-debug-exit` port I/O.
        fence(Ordering::SeqCst);

        // Mirror the exact boot banner and `M0 ok` marker to COM1 serial.
        let _ = write_boot_banner(&mut serial, gop_dims);

        exit_or_halt(QEMU_DEBUG_EXIT_SUCCESS);
    }

    pub(super) fn exit_or_halt(code: u8) -> ! {
        #[cfg(feature = "qemu-exit")]
        {
            // SAFETY: Ring-0 early boot with exclusive ownership of QEMU's
            // single `isa-debug-exit` port `0xf4` (disjoint from COM1 `0x3f8..=0x3fd`).
            if let Some(mut io) = unsafe { X86PortRange::new(QEMU_DEBUG_EXIT_PORT, 1) } {
                io.outb(QEMU_DEBUG_EXIT_PORT, code);
            }
        }
        let _ = code;
        halt_forever()
    }

    fn halt_forever() -> ! {
        // SAFETY: Clearing interrupts in ring 0 ensures subsequent `hlt` sleeps
        // permanently on real hardware or VMware instead of resuming on an IRQ.
        unsafe {
            core::arch::asm!("cli", options(nomem, nostack));
        }
        loop {
            // SAFETY: Ring-0 idle halt instruction; interrupts are disabled.
            unsafe {
                core::arch::asm!("hlt", options(nomem, nostack));
            }
        }
    }
}

#[cfg(all(not(test), target_os = "none"))]
#[panic_handler]
fn panic(info: &core::panic::PanicInfo<'_>) -> ! {
    use core::fmt::Write as _;
    use sol_arch::QEMU_DEBUG_EXIT_FAILURE;
    use sol_arch::serial::{COM1_PORT, UART_PORT_LEN, Uart16550, X86PortRange};

    // SAFETY: Ring-0 fatal panic handler on the single bootstrap processor;
    // execution never resumes `_start`, so claiming COM1 (`0x3f8..=0x3fd`) for
    // best-effort diagnostics cannot alias a live caller.
    if let Some(io) = unsafe { X86PortRange::new(COM1_PORT, UART_PORT_LEN) }
        && let Some(mut serial) = Uart16550::new(COM1_PORT, io)
    {
        let _ = writeln!(serial, "Soliton kernel panic: {info}");
    }
    kernel_entry::exit_or_halt(QEMU_DEBUG_EXIT_FAILURE);
}
