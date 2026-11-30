> **Soliton research dossier — study 08 of 15.** Prepared 2026-11-30 by an automated researcher from primary sources; evidence classes are defined in [00-methodology.md](00-methodology.md) §3.3. Nothing was built or run. Independent verification: [verify/08-building-blocks.md](verify/08-building-blocks.md); any corrections are recorded in the addendum at the end of this file.

# Building blocks and toolchain facts for a new Rust OS (state of 2026-11)

Researcher: "building blocks" thread of the parallel OS study. Snapshot time (UTC):
2026-11-30T14:02Z–15:05Z (host clock, `date -u`).

Evidence classes: **[CODE path:symbol]** read in source · **[DOC url]** project docs · **[PAPER url]** ·
**[CLAIM url]** author/community statement without independent evidence · **[INFERRED]** my reasoning.
"Verified" means I read it in a clone or fetched it from the registry. "Lock" means a crate name
appears in a project's `Cargo.lock` on its default branch (a lock file lists *every* workspace
member, including host-side tools, so "in lock" is a necessary, not sufficient, condition for
"use in the kernel").

## 0. Scope and selection method

**Scope.** Reusable crates for a kernel and a native userland, plus the Rust toolchain facts that
decide how such a project is built and tested. GUI/toolkit crates are out of scope except the
text/i18n foundation listed by the brief.

**Selection method (reproducible).**
1. Candidate names from the brief were resolved against crates.io. Names that returned HTTP 404
   do not exist on crates.io (several were garbled or are git-only). Checked and **not on
   crates.io**: `uefi-rs` (crate is `uefi`), `acpica-rs`, `gpt_mbr`, `netstack-lwip`, `pic-8259`,
   `gicv2`, `gicv3`, `ddcd`, `hpet`, `pc-beep`, `uart-pl011`, `pcie-types`, `xhci-context`,
   `usb4rust`, `elfring`, `frame-allocator`, `ahci`, `ahcid`, `e1000`, `e1000d`, `x86bootimage`,
   `pagetables`, `x86_64-x2apic`, `kernel-sync`, `icu_plural`, `fluent-resolv`, `osdk`.
   `nvme` exists but every version is yanked.
2. Version, release date, licence, yank state and per-version downloads:
   `curl -s -A 'os-research-catalog (…)' https://crates.io/api/v1/crates/<name>` piped through
   `grep -o` for `max_stable_version`, `newest_version` and each version's
   `num … created_at … downloads … yanked … license` fields (fetched 2026-11-30 14:05–14:20 UTC).
   `d=` below is the all-time download count of that version as reported by the API.
3. Runtime dependencies of the key crates:
   `GET /api/v1/crates/<name>/<version>/dependencies`, non-dev kinds only.
4. "Who uses it": `grep -A1 -E '^name = "(…)"' Cargo.lock | paste - -` on the lock files of
   Asterinas (local clone `repos/asterinas` @ `8c3943b217c97c05123b1af301f660cfa380e557`,
   2026-11-30), Theseus (`repos/theseus` @ `1fbfe567075a65ed749b6680db1aeb538819c70c`,
   **2024-09-22** — the newest commit on `theseus_main`), the Redox kernel
   (`repos/b1-redox-kernel` @ `8d5f77538b42d4468da5e821b373ac9df512e393`, 2026-11-27) and, fetched
   from raw.githubusercontent.com on 2026-11-30 (default branch, commit SHA not recorded):
   `oxidecomputer/hubris/Cargo.lock` (732 packages), `hermit-os/kernel/Cargo.lock` (530),
   `Starry-OS/starry/Cargo.lock` (348).
5. Toolchain facts were read in a shallow sparse clone of `rust-lang/rust`:
   `repos/b2-rust` @ `75a3786afbc93bbddf2c0259033b63957b45ace1` (commit 2026-11-30T09:06:50Z,
   branch `main`, cloned 2026-11-30T14:17:55Z). Paths cited are relative to that clone.
6. A second clone, `rust-osdev/acpica-rs`, **failed** (GitHub asked for credentials, i.e. the
   repository does not exist under that name); clones used: 1 of the 4 allowed.

**Caveats.** The no_std/alloc column is taken from each crate's stated purpose and its dependency
list; I did not open every manifest, so entries there are [INFERRED] unless a README is cited.
Download counts measure the whole ecosystem, not OS-project use. Web search was rate-limited
during the session; items I could not read from a primary page are listed in §6.

## 1. Catalog tables

Legend for verdicts: **take** = adopt as is · **evaluate** = plausible, needs a focused review ·
**skip** = do not use. "Lic" is the SPDX string crates.io holds for the newest version.

### 1.1 Boot and firmware

| crate | latest version + date | lic | health | no_std / alloc | key deps | verdict |
|---|---|---|---|---|---|---|
| bootloader | 0.11.17, 2026-07-27 (d=45 568); the 0.9 line is still patched: 0.9.35, 2026-07-07 (d=30 006) | MIT OR Apache-2.0 | active; two maintained lines | kernel side: `bootloader_api`, no_std; the build crate is host-side | host: anyhow, fatfs, serde_json, tempfile, bootloader-boot-config, build-dep llvm-tools; opt gpt, mbrman | **evaluate** — own README calls it "experimental"; x86_64 only, BIOS+UEFI; needs nightly + llvm-tools [DOC README] |
| uefi (uefi-rs) | 0.41.0, 2026-09-21 (d=66 721) | MIT OR Apache-2.0 (observed for 0.37–0.41; `uefi-services` ≤0.25 was MPL-2.0) | very active: 0.37→0.41 between 2026-03 and 2026-09 | no_std, `alloc` feature | bitflags, cfg-if, log, ptr_meta, ucs2, uefi-macros, uefi-raw, uguid | **take** — safe UEFI wrapper; uefi-raw for firmware-side ABI types [DOC README] |
| uefi-services | 0.26.0, 2025-06-25 | MIT OR Apache-2.0 | quiet for 17 months | no_std + alloc | — | **evaluate** — boot-services runtime (alloc, logger, GOP) |
| ovmf-prebuilt | 0.2.9, 2026-06-06 | MIT OR Apache-2.0 | active | n/a (test asset) | — | **take** for QEMU CI |
| limine | 0.6.5, 2026-06-07 (d=75 019) | MIT OR Apache-2.0 | active | no_std | none required | **evaluate** — third-party Rust protocol/builder crate (robotman2412/limine-boot-rust), not the official Limine repository [crates.io repository field] |
| limine-protocol | 0.5.0, 2023-06-28 | MIT | stale | no_std | — | **skip** (third-party, Jess4Tech/limine-protocol) |
| multiboot2 | 0.28.0, 2026-09-04 (d=543) | MIT/Apache-2.0 | active (0.25.1→0.28.0 in three weeks; 0.26.0 yanked) | no_std | bitflags, elf, log, multiboot2-common, ptr_meta, thiserror, uefi-raw | **take** if GRUB is a boot path; Asterinas locks 0.24.1 |
| multiboot2-common | 0.7.0, 2026-09-02 | MIT/Apache-2.0 | active | no_std | — | take (companion) |
| multiboot | 0.8.0, 2022-04-25 | MIT | frozen | no_std | — | **skip** (Multiboot 1) |
| acpi | stable 6.1.1, 2026-03-08 (d=140 360); pre-release 7.0.0-pre2, 2026-11-15 | MIT/Apache-2.0 | active | no_std without allocator for static tables; `alloc` feature for the rest and for AML [DOC README] | bit_field, bitflags, byteorder, log, pci_types, spinning_top | **take** for table parsing; AML coverage **evaluate** |
| aml | 0.16.4, 2023-06-13 | MIT/Apache-2.0 | no release for 3.4 years | no_std + alloc | — | **evaluate** — the AML interpreter used by `acpi` ≤6 and by Starry; stale |
| acpica-rs | not on crates.io; no GitHub repo under rust-osdev | unknown | unknown | — | — | **not verified** — see §5/§6 |
| x86bootimage | 404 | — | — | — | — | skip |

### 1.2 Architecture and platform

| crate | latest version + date | lic | health | no_std / alloc | key deps | verdict |
|---|---|---|---|---|---|---|
| x86_64 | stable 0.15.5, 2026-07-11 (d=642 826); rc 0.16.0-rc.0, 2026-09-24 | MIT/Apache-2.0 | active; README: MSRV 1.98 without nightly features [DOC] | no_std | bit_field, bitflags, const_fn, rustversion, volatile; `nightly` feature adds `abi_x86_interrupt`, `step_trait` | **take** — paging, frame types, IDT/GDT/TSS |
| x86 | 0.52.0, 2022-10-18 (d=1.93 M) | MIT | frozen 4 years, still in Asterinas/Hermit/Starry locks; Redox locks 0.47.0 | no_std | — | **evaluate** — instruction/register definitions; use raw-cpuid for CPUID |
| raw-cpuid | 11.6.0, 2025-09-05 (d=106.8 M) | MIT | healthy | no_std | bitflags | **take** |
| x2apic | 0.5.1, 2026-10-18 | MIT/Apache-2.0 | maintained | no_std | bit, bitflags, paste, raw-cpuid, x86_64 | **take/evaluate**; Starry locks 0.5.0 |
| pic8259 | 0.11.0, 2024-03-11 | Apache-2.0/MIT | frozen (complete) | no_std | x86_64 | **take** |
| apic | 0.1.0, 2019-09-04 | MIT | dead | — | — | **skip** |
| arm-gic | 0.11.0, 2026-11-13 | MIT OR Apache-2.0 | very active (0.8→0.11 in 2026); hosted on Arm's `arm-firmware-crates` (trustedfirmware.org) | no_std | arm-sysregs, bitflags, safe-mmio, thiserror, zerocopy | **take**; Hermit locks 0.10.0 |
| aarch64-cpu | 12.0.0, 2026-11-14 | MIT/Apache-2.0 | very active (11.2→12.0 since 2025-11); rust-embedded | no_std | tock-registers (build: arm-targets) | **take**; Hermit and Starry lock 11.2.0 |
| aarch64-paging | 0.12.3, 2026-10-22 | MIT OR Apache-2.0 | active; Google | no_std | bitflags, thiserror | **evaluate** — alternative AArch64 page-table crate |
| aarch64 | 0.0.14, 2025-04-26 | MIT/Apache-2.0 | slow, pre-1.0 | no_std | — | **evaluate** |
| riscv | 0.16.1, 2026-05-28 | MIT OR Apache-2.0 (older: ISC) | active | no_std | critical-section, embedded-hal, pastey, riscv-types (+ riscv-macros) | **take/evaluate** — drags embedded-hal/critical-section in |
| sbi-rt / sbi-spec | 0.0.4 / 0.0.9, 2026-05-13 | MulanPSL-2.0 OR MIT | maintained (RustSBI org), still 0.0.x | no_std | sbi-spec | **take**; Asterinas, Hermit, Starry, Redox all lock sbi-rt |
| sbi | 0.3.0, 2024-12-17 | MPL-2.0 | superseded by sbi-rt | — | — | **skip** |
| riscv-rt | 0.18.0 | MIT OR Apache-2.0 | active | MCU runtime | — | **skip** (MCU reset vector/startup) |
| loongarch64 | 0.2.6, 2026-04-14 | MIT | active | no_std | bit_field, bitflags | **take** if LoongArch matters; Asterinas OSTD depends on it [DOC ostd/Cargo.toml] |
| uart_16550 | 0.9.0, 2026-10-16 | MIT OR Apache-2.0 | very active (0.6→0.9 in 2026) | no_std | bitflags | **take**; Asterinas 0.3.2, Hermit 0.8.1, Starry 0.4.0 |
| pl011 | 0.1.1, 2023-08-11 | Apache-2.0 | tiny, stale | — | — | **evaluate** (PL011 is ~100 lines to write) |
| ps2 / ps2-mouse | 0.2.0, 2021-07-13 / 0.1.4, 2021-06-03 | MIT / MIT-Apache | frozen 5 years | no_std | — | **evaluate**; Theseus locks ps2 0.1.0 |
| usb-device | 0.3.2, 2024-03-06 (d=4.05 M) | MIT | mature | no_std | heapless, portable-atomic | **evaluate** — USB *device* stack core, not host |
| usbd-serial / usbd-hid / usbd-ethernet | 0.2.2, 2024-04-22 / 0.10.2, 2026-09-02 / 0.4.0, 2025-05-18 | MIT / MIT-Apache / MIT | ok | no_std | usb-device | **evaluate** (function drivers only) |
| xhci | 0.9.2, 2023-07-19 | MIT OR Apache-2.0 | stale 3 years | no_std | accessor, bit_field, num-derive, num-traits, paste | **skip** — device-side xHCI, not a host stack |
| rtcc | 0.4.0, 2025-10-10 | MIT OR Apache-2.0 | ok | embedded | embedded-hal | **skip** (external I2C RTC chips) |
| qemu-exit | 4.0.0, 2026-05-06 | MIT OR Apache-2.0 | ok | no_std | — | **take** for tests |
| rndr | 0.7.0, 2026-11-30 | MIT | brand new (0.3.1→0.7.0 in one month); EntasisLabs | no_std | — | **evaluate** (ARM FEAT_RNDR) |
| amoeba | 2.0.1, 2026-10-04 | MIT | negligible use | — | — | skip |
| ddcd, hpet, pc-beep, gicv2, gicv3, uart-pl011, pic-8259, pagetables | 404 on crates.io | — | — | — | — | not available from the registry |

