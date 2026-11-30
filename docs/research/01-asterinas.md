> **Soliton research dossier — study 01 of 15.** Prepared 2026-11-30 by an automated researcher from primary sources; evidence classes are defined in [00-methodology.md](00-methodology.md) §3.3. Nothing was built or run. Independent verification: [verify/01-asterinas.md](verify/01-asterinas.md); any corrections are recorded in the addendum at the end of this file.

# Asterinas — deep study notes

Status: COMPLETE (written 2026-11-30, 14:01–15:35 UTC). Evidence classes: [CODE] read in source at HEAD `8c3943b2` unless another commit is named; [DOC] project docs; [PAPER] peer-reviewed/preprint page; [CLAIM] author/community statement without independent evidence; [INFERRED] my reasoning. Nothing was built or executed.

## 0. Summary card

Asterinas is a clean-slate, **Linux-ABI-compatible general-purpose kernel in Rust**, begun in May 2022 as "KxOS" by Hongliang Tian and developed mostly by people with Ant Group and Peking University e-mail addresses (ATC 2025 author list: Ant Group, PKU/Zhongguancun Laboratory, SUSTech). Its defining idea is the **framekernel** architecture: the whole kernel runs in one address space in ring 0 (monolithic cost of communication), but `unsafe` Rust is confined to a single crate, **OSTD** ("Operating System Standard Library", 49,934 measured lines), and every other crate compiles with `#![deny(unsafe_code)]` — so the memory-safety TCB is "the Rust compiler + OSTD" instead of a hardware boundary. **There is no hardware intra-kernel isolation** (no page-table splits, rings, MPK or segmentation; never mentioned in the docs since 2022); the only hardware-enforced boundaries are the user/kernel split and, when available, the IOMMU for device DMA. On top of OSTD sit the Linux-ABI kernel (`aster-core` + assembler crate, 210K lines of safe Rust), the **OSDK** toolchain (`cargo osdk new/build/run/test/debug/profile`, generated base crate + linker script + GRUB/bzImage bundling + QEMU, 6.4K lines), and since 0.17.0 (Dec 2025) a distribution, **Asterinas NixOS** (NixOS 26.05 userspace on Asterinas) that runs systemd, Xfce, Xorg (modesetting driver, **software** Mesa GL, no page flips), Firefox, Podman and nested QEMU, and self-hosts since 0.19.0. Latest release is **0.19.0** (tag 2026-10-12); HEAD is 220 commits past it, pushed the day of this study; 4997 commits, 167 author identities, ~74% of commits from two institutions. **No Linux driver code is compiled in and none ever will be** — no bindgen in the entire history; all drivers are native safe-Rust ports limited to virtio (blk/net/console/rng/fs/input/vsock) and NVMe. **Performance vs Linux, from the project's own daily CI data (1 vCPU KVM, Linux 6.16 with THP/PCID/offloads off): boot 3× faster, page faults/fork/exec slightly faster, but fast-path syscalls 1.2–1.7× slower, nginx 1.3–8× slower, iperf3 1.5–3.8× slower, ext2 file copy 12× slower, SQLite-on-ext2 1.6× slower, and schbench on 8 CPUs has a p99 request latency 30× worse (100–185 ms vs 3–5 ms, every day for the last ten days).** **Five peer-reviewed papers** (ATC 2025 Asterinas, SOSP 2025 best paper "CortenMM", FAST 2026 "MlsDisk", ICSE 2026 "RusyFuzz", ATC 2025 "Converos") plus a ;login: article come from the group; none is an independent evaluation.

| Item | Value | Evidence |
|---|---|---|
| Origin / affiliation | Started by Hongliang Tian ("tatetian"), 2022-05-17; 40.6% of commits from `antgroup.com`, 20.0%+13.4% from `pku.edu.cn`/`stu.pku.edu.cn`, 2.1% from `intel.com` | [CODE] `git log` author e-mail domains (§1) |
| First commit | `17e53f9bba84afb81916ae16303b4028fe227af0` 2022-05-17 "Initial commit" (Tate, Hongliang Tian) | [CODE] git log |
| Latest commit (main) | `8c3943b217c97c05123b1af301f660cfa380e557` 2026-11-30 "Add LoongArch FPU and SIMD support" | [CODE] git log |
| Latest release | v0.19.0, tag points to `c4b7ed575b7b32773475b194d2ad41fb6d03765b` (2026-10-12); `VERSION` = 0.19.0 | [CODE] git tag; RELEASES.md |
| Licence | MPL-2.0 project-wide (workspace `license = "MPL-2.0"`, `COPYRIGHT`: no copyright assignment). Exceptions: `kernel/libs/comp-sys/cargo-component/**` Apache-2.0 OR MIT (fork of bytecodealliance cargo-component, (C) 2023-2024 Ant Group); trap entry assembly/handlers under `ostd/src/arch/{x86,riscv,arm}/trap/` are "MPL-2.0 OR MIT" (derived from rcore-os/trapframe-rs, (C) 2020-2024 Runji Wang) | [CODE] `.licenserc.yaml`, `COPYRIGHT`, file headers |
| Repository status | Active: 4997 commits, 1646 in 2026 through Nov 30, last push 2026-11-30T13:08Z | [CODE] git; GitHub API |
| Governance / funding | GitHub org `asterinas` (created 2022-11-14, 62 public repos, unverified, no company/location listed); single root CODEOWNER (`@tatetian`) plus 10 subsystem owners; RFC process since 0.17 (3 RFCs); triagebot; "independent, community-led project" per README — but see §1 bus factor. No sponsor named in-repo; funding source not stated in any document I read | [CODE] CODEOWNERS, `book/src/rfcs/`, README |
| Stated goals | Production-grade, memory-safe Linux alternative; 2026 priority = standard + confidential VMs on x86-64; longer term "mission-critical deployments in data centers, autonomous vehicles, embodied AI" | [DOC] README.md, `book/src/kernel/roadmap.md` |
| Stated non-goals | Loading Linux kernel modules ("does not, nor will it in the future"); 32-bit platforms. Desktop hardware (GPU, USB, Wi-Fi, audio) appears nowhere on the published roadmap; the distro reuses Xorg from Nixpkgs | [DOC] `book/src/kernel/linux-compatibility/README.md`, `roadmap.md`, README.md |

## 1. Metrics

All numbers below measured on the clone at HEAD `8c3943b2` on 2026-11-30 unless a web source is given. Commands are run from outside the clone with `R=/var/tmp/os-research/repos/asterinas`.

