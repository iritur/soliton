/* SPDX-License-Identifier: Apache-2.0 OR MIT */
/* Higher-half x86-64 ELF64 linker script for Limine 12.11.1 (ADR-017).
 *
 * Separates R (.rodata), RX (.text), and RW (.limine_requests/.data/.bss) onto
 * distinct 4 KiB pages with explicit PT_LOAD PHDRs so Limine maps W^X cleanly
 * and mutates Limine request responses in place.
 */

OUTPUT_FORMAT(elf64-x86-64)
ENTRY(_start)

PHDRS
{
    rodata PT_LOAD FLAGS(4); /* R  */
    text   PT_LOAD FLAGS(5); /* RX */
    data   PT_LOAD FLAGS(6); /* RW */
}

SECTIONS
{
    . = 0xffffffff80000000;

    .rodata : {
        *(.rodata .rodata.*)
    } :rodata

    . = ALIGN(0x1000);

    .text : {
        *(.text .text.*)
    } :text

    . = ALIGN(0x1000);

    /* Limine scans between the start and end markers inside the writable RW
     * segment and writes response pointers and base-revision status in place. */
    .limine_requests : {
        KEEP(*(.limine_requests_start))
        KEEP(*(.limine_requests))
        KEEP(*(.limine_requests_end))
    } :data

    .data : {
        *(.data .data.*)
    } :data

    .bss : {
        *(.bss .bss.*)
        *(COMMON)
    } :data

    /DISCARD/ : {
        *(.eh_frame*)
        *(.note .note.*)
        *(.comment)
    }
}