### 1.3 Memory and allocation

| crate | latest version + date | lic | health | no_std / alloc | key deps | verdict |
|---|---|---|---|---|---|---|
| linked_list_allocator | 0.10.6, 2026-04-14 | Apache-2.0/MIT | mature, slow | no_std | none required | **take** as bootstrap heap; Redox kernel pins 0.9.0 [CODE], Theseus 0.9.1 |
| talc | 5.1.1, 2026-09-09 | MIT | active (5 releases in 2026) | no_std | allocator-api2, lock_api | **take/evaluate** — Hermit locks 5.1.1 |
| bitmap-allocator | 0.4.6, 2026-06-03 | Apache-2.0 | active (rcore-os) | no_std | — | **take** for the physical frame allocator; Starry locks 0.2.1 |
| buddy_system_allocator | 0.13.0, 2026-03-30 | MIT | active (ArceOS lineage) | no_std | none required | **take** for frames/heap; Starry locks 0.12.0 |
| buddy-alloc | 0.6.0, 2024-10-15 | MIT | quiet | no_std | — | evaluate |
| good_memory_allocator | 0.1.7, 2022-11-09 | MIT | stale 4 years | — | — | **skip** |
| slabmalloc | 0.11.0, 2022-08-24 | MIT | stale 4 years | — | — | **skip** |
| embedded-alloc | 0.7.0, 2026-01-03 | MIT OR Apache-2.0 | ok | MCU heap init helper | linked_list_allocator | **skip** for a kernel |
| heapless | 0.9.4, 2026-11-18 (d=724 k) | MIT OR Apache-2.0 | very active | no_std | hash32, stable_deref_trait | **take** |
| bumpalo | 3.20.4, 2026-11-13 | MIT OR Apache-2.0 | very active | alloc arena | — | **evaluate** (per-CPU/irq-frame arenas) |
| allocator-api2 | 0.2.22, 2026-11-26 | MIT OR Apache-2.0 | maintained | no_std | — | **evaluate** — need fades with Rust 1.100's stable `Allocator` (§3) |
| dlmalloc | 0.2.14, 2026-05-16 | MIT/Apache-2.0 | maintained (rust-lang) | no_std + alloc | — | reference allocator |
| Page-table crates | see x86_64, aarch64-paging, riscv, loongarch64 | — | — | — | — | x86_64's `structures::paging` is the de-facto x86_64 choice |

### 1.4 Device and bus

| crate | latest version + date | lic | health | no_std / alloc | key deps | verdict |
|---|---|---|---|---|---|---|
| virtio-drivers | 0.13.0, 2026-03-03 (d=141 k) | MIT | active (rcore-os community, not rust-vmm) | no_std | bitflags, enumn, log, safe-mmio, thiserror, zerocopy | **take** — PCI/MMIO transports, block, net, console, input, …; Starry locks 0.7.5 |
| virtio-queue | 0.18.0, 2026-07-07 | Apache-2.0 AND BSD-3-Clause | active | VM-oriented | log, virtio-bindings, vm-memory, vmm-sys-util | **evaluate** — pulls vm-memory; prefer virtio-drivers' queue in a kernel |
| pci_types | 0.10.1, 2026-02-03 | MIT/Apache-2.0 | ok | no_std | bit_field, bitflags | **take** — types only, no enumeration; Hermit and Starry lock it |
| pcie | 0.7.1, 2026-09-09 | MIT | small; rcore-os/tgoskits | no_std | — | evaluate |
| pci | 0.0.1, 2015-12-28 | MIT/Apache-2.0 | dead | — | — | **skip** |
| nvme | 0.2.2, all versions yanked | — | — | — | — | **none available** |
| ahci, e1000 | 404 | — | — | — | — | **none available** |
| fdt | 0.2.0-alpha3, 2026-10-01; stable 0.1.5, 2023-02-05 | MPL-2.0 | maintained, low activity | no_std | none | **take**; Asterinas, Hermit lock 0.1.5; Redox kernel uses a git rev [CODE] |
| device_tree | 1.1.0, 2016-06-28 | MIT | dead | — | — | **skip** |
| embedded-hal | 1.0.0, 2024-01-09 (d=19.4 M) | MIT OR Apache-2.0 | frozen/stable | no_std traits | — | **take** as the driver trait layer |
| embedded-io / embedded-io-async | 0.7.1, 2025-10-01 / 0.7.0, 2025-09-30 | MIT OR Apache-2.0 | ok | no_std | — | **take** (blocking/async Read-Write traits) |
| i2c / spi | 0.1.0, 2018 / 0.1.0, 2026-03-03 (d=245) | MIT / MIT-Apache | dead / nascent | — | — | **skip**; write drivers against embedded-hal |
| embedded-sdmmc | 0.10.0, 2026-08-10 | MIT OR Apache-2.0 | active | no_std | embedded-hal | **evaluate** |
| sdmmc | 0.1.0, 2026-01-28 | GPL-3.0-or-later OR Apache-2.0 OR MIT | nascent | — | — | evaluate |

### 1.5 Network and entropy

| crate | latest version + date | lic | health | no_std / alloc | key deps | verdict |
|---|---|---|---|---|---|---|
| smoltcp | 0.14.0, 2026-08-17 (d=1.41 M) | 0BSD | healthy (0.11→0.14 during 2026) | no_std, `alloc` optional | bitflags, byteorder, cfg-if, heapless, managed (+ opt defmt, libc, log) | **take**; Asterinas 0.11.0, Hermit 0.14.0, Theseus 0.10.0, Hubris 0.9.1 |
| ethox | 0.0.2, 2020-02-08 | AGPL-3.0-only | dead | — | — | **skip** |
| netstack-lwip | 404 | — | — | — | — | none |
| embassy-net | 0.9.1, 2026-04-16 | MIT OR Apache-2.0 | active | no_std | smoltcp + embassy timer/executor | **evaluate** (couples to embassy) |
| network-interface | 2.0.5, 2026-01-03 | MIT OR Apache-2.0 | active | std | libc | userland helper only |
| rand_core | 0.9.3 and 0.10.1, 2026-09-02 / 2026-04-13 | MIT OR Apache-2.0 | active | no_std | — | **take** (`TryCryptoRng` is the kernel-side contract) |
| rand | 0.10.4, 2026-11-15 | MIT OR Apache-2.0 | active | alloc | rand_core | take for userland |
| rand_chacha | 0.10.0, 2026-02-02 | MIT OR Apache-2.0 | active | no_std | ppv-lite86, rand_core, zerocopy [INFERRED] | **take/evaluate** (fast CSPRNG from a seed) |
| getrandom | 0.4.3, 2026-06-17 (d=280 M) | MIT OR Apache-2.0 | active | no_std | — | needs an OS backend for a new target — see §6 |

### 1.6 Storage, file systems, compression, ELF

| crate | latest version + date | lic | health | no_std / alloc | key deps | verdict |
|---|---|---|---|---|---|---|
| redoxfs | 0.9.1, 2026-07-01 | "non-standard" per crates.io | active in Redox | — | — | **evaluate** — own on-disk format, not Linux-compatible |
| ext4 | 0.9.0, 2021-01-28 | MIT | stale 5 years on crates.io | — | — | **evaluate** — no maintained Linux-FS crate; Asterinas' lock has no `ext4` entry |
| fatfs | 0.3.6, 2023-01-17 (d=1.88 M) | MIT | frozen 3 years, complete | no_std + alloc [INFERRED] | none | **take** for EFI system partition; Theseus locks 0.4.0 |
| gpt | 4.1.0, 2025-03-16 | MIT | ok | — | crc32fast, uuid [INFERRED] | **take** |
| mbr | 0.2.2, 2017-07-25 | MIT | dead | — | — | evaluate |
| fs-verity | 0.2.0, 2023-06-09 | MIT OR Apache-2.0 | quiet | — | — | **evaluate** (library-side Merkle tree, not a kernel hook) |
| fuser | 0.19.0, 2026-11-20 | MIT | very active | std | libc, nix [INFERRED] | **take** as the VFS model reference for userland FS |
| fuse | 0.3.1, 2017-11-08 | MIT | dead | — | — | **skip** |
| xmas-elf | 0.10.0, 2025-03-26 | Apache-2.0 OR MIT | ok | no_std | — | **take**; Asterinas, Theseus, Starry lock it |
| object | 0.41.0, 2026-11-10 | Apache-2.0 OR MIT | very active | no_std + alloc [INFERRED] | — | **take** — Redox kernel pins 0.37.1 [CODE] |
| elf / goblin | 0.8.0, 2025-05-14 / 0.10.7, 2026-05-28 | MIT / MIT | ok / active | no_std + alloc [INFERRED] | goblin: plain, scroll | **evaluate** |
| lz4_flex | 0.14.2, 2026-11-15 | MIT | very active | no_std support [INFERRED] | none | **take** (pure Rust) |
| lz4 | 1.28.1, 2025-01-07 | MIT | ok | C bindings | lz4-sys | userland |
| zstd / zstd-safe | 0.14.5 / 8.4.0, 2026-11-24 | BSD-3-Clause | very active | C library (zstd-sys, cc) | — | userland |
| miniz_oxide | 0.9.1, 2026-03-13 | MIT OR Zlib OR Apache-2.0 | active | no_std + alloc | — | take (pure Rust deflate) |

### 1.7 Async and concurrency