### 1.1 Repository popularity (GitHub REST API, queried 2026-11-30T14:09:33Z)
- Stars **5141**, forks **435**, watchers 27, `open_issues_count` **420** (GitHub's API count includes open pull requests), repo created 2022-05-17T18:48:52Z, size 20298 KiB.
- Split (GitHub search API, queried 2026-11-30T15:11:13Z): **261 open issues**, therefore ≈ **159 open pull requests**. `curl -s "https://api.github.com/search/issues?q=repo:asterinas/asterinas+is:issue+is:open&per_page=1"` → `total_count: 261`.
- GitHub org `asterinas`: created 2022-11-14, **62 public repositories**, not verified, no company/location/e-mail listed, blog `https://asterinas.github.io/`.
- Command: `curl -s https://api.github.com/repos/asterinas/asterinas | grep -E '"(stargazers_count|forks_count|open_issues_count|...)"'`

### 1.2 Commits, contributors, cadence
- Total commits on main: **4997** — `git -C $R rev-list --count HEAD`
- Distinct authors: **167** by name+email, **150** by e-mail — `git -C $R log --format='%an <%ae>' | sort -u | wc -l`
- Co-authored-by trailers: 36. Only **36 merge commits** exist on main (`git rev-list --merges --count HEAD`), i.e. pull requests are squash-merged, so casual contributors are under-represented in these author counts relative to code they contributed.

Commits per quarter (`git log --date=format:'%Y %m' | awk '{q=int(($2-1)/3)+1; print $1"-Q"q}' | sort | uniq -c`):

| Quarter | Commits | Quarter | Commits |
|---|---|---|---|
| 2022-Q2 | 3 | 2024-Q4 | 371 |
| 2022-Q3 | 59 | 2025-Q1 | 251 |
| 2022-Q4 | 49 | 2025-Q2 | 287 |
| 2023-Q1 | 82 | 2025-Q3 | 381 |
| 2023-Q2 | 79 | 2025-Q4 | 536 |
| 2023-Q3 | 143 | 2026-Q1 | 325 |
| 2023-Q4 | 118 | 2026-Q2 | 500 |
| 2024-Q1 | 144 | 2026-Q3 | 530 |
| 2024-Q2 | 342 | 2026-Q4 (to Nov 30) | 291 |
| 2024-Q3 | 506 | | |

Cadence is accelerating: 111 (2022) → 422 (2023) → 1363 (2024) → 1455 (2025) → 1646 (2026, 11 months). The jump in 2024-Q2 coincides with the first tagged release, v0.5.0 (2024-06-21); [INFERRED] that this is when the repository became public — the public-announcement date was not verified (§7).

### 1.3 Bus factor
Top authors (`git log --format='%an <%ae>' | sort | uniq -c | sort -rn`):

| Rank | Author (identities merged) | Commits | Share | Affiliation (e-mail domain) |
|---|---|---|---|---|
| 1 | Ruihan Li `lrh2000` | 995 | 19.9% | pku.edu.cn; CODEOWNER of `/kernel/` and `/ostd/` |
| 2 | Jianfeng Jiang (2 e-mails) | 606 | 12.1% | antgroup.com |
| 3 | Zhang Junyang (2 e-mails) | 515 | 10.3% | stu.pku.edu.cn / antgroup.com; CODEOWNER of `/osdk/`, `/ostd/`, Makefile, OSDK.toml |
| 4 | Chen Chengjun | 357 | 7.1% | antgroup.com |
| 5 | Hongliang Tian | 211 | 4.2% | antgroup.com; founder, sole root CODEOWNER |
| 6 | Qingsong Chen | 188 | 3.8% | antgroup.com |
| 7 | Yuke Peng (2 e-mails) | 291 | 5.8% | gmail / antgroup.com |

- Top-1 author share: **19.9%**; top-3: **42.3%**; top-4: **49.5%**.
- By e-mail domain: `antgroup.com` 2031 (40.6%), `pku.edu.cn` 1000 (20.0%), `stu.pku.edu.cn` 671 (13.4%), `gmail.com` 519 (10.4%), `outlook.com` 198, `qq.com` 182, `intel.com` **105 (2.1%)**, `foxmail.com` 73.
- 2026 only (1646 commits): antgroup.com 537, pku.edu.cn 358, stu.pku.edu.cn 130, gmail 182, outlook 134, qq 91, foxmail 66, intel.com 16.
- [INFERRED] The dependency is on two institutions (Ant Group + a PKU group), not one: ~74% of commits come from those two address families. Intel's contribution is small in commit count (TDX enablement).

### 1.4 Lines of code by language (worktree, excluding `.git`)
Command per extension: `find $R -type f -name "*.<ext>" -not -path '*/.git/*' -print0 | xargs -0 cat | wc -l`

| Extension | Lines | Notes |
|---|---|---|
| `.rs` | **282,374** | 1576 files |
| `.c` | 39,535 | 256 of 257 files are test programs in `test/initramfs/src/` |
| `.h` | 2,182 | test headers |
| `.S` | 3,892 | assembly (41 files) |
| `.sh` | 9,046 | 198 scripts |
| `.md` | 18,076 | book + docs |
| `.toml` | 2,687 | |
| `.yaml`+`.yml` | 8,632 | CI, nixos tests |
| `.nix` | 3,413 | |
| `.scml` | 1,395 | syscall-coverage specs (own DSL) |
| `.patch` | 1,101 | 17 patches applied to Nixpkgs for the distro |

Total files: 3007.

Rust by top-level directory (`find $R/<dir> -type f -name "*.rs" -print0 | xargs -0 cat | wc -l`):

| Directory | .rs lines |
|---|---|
| `kernel/` total | 210,035 |
| — `kernel/core/` (`aster-core` crate) | 181,224 |
| — of which `core/src/fs/` | 54,761 |
| — of which `core/src/process/` | 17,101 |
| — of which `core/src/syscall/` | 16,399 |
| — of which `core/src/net/` | 15,450 |
| — of which `core/src/vm/` | 8,354 |
| — of which `core/src/device/` | 8,447 |
| — `kernel/libs/` (20 crates) | 20,650 |
| — `kernel/comps/` (4 crates: drm, i8042, simpledrm, uart) | 8,137 |
| `ostd/` total | 55,151 |
| — `ostd/src` (the `ostd` crate proper, the TCB) | **49,934** |
| — of which `ostd/src/mm/` | 13,980 |
| — of which `ostd/src/arch/` | 22,474 |
| — `ostd/libs/` (12 crates) | 5,217 |
| `osdk/` | 10,570 |
| `tools/` (sctrace etc.) | 2,677 |
| `test/` (nixos test framework) | 3,941 |

[INFERRED] The book claims OSTD "currently encompassing about 10K lines of code" (`book/src/ostd/README.md`); the measured TCB crate is **~50K** lines — the doc is stale and the TCB is 5× larger than advertised. unsafe-keyword occurrences: **1414** in `ostd/src` across 178 files, 62 in `ostd/libs`, **0 in `kernel/`** (the 4 grep hits are comments) — `rg -c '\bunsafe\b' <dir> | awk -F: '{s+=$NF} END {print s}'`. 49 files carry `#![deny(unsafe_code)]`.

### 1.5 Crates
- 104 `Cargo.toml` files contain `[package]`, but ~40 are test fixtures/templates (`foo`, `bar1`, `test-<test_name>`…).
- Workspace members (in-kernel, built by OSDK): **57** (`Cargo.toml` `[workspace] members`) = 1 `ostd` + 12 `ostd/libs` + 3 `osdk/deps` + 1 `kernel` + 15 `kernel/core/comps` + 4 `kernel/comps` + 20 `kernel/libs` + 1 `kernel/core`.
- Excluded host/user-space crates: 6 (`osdk`/`cargo-osdk`, `component`, `component-macro`, `controlled`, `cargo-component`, `sctrace`).
- Plus ~27 NixOS test packages under `test/nixos/tests` and 2 framework crates.

### 1.6 Test inventory
- **Unit tests in-kernel** (`make ktest`): `#[ktest]` macros run inside a QEMU guest via OSDK's test harness; `ostd-test` crate.
- **In-house syscall/subsystem regression**: 256 C programs under `test/initramfs/src/regression/{device,fs,intel_tdx,io,ipc,memory,network,process,security,time}`.
- **Third-party conformance** (`test/initramfs/src/conformance/`): LTP (20260529), gVisor gvisor syscall tests, Linux kselftest (pinned v6.18, subset of dirs), xfstests (ext2/overlay/tmpfs/virtiofs "short" lists), pjdfstest (ext2, ramfs).
  - LTP: 1908 lines in `testcases/all.txt`, **564 active** entries, **956 commented out** (disabled), 82 additionally blocked on exfat, 2 on ext2, 43 on aarch64 (`grep -v '^#' … | grep -c -v '^[[:space:]]*$'`).
  - gVisor blocklists: **559 blocked** cases across 54 files (`cat …/gvisor/blocklists/* | wc -l`).
  - kselftest blocklist: 91 blocked entries (`grep -v '^#' …/kselftest/blocklists | grep -c -v '^[[:space:]]*$'`).
- **NixOS interactive tests** (`test/nixos/tests/`, 22 suites: system-core, web-browsers, databases, containerization-and-virtualization, drm, …) driven by an in-house `nixos_test_framework` (Rust) that drives a VM shell.
- **Benchmarks** (`test/initramfs/src/benchmark/`): fio (ext2/nvme/virtiofs), hackbench, iperf3 (TCP/UDP), lmbench, memcached, nginx, redis, schbench, sqlite, sysbench, boot-time.
- [DOC] Note in `test/nixos/README.md`: "GUI and display validation are out of scope for the current headless NixOS test runner" — desktop-environment suite has **no automated test**.

### 1.7 CI (`.github/workflows/`, 29 workflows; all run in Docker containers `asterinas/kernel-dev:0.19.0-20261012` on GitHub-hosted runners)
- `test_x86.yml` (per PR + push to main): lint (`make check`), compile, usermode tests, `ktest`, OSDK tests (two images), boot matrix (linux-legacy32, multiboot2 SMP4, rootfs boot, PVH rootfs), regression (debug EFI-handover64; SMP4), conformance (ltp/gvisor/kselftest × 6 variants incl. IOMMU, microvm, exfat without KVM, SMP4), xfstests (ext2/overlay/tmpfs/virtiofs), pjdfstest (ext2/ramfs), cross-compile boot on `ubuntu-24.04-arm`.
- Arch/feature workflows: `test_riscv.yml`, `test_aarch64.yml`, `test_loongarch.yml`, `test_x86_tdx.yml` (nightly per README), `test_vmx.yml`, `test_x86_firecracker.yml`, `test_asterinas_vsock.yml`, `test_xfstests_full.yml`, `test_nixos_minimal.yml`, `test_nixos_full.yml` (scheduled), `test_iso_image.yml`, `test_nix_flake.yml`, `test_devcontainer.yml`, `test_cargo_component.yml`.
- Quality: `check_licenses.yml` (License Eye header check), `validate_scmls.yml` (syscall coverage specs vs. code), `invoke_aster_code_review.yml` (LLM reviewer skill), `close_stale_issues_and_prs.yml`.
- Publish: `publish_osdk_and_ostd.yml` (crates.io), `publish_sctrace.yml`, `publish_docker_images.yml`, `publish_aster_nixos.yml`, `publish_website.yml`, `push_cachix_*`, benchmark workflows for x86 and TDX that publish to `asterinas.github.io/benchmark/`.

## 2. Architecture

Evidence tags as in the brief. Paths are relative to the clone root `/var/tmp/os-research/repos/asterinas/` at HEAD `8c3943b2`.

### 2.1 Kernel model & privilege structure (critical)

**What a "frame" is.** The word *framekernel* is a metaphor, not a unit of isolation. [DOC `book/src/kernel/the-framekernel-architecture.md`] There is no runtime object called a frame: "frame" refers to the **OS Framework** (OSTD), a Rust crate that "encapsulate[s] low-level unsafe code within high-level safe APIs". The kernel is "partitioned in two halves: the OS Framework (akin to a microkernel) and the OS Services"; only the framework may use `unsafe`; OS services (syscalls, file systems, drivers) must be safe Rust; "the entire OS resides in the same address space (like a monolithic kernel)".

**Trusted vs untrusted components** [DOC `book/src/ostd/soundness/README.md`, `what-soundness-means.md`]:
- Trusted: Rust compiler + `core`/`alloc`; **OSTD itself** (the only crate allowed `unsafe`); bootloader + firmware; core hardware (CPU, memory controller, IOMMU when enabled).
- Not trusted (OSTD must stay sound regardless of their behaviour): all of `kernel/` (every driver, file system, the network stack, process management, IPC); injected policies (scheduler, frame allocator, slab allocator); user-space programs; **peripheral devices** (arbitrary DMA, interrupts, MMIO return values).

**How intra-kernel isolation is implemented — verified in code:**
- **It is language-level, not hardware-level.** No page-table split, no ring 3 for drivers, no Intel MPK/PKU, no segmentation exists between kernel components. At HEAD, `rg -i '\bMPK\b|\bPKU\b|pkey|protection key|wrpkru' ostd/src kernel book/src` finds only a CPU feature-flag string `"pku"` (`kernel/core/src/arch/x86/cpu.rs:738`), the `siginfo` `pkey` field (`process/signal/c_types.rs:199`) and a comment in an exception-code table — protection keys are detected, never used. In the docs at the first tagged release (v0.5.0) `git grep -n -i -E 'MPK|protection key|\bPKU\b|ring 3|\bCPL\b' v0.5.0 -- docs` → 0 hits. Everything runs in **ring 0, one address space, one page table set per CPU with a linear mapping of all physical memory** [DOC `safe-memory-management.md` §The Linear Mapping: `paddr + LINEAR_MAPPING_BASE = vaddr`].
- Enforcement = `#![deny(unsafe_code)]` in every non-OSTD crate. [CODE `kernel/core/src/lib.rs` line 8, `kernel/src/lib.rs` line 6, every `kernel/**/src/lib.rs`]; `rg -c '\bunsafe\b' kernel/` → **4 hits, all comments**; 49 files carry the lint.
- The privilege boundary is **OSTD's public safe API surface** [DOC soundness/README.md]. A driver can do anything safe Rust can do to any other kernel data structure it can reach; what it *cannot* do is (a) obtain a reference to memory that hardware or user space can mutate, (b) touch page tables, kernel stacks, heap slabs, frame metadata, (c) access sensitive MMIO/ports (APIC, IOMMU, PIC), (d) forge interrupts, (e) corrupt kernel-mode CPU state.
- **Sensitivity classification** [DOC `sensitivity-classification.md`]: CPU resources (CR0–CR4, MSRs, GDT/IDT/TSS, kernel GS base: sensitive; user registers/traps: insensitive), memory (kernel code/stack/heap/page-table/metadata pages: sensitive; user VM and untyped frames: insensitive), devices (local APIC, I/O APIC, IOMMU, PIC: sensitive; peripheral MMIO/ports/IRQs/DMA: insensitive). Rule: "Keep sensitive resources inside the framework (for soundness) and move insensitive resources outside (for minimality)."

**Mechanisms (each verified in code or cited to the doc):**
1. **Typed vs untyped frames** [CODE `ostd/src/mm/frame/untyped.rs` (`AnyUFrameMeta`), `frame/meta.rs` (`AnyFrameMeta` is an `unsafe trait`; `impl_frame_meta_for!` / `impl_untyped_frame_meta_for!` macros), `mm/io/mod.rs` (`VmReader`/`VmWriter`, 1066 lines)]. Only untyped frames expose `reader()/writer()` (`impl<UM: AnyUFrameMeta> HasVmReaderWriter for Frame<UM>`); those cursors use volatile reads/writes through raw pointers and never form `&T`/`&mut T`. Page-table pages (`PageTablePageMeta`) and slab pages (`SlabMeta`) are typed, hence unreachable.
2. **Frame lifecycle state machine** [DOC safe-memory-management.md; CODE `ostd/src/mm/frame/meta.rs`]: per-frame 64-byte `MetaSlot` with an `AtomicU64` refcount: `u64::MAX` = UNUSED, 0 = BUSY (init/drop), 1.. = IN_USE; `from_unused` uses CAS(UNUSED→0) so a frame cannot be double-allocated even by an adversarial injected allocator.
3. **User-space access** [CODE `ostd/src/mm/vm_space.rs` (758 lines), `ostd/src/user.rs`]: `VmSpace::reader/writer(vaddr,len)` are the only safe ways to touch user memory; they return `VmReader<Fallible>`; they fail if the page table is not the active one or the range crosses the user/kernel split. `CursorMut::map` accepts only `UFrame`; `map_iomem` only `IoMem<Insensitive>`.
4. **CPU state sanitisation** [CODE `ostd/src/user.rs`, `arch/x86/cpu/context/mod.rs`; RELEASES 0.19.0 PR #3785 "Clear IOPL in RFLAGS before returning to user space"]: RFLAGS.IF/ID forced, IOPL stripped on every user entry; `UserMode` is `!Send`.
5. **Device isolation = IOMMU, the only hardware-enforced intra-kernel boundary** [CODE `ostd/src/arch/x86/iommu/` (dma_remapping, interrupt_remapping, fault, registers), `ostd/src/mm/dma/dma_coherent.rs`, `dma_stream.rs`]: DMA memory must come from untyped segments, so the IOMMU page table only ever maps untyped memory; interrupt remapping is OSTD-only. **Caveat** [CODE `ostd/src/arch/x86/mod.rs` lines 109–115]: `iommu::init` is skipped entirely under TDX and on failure merely logs `"IOMMU initialization error"` and continues — so on hardware without VT-d, or on TDX guests, malicious-DMA protection is absent by design ("the threat model explicitly excludes malicious devices" [DOC safe-kernel-peripheral-interactions.md]).
6. **MMIO/port partitioning** [CODE `ostd/src/io/io_mem/allocator.rs`, `io/io_port/allocator.rs`, macro `sensitive_io_port!` putting ports in the `.sensitive_io_ports` linker section]: `IoMemAllocator`/`IoPortAllocator` are built from firmware ranges minus RAM minus system-device ranges; `IoMem<Sensitive>::read_once/write_once` and `IoPort::new` are `pub(crate) unsafe`.
7. **Policy injection with mechanism-enforced validation** [CODE `ostd/src/task/scheduler/mod.rs` (611 lines), `task/processor.rs`, `mm/heap/mod.rs`]: `Scheduler`/`LocalRunQueue`/`GlobalFrameAllocator`/`GlobalHeapAllocator` are safe traits; OSTD still guards against a wrong scheduler with a per-task `switched_to_cpu: AtomicBool` CAS (a task can never run on two CPUs), validates `HeapSlot` size/alignment, panics if a slab with live slots is dropped.
8. **Atomic mode** [CODE `ostd/src/task/atomic_mode.rs`, `sync/`]: `DisabledPreemptGuard`/`DisabledLocalIrqGuard` are `!Send`; every context switch and sleep path asserts not-atomic (sleeping with a spinlock held panics instead of deadlocking).

**TCB size — what the project says vs what I measured.**
- Book: OSTD "currently encompassing about 10K lines of code" [DOC `book/src/ostd/README.md`]. ATC 2025 abstract: TCB "only about 14.0% of the codebase" [PAPER].
- Measured: `ostd/src` = **49,934** lines of `.rs` in 178 files containing the `unsafe` keyword (1,414 occurrences) — `find ostd/src -type f -name '*.rs' -print0 | xargs -0 cat | wc -l`. Kernel-side safe code = 210,035 lines. TCB share [INFERRED, line counts incl. comments/tests] = 49,934 / (49,934 + 210,035) = **19.2%**. The book's 10K figure is stale by ~5×.
- What is *not* in the count: OSTD's external unsafe dependencies do the actual privileged work — `x86_64`, `x86`, `acpi`, `multiboot2`, `tdx-guest`, `uefi`, `riscv`, `sbi-rt`, `loongArch64`, `unwinding`, `intrusive-collections`, `volatile`, `uart_16550` [CODE `Cargo.toml` §"External dependencies only for unsafe crates"]. A sound TCB claim must include those crates; the book's trust model does not list them. [INFERRED] The real TCB is materially larger than 19%.

**Design constraint with performance consequences.** [CODE `ostd/Cargo.toml` comment] Target triples are chosen "to prevent the generated machine code from using any vector or floating-point registers" (`x86_64-unknown-none`, `riscv64imac`, `loongarch64-unknown-none-softfloat`, `aarch64-unknown-none-softfloat`); `aes-gcm` is built with `force-soft`; a FIXME states the kernel lacks FPU-state saving in kernel context. [INFERRED] Kernel `memcpy`/checksum/hash/crypto therefore run with scalar code only — one plausible contributor (not measured) to the slower bulk-I/O and network paths in §3.

**Evolution (docs + git history):**
- 2022-05-17 `17e53f9b` "Initial commit": README titled **"kxos — a modern and secure OS kernel written in Rust, especially suitable for TEEs"** [CODE `git show 17e53f9:README.md`].
- 2022-07-20 `82da7b3e` "Add chapter Privilege Separationn": first design doc. Privilege separation is *already* defined as privileged core (unsafe allowed) vs unprivileged components (no unsafe) — language-level from day one; sibling chapters `capabilities/` (type-level capabilities) and `privilege_separation/{syscall_workflow,pci_virtio_drivers}.md` [CODE `git show 82da7b3e:docs/src/privilege_separation/README.md`].
- 2023-03-14 `8f8649bf` "update README files": the word *framekernel* first appears in README (pickaxe `-S'framekernel' -- README.md`); 2024-01-26 `b202fb53` "Add Framekernel doc".
- Top-level directory `framework/` (the "Asterinas Framework") renamed to `ostd/`; "OSTD" first in a commit message 2024-07-18 `f86583db` "Make essential changes for publishing OSTD" (crates.io publication).
- The old `kernel/components/` tree with per-component init-dependency ordering was replaced by `kernel/comps/` (drivers usable by any kernel) + `kernel/core/comps/` (kernel-aware components); today the "component system" (`kernel/libs/comp-sys/component`) is **only an initialisation-ordering framework**: `#[init_component]` registers a function for one of three stages — Bootstrap, Kthread, Process — invoked via `component::init_all(stage, component::parse_metadata!())` using the `inventory` crate and `Components.toml` [CODE `kernel/libs/comp-sys/component/README.md`, `kernel/core/src/init.rs` lines 26, 43, 267]. [INFERRED] The capability-based inter-component access control described by the stub pages `the-approach/{components,capabilities}.md` (each a single heading) never shipped as isolation; `aster-rights` survives only as a file/VMO rights type (`Rights::READ/WRITE/EXEC/DUP/SIGNAL`, `TRights!` typeflags) used internally [CODE `kernel/libs/aster-rights/src/lib.rs`].
- No `aster-space` (an MPK-based kernel-space isolation crate published by the project) path or commit ever existed in this repository (`git log --all --name-only | grep -i aster-space` → 0). Whether it was used out-of-tree was not verified (§7).

### 2.2 Boot path
[CODE `ostd/src/lib.rs::init`, `arch/x86/mod.rs::late_init_on_bsp`, `arch/x86/boot/{bsp_boot.S,smp.rs,multiboot/,pvh/,linux_boot/}`, `ostd/libs/linux-bzimage/`, `kernel/core/src/init.rs`]
1. Entry from one of six x86 boot protocols [DOC `linux-compatibility/README.md` §Boot protocols]: Multiboot, Multiboot2, PVH, Linux 32-bit boot protocol, Linux EFI handover, PE/COFF entry point. The kernel can be packaged as a Linux **bzImage** (`linux-bzimage-builder/-setup` crates) so GRUB, QEMU `-kernel`, Firecracker and OVMF all load it unmodified.
2. `ostd::init()` on the BSP [CODE lib.rs:81–145]: `enable_cpu_features` (CR0.WP/NE/MP, CR4 PGE/OSFXSR/OSXSAVE/FSGSBASE, XCR0 SSE/AVX/AVX-512) → early frame allocator → early cmdline → serial → log → `cpu::init_on_bsp` (CPU-local) → **frame metadata** → **frame allocator** → `init_kernel_page_table` + activate → `sync::init` → `boot::init_after_heap` (heap) → `late_init_on_bsp` (IDT/traps, I/O-memory builder, APIC, IRQ chip, IPIs, TSC frequency, timer, **`boot_all_aps`**, TDX memory accept on BSP, **IOMMU init**, `crate::io::init`, ACPI, power) → `smp::init` → dismiss boot page table → enable local IRQs → `invoke_ffi_init_funcs()` (walks `.init_array` between `__sinit_array`/`__einit_array` so components' constructors run).
3. TDX [CODE `arch/x86/mod.rs::init_cvm_guest`, `arch/x86/tdx_guest.rs`, `mm/frame/unaccepted.rs`]: runtime-detected via `tdx_guest::tdx_is_enabled()` under the default `cvm_guest` feature; `init_tdx`, `reduce_unnecessary_ve`, `disable_sept_ve`, enable "zero step attack" notification metadata, then **accept unaccepted memory on all vCPUs in parallel** (PR #3640).
4. `aster_core::boot()` [CODE `kernel/src/lib.rs` (`#[ostd::main]`), `kernel/core/src/init.rs`]: component **Bootstrap** stage → `init()` (power, arch, threads, random, driver, time, net, sched, process, fs, security) → per-CPU init on BSP → `register_ap_entry(ap_init)` → spawn per-CPU **idle threads** (policy `Idle`) → BSP idle loop spawns `first_kthread`, which runs component **Kthread** stage, mounts initramfs or switches to a rootfs (`root=/dev/…`, PR #3425), inits vDSO, then spawns the init process (initramfs `/init`, or `/sbin/init`, `/etc/init`, `/bin/init`, `/bin/sh` on a rootfs — same probe order as Linux `init/main.c`, cited in code). Component **Process** stage runs in the first process.
5. Other architectures [CODE `ostd/src/arch/{riscv,loongarch,arm}/`]: RISC-V via SBI (`sbi-rt`) + device tree, with Sv39 mode option (`riscv_sv39_mode`) and full ≤32-CPU SMP (0.17.0 PR #2547); LoongArch via device tree; AArch64 via FDT, GICv3, generic timer, PL031 RTC, PL011 UART, virtio-mmio [DOC RELEASES 0.19.0].

### 2.3 Execution model (critical)
[CODE `ostd/src/task/`, `kernel/core/src/{thread,process,sched}/`]
- **Two layers.** OSTD provides a green-thread-like **`Task`** abstraction: each `Task` owns a kernel stack and an optional `UserMode`; `TaskOptions::new(closure).cpu_affinity(..).sched_policy(..).spawn()`. The scheduler is **injected**; OSTD ships only a FIFO fallback (`fifo_scheduler.rs`, 124 lines). Asterinas injects a Linux-style class scheduler (`kernel/core/src/sched/sched_class/mod.rs`, 443 lines).
- **1:1 threading.** Every Linux thread = one `Task` with its own kernel stack (`thread/task.rs::create_new_user_task`); `PosixThread { process: Weak<Process>, task: Weak<Task>, tid, credentials, … }` [CODE `process/posix_thread/mod.rs:52`]. Kernel threads, the work-queue workers and `ksoftirqd` are also `Task`s [CODE `thread/kernel_thread.rs`, `thread/work_queue/`, `thread/softirqd.rs`]. Consequence [INFERRED]: thread creation costs a kernel stack + page-table switch; no shared-address-space cheap threads — same as Linux, fine.
- **Scheduler classes** [CODE `sched_class/{mod,fair,real_time,stop,idle}.rs`]: `stop` → `real_time` (FIFO, RR) → `fair` → `idle`, per-CPU run queues under `SpinLock<_, LocalIrqDisabled>`. The fair class is **CFS**: `weight = 1024 * 1.25^(-nice)` table, `BinaryHeap` ordering, time slices from TSC ("`arch::read_tsc as sched_clock`"). Linux policies surfaced: Normal, FIFO, RR, Idle; **Batch, Deadline (SCHED_DEADLINE), sched_ext are "Not supported"** [CODE `sched_class/policy.rs:31–39`]. [INFERRED] This is pre-EEVDF Linux design; the schbench SMP8 tail in §3 is consistent with a per-CPU run-queue design lacking effective load balancing.
- **Preemption.** Preemptive for user tasks: `enable_preemption_on_cpu()` registers a per-CPU timer tick that calls `local_rq.update_current(UpdateFlags::Tick)` and sets a need-preempt flag [CODE `ostd/src/task/scheduler/mod.rs:97–110`]. Kernel code runs with preemption enabled except in **atomic mode** (preempt or IRQs disabled), tracked by guard types [DOC safe-kernel-logic.md].
- **Interrupts and softirq.** OSTD owns IDT/APIC/IOAPIC(GICv3/PLIC); drivers register `IrqLine` callbacks; top/bottom halves via `register_bottom_half_handler_l1`; `aster-softirq` provides `SoftIrqLine` with RX/TX network and block softirqs executed by `ksoftirqd` [CODE `kernel/core/comps/softirq/src/`, RELEASES 0.19.0 PR #3744].
- **Work queue** [CODE `thread/work_queue/{worker_pool,worker,work_item,simple_scheduler}.rs`]: a Linux-style workqueue with a simple scheduler.
- **Exceptions/panics — verified in `kernel/core/src/thread/oops.rs`.** "In Asterinas, a Rust panic leads to a kernel 'oops'". `static PANIC_ON_OOPS: AtomicBool = AtomicBool::new(true)`: **by default any uncaught panic prints a stack trace and calls `panic::abort()` — the whole kernel stops.** A Linux-like per-thread recovery path exists (`catch_panics_as_oops`, per-thread oops, `MAX_OOPS_COUNT = 10_000`) but is only taken when `panic_on_oops` is false, and a TODO says the switch is not yet wired to the kernel command line. Consequence: safe Rust removes memory corruption, but a stray `unwrap`/slice index in a driver is a system halt, not a contained fault — there is no driver restart or fault-isolation domain. This is the central architectural trade-off versus microkernels/drivers-in-userspace, and it is why RusyFuzz's panic-guided fuzzing ("unchecked indexing, failed unwraps … crash the system" [PAPER ICSE 2026 abstract]) is the project's most relevant testing work.
- **SMP.** Boot-time SMP via `boot_all_aps`; CI tests `SMP=4` and schbench `smp8`; RISC-V documented as full ≤32 CPUs; no CPU hotplug, no idle states deeper than `halt_cpu()` [CODE `init.rs` idle loops]. Default QEMU config is **`SMP=1`** (`tools/qemu_args.sh:131`).
- No power management beyond halt/restart handlers (`ostd/src/power.rs`), no CPU frequency scaling [INFERRED from absence; not exhaustively searched].

### 2.4 Memory management (critical)
[CODE `ostd/src/mm/` (13,980 lines), `osdk/deps/frame-allocator/` (~1.4K), `osdk/deps/heap-allocator/` (~760), `kernel/core/src/vm/` (8,354)]
- **Physical frames** [CODE `ostd/src/mm/frame/{mod,meta,segment,unique,untyped,linked_list,allocator}.rs`]: `Frame<M: AnyFrameMeta>` (single page) and `Segment<M>` (contiguous range); `UniqueFrame`/`FrameRef`; metadata in a linear `FRAME_METADATA_RANGE`. A **buddy-system allocator with per-CPU caches and pools** lives *outside* the TCB as the injectable `osdk-frame-allocator` [DOC its README; files `chunk.rs`, `cache.rs`, `pools/{mod,balancing}.rs`, `smp_counter.rs`]. This is the layer the **CortenMM** paper (SOSP 2025 Best Paper) describes [PAPER, venue verified; contents not read — ACM DL returned 403].
- **Heap**: OSTD provides `Slab`/`HeapSlot`/`AllocDispatch` and validates slots; the slab policy is the injected `osdk-heap-allocator` (`slab_cache.rs`, `cpu_local_allocator.rs`).
- **Page tables** [CODE `ostd/src/mm/page_table/{mod,node,cursor,boot_pt}.rs`]: generic multi-level node API with a **cursor** model (`cursor/mod.rs` 602 lines; fine-grained locking, "two-phase locking scheme" since PR #1948), supports huge leaves (2 MiB/1 GiB) at the mechanism level and tracks mapped CPUs for TLB flushing (`mm/tlb.rs`, `RcuDrop`: frames are freed only after flush IPIs are acked).
- **Kernel address space** [CODE `mm/kspace/{mod,kvirt_area}.rs`]: linear mapping of all RAM + `kvirt_area` allocator. No KASLR (grep in §2.11).
- **User address space** [CODE `ostd/src/mm/vm_space.rs` + `kernel/core/src/vm/`]: Zircon-flavoured model — `Vmar` (VM address region), `VmMapping`, `Vmo` (VM object) backing a per-file `PageCache` (`page_cache/mod.rs`, 751 lines: four layers PageCache → Vmo → CachePage → `PageCacheBackend`), `rmap.rs` (reverse mappings, added 0.19.0 PR #3421), interval sets, fork/remap/protect handlers.
  - **Page granularity is 4 KiB everywhere in the kernel VM layer**: the fault handler maps `PAGE_SIZE` at a time with a read-around of `SURROUNDING_PAGE_NUM` pages (`vm/vmar/vm_mapping.rs:382–686`); `rg -i 'huge.?page' kernel/core/src/vm` → 0 hits. [INFERRED] No transparent huge pages, no explicit hugetlbfs, no `madvise(MADV_HUGEPAGE)`.
  - **No swap, no page reclaim** in practice: `swapon/swapoff` are ❌ in the syscall table [DOC linux-compatibility/README.md]; `page_cache/tests/evict.rs` exists but no global reclaim/LRU was found. [INFERRED] Memory pressure ends in allocation failure or OOM rather than swapping — a hard limit for a desktop with browsers.
  - Supported: `mmap/munmap/mprotect/mremap/madvise/msync/brk`, `MAP_32BIT`, `MREMAP_DONTUNMAP`, memfd (+sealing, execution), `O_TMPFILE`, `msync` ("based on an inefficient implementation" per 0.16.0 notes), file-defined mapping logic (PR #3853). ❌: `mlock*`, `mincore`, `mbind`, `set_mempolicy`, `remap_file_pages`, `vmsplice`, `userfaultfd`, `membarrier`, `rseq`.
- **DMA** [CODE `mm/dma/{dma_coherent,dma_stream,util}.rs`, `kernel/libs/dma-pool`]: coherent and streaming mappings from untyped memory, IOMMU-mapped on demand.
- **Unaccepted memory** for TDX (`frame/unaccepted.rs`).
- No NUMA policy, no memory cgroup controller beyond PID/CPU [DOC RELEASES 0.18.0].

### 2.5 IPC & ABI (critical)
- **Syscall surface (x86-64): 245 dispatch entries** [CODE `kernel/core/src/syscall/arch/x86.rs` lines 189–433; `grep -c '=>' … = 245`], matching the book's "over 240" table [DOC `linux-compatibility/README.md`]. Implemented: file I/O (incl. `openat2`? **no** — `openat` only; `statx`, `faccessat2`, `fchmodat2`, `close_range`, `fadvise64`, `fallocate`, `copy_file_range` ❌), memory (§2.4), processes (`clone/clone3`, `fork/vfork`, `execve/execveat`, `pidfd_*`, `unshare/setns`, `pivot_root`, `prctl`, `ptrace` with `PTRACE_SETOPTIONS/SYSCALL/PEEK/POKE`), signals (`rt_sig*`, `signalfd`, `sigaltstack`, timers, timerfd, `setitimer`), IPC (pipes, FIFOs, UNIX stream/dgram/seqpacket sockets, `futex` incl. `FUTEX_WAKE_OP`, **SysV semaphores only** — `shmget/shmat/shmctl`, `msgget/msgsnd/msgrcv/msgctl`, POSIX MQ ❌), new mount API (`fsopen/fsconfig/fsmount/move_mount/listmount`; `open_tree`, `mount_setattr` ❌), inotify (fanotify ❌), epoll/poll/select, eventfd, xattrs, capabilities (`capget/capset`, file caps, ambient, bounding set), rlimits (`prlimit64`), `getrandom`, `reboot`, `uname`, `sysinfo`, `rusage`, `kcmp` ❌.
  - **Notable absences for a desktop/consumer system** [DOC table; cross-checked against the dispatch file]: `seccomp` (no syscall at all), `bpf`, `io_uring_*`, `perf_event_open`, `keyctl/add_key`, `membarrier`, `rseq`, `userfaultfd`, `process_vm_readv/writev`, `splice/tee/vmsplice`, `sendfile` is present but `recvmmsg` ❌, `clock_settime/getres/adjtime` ❌, `settimeofday` ❌, `swapon` ❌, `quotactl` ❌, `ioperm/iopl` ❌, `modify_ldt` ❌ (no 16-bit/vm86, no Wine-style LDT), `sysfs`/`/_sysctl` ❌, kernel-module syscalls ❌ by policy.
  - Each syscall has a per-flag audit recorded in a small DSL (`.scml`, 75 files, 1,395 lines) validated by CI (`validate_scmls.yml`) [CODE `book/src/kernel/linux-compatibility/syscall-flag-coverage/`]. This is an unusually honest compatibility ledger.
- **Entry/exit** [CODE `ostd/src/arch/x86/trap/{syscall.S,mod.rs}`]: `syscall`/`sysret` (or `iret` "if the context is not clean", PR #2271); `swapgs` done with IRQs disabled [DOC safe-user-kernel-interactions.md]; args sliced per arity at compile time (`args[..N]`).
- **vDSO** [CODE `kernel/core/src/vdso.rs` (512 lines)]: `__vdso_clock_gettime`, `__vdso_gettimeofday`, `__vdso_time`; arch-aware (x86-64, RISC-V, AArch64; "TODO: Add vDSO support for LoongArch" `core/src/lib.rs:53`).
- **libc**: the distribution is NixOS 26.05 userspace, i.e. **glibc** binaries, dynamically linked, run unmodified (with 13 package patches, §2.9) [CODE `distro/`, RELEASES 0.19.0 PR #3653]. musl: BusyBox/musl is used in the initramfs test images [INFERRED from `test/initramfs/nix`]. LTP 20260529, gVisor tests, kselftest 6.18 run against the ABI in CI.
- **ptrace/GDB/strace** work (0.18.0), including "kernel-side patches" and a Yama ptrace scope [DOC RELEASES 0.18.0].
- **Sockets**: AF_UNIX, AF_INET (TCP/UDP, "initial IPv6 support" PR #3129), netlink limited to `NETLINK_KOBJECT_UEVENT` (partial) — `NETLINK_ROUTE` largely blocked in the gVisor blocklist (34 entries) [CODE `test/initramfs/src/conformance/gvisor/blocklists/socket_netlink_route_test`]. vsock (rewritten PR #3122), virtio-fs, vsock for Kata/CoCo [DOC `vm-based-containers/`].

### 2.6 Module & driver model (critical)

**There is no Linux-driver reuse mechanism in Asterinas.** This contradicts the brief's premise, so the negative evidence is given in full:
- `git log --oneline -i --grep=bindgen` → 0 commits; `git log --all --name-only | grep -i bindgen` → 0 files; `rg -i bindgen .` → 0 hits. No C headers, no shim layer, no GPL Linux driver source is compiled in: the 257 `.c` files in the tree are all test programs under `test/initramfs/src/` (plus one book example).
- [DOC `linux-compatibility/README.md`]: Asterinas "does not, nor will it in the future, support the loading of Linux kernel modules."
- [DOC `roadmap.md`]: "One of the biggest challenges for a new OS kernel is driver support… we have decided to enter the cloud market first. The main device driver requirement for the VM environment is virtio, which is already supported."
- All drivers are **native, clean-room, safe-Rust** implementations under MPL-2.0 that cite Linux only as a behavioural reference (e.g. `overlayfs/real.rs:95–96` "Reference: elixir.bootlin.com/linux/…/copy_up.c#L392-L416").

**Model** [CODE `kernel/src/lib.rs`, `kernel/Cargo.toml`, `kernel/core/comps/device/src/`]:
- **Static linkage only.** The kernel is an "assembler crate" (`asterinas`) that depends on `aster-core` plus "high-level component crates" pulled in with `extern crate aster_drm as _;` so their `#[init_component]` registrations are linked. Adding a driver = adding a workspace crate + one `extern crate` line + rebuilding. No loadable modules at runtime, ever.
- **Device model** (`aster-device`, 5,597 lines, added 0.19.0 PR #3889): typed `Driver<B>` can only register on bus `B`; `ClassDevice<C>`; observers; sysfs `Attr<D>` bound to device type; registration triggers probe, `/sys` entries and `/dev` nodes through the new devtmpfs (PR #3621); `uevent.rs` → `NETLINK_KOBJECT_UEVENT`. [CLAIM RELEASES 0.19.0] "the type system enforces what Linux's driver core enforces by convention."
- **Driver → kernel dependency direction.** Drivers under `kernel/core/comps/*` depend on `aster-core` types (e.g. `aster-drm` imports `aster_core::{device, process, security::lsm::hooks}`) [CODE `kernel/comps/drm/src/lib.rs:16–20`], i.e. they are **not** independent of the Linux-ABI kernel. Only `kernel/comps/{drm,i8042,simpledrm,uart}` are nominally "high-level"; in practice the split introduced in PR #3637 is recent and the coupling is high.
- **How isolation protects the kernel from drivers**: only the §2.1 mechanisms — a buggy driver cannot corrupt memory, DMA only into untyped frames (if the IOMMU is on), cannot touch APIC/IOMMU registers, cannot inject interrupts. It **can** panic the kernel, hold locks, leak memory, starve CPU, or misbehave logically; a malicious-but-safe driver is not contained in confidentiality either (it can read any kernel data reachable through safe APIs it is handed, and all kernel code is one address space). [INFERRED from the trust model; the project's own claim is limited to *memory safety* ("Soundness is distinct from correctness" [DOC what-soundness-means.md]).]

### 2.7 Storage & file systems
- **Block layer** [CODE `kernel/core/comps/block/` (2,031 lines): `bio.rs`, `request_queue.rs`, `partition.rs`, `impl_block_device.rs`]. Drivers: **virtio-blk** (`aster-virtio/device/block`), **NVMe** (`aster-nvme`, 2,793 lines; PRP lists, concurrent I/O commands, partitions, MSI-X; added 0.18.0 PR #1984). **No SATA/AHCI, no USB storage, no SD/eMMC, no NVMe-over-Fabrics, no md/dm-crypt.**
- **File systems** [CODE `kernel/core/src/fs/fs_impls/`, line counts in §1.4]: ext2 (10,484 lines; rewritten 0.18.0 PR #3171; xattrs, block-pointer tree, indirect blocks), exfat (4,230), overlayfs (7,259; reimplemented 0.19.0 PR #3795), procfs (5,577), ramfs (2,272), virtiofs (2,776; mmap, `O_DIRECT`, inode cache), cgroupfs (2,561), sysfs (1,186), configfs (614), devpts (765), devtmpfs (541), pseudofs (1,260), tmpfs (101 — alias of ramfs). VFS 9,204 lines: mount namespaces, **mount propagation** (0.19.0), new mount API, `Dentry` revalidate, page cache, range locks, inotify, ioctls, birth time.
  - **No journaling file system at all** (ext4, btrfs, XFS, ZFS, F2FS absent; `aster-mlsdisk` (13,656 lines) is a research LSM-tree *secure block device* for TEEs, the FAST 2026 paper, not a general FS). ext2 on power loss risks corruption that ext4+ would not. exfat supports neither `RENAME_EXCHANGE` nor several attributes ("not supported in our implementation" — `exfat/inode.rs:55–63`).
  - Missing: FUSE (`aster-fuse`, 3,273 lines, exists as a library — whether `/dev/fuse` is wired was not verified), NFS/CIFS/9p, ISO9660/UDF (the ISO installer must therefore be read by something else — not verified), squashfs/erofs (so NixOS store images cannot be squashfs), FAT32 (only exFAT).
- **Page cache/writeback** [CODE `vm/page_cache/`]: per-inode `PageCache` with clean/dirty/uninitialised states, `flush`, `evict`; writeback threaded through `PageCacheBackend`. ext2 is not journaling, and `fsync` semantics under crash were not evaluated here.
- **xfstests** (short lists) pass for ext2, overlay, tmpfs, virtiofs in CI; pjdfstest for ext2/ramfs [CODE `.github/workflows/test_x86.yml:204–277`].

### 2.8 Networking
- Stack: **smoltcp** (project fork `asterinas/smoltcp`, tag `r_2026-08-11_1b7629c`) for TCP/UDP sockets, wrapped by **`aster-bigtcp`** (6,479 lines) which "reuse[s] the powerful TCP implementation of smoltcp, while reimplementing Ethernet and IP protocols" because smoltcp's "number of sockets is always small" design "cannot satisfy the need … of a general-purpose OS kernel" [CODE `kernel/libs/aster-bigtcp/src/lib.rs` doc]. Socket layer: `kernel/core/src/net/socket/` 14,320 lines (UNIX, TCP, UDP, vsock, netlink uevent).
- **NIC drivers: virtio-net only.** [CODE `aster-virtio/device/network/`] No physical Ethernet (e1000/igc/ice/r8169), no Wi-Fi at all, no bridge/tap/tun (`/dev/net/tun` not found), no netfilter/nftables, no `NETLINK_ROUTE` completeness (`ip addr` only worked from 0.19.0, PR #3633; unified routing table PR #3701), IPv6 "initial".
- Softirq-based RX/TX; [CODE `aster-network/src/lib.rs`] a single global `BTreeMap` of devices under one spinlock and the RX/TX handlers iterate **all** devices and callbacks (TODO in code: "We should handle network events for just one device per softirq"). [INFERRED] a scalability ceiling consistent with the iperf3 numbers in §3.

### 2.9 Userland
- Asterinas ships **no userland of its own**. The userland is **NixOS 26.05** (~120k packages in Nixpkgs) rebuilt against the Asterinas kernel: systemd, glibc, coreutils, bash/zsh/fish, Nix itself, Podman (+ runc), QEMU (nested), XFCE, Xorg, Firefox, OpenJDK, Go, Rust, GCC/Clang, Python, PyTorch/TensorFlow, Ollama, Codex, Redis, etcd, nginx/Apache/Caddy, FFmpeg, OpenArena, SuperTuxKart [DOC `book/src/distro/popular-applications/README.md` — 125 documented entries by my hand count of the table, MuPDF listed twice].
- **Install path**: ISO installer → `aster-nixos-install --config configuration.nix --disk /dev/vda` [DOC `distro/README.md`]. "Asterinas NixOS is not ready for production use." `nixos-rebuild` to change configuration is "not supported yet" [DOC desktop-environments…/README.md].
- **13 patches to Nixpkgs packages** reveal the gaps [CODE `distro/etc_nixos/overlays/**/*.patch`]: systemd (skip mount-state checking via epoll on `/proc/mountinfo`; `MS_SLAVE`→`MS_PRIVATE`; disable loop-too-fast warning), runc (disable eBPF device filtering, disable `/dev/mqueue`, `MS_SLAVE`→`MS_PRIVATE`, disable `/etc/hosts`+`resolv.conf` injection), nixos-rebuild-ng & switch-to-configuration-ng (bypass systemd-dbus), Xorg fbdev (skip `/sys` graphics check; dated 2025-05, pre-DRM), xfdesktop monitor identifiers, jtreg build fixes.
- **Self-hosting** since 0.19.0: Asterinas NixOS builds and boots Asterinas (Nix, Cargo, rustc, QEMU on Asterinas) [DOC `distro/building-on-asterinas.md`, PR #3749].
- **Verified-program tests**: 205 `#[nixos_test]` cases in 20 suites (`rg -c '#\[nixos_test\]' test/nixos/tests`; system-core 47, file-management 48, development-tools 35, networking 16, multimedia 16, databases 7, containerization 6 …, **drm 1**).

### 2.10 Graphics/UI stack (critical)
- **There is no Asterinas GUI stack.** Graphics = a Linux-ABI **DRM/KMS** implementation plus **Xorg from Nixpkgs** plus **Mesa software rasterisation**.
- **DRM** [CODE `kernel/comps/drm/src/` (5,791 lines; added 0.19.0 PRs #3787/#3925/#3888/#3941)]: DRM core (`device.rs`, `file.rs`, `minor.rs` with Primary/Render minors), **GEM** dumb buffers + `DrmGemShmemBackend` (`gem/{object,shmem,mmap_offset}.rs`), **KMS** object model (`kms/objects/{connector,crtc,encoder,plane,framebuffer,property}` with blobs and IN_FORMATS), pixel formats. Ioctls handled (28 distinct `DRM_IOCTL_*` symbols found): VERSION, GET_CAP, SET_CLIENT_CAP, SET/GET_MASTER, AUTH_MAGIC, GEM_CLOSE, MODE_CREATE/MAP/DESTROY_DUMB, MODE_ADDFB/RMFB/DIRTYFB, MODE_GET{RESOURCES,CRTC,CONNECTOR,ENCODER,PLANE,PLANERESOURCES}, MODE_OBJ_GETPROPERTIES, MODE_GETPROPERTY/PROPBLOB, MODE_SETCRTC, PRIME_HANDLE_TO_FD/PRIME_FD_TO_HANDLE. **Not present**: `ADDFB2`, atomic `MODE_ATOMIC`, `MODE_PAGE_FLIP`, dumb `MODE_MAP_DUMB` is present but no DMA-BUF import/export ioctls, no `GETFB2`, no sync objects (`DRM_IOCTL_SYNCOBJ_*`), no render-node GPU driver.
- **Only driver: `aster-simpledrm`** (278 lines) over the bootloader/UEFI framebuffer via `aster-framebuffer` [CODE `kernel/comps/simpledrm/src/lib.rs`]. Legacy fbdev `/dev/fb0` still exists (0.17.0 PR #2216).
- **X server configuration shipped by the distro** [CODE `distro/etc_nixos/overlays/desktop/patches/xorgServer/10-modesetting.conf`]: `Driver "modesetting"`, `Option "Atomic" "false"`, **`Option "AccelMethod" "none"`**, `Option "ShadowFB" "true"`, **`Option "PageFlip" "false"`**, one fixed mode `1280x800` ("Must match the EFI framebuffer resolution"), evdev keyboard/mouse on fixed `/dev/input/event0|1`.
- Book: "The current graphics stack relies on the CPU for rendering and display updates… TODO: Revisit this guidance when hardware-accelerated GPU drivers are supported" [DOC desktop-environments…/README.md]. Verified: Xorg modesetting over DRM/KMS, `simpledrm` over UEFI framebuffer, "Mesa software rendering through GLX". **No Wayland compositor, no Vulkan, no EGL/GLES, no GPU driver** is mentioned anywhere in `book/src` or `distro/` (`rg -i 'wayland|weston|sway|vulkan|\begl\b|gles'` → 0 relevant hits).
- **Input** [CODE `aster-input` (1,257), `kernel/core/src/device/evdev/` (825)]: input core, evdev `/dev/input/eventX`, i8042 keyboard+mouse (1,543 lines; x86 only), virtio-input, virtio-keyboard. No USB/HID, no libinput-specific ioctls verified.
- [INFERRED] For a new OS this is the least transferable and least mature subsystem: no vsync-aligned flips, no hardware acceleration, no multi-monitor/mode setting, a fixed resolution, and the whole desktop path is "Xorg → shadow FB → dumb buffer → UEFI framebuffer". It is a demonstration that the Linux DRM ABI is implementable in safe Rust, not a GUI stack.

### 2.11 Reliability & evolution
- **Panics as the failure mode**: Rust safety converts memory bugs into panics; the kernel has `oops.rs` handling but no fault-isolation domain for drivers (§2.3). ICSE 2026 RusyFuzz found **70 developer-confirmed bugs** across Asterinas/Redox/RuxOS by targeting panics ("unchecked indexing, failed unwraps") [PAPER abstract] — evidence that logic bugs reaching panics are the dominant bug class in the framekernel model.
- **Formal/semi-formed verification**: *Converos* (ATC 2025) model-checks Rust OS kernel concurrency; the soundness documents are an informal argument, explicitly not a proof ("formal verification … is not an immediate priority" [DOC `ostd/README.md`]).
- **Release engineering**: 40 tags, roughly monthly-plus cadence since 2024-06 (v0.5.0 2024-06-21 … v0.17.0 2025-12-14 … v0.19.0 2026-10-12); point releases within days for regressions (0.17.1, 0.17.2, 0.18.1). `RELEASES.md` curated by the founder; RFC process since 0.17 (3 RFCs).
- **Fixed-in-release bugs that show the risk of a young kernel** [DOC RELEASES.md]: "page cache bug that leaks uninitialized memory to userspace" (#3256, fixed 0.18.0), "virtio-blk DMA sync for writes" (#3291), "Clear IOPL in RFLAGS before returning to user space" (#3785, 0.19.0 — a user space could previously execute `in/out` privileged-port instructions if IOPL was inherited), "Make `UniqueFrame::repurpose` sound" (#2441), "Fix lots of bugs in System V semaphores" (#3199), "Fix a lot of bugs in procfs" (#2553), "Corrupted ELF loading" (#2777), RISC-V TLB invalidation (#3673), TDX `MapGPA` retry (#3339, #3845). Each is honest and fixed; together they show the soundness argument does not cover logic errors in OSTD's own callers, and that hardware-state sanitisation gaps (IOPL) are found by inspection years in.
- **CI breadth is a real strength**: 29 workflows, 5 conformance suites, 5 FS in xfstests/pjdfstest, 4 architectures, TDX, VMX, Firecracker, vsock, NixOS minimal/full, ISO boot.
- **Security features**: capabilities, file capabilities, ambient caps, bounding set, securebits, `PR_SET_NO_NEW_PRIVS`, Yama ptrace scope, initial LSM framework with a capability module (PRs #3078, #3131), namespaces (mount, IPC, cgroup, nsfs; user via uid_map/gid_map), cgroups v2 with PID controller and *partial, mostly dummy* CPU controller ("dummy cpu.weight/cpu.max limit files" PR #3175). **No SELinux/AppArmor, no seccomp (0 hits for `seccomp` in `kernel/core/src/syscall`), no audit, no lockdown, no KASLR/stack-protector/KCFI equivalents** (`rg -i 'kaslr|stack_protection|kcfi|cfi_protection|__stack_chk|randomize' ostd/src kernel/core/src osdk/src` → only one hit, a user-ASLR `personality(ADDR_NO_RANDOMIZE)` warning; safe Rust removes most of the need but KASLR's mitigation value is simply absent), `modify_ldt`/`ioperm` absent by design. Unmodified sysfs for devices only (not the full Linux sysfs).

### 2.12 Tooling & developer experience
- **OSDK** (`cargo-osdk` 0.19.0, MPL-2.0, on crates.io; 6,439 host-Rust lines in `osdk/src` plus 2,932 in `osdk/deps/` and ~1.2K of its own tests) [CODE `osdk/src/`, DOC `book/src/osdk/`]: `cargo osdk new|build|run|test|debug|profile`. Mechanism: OSDK **generates a "base crate"** (`<name>-run-base`/`-test-base`) whose `Cargo.toml` depends on the user's kernel crate + OSTD, writes a per-arch **linker script** (`base_crate/{x86_64,riscv64,loongarch64,aarch64}.ld.template`), fixes the **target triple** per arch (`arch.rs`), builds, then bundles via GRUB (`bundle/grub.rs`, `vm_image.rs`) or as a Linux bzImage and launches **QEMU** (`commands/run.rs`, 337 lines) with schemes from `OSDK.toml` (default, microvm, iommu, tdx, riscv, sifive_u, loongarch, aarch64 — see root `OSDK.toml`).
  - **std-like APIs in kernel mode**: via OSTD itself (`ostd::prelude::*` gives `Vec`, `Arc`, `Box`, `Mutex`, `SpinLock`, `RwLock`, `WaitQueue`, `Rcu`; `alloc` is linked; `print`/`log` macros). It is a `no_std` world with `alloc`, **not** `std`: no `std::thread`, `std::net`, `std::fs`; OSTD's own task/DMA/MMIO APIs replace them.
  - **Test**: `#[ktest]` functions run inside a QEMU guest by linking the `osdk-test-kernel` crate (`osdk/deps/test-kernel/`, 806 lines: test collection `tree.rs`, filter by path `path.rs`), output parsed by `commands/test.rs`; `cargo osdk test <filter> --qemu-args="-m 3G"`.
  - **Profile**: `commands/profile.rs` (430 lines) — code coverage via `minicov` (`coverage` feature) and CPU flamegraphs via `inferno`.
  - **Debug**: `commands/debug.rs` launches QEMU with GDB stub; `daemon/supervisor.rs` (331 lines) supervises QEMU.
  - **Reusability for a different kernel** [INFERRED from code]: low-to-medium. OSDK hard-depends on `ostd` (the base crate links OSTD's runtime, entry point `#[ostd::main]`, the `ostd-test-kernel` harness) and on `linux-bzimage-builder`; target triples are hard-coded; boot methods are GRUB/bzImage/QEMU-centric. The *ideas* (generated base crate, per-kernel linker script, scheme file, in-QEMU unit tests, coverage+flamegraph for a kernel) are portable; the tool is effectively part of OSTD.
- **Component macro system** (`component`, `component-macro`, `controlled`, `cargo-component` — the last a fork of bytecodealliance's tool, 1,241 lines) for init ordering and a `cargo component` subcommand.
- **`sctrace`** (tools/sctrace, on crates.io): syscall-compatibility tracer.
- **Coding guidelines** (`book/src/to-contribute/coding-guidelines/`, ~30 pages, 81 guidelines/5 reviewer personas) and **`aster-code-review`**, an LLM review skill with a 58-problem/138-defect benchmark [CLAIM announcement 0.19.0].
- **Dev environment**: Docker image `asterinas/kernel-dev:0.19.0-20261012` (or `osdk-dev`), Nix flake with Cachix, devcontainer; pinned **`nightly-2026-11-16`** toolchain with 4 bare-metal targets [CODE `rust-toolchain.toml`]. `make kernel && make run_kernel`; `make nixos && make run_nixos`.
- Heavy use of nightly features (`#![feature(alloc_error_handler, btree_cursors, core_intrinsics, linkage, min_specialization, negative_impls, ptr_metadata, sync_unsafe_cell)]` in OSTD; ~15 more in `aster-core`) — a toolchain-pin maintenance cost and a barrier to distro packaging of the toolchain.

## 3. Performance evidence

### 3.1 What the project claims
- README: "performance that matches Linux—and in some scenarios, exceeds it" [DOC README.md].
- ATC 2025 abstract: "Supporting over 210 Linux system calls, ASTERINAS delivers performance on par with Linux" with "a minimized, memory-safety TCB of only about 14.0% of the codebase" [PAPER https://www.usenix.org/conference/atc25/presentation/peng-yuke — abstract read via WebFetch; the PDF could not be parsed with the allowed tools, so the paper's per-benchmark numbers are NOT extracted here].
- Cargo.toml comment: LTO profile "achieving a 2% reduction in latency for the getpid system call" [CODE Cargo.toml].

### 3.2 The project's own daily CI data (primary, machine-generated, reproducible)
Source: repository `asterinas/benchmark`, branch `gh-pages`, HEAD `0c4ce7baeb41f87c99d3c07024c120cb19fadc80` (2026-11-30T02:27:15Z), cloned 2026-11-30T14:43:44Z to `/var/tmp/os-research/repos/asterinas-benchmark`. Published at https://asterinas.github.io/benchmark/x86-64/ (the HTML is JS-rendered; the data is in `<suite>/data.js`, github-action-benchmark format, last 60 daily runs per benchmark).

**Methodology (read from code, [CODE] `test/initramfs/src/benchmark/bench_linux_and_aster.sh`, `common/prepare_host.sh`, `.github/workflows/benchmark_x86.yml`, `.github/actions/benchmark/action.yml`):**
- Runs daily at 17:00 UTC on a **self-hosted** GitHub runner (`runs-on: self-hosted`); the **CPU model is not stated anywhere in the repository** — a material gap.
- Both kernels run as **KVM guests on the same host** with the **same initramfs, same ext2 and NVMe disk images, same emulated devices**.
- Defaults: **SMP=1**, **MEM=8G**, Asterinas built `RELEASE_LTO=1` with `SCHEME=iommu`; only schbench `smp8` runs with 8 vCPUs. (`hackbench` SMP8/SMP16 are commented out: "FIXME: hackbench panics on multi-core settings now".)
- Linux baseline: **prebuilt Linux 6.16.0** (`asterinas/linux_binary_cache`), `-cpu Icelake-Server,-pcid,+x2apic`, cmdline **`mitigations=off hugepages=0 transparent_hugepage=never`**. So Linux is measured with THP off, no hugepages, PCID off — a conservative baseline.
- The ext2 image is created with `mke2fs -O ^ext_attr -O ^resize_inode -O ^dir_index` — "Disable unsupported ext2 features of Asterinas on Linux to ensure fairness".
- virtio-blk is instantiated with `event_idx=off, indirect_desc=off, num-queues=1, queue-size=64`; virtio-net with **all offloads off** (`csum=off, guest_tso4=off, host_tso4=off, guest_ufo=off …`). Neither kernel can use the features a modern Linux would use.
- **One run per benchmark per OS per day**; the script greps a single number out of one invocation (no repetition, no median, no variance reported).
- Nobody outside the project is known to have reproduced these numbers (see §7).

**Latest record (2026-11-29/30), Asterinas vs Linux, x86-64, 1 vCPU unless noted.** Extraction command (run outside the clone; `show()` function in my transcript = awk state machine over `data.js` printing the last 10 records):

| Benchmark | Linux | Asterinas | Asterinas/Linux | Stable over 10 days? |
|---|---|---|---|---|
| Boot latency, minimal initramfs (s) | 0.82 | 0.27 | **0.33× (faster)** | yes (0.27–0.28) |
| Boot latency, 100 MB initramfs (s) | 0.82 | 0.32 | 0.39× | n/a |
| Boot latency, 500 MB initramfs (s) | 1.02 | 0.47 | 0.46× | n/a |
| lat_syscall null (getppid) (µs) | 0.0870 | 0.1388 | **1.60× slower** | yes (0.1383–0.1392) |
| lat_syscall read (µs) | 0.1182 | 0.1631 | 1.38× slower | yes (0.163–0.178) |
| lat_syscall write (µs) | 0.0943 | 0.1645 | 1.74× slower | n/a |
| lat_syscall open (µs) | 0.4851 | 0.8047 | 1.66× slower | n/a |
| lat_syscall stat (µs) | 0.2871 | 0.4919 | 1.71× slower | n/a |
| lat_fcntl (µs) | 1.1214 | 0.6390 | 0.57× faster | n/a |
| lat_ctx 2 (µs) | 0.99 | 1.18 | 1.19× slower | n/a |
| lat_proc fork (µs) | 139.1 | 130.1 | 0.94× | n/a |
| lat_proc exec (µs) | 889.8 | 781.1 | 0.88× | n/a |
| lat_pagefault (µs) | 0.1274 | 0.0982 | 0.77× faster | n/a |
| lat_pipe (µs) | 2.0627 | 2.7771 | 1.35× slower | n/a |
| bw_pipe (MB/s) | 10213 | 11251 | 1.10× faster | n/a |
| lat_unix (µs) | 2.7377 | 3.2755 | 1.20× slower | n/a |
| lat_connect, loopback TCP (µs) | 2715.6 | 139.2 | 0.05× faster | n/a |
| lat_tcp, loopback (µs) | 4.2895 | 3.5922 | 0.84× | n/a |
| hackbench -g 8 -l 1000 -p -T, SMP1 (s) | 1.035 | 1.636 | 1.58× slower | n/a |
| **schbench -F 256, SMP8, p99 request latency (µs)** | 4712 | **141056** | **30× slower** | **yes: 98 ms–185 ms vs 2.8–4.7 ms every day 11-21..11-30** |
| schbench SMP8 p99 wakeup latency (µs) | 29 | 40 | 1.38× slower | yes |
| sysbench threads latency (ms) | 17.98 | 4.57 | 0.25× faster | n/a |
| sysbench cpu latency (ms) | 3.82 | 3.83 | 1.00× | n/a |
| fio ext2 seq read, O_DIRECT 1M (MB/s) | 3124 | 2128 | 1.47× slower | n/a |
| fio ext2 seq write, O_DIRECT (MB/s) | 1335 | 1517 | 0.88× | n/a |
| fio ext2 seq write, cached (MB/s) | 2768 | 7048 | 0.39× "faster" — [INFERRED] reflects missing write-back pressure/journal, not storage speed | n/a |
| fio NVMe seq read O_DIRECT (MB/s) | 5761 | 2455 | 2.35× slower | n/a |
| fio NVMe seq write O_DIRECT (MB/s) | 2278 | 1595 | 1.43× slower | n/a |
| fio virtio-fs seq read O_DIRECT (MB/s) | 6542 | 2873 | 2.28× slower | n/a |
| lmdd ext2 copy files (MB/s) | 1320 | 106.7 | **12× slower** | **yes (107–166 MB/s)** |
| lat_fs ext2 create/delete 0k files (ops/s) | 53 | 801 | 0.07× ("faster" — [INFERRED] metadata not synced like ext2 on Linux) | n/a |
| lat_fs ramfs create/delete 10k files (ops/s) | 1514 | 1143 | 1.32× slower | n/a |
| iperf3 TCP via virtio-net (Mbit/s) | 9484 | 6529 | 1.45× slower | n/a |
| iperf3 UDP RX / TX via virtio-net (Mbit/s) | 5763 / 6390 | 3475 / 1699 | 1.66× / 3.76× slower | n/a |
| nginx ab -c 1 4 KB file (req/s) | 8014 | 6154 | 1.30× slower | n/a |
| **nginx ab -c 20 localhost index.html (KB/s)** | 43343 | **5468** | **8× slower** | **yes: 0.9–7.2 MB/s vs 33–50 MB/s** |
| redis-benchmark ping_inline (req/s) | 128866 | 127877 | 1.00× | n/a |
| redis get (req/s) | 134228 | 90992 | 1.48× slower | n/a |
| redis set (req/s) | 134953 | 131406 | 1.03× | n/a |
| memaslap -T 8 -c 32 (ops/s) | 4371167 | 4124808 | 1.06× slower | n/a |
| sqlite-speedtest total, ext2 (s) | 67.6 | **108.7** | **1.61× slower** (vacuum 13.7 s vs 2.7 s = 5×) | n/a |
| sqlite-speedtest total, ramfs (s) | 60.99 | 68.06 | 1.12× slower | n/a |

[INFERRED] Reading: the microkernel-style claim "monolithic performance" holds for **memory management and process creation** (page faults, mmap, fork/exec, boot are faster than this Linux baseline), but the **fast syscall path is 20–75% slower**, the **ext2 storage path is 1.5–12× slower**, **networking throughput is 1.5–4× slower**, and **8-CPU scheduling has a pathological tail** (schbench p99 request latency 30× Linux, every day). A desktop compositor is dominated by exactly the syscall + GPU-buffer + scheduling paths that are weakest here. The schbench SMP8 result is the single most decision-relevant performance number in this study: it says the O(1)-style fair scheduler + wakeup paths do not scale to 8 cores under load. The project publishes this data openly (credit for transparency) but the README headline does not reflect it.

Stale series in the same data set: the older `sqlite/ext2_*` and `sqlite/ramfs_*` entries stopped updating 2025-02-08 (52/50 records; ext2 total 69.9 s vs 64.9 s Linux) and were replaced by `sqlite/ext2_benchmarks_*` (now 108.7 s vs 67.6 s). These are different benchmark definitions measured 15 months apart on possibly different hardware, so **no trend or cause (e.g. the 0.18.0 ext2 rewrite, PR #3171) can be inferred** — the data window (60 daily records) does not reach back to before that rewrite. Whether the ext2 gap is new or was always there is unverified (§7).

**Intel TDX guests (both kernels as TDX TD guests on the self-hosted TDX host; data from `tdx/*/data.js`, same runner, latest 2026-11-30).** Under TDX Asterinas skips the IOMMU entirely (`if_tdx_enabled! {} else { iommu::init }`), so these are "no_iommu" variants for both:

| Benchmark (TDX) | Linux TD | Asterinas TD | Asterinas/Linux |
|---|---|---|---|
| Boot latency, minimal initramfs (s) | 5.09 | **0.46** | 0.09× (11× faster) |
| Boot latency, 500 MB initramfs (s) | 5.26 | 0.64 | 0.12× |
| fio ext2 seq read O_DIRECT (MB/s) | 947 | **2191** | 0.43× (2.3× faster) |
| fio ext2 seq write O_DIRECT (MB/s) | 1549 | 1588 | 1.03× |
| lat_syscall null (µs) | 0.0888 | 0.1406 | 1.58× slower |
| lat_syscall read (µs) | 0.1243 | 0.1649 | 1.33× slower |
| lat_pagefault (µs) | 0.1284 | 0.1078 | 0.84× |
| bw_tcp via virtio-net 64k (MB/s) | 415 | 309 | 1.34× slower |
| nginx ab -c 20 localhost (KB/s) | 27104 | 8263 | 3.3× slower |

[INFERRED] The TDX boot advantage is the project's strongest performance claim and is consistent with parallel memory acceptance (PR #3640); Linux's 5 s TD boot is dominated by its own memory-acceptance path. The TDX host's CPU model is likewise undocumented.

### 3.3 Claimed but not measured (or not measured in a way I could verify)
- "Monolithic-kernel performance" / "performance on par with Linux" — **true only in aggregate and only against a hobbled baseline** (1 vCPU, no THP, no PCID, no offloads, `dir_index` off). On the project's own daily data most syscall microbenchmarks are 20–75% slower and application-level I/O is 1.5–12× slower (§3.2). No independent reproduction exists that I could find.
- ATC 2025 per-benchmark numbers: the PDF was not readable with WebFetch ("Unsupported content type: application/pdf"); **not extracted**.
- "TCB of only about 14.0% of the codebase" (ATC 2025) vs my line-count estimate of ~19% for `ostd/src` today, excluding OSTD's unsafe dependencies (x86_64, acpi, tdx-guest, unwinding…), which the paper/book do not count.
- Desktop/GUI performance: **nothing**. No frame-rate, input-latency, compositor or graphics measurement exists; the GUI stack is software-rendered Xorg on a shadow framebuffer (§2.10).
- Multicore scalability beyond schbench SMP8/hackbench SMP1: **nothing** (hackbench SMP8/16 are disabled in CI because "hackbench panics on multi-core settings now" [CODE benchmark_x86.yml:94]).
- Memory footprint, boot on real hardware, power/energy, NVMe and real-NIC throughput on physical hardware, TDX attestation latency: **nothing** found.
- Compile time / developer-productivity claims for OSDK: **nothing quantitative** found.

## 4. Published evaluations

Listed in the project's book (`book/src/README.md` §Publications). What I verified about each is stated; the PDFs were not readable with the permitted tools (ACM DL returns 403 to WebFetch; USENIX PDFs are "application/pdf").

| # | Paper | Venue / year | Verified facts | Main findings (as far as verified) | Link |
|---|---|---|---|---|---|
| 1 | **Asterinas: A Linux ABI-Compatible, Rust-Based Framekernel OS with a Small and Sound TCB** — Yuke Peng (SUSTech), Hongliang Tian (Ant Group), Junyang Zhang (PKU + Zhongguancun Lab), Ruihan Li (PKU + Zhongguancun Lab), Chengjun Chen, Jianfeng Jiang (Ant Group), Jinyi Xian (SUSTech), Xiaolin Wang, Chenren Xu, Diyu Zhou, Yingwei Luo (PKU + Zhongguancun Lab), Shoumeng Yan (Ant Group), Yinqian Zhang (SUSTech) | **USENIX ATC 2025**, pp. 307–323, Boston | [PAPER] Title, authors, abstract read on the USENIX page (WebFetch). No award listed. | Proposes the framekernel architecture "to achieve intra-kernel privilege separation" with TCB minimality and soundness; presents OSTD; Asterinas "implemented entirely in safe Rust"; >210 syscalls; "performance on par with Linux"; memory-safety TCB "only about 14.0% of the codebase". Per-benchmark numbers **not extracted**. Negative findings: unknown (PDF not read). | https://www.usenix.org/conference/atc25/presentation/peng-yuke ; arXiv 2506.03876 (per search result) |
| 2 | **CortenMM: Efficient Memory Management with Strong Correctness Guarantees** — Junyang Zhang (PKU + Zhongguancun Lab), Xiangcan Xu, Yonghao Zou (PKU), Zhe Tang, Xinyi Wan (Ant Group), Kang Hu, Siyuan Wang, Wenbo Xu, Di Wang, Hao Chen (CertiK), Lin Huang, Shoumeng Yan (Ant Group), Yuval Tamir (UCLA), Yingwei Luo, Xiaolin Wang, Huashan Yu, Zhenlin Wang (Michigan Tech), Hongliang Tian (Ant Group), Diyu Zhou (PKU) | **SOSP 2025** (Seoul, Oct 13–16, 2025), **Best Paper Award** — verified on the official schedule page (`sigops.org/s/conferences/sosp/2025/schedule.html`, one of three best papers with Atmosphere and μTPS) and by a lab announcement | [PAPER] Venue + award verified; author list from the SIGOPS accepted page. Abstract only via search summary: "a memory management system with a clean-slate design to achieve both high performance and synchronization correctness." DOI 10.1145/3731569.3764836 (403 to WebFetch). | It is the design behind `osdk-frame-allocator` (buddy + per-CPU caches/pools) and OSTD's frame metadata ("strong correctness guarantees" = the injectable-allocator validation of §2.4). No numbers extracted. It is **not** the Asterinas kernel paper per se — no paper titled "framekernel" at SOSP. | https://sigops.org/s/conferences/sosp/2025/accepted.html ; https://telos.top/cortenmm-wins-sosp-2025-best-paper |
| 3 | **Converos: Practical Model Checking for Verifying Rust OS Kernel Concurrency** — Tang et al. | USENIX ATC 2025 | [PAPER] Listed by the book and at https://www.usenix.org/conference/atc25/presentation/tang (not fetched). | Model-checks concurrency of a Rust OS kernel (Asterinas). Findings not verified. | (same URL) |
| 4 | **MlsDisk: Trusted Block Storage for TEEs Based on Layered Secure Logging** — Erci Xu (SJTU), Xinyi Yu, Lujia Yin, Xinyuan Luo (Xiamen U.), Shaowei Song, Qingsong Chen, Shoumeng Yan (Ant Group), Jiwu Shu (Tsinghua), Hongliang Tian (Ant Group), Yiming Zhang (SJTU/Xiamen U.) | **FAST 2026**, pp. 443–459 | [PAPER] Title/authors/abstract read on the USENIX page. | Secure virtual disk with out-of-place logging in four layers; "beats SGX-PFS by 7.3×–21.1× on microbenchmarks and 1.4×–3.6× on trace-driven workloads". Shipped as `aster-mlsdisk` (13,656 lines). Hardware/method not extracted. Independent reproduction: none known. | https://www.usenix.org/conference/fast26/presentation/xu |
| 5 | **RusyFuzz: Unhandled Exception Guided Fuzzing for Rust OS Kernel** — Yuwei Liu (Ant Group), Yanhao Wang, Minghua Wang (Ant Group), Lin Huang (Ant Group), Purui Su (ISCAS), Tao Wei (Ant Group) | **ICSE 2026** (Rio de Janeiro, Apr 12–18, 2026; talk Apr 16) | [PAPER] Title/authors/abstract read on the conf.researchr.org page. | Targets panic paths via compiler-inserted MIR assertions, backward slicing to syscall args, constraint solving; evaluated on **Asterinas, Redox OS and RuxOS**; "70 previously unknown, developer-confirmed vulnerabilities", >2× bugs vs Trinity, +14.4% line coverage. Implies that logic bugs reaching panics are plentiful in all three Rust kernels. | https://conf.researchr.org/details/icse-2026/icse-2026-research-track/96/ |
| 6 | **Asterinas: A Rust-Based Framekernel to Reimagine Linux in the 2020s** | USENIX **;login:** 2025 (magazine, not peer-reviewed research) | [DOC] Listed by the book; not fetched. | Position article. | https://www.usenix.org/publications/loginonline/asterinas-rust-based-framekernel-reimagine-linux-2020s |

Other public material (not papers): "Asterinas: A Safe Rust-based OS Kernel for TEE" talk at **OC3 2024** (Ant Group & Intel) [CLAIM — https://www.youtube.com/watch?v=3AQ5lpXujVo, cited in `book/src/kernel/intel-tdx.md`]; Phoronix and LWN coverage of 0.18 [CLAIM — https://www.phoronix.com/news/Asterinas-0.18, https://lwn.net/Articles/1022920].

**No peer-reviewed paper specifically on hardware-enforced intra-kernel privilege separation (MPK/page tables/rings) by this group was found** — consistent with the code: the separation is linguistic. No theses or independent academic evaluations of Asterinas were found in searches (not exhaustive).

## 5. Reusability inventory (critical)

Licence is MPL-2.0 for everything below unless stated (workspace default `license = "MPL-2.0"`; no per-crate override found — `rg '^license' -g Cargo.toml` shows only 4 explicit MPL-2.0 fields). MPL-2.0 is file-level weak copyleft: modified files must stay MPL, larger works may be proprietary — compatible with other licences for *other* files, including GPL and proprietary kernels; it is **not** compatible with keeping modifications of these files closed. LOC = `.rs` lines via `find <dir> -type f -name '*.rs' -print0 | xargs -0 cat | wc -l`. Dependencies read from each `Cargo.toml` `[dependencies]`.

| Component | Path | LOC | Licence | External dependencies | Coupling to this OS (what it assumes) | Portability to another kernel | Integration effort |
|---|---|---|---|---|---|---|---|
| **OSTD** (TCB framework: frames, page tables, VmSpace, tasks/scheduler injection, sync, IRQ, DMA, IOMMU, user mode, boot, TDX, VMX) | `ostd/src` | 49,934 | MPL-2.0 | `x86_64`, `x86`, `acpi`, `multiboot2`, `tdx-guest`, `riscv`, `sbi-rt`, `loongArch64`, `unwinding`, `intrusive-collections`, `volatile`, `spin`, `bitflags`, `zerocopy`, `gimli`, `minicov` | *Is* the OS's base layer; everything else assumes its API. Nightly Rust; no FP/SIMD in kernel code; 4 fixed bare-metal targets | **high** as a *base* for a new Rust kernel (that is its purpose; published on crates.io); **low** as an add-on to an existing non-Rust kernel | **XL** to adopt (you adopt its task, memory and sync model wholesale); S to *use* as a library |
| OSTD support crates: `ostd-pod` (+macros), `padding-struct`, `align_ext`, `id-alloc`, `int-to-c-enum` (+derive), `ostd-macros`, `ostd-test` | `ostd/libs/*` | 5,217 total | MPL-2.0 | `zerocopy`, `bitvec`, `syn/quote` | `ostd-pod` (POD derive) is tied to OSTD's cursor I/O model; `align_ext`, `id-alloc`, `int-to-c-enum`, `padding-struct` are generic | high (generic ones) / medium (ostd-pod) | S |
| `linux-bzimage` builder/setup/boot-params (package a kernel ELF as a Linux bzImage; EFI handover stub) | `ostd/libs/linux-bzimage/*` | 2,329 | MPL-2.0 | `xmas-elf`, `miniz_oxide`, `crc32fast`, `serde` | Only assumes "a kernel ELF + target arch" | **high** | S–M — lets a new kernel boot from GRUB / QEMU `-kernel` / OVMF / Firecracker unmodified |
| **OSDK** (`cargo-osdk`) | `osdk/src` | 6,439 | MPL-2.0 | `clap`, `serde`, `toml`, `inferno`, `rustix`, `linux-bzimage-builder`, host `rustc`/QEMU/GRUB | Hard-wired to OSTD (generated base crate links OSTD + `#[ostd::main]`), fixed target triples, QEMU/GRUB | low as-is (OSTD-bound); the design is portable | L to retarget to a different base crate; the ideas are S |
| `osdk-frame-allocator` (CortenMM buddy allocator, per-CPU caches/pools) | `osdk/deps/frame-allocator` | ~1,400 | MPL-2.0 | `ostd` (frame-metadata protocol), `paste` | Assumes OSTD `Frame`/metadata refcount protocol | medium (algorithm portable; API is OSTD's) | M |
| `osdk-heap-allocator` (slab + per-CPU caches) | `osdk/deps/heap-allocator` | ~760 | MPL-2.0 | `ostd` | Same | medium | M |
| `osdk-test-kernel` (in-QEMU `#[ktest]` harness) | `osdk/deps/test-kernel` | 806 | MPL-2.0 | `ostd` | OSTD | low | M |
| **Component init system** (`#[init_component]`, stages, priorities via `inventory`) | `kernel/libs/comp-sys/{component,component-macro}` | 353 + 349 | MPL-2.0 | `inventory`, `log`, `syn/quote/toml` (host-native crate, **no OSTD dependency**) | None (plain Rust) | **high** | S |
| `cargo-component` (cargo subcommand managing `Components.toml`) | `kernel/libs/comp-sys/cargo-component` | 1,241 | **Apache-2.0 OR MIT** (fork of bytecodealliance; (C) 2023-2024 Ant Group) | cargo, `toml` | Workspace layout convention | high | S |
| Device model (bus/driver/class/registry/uevent, typed) | `kernel/core/comps/device` | 5,597 | MPL-2.0 | `aster-systree`, `aster-util`, `device-id`, `ostd` | Linux-like bus/class model + OSTD sync; no `aster-core` dep | medium | M |
| Sysfs-like tree (`aster-systree`) | `kernel/core/comps/systree` | 2,029 | MPL-2.0 | `ostd`, `inherit-methods-macro` | OSTD | medium | M |
| PCI bus driver (config space, capabilities, MSI-X, ECAM) | `kernel/core/comps/pci` | 2,262 | MPL-2.0 | `aster-device`, `ostd` | OSTD MMIO/DMA | medium | M |
| **Virtio** (PCI+MMIO transport; blk, net, console, rng, **virtiofs**, input, vsock) | `kernel/core/comps/virtio` | 8,564 | MPL-2.0 | `aster-block`, `aster-bigtcp`, `aster-device`, `aster-fuse`, `aster-input`, `aster-network`, `aster-pci`, `aster-softirq`, `dma-pool`, `ostd-pod` … | Heavily tied to Asterinas' block/net/input/FUSE components and softirq | low–medium (needs those interfaces) | L |
| NVMe driver | `kernel/core/comps/nvme` | 2,793 | MPL-2.0 | `aster-block`, `aster-device`, `aster-pci`, `ostd` | Block layer + PCI of Asterinas | medium (protocol code `nvme_spec/regs/cmd/queue/prp` is generic) | M |
| Block layer (BIO, request queue, partitions) | `kernel/core/comps/block` | 2,031 | MPL-2.0 | `aster-softirq`, `dma-pool`, `intrusive-collections`, `ostd` | Softirq component + OSTD | medium | M |
| Softirq lines (+ `ksoftirqd` protocol) | `kernel/core/comps/softirq` | 823 | MPL-2.0 | `intrusive-collections`, `ostd` | OSTD IRQ model | medium | S–M |
| Network glue (device table, RX/TX softirq) | `kernel/core/comps/network` | 167 | MPL-2.0 | `aster-bigtcp`, `aster-softirq` | Global-lock design; not worth copying | high | S |
| **`aster-bigtcp`** (Ethernet/IP/ARP/ICMP dispatch around smoltcp TCP/UDP) | `kernel/libs/aster-bigtcp` | 6,479 | MPL-2.0 | **smoltcp (asterinas fork, tag `r_2026-08-11_1b7629c`)**, `jhash`, `dma-pool`, `ostd-pod`, `takeable` | Depends on a forked smoltcp and OSTD DMA/softirq | medium (the fork dependency is the issue) | M–L |
| `aster-fuse` (FUSE protocol library) | `kernel/libs/aster-fuse` | 3,273 | MPL-2.0 | `int-to-c-enum`, `ostd-pod` | Low: POD types only | **high** | S–M |
| `aster-rights` (+proc) type-level rights | `kernel/libs/aster-rights*` | 95 + 322 | MPL-2.0 | `typeflags` | None | high | S |
| `aster-drm` (DRM core, GEM dumb/shmem, KMS objects, 28 ioctls) | `kernel/comps/drm` | 5,791 | MPL-2.0 | **`aster-core`** (device registry, LSM hooks, credentials), `ostd` | Tied to the Linux-ABI kernel's device/char/LSM APIs | low–medium (KMS/GEM object model is generic; ioctl/char layer is Asterinas') | L |
| `aster-simpledrm` | `kernel/comps/simpledrm` | 278 | MPL-2.0 | `aster-drm`, `aster-framebuffer`, `aster-core` | As above | low | S once DRM is ported |
| `aster-framebuffer` (framebuffer + ANSI console + 8×8 font) | `kernel/core/comps/framebuffer` | 1,632 | MPL-2.0 | `font8x8`, `ostd` | OSTD only | high | S |
| Input core (evdev event codes, devices, handlers) | `kernel/core/comps/input` | 1,257 | MPL-2.0 | `ostd-pod` | OSTD only | high | S |
| i8042 keyboard/mouse (x86) | `kernel/comps/i8042` | 1,543 | MPL-2.0 | workspace deps | OSTD I/O ports | high | S |
| UART console (16550A, SiFive, per-arch) | `kernel/comps/uart` | 525 | MPL-2.0 | `aster-console`, `ostd` | OSTD | high | S |
| `aster-mlsdisk` (research LSM secure disk; FAST 2026) | `kernel/core/comps/mlsdisk` | 13,656 | MPL-2.0 | `aes-gcm`, `ctr`, `lru`, `postcard`, `serde`, `bittle` | Block layer; otherwise self-contained | medium | M–L (research code; the value is the layered-security design) |
| Generic utilities: `xarray`, `jhash`, `ring-buffer`, `keyable-arc`, `typeflags`(+util), `sparse-id-alloc`, `short-vis-path`, `atomic-integer-wrapper`, `cpio-decoder`, `io-util`, `dma-pool`, `fdt-util`, `device-id`, `aster-util` | `kernel/libs/*` | 20,650 total incl. bigtcp/fuse/rights/comp-sys | MPL-2.0 | mostly `ostd` for sync/alloc; `jhash`, `keyable-arc`, `fdt-util` have none | Low | **high** for `jhash`, `keyable-arc`, `xarray` (Linux XArray port), `typeflags`, `cpio-decoder`, `int-to-c-enum`, `fdt-util`; medium for the rest | S each |
| **Linux-ABI kernel proper** (`aster-core`: syscalls, VFS + 13 file systems, process/thread/signal, VM, sockets, TTY/PTY, LSM, namespaces, cgroups) | `kernel/core/src` | 181,224 | MPL-2.0 | OSTD | Everything | low unless the target is also OSTD-based | XL |
| `sctrace` syscall-compatibility tracer | `tools/sctrace` | 2,677 | MPL-2.0 | `clap`, `regex`, `nom`, `nix` (host `std`) | ptrace-based; Linux ABI only | high for any Linux-ABI kernel | S |
| NixOS test framework (Rust, drives a VM shell) | `test/nixos/{common,tests}` | 3,941 | MPL-2.0 | host `std`, Nix | Asterinas NixOS image | medium | M |
| Benchmark suite (lmbench/fio/iperf3/nginx/redis/memcached/sqlite/hackbench/schbench/sysbench/boot vs Linux) | `test/initramfs/src/benchmark` | ~9K lines of shell + yaml | MPL-2.0 | Nix, QEMU, yq/jq | Linux-vs-Asterinas A/B harness | **high** for any Linux-ABI kernel | M |
| Conformance harness (LTP, gVisor, kselftest, xfstests, pjdfstest with blocklists) | `test/initramfs/src/conformance` | nix + shell | MPL-2.0 | Nix | Boots a kernel with an initramfs | high | M |

**Reusability verdict for a new Rust OS with its own architecture (the synthesis target).** The Asterinas *kernel* (`aster-core`) is not reusable — it **is** the Linux ABI. What is reusable, in rough order of value: (1) the **conformance + benchmark harnesses and blocklists** (a ready-made Linux-ABI acceptance suite with an honest ledger of what fails); (2) the **bzImage/EFI boot packaging**; (3) the **small generic crates**; (4) the **FUSE library, input core, framebuffer console, NVMe/PCI protocol code, DRM/KMS object model** — each needs an OSTD-shaped DMA/MMIO/IRQ/alloc layer; (5) **OSTD itself** only if the new OS is willing to be an OSTD client (scheduler and allocators remain injectable, but the task/memory/sync model is OSTD's). OSDK is not reusable without forking.

**Ideas worth copying even if the code is not reused**
1. **Typed vs untyped physical memory** as the cornerstone of a safe kernel: untyped frames are only ever touched through cursor types that never materialise references; user pages and DMA buffers are untyped by construction. This single rule makes "a device wrote under a Rust reference" unrepresentable.
2. **Sensitivity classification** of CPU/memory/device resources — a checklist for what belongs in the TCB.
3. **Policy injection with mechanism-side validation** (scheduler/frame/slab are safe traits; the mechanism CAS-validates every decision) — TCB minimality without trusting policy.
4. **`!Send` guard types for preemption/IRQ state and lock guards**, and "sleeping in atomic mode panics" — turning a class of deadlocks and races into deterministic failures.
5. **I/O memory/port allocators with sensitive ranges removed at boot** + a linker section for sensitive ports, so a driver cannot name a privileged register through a safe API.
6. **The `.scml` syscall-flag coverage DSL** and its CI validation — a machine-checked compatibility ledger.
7. **Publishing daily A/B benchmark data against Linux openly**, including results that look bad.
8. **In-QEMU `#[ktest]` unit tests with code coverage and flamegraphs** for kernel code.
9. **In-guest conformance suites with per-file-system blocklists** (xfstests, pjdfstest, LTP, gVisor, kselftest) on every PR.
10. **`UserContext` sanitisation on every user entry** (force IF/ID, strip IOPL) as an invariant rather than a boot-time setting.
11. **RCU-drop for unmapped frames** (free only after TLB-flush IPIs are acknowledged) and the **`switched_to_cpu` CAS** against a buggy scheduler.
12. **Three-stage component initialisation** (bootstrap / kthread / process) as a declarative boot ordering.
13. **Per-thread "oops" accounting** (`MAX_OOPS_COUNT`, `panic_on_oops`) modelled on Linux — and the lesson to actually enable it.

## 6. Critical assessment

### 6.1 Strengths
1. **The soundness argument is unusually explicit and, on the points I could check in code, implemented as described.** Typed/untyped frames, `deny(unsafe_code)` everywhere outside OSTD (0 real `unsafe` occurrences under `kernel/`), I/O allocators with sensitive ranges removed, lock guards that are `!Send`, frame-metadata CAS. No other general-purpose Rust kernel I know of documents its TCB boundary at this granularity [INFERRED from the project's own comparison, not from a survey of Redox].
2. **Engineering discipline**: 29 CI workflows; five third-party conformance suites with published blocklists; a machine-checked syscall-flag ledger; per-PR regression on 4 boot protocols and SMP4; coding guidelines; an RFC process; LLM-assisted review with its own benchmark.
3. **Transparency**: daily Linux-vs-Asterinas benchmark data published in the open, including results that undercut the headline claim.
4. **Real-world compatibility is genuinely broad for a 4.5-year-old kernel**: unmodified glibc/NixOS userspace, systemd, Xfce, Xorg, Firefox, Podman, QEMU (nested), OpenJDK, Go, Python, Rust toolchain; self-hosting achieved; 245 syscalls with flag-level coverage audit.
5. **Fast boot and memory-management latency** (boot 0.27 s vs 0.82 s; TDX boot 0.46 s vs 5.09 s; page-fault and fork/exec faster than the Linux baseline) — the areas where a small kernel with simpler paths should win, and does.
6. **Vendor-neutral entry**: MPL-2.0, no CLA, published crates (`ostd`, `cargo-osdk`, `sctrace`), academic adoption (SOSP best paper, ATC, FAST, ICSE).

### 6.2 Weaknesses
1. **The headline performance claim does not survive contact with the project's own data** (§3): null/read/write/open/stat syscalls 1.4–1.7× slower; pipe/unix 1.2–1.35×; nginx 1.3–8× slower; iperf3 1.5–3.8× slower; ext2 file copy 12× slower; SQLite-on-ext2 1.6× slower; **schbench 8-CPU p99 30× worse, every day**. And the baseline itself is weakened (1 vCPU, THP off, PCID off, offloads off, `dir_index` off).
2. **No hardware isolation between kernel components; panic = system halt by default** (`PANIC_ON_OOPS = true`). Drivers are memory-safe but a single logic bug stops the machine. RusyFuzz's 70 confirmed panic bugs show this is not theoretical.
3. **Driver coverage is virtio + NVMe only.** No physical NIC, no GPU, no USB, no SATA/AHCI, no SD, no Wi-Fi, no audio, no Bluetooth, no HID beyond i8042/virtio-input. By design ("enter the cloud market first") and with an explicit refusal to ever load Linux modules, there is no path to the device coverage a desktop needs other than writing every driver in Rust.
4. **Storage**: no journaling file system, 4 KiB-only mappings, no swap/reclaim, ext2 metadata/create path 12× slower than Linux. A desktop OS cannot ship on this.
5. **Graphics**: DRM/KMS with a single simpledrm driver; Xorg with `AccelMethod "none"`, `ShadowFB`, no page flips, fixed 1280x800; no Wayland, no GPU driver, no Vulkan/EGL/GLES; **one** automated GUI test in the whole test matrix; "GUI and display validation are out of scope for the current headless NixOS test runner".
6. **Security-feature gaps** relative to any modern distro: no seccomp, no LSM beyond a capability module, no audit, no KASLR, no IOMMU under TDX or when init fails, no userfaultfd/bpf/io_uring/rseq/membarrier, SysV shm/msg and POSIX MQ absent, `personality(ADDR_NO_RANDOMIZE)` "accepted, but still does not disable ASLR".
7. **Scalability evidence is thin and negative where it exists**: global network-device lock iterating all devices; per-CPU CFS run queues with a 30× schbench tail at 8 CPUs; hackbench SMP8/16 disabled in CI due to a panic; all headline benchmarks on 1 vCPU.
8. **Documentation drift**: the book says OSTD is ~10K lines (it is ~50K); `the-approach/*`, `community.md`, `code-organization.md` are empty stubs or single headings; roadmap.md still says "By 2024, we aim to achieve production-ready status" and "Currently, it only supports x86-64 VMs" (both outdated).
9. **Nightly-only toolchain** (`nightly-2026-11-16`, ~22 `#![feature]`s) — fine for a project, a liability for a product.

### 6.3 Engineering risks
- **Rust semantics as the security boundary**: soundness of OSTD is argued informally; each of the fixed bugs (#2441 `UniqueFrame::repurpose` unsound, #3785 IOPL leak, #3256 uninitialised-memory leak to user space) was found by review/fuzzing, not proof. The TCB's external unsafe crates (`x86_64`, `acpi`, `tdx-guest`, `unwinding`) are outside the documented trust model.
- **IOMMU is best-effort**: failure to initialise is a warning; TDX disables it.
- **Single-culture design centre**: every architectural choice optimises for confidential *VM guests* (virtio, TDX, Kata/CoCo). Desktop needs (GPU, USB, audio, Wi-Fi, power management, suspend/resume, displays) have no design investment.
- **Performance regression risk without a gate**: benchmarks are daily, alert threshold 130% by default (`action.yml`), `fail-on-alert: false` — regressions are visible but do not block merges.
- **NixOS dependency**: the whole userland strategy depends on Nixpkgs and on carrying 13 downstream patches; any systemd/runc/Xorg update can break the distro (0.18.1 and 0.17.1/0.17.2 point releases exist).

### 6.4 Maturity by subsystem

| Subsystem | Rating | Justification |
|---|---|---|
| OSTD core (frames, page tables, tasks, sync, IRQ, user mode) | **usable** | 4 architectures in CI, soundness doc, ktest + conformance coverage; still ~50K lines of unsafe with informal argument |
| Boot (GRUB/QEMU/OVMF/PVH/Firecracker, bzImage, EFI) | **usable** | Six protocols tested per PR; ISO installer |
| Syscall ABI / process / signals / ptrace | **usable (VM workloads)** | 245 syscalls, flag ledger, LTP/gVisor/kselftest; gaps in seccomp/shm/msg/io_uring |
| Memory management (VM, page cache) | **prototype→usable** | Good latencies; no THP, no swap, no reclaim, 4 KiB only |
| Scheduler / SMP | **prototype** | CFS + RT classes; pathological schbench p99 at 8 CPUs; hackbench SMP8 panics |
| VFS + ext2/exfat/overlayfs/procfs/sysfs | **prototype→usable** | xfstests/pjdfstest pass; no journaling FS; slow ext2 metadata path |
| Block (virtio-blk, NVMe) | **usable (VM)** | Concurrent NVMe, partitions; direct I/O 1.4–2.4× slower than Linux |
| Networking (smoltcp+bigtcp over virtio-net) | **prototype** | Works for HTTP/DB benchmarks; 1.5–3.8× lower throughput; global lock; IPv6 initial; netlink partial; one NIC driver |
| Device model / sysfs / devtmpfs / uevent | **prototype** | Added in 0.19.0; typed; limited devices |
| Input (i8042, virtio-input, evdev) | **prototype** | Works for VM keyboard/mouse; no USB/HID |
| Graphics (DRM/KMS, simpledrm; Xorg + software GL) | **research demo / prototype** | 28 ioctls, one driver, no acceleration, no page flip, fixed mode, 1 test |
| Confidential computing (TDX guest, attestation via configfs) | **prototype→usable** | Nightly CI on real TDX host; SEV/CCA absent |
| Hypervisor foundation (VMX in OSTD) | **research demo** | 0.19.0: VMX lifecycle/VMCS/EPT/guest execution only; no KVM ABI |
| Security (caps, LSM framework, namespaces, cgroups) | **prototype** | Capability LSM only; cgroup CPU controller mostly dummy; no seccomp/audit |
| Power management / suspend / frequency | **research demo** | halt/restart only [INFERRED from absence] |
| Distribution (Asterinas NixOS) | **prototype** | "not ready for production"; `nixos-rebuild` unsupported; self-hosting works |
| Tooling (OSDK, ktest, sctrace, test frameworks) | **usable** | Published, documented, CI-validated |
| Desktop suitability overall | **research demo** | Software-rendered Xfce on a fixed-mode framebuffer; no GPU, no audio, no USB, no Wi-Fi |

### 6.5 What is missing for a full-featured desktop OS
GPU drivers and any acceleration API (Vulkan/OpenGL with hardware), atomic modesetting and page flips with vsync, multi-monitor and mode setting, a Wayland or Xorg-class display server *tested* for frames/latency, USB stack + HID + audio (no sound subsystem found), Wi-Fi, Bluetooth, power management (suspend/resume, frequency scaling, backlight), a journaling file system, swap and memory reclaim, huge pages, physical Ethernet, hardware random/entropy beyond virtio-rng and RDRAND, thermal management, batteries/ACPI thermal zones, a print/CUPS-class stack (needs USB/network + file system), colour management, input methods/accessibility (no `lx.a11y`-like layer), package management beyond Nix, multi-user login (getty/seatd/logind seat semantics — systemd runs but seat/seatd TakeControl paths unverified), GPU-buffer sharing (DMA-BUF, sync files), `mlock`, `seccomp` for browser sandboxes (Firefox runs — so its sandbox must be disabled or falling back; not verified), SysV shm (used by Chrome/Firefox/Electron-style apps and X11 shared memory segments: **`XShm` cannot work** without SysV shm — [INFERRED]; the xfdesktop/Xorg patches do not mention it), perf counters for profilers, `io_uring` for modern engines, eBPF for debugging.

### 6.6 Maintenance risk (velocity, bus factor, sponsor dependence)
- **Velocity: high and rising.** 4997 commits; 1646 in 2026 through Nov 30; 40 tags; latest release 2026-10-12 with 220 commits since; last push the day of this study. 0.19.0 alone had 55 contributors, 31 first-time [CLAIM announcement].
- **Bus factor: moderate.** Top author 19.9% (Ruihan Li, PKU), top-3 42.3%, top-4 49.5%; 167 author identities. Root CODEOWNER is a single person (`@tatetian`, the founder, 4.2% of commits) who also owns `VERSION`, `RELEASES`, `CODEOWNERS`, and the book. [CODE CODEOWNERS]
- **Institutional dependence: two, not one.** 40.6% of commits from `antgroup.com`, 33.4% from PKU addresses; ~74% together. The ATC paper's affiliations (Ant Group, PKU/Zhongguancun Lab, SUSTech) confirm an Ant–PKU-led collaboration rather than a single corporate project. Intel's contribution is 2.1% of commits (105; the `Hsy-Intel` author has 103) and no Intel address appears in `CODEOWNERS`. Funding sources are **not stated** anywhere I read; the README insists it is "an independent, community-led project".
- **External community**: 5141 stars, 435 forks, 261 open issues, ≈159 open pull requests; triagebot configured. Of 150 distinct author e-mails only 27 are `antgroup.com`/`pku.edu.cn`/`stu.pku.edu.cn`/`intel.com`; the other 123 are gmail (32), qq (24), outlook (10), `users.noreply.github.com` (8) and universities (`tlaic.ac.cn`, `ruc.edu.cn`, `hust.edu.cn`, `buaa.edu.cn`, `zgclab.edu.cn` …). [INFERRED] A broad outside contributor base in head-count, but those 123 addresses account for only ~24% of commits (4997 − 2031 − 1000 − 671 − 105 = 1190).
- **Governance documentation is weak**: RFC process exists (3 RFCs), but `community.md` and "Code of Conduct" links in the book's table of contents are empty; no steering committee, no trademark/ownership statement, no succession plan visible.
- **Relationship to RuxOS / RuxGo**: **no mention of either anywhere in this repository or its commit messages** (`git log --grep` → 0; `git grep -i ruxos` → 0). Web search shows RuxOS as a separate Rust unikernel under the `syswonder` organisation and lists Asterinas, Redox and RuxOS as three distinct kernels evaluated by RusyFuzz. No organisational link is documented in the sources I could reach, so the premise that Ruxgo/RuxOS is a "predecessor by the same group" is **not supported by the evidence gathered here** (§7).

### 6.7 Lessons from its mistakes (each cited to the release note / PR that documents it)
1. **Safe Rust does not stop logic bugs from halting the kernel.** "page cache bug that leaks uninitialized memory to userspace" (#3256), "Fix lots of bugs in System V semaphores" (#3199), "Fix a lot of bugs in procfs" (#2553), "Fix buggy behavior when loading corrupted ELF files" (#2777) — all in safe Rust. *Lesson:* pair a safe language with a fault-containment policy (per-thread oops enabled, driver restart) and a fuzzer from day one; RusyFuzz came in 2026.
2. **Hardware-state sanitisation must be an invariant, re-verified per release.** "Clear IOPL in RFLAGS before returning to user space" (#3785, 0.19.0) and "Use iret instead of sysret if the context is not clean" (#2271, 0.16.0) — user space could run privileged I/O-port instructions for three years of public releases. *Lesson:* audit the user-entry path against the ISA manual, and test it (kselftest did not catch it).
3. **Re-implementing a file system can regress against the baseline silently.** ext2 was rewritten in 0.18.0 (#3171) and overlayfs in 0.19.0 (#3795); today ext2 file copy is 12× slower than Linux and SQLite-on-ext2 1.6× slower. *Lesson:* gate storage rewrites on fio/xfstests *performance*, not only correctness.
4. **Benchmark scope can hide the weak spot.** All headline benchmarks run on 1 vCPU; "hackbench panics on multi-core settings now" is a FIXME in the workflow; the 8-CPU schbench tail (30×) is published but not acted on in the release notes. *Lesson:* make multicore latency a first-class gate.
5. **Documentation drift about the TCB.** "about 10K lines" in the book versus 49,934 measured; ATC's 14.0% TCB excludes OSTD's unsafe dependencies. *Lesson:* publish the TCB metric from CI (lines + dependency list) rather than by hand.
6. **Vendoring a baseline's limitations into "fairness".** Disabling `dir_index`/`ext_attr` on Linux's ext2 and all virtio offloads makes the comparison fair for *what Asterinas supports* but hides the cost of not supporting them. *Lesson:* report both "feature-matched" and "Linux-default" numbers.
7. **IOMMU best-effort.** `iommu::init` failure → warning only; skipped under TDX. *Lesson:* fail closed on hardware that has an IOMMU; document the no-IOMMU threat model per platform.
8. **No IOMMU + untrusted virtio under TDX** — the design explicitly lets the (untrusted) host feed inputs to safe drivers and relies on memory safety alone there ("excluding the safe device drivers … that may handle untrusted inputs from the host" [DOC intel-tdx.md]). *Lesson:* for confidential computing, driver code that parses host input deserves a smaller, parsed-with-audited-library boundary even if memory-safe.
9. **Point releases within days** (0.17.1/0.17.2, 0.18.1) suggest regressions shipped in minor releases; `fail-on-alert: false` on benchmarks. *Lesson:* turn the benchmark alert into a merge gate for the fast paths.

## 7. Open questions / not verified

1. **ATC 2025 per-benchmark numbers and the exact definition of the "14.0% TCB"** — PDF not readable with the permitted tools. The "performance on par with Linux" claim in the paper could not be compared with the 2026 CI data.
2. **CortenMM's content and numbers** — ACM DL returned HTTP 403; only venue, award and author list verified.
3. **Converos and the ;login: article** — not fetched; findings unknown.
4. **Benchmark host hardware** (self-hosted runner CPU model, host kernel, QEMU version) is not documented in the repository; TDX host likewise. The daily numbers are stable (≤2% day-to-day on microbenchmarks) but tied to one unnamed machine.
5. **Independent reproduction** of any Asterinas performance, compatibility or security claim: none found. All numbers are self-reported.
6. **Whether the ext2 performance gap (12× on file copy, 1.6× on SQLite) is a regression from the 0.18.0 rewrite or long-standing** — data window too short.
7. **Root cause of the schbench SMP8 p99 tail (100–185 ms)** — not investigated in code; [INFERRED] scheduler/load-balancing related.
8. **The RuxOS / RuxGo relationship** — nothing in this repository or its history; web search found RuxOS under a different GitHub organisation and no documented link. Whether members of the Asterinas team also maintain RuxOS/RuxGo was not established. (An `asterinas/ruxgo` repository may or may not exist — not checked.)
9. **Whether `aster-space` (MPK-based kernel-space isolation) was ever used out-of-tree** by Asterinas; it never existed in this repository's history.
10. **Funding/sponsorship**: no document names who pays the Ant Group and PKU developers; "community-led" is the only statement.
11. **Real hardware**: only two release-note items mention real hardware (i8042 stability #2646, `reboot -f` #2636); no list of machines, GPUs or NICs it has booted on. AMD support is one CPUID fix (#2273).
12. **Dynamic linking / glibc specifics**: NixOS 26.05 implies glibc; which glibc version, whether ld.so rela, IFUNC, TLS-descriptor or `rseq`/`elision` paths behave, was not examined. `XShm`/SysV-shm-dependent apps: not verified beyond the syscall table showing `shmget` absent.
13. **Firefox's sandbox state on Asterinas** (no `seccomp`, no `unshare`-based namespaces for content processes beyond what exists): the book shows Firefox launching; whether content sandboxing is disabled was not checked.
14. **ISO installer boot chain** (how the ISO is read without ISO9660 in the kernel — the installer likely boots an initramfs with the ISO as a raw device; not verified).
15. **FUSE**: `/dev/fuse` wiring in the kernel not verified (only the `aster-fuse` library and its use by virtiofs).
16. **Open-issue contents** were not sampled (only counts); no bug-lifecycle statistics.
17. **GitHub API budget** (4 calls) was fully used for: repo metadata, org metadata, issue/PR split; stars etc. are as of 2026-11-30T14:09Z.
18. **The brief's premises that the evidence contradicts**: (a) Linux drivers compiled in via bindgen/shims — false for Asterinas; (b) hardware-enforced intra-kernel isolation (page tables/rings/MPK) — none; isolation is the Rust type system plus IOMMU; (c) Ruxgo/RuxOS as predecessor by the same group — unsupported by the sources reached.
19. **Line counts** include comments, blank lines and `#[cfg(ktest)]` test modules; they are not SLOC and differ from the announcement's "~200,000 Rust lines" (which likely excludes tests/blanks).
20. **Nothing was built, booted or executed**; every behavioural statement is from reading source/docs or the project's published data.

## 8. Sources

### 8.1 Repositories (cloned, read-only)
- `asterinas/asterinas` — https://github.com/asterinas/asterinas → `/var/tmp/os-research/repos/asterinas`; `git clone --filter=blob:none` (full history, blobs on demand); cloned 2026-11-30T14:01:38Z–14:01:42Z UTC; default branch `main`; HEAD `8c3943b217c97c05123b1af301f660cfa380e557` (committed 2026-11-30T21:08:54+08:00); no submodules.
- `asterinas/benchmark` — https://github.com/asterinas/benchmark → `/var/tmp/os-research/repos/asterinas-benchmark`; `git clone --depth 1 --branch gh-pages --filter=blob:none`; cloned 2026-11-30T14:43:44Z–14:43:47Z UTC; HEAD `0c4ce7baeb41f87c99d3c07024c120cb19fadc80` (2026-11-30T02:27:15Z).

### 8.2 Commits cited
- `17e53f9bba84afb81916ae16303b4028fe227af0` 2022-05-17 Initial commit (README "kxos")
- `82da7b3e788e3e99a1b21b663d1d8ee83961b8e6` 2022-07-20 "Add chapter Privilege Separationn"
- `8f8649bf` 2023-03-14 "update README files" (first "framekernel" in README, pickaxe)
- `90e0bdea` 2024-01-26 "Update the root README"; `b202fb53` 2024-01-26 "Add Framekernel doc"
- `f86583db` 2024-07-18 "Make essential changes for publishing OSTD"
- Tags: `v0.19.0` → `c4b7ed575b7b32773475b194d2ad41fb6d03765b` (2026-10-12); `v0.18.0` → `253be4750d69810af7b7b020fe2fee40a8547e15` (2026-06-03); `v0.17.0` → `90f916793d7326f340976ab6b6ae3680122e0da1` (2025-12-14); `v0.16.0` → `4e78653b5bcab9dc0d9899a4c4089f512f76643e` (2025-08-05); `v0.5.0` → `d2eb9e16ffbb65b07f14614a7d5144011aab1467` (2024-06-21).

### 8.3 Files read in the clone (paths relative to the clone root)
Root: `README.md`, `RELEASES.md`, `VERSION`, `COPYRIGHT`, `.licenserc.yaml`, `Cargo.toml`, `OSDK.toml`, `Components.toml`, `CODEOWNERS`, `triagebot.toml`, `rust-toolchain.toml`.
Book (`book/src/`): `README.md`, `SUMMARY.md`, `kernel/the-framekernel-architecture.md`, `kernel/the-approach/{README,framekernel,components,capabilities}.md`, `kernel/README.md`, `kernel/roadmap.md`, `kernel/linux-compatibility/README.md`, `kernel/intel-tdx.md`, `ostd/README.md`, `ostd/a-100-line-kernel.md`, `ostd/soundness/{README,what-soundness-means,sensitivity-classification,safe-memory-management,safe-user-kernel-interactions,safe-kernel-peripheral-interactions,safe-kernel-logic,safe-policy-injection}.md`, `osdk/guide/{why,advanced-topics}.md`, `osdk/reference/commands/test.md`, `distro/README.md`, `distro/popular-applications/{README,desktop-environments-and-display/README,web-browsers/README}.md`, `to-contribute/community.md`.
OSTD: `ostd/Cargo.toml`, `ostd/src/lib.rs`, `ostd/src/arch/x86/mod.rs`, `ostd/src/task/scheduler/mod.rs` (doc), `ostd/src/arch/x86/trap/{trap.S,syscall.S}` (headers), `ostd/src/arch/{riscv,arm}/trap/trap.S` (headers), `ostd/src/mm/` (file listing), `ostd/src/task/`, `ostd/src/arch/` listings.
Kernel: `kernel/Cargo.toml`, `kernel/src/lib.rs`, `kernel/core/src/lib.rs`, `kernel/core/src/init.rs`, `kernel/core/src/thread/{oops.rs,task.rs,mod.rs}`, `kernel/core/src/driver/mod.rs`, `kernel/core/src/syscall/arch/x86.rs`, `kernel/core/src/sched/sched_class/{mod,fair,policy}.rs`, `kernel/core/src/vm/{page_cache/mod.rs,vmar/rmap.rs,vmar/vm_mapping.rs}`, `kernel/core/src/thread/oops.rs`, `kernel/comps/drm/src/lib.rs`, `kernel/comps/simpledrm/src/lib.rs`, `kernel/core/comps/network/src/lib.rs`, `kernel/libs/aster-bigtcp/{Cargo.toml,src/lib.rs}`, `kernel/libs/aster-rights/src/lib.rs`, `kernel/libs/comp-sys/component/README.md`, `kernel/core/src/fs/fs_impls/exfat/{mod.rs,inode.rs}`, `kernel/core/src/fs/fs_impls/overlayfs/real.rs`, `kernel/libs/aster-fuse` (listing).
OSDK: `osdk/Cargo.toml`, `osdk/src/base_crate/mod.rs`, `osdk/src/arch.rs`, `osdk/deps/frame-allocator/README.md`, file listings of `osdk/src`, `osdk/deps`.
Tests/CI: `test/README.md`, `test/initramfs/README.md`, `test/nixos/README.md`, `test/initramfs/src/benchmark/bench_linux_and_aster.sh`, `test/initramfs/src/benchmark/common/prepare_host.sh`, `test/initramfs/src/benchmark/{lmbench,boot}/summary.yaml`, `test/initramfs/src/conformance/{ltp/testcases/*,gvisor/blocklists/*,kselftest/blocklists}`, `.github/workflows/{test_x86,benchmark_x86}.yml`, `.github/actions/{test,benchmark}/action.yml`, `.github/` listing, `tools/qemu_args.sh` (grep).
Distro: `distro/` tree; patches `systemd/0001-Skip-mount-state-checking.patch`, `systemd/0003-Switch-MS_SLAVE-to-MS_PRIVATE.patch`, `podman/runc-Disable-eBPF-for-device-filtering.patch`, `podman/runc-Disable-creating-dev-mqueue.patch`, `desktop/patches/xorgServer/{0001-Skip-checking-graphics-under-sys.patch,10-modesetting.conf}`.

### 8.4 Web sources (all fetched 2026-11-30)
- https://api.github.com/repos/asterinas/asterinas (14:09:33Z) — stars, forks, open_issues_count, created_at, licence.
- https://api.github.com/orgs/asterinas (14:09:55Z) — organisation profile.
- https://api.github.com/search/issues?q=repo:asterinas/asterinas+is:issue+is:open (15:11:13Z) — 261 open issues.
- https://www.usenix.org/conference/atc25/presentation/peng-yuke — ATC 2025 Asterinas paper (abstract).
- https://www.usenix.org/system/files/atc25-peng-yuke.pdf — **not readable** (application/pdf).
- https://dl.acm.org/doi/10.1145/3731569.3764836 — **HTTP 403**.
- https://sigops.org/s/conferences/sosp/2025/accepted.html — SOSP 2025 accepted papers, CortenMM author list.
- https://sigops.org/s/conferences/sosp/2025/schedule.html — **"Best Paper Award" label before CortenMM** (also before Atmosphere and μTPS).
- https://telos.top/cortenmm-wins-sosp-2025-best-paper — lab announcement of the award.
- https://www.usenix.org/conference/fast26/presentation/xu — MlsDisk, FAST 2026.
- https://conf.researchr.org/details/icse-2026/icse-2026-research-track/96/RusyFuzz-Unhandled-Exception-Guided-Fuzzing-for-Rust-OS-Kernel — RusyFuzz, ICSE 2026.
- https://asterinas.github.io/2026/10/13/announcing-asterinas-0.19.0.html — 0.19.0 announcement.
- https://asterinas.github.io/benchmark/x86-64/ — dashboard shell only (JS-rendered; data read from the `benchmark` repo instead).
- Web search results (summaries, not fetched pages): RuxOS at https://github.com/syswonder/ruxos; arXiv 2506.03876; OC3 2024 talk https://www.youtube.com/watch?v=3AQ5lpXujVo; https://www.phoronix.com/news/Asterinas-0.18; https://lwn.net/Articles/1022920.
- Not fetched, listed for completeness: https://www.usenix.org/conference/atc25/presentation/tang (Converos); https://www.usenix.org/publications/loginonline/asterinas-rust-based-framekernel-reimagine-linux-2020s (;login:); https://asterinas.github.io/book/ (rendered book).

### 8.5 Commands used for measured numbers (all run from outside the clones; `R=/var/tmp/os-research/repos/asterinas`, `B=/var/tmp/os-research/repos/asterinas-benchmark`)
- Commits: `git -C $R rev-list --count HEAD`; since tag: `git -C $R rev-list --count v0.19.0..HEAD`.
- Authors: `git -C $R log --format='%an <%ae>' | sort -u | wc -l`; per-author: `… | sort | uniq -c | sort -rn`; per-domain: `git -C $R log --format='%ae' | awk -F@ '{print tolower($NF)}' | sort | uniq -c | sort -rn`.
- Per quarter: `git -C $R log --format='%cd' --date=format:'%Y %m' | awk '{q=int(($2-1)/3)+1; print $1"-Q"q}' | sort | uniq -c`.
- LOC: `find $R/<dir> -type f -name "*.rs" -print0 | xargs -0 cat | wc -l` (same for `.c`, `.h`, `.S`, `.sh`, `.md`, `.toml`, `.yaml`, `.yml`, `.nix`, `.scml`, `.patch`).
- unsafe: `rg -c '\bunsafe\b' <dir> | awk -F: '{s+=$NF} END {print s}'`; `rg -l 'deny\(unsafe_code\)' $R | wc -l`.
- Syscalls: `grep -c '=>' $R/kernel/core/src/syscall/arch/x86.rs`.
- Tests: `grep -v '^#' …/ltp/testcases/all.txt | grep -c -v '^[[:space:]]*$'`; `cat …/gvisor/blocklists/* | wc -l`; `rg -c '#\[nixos_test\]' test/nixos/tests`.
- Benchmark data: awk state machine over `$B/{x86-64,tdx}/*/data.js` keyed on `"date":`, `"value":`, `"unit":`, `"extra": "linux_result"|"aster_result"`, printing the last record per benchmark name (the full program is in the researcher's transcript; ~15 lines of awk, no interpreter).

---

## Addendum — corrections after independent verification (2026-11-30)

Verification report: [`verify/01-asterinas.md`](verify/01-asterinas.md). Fourteen claim groups
were re-checked against the clone and the project's pages by a second party: seven confirmed,
seven corrected, none refuted. **Every benchmark pair in §3 reproduces on the daily benchmark
site**, and the capability statements held — the driver set, the file systems, the syscall
count, no Wayland or GPU driver, software-rendered Xorg, one GUI test, the dead per-thread
oops path, 4 KiB-only mappings without swap, OSDK's coupling, all five papers. The corrections:

1. **§2.10 and §5, the DRM core dispatches 25 ioctls, not 28**
   (`kernel/comps/drm/src/ioctl/mod.rs`: 25 definitions, 25 arms). Atomic modesetting, page
   flip and PRIME are explicit TODOs; there is no vblank ioctl. A second verification reached
   the same count.
2. **§2.1, the `unsafe` lint is per crate, and not on every crate.** There is no workspace-level
   lint; 33 of 64 crate roots under `kernel/` carry `#![deny(unsafe_code)]`, and 14 non-test
   roots carry none — although they contain no `unsafe`. `kernel/` has four occurrences of the
   word, all in comments. The conclusion (no `unsafe` outside OSTD) stands; "every crate denies
   it" was overstated.
3. **§2.1, register sanitisation.** Only `RFLAGS` is sanitised, and the mask is applied before
   each entry into *user* space, not on every kernel entry; user space can also be given MMIO
   through `map_iomem`.
4. **§2.6 and §5, `bindgen`.** Standalone `bindgen` appears in no commit and no path; a search
   over the bare word returns seven hits, all `wasm-bindgen` or `wit-bindgen` in `Cargo.lock`
   files. The 257 `.c` files are 256 regression tests and one 31-line documentation sample. The
   conclusion — no Linux-driver reuse — stands.
5. **§3, the baseline.** Confirmed, and more precisely than stated: Linux is booted with
   `transparent_hugepage=never hugepages=0`, without PCID, with every virtio-net offload
   disabled and without `dir_index`, since commit `9e59db2f4` of 2024-08-26 ("Make benchmark CI
   more fair"). The ratios describe Asterinas against a handicapped Linux, not against Linux as
   deployed. The site's path is `/benchmark/x86-64/`.
6. **§1 and §6.6, counters.** 436 forks (not 435) and 262 open issues (not 261); 1,646 commits
   in 2026 by committer date (1,590 by author date); 167 author identities are name-and-e-mail
   pairs (143 distinct names); the top four reach 49.5 % only when "Jianfeng Jiang" and
   "jiangjianfeng" are merged (45.1 % raw).
7. **§2.9 and §6.1, the userland is not unmodified.** Asterinas NixOS carries thirteen
   downstream patches — systemd, runc and podman, Xorg, xfdesktop4 and others — and its
   containers run `privileged = true` with seccomp set to `unconfined`. "A NixOS 26.05 userland
   with thirteen downstream patches" is the accurate statement.

Also confirmed exactly: OSTD is 49,934 lines, 18.8 % of the 265,186 kernel-side lines, against
the book's "about 10K"; the ATC 2025 title is "Asterinas: A Linux ABI-Compatible, Rust-Based
Framekernel OS with a Small and Sound TCB"; CortenMM carries the SOSP 2025 Best Paper mark.
