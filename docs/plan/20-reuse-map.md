# 20 — Reuse map: what Soliton takes, from where, and what it builds itself

| | |
|---|---|
| Status | v1 (2026-11-30) |
| Inputs | §5 of studies `01`–`06`, §6 of `07`, the catalog in `08`, the recommendation in `09`, §5.3 of `10` |

---

## 1. Rules of reuse

1. **Reuse means forking.** Three of the four projects named by the owner are dormant or
   inactive. Every reused component is vendored at a pinned commit under
   `third_party/<name>/` with its licence and a provenance note, and becomes Soliton's to
   maintain from that day.
2. **Licence boundary equals isolation boundary** (F A33). `MIT`, `Apache-2.0` and `MPL-2.0`
   code may live in the tree with its obligations honoured file by file. GPL-derived code
   never enters a permissive image; if ever needed, it runs behind a boundary.
3. **Port register-level code, not structure.** A driver's command sequences are the hard-won
   part; its locking, DMA plumbing and bus glue belong to the kernel it was written for.
4. **Upstream contributions of agent-written code are not assumed.** Redox bars
   LLM-generated contributions, a rule in force since March 2026 (`07`, verification L5);
   patches to reused Redox components are carried downstream.
5. **Before adopting, read the study's "must fix" notes.** One known: RedoxFS needs a
   pre-header flush barrier (`07`). The second has been resolved — `relibc` does have a
   dynamic linker, `dlopen`, descriptor passing and epoll (`07`, verification L2) — leaving
   only its validation on a second kernel.
6. **DragonOS's kernel is GPLv2**, so only its ideas are taken (§3); the permissive components
   it vendors (`smoltcp`, `virtio-drivers`, `another_ext4`) are taken from their own sources.

---

## 2. Code to take

Sizes are lines from the studies. "Saves" is the work the code removes, not a promise.