| crate | latest version + date | lic | health | no_std / alloc | key deps | verdict |
|---|---|---|---|---|---|---|
| embassy-executor | 0.10.0, 2026-03-20 (d=1.22 M) | MIT OR Apache-2.0 | very active | no_std | cordyceps, critical-section, embassy-executor-macros, embassy-executor-timer-queue, document-features | **evaluate** — interrupt/timer-driven MCU executors, not a kernel scheduler |
| async-task | 4.7.1, 2024-04-27 (d=181 M) | Apache-2.0 OR MIT | mature, low churn | no_std + alloc [INFERRED] | portable-atomic (opt) | **take** — building block for a custom executor; Hermit locks it |
| futures | 0.3.34, 2026-08-11 | MIT OR Apache-2.0 | active | no_std + alloc without default features | — | **take** (primitives) |
| futures-lite | 2.6.1, 2025-08-04 | Apache-2.0 OR MIT | active | no_std + alloc | — | take |
| heapless | 0.9.4 (SPSC queue, Vec, String, Deque, IndexMap) | — | — | no_std | — | **take** |
| ringbuf | 0.6.0, 2026-10-30 | MIT OR Apache-2.0 | active | no_std | — | **take** |
| crossbeam-queue / crossbeam-deque | 0.3.14 / 0.8.8, 2026-09-05 | MIT OR Apache-2.0 | active | std-oriented; no_std not verified | crossbeam-utils | **evaluate** |
| spinning_top | 0.4.0, 2026-11-02 | MIT OR Apache-2.0 | active (0.2→0.4 in 2026) | no_std | lock_api | **take**; Redox kernel pins 0.2.5 |
| lock_api | 0.5.0, 2026-10-21 | MIT OR Apache-2.0 | active | no_std | scopeguard | **take** |
| parking_lot | 0.13.0, 2026-10-21 | MIT OR Apache-2.0 | active | std | lock_api, parking_lot_core | userland only |
| atomic | 0.6.1, 2025-06-20 | Apache-2.0/MIT | ok | no_std | — | take/evaluate |
| portable-atomic | 1.15.0, 2026-08-09 | Apache-2.0 OR MIT | active | no_std | — | only for targets lacking 64-bit atomics |
| percpu | 0.4.0, 2026-04-03 | GPL-3.0-or-later OR Apache-2.0 OR MulanPSL-2.0 | active (arceos-org) | no_std | cfg-if, percpu_macros, x86 (x86_64); opt kernel_guard | **take/evaluate** — the only maintained per-CPU crate; Starry locks 0.2.3-preview.1 |
| intrusive-collections | 0.9.7 | MIT/Apache-2.0 | mature | no_std | memoffset | **take**; Asterinas, Theseus, Starry lock it |
| critical-section | 1.2.0, 2024-10-16 | MIT OR Apache-2.0 | frozen | no_std | — | embedded only |
| embassy-sync | 0.8.0, 2026-03-20 | MIT OR Apache-2.0 | active | no_std | critical-section, heapless | evaluate |
| spin | 0.12.3, 2026-08-17 (0.9 line also updated) | MIT | legacy line still patched | no_std | — | prefer lock_api + spinning_top |
| irq | 0.2.3, 2020-03-08 | 0BSD | dead | — | — | **skip** |

### 1.8 Kernel support libraries

| crate | latest version + date | lic | health | no_std / alloc | key deps | verdict |
|---|---|---|---|---|---|---|
| log | 0.4.35, 2026-10-30 | MIT OR Apache-2.0 | active | no_std | none | **take** (facade) |
| tracing-core | 0.1.36, 2025-12-18 | MIT | active | no_std-capable core [INFERRED] | once_cell [INFERRED] | **evaluate**; Redox kernel and Hermit lock it |
| defmt | 1.2.0 and legacy 0.3.101, 2026-10-15 | MIT OR Apache-2.0 | active | no_std | bitflags, defmt-macros | **take/evaluate** — deferred formatting over a wire; Asterinas, Hermit, Starry lock it |
| bitflags | 2.13.2, 2026-09-10 | MIT OR Apache-2.0 | active | no_std | — | **take** |
| bit_field | 0.10.4, 2026-11-10 | MIT OR Apache-2.0 | active | no_std | — | **take** |
| bitbybit / bilge / modular-bitfield | 2.0.1, 2026-07-31 / 0.5.0, 2026-09-18 / 0.13.1, 2025-12-06 | MIT / MIT-Apache / MIT-Apache | active | proc macros | — | **evaluate** — pick one register-layout macro family |
| zerocopy | 0.8.66, 2026-11-25 | BSD-2-Clause OR Apache-2.0 OR MIT | very active | no_std | zerocopy-derive | **take** |
| byteorder | 1.5.0, 2023-10-06 | Unlicense OR MIT | frozen, complete | no_std | — | take |
| hashbrown | 0.17.2, 2026-11-22 | MIT OR Apache-2.0 | very active | no_std (`default-features = false`) | none required | **take**; every surveyed project locks it |
| cfg-if | 1.0.5, 2026-09-16 | MIT OR Apache-2.0 | active | build-time | — | **take** |
| rustversion / autocfg | 1.0.23, 2026-07-07 / 1.5.1, 2026-05-22 | MIT-Apache / Apache-2.0 OR MIT | active | build-time | — | take |
| static_assertions | 1.1.0, 2019-11-03 | MIT OR Apache-2.0 | frozen | — | — | evaluate (const assertions now largely in core) |
| volatile | 0.6.1, 2024-06-06 | MIT OR Apache-2.0 | ok | no_std | — | **take**; x86_64, Asterinas, Hermit, Starry |
| arrayvec | 0.7.9, 2026-11-28 | MIT OR Apache-2.0 | active | no_std | — | **take**; Redox kernel pins 0.7.8 |
| once_cell | 1.21.4, 2026-03-12 | MIT OR Apache-2.0 | active | no_std with `race` [INFERRED] | — | take |
| pin-project | 1.2.0, 2026-11-19 | Apache-2.0 OR MIT | active | proc macro | — | take |
| libc | 0.2.191, 2026-10-16; 1.0.0-alpha.5 in beta | MIT OR Apache-2.0 | active | userland | — | see §3.6 |
| nix | 0.32.0, 2026-11-14 | MIT | active | std | libc | userland |
| unwinding | 0.2.11, 2026-11-06 | MIT OR Apache-2.0 | active; nbdd0121/unwinding | no_std | gimli | **take** — pure-Rust unwinder; Asterinas OSTD depends on it [DOC] |
| rustc-demangle | 0.1.28, 2026-07-08 | MIT/Apache-2.0 | active | no_std + alloc | — | **take**; Redox kernel pins it |
| gimli / addr2line / object | 0.34.0, 2026-06-25 / 0.27.1, 2026-08-01 / 0.41.0, 2026-11-10 | MIT-Apache / Apache-2.0 OR MIT / Apache-2.0 OR MIT | very active | no_std + alloc | — | **take** (in-kernel backtraces) |
| naked-function | 0.1.5, 2023-04-13 | MIT OR Apache-2.0 | obsolete | — | — | **skip** — `#[unsafe(naked)]` is stable since 1.88 |
| compiler_builtins | 0.1.160, 2025-05-30 (crates.io release lags the tree) | MIT AND Apache-2.0 WITH LLVM-exception AND (MIT OR Apache-2.0) | via build-std | — | — | use through `-Zbuild-std`, not as a cargo dependency |
| panic-halt / panic-abort | 1.0.0, 2024-10-25 / 0.3.2, 2019-10-16 | MIT-Apache / MIT-Apache | frozen | no_std | — | take |
| libm | 0.2.16, 2026-01-24 | MIT | active | no_std | — | only if not using compiler-builtins' math |
| bindgen / cc | 0.73.2, 2026-09-08 / 1.12.0, 2026-11-27 | BSD-3-Clause / MIT OR Apache-2.0 | very active | build-time | — | **take** for C interop (ACPICA and friends) |

### 1.9 Crypto and security

| crate | latest version + date | lic | health | no_std / alloc | key deps | verdict |
|---|---|---|---|---|---|---|
| aes-gcm | 0.11.1, 2026-08-21 | Apache-2.0 OR MIT | active | no_std [INFERRED] | aead, cipher | **take** |
| chacha20poly1305 | 0.11.0, 2026-06-28 | Apache-2.0 OR MIT | active | no_std [INFERRED] | aead, cipher | **take** |
| sha2 | 0.11.2, 2026-11-25 | MIT OR Apache-2.0 | active | no_std [INFERRED] | digest | **take** |
| blake3 | 1.8.8, 2026-11-26 | CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception | very active | no_std + alloc | — | **take** (fast hashing/integrity) |
| hkdf | 0.13.0, 2026-03-30 | MIT OR Apache-2.0 | active | no_std [INFERRED] | hmac, digest | **take** |
| ed25519-dalek / x25519-dalek | 3.0.0, 2026-07-06 | BSD-3-Clause | active | no_std [INFERRED] | curve25519-dalek | **take** |
| p256 | 0.14.0, 2026-07-03 | Apache-2.0 OR MIT | active | no_std [INFERRED] | elliptic-curve | take |
| rsa | 0.10.0, 2026-11-08 (22 release candidates before it) | MIT OR Apache-2.0 | just left RC | no_std [INFERRED] | num-bigint-dig | **evaluate** (needed for RSA secure-boot signatures) |
| ml-kem / ml-dsa | 0.3.4 / 0.1.2, 2026-10-31 | Apache-2.0 OR MIT | new | no_std [INFERRED] | — | evaluate |
| hpke | 0.15.2, 2026-11-26 | MIT/Apache-2.0 | active | — | hpke-rs-crypto, serde | evaluate |
| aead / cipher / crypto-common / digest / signature | 0.6.1 / 0.5.2 / 0.2.2 / 0.11.3 / 3.0.0 (2026) | MIT-Apache / Apache-2.0 OR MIT | mid-migration to new majors | no_std | — | **take** — pin one RustCrypto generation per dependency tree |
| ring | 0.17.14, 2025-03-11 | Apache-2.0 AND ISC | no release for 20 months on the 0.17 line | C/asm | cc | userland; Hermit lock has it |
| aws-lc-rs | 1.19.0, 2026-10-28 | ISC AND (Apache-2.0 OR ISC) | very active | C/C++ build | cmake/cc | userland |
| rustls | 0.23.46 stable, 2026-10-14; 0.24.0-dev.3, 2026-11-12 | Apache-2.0 OR ISC OR MIT | very active | std | ring or aws-lc-rs | userland TLS |
| rustls-pki-types | 1.16.0, 2026-11-10 | MIT OR Apache-2.0 | active | no_std-capable [INFERRED] | — | **take** |
| getrandom | 0.4.3, 2026-06-17 | MIT OR Apache-2.0 | active | no_std | backend per target | see §6 for new targets |
| secrecy | 0.10.3, 2024-10-09 | Apache-2.0 OR MIT | frozen | no_std | — | take |
| zeroize | 1.9.2, 2026-11-17 | Apache-2.0 OR MIT | active | no_std | — | **take** |
| constant_time_eq | 0.6.2, 2026-11-25 | CC0-1.0 OR MIT-0 OR Apache-2.0 | active | no_std | — | **take** |
| tss-esapi | 7.7.0, 2026-04-24; 8.0.0-alpha.4, 2026-10-09 | Apache-2.0 | active | std, C (tss-esapi-sys) | — | userland; no kernel TPM2 stack — see §5 |

### 1.10 Text and i18n foundation (userland)

| crate | latest version + date | lic | health | no_std / alloc | key deps | verdict |
|---|---|---|---|---|---|---|
| unicode-bidi | 0.3.18, 2024-12-16 | MIT OR Apache-2.0 | frozen (fine) | no_std | — | **take** |
| unicode-normalization | 0.1.26, 2026-10-16 | (MIT OR Apache-2.0) AND Unicode-3.0 | active | no_std | tinyvec | **take** |
| unicode-segmentation | 1.13.3, 2026-06-01 | MIT OR Apache-2.0 | active | no_std | — | **take** |
| unicode-width | 0.2.3, 2026-10-28 | MIT OR Apache-2.0 | active | no_std | — | **take** |
| unicode-casing / -properties / -script / -ident | 0.1.1, 2025-09-02 / 0.1.5, 2026-10-31 / 0.5.9, 2026-11-02 / 1.0.27, 2026-10-12 | MIT / Unicode-3.0 / MIT-Apache / Unicode-3.0 | active | no_std | — | **take** |
| skrifa / read-fonts | 0.50.0 / 0.47.0, 2026-11-10 | MIT OR Apache-2.0 | very active (Fontations) | no_std + alloc [INFERRED] | — | **take** |
| swash | 0.2.10, 2026-07-17 | Apache-2.0 OR MIT | active on the 0.2 line | alloc | skrifa, read-fonts, yoke [INFERRED] | **take** |
| rustybuzz | 0.20.1, 2024-11-12 | MIT | frozen 2 years | alloc | ttf-parser | **skip** in favour of swash 0.2 |
| ttf-parser | 0.25.1, 2024-11-29 | MIT OR Apache-2.0 | frozen | no_std | — | superseded by read-fonts |
| fontdb | 0.24.0, 2026-07-29 | MIT | active | std | — | **take** (font database) |
| font-kit | 0.14.3, 2025-05-26 | MIT OR Apache-2.0 | slow | std, C backends (CoreText/DirectWrite/FreeType) | — | **evaluate** |
| harfbuzz-rs | 3.0.1, 2026-10-21 | MIT | new major, tiny use | C (harfbuzz-sys) | — | **evaluate** (reference shaper) |
| icu + components (icu_normalizer, icu_segmenter, icu_collator, icu_datetime, icu_locale, icu_properties, icu_provider, icu_provider_blob) | 2.4.0, 2026-10-22 | Unicode-3.0 | active, roughly quarterly | no_std + alloc [INFERRED] | zerovec, zerofrom, yoke, tinystr, writeable, fixed_decimal | **take** (ICU4X 2.x) |
| fluent / fluent-bundle / fluent-syntax | 0.17.0 / 0.16.0 / 0.12.0, 2025-05-22/23 | Apache-2.0 OR MIT | no release for 18 months | alloc | fluent-langneg, intl-memoizer, unic-langid | **evaluate** |
| fluent-langneg | 0.14.2, 2025-10-23 | Apache-2.0 OR MIT | ok | — | unic-langid | evaluate |
| intl_pluralrules | 7.0.2, 2022-10-19 | Apache-2.0/MIT | stale | — | — | **skip** (ICU4X plural rules) |
| intl-memoizer | 0.5.3, 2025-05-22 | Apache-2.0 OR MIT | quiet | — | — | evaluate |

### 1.11 Verification and testing

| tool / crate | latest version + date | lic | health | what it needs | verdict |
|---|---|---|---|---|---|
| Kani | 0.68.0, 2026-09-16 (0.67.0 2026-01-16; 0.66.0 2025-11-06) [DOC releases page] | MIT OR Apache-2.0 | 2–4 releases a year | its own pinned nightly (0.68: nightly-2026-08-21) and CBMC 6.11.0 | **take** — see §4 |
| Miri | nightly component [CODE README] | MIT OR Apache-2.0 | tracks nightly | nightly | **take** for pure no_std modules on a hosted target |
| loom | 0.7.3, 2026-11-08 | MIT | revived after 2.5 years (0.7.2 was 2024-04-23) | std (runs on host) | **take** for host-model tests of lock code |
| shuttle | 0.9.10, 2026-11-05 | Apache-2.0 OR MIT | active | std | **evaluate** |
| libafl / libafl_qemu | 0.16.1, 2026-08-11 | MIT OR Apache-2.0 | active | QEMU binary instrumentation for `libafl_qemu` | **take** for syscall/driver fuzzing |
| libfuzzer-sys / cargo-fuzz / arbitrary | 0.4.13, 2026-06-04 / 0.13.2, 2026-06-09 / 1.5.0, 2026-10-06 | (MIT OR Apache-2.0) AND NCSA / MIT / MIT-Apache | active | nightly + sanitizer | **take** for host-side parser fuzzing |
| bolero | 0.13.7, 2026-10-03 | MIT | active | front end over libFuzzer/AFL/honggfuzz | evaluate |
| honggfuzz / afl | 0.5.63, 2026-11-22 / 0.19.0, 2026-11-27 | MIT/Apache-2.0/Unlicense/WTFPL / Apache-2.0 | active | external fuzzers | evaluate |
| proptest | 1.12.0, 2026-10-10 | MIT OR Apache-2.0 | active | std | **take** |
| Verus (`vstd`) | weekly snapshots, e.g. vstd 0.0.0-2026-11-29-0413 | MIT | very active (5 012 commits) [DOC repo page] | its own rustc fork + Z3 | **evaluate** — see §4 |
| creusot-contracts | 0.8.0, 2025-12-09 | LGPL-2.1-or-later | active | Creusot toolchain (Why3/alt-ergo) | evaluate |
| prusti-contracts | 0.3.7, 2026-11-23 | MPL-2.0 | active | Prusti (Viper backend) | evaluate |

### 1.12 Build helpers

| crate | latest version + date | lic | verdict |
|---|---|---|---|
| xbuild (cargo-xbuild) | 0.2.0, 2022-12-21 | Apache-2.0 OR MIT | **skip** — superseded by `cargo -Zbuild-std` |
| bootimage | 0.10.5, 2026-08-03 | MIT/Apache-2.0 | evaluate (only with the `bootloader` crate) |
| cargo-binutils | 0.4.0, 2025-08-26 | MIT OR Apache-2.0 | **take** (rust-objcopy/rust-objdump) |
| cargo-osdk | 0.19.0, 2026-10-12 | MPL-2.0 | evaluate — Asterinas' kernel build/test framework |
| ovmf-prebuilt, qemu-exit | 0.2.9 / 4.0.0 | MIT-Apache | **take** for QEMU CI |

## 2. The 10 most decision-relevant entries

### 2.1 `x86_64` — the x86_64 hardware crate

**What.** "Library to program x86_64 hardware": x86_64-specific instructions (e.g. TLB flush),
registers (control registers, MSRs) and structures (page tables, IDT/GDT/TSS frames) [DOC
https://github.com/rust-osdev/x86_64]. **Health signals.** Stable 0.15.5 (2026-07-11, 642 826
downloads); 0.16.0-rc.0 (2026-09-24); README states MSRV 1.98 when no nightly features are
enabled; repo page shows 1 652 commits, 945 stars, 161 forks, 26 open issues, 15 open PRs. Five
runtime dependencies only (bit_field, bitflags, const_fn, rustversion, volatile). The `nightly`
feature (`abi_x86_interrupt`, `step_trait`) is optional [crates.io feature list for 0.16.0-rc.0].
**Who uses it (lock files).** Asterinas 0.15.5, Hermit 0.15.5, Starry 0.15.4, Theseus 0.14.9.
**Counter-signal.** The Redox kernel does not depend on it: `kernel/Cargo.toml` @ `8d5f7753` lists
arrayvec, bitfield, bitflags, fdt (git), hashbrown, linked_list_allocator, slab, smallvec, spin,
object, rustc-demangle plus in-tree `rmm` (page tables) and `redox_syscall`; only `x86` 0.47.0
reaches it through the lock [CODE]. **API stability.** Pre-1.0: 0.14→0.15 (2024-11) and
0.15→0.16 (in RC) are breaking releases; pin `=0.15.x`. **Decision.** Take for register/IDT/GDT/
TSS/page-table types behind an internal `arch` facade; do not build on `abi_x86_interrupt` —
`#[unsafe(naked)]` entry stubs are stable since 1.88 (§3). I did not re-read the mapper API
(`RecursivePageTable`/`MappedPageTable`) this session, so claims about its flexibility are
[INFERRED] from prior knowledge.

### 2.2 `uefi` (uefi-rs) — the UEFI application crate

**What.** Safe wrapper over boot services, runtime services, tables and protocols; sibling crates
`uefi-raw` (ABI types for firmware or loaders) and `uefi-macros` (entry point) [DOC README]. It is
the crate a new OS uses for its own boot loader or for a "starter" that sets up the machine.
**Health.** 0.41.0 released 2026-09-21; five minors between 2026-03-23 and 2026-09-21; 66 721
downloads of the newest version, 440 940 of 0.37.0. Licence: MIT OR Apache-2.0 for every `uefi`
release I sampled (0.37–0.41); the companion `uefi-services` carried MPL-2.0 up to 0.25 and
switched with 0.26.0 [crates.io]. Eight runtime
dependencies (bitflags, cfg-if, log, ptr_meta, ucs2, uefi-macros, uefi-raw, uguid); no C code
[crates.io dependencies]. **Who uses it.** Asterinas locks 0.37.0, Starry 0.36.1; the repo builds
a `uefi-test-runner` application that runs the crate's integration tests in QEMU/OVMF [DOC
README]. The Rust targets `x86_64-unknown-uefi` and `aarch64-unknown-uefi` are Tier 2 with
std marked "?" [CODE platform-support.md]. **API stability.** Every 0.x minor breaks; budget for
a quarterly update. **Decision.** Take. Build the loader as a separate UEFI application crate
(target `*-unknown-uefi`) so the kernel itself never carries UEFI types.

### 2.3 Boot path: `bootloader`, `limine`, `multiboot2`

**What.** `bootloader` 0.11.17 (2026-07-27) is rust-osdev's "experimental x86_64 bootloader that
works on both BIOS and UEFI", buildable without extra host tools but needing nightly Rust plus
`llvm-tools-preview`; kernels are built for the stock `x86_64-unknown-none` (BIOS) and
`x86_64-unknown-uefi` (UEFI) targets [DOC README]. `limine` 0.6.5 (2026-06-07, 75 019 downloads,
no required dependencies) is the Rust protocol/builder crate of the Limine boot loader;
`limine-protocol` is an abandoned third-party alternative (last release 2023). `multiboot2`
0.28.0 (2026-09-04) parses the Multiboot 2 information structure for GRUB-booted kernels.
**Health signals.** `bootloader` maintains two lines (0.9.35 and 0.11.17 both released in
2026-07; 30 006 and 45 568 downloads); `multiboot2` ships roughly monthly (one yanked release,
0.26.0) and now depends on `uefi-raw`, `elf`, `ptr_meta`, `thiserror` [crates.io]. `limine` is a
third-party Rust protocol/builder crate for the Limine boot loader (repository
robotman2412/limine-boot-rust, not the official Limine project) and `limine-protocol`
(Jess4Tech) is a second, abandoned third-party binding (last release 2023) [crates.io
repository fields]. **Who uses
what.** Asterinas: `multiboot2` 0.24.1 + `uefi` 0.37.0; Starry: `uefi` 0.36.1; Theseus:
`multiboot2` 0.14.0 [locks]. **Decision [INFERRED].** For a general-purpose OS the boot chain is
small (page tables, GDT/IDT stubs, memory map, framebuffer, load kernel) and should be owned:
write a UEFI loader on `uefi` and keep Limine as a development harness. Use `bootloader` only for
prototypes — its own README calls it experimental and it is x86_64-only.

### 2.4 `acpi` — table parsing and AML

**What.** Searches for the RSDP, enumerates tables and exposes raw structures "without an
allocator, for example for use from a bootloader"; richer interfaces and "a dynamic interpreter
for AML" are behind the `alloc` feature [DOC README]. **Health.** Stable 6.1.1 (2026-03-08,
140 360 downloads); 7.0.0-pre1/pre2 published 2026-10-23/2026-11-15 — a v7 is in preparation.
The AML interpreter was split into the `aml` crate, whose last release 0.16.4 is from 2023-06-13.
Dependencies: bit_field, bitflags, byteorder, log, pci_types, spinning_top. **Who uses it.**
Asterinas 5.2.0, Hermit 6.1.1, Starry 6.1.1 (+ `aml` 0.16.4), Theseus 0.1.0 [locks].
`acpica-rs` (a Rust binding to the C reference implementation) is not on crates.io and has no
repository under rust-osdev — the Asterinas tree mentions "acpica" only in a Nix package that
builds OVMF [CODE rg]. **API stability.** Pre-1.0 with major reworks between 5.x, 6.x and 7.x.
**Decision.** Take for boot-time table parsing (MADT, FADT, HPET, MCFG). For a desktop-grade
platform layer (suspend/resume, thermal, battery, ACPI events, `_PRT` routing, device methods)
assume an in-house AML effort or a C-ACPICA binding [INFERRED]; this is gap #1 in §5.