| From | Component | Licence | Size | Saves | Needs before use | Milestone |
|------|-----------|---------|------|-------|------------------|-----------|
| **F** (the owner's) | `env` — the determinism substrate | Apache-2.0 OR MIT | 1,955 | inventing `(seed, commit)` replay, the simulator's foundation | allow floats outside kernel and identity code (A17) | M0 |
| F | `ring` — SPSC ring, hardened protocol, buffer ownership types | same | 14.7k | the hot-path transport and its hostile-peer hardening | a weak-memory model check (its litmus suite missed a defect) | M1 |
| F | `cap.rs` — capability table, derivation tree, iterative revoke | same | 2.6k | the kernel's most delicate data structure, already under Kani | rights as per-type masks instead of six generic rights | M1 |
| F | the policy lints and their fixtures: per-CPU, determinism, unsafe allow-list and share, licence boundary, registries | same | inside a 50k-line `xtask` crate whose main file is 40k lines | the apparatus of ADR-020 | splitting `xtask` into one module per command | M0 |
| F | the component simulator, sweeps and corpus | same | 25.6k | chaos testing of the component model before any hardware exists | models of Soliton's components | M1 |
| F | manifest compiler (compile → decompile fixpoint) | same | — | component identity as a hash | the Soliton schema | M1 |
| F | fallback-ladder selection | same | small | the rendering degrade policy | four implemented rungs | M3 |
| **Redox** | `relibc` — POSIX in Rust, with a dynamic linker, `dlopen`, descriptor passing and epoll | MIT | 73k | the C platform and Rust `std` for the whole ecosystem; GCC 13 builds natively on Redox through it | a Soliton back end; its linker validated on a second kernel | M2 |
| Redox | `redoxfs` — copy-on-write, encrypted, checksummed file system | MIT | 11.5k | a root file system | the pre-header flush barrier; power-cut tests | M2 |
| Redox | `pkgar` *(amended by ADR-023)* | MIT | — | **design reference only** (verification-first split header + Ed25519/BLAKE3); code rejected in Study 17 (255 B paths, LZMA2-only, non-atomic renames, unsigned `repo.toml`, panicking dep loop) | replaced by owned `.solpkg` / `soliton-pkg` | M4 |
| **AerynOS** (`os-tools`) | `crates/container` (rootless Linux namespace sandbox) | MPL-2.0 | 680 | rootless hermetic build isolation on Linux host (`CLONE_NEWUSER/NS/PID/NET` + `pivot_root`) | vendored into host build tool `tools/forge/` ONLY — never linked into Soliton OS (`17`) | M2 |
| **Ecosystem** | `prefix-dev/resolvo` 0.12.2 (CDCL SAT solver) | BSD-3-Clause | 11.3k | package + `R-MOD-4` versioned-interface solving (`Requirement::Union`, `ConditionalRequirement`) | nothing (`17`, ADR-023) | M4 |
| Ecosystem | `fastcdc` 5.0.0 (`nlfiedler/fastcdc-rs`) | MIT | 1.5k | zero-dep FastCDC v2020 content-defined chunking for `.solpkg` & CAS | nothing (`17`, ADR-023) | M4 |
| Ecosystem | `thiserror` 2.0 (`no_std`), `miette` 7.6 (host/CLI only), `rootcause` 0.13 / `exn` 0.3 (evaluate for boundary `Report` trees) | MIT / Apache-2.0 | — | userland/service typed errors & host/CLI source-span diagnostics | `miette` strictly host/CLI (`sol diag render`), never linked into OS components (`20`, ADR-026) | M1–M3 |
| Ecosystem | `cargo-nextest`, `cargo-hakari`, `sccache`, `mold`/`wild`, `gungraun` (ex-`iai-callgrind`), `proptest`, `insta`, `shuttle`, `herd7`, `cargo-mutants`, `cargo-hack`, `cargo-machete`, `cargo-llvm-cov`, `symbolic`/`addr2line`/`gimli`, `Labgrid` | MIT / Apache-2.0 (host tools: `mold` MIT, `herd7` CeCILL-B, `Labgrid` LGPL-2.1) | — | complete T0–T5 build, test, deterministic count-gating, symbolization and bare-metal HIL toolchain (`18`, `22-dev-workflow.md`) | host dev/CI tooling only; never linked into Soliton OS | M0–M5 |
| Redox | drivers `nvmed`, `ahcid`, `xhcid`, `e1000d`, `rtl8168d`, `ihdad` | MIT | — | register sequences for six device classes | a rewrite onto Soliton's driver interfaces | M2–M4 |
| Redox | lock-ordering lattice `sync/ordered.rs` | MIT | 713 | a deadlock instrument | nothing — but per-CPU design comes first (four deadlock fixes in 2026) | M1 |
| **edos** | NVMe and AHCI drivers | Apache-2.0 | 8.5k | storage on bare metal | decoupling from the edos kernel's DMA and MSI layer | M2 |
| edos | xHCI, HID and USB mass storage | Apache-2.0 | 4.3k | the only Rust USB host stack found that runs on x86 | same | M2 |
| edos | virtio PCI transport, virtqueue, virtio-gpu 2D | Apache-2.0 | 2.1k | the first driver | same | M1 |
| edos | e1000e driver | Apache-2.0 | 676 (driver alone) | a first NIC | separating it from the in-kernel stack; rebuilding the device table — as written it binds only the 82574L that QEMU emulates (`03`, verification E13) | M2 |
| edos | EEVDF run queue | Apache-2.0 | 520 | the fair scheduler | per-CPU queues and work stealing | M1 |
| edos | lock-order tracker (53 ranks, runtime-checked) | Apache-2.0 | 1,030 | a kernel deadlock instrument | a per-thread rank stack in `sol-core` | M1 |
| edos | dirty-region tracker, frame telemetry (percentile ring) | Apache-2.0 | 182 + 330 | the compositor's two most useful instruments | nothing | M3 |
| edos | `intrusive_list`, `ustar`, keymap tables | Apache-2.0 | 962 + 212 + 440 | small, tested, host-portable utilities | nothing | M1 |
| edos | EFS format library, `mkfs`, `fsck` | Apache-2.0 | 8.5k | the fallback file system | porting the kernel half to the storage domain | reserve |
| edos | SSH server, HTTP client, package manager and signed repository format | Apache-2.0 | 5.6k | three services and a format | nothing beyond `std` | M4–M5 |
| edos | CSS engine and browser | Apache-2.0 | 9.2k | a future web runtime | a real text stack and `sol-render` | later |
| **Asterinas** | generic crates: `jhash`, `keyable-arc`, `xarray`, `typeflags`, `cpio-decoder`, `int-to-c-enum`, `id-alloc`, `padding-struct`, `align_ext` | MPL-2.0 | small | utilities nobody should rewrite | nothing, except `xarray`: its dormant repository carries no licence file (MPL-2.0 appears only in crates.io metadata), so take the copy inside Asterinas and add the licence text (`15b` D4) | as needed |
| Asterinas | component initialisation (`#[init_component]`, stages, priorities) | MPL-2.0 | 700 | declarative boot ordering | nothing (no kernel dependency) | M1 |
| Asterinas | framebuffer console, i8042, UART 16550, input core | MPL-2.0 | 5.0k | the frame's own boot log and PS/2 | an OSTD-shaped I/O layer → `sol-arch` | M1 |
| Asterinas | NVMe protocol code, PCI bus driver | MPL-2.0 | 5.1k | protocol and enumeration code | the same | M1–M2 |
| Asterinas | frame allocator (buddy with per-CPU caches), heap allocator | MPL-2.0 | 2.2k | `sol-mem`'s allocators | the frame-metadata protocol | M1 |
| **Linux** (as a specification, never linked) | virtio-gpu kernel driver: queue, blob and ioctl design | MIT | — | the GPU-in-a-VM path (`10`, verification C2) | read, not ported wholesale | M4 |
| **Theseus** | VT/xterm terminal emulator core | MIT | 4.0k | the terminal's parser (alternative: `alacritty_terminal`) | nothing | M3 |
| Theseus | PS/2 controller, keyboard, mouse | MIT | 1.5k | input at boot | interrupt objects | M1 |
| Theseus | NIC drivers e1000, ixgbe, mlx5 | MIT | 9.1k | register sequences for 1G–100G NICs | DMA plumbing | reserve |
| Theseus | lock-free queues `dfqueue`, `mpmc_queue` | MIT | 1.1k | generic queues | nothing | as needed |
| **Hermit** | virtio core: PCI and MMIO transports, split and packed queues | MIT OR Apache-2.0 | — | a second reference for `soliton-driver-virtio` | — | M1 |
| Hermit | benchmark harnesses: startup, TCP bandwidth and latency, allocator, mutex | MIT OR Apache-2.0 | — | templates for the claims registry | — | M0 |
| **Ecosystem** | `smoltcp` | 0BSD | — | the TCP/IP stack | zero-copy integration | M2 |
| Ecosystem | Vello, `vello_cpu`, Parley, Taffy, AccessKit, `winit`, `wgpu`, smithay, wayland-rs, softbuffer | Apache-2.0 / MIT | — | the whole UI substrate | Soliton back ends where no host back end exists | M0–M4 |
| Ecosystem | `x86_64`, `acpi`, `uefi`, `heapless`, `hashbrown`, `zerocopy`, `bitflags`, `bit_field`, `lock_api` | MIT / Apache-2.0 | — | what every Rust kernel already shares | — | M0 |
| Ecosystem | 2026 single-vendor driver crates: `ahci-driver` 0.2.2, `nvme-driver` 0.8.2, `eth-intel` 0.2.4, `ixgbe-driver` 0.1.1, `ez_hpet` 1.0.0 | to be checked per crate | — | possibly most of four drivers' register code | evaluation first — about 1,100–11,000 downloads each, quality unproven (`08`, verification B10) | M2 |
| Ecosystem | `virtio-drivers` 0.13.0 (rcore-os), upstream — not DragonOS's copy | MIT | 10k | the base of `soliton-driver-virtio` | four queue ideas from the DragonOS copy re-implemented (race-free notify enable, teardown detach, checked ids, a heap-taking constructor); access-platform, RTC and virgl are on `master` only (`15b` D2) | M1 |
| Ecosystem | `volatile` 0.6 (rust-osdev), upstream — not Theseus's fork | MIT OR Apache-2.0 | — | `VolatilePtr` / `VolatileRef`: the only safe API for device memory | nothing; the fork's reference-based design is the unsound one (`15b` T5) | M1 |
| Ecosystem | `acpi` — the 7.0.0 pre-release line, or 6.1.1 with two commits back-ported | MIT OR Apache-2.0 | — | ACPI tables | the AML interpreter is still a gap (`15b` D3) | M2 |
| Ecosystem | `wasmtime` 51.0 upstream — not Theseus's 2021 fork; `spin` 0.12.3; `backtrace-rs` 0.3.77 (userland); Verus `0.2026.11.29` upstream — not Asterinas's fork | Apache-2.0 / MIT | — | the extension runtime, the few locks there are, userland tracebacks, a verifier | `wasmtime`'s `no_std` platform header implemented by Soliton, components compiled ahead of time; a kernel backtrace backend of our own (`15b`) | M1–M5 |
| Theseus (as reference) | `irq_safety` (`HeldInterrupts`, a `!Send` guard that restores the interrupt flag on drop; `MutexIrqSafe`); `DFQueue` (a lock-free MPSC queue whose consumer marks items complete instead of popping) | MIT | 671 + 789 | two kernel patterns | not on crates.io; re-implemented, with `DFQueue`'s shape noted for completion queues that must survive a crashed consumer (`15b` T1, T6) | M1 |
| Ecosystem | Kani, loom, Miri, `cargo-fuzz`/libafl, `cargo-deny`, `cargo-vet` | Apache-2.0 / MIT | — | the verification and supply-chain toolchain | — | M0 |

---

## 3. Designs to take without the code

| From | Idea | Where it lands |
|------|------|----------------|
| Asterinas | typed versus untyped frames; untyped memory only through cursors that never form references | `sol-mem` (ADR-008) |
| Asterinas | I/O allocators with sensitive ranges removed at boot; `!Send` guards for preemption and IRQ state | `sol-arch`, `sol-core` |
| Asterinas | policy injection with mechanism-side validation; a machine-checked syscall-flag ledger | `sol-abi` |
| Asterinas | publish daily A/B data against Linux, including the bad results | `tools/bench` |
| edos | "draw nothing when nothing changed" beats every rasteriser optimisation | compositor (`19` §3.2) |
| edos | damage as a never-cleared counter plus an accumulated rectangle, consumed by one reader | compositor |
| edos | a `no_std` crate for every kernel/user boundary; a syscall table as one macro | `sol-abi` |
| edos | a VM driver that boots the real image under KVM and reads contended locks over QMP | CI |
| edos | dated post-mortems with the measurement that found each bug | process |
| Theseus | resource = owning linear type with `Drop` | `sol-runtime`, compositor buffers |
| Theseus | type-state task handles: a non-`Clone` join handle that reaps on drop | `sol-runtime` |
| Theseus | volatile accessors as the only safe API for device memory; "state spill" as a review checklist | drivers, review |
| Theseus | CPU exceptions turned into an unwind of the faulting task | crash service |
| Fomos | the application's whole interface is one explicit capability `Context` | application model (ADR-015) |
| F | place survives occupant; restart is a new spawn; speculation domain declared | components (§4) |
| F | structured errors in six domains; version negotiation rather than equality | `sol-abi`, `sol-component` |
| F | three clocks; per-CPU state from the first allocation; kernel entries counted and published | kernel |
| F | scene deltas rather than pixels; accessibility in the scene graph; a refusing fallback ladder | UI (`19`) |
| F | content-addressed generations; power cut at every write boundary | storage (ADR-013) |
| F | "a count may gate, a time may not"; declared gaps as constants; RFCs with a reversal section | process (ADR-020) |
| Redox | `openat` relative to the owning resource; no name resolution in the kernel | platform library |
| Redox | an emulated architecture for testing page-table code | `sol-arch` tests |
| Hubris | supervision from an ordinary task with generation-stamped identity | `soliton-boot` |
| Zircon | rights as per-type method masks; syscalls in IDL with handle ownership | `sol-abi` |
| seL4 | a proof that compiles the shipped file, not a copy | `kernel/proofs` |
| Starnix | a foreign-ABI personality in user space with a `track_stub!` completeness ledger | any future Linux tier |
| DragonOS | link-section self-registration of syscalls and initcalls | `sol-abi` — with a generated `match` for dispatch, not a trait object per call |
| DragonOS | a public per-commit conformance dashboard; self-tests compiled only into CI kernels; a boot-callbacks trait and a deterministic `/etc` payload; **`no_skip.txt`** anti-silent-skip manifest | CI, the `debug` profile, boot, T3 KVM gate (`18`) |
| AerynOS (`os-tools`) | separated `Meta`/`Content`/`Index`/`Layout` payloads; in-memory VFS conflict resolution (`crates/vfs`); two-scope triggers (`tx.d` network-free sandbox vs `sys.d` post-activation) | `.solpkg` / `soliton-pkg` (`17`, ADR-023) |
| Alpine `apk` v3 | `SIG`-block-after-metadata framing, signed compact binary repo index, `provider_priority` and `install_if` (GPL-2.0 code rejected) | `.solpkg` / `.solidx` / `resolvo` (`17`, ADR-023) |
| `composefs` | zero-blit immutable generation view with read-time integrity verification | `soliton-storage` Pager projection of `tree.solgen` (`17`, ADR-023) |
| Elpe (`pmeunier/elpe`, `elpe/elpe`) | dual input→output Merkle lock (`outputs.lock`), native-lock-derived CycloneDX SBOM + SWHID archival fallback, zero maintainer scripts (offline declarative state synthesis), ephemeral `shell` over CAS, stage-0 QEMU double-build bootstrap, cgroup-v2 NUMA/L3 build placement (Rust backend `AGPL-3.0-or-later` code rejected) | `soliton-pkg` & `soliton-forge` (`17` §5.1, ADR-023) |
| edos | QMP headless VM driver with `flock` slot lock; **`wedge-probe`** (double-sampled `nm` counters separating deadlock from livelock); **`perf-kvm`** (host NMI profiling inside `without_interrupts`) | `tools/scripts/vm.py`, `tools/scripts/wedge_probe.py`, T3–T4 (`18`, `22`) |
| Hubris / Oxide | modular `xtask` + `sizes.rs` save/compare footprint gate; `humility` archive-backed offline symbol/ring decode; `#[derive(Count)]` error counters | `tools/xtask`, `sol-diag`, `tools/scripts/gdb/` (`18`, `20`) |
| Asterinas | `errno!(CODE, "doc-only msg")` zero-storage error construction macro (commit `289f59fff`); `vostd` `verus_stats.py` per-line verified/trusted/unverified pipeline | `sol_err!` macro (`20`, ADR-026), M5.4 Verus CI (`18`) |
| Ferrous `defmt` & Fuchsia FXT & Linux `printk` | ELF-section format-string interning (`defmt`); 64-bit word-aligned sequential lossy-tolerant trace+log container (FXT); NMI/panic-safe ring & `fail`/drop counters (`printk_ringbuffer`) | `sol-diag` + `soliton-logs` (`20`, ADR-026) |
| Fuchsia CTF & `kSTEP` (OSDI '26) | frozen vN binary compatibility suite across ABI versions (CTF); deterministic CPU scheduler testing (`kSTEP`) | `R-MOD-4` interface tests, `tools/sim` EEVDF suite (`18`, `22`) |

---

## 4. What is wrong in the sources and must be fixed on the way in

| Component | Defect found | Fix |
|-----------|--------------|-----|
| RedoxFS | no flush between data blocks and the header that points to them; `fsync` is a no-op | a pre-header write barrier; a power-cut model test at every write boundary |
| `relibc` | its dynamic linker has run on one kernel only (it exists — verification L2h — and is unproven elsewhere) | validate it on Soliton at M2; ADR-005's reversal clause remains the fallback |
| F's ring | the litmus suite does not catch the relaxed ordering it guards | a weak-memory model check from the start |
| F's `cap.rs` | six generic rights rather than per-type method masks | redefine rights per object type |
| F's `xtask` | one 1.95 MB file | one module per command |
| edos's drivers | written against an in-kernel DMA, MSI and lock model | port register sequences onto `sol-runtime` |
| Asterinas's components | written against OSTD's cursor and frame model | port onto `sol-arch`'s I/O layer |
| Theseus's code | entangled with its runtime linker and `mod_mgmt` namespaces | take types and sequences, not crates |

---

## 5. What Soliton builds because no good realization exists

*(completed from studies `12`–`14`)*

| Gap | Evidence | Soliton's work |
|-----|----------|----------------|
| a capability kernel with processes, a scheduler and rings together | F has capabilities and rings but no scheduler or processes; Zircon is C++; Redox has schemes, not objects | the kernel of `17-architecture.md` §3 |
| a PC xHCI host stack as a reusable Rust crate | embedded host stacks exist (`embassy-usb-host`, `cotton-usb-host`, `crab-usb`); edos's is in-kernel and Redox's in-tree; none is a crate (`08`, verification B10) | `soliton-driver-xhci`, ported from edos |
| native display-controller drivers in Rust | SerenityOS has a 1.6k-line Intel driver; Redox's is mode-setting only; nothing for vblank and colour (`10`) | `soliton-driver-display-intel`, then AMD |
| a compositor that rasterises retained scenes for every client | Flatland and Core Animation are not Rust; no Rust compositor does it | `sol-compositor` (`19` §2) |
| a `std` target and a POSIX layer for this kernel ABI | each OS writes its own | the `relibc` back end and the `std` target |
| an ACPI AML interpreter in Rust | `acpica-rs` is not on crates.io (`08`) | port, or host ACPICA behind the C platform |
| a deterministic component simulator for a process-based system | F's simulates single-address-space components | `tools/sim`, adapted from F |
| an efficiency ledger against Linux on the same machine | F's claims record no time; Asterinas's baseline is weakened | `tools/bench` (ADR-019) |
| kernel-side shared-memory rings whose entries name capability indices | io_uring proved the design; Redox's 2026 ring buffers copy their queues through a syscall; F's ring is the only Rust realization and was never timed (`06`, `07`, `12` G1) | port F's `ring`; target under 100 ns per no-op entry per core |
| frame arenas — fill and completion rings moving frame ownership between driver, stack and application | AF_XDP's model has no Rust kernel-side implementation (`12` G2) | a `FrameArena` kernel object; copy below a measured threshold, hand over frames above |
| an IPC fast path with direct switch, measured in cycles | seL4 publishes per-platform cycle tables; no Rust kernel does (`11`, `12` G3) | the fast path and a sel4bench-style harness as a regression test |
| a user-space NVMe driver with per-core queue pairs and poll-when-busy | no production-quality Rust one identified (`12` G4) | `soliton-driver-nvme`, built on ported register code |
| a file system whose page cache answers reads with mapped frames | Redox sketches it (`ProvideMmap`); no Rust OS makes it the default read path (`12` G6) | the storage domain over the kernel's `Pager` |
| utilisation-aware huge-page promotion | Ingens (OSDI '16): 0.8 % bloat against Linux THP's 69 %, with +18 % throughput; no general-purpose system ships it, nothing in Rust realises it (`13` G1) | the memory component: per-region bitmaps, accessed-bit sampling, promotion at about 90 % |
| a heap that cooperates with the promoter | the Rust crates of mimalloc and snmalloc bind C and C++; pure-Rust allocators of that class exist (`rusty_alloc` 2.6.0, `rallocator` 0.4.0) but none cooperates with a promoter (`13` G2, verification M7) | `sol-heap`: evaluate those two first; chunk-level live counters either way |
| compressed paging in Rust | Linux's zram, zswap and zsmalloc have no Rust counterpart (`13` G3) | a swap service: lz4 fast path, zstd when idle |
| a frame-phase profiler with an allocation counter for a Rust UI stack | nothing in the public record breaks a frame into layout, shaping, raster, composite and present time (`14` gap 0) | a tool in `tools/`, and an instrumented build of the widget engine |
| a damage-aware rasteriser and a damage-driven compositor | `vello_cpu` always rasterises and packs a whole context; smithay tracks damage but its software path is tiny-skia (`14` gap 1) | a region entry point over `vello_cpu`; the compositor's damage planner |
| a deadline frame scheduler on a predicted-vblank clock | `winit`'s advice for refresh-rate rendering is a busy loop (`14` gap 2) | the compositor's frame clock |
| a SIMD glyph rasteriser with cache and subpixel positioning | no Rust glyph rasteriser publishes a reproducible throughput number (fontdue publishes plots); Vello's cache is "experimental and not recommended" (`14` gap 3) | `sol-render`, on the same SIMD kernels as paths |
| a 10-bit or FP16 output path for `vello_cpu` | `PixelFormat` is `Rgba8` only (`14` gap 5) | a u16 path and the compositor's colour pipeline |
| masks, filters, patterns and raster images for SVG | `vello_svg` 0.11.0 converts `usvg` trees but lacks all of these (`14` gap 4, verification R13b) | extensions to `vello_svg` |
| HiDPI supersampling with an exact linear area downsample on every downscaled buffer draw (`render_scale` per output; GPU bilinear-reduction taps, CPU separable Q15 AVX2; first-party glyph-atlas supersampling, no 2× framebuffer) | macOS "looks like" scaling; RiftLinux's per-pixel-area area-filter downsampling; measured 5–15 % of a 120 Hz frame at 5 % damage on the CPU rung (`19` §3.3, ADR-027) | `sol-compositor` downscale pass + `sol-render` glyph atlas (`19`, ADR-027) |
| a signed, zero-blit, capability-aware package & generation system | `pkgar` is non-atomic/LZMA2-only/unsigned-repo; `moss` is unsigned/`xxh3`/6–74 s blit/Linux-only; `apk` is GPL-2.0 (`17`) | `.solpkg`/`.solidx`/`.solgen`, `soliton-pkg` (over `resolvo`, `fastcdc`, F `generation`, `soliton-storage` Pager), and `soliton-forge` (ADR-023) |
| a unified zero-alloc deferred binary diagnostic & error subsystem for a multi-core capability OS | `defmt` is MCU/single-logger; `tracing` formats/dispatches dynamically; text loggers allocate or lock (`20`) | `sol-abi::Error` (`errors.toml` codegen + `sol_err!` + `SolErrorMap`) + `sol-diag` (`.sol_diag` ELF section + lockless per-CPU rings + FXT journal in `soliton-logs`, ADR-026) |
| a risk- & phase-tiered Rust OS verification driver with zero shell scripts | studied Rust OSes leak 590–9,540 LOC of `.sh` or build 40k-line monolithic `xtask` (`18`, `19`) | Python `tools/scripts/` (`verify.py` diff classifier, QMP `vm.py`, GDB pretty-printers, `lint_no_shell.py`) + thin Rust `tools/xtask` ≤ ~3k LOC (ADR-024, ADR-025) |