### 2.5 `smoltcp` — the TCP/IP stack

**What.** 0BSD-licensed no_std TCP/IP stack (IPv4/IPv6, TCP/UDP/ICMP, DHCP, DNS via sockets) with
the application owning the polling loop and the device abstraction. **Health.** 0.14.0 on
2026-08-17 (1.41 M downloads); 0.12.0 (2024-11) → 0.13.0 (2026-03) → 0.14.0; runtime deps
bitflags, byteorder, cfg-if, heapless, managed; optional defmt/log/libc features [crates.io].
**Who uses it.** Asterinas 0.11.0, Hermit 0.14.0, Theseus 0.10.0, Hubris 0.9.1 [locks];
embassy-net builds on it. It is the only Rust network stack with real production deployment that
I could identify; `ethox` is dead (AGPL, last release 2020) and there is no lwIP binding on
crates.io. **API stability.** Minor releases break (socket handles, `Interface` API changed in
each of 0.12–0.14) — pin the minor. **Decision.** Take for bring-up, control plane and drivers'
management channel. **Not verified:** throughput/latency numbers, WiFi/offload support, and how
its cooperative `poll` model maps onto a multi-queue NIC with NAPI-style budgeting [INFERRED:
plan an adapter layer].

### 2.6 `virtio-drivers` (rcore-os)

**What.** Guest-side drivers for virtio devices (block, network, console, input, GPU, …) over PCI
and MMIO transports, with its own virtqueue implementation. **Health.** 0.13.0 on 2026-03-03
(141 335 downloads); 0.9.0 (2025-01) → 0.13.0 = four breaking minors in 14 months; MIT; runtime
deps bitflags, enumn, log, safe-mmio, thiserror, zerocopy, optional embedded-io [crates.io].
Maintainer: the community repository rcore-os/virtio-drivers (crates.io repository field) — not
rust-vmm, which maintains the sibling VM-side crates (`virtio-queue`, `virtio-bindings`)
[INFERRED from their dependencies]. Sibling `virtio-queue` 0.18.0 (Apache-2.0 AND BSD-3-Clause) is the VM-oriented queue library and
pulls in `vm-memory`, `vmm-sys-util`, `virtio-bindings`. **Who uses it.** Starry 0.7.5 [lock]; it
is absent from the Asterinas, Hermit and Redox kernel locks, which means those projects drive
virtio with in-tree drivers [INFERRED from absence]. **API stability.** Pre-1.0 and actively
reshaped. **Decision.** Take for the first storage/network/console devices on QEMU, KVM and
Firecracker-style VMs; isolate behind the kernel's own driver interfaces (block/net/console) so
the crate can be swapped or forked. Do not take `virtio-queue`/`vm-memory` into a kernel.

### 2.7 Allocators: `talc`, `bitmap-allocator`, `buddy_system_allocator`, `linked_list_allocator`

**What.** Heap allocators and physical-frame allocators. **Health (crates.io).** `talc` 5.1.1
(2026-09-09, MIT; five releases in 2026; deps allocator-api2, lock_api); `bitmap-allocator` 0.4.6
(2026-06-03, Apache-2.0); `buddy_system_allocator` 0.13.0 (2026-03-30, MIT; no required deps;
ArceOS lineage); `linked_list_allocator` 0.10.6 (2026-04-14; no required deps). Stale:
`good_memory_allocator` (2022), `slabmalloc` (2022). **Who uses what.** Hermit locks `talc`
5.1.1; Starry locks `buddy_system_allocator` 0.12.0 and `bitmap-allocator` 0.2.1; the Redox
kernel pins `linked_list_allocator` 0.9.0 as its heap plus in-tree `rmm` for frames [CODE
Cargo.toml]; Theseus locks 0.9.1. **API stability.** All implement `GlobalAlloc`, which is
stable; their own configuration APIs are pre-1.0. Rust 1.100 stabilized the `Allocator` trait,
`Box::new_in` and `Vec::new_in` (§3), so per-subsystem allocators no longer need nightly
[CODE RELEASES.md]. **Decision.** Take `linked_list_allocator` for the bootstrap heap and
`buddy_system_allocator` or `bitmap-allocator` for the frame allocator; evaluate `talc` for the
general heap. **Not verified:** no allocator benchmark on a kernel-like workload was found;
measure before choosing [INFERRED].

### 2.8 The no_std data-structure base: `heapless`, `hashbrown`, `zerocopy`

**What.** Fixed-capacity collections (`heapless`: Vec, String, Deque, SPSC queue, IndexMap), the
hash map used by `std` itself (`hashbrown`), and derive-based, provenance-checked transmutes
(`zerocopy`). **Health.** `heapless` 0.9.4 (2026-11-18; deps hash32, stable_deref_trait;
rust-embedded); `hashbrown` 0.17.2 (2026-11-22; no required dependencies when default features
are off); `zerocopy` 0.8.66 (2026-11-25; BSD-2-Clause OR Apache-2.0 OR MIT; 66 patch-level
releases in the 0.8 line — very active, also a sign of churn). **Who uses them (locks).** `heapless` appears in
Asterinas (0.7.17, 0.8.0), Theseus 0.7.16, Hubris (0.7.17, 0.9.3), Hermit 0.9.4, Starry (0.8.0,
0.9.2); `hashbrown` in all six projects surveyed, at six different versions (0.11 … 0.17.1);
`zerocopy` in all six at 0.5 … 0.8.64. `smoltcp` and `usb-device` depend on `heapless`;
`virtio-drivers` and `arm-gic` on `zerocopy`. **API stability.** `heapless` 0.7→0.8→0.9 were
breaking; pin the minor. **Decision.** Take all three; standardize the workspace on one
`hashbrown` and one `zerocopy` version to avoid duplicate compiled copies.

### 2.9 `unwinding` + `gimli`/`addr2line` — panic unwinding and backtraces in no_std

**What.** `unwinding` is a pure-Rust implementation of the Itanium C++ ABI `_Unwind_*` routines
and a DWARF-based panic personality for `no_std` targets; `gimli` reads DWARF, `addr2line` maps
addresses to source lines, `object` parses the ELF containing the unwind tables. **Health.**
`unwinding` 0.2.11 (2026-11-06; MIT OR Apache-2.0; single dependency `gimli`); `gimli` 0.34.0
(2026-06-25), `addr2line` 0.27.1 (2026-08-01), `object` 0.41.0 (2026-11-10) — all very active.
**Who uses it.** Asterinas' `ostd` depends on `unwinding` with per-architecture frame-description
features (`fde-gnu-eh-frame-hdr` on x86_64/loongarch64, `fde-static` on riscv64/aarch64) [DOC
ostd/Cargo.toml]; `gimli` is in the Asterinas, Hermit, Starry and Theseus locks; the
Redox kernel pins `object` 0.37.1 and `rustc-demangle` for panic backtraces [CODE].
**Stability.** 0.2.x line, additive releases in 2026. **Decision.** Decide the kernel panic
policy first: `panic=abort` works on stable with the stock `x86_64-unknown-none` target (which is
built with `panic_strategy: Abort` [CODE spec]); unwinding needs a custom target or `-Zbuild-std`
(both nightly, §3) plus `unwinding`. Either way take `gimli`/`addr2line`/`object` for symbolised
backtraces. Rust 1.100's stable `core::mem::DropGuard` gives RAII cleanup in `core` [CODE
RELEASES.md].

### 2.10 Upstream `std` as the userland base — the PAL route

**What.** The Rust standard library's platform layer has been restructured into feature modules
(`fs`, `net`, `process`, `sync`, `thread`, `thread_local`, `time`, `args`, `env`, `fd`, `io`,
`os_str`, `path`, `pipe`, `random`, `alloc`, `backtrace`, `personality`, …) that are shared by
all targets, plus a thin PAL "platform-specific abstraction … such as e.g. bindings" per target
family [CODE library/std/src/sys/pal/mod.rs]. Measured sizes (lines of Rust, command in §3.4):
PAL for Hermit 121, ITRON 723, UEFI 1 394, Unix 2 613, Windows 5 836, unsupported 25; whole
`sys` tree 66 581 lines. A new target therefore implements a PAL and a set of
`#[cfg(target_os = "…")]` sites: Redox has 35 such sites in 14 files, Hermit 34 in 28, L4Re 80
in 20, ESP-IDF 71 in 20 [CODE grep]. **Who did it.** Redox is the template for the "own libc"
route — `x86_64-unknown-redox` is **Tier 2 with shipped artifacts**, aarch64/i586/riscv64gc are
Tier 3, "Std is fully supported … only expected to work with the latest version of Redox OS as
the ABI is not yet stable" [DOC platform-support/redox.md]. Hermit is the template for the
"no libc, raw syscalls" route — Tier 3, four triples, "do not yet support C code and Rust code
at the same time", "do not support running the Rust test suite" [DOC platform-support/hermit.md].
**Decision [INFERRED].** This is the highest-leverage reuse decision for the userland: with an
upstream std port, the entire crates.io ecosystem compiles unchanged; it costs a libc (relibc is
the reference) and upstream maintenance work, which is what tiering formalises.

## 3. Toolchain status

All version/stabilisation statements in 3.1–3.3 were read in `RELEASES.md`, the unstable book's
file list and the target specs of `rust-lang/rust` @ `75a3786afbc93bbddf2c0259033b63957b45ace1`
unless another source is cited.

### 3.1 Where Rust is on 2026-11-30

Stable is **1.100.1 (2026-11-27)**, following 1.100.0 (2026-11-12) [DOC
https://blog.rust-lang.org/]. Release dates from `RELEASES.md`: 1.99.0 2026-10-01 · 1.98.0
2026-08-20 · 1.97.0 2026-07-09 · 1.96.0 2026-05-28 · 1.95.0 2026-04-16 · 1.94.0 2026-03-05 ·
1.93.0 2026-01-22 · 1.92.0 2025-12-11 · 1.91.0 2025-10-30 · 1.90.0 2025-09-18 · 1.89.0 2025-08-07 ·
1.88.0 2025-06-26 — a six-week cadence with point releases in between. The standard library now
uses Unicode 18.0.0 (1.100 note).

### 3.2 Stable features that kernel code cares about

| feature | stable since | evidence / note |
|---|---|---|
| `#[naked_functions]` (today `#[unsafe(naked)]`) | **1.88.0, 2025-06-26** | PR 134213 — the brief's guess was right |
| naked functions as C-variadic definitions | 1.99.0 | PR 159746 |
| C-variadic function *definitions* (`extern "C" unsafe fn f(…, …)`) | 1.99.0 (`system` ABI: 1.93.0) | PR 155697 / 145954 |
| passing 128-bit integers in vector registers through `asm!` on x86 | 1.99.0 | PR 159525 |
| `unsafe extern` blocks (RFC 3484), `#[unsafe(attribute)]`, nested `offset_of!` fields | 1.82.0 | PR 127921 / 128771 / 128284 |
| `core::error::Error` | 1.81.0 | RELEASES.md:2706 |
| `core::net` (`IpAddr`, `Ipv6Addr`, …) | 1.77.0 | RELEASES.md:3252 |
| `#[target_feature]` on safe functions | 1.86.0 | PR 134090 |
| `repr(u128)` / `repr(i128)` | 1.89.0 | PR 138285 |
| `if let` guards on match arms | 1.95.0 | PR 141295 |
| let chains (2024 edition) | 1.88.0 | PR 132833 |
| `asm_cfg`, `-Cjump-tables=bool` | 1.93.0 | PR 147736 / 145974 |
| `cfg(target_has_atomic_primitive_alignment)` | 1.97.0 | PR 155006 |
| **never type `!`** | **1.100.0** | PR 155499; `Infallible` is now an alias of `!`; fallback changed to `!` on all editions |
| **`std::alloc::Allocator`, `Global`, `System`, `Box::new_in`, `Vec::new_in`, …** | **1.100.0** | PR 156882 — allocator-API crates can now be used on stable |
| `core::mem::DropGuard`, `core::mem::conjure_zst` | 1.100.0 | listed under Stabilized APIs |
| default allocation-error handler | 1.68.0 | RELEASES.md:4309 |
| Cargo lints (`[lints.cargo]`, `cargo::unused_dependencies`) and minimum-publish-age config | 1.100.0 | supply-chain cooldown (RFC 3923) |

**ABI change to note (1.100.0):** "Change "Rust" ABI on x86 to use SSE registers if they are
always-available for the current target" (PR 161583). [INFERRED] Consequence: every function
called from assembly or an interrupt entry must use an explicit ABI (`extern "C"`,
`extern "SysV"`, `extern "aapcs64"`), never the default Rust ABI, and must be covered by a
compile-time `fn`-pointer type check.

**Allocator error handling.** The default out-of-memory behaviour (panic) is stable; the
`#[alloc_error_handler]` macro still lives in the compiler
(`compiler/rustc_builtin_macros/src/alloc_error_handler.rs`), and its gate was not read this
session, so treating a custom OOM handler as nightly-only is [INFERRED]. Rust 1.100 adds
`core::mem::DropGuard` for cleanup-on-unwind paths.

### 3.3 Still nightly — and what a kernel needs it for

Unstable language features that remain in the unstable book (file list of
`src/doc/unstable-book/src/language-features/`): `custom-test-frameworks`, `lang-items`,
`allocator-internals`, `arbitrary-self-types`(+`-pointers`), `adt-const-params`, `coroutines`,
`more-qualified-paths`, `abi-ptx`. Consequences for a kernel:

- **`cargo test` on a kernel binary** (`#![no_main]`, custom `#[test_main]`) needs
  `#![feature(custom_test_frameworks)]` → nightly.
- **`#[lang = "eh_personality"]`** needs nightly `lang_items` — only relevant with
  `panic = unwind`.
- **`-Zbuild-std`** (rebuild `core`/`alloc`/`compiler_builtins`) is cargo-nightly. It is a 2026
  Rust project goal ("build-std", PoC Adam Gemmell, champion Eric Huss) [DOC
  https://goals.rust-lang.org/2026/goals.html]. The 1.95 compatibility note says JSON target
  specs were gated "in preparation for the `build-std` project adding that support" and cargo
  gained `-Z json-target-spec`.
- **Custom target JSON** needs `-Z unstable-options` on the compiler since 1.95 and, for a
  tier-3 custom target, `-Zbuild-std` (no prebuilt `core`). Both nightly.
- **What the stock `x86_64-unknown-none` target gives you** [CODE
  `compiler/rustc_target/src/spec/targets/x86_64_unknown_none.rs`]: soft-float ABI
  (`RustcAbi::Softfloat`, `-mmx,-sse,-sse2,-sse3,-ssse3,-sse4.1,-sse4.2,-avx,-avx2,+soft-float`),
  red zone disabled, `panic_strategy: Abort`, kernel code model, `rust-lld` as linker (no C
  linker needed), inline stack probes, static PIE + full RELRO, sanitizers limited to
  KCFI|KERNELADDRESS, no thread-local option, tier 2 with `std: false`. [INFERRED] So a kernel
  that accepts "no floating point, abort on panic, no TLS" builds on **stable** with prebuilt
  `core`; wanting SSE, unwinding or compiler-managed TLS moves the project to nightly plus a
  custom target spec. 67 of the 344 target spec files in the tree are `*-none*` targets.

**Practical reading.** [INFERRED] A new OS can run its kernel on stable Rust today if it (a)
uses `x86_64-unknown-none` / `aarch64-unknown-none` / `riscv64gc-unknown-none-elf` /
`loongarch64-unknown-none` as-is, (b) writes entry stubs with `#[unsafe(naked)]` + `extern "C"`
instead of `abi_x86_interrupt`, (c) aborts on panics, and (d) tests kernels in QEMU through a
custom test runner rather than `cargo test` on the kernel binary. It will still want a pinned
nightly for `cargo test`, for Miri/Kani (§4) and for any `-Zbuild-std` rebuild. The two projects
that document their requirements differ: `bootloader` requires nightly + `llvm-tools-preview`
[DOC README]; Rust-for-Linux documents a **stable** toolchain with `rust-src` ("the build system
will cross-compile core") and `bindgen` with libclang [DOC https://docs.kernel.org/rust/quick-start.html].

### 3.4 Porting `std` to a new target: what the backend must implement and how big it is

**Current layout (verified).** `library/std/src/sys/` holds one directory per feature area plus
`pal/`. The PAL is selected by a `cfg_select!` in `sys/pal/mod.rs` (unix, windows, solid_asp3,
hermit, motor, trusty, vexos, wasi, wasm, xous, uefi, fortanix-sgx, teeos, zkvm, else
`unsupported`) and is described there as "platform-specific abstractions for implementing the
features in the other submodules, such as e.g. bindings". The feature modules are shared across
targets and carry per-target `#[cfg(target_os = "…")]` code.

Sizes, measured with
`find <dir> -name '*.rs' -print0 | xargs -0 cat | wc -l` (lines of Rust):

| directory | files | lines |
|---|---|---|
| `sys/pal/windows` | 11 | 5 836 |
| `sys/pal/sgx` | 19 | 2 652 |
| `sys/pal/unix` (Redox is a `cfg` inside it) | 19 | 2 613 |
| `sys/pal/uefi` | 4 | 1 394 |
| `sys/pal/itron` | 7 | 723 |
| `sys/pal/solid` | 5 | 504 |
| `sys/pal/xous` | 3 | 422 |
| `sys/pal/hermit` | 1 | 121 |
| `sys/pal/wasi` | 4 | 139 |
| `sys/pal/zkvm` | 2 | 90 |
| `sys/pal/teeos` | 2 | 87 |
| `sys/pal/vexos` | 1 | 74 |
| `sys/pal/motor` | 1 | 68 |
| `sys/pal/wasm` | 1 | 22 |
| `sys/pal/unsupported` | 2 | 25 |
| `sys/fs` / `sys/net` / `sys/process` / `sys/sync` | 15 / 24 / 21 / 44 | 9 546 / 7 530 / 7 471 / 5 792 |
| whole `sys` tree | — | 66 581 |
| rest of `std/src` (target-independent) | — | 89 245 |

Per-target `cfg` sites inside `sys` (`grep -r 'target_os = "<x>"' | wc -l`): l4re 80 in 20 files,
espidf 71 in 20, vxworks 70 in 16, fuchsia 55 in 26, horizon 47 in 13, nuttx 44 in 14,
**redox 35 in 14**, **hermit 34 in 28**, haiku 24 in 10, rtems 23 in 9, xous 22 in 18; unikraft
and aero have none under that spelling.

**What the backend has to provide** (the directory names of `sys/` plus the `os::<target>` module):
`alloc` (which allocator std uses), `args`, `env`, `fd`, `fs`, `io`, `net` (sockets), `os_str`,
`path`, `pipe`, `process` (spawn/exit/wait), `random` (entropy for `HashMap` keys and
`fill_bytes`), `sync` (futex/condvar/thread parking), `thread` and `thread_local` (TLS model,
stack guard), `time` (instant, system time, sleeps), `backtrace`, `personality` (DWARF/GCC
unwinding personality), `cmath`; plus `pal::*` bindings (abort, init/cleanup, error conversion,
stack overflow handling, weak symbols). [INFERRED] That is the checklist for a port.

**Two precedents, two routes.**

- **Redox — own libc (relibc), reuses the Unix backend.** `x86_64-unknown-redox` is **Tier 2**
  with pre-compiled artifacts; `aarch64-`, `i586-`, `riscv64gc-unknown-redox` are Tier 3; "Std is
  fully supported"; "The targets are only expected to work with the latest version of Redox OS as
  the ABI is not yet stable"; building Rust for it needs relibc in the linker search path;
  `redoxer` builds and runs programs in a Redox VM [DOC `src/doc/rustc/src/platform-support/redox.md`].
  In-tree cost: 35 cfg sites in 14 files plus `std/src/os/redox/{fs,raw}.rs`.
- **Hermit — no libc, raw syscalls.** Four triples (`x86_64-unknown-hermit`,
  `aarch64-unknown-hermit`, `aarch64_be-unknown-hermit`, `riscv64gc-unknown-hermit`), Tier 3,
  "The targets do support std", built with `rust-lld` + llvm-tools; "The targets do not support
  running the Rust test suite"; "The targets do not yet support C code and Rust code at the same
  time" [DOC `platform-support/hermit.md`]. In-tree cost: 121-line PAL (`sys/pal/hermit/mod.rs`)
  + 111 lines in `std/src/os/hermit/` (ABI/sycall FFI) + 34 cfg sites in 28 files.
- **Asterinas and Theseus do not port std for the kernel**: Asterinas' kernel is `no_std` on its
  own `ostd` (docs default target `x86_64-unknown-none`) [DOC ostd/Cargo.toml]. How Theseus
  obtains `core`/`alloc` was not verified (§6).

**Tier policy** (`src/doc/rustc/src/target-tier-policy.md`): Tier 3 "provides no official
support", needs "a designated developer or developers (the 'target maintainers') on record" and
approval by a compiler co-lead; Tier 2 "guarantees that a target builds, and will reject patches
that fail to build on a target", needs compiler-team approval, infrastructure-team CI approval and
"the tier 2 CI-related requirements".

### 3.5 Binary size and compile time

Not measured in this session (no builds allowed). Structural facts that matter [INFERRED]:
`x86_64-unknown-none` ships prebuilt `core`/`compiler_builtins`, so a kernel build compiles only
the workspace; `-Zbuild-std` adds `core`+`alloc`+`compiler_builtins` to every clean build. The
soft-float target means no SSE save/restore in interrupt paths unless the kernel opts into SSE
via target features, in which case it must save/restore XMM state itself. `opt-level = "s"`/`"z"`
for a kernel is a size-vs-speed choice to measure on real kernels, not from this report.

### 3.6 The `libc` crate for a new target

**Entropy for a new target (a porting step, not a gap).** `getrandom` 0.4.3 selects its backend
with `--cfg getrandom_backend="…"` (e.g. `rustflags = ['--cfg', 'getrandom_backend="custom"']`);
a new OS defines `#[unsafe(no_mangle)] unsafe extern "Rust" fn __getrandom_v03_custom(dest:
*mut u8, len: usize) -> Result<(), getrandom::Error>` once, in the root crate; an `unsupported`
backend exists for targets without a source; MSRV 1.85 [DOC https://docs.rs/getrandom/0.4.3/getrandom/].
Built-in backends listed there include Redox (`/dev/urandom`) and Hermit (`sys_read_entropy`),
plus opt-in `rdrand` (x86) and `rndr` (AArch64) instruction backends.

`libc` 0.2.191 (2026-10-16) is the libc everyone's `std` and every Unix-flavoured crate binds
to; a `1.0.0-alpha.5` (2026-10-02) exists on the beta line [crates.io]. For a new OS taking the
Redox route the target needs its own `libc` definitions (types, constants, structs) — [INFERRED]
a per-target module plus cfg blocks; upstream `libc` already carries a Redox section because
`std`'s Unix backend compiles against it, but I did not open `libc`'s source this session. The
Hermit route avoids `libc` in std, but crates that bind libc on `cfg(unix)` will not work on a
non-Unix `target_os` without porting [INFERRED].

### 3.7 Rust in upstream Linux (status 2026-11) and lessons

**Verified.** Linux 6.18 (2025 LTS) introduced "the new drivers (Tyr and Rust Binder) and
abstractions (USB)" [DOC Collabora blog, 2025-12-03]. rust-for-linux.com lists as "in mainline":
AMCC QT2025 PHY, Android Binder, ASIX PHY, DRM panic QR code generator, **Nova GPU driver**, Null
block driver, Tyr GPU driver; "outside mainline": Android ashmem, Apple AGX, NVMe, PuzzleFS [DOC
SUMMARY.md]. The kernel's own quick-start documents a **stable** rustc, `rust-src`, `bindgen`
+ libclang, `make LLVM=1 rustavailable` [DOC docs.kernel.org]. A 2026 Rust project goal is
"Stabilize Rust for Linux compiler features" (PoC Miguel Ojeda, champion Wesley Wiser) [DOC
goals]. **Not verified:** which release merged Nova; the maintainer situation and the state of
the "safe abstractions" debate in 2026 (§6).

**Lessons for a pure-Rust kernel [INFERRED].**
1. The stable language now covers the low-level needs (naked fns, unsafe extern blocks,
   allocator API, never type); plan the kernel on stable with a pinned nightly only for tests
   and verification tools.
2. `#![deny(unsafe_op_in_unsafe_fn)]` is the codebase norm (edition 2024; std's own PAL modules
   carry it) — adopt from day one.
3. Avoid C in the kernel: every C dependency (ACPICA, a crypto library) brings bindgen +
   libclang into the build and defeats the "no C toolchain" property of `*-unknown-none`.
4. Safe-abstraction discipline — unsafe confined to modules that document and check their
   invariants — is the transferable idea; the kernel-side policy text was not read this session.

### 3.8 CHERI

- Upstream `rust-lang/rust` @ `75a3786a` (2026-11-30) contains **no** `*cheri*`/`*purecap*`
  target spec file among 344 and no such row in `platform-support.md` [CODE]. A WebSearch
  summary that called `aarch64-unknown-freebsd-purecap` "Tier 2 with host tools in Rust 1.90" is
  therefore **not supported by the tree** — treat it as wrong for upstream.
- Community status (search-level, pages not read) [CLAIM]: the port lives in the fork
  `rust-lang/rustc-cheri` (branch `cheri`), about 60 PRs tagged `O-cheri`, ~25 merged by March
  2026; the purecap std target is "not yet available upstream"; recommended pinned nightlies
  `nightly-2025-11-20` (LLVM 22) and `nightly-2026-02-15` (LLVM 23).
- [INFERRED] For a new OS, CHERI is not a base requirement: a pure-Rust kernel gains memory
  safety from the language; capability hardware would be an optional port later, gated on
  upstream target availability.

## 4. Verification options for kernel code

**Precedents.** `rg -l -i -w -e loom -e kani -e miri` over `*.toml`, `Makefile`, `*.yml`/`*.yaml`
in the Asterinas and Theseus clones returns no file [CODE rg, 2026-11-30] — a shallow check of
manifests and CI only; none of the surveyed Rust OS projects advertises use of these tools there.

### 4.1 Kani — bounded model checking

**What.** Compiles Rust to CBMC's input and proves harness functions for *all* input values up to
configured bounds (panics, arithmetic overflow, assertions, memory safety). **Status.** 0.68.0
(2026-09-16), 0.67.0 (2026-01-16), 0.66.0 (2025-11-06); each release pins a nightly (0.68.0:
nightly-2026-08-21) and a CBMC version (6.11.0); quantifiers arrived in 0.63.0; loop contracts,
stubbing and `autoharness` are the recent themes [DOC https://github.com/model-checking/kani/releases].
The crates.io crate named `kani` (0.0.1, 2024) is unrelated — install from GitHub releases.
**Kernel fit [INFERRED].** Verification happens at the MIR level, so it is independent of the
target triple: page-table arithmetic, bitmap/buddy allocators, ring buffers, capability tables
and binary parsers (ACPI tables, device tree, ELF, packet headers) are ideal. Cost signal: one
harness per property, loop contracts or unwind bounds for loops, and a second toolchain to track.

### 4.2 Miri — undefined-behaviour detection

**What.** An interpreter for Rust's MIR that reports undefined behaviour in `unsafe` code
(out-of-bounds, invalid pointers and provenance violations, leaks, data races with
`-Zmiri-many-seeds`). **Status.** Nightly rustup component; "All Rust Tier 1 targets are
supported by Miri … checked on Miri's CI"; "For targets on other operating systems, Miri might
fail before even reaching the `main` function"; foreign functions are rejected ("unsupported
operation: can't call foreign function") [CODE `src/tools/miri/README.md`]. **Kernel fit
[INFERRED].** Run it on `no_std` crates compiled for the *host* target; keep MMIO and
architecture intrinsics behind small traits with host stubs. Cost: a slow interpreter in CI,
mitigated by scoping it to the unsafe-heavy crates.

### 4.3 loom / shuttle — model checking of concurrent algorithms on the host

**loom** 0.7.3 was released 2026-11-08, 2.5 years after 0.7.2 (2024-04-23) — alive again. It
exhaustively explores interleavings of atomics under the C11 memory model; **shuttle** 0.9.10
(2026-11-05) does bounded exploration with a scheduler that biases towards new interleavings.
Both are `std`-only host tools [INFERRED]. Kernel use: give locks/seqlocks/rwlocks a `cfg(loom)`
variant built on `loom::sync::atomic` and test the pure state machine exhaustively while real
hardware tests run separately. Cost: exponential state growth; keep the modelled types small.

### 4.4 Deductive verification: Verus, Creusot, Prusti

**Verus**: proof-annotated Rust verified with an SMT solver; README: "Verus currently supports a
subset of Rust (which we are working to expand)" and "Features may be broken and/or missing, and
the documentation is still incomplete"; 5 012 commits, ~4.0k stars, 226 open issues [DOC
https://github.com/verus-lang/verus]; its standard library ships as weekly crates.io snapshots
(`vstd 0.0.0-2026-11-29-0413`). **creusot-contracts** 0.8.0 (2025-12-09, LGPL-2.1-or-later) and
**prusti-contracts** 0.3.7 (2026-11-23, MPL-2.0) are the alternatives. **Cost signal [INFERRED]:**
annotation-heavy and toolchain-specific; realistic for a few stable, security-critical modules
(a capability manager, a page-table checker), not for a whole kernel.

### 4.5 seL4-style end-to-end proofs

seL4's correctness proofs cover a C kernel in Isabelle/HOL; there is no equivalent for a Rust
kernel that I could verify. **"Sealed Rust" is the former name of Ferrocene**, Ferrous Systems'
*qualified toolchain* ("Ferrocene used to be called 'Sealed Rust'") [CLAIM via search summary of
https://ferrous-systems.com/blog/sealed-rust-the-pitch, page not read]; a search-level mention of
ISO 26262 ASIL B qualification for "Ferrocene 26.02.0" is unverified. No machine-checked
semantics deliverable surfaced. RustBelt / Aeneas / Refined Rust were not checked against a
primary source this session (§6). [INFERRED] For a new OS the realistic
target is compositional: verify a handful of modules with Kani/Verus and lean on Rust's type
system for the rest.

### 4.6 Fuzzing

**libafl / libafl_qemu** 0.16.1 (2026-08-11): a Rust fuzzing framework with QEMU binary
instrumentation (user mode; system mode was not verified this session). **libfuzzer-sys** 0.4.13,
**cargo-fuzz** 0.13.2, **arbitrary** 1.5.0 (2026): host-side fuzzing of any `no_std` parser crate
(ACPI/AML, DTB, ELF, ext4/fatfs structures, smoltcp packet ingestion) — the cheapest coverage a
kernel project can add. **AFL for kernels**: no Rust-kernel precedent found in the surveyed
projects; `honggfuzz` 0.5.63 and `afl` 0.19.0 crates exist for host use.

### 4.7 Test-harness patterns used by Rust OS projects

| project | pattern | evidence |
|---|---|---|
| rust-osdev ecosystem (`uefi`, `bootloader`) | QEMU + OVMF (`ovmf-prebuilt`), `uefi-test-runner` app, `qemu-exit` for exit codes | [DOC READMEs], crates.io |
| Asterinas | OSDK (`cargo-osdk` 0.19.0): builds the kernel for `*-unknown-none` and runs tests in QEMU; `ostd-test` is an `ostd` dependency | [DOC ostd/Cargo.toml], crates.io |
| Redox | upstream Tier-2 std + `redoxer` (builds and runs programs in a Redox QEMU VM) | [DOC platform-support/redox.md] |
| Hermit | "The targets do not support running the Rust test suite"; unikernel images chained by loader/Uhyve | [DOC platform-support/hermit.md] |
| Theseus | Makefile-driven; not surveyed | — |
| Hubris | not surveyed | — |

Generic mechanism: nightly `#![feature(custom_test_frameworks)]` with
`reexport_test_harness_main`, plus `.cargo/config.toml` `[target.<triple>] runner = "<qemu
wrapper>"`. It is nightly-only (§3.3) [CODE unstable-book file list].

## 5. Gaps — what a new OS must build in-house

[INFERRED from the catalog unless a source is cited]

1. **ACPI runtime**: AML evaluation beyond `acpi`/`aml`'s coverage, suspend/resume (S3/S4),
   thermal/battery, ACPI events, PCI interrupt routing. Every surveyed OS stops at table parsing;
   Linux, Windows, FreeBSD and macOS ship ACPICA (C).
2. **USB host stack**: no maintained xHCI/EHCI *host* driver, hub driver or HID-class driver
   crate; `xhci` (2023) is device-side and stale.
3. **Storage drivers**: no NVMe (all `nvme` versions yanked) and no AHCI/SATA crate.
4. **NIC drivers**: nothing for Intel e1000/igc/ixgbe or Realtek 8169 (all 404); only virtio.
5. **Linux-compatible file systems**: the `ext4` crate's last release is 2021; no btrfs, XFS,
   ZFS, NTFS or exFAT; FAT (`fatfs`) and RedoxFS are the only healthy on-disk filesystems.
6. **SMP substrate**: per-CPU data (`percpu` 0.4.0 is young and ArceOS-specific), AP bring-up
   (SIPI/PSCI/SPSR), a scheduler — no crate; compiler-managed thread-locals are not enabled on
   stock `*-unknown-none` targets.
7. **Timekeeping**: HPET, TSC calibration, ACPI PM timer, CMOS RTC — none on crates.io
   (`hpet`, `pc-beep` absent; `rtcc` covers external I2C chips).
8. **Power management**: CPU idle states, frequency scaling (CPPC/ACPI/P-state), system sleep.
9. **TPM 2.0 / measured boot / key storage**: no kernel-grade TPM2 command stack; `tss-esapi`
   is a userland C binding.
10. **Hardware crypto without C**: RustCrypto is pure Rust; whether its AES-NI/SHA-NI runtime
    detection works on `no_std` x86_64 was not verified — treat "fast crypto on stable no_std" as
    a validation task; `ring`/`aws-lc-rs` need C/C++.
11. **Host-side HID parsing** (report descriptors, multi-touch) for USB/Bluetooth input.
12. **PCI enumeration and MSI/MSI-X plumbing**: `pci_types`/`pcie` provide types, not code.
13. **A libc** for the std route: relibc is Redox-specific; a new OS writes its own or forks it.
14. **Verified kernel components**: nothing off the shelf; budget Kani/Verus for a few modules.
15. **Debug log transport for QEMU**: `defmt`/RTT targets MCUs; a virtio-console/semihosting
    logger is a small in-house piece (not surveyed: `semihosting` crate).

## 6. Not verified

- **Performance numbers.** None are reported in this file: no smoltcp throughput, allocator
  benchmark, kernel binary size or compile time was found in a primary source, and nothing was
  executed. Any such number must come from the OS-project researchers or from measurement.
- **Rust for Linux details**: which kernel release merged Nova (the project site lists it "in
  mainline"); the 2026 maintainer situation; the current state of the "safe abstractions"
  debate; the minimum rustc/bindgen versions (the quick-start page names none).
- **CHERI**: fork location, PR counts and nightly pins come from a search summary; the
  referenced pages were not read. Only the absence of CHERI targets in upstream is verified.
- **Sealed Rust / Ferrocene, RustBelt / Aeneas / Refined Rust**: not checked against primary
  sources; "Sealed Rust" appears to be Ferrocene's old name (toolchain qualification), not a
  formal soundness proof — the brief's premise needs correcting by a targeted read.
- **Nova GPU driver**: the project site (https://www.rust-for-linux.com/) timed out on three
  fetch attempts; "in mainline" comes from its SUMMARY.md only.
- **`acpica-rs`**: no crates.io entry and no rust-osdev repository; whether a maintained binding
  exists elsewhere is unknown.
- **`libc` source**: the Redox/Hermit handling in the `libc` crate was not read.
- **The gate of `#[alloc_error_handler]`**, the semantics of `extern "custom"` (stabilised in
  1.100.0), and the stabilisation status of `const Trait` impls, `Try` trait v2 and
  `min_generic_const_args` (their files are absent from the unstable book, which suggests they
  are stable, but I found no release-note entry).
- **`x86_64` crate API details** (page-table mapper flexibility) and **Kani/Verus on
  `no_std`/kernel targets** — not read or run.
- **no_std claims marked [INFERRED]** in the tables (bumpalo, fatfs, crossbeam-*, object,
  goblin, RustCrypto crates, ICU4X 2.x, skrifa, async-task, lz4_flex, rand_chacha deps).
- **Hubris/Theseus/Hermit/S­tarry lock files** were fetched from default branches without
  recording commit SHAs; lock membership includes host tools.
- **Theseus**: how it obtains `core`/`alloc`; its newest commit on `theseus_main` is 2024-09-22
  (the other researcher's clone), which suggests inactivity, but I did not check other branches.
- **Hubris kernel dependencies**: `kernel/Cargo.toml` was not at the guessed path; only lock data
  is reported.
- **crates.io download counts** are ecosystem-wide and include CI; they are not usage evidence.
- **A second clone** was not used (the first attempt targeted a non-existent repository); code
  quality of individual crates was judged from metadata, dependency lists and READMEs, not from
  reading their source — except `rust-lang/rust` itself.

## 7. Sources

**Clones (read-only; `git clone` time UTC)**
- `rust-lang/rust` → `/var/tmp/os-research/repos/b2-rust`, commit
  `75a3786afbc93bbddf2c0259033b63957b45ace1` (2026-11-30T09:06:50Z, branch `main`, cloned
  2026-11-30T14:17:55Z, `--depth 1 --filter=blob:none --sparse`). Paths read: `RELEASES.md`;
  `library/std/src/sys/**` (sizes, `sys/pal/mod.rs`, `sys/pal/hermit/mod.rs`,
  `sys/pal/unsupported/mod.rs`); `library/std/src/os/*`; `compiler/rustc_target/src/spec/targets/*`
  (`x86_64_unknown_none.rs` in full); `src/doc/rustc/src/platform-support.md`,
  `platform-support/redox.md`, `platform-support/hermit.md`;
  `src/doc/rustc/src/target-tier-policy.md` (via `git show`); `src/doc/unstable-book/src/language-features/`
  (file list); `src/tools/miri/README.md` (via `git show`).
- Other researchers' clones, read-only (`git log -1`, `rg`, `find`/`wc`):
  `/var/tmp/os-research/repos/asterinas` @ `8c3943b217c97c05123b1af301f660cfa380e557` (2026-11-30),
  `/var/tmp/os-research/repos/theseus` @ `1fbfe567075a65ed749b6680db1aeb538819c70c` (2024-09-22),
  `/var/tmp/os-research/repos/b1-redox-kernel` @ `8d5f77538b42d4468da5e821b373ac9df512e393` (2026-11-27).
- Failed clone: `https://github.com/rust-osdev/acpica-rs` (repository not found, 14:35:07Z).

**Registry lookups (2026-11-30)** — `https://crates.io/api/v1/crates/<name>` for every crate in
§1; `…/<name>/<version>/dependencies` for: x86_64 0.15.5, uefi 0.41.0, uefi-services 0.26.0,
bootloader 0.11.17, acpi 6.1.1, smoltcp 0.14.0, virtio-drivers 0.13.0, virtio-queue 0.18.0,
heapless 0.9.4, talc 5.1.1, unwinding 0.2.11, aarch64-cpu 12.0.0, arm-gic 0.11.0, uart_16550
0.9.0, raw-cpuid 11.6.0, sbi-rt 0.0.4, fdt 0.1.5, lock_api 0.5.0, hashbrown 0.17.2, multiboot2
0.28.0, limine 0.6.5, x2apic 0.5.1, pci_types 0.10.1, usb-device 0.3.2, xhci 0.9.2, defmt 1.2.0,
log 0.4.35, zerocopy 0.8.66, spinning_top 0.4.0, crossbeam-queue 0.3.14, async-task 4.7.1,
embassy-executor 0.10.0, percpu 0.4.0, intrusive-collections 0.9.7, aarch64-paging 0.12.3, riscv
0.16.1, loongarch64 0.2.6, pic8259 0.11.0, buddy_system_allocator 0.13.0, qemu-exit 4.0.0, goblin
0.10.7. GitHub REST API calls: 0 of the 4 allowed.

**Raw manifests fetched (2026-11-30)**
- https://raw.githubusercontent.com/oxidecomputer/hubris/master/Cargo.lock
- https://raw.githubusercontent.com/hermit-os/kernel/main/Cargo.lock
- https://raw.githubusercontent.com/Starry-OS/starry/main/Cargo.lock
- https://raw.githubusercontent.com/asterinas/asterinas/main/ostd/Cargo.toml
- https://raw.githubusercontent.com/rust-osdev/bootloader/main/README.md
- https://raw.githubusercontent.com/rust-osdev/uefi-rs/main/README.md
- https://raw.githubusercontent.com/rust-osdev/acpi/main/README.md
- https://raw.githubusercontent.com/Rust-for-Linux/rust-for-linux.com/main/SUMMARY.md

**Web pages**
- https://blog.rust-lang.org/ — release posts 1.93.0 … 1.100.1.
- https://github.com/rust-osdev/x86_64 — README, MSRV, repo stats.
- https://github.com/model-checking/kani/releases — Kani 0.66–0.68.
- https://github.com/verus-lang/verus — README, repo stats.
- https://goals.rust-lang.org/2026/ and https://goals.rust-lang.org/2026/goals.html — 2026
  project goals (build-std, never type ✅, Rust for Linux, const generics, parallel front end).
- https://docs.kernel.org/rust/quick-start.html — Rust-for-Linux build requirements.
- https://www.collabora.com/news-and-blog/news-and-events/kernel-618-tyr-advances-rust-in-linux.html
  — Linux 6.18: Tyr, Rust Binder, USB/IRQ abstractions (2025-12-03).
- https://docs.rs/getrandom/0.4.3/getrandom/ — backend selection (`--cfg getrandom_backend=…`),
  `__getrandom_v03_custom`, MSRV 1.85.
- Search-level only (pages not read): Phoronix "Linux 6.19-rc5 char/misc"
  (https://www.phoronix.com/news/Linux-6.19-rc5-char-misc), LWN https://lwn.net/Articles/1055590
  (Tyr), https://lwn.net/Kernel/Index/#Rust, CHERI-Rust "Tier targets"/"Upstreaming" talks
  2026, https://www.memorysafety.org/blog/linux-kernel-2025-update.

**Exact commands for the measured numbers**
- Lines per backend: `for d in pal/<x> …; do printf '%s files=%s lines=%s\n' "$d" "$(find
  $R/$d -name '*.rs' | wc -l)" "$(find $R/$d -name '*.rs' -print0 | xargs -0 cat | wc -l)"; done`
  with `R=/var/tmp/os-research/repos/b2-rust/library/std/src/sys`.
- cfg sites: `grep -rl "target_os = \"redox\"" $R | wc -l` and `grep -r "target_os = \"redox\"" $R | wc -l`.
- Target specs: `ls compiler/rustc_target/src/spec/targets | wc -l` → 344; `| grep -c 'none'` → 67.
- Lock usage: `grep -A1 -E '^name = "(a|b|…)"' Cargo.lock | grep -v '^--$' | paste - -`.

---

## Addendum — corrections after independent verification (2026-11-30)

Verification report: [`verify/08-building-blocks.md`](verify/08-building-blocks.md). Twenty-five
claim rows were re-checked by a second party: eighteen confirmed, five corrected, two
refuted, none unverifiable. The toolchain and `std`-porting facts held exactly. The
corrections that change a planning decision:

1. **§5, gaps — driver crates do exist.** "No maintained crate for AHCI, NICs, HPET or RTC;
   no USB host stack" is wrong. Released in 2026, young and single-vendor (mostly `rcore-os`
   and `tgoskits`): `ahci-driver` 0.2.2 (2026-09-09), `nvme-driver` 0.8.2 (2026-09-09),
   `eth-intel` 0.2.4 (2026-09-11), `ixgbe-driver` 0.1.1 (2026-02-26), `simple-ahci`
   (2026-02-06), `ez_hpet` 1.0.0 (2025-08-16); `x86_rtc` 0.1.1 (2024-07-15) is stale. USB
   host stacks exist for embedded use (`embassy-usb-host` 0.1.0, `cotton-usb-host` 0.3.0,
   `crab-usb` 0.12.1) and in-tree in Redox and edos; what does not exist as a reusable crate
   is a PC xHCI host stack. These crates move driver work from "write" to "evaluate, then
   port"; their quality is unproven (about 1,100–11,000 downloads each).
2. **§3, an ABI consequence overdrawn.** Rust 1.100's change (PR #161583) touches only the
   `Rust` ABI, only for SIMD arguments and returns of at most 128 bits, and restores the
   pre-1.88 behaviour; `extern "C"` and `"SysV"` are unaffected; `x86_64-unknown-none` is
   soft-float, so a kernel built on it sees no change. Naming an explicit ABI on hand-written
   entry points remains good practice, not a consequence of this change.
3. **Network stack.** `netstack3` is on crates.io — 0.1.0 (2026-08-13), BSD-2-Clause, one
   publisher, 106 downloads, a dead repository link, "not an official Fuchsia distribution".
   `smoltcp` therefore remains the only healthy general-purpose Rust stack.
4. **§3, `std` porting counts.** Redox is Tier 2 *without host tools*. The counts (Hermit 34
   sites in 28 files, Redox 35 in 14) hold under `library/std/src/sys` only; over all of
   `library/std/src` they are 52 sites in 34 files and 78 in 19.
5. **Version and wording slips.** `acpi`'s latest stable is 6.1.1, with 7.0.0-pre2 published
   2026-11-15. `x86_64` 0.15.x is used by Asterinas, Hermit and Starry, while Theseus pins
   0.14.8. The `xhci` crate's README does not say "device-side"; it provides xHCI register and
   context types. `acpica-rs` lives at `moose-os/acpica-rs` (8 commits, 0 stars).
