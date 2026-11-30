> **Soliton research dossier — study 07 of 15.** Prepared 2026-11-30 by an automated researcher from primary sources; evidence classes are defined in [00-methodology.md](00-methodology.md) §3.3. Nothing was built or run. Independent verification: [verify/07-landscape-os.md](verify/07-landscape-os.md); any corrections are recorded in the addendum at the end of this file.

# Landscape of Rust OS projects outside Asterinas / Fomos / edos / Theseus

Researcher: b1 (landscape-os). Started 2026-11-30T14:01Z (UTC). Completed 2026-11-30T15:19Z (UTC). Status: COMPLETE (with §7 caveats).
Length check: §2 Redox deep profile 3,609 words; medium profiles 629 / 636 / 644 / 628; seven short cards 213–314 words each
(`awk` per-section `NF` counts, which include table pipes and tags). 0 GitHub API calls used; 6 clones.

Evidence tags: [CODE path:symbol] read in source of a clone; [DOC url] project docs;
[PAPER url] peer-reviewed / preprint; [CLAIM url] author or community statement without
independent evidence; [INFERRED] my own reasoning. "Says" = project about itself;
"verified" = I read it in a clone / reproduced a number with the stated command.

## 0. Scope and selection criteria

**Why these projects.** The four projects under deep study (Asterinas, Fomos, edos, Theseus) are *kernel*
projects. The new OS needs a whole system: libc, filesystem, packaging, GUI, drivers, recovery. I selected
projects that (a) have shipped a piece of that whole system in Rust, (b) are maintained in 2026, and (c) are
licensable (MIT/Apache-2.0/MPL-2.0 preferred).

- **Redox OS** — the only Rust OS with a complete userland (kernel, libc, filesystem, package manager,
  display server, desktop apps, compilers). Deep profile because it is the closest existence proof to the
  target ("full-featured general-purpose OS in Rust").
- **Hermit** — the Rust unikernel with upstream Rust `std` targets; the reference for "kernel as a library",
  tickless scheduling, CI benchmarks, and now WASM hosting.
- **Hubris** — a commercially shipped, supervisor-based, heap-free message-passing kernel; the reference for
  fault tolerance and driver *servers*.
- **ArceOS / RuxOS / Starry** — the component-based "fork and compose" lineage (same ancestry as Asterinas's
  ecosystem): what a modular kernel looks like when a Linux ABI is layered on top (Starry).
- **Short cards** — Tock (capsules/capability security), Redshirt (WASM ring-0 sandboxing, the alternative
  to Fomos's approach), maestro (Linux ABI), MOROS (Plan-9 inspired hobby OS), QuiltOS, Emerald.

**Method.** Six clones (kernel, relibc, redoxfs, hubris, hermit kernel, starry) read with Read/rg/git only;
everything else from GitHub pages, the Redox book and the Redox news feed, fetched 2026-11-30 (UTC).
No code was built or executed. Star counts are from GitHub pages as rendered on 2026-11-30.

**Excluded and why.** seL4/Genode/Fuchsia (not Rust kernels or covered by the driver/GPU researcher's Serenity
clone); Redox's own `cosmic-comp` (not shown to run on Redox); hobby/teaching kernels with < 500 stars and no
distinct lesson (blog_os, eduOS-rs, EuraliOS, rust-raspberrypi-OS-tutorials); abandoned WASM/hypervisor
experiments other than Redshirt; commercial RTOSes. **"Lee" (Colin Finck) could not be located** — see §4.8 and §7.

**Limitations of the evidence.** GitHub API was not used (0 of the 4 allowed calls). The Redox book states it
"can be outdated" and in places contradicts the code (§2.10). Direct `curl` to doc.redox-os.org and
www.redox-os.org failed from this host; those pages were read through a reader proxy.

## 1. Landscape table

Stars read from GitHub pages on 2026-11-30 (UTC); "n/v" = not verified in this session.

| Project | Origin | First commit | Latest activity | Stars | Licence | Kernel model | ABI | GUI | Maturity |
|---|---|---|---|---|---|---|---|---|---|
| **Redox OS** | Jeremy Soller (USA); nonprofit since 2023 | project: April 2015 [DOC news/this-year-in-redox-18]; kernel repo root 2016-08-14, relibc 2018-03-01, redoxfs 2016-02-24 [git] | kernel 2026-11-27, relibc 2026-11-28, redoxfs 2026-11-28 | 16.8k (redox-os/redox; 1.0k forks, 602 watching) | MIT | microkernel, 43.8kloc + rmm 3.1kloc; 9–11 in-kernel schemes; drivers, FS, network stack, display in userspace | Redox ABI (25 `SYS_*` opcodes + `SYS_CALL`); POSIX via relibc; **not** Linux ABI | **Yes** — Orbital display server/WM; COSMIC apps (libcosmic) via winit; Mesa software GL; SDL1/2; X11 via TWM | daily images; boots on real x86_64 laptops; GCC/Python/Node/nginx/SSH run; no stable ABI |
| **Hermit** (RustyHermit) | Stefan Lankes, RWTH Aachen; `hermit-os` org | 2015-05-09 (root, HermitCore era) [git] | 2026-11-27 | 1.5k (hermit-os/kernel; 144 forks) | MIT OR Apache-2.0 | unikernel / library OS: kernel crate linked into the application; single address space; syscalls are function calls unless feature `common-os` (incomplete) | Rust `std` targets `x86_64-/aarch64-/riscv64-unknown-hermit`; C/C++ via newlib (`hermit-c`) | No | kernel crate v0.14.0; 2,294 commits in last 12 m (345 by dependabot); benchmark suite in CI |
| **Hubris** | Oxide Computer (Cliff L. Biffle et al.), design RFD41 | 2020-04-01 [git] | 2026-11-20 | 3.7k (246 forks, 285 open issues) | MPL-2.0 | message-passing kernel ≈6.0kloc (3,964 + 2,036 arm_m) for Cortex-M; fixed set of statically allocated tasks; one supervisor task | Hubris ABI; Idol IDL for task interfaces | No (microcontroller firmware) | production at Oxide (board crates `app/gimlet`, `gimlet-seq`, `sidecar-*`) [INFERRED from repo]; 292 commits in last 12 m |
| **ArceOS** | Yuekai Jia et al. (Tsinghua); `arceos-org` | n/v (≈2022) | n/v; 526 commits on main | 790 (435 forks) | Apache-2.0 (+ GPL-3.0, MulanPSL-2.0, Mulan PubL v2 in parts) | modular unikernel: `axhal`, `axalloc`, `axmm`, `axtask`, `axfs`, `axnet`, `axdisplay`, `axstd` (std-like) | Rust `axstd`; Linux-ABI only via Starry | `axdisplay`/VirtIO-GPU only | "experimental … Working In Progress" [DOC README] |
| **RuxOS** | syswonder (Shanghai Jiao Tong University) | n/v | v0.1.0 released 2025-07-24; 339 commits | 99 (26 forks) | MulanPSL-2.0 | ArceOS-inspired unikernel: `ruxhal`, `ruxruntime`, `ruxconfig` + `axstd` | `axstd`-like | VirtIO-GPU only | v0.1; "Working In Progress" |
| **Starry** (assignment's "starry-night"; repo Starry-OS/Starry, ex. StarryOS) | Yuekai Jia, Azure-stars; KylinSoft Co. modifications [CODE NOTICE] | 2024-07-23 (this repo) [git] | **2026-03-09** (no commits in the last 8 months) | 63 (87 forks) | Apache-2.0 | monolithic Linux-ABI kernel assembled from ArceOS-style modules; stopped using ArceOS as a submodule 2026-03 | **Linux syscall ABI**; Alpine/musl userland | **Yes** — X11 (`xorg-server`, `xf86-video-fbdev`, `xf86-input-evdev`) on riscv64 [DOC docs/x11.md] | experimental; riscv64, loongarch64, aarch64; x86_64 WIP |
| **Tock** | academic project (SOSP'17 paper; origin per literature, not re-verified) | n/v | n/v; 17,626 commits | 6.5k (875 forks) | Apache-2.0 OR MIT | kernel + "capsules" (drivers as components) in one privileged image; untrusted *processes* in MPU-protected slots | Tock process ABI (system-call table) — details not read in this session | No | 2.x releases; SOSP'17 paper; "2.x … secures roughly 10 million computers" (2025 SOSP retrospective) [CLAIM] |
| **maestro** | n/v | n/v | n/v; 3,710 commits | 3.3k (111 forks) | AGPL-3.0 | monolithic Linux-compatible kernel | Linux syscalls ("Roughly 30%" implemented) [DOC README] | No (VGA text + ANSI) | "early-stage and unstable" [DOC README] |
| **MOROS** | Vincent Ollivier | n/v | n/v; 901 commits | 1.1k (46 forks) | MIT | monolithic hobby OS | own API; not POSIX | text; 320×200 framebuffer for games | hobby; DOOM runs |
| **Redshirt** | Pierre Krieger (tomaka) | n/v | n/v; 950 commits | 1.4k (29 forks) | GPL-3.0 | kernel + WASM programs in ring 0 | WASM interfaces (IPFS-style program loading) | "windowing" interface wrappers [DOC README tree] | "mostly a personal project" [DOC README] |
| **QuiltOS** | fork of ryanra/RustOS | rustc 0.12 era (2015) [DOC README] | n/v; 187 commits | 89 (6 forks) | Apache-2.0 OR MIT | "language-based OS": all code in ring 0, safety from Rust alone, no paging/syscalls | none (programs linked with `std`) | VGA only | historical (pre-1.0 Rust) |
| **Emerald** | Amjad50 | n/v | n/v; 715 commits | 13 | MIT | monolithic x86_64 learning OS, no external crates | custom `std` port (`emerald_std`), no libc | No | learning project, QEMU only |
| **Lee** | Colin Finck (per assignment) | n/v | n/v | n/v | n/v | n/v | n/v | n/v | **not located** (§7) |

## 2. Redox OS deep profile

Snapshot: kernel 8d5f77538b42d4468da5e821b373ac9df512e393 (2026-11-27), relibc fb9c8eb0a7d1cccffa6ba0e541f08e0113091e3a
(2026-11-28), redoxfs c2d3d048a3dfb873c666f2e22fa0bf2c987b774f (2026-11-28). Paths below are relative to
`/var/tmp/os-research/repos/b1-{redox-kernel,relibc,redoxfs}`. Development is on
gitlab.redox-os.org with GitHub mirrors (kernel README links to GitLab; clone of the GitHub URL works).

### 2.1 The scheme model ("everything is a URL") — and how it changed

- The kernel abstraction is `trait KernelScheme` [CODE src/scheme/mod.rs:579-849]: `kopenat`, `kdup`,
  `kread/kreadoff/kwrite/kwriteoff`, `kfmap/kfunmap`, `kfstat`, `fevent`, `fcntl`, `close`, and a generic
  multiplexer `kcall(fds, payload, flags, metadata)` plus `kstdfscall` / `kfdread` / `kfdwrite`.
  A *file descriptor* is `(scheme, number)`; a *scheme* is a server that owns numbers.
- Schemes that live **in the kernel** [CODE src/scheme/mod.rs:177-206 `init_schemes`]: `debug:` (serial),
  `event:`, `memory:` (anonymous physical memory + `fmap`), `pipe:`, `serio:` (PS/2!), `irq:`, `time:`,
  `sys:`, `proc:` (process management), and conditionally `acpi:` and `dtb:`. Total 9-11.
  Everything else — disk (UDF, RedoxFS, ZFS?), network (`tcp:`, `udp:`, `etherd`, DNS), display
  (`display:`, `vesad`), input (USB/HID via `hid`), audio, PCI enumeration (`pcid`) — is a **userspace
  process** that registers a scheme by opening `:scheme` / writing `create-scheme` as root
  [CODE src/scheme/mod.rs:279-339 `SchemeList::kdup`]. The kernel holds only `Weak<UserInner>` handles.
- **Surprise (verified in code): the kernel no longer parses `scheme:` prefixes at all.**
  `rg "find\(':'\)|split\(':'\)" src` returns nothing; `openat_into` [CODE src/syscall/fs.rs:76-128]
  takes a *base fd*, looks up the scheme that owns it, and passes the whole raw path to
  `scheme.kopenat(base_number, path, …)`. Name resolution ("file:/…", "/", per-process namespaces) is
  therefore done by the userspace root scheme (the `file`-scheme daemon), not by the kernel
  [INFERRED from the code; the daemon itself is in the redox-os cookbook, not cloned]. Consequence for
  reuse: the kernel is a pure *capability router*; the URL namespace is a userspace component.
- The source carries its own doubts: "TODO: outsource sys scheme to userspace and switch to a non-filesystem
  API for acpi and irq?" [CODE src/scheme/mod.rs:685-686]; `serio.rs` starts with "PS/2 unfortunately requires
  a kernel driver to prevent race conditions due to how status is utilized" [CODE src/scheme/serio.rs:1-2].
- Process management is itself a scheme (`proc:`, 1,820 lines). Opening `proc:` yields an *Authority*
  handle, from which one opens Attr / Regs / Sighandler / Start / NewFiletable / AddrSpace handles
  [CODE src/scheme/proc.rs:114-160 `ContextHandle`]. `fork`, `exec`, signals, ptrace are built from
  these in userspace by `redox-rt` (see 2.4). This is Plan-9-like "process as file tree" and is the most
  distinctive Redox idea after the scheme model itself.
- Syscall surface (kernel `syscall/src/number.rs`, 44 lines): **25 `SYS_*` opcodes** — OPENAT_INTO(2 variants),
  CLOSE, DUP_INTO, READ/READ2, WRITE/WRITE2, LSEEK, FCHOWN, FCNTL, FEVENT, CALL (0xCA11), FMAP, FUNMAP,
  MREMAP, FPATH, FSYNC, CLOCK_GETTIME, FUTEX, MPROTECT, NANOSLEEP, YIELD — plus `std_fs_call`
  (13 kinds: fstat, getdents, ftruncate, futimens, fchmod, relpathat, frenameat, flinkat, fchown, unlinkat …)
  multiplexed through `SYS_CALL` [CODE syscall/src/data.rs, src/scheme/mod.rs:800-848]. Commit 2026-10-31
  "Replace fstat, flink, frename, and unlinkat with std_fs_call, and dup2 with FileTableVerb" and 2026-07-02
  "Remove syscalls no longer present in the kernel" show the surface is still shrinking. For a new OS:
  a ~25-syscall kernel with everything else behind one typed `call` is a real, working design point.
- IPC performance: the authors' own comment says scheme lookup "is more than 3% of base IPC overhead"
  [CODE src/scheme/mod.rs:230-233, citing a GitLab snippet]. No independent latency numbers found (§7).

### 2.2 How micro is it? Scheduling, memory, architecture support

- Size: 43,835 lines of Rust under `src/` + 3,058 (`rmm`, the Redox memory manager) + 4,114 (`syscall`
  crate). By area: arch 13,378; context 8,380; scheme 8,743; syscall 2,186; memory 1,715; acpi 1,631;
  dtb 1,403; devices 1,143 [measured: `find <dir>/src/<area> -name '*.rs' | xargs cat | wc -l`].
  Compare: a monolithic kernel is 10^7 lines; Redox's kernel is ~5×10^4. It is genuinely micro.
- **Scheduler: EEVDF**, per-CPU run queue kept as a `BTreeMap` keyed by `(vd, rem_slice, ctxt_id)`
  [CODE src/context/switch.rs:510-694 `select_next_context`, comment "currently utilises EEVDF Scheduler"].
  Constants [CODE src/context/switch.rs:39-48]: `TICK_INTERVAL = 3` ticks (~6.75 ms), `BASE_SLICE_TICKS = 9`
  (~20.25 ms), `NANOS_PER_TICK = 2_250_000`, `SCALE = 1 << 30`, a 40-entry `SCHED_PRIO_TO_WEIGHT` table.
  Lock-free-ish selection: candidates whose context lock is contended are skipped (`try_write_arc`), so a
  runnable task on another CPU never blocks the picker. Scheduler affinity landed 2026-10-18 [git log].
- **Lock discipline**: a compile-time lock-ordering lattice `L0 < L1 < … < L6` carried in the type system
  via `LockToken<'_, L>` / `CleanLockToken` [CODE src/sync/ordered.rs:6-134]. You cannot take an L1 lock while
  holding an L2 lock — it does not compile. Despite this, 2026 commits include "Fix ABBA deadlock in
  changing sched to real context" (11-24), "Fix ABBA deadlock in ProcScheme::kfmap" (11-19), "Solve lock
  ordering in futex" (10-05), "futex: Fix context-wide deadlock" (10-27) [git log] — the lattice covers the
  ordered locks but not every interact-ion; this is the cost of a multi-lock kernel, and a reason to prefer
  per-CPU state + message passing.
- **Memory**: `rmm` provides `Arch` traits for x86_64, aarch64, riscv64 (sv39/sv48/sv57 tables) and an
  *emulated* arch for unit tests [CODE rmm/src/arch/{x86_64,aarch64,riscv64/sv39.rs,emulate.rs}]. Frame
  allocation: the kernel keeps per-NUMA-`Section` free lists of power-of-two blocks with a refcounted
  `PageInfo` per 4 KiB frame [CODE src/memory/mod.rs:722-743 `AllocatorData`/`FreeList`/`Section`, :343-371
  `deallocate_frames`/`allocate_frames`]; rmm supplies a `BumpAllocator` used to bootstrap and a
  `BuddyAllocator` that is referenced only by rmm's own test harness (`rg BuddyAllocator` → `rmm/src/main.rs`
  only) — consistent with the 2024-03 news post "replaced the … buddy allocator with a linked-list-based O(1)
  frame allocator … from 35% to 0.9% [overhead]" [CLAIM https://www.redox-os.org/news/this-month-240330/].
  NUMA support (per-node free lists, SRAT/ACPI and DT parsing) landed 2026-07..08 [git log]. The **kernel
  heap is a fixed 1 MiB** `linked_list_allocator` [CODE src/allocator/mod.rs:8 `KERNEL_HEAP_SIZE = ::rmm::MEGABYTE`]
  — a useful existence proof that a microkernel needs almost no heap. User address spaces are built from
  `Grant`s (3,232-line `src/context/memory.rs`, 64 mentions of CoW): `fmap` on a scheme descriptor lets a
  driver hand mapped memory to a client, with the kernel tracking grants for revocation/unmap.
- **Architectures** [CODE targets/, src/arch/]: `x86_64-unknown-kernel`, `i586-unknown-kernel`,
  `aarch64-unknown-kernel`, `riscv64-unknown-kernel` (custom JSON targets; edition 2024; nightly features
  `int_roundings`, `sync_unsafe_cell`, `btree_cursors` [src/main.rs:6-9]). AArch64 got SMP in 2026-07
  (PSCI secondary bring-up, GICv2, SGI IPIs, TLB shootdown, generic timer) [git log 2026-07-25..30];
  riscv64 is CI-allowed-to-fail ("Add riscv64gc:boot to allow_failure", 2026-10-01). i586 is still a target
  (`src/arch/x86`, `linkers/i586.ld`).
- Funding: the kernel README states the *signals and process management* work is funded by **NGI Zero Core
  (NLnet / European Commission)** [DOC README.md:76-81, https://nlnet.nl/project/RedoxOS-Signals]. Other
  funding sources are covered in 2.6.

### 2.3 Velocity (measured from the clones)

| repo | commits 2016–24 (per year) | 2025 | 2026 (to 11-28) | last 12 months | authors last 12 m |
|---|---|---|---|---|---|
| kernel | 256,429,168,142,298,238,263,364,380 | 336 | 541 | 557 | 26 |
| relibc | 948,362,257,70,109,279,552 | 794 | 2,137 | 2,375 | 43 |
| redoxfs | 99,97,21,34,9,6,20,38,61 | 84 | 110 | 122 | 7 |

(Columns "2016–24 (per year)" list nine values for kernel/redoxfs and seven for relibc, whose history starts in 2018.)

Command: `git log --format=%ad --date=format:%Y | sort | uniq -c`, `git rev-list --count --since=2025-11-30 HEAD`,
`git log --since=2025-11-30 --format=%ae | sort -u | wc -l`. relibc is the hotspot (Jeremy Soller 905,
"auronandace" 639, Wildan M 306 commits in 12 months); kernel: Wildan M 168, bjorn3 106. Bus factor is
low: two people account for 65% of relibc's commits.

### 2.4 relibc — POSIX on a non-Linux kernel

- Self-description: "a portable C standard library written in Rust … C, Linux, BSD functions and extensions,
  POSIX compatibility layer … mainly designed to be used under Redox, as an alternative to newlib, but it also
  supports Linux via the `sc` crate. Currently Redox and Linux are supported." [DOC README.md].
- Licence **MIT** [CODE LICENSE, 21 lines, "Copyright (c) 2018 Redox OS"]. Crate `relibc` 0.2.5, edition 2024,
  `crate-type = ["staticlib"]`; C headers are generated by cbindgen per header module [CODE Cargo.toml, README].
- Size (measured): **64,170 lines of Rust in 305 files** under `src/`, **143 header modules** under
  `src/header/`, **344 C test programs** under `tests/`, plus the runtime crate `redox-rt` (7,681 lines).
  Only **one C file (13 lines)** remains in `src/c/` — the musl-derived code has been translated to Rust;
  33 files still carry musl attribution comments. Commands: `git ls-files src | grep '\.rs$' | xargs -I{} cat {} | wc -l`
  (run from outside the clone with absolute paths), `git ls-files src/header | awk -F/ '{print $3}' | sort -u | wc -l`.
- Coverage by header name [CODE `git ls-files src/header`]: pthread, threads (C11), regex, glob, locale, netdb,
  arpa_inet, sys_socket, sys_epoll, sys_select, sys_poll, sys_mman, sys_ipc, sys_shm, sys_ptrace, sys_resource,
  sys_random, sys_utsname, sys_wait, sys_ioctl, elf, dlfcn, pty, termios, crypt, spawn, sched, semaphore, wchar,
  wctype, math, monetary, shadow, grp, pwd, utmp. Recent work (2026-11 log): RTLD_NOLOAD/RTLD_NOW, crash dump,
  SCM_RIGHTS, DNS cache, TIOCSCTTY, pthread_testcancel.
- Structure = the portable part: `src/platform/pal/` (epoll, io_uring, ptrace, signal, socket),
  `src/platform/redox/` (event, exec, libcscheme, libredox, path, poll, ptrace, ring, signal, socket, timer),
  `src/platform/linux/`. The heavy POSIX machinery — `fork`, `exec`, signal delivery — lives in
  **`redox-rt`**, which the README says "is intended to eventually be usable independently, without relibc"
  [DOC README]. `src/ld_so` is the dynamic loader. Dependencies: dlmalloc, posix-regex, chrono/chrono-tz,
  sha-crypt/bcrypt-pbkdf/scrypt, libredox, redox_event, redox_ioctl, redox-rings [CODE Cargo.toml:71-136].
- ABI strategy: "make relibc the interface for the stable ABI, and to make relibc a dynamic library. This will
  allow us to make changes at the system call level without impacting the Redox ABI." [DOC
  https://www.redox-os.org/news/development-priorities-2023-09/]. Dynamic linking became the default for many
  recipes in January 2025 [DOC https://www.redox-os.org/news/this-month-250131/].
- Portability verdict [INFERRED]: the two existing backends (Redox, Linux) prove the PAL seam is real. A third
  backend for a new kernel means implementing `platform/<new>/` against the PAL plus replacing `redox-rt`'s
  process/signal core. It is the only substantial Rust libc that GCC-targeted POSIX code already runs on
  (GCC 13, CPython 3.12, Node.js 24, Nginx, OpenSSH, Git, FFmpeg — see 2.7), which is its main value: a
  battle-tested body of POSIX semantics in memory-safe Rust.

### 2.5 RedoxFS

- Self-description: "the default filesystem of Redox OS inspired by ZFS and adapted to a microkernel
  architecture … Compatible with Redox and Linux (FUSE) … Copy-on-write … Data/metadata checksums … Transparent
  encryption … up to 193 TiB … MIT licensed" [DOC README.md]. Crate `redoxfs` 0.9.1 on crates.io
  (`cargo install redoxfs`); binaries `redoxfs` (mount), `redoxfs-ar`, `redoxfs-clone`, `redoxfs-mkfs`,
  `redoxfs-resize`. **11,459 lines of Rust** in `src/` (`find src -name '*.rs' | xargs wc -l`), of which the
  transaction engine is 2,056 and the Redox scheme server 1,304.
- On-disk format [CODE src/lib.rs:12-20, src/header.rs]: 4,096-byte blocks; on-disk `VERSION = 8`; signature
  `RedoxFS\0`; a **ring of 256 superblock headers** (`HEADER_RING`) each with a generation counter, a 64-bit
  seahash of the header, an *encrypted* copy of that hash, a tree pointer, an allocator-log pointer, 64 key
  slots and a "release list" of blocks pending free. Files are 4-level trees of 4 KiB nodes (`Tree =
  TreeList<TreeList<TreeList<TreeList<BlockRaw>>>>`, 254 entries per node [src/tree.rs:9-12]); directory
  entries are hashed into an HTree; data is stored in "records" of up to 128 KiB (`RECORD_SIZE = BLOCK_SIZE << 5`),
  optionally LZ4-compressed when that saves space [src/transaction.rs:1919-1949].
- Crash recovery [CODE src/filesystem.rs:36-110 `FileSystem::open`]: scan the first 65,536 blocks for a valid
  header, then walk all 256 ring slots and keep the one with the highest generation whose hash validates.
  The allocator is an on-disk *log* of allocate/deallocate entries chained from the header and replayed at
  mount [CODE src/transaction.rs:175-265 `sync_allocator`], compacted every 1,024 generations.
- Copy-on-write and atomicity [CODE src/transaction.rs:93-98, 268-323]: a `Transaction` buffers every new block
  in a write cache; `commit()` first rewrites the allocator blocks, then issues **one batched write of all new
  data/metadata blocks** (`disk.write_at_batched`), then writes the new header into the next ring slot. Freed
  blocks are deferred to the next generation so a torn commit can never alias live data.
- Encryption [CODE src/header.rs:97-136, src/key.rs]: AES-128 in XTS mode, per-block tweak derived from the block
  address with the header generation in the tweak *area*; key derived with Argon2id from a passphrase and a salt
  (up to 64 key slots). The Redox bootloader decrypts the root partition, so full-disk encryption is supported
  [DOC README].
- **Verified gap — no durability barrier.** `rg -i "fsync|fdatasync|sync_all|sync_data|barrier|FUA" src` finds
  nothing in the transaction path; `DiskFile::write_at` is a plain `write_at` on a buffered `std::fs::File` with
  no `sync_all`/`O_DIRECT` [CODE src/disk/file.rs:66-78]; the FUSE `fsync` and `flush` handlers are
  `reply.ok()` no-ops [CODE src/mount/fuse.rs:310-333]. A transaction is therefore atomic against *torn header
  writes* (the ring + hash), but the ordering "data blocks durable before the header that references them" is
  left to the host page cache and the device. On Redox the ordering would have to be provided by the block driver
  or the `Disk` implementation; I did not find where. [INFERRED] Power-loss safety is plausible but not
  demonstrated in this repository; the tests are 9 unit tests + 10 integration tests + a libFuzzer target that
  performs random operations with unmount/remount cycles (crash-of-OS, not power loss) [CODE src/tests.rs,
  tests/tests.rs, fuzz/fuzz_targets/fuse_fuzz_target.rs].
- Library use elsewhere [INFERRED + CODE]: `src/lib.rs` is `#![cfg_attr(not(feature = "std"), no_std)]`, the core
  is parameterised by a 3-method `trait Disk { read_at, write_at, write_at_batched, size }`
  [src/disk/mod.rs:28-55], with `DiskFile`, `DiskMemory`, `DiskSparse`, `DiskIo` and (Redox-only) a ring-backed
  disk. The coupling to Redox is the error type: everything returns `syscall::error::Result` from the
  `redox_syscall` crate (errno values). Porting = one small error-mapping shim; the FUSE front-end already proves
  it runs on Linux. Medium-high portability, MIT licence.

### 2.6 Drivers, Orbital, COSMIC, packaging

- Drivers are userspace daemons that register schemes [DOC https://doc.redox-os.org/book/drivers.html,
  "the device drivers are user-space daemons … a driver on Redox can't damage other system interfaces"].
  Full list from the last state of the drivers monorepo [DOC https://github.com/redox-os/drivers README — the
  GitHub mirror was **archived 2026-04-28**, canonical is GitLab]: `acpid`; audio `ac97d` (Realtek AC'97),
  `ihdad` (Intel HD Audio), `sb16d`; graphics `bgad`, `vesad` (VESA BIOS/GOP framebuffer), `virtio-gpud`
  (2D only); input `ps2d`, `usbhidd` + `inputd` (multiplexer); network `alxd`, `e1000d`, `ixgbed` (Intel 10 GbE),
  `rtl8139d`, `rtl8168d`, `virtio-netd`; `pcid` (PCI/PCIe enumeration, MSI-X); `rtcd`; storage `ahcid`, `ided`,
  `nvmed`, `virtio-blkd`; USB `xhcid`, `usbctl`, `usbscsid`; `vboxd`; `virtio-core`; plus new `hwd` (device
  detection for ACPI *or* Device Tree, 2025-10) and `virtio-fsd` (2026-10). The book's scheme table adds the
  userspace network stack `smolnetd` (ip/tcp/udp/icmp/netcfg), `ptyd`, `audiod`, `ipcd`/`udsd`, `logd`, `randd`
  [DOC book/schemes.html].
- Hardware compatibility as the project states it [DOC book/hardware-support.html]: CPU x86_64, i586 (limited),
  aarch64 (limited), riscv64gc (limited); storage IDE/AHCI/NVMe; video "BIOS VESA, UEFI GOP, Intel GPU"; sound
  "Intel, Realtek chipsets"; input PS/2 and USB keyboards/mice/touchpads; Ethernet "Intel Gigabit and 10 Gigabit,
  Realtek". **Absent**: Wi-Fi, AMD/NVIDIA/ARM GPUs, Bluetooth, NVMe power management, Thunderbolt. The October 2026
  report says documentation was added for "the driver graphics API migration to Linux DRM API" [DOC
  https://www.redox-os.org/news/this-month-261031/] — a sign that the GPU path is being re-based on DRM/KMS
  concepts (details not verified, §7).
- **Orbital** is the display server + stacking window manager, exposing the `orbital:` scheme; its own apps are
  Calculator, Editor, File Browser, Image Viewer, Sodium, Terminal [DOC book/gui.html]. Libraries that run on it:
  "Mesa3D (OpenGL and EGL, via liborbital); SDL1 and SDL2 (via Mesa3D); winit (via orbclient); X11 (via TWM, which
  is via liborbital)" [DOC book/important-programs.html, "as of August 2026"]. So Mesa's software rasterizer
  (llvmpipe/softpipe — not verified which) is the OpenGL; no hardware 3D.
- **COSMIC on Redox** = the *applications*, not the compositor: "COSMIC Files, COSMIC Editor and COSMIC Terminal
  are now a permanent part of the Redox desktop" (May 2024) [DOC https://www.redox-os.org/news/this-month-240531/];
  status August 2026: COSMIC Editor/Files/Reader/Terminal "Working Well", COSMIC Store "Not Tested", all through
  winit [DOC book/important-programs.html]. `libcosmic` is "a platform toolkit based on iced", MPL-2.0, 975 stars,
  226 forks, 201 open issues, 2,095 commits [DOC https://github.com/pop-os/libcosmic, read 2026-11-30], with
  backends `wayland` and `winit`, renderers `wgpu` (GPU) and softbuffer (default software). A Wayland path exists
  since November 2025: Smithay's Smallvil compositor and GTK3-Wayland were ported, "Smallvil performance on Redox
  is not adequate" [DOC https://www.redox-os.org/news/this-month-251130/]. **I found no evidence that
  `cosmic-comp` (the COSMIC compositor) runs on Redox** (§7).
- **Packaging**: format `pkgar` — 136-byte signed header (NaCl signature, public key, BLAKE3 hash of the entry
  metadata, entry count); each entry = BLAKE3 hash + offset + size + mode + ≤256-byte path; delta updates
  download only entries whose hash changed; installs are atomic; packages are relocatable; "Work still continues
  on determining the repository format" [DOC book/package-management.html]. Rust packages were static by default;
  dynamic linking became the default for many recipes in 2025 (see 2.4). October 2026: "initial rootless package
  installation" landed. The build/CI system is the **Cookbook** (recipes in the `redox-os/redox` repo,
  16.8k stars / 1.0k forks / 602 watchers / 10,578 commits / MIT on GitHub, read 2026-11-30).

### 2.7 What actually runs (the project's own test table, August 2026)

[DOC book/important-programs.html — all x86_64; other architectures "may not have been tested"]
Compilers: GCC 13 cross-compiles, **compiles programs on Redox**, output "Working Well"; Rust 1.90
cross-compiles but "Always Crashing" when run on Redox; Go 1.25 was "No" in August, but the October 2026 report
announces the official Go compiler ported with "cross-compilation and self-hosted compilation" [DOC
news/this-month-261031]. Interpreters: CPython 3.12, RustPython "Working Well"; Lua 5.4, Node.js 24 "Working";
PHP 8.4 "Mostly Well"; LuaJIT "Often Crashing". GUI: COSMIC Editor/Files/Reader/Terminal, NetSurf, FFplay,
xterm, xeyes "Working Well"; Servo "Often Crashes" (updated to 0.7 in October 2026); DOSBox, Mednafen, mGBA,
RVVM, FreeCiv, Neverball, OpenTTD, PrBoom, Quakespasm, SpaceCadet Pinball "Working Well". Servers: OpenSSH
daemon, Nginx "Working Well". CLI: Bash, Ion, Git (2.56.0 in Oct 2026), GNU Make/Sed/Grep/Binutils, Vim, Nano,
Neovim (crashes), htop, bottom, curl, wget, rsync, FFmpeg, zstd/xz/bzip2. October 2026 adds GIMP (through a GTK
Orbital backend, "may not be smooth"), WebKitGTK3 with HTML5 video, virtiofs and Redox on Cloud Hypervisor.
Boot time: **not found** in any source I read (§7).

### 2.8 Funding and governance (2025–2026)

- Nonprofit ("Redox OS Nonprofit") with a Board of Directors since 2023-06 [DOC news/board-meeting-2023-06-21].
- Grants: NLnet **NGI Zero Core** for the signals/process-management project (2024, acknowledged in the kernel
  README) and for virtualization work (2026, "NLnet-funded work on Redox virtualization"); **Radworks** grant
  (2024) [DOC news/release-0.9.0, news/this-month-261031].
- Donations are small: "We are currently spending more than $3,000 per month on general operations, which far
  exceeds our monthly revenue of less than $1,000" (June 2026) [DOC news/this-month-260630]. Redox Summer of
  Code 2026 paid two students "more than $5,000" each plus "a small amount of funding for 3 other non-student
  contributors" (May 2026) [DOC news/this-month-260531].
- Hiring: "Redox is seeking an OS/kernel developer, paid through a combination of grants and contract work"
  (May and July 2025) [DOC news/this-month-250531, 250731].
- Priorities 2025/26 [DOC news/development-priorities-2025-09]: three variants ("Hosted Redox" as a web-services
  runtime in a VM, "Redox Server", "Redox Desktop"); work items: Building Redox on Redox, compliance,
  language/build support, performance, security, hardware support, "COSMIC, Wayland, and GPU Acceleration",
  accessibility.
- Policy: "Redox OS does not accept contributions generated by LLMs" (Board-approved, October 2026) [DOC
  news/this-month-261031] — relevant to any plan that involves contributing back.

### 2.9 Self-reported performance numbers (all [CLAIM], hardware/methodology mostly unstated)

| Claim | Value | Source | Hardware / method |
|---|---|---|---|
| EEVDF vs DWRR | "782x improvement in fairness, a reduction of 82% in context switch time, 2.6x increase in throughput" | https://www.redox-os.org/news/rsoc-eevdf/ (2026-08-22) | unstated; not independently reproduced |
| DWRR vs round-robin | "~150 FPS gain in pixelcannon", "~1.5x gain in operations/sec for CPU bound tasks … (measured through schedrs)" | https://www.redox-os.org/news/rsoc-dwrr/ (2026-04-02) | unstated |
| EEVDF first drop | "improved the Pixelcannon demo performance by around 200 FPS" | https://www.redox-os.org/news/eevdf/ (2026-05-30) | unstated |
| NUMA-aware allocation | "45.2% reduction in time taken on the NPB MG Workload" | news/this-month-261031 | Dell PowerEdge R420, 4 NUMA nodes |
| Frame allocator rewrite | "overhead from 35% to 0.9% … at boot was 95%" | news/this-month-240330 | profile-based, QEMU x86_64 |
| VM clock source | HPET reads caused VM exits; KVM paravirt TSC gave "a massive speedup" (no number) | news/this-month-240831 | QEMU/KVM |

No independent benchmark of Redox (lmbench, UnixBench, sysbench against Linux) was found; do not use these
numbers comparatively.

### 2.10 Assessment as a source of reusable parts

Strengths [INFERRED unless cited]: (1) the only Rust microkernel with a *working end-user stack* — display
server, toolkit-grade apps, GCC, Python, a browser engine, SSH, nginx — which proves the scheme model is
sufficient for POSIX software; (2) a ~44 kloc kernel with a 25-opcode syscall surface and process management
as a user-visible scheme: a clean design point for "how small can the kernel be"; (3) `relibc` (MIT) is a large,
actively maintained Rust implementation of POSIX; (4) `redoxfs` (MIT) is a compact CoW + encrypted + checksummed
filesystem already running on Linux through FUSE with a 3-method disk interface; (5) a packaging format with
signed, content-addressed delta updates; (6) ten years of negative results on real hardware are visible in the
commit log (lock-order deadlocks, PS/2 in kernel, HPET in VMs, TSC, page-table unmapping bugs).

Weaknesses: (1) drivers are few and VM-first — Intel/Realtek Ethernet, AHCI/NVMe, VESA/Intel framebuffer,
USB-HID, two audio families; no Wi-Fi, no hardware GPU; (2) the kernel still changes its syscall ABI freely
(stability is delegated to relibc), so nothing but relibc is a stable interface; (3) bus factor of two
maintainers; revenue under $1k/month; (4) several architectural TODOs remain open (sys/acpi/irq schemes in the
kernel, PS/2 in kernel); (5) GPU/graphics is software-rendered and mid-migration to a DRM-like API;
(6) RedoxFS lacks an explicit durability barrier; (7) documentation lags the code (book still lists a
`namespace`/`user` kernel scheme that no longer exists as such [CODE: no `root.rs`; `scheme/mod.rs` has no
namespace scheme]).

Verdict: **take** `relibc` (as the POSIX layer or at least as the reference), **take** `redoxfs` (as the
root filesystem library after adding a flush barrier), **take** the *design* of the scheme capability model,
the `proc:` capability process API, the lock-level lattice, pkgar's format; **skip** the kernel itself
(nightly-feature dependent, x86-centric abstractions, ongoing churn), the drivers (too few to be a base,
but `nvmed`/`ahcid`/`xhcid`/`e1000d` are useful references), and Orbital (software-rendered, superseded by
the Wayland direction).

## 3. Medium profiles

### 3.1 Hermit (formerly RustyHermit) — the Rust unikernel with upstream `std` targets

- Identity: `hermit-os/kernel` (the old `rustyhermit/*` URLs redirect), crate `hermit-kernel` **0.14.0**,
  edition 2024, "A Rust-based library operating system", licence **MIT OR Apache-2.0** [CODE Cargo.toml:2-10].
  1.5k stars, 144 forks [GitHub 2026-11-30]. Root commit 2015-05-09 (Stefan Lankes, HermitCore era); HEAD
  5c4c3c8c5d30a816b258412c5617d872c3951037 on 2026-11-27; 13,296 commits; **2,294 in the last 12 months**
  (345 by dependabot; Martin Kröning 1,514, Stefan Lankes 160) [git]. Size **42,650 lines of Rust** under
  `src/` [measured `find src -name '*.rs' | xargs wc -l`]: arch 13,302; drivers 9,297; fs 4,505; syscalls
  4,064; fd 2,710; scheduler 2,244; executor 1,443; env 929; mm 858; acpi 553; synch 492.
- Model: "Usually the kernel will be linked as static library to your applications" [DOC README]. One address
  space, one application image; threads are the only scheduling unit; "syscalls" are ordinary function calls
  into the linked kernel. Real cross-address-space system calls exist only behind feature `common-os`:
  "Enables multiple address spaces … use traditional system calls for communicating with the kernel instead of
  using function calls … **Note that this feature is not complete yet.**" [CODE Cargo.toml:59-65]. Isolation therefore comes from the VM boundary, not from the kernel.
- Rust `std` support: applications are built with
  `cargo build -Zbuild-std=std,panic_abort --target x86_64-unknown-hermit` (also `aarch64-unknown-hermit`,
  `riscv64gc-unknown-hermit`) [DOC README, examples/hermit-wasm/README.md]; crates `hermit-abi` (ABI types),
  `hermit-builtins` (compiler-builtins) and `hermit-macro` ship in-tree [CODE tree]. C/C++ is supported through
  a newlib port (`hermit-c`) [DOC README]. The exact target *tier* in rustc was not checked (§7).
- Scheduler [CODE src/scheduler/task/mod.rs]: per-core scheduler; ready tasks sit in `PriorityTaskQueue` keyed by
  `Priority(u8)`; blocked tasks in `BlockedTaskQueue` sorted by `wakeup_time`; the next deadline is armed as a
  **one-shot absolute timer** (`create_timer_abs(Source::Scheduler, wakeup)`, lines 535-581) → tickless idle.
  Tasks are `Rc<RefCell<Task>>` (line 452) — core-local ownership, no locks in the fast path. Preemption is a
  cargo feature (`preemptive = []`, Cargo.toml:240), i.e. optional. `rg -i "steal|migrat|load balanc" src/scheduler`
  returns nothing: no work stealing or task migration was found. "Many-core" is achieved by core independence,
  not by load balancing.
- IPC: none between protection domains (there are none). In-image synchronisation is `synch/{futex,recmutex,
  semaphore}`. Outward channels are sockets (TCP/UDP over **smoltcp**, `fd/socket/{tcp,udp}.rs`), **vsock**
  (`fd/socket/vsock.rs`, `executor/vsock.rs`), and the `uhyve` hypervisor interface (console, FS, vsock) —
  Uhyve is Hermit's dedicated Rust VMM [DOC Cargo.toml:88-98].
- Drivers [CODE src/drivers]: VirtIO core with **PCI and MMIO transports and both split and packed virtqueues**
  (`virtio/{transport/{pci,mmio},virtqueue/{split,packed}}.rs`); virtio-net/blk/fs/rng/vsock/console; `rtl8139`;
  Cadence **GEM** Ethernet; loopback; PCI enumeration; an ACPI **AML interpreter** (`acpi/aml.rs`); VGA/BGA and
  PS/2 keyboard behind features. **No AHCI, NVMe, USB/xHCI, or GPU driver** — the peripheral set is VM-only.
- File systems: in-kernel backends `fs/{mem,uhyve,vfat,virtio_fs,dev_directory}.rs` behind an fd table
  (`src/fd`: stdio, null, random, eventfd, sockets, delegate). An in-kernel async **executor** drives device,
  network and vsock work (`src/executor`, 1,443 lines).
- New direction: `examples/hermit-wasm` — "Running WASM modules inside a lightweight VM … run WASM Modules on top
  of the Unikernel Hermit inside a lightweight virtual machine … safely run untrusted or third party WASM code
  … prototype … supports the target wasm32-wasip1 and wasm32-wasip2" [DOC examples/hermit-wasm/README.md].
- Measurement culture [CODE]: `benches/{alloc_benchmarks, fs_benchmark, micro_benchmarks, multithreaded_benchmark,
  mutex_benchmark, rust-tcp-io-perf (bw + latency), startup_benchmark}` plus `.github/benchmarks/{general,misc}.yaml`
  and `tests/measure_startup_time.rs` ("hypervisor startup time", "kernel boot-time"). I did not run them and
  read no numbers; the existence of a tracked startup benchmark is the useful fact.
- **Take**: (1) the pattern of porting `std` through a small `hermit-abi` crate — the template for the new OS's
  own `std` port; (2) tickless one-shot timer + deadline-ordered blocked queue; (3) per-core `Rc/RefCell` task
  ownership; (4) the split/packed virtqueue code as a reference (MIT/Apache, portable, high); (5) the in-kernel
  async executor; (6) a benchmark harness wired into CI. **Skip**: Hermit as a base — no processes, incomplete
  `common-os`, VM-only drivers; it answers a different question (single-purpose service VMs, sub-millisecond boot).

### 3.2 Hubris (Oxide Computer) — supervision without a heap

- Identity: "a microcontroller operating environment designed for deeply-embedded systems with reliability
  requirements. Its design was initially proposed in RFD41" [DOC README.mkdn]; GitHub tagline "A lightweight,
  memory-protected, message-passing kernel for deeply embedded systems"; **MPL-2.0**; 3.7k stars, 246 forks,
  2,456 commits, 285 open issues [GitHub 2026-11-30]. Root commit 2020-04-01 (Cliff L. Biffle); HEAD
  969bac2bf47c98710842eb232fdd4a9c54e7dd7f on 2026-11-20; 292 commits in the last 12 months by 22 authors
  (James Munns 76, Matt Keeter 57, Eliza Weisman 50, Laura Abbott 29) [git].
- Kernel size: `sys/kern` **3,964 lines** + `arch/arm_m.rs` 2,036 + `sys/kerncore` 490; `userlib` 3,442
  [measured]. Files: `task.rs`, `syscalls.rs`, `descs.rs` (descriptors), `umem.rs` (user-memory access),
  `fail.rs`, `kipc.rs` (kernel IPC), `time.rs`, `profiling.rs`, `startup.rs` [git ls-files sys/kern].
  **No heap**: `rg "extern crate alloc|use alloc|Vec<|Box<" sys/kern/src` → no matches [CODE]. The full task
  set, stacks and priorities are fixed at build time in the application's `app.toml`.
- **Host port for tests**: `sys/kern/src/arch/host/{config,host_task,trace}.rs` exists beside `arch/arm_m.rs`
  [CODE tree] — the arch-independent kernel runs as a host process under unit tests. A practice worth copying.
- Scheduling [DOC doc/tasks.adoc:11-39]: "Tasks have priorities, which are currently fixed at build time";
  "Hubris uses a strict priority scheduling method: the kernel ensures that, at any given time, the
  highest-priority task that is ready to run has control of the CPU"; "Within a single priority level,
  multitasking is effectively cooperative". No time slicing.
- IPC [DOC doc/ipc.adoc]: synchronous **rendezvous** messaging (send / receive / reply operations, lines 150-156);
  "**There are no queues to size.** Asynchronous systems usually queue messages in kernel memory … by restricting
  ourselves to synchronous rendezvous messaging, we avoid having queues in the first place"; the recipient gets
  "exclusive control of the leased memory it is borrowing" (**leases**); a restarted peer is distinguishable
  because "that message won't be from the same task" (**generation-stamped task identity**). Interfaces are
  written in the Idol IDL (`idl/`, 43 files; github.com/oxidecomputer/idolatry) and stubs are generated.
- **Supervision** [DOC doc/guide/supervision.adoc]: "The supervisor is a task like any other. It is compiled
  with the application"; "The kernel can spot the supervisor because **the supervisor always has task …" (the
  sentence continues beyond the lines I extracted — presumably a fixed task index; not verified); on a crash "the kernel
  will post a notification to the supervisor task … on bit 0"; "The supervisor task is allowed to send any
  kernel IPC message"; "If the supervisor task crashes, **the system reboots.**" The supervisor polls
  `read_task_state` until it finds `TaskState::Faulted { fault, .. }`, records the fault and restarts the task
  (reference implementation "El Jefe", `task/jefe`). Faults are therefore *data*, handled by an ordinary
  recoverable task, with no special kernel mode.
- Driver model [DOC README.mkdn]: "`drv/` contains drivers, a mix of simple driver lib crates and fully-fledged
  server bin crates … `drv/SYSTEM-DEVICE` is the driver for `DEVICE` on `SYSTEM` … whereas `drv/SYSTEM-DEVICE-server`
  is the server bin crate." 450 files under `drv/`: STM32H7 and LPC55 peripheral drivers (eth, spi, i2c, usart,
  rng, hash, qspi, syscon, sprot, flash, update), I2C/SPI device drivers, EEPROM/FRAM/VPD, FPGA loaders (ice40,
  spartan7), Ethernet switch/PHY drivers (vsc7448, vsc85xx, ksz8463), power sequencers (gimlet/grapefruit/
  cosmo-metro/psc/medusa/minibar-seq), PSU controllers, transceivers, LEDs, ignition [git ls-files drv]. These
  drive Oxide's **service processors**, not PCs; their value is the *structure* (each device = one server task
  with an IDL), not the hardware coverage.
- **Take**: (1) fault handling as a user-level supervisor with kernel-posted notifications and generation-stamped
  identities; (2) a heap-free, statically provisioned kernel as a verifiable property; (3) synchronous
  rendezvous + leases = no queues, bounded memory and natural back-pressure for driver IPC; (4) IDL-generated
  client/server stubs; (5) the host arch port for unit tests; (6) Humility, the companion debugger [GitHub README
  summary]. **Skip**: the kernel itself — Cortex-M only here (`arch/arm_m.rs`; a `tools/sbi-rpc-client`
  hints at RISC-V work, not verified), cooperative within priority, no process/MMU model, no filesystem/network.

### 3.3 ArceOS and RuxOS — component-based unikernel frameworks

(Not cloned; README-level evidence only.)

- **ArceOS** (`arceos-org/arceos`): "An experimental modular operating system (or unikernel) written in Rust",
  "inspired a lot by Unikraft", "Working In Progress" [DOC README]. 790 stars, 435 forks, 526 commits on main;
  Apache-2.0 with GPL-3.0, MulanPSL-2.0 and Mulan PubL v2 files detected by GitHub (mixed licensing — check per
  crate before reuse) [GitHub 2026-11-30]. "Architecture: x86_64, riscv64, aarch64, loongarch64"; "Platform:
  QEMU pc-q35 (x86_64), virt (riscv64/aarch64/loongarch64)"; raspi4 and bare-metal x86_64 (ixgbe, ramdisk) builds.
  Layering: `axhal` (hardware abstraction), `axalloc`, `axmm`, `axtask`, `axfs`, `axnet`, `axdisplay` as separate
  crates and **`axstd`**, a `std`-like facade ("used like Rust's std") [DOC README]. Features/TODOs: "FIFO/RR/CFS
  scheduler", VirtIO net/blk/gpu, smoltcp TCP/UDP, "**SMP with per-CPU run queues**", file systems, "Linux app
  compatibility", async I/O.
- **RuxOS** (`syswonder/ruxos`): "Rust Unikernel OS", "inspired by Unikraft and ArceOS"; **MulanPSL-2.0**; v0.1.0
  released 2025-07-24; 99 stars, 26 forks, 339 commits; x86_64/riscv64/aarch64 [GitHub 2026-11-30]. Required
  modules `ruxruntime` ("Bootstrapping from the bare-metal environment, and initialization"), `ruxhal`
  ("Hardware abstraction layer, provides unified APIs for cross-platform"), `ruxconfig`, `axlog`; `axstd` is kept
  as the user library. VirtIO net/blk/gpu/console/9p, GICv3 + DTB, bcm2835 SDHCI, ixgbe, ramdisk; smoltcp;
  FIFO/RR/CFS schedulers; "**SMP with a single run queue**"; FUSE/exFAT; "apps like redis, nginx, iperf run"
  [DOC README]. The visible architectural difference from ArceOS is the SMP run-queue choice.
- **Relation to Asterinas**: neither README mentions Asterinas and I did not read their source [n/v].
  [INFERRED] Asterinas (OSTd/OSDK, "framekernel") is a separate code base with the same vocabulary —
  hal → runtime → feature modules → `std`-like API — and the same academic lineage; the Asterinas researcher
  should confirm whether any code is shared. What *is* documented is the relation to Starry: Starry was
  "based on ArceOS", consumed it as a git submodule, and stopped doing so in March 2026 (§3.4).
- Convergence worth noting: ArceOS, RuxOS, Hermit and Starry all chose **smoltcp** as the network stack and
  **VirtIO** as the first/only device class; ArceOS and Redox both have a "scheme"-free Unix-like fd layer on top.
- More README-level detail [DOC raw READMEs, 2026-11-30]. ArceOS' own checklist ticks multi-threading,
  "FIFO/RR/CFS schedulers", VirtIO net/blk/gpu, "TCP/UDP net stack using smoltcp", sync/mutex, "SMP scheduling
  with per-CPU run queues" and "a file system", and leaves **"Linux app compatibility", "Interrupt driven device
  I/O" and "async I/O" unticked**. Modules live under `modules/` (`modules/axalloc`, `modules/axhal`) and the
  README shows a "How to reuse ArceOS modules" snippet pinned at tag v0.2.0; tooling `axconfig-gen`,
  `cargo-axplat`; Rust apps depend on `axstd`, C apps build with `axbuild.mk` + `features.txt`. RuxOS lists four
  mandatory modules and optional `ruxdriver`, `ruxfs`, `ruxdisplay`, `axalloc`; its checklist ticks "**Linux app
  compatibility**" and "**dynamic app loading**" (which ArceOS does not) and also leaves interrupt-driven I/O and
  async I/O as TODO; 2025 news: "multiprocess + virtual memory for riscv64", FUSE with exFAT, "sshd on aarch64",
  GICv3 with DTB, virtio-console; supported languages "C, C++ (musl), Perl, Python (dynamic modules), and Rust via
  a modified std"; example `make PLATFORM=x86_64-pc-oslab A=apps/c/redis FEATURES=driver-ixgbe,driver-ramdisk SMP=4`;
  `rux-iperf` and `rux-nginx` live in separate repos; a `RuxGo` helper runs apps.
- Reading [INFERRED]: both frameworks are *polled-I/O unikernels* — neither ticks interrupt-driven device I/O,
  which is acceptable for a dedicated VM with a busy loop but disqualifies them as the base of an interactive
  desktop kernel. Their value to the new OS is the **crate boundary set** (hal / alloc / mm / task / fs / net /
  display + std facade) and the per-CPU-queue choice; the I/O model must come from elsewhere (Hermit's executor,
  Redox's rings, or a native io_uring design).
- **Take**: the crate decomposition (`hal / alloc / mm / task / fs / net / display` + a `std` facade) as a
  starting point for module boundaries, and per-CPU run queues (ArceOS) over a single queue (RuxOS) for a
  desktop kernel. **Skip**: the code as a base — WIP, mixed licences, VM-only drivers, small maintenance teams.

### 3.4 Starry (repo `Starry-OS/Starry`, formerly StarryOS) — Linux ABI on ArceOS-style modules

- Identity: "An experimental monolithic OS based on ArceOS" [DOC README]. Clone HEAD 2e075accf4fb0aefdd1d252ebd9ccf29727d9923
  on **2026-03-09**; 647 commits (26 in 2024, 606 in 2025, **15 in 2026, none in the last 90 days**) by
  8 authors in the last 12 months [git]. 63 stars, 87 forks, Apache-2.0 [GitHub 2026-11-30]. `NOTICE`: original
  contributors Azure-stars and Yuekai Jia, "Modifications and additional work: KylinSoft Co., Ltd."
  [CODE NOTICE] — an OS vendor (KylinSoft) is investing in it. **17,724 lines of Rust** [measured].
- Architectures: "RISC-V 64, LoongArch64, AArch64, x86_64 (work in progress)" [DOC README].
- **What runs**: a musl/Alpine userland — the README installs a riscv64-linux-musl cross-toolchain and a rootfs
  from `Starry-OS/rootfs`; commit "update rootfs version to alpine 3.23.3" (2026-02-14) [git log]. GUI: X11 —
  `make run ARCH=riscv64 GRAPHIC=y INPUT=y`, then inside the guest `apk add xorg-server xf86-video-fbdev
  xf86-input-evdev`, `X &`, `apk add xcalc` [DOC docs/x11.md]. So a Linux distribution's userland **with X
  and apk** runs on a ~18k-line Rust kernel, on RISC-V QEMU.
- **Structure of the compat layer** [CODE kernel/src]:
  `syscall/` grouped by Linux area — `fs/` (ctl, event, fd_ops, io, memfd, mount, pidfd, pipe, signalfd, stat),
  `io_mpx/` (epoll, poll, select), `ipc/` (System V msg, shm), `mm/` (brk, mincore, mmap), `net/` (addr, cmsg,
  io, name, opt, socket), `sync/` (futex, membarrier), `task/` (clone, **clone3**, ctl, execve, exit, job,
  schedule, thread, wait), plus `signal.rs`, `sys.rs`, `time.rs`.
  `mm/aspace/backend/{cow,file,linear,shared}.rs` — every mapping is an *area* backed by anonymous CoW, a file,
  shared memory or a linear mapping; `mm/loader.rs` loads ELF.
  `pseudofs/` — `dev/{event,fb,log,loop,memtrack,rtc}`, a full **tty stack** (`ntty`, pty/ptm/pts, line
  discipline `ldisc.rs`, termios, terminal jobs), `proc`, `tmp`, plus `file/` (epoll, event, fs, net, pidfd,
  pipe, signalfd) and `task/` (futex, resources, signal, timers).
  Numbers [CODE, measured]: the dispatcher `syscall/mod.rs` (640 lines) matches on a `Sysno::` enum and has
  **211 distinct `Sysno::` arms** — from `accept4`, `bpf`, `capset`, `clone3`, `copy_file_range`,
  `epoll_pwait2`, `faccessat2`, `fallocate`, `fanotify_init`, `fsopen`, `io_uring_setup`, `memfd_secret`,
  `pidfd_getfd`, `prlimit64`, `rt_sig*`, `sched_setaffinity`, `seccomp`, `sendfile` to `pwritev2` — **I did not
  check which arms are real implementations and which return ENOSYS.** Lines by area: fs 1,737; task 1,066;
  net 957; ipc 1,530; io_mpx 469; mm 531; sync 173. The memory backend is a `trait BackendOps { map, unmap,
  on_protect, populate, clone_map }` with `enum Backend` dispatching through a `PageTableCursor` and `AxResult`
  [CODE mm/aspace/backend/mod.rs:55-141] — ArceOS `axmm` vocabulary kept after the split. Threads carry Linux's
  glibc contract (`clear_child_tid`, `robust_list_head`) and `ProcessData.heap_top` for `brk` [CODE task/mod.rs:48-239];
  the riscv64 config fixes user space at `0x1000` for 256 GiB, a signal trampoline at `0x6000_1000`, 256 KiB
  kernel stacks [CODE config/riscv64.rs].
- Performance claims: **none** in the README or docs [DOC]; no independent numbers found (§7).
- 2026 history: Feb–Mar 2026 the project was restructured for independence — "merge starry-core & starry-api
  into starry-kernel", "merge axmm", "standalone build", "remove all git dependencies", "don't use arceos as
  submodule", "add clone3 support", "prepare for publish on crates.io" [git log] — after which `main` went
  quiet. Verify the forks (KylinSoft) before assuming the project is dead.
- Community and build [CODE]: 8 authors in the last 12 months (朝倉水希 20 commits, sunhaosheng 5, Mivik,
  guoweikang, ctrlshiftm129 …); the build is a GNU-make system (`make/Makefile`, `make/{platform,features,cargo,
  deps,qemu}.mk`, `make/defconfig.toml`) with three GitHub workflows and `scripts/{test.sh,ci-test.py}`;
  `src/main.rs` + `src/init.sh` form the init user program; rust-toolchain pinned to a nightly
  ("update Rust toolchain to nightly-2026-02-25", 2026-03-04) — so, like Redox's kernel, it depends on nightly.
- **Take**: (1) the *area-backend* abstraction for mmap (CoW / file / shared / linear); (2) evidence that a
  usable Linux syscall layer fits in roughly 10–15 kloc when the hardware layer is provided — a sizing data
  point against Asterinas's much larger implementation; (3) the Rust tty/pty line-discipline. **Skip** as a
  base: inactive on `main`, tiny community, RISC-V-first, VirtIO/framebuffer only.

## 4. Short cards

### 4.1 Tock — capability security through the kernel/capsule/process split

Origin: academic (SOSP'17 paper "Multiprogramming a 64kB Computer Safely and Efficiently"; per GitHub README
"the project is on its 2.x major release", "a published textbook", and a 2025 SOSP retrospective saying it "now
secures roughly 10 million computers" [CLAIM, GitHub README 2026-11-30]). Stars 6.5k, 875 forks, 17,626 commits;
licence Apache-2.0 OR MIT. Kernel model: a Rust kernel plus **capsules** — drivers and services as components
compiled into the privileged image, with type-system-enforced capability grants (a capsule can touch only the
resources it is given) [INFERRED from README "kernel and drivers are written in Rust, giving compile-time
memory and type safety that isolates the kernel from drivers and drivers from each other"]. Untrusted
**processes** run in separate MPU/MPU-peripheral regions with a small system-call table. ABI: its own process
ABI. GUI: none. Maturity: the most widely deployed Rust OS by unit count (embedded). **Take**: the capsule
model is the cleanest existing answer to "how do drivers get exactly the authority they need" — the same
question Redox answers with schemes and Hubris with IDL leases; adopt the *idea* (typed capability handles,
no ambient authority) for the new OS's driver interface. **Skip**: the kernel (Cortex-M/RISC-V embedded,
no MMU processes, no filesystem/GUI). Not cloned; details from README.

### 4.2 Redshirt — WebAssembly programs in ring 0 (compare with Fomos)

Origin: Pierre Krieger (tomaka). 1.4k stars, 29 forks, 950 commits, 65 open issues; **GPL-3.0**; latest
activity not verified (GitHub page showed no date) [GitHub 2026-11-30]. README: "an experiment to build some
kind of operating-system-like environment where executables are all in Wasm", loaded from "a decentralized,
IPFS-style network"; "mostly a personal project" whose author reserves "the right to change anything, including
the licence" [DOC README]. Kernel model: a kernel plus programs that are WASM modules **executed in ring 0** —
safety comes from the WASM sandbox (linear memory + explicit imports), not from hardware privilege rings
[CLAIM reddit.com/r/rust/comments/ekingn — announcement]. Its design document says "we don't make use of any of
the sandboxing measures normally provided by the CPU"; execution uses the `wasmi` interpreter, "roughly ten times
slower than native execution" (wasmtime suggested as the upgrade); messages are sent to an **interface**
identified by a hash rather than to a PID, with zero or one answer per message; listed limitations: **preemption
unsolved**, **memory limits not enforced**, threads experimental because "compilers targeting Wasm assume single
threads" [DOC docs/introduction.md, raw fetch 2026-11-30]. ABI: WASM import/export interfaces; repo has
`interface-wrappers/` for TCP and **windowing** (so a GUI API existed), `programs/`, `kernel/`,
`kernel-standalone-builder` (x86_64-multiboot2) [DOC README tree]. Maturity: prototype. **Comparison with
Fomos**: both replace the hardware privilege boundary with a software sandbox so that "system calls" become
cheap function calls and crashes are contained; the price is interpreter/JIT overhead and a non-native ABI, so
running existing Linux binaries is impossible. Redshirt shows the model works end to end; [INFERRED] it also
shows why it stalled — no native code path, no story for GPU drivers. **Take**: the design argument (sandbox-first, ring-0
executables, capability-by-import) as the *opt-in* sandbox for untrusted code in the new OS (Hermit-WASM,
2026, is the same idea revived with wasip1/wasip2). **Skip**: code (GPL-3.0, unmaintained).

### 4.3 maestro — a lean Linux-ABI kernel

Origin: n/v. 3.3k stars, 111 forks, 3,710 commits; **AGPL-3.0**; "Lightweight, Linux-compatible kernel,
written in Rust to leverage the safety of the typesystem" [GitHub 2026-11-30]. Kernel model: monolithic,
Unix-like, x86_64 and x86 (aarch64 planned). ABI: Linux system calls — "Roughly 30% of Linux system calls are
implemented" — plus ext2, SMP, a preemptible scheduler, ELF loading; bash and neofetch run [DOC README].
GUI: none (VGA text mode with partial ANSI). Maturity: "early-stage and unstable", "do not use in production"
[DOC README]. The raw README on the `main` branch returned 404 to my fetch, so all of the above comes from the
rendered GitHub page; no source was read. What it contributes to the synthesis is a third independent data point,
beside Asterinas and Starry, on the **cost curve of Linux-ABI compatibility**: a 30 %-implemented syscall surface
already yields a bash shell in a VM; the remainder (terminals, poll/epoll semantics, signals, robust futexes,
pidfd, mount, io_uring) is what Starry's 211-arm dispatcher and Asterinas's far larger code base pay for, and it
is where a new OS should expect its compatibility budget to go. Its x86 (32-bit) support and planned aarch64 are
the only unusual choices. **Take**: nothing directly — the AGPL-3.0 licence rules out reuse in a permissively
licensed stack and would deter product use; no GUI, no packaging, no libc of its own. **Skip**.

### 4.4 MOROS — Plan 9 / Unix-flavoured hobby OS with a complete small userland

Origin: Vincent Ollivier; grew out of Philipp Oppermann's "Writing an OS in Rust". 1.1k stars, 46 forks, 901
commits; **MIT**. Kernel model: monolithic, x86_64 ("computers from around 2005 to 2020", i586/i686 in
progress). ABI: its own (not POSIX). Features [DOC README]: "Processes with isolated address spaces and demand
paging"; "Custom filesystem with bitmap allocation, linked blocks, block caching, and support for files,
directories, and device nodes"; "AC97 and SB16 sound cards"; NICs "Intel PRO/1000, RTL8139, and AMD PCNET";
networking (DHCP/IP/TCP/UDP/DNS/HTTP) "(using smoltcp)" — one more vote for smoltcp as the convergent Rust
network stack; PCI, ATA PIO, ACPI shutdown, RTC with user-space NTP synchronisation; a shell, **a Lisp
interpreter**, a text editor, an assembler, file and network commands, games including DOOM; "VGA text mode and
320x200 graphics buffer"; a `make test` suite run under QEMU; no USB driver. GUI: no desktop. Maturity: hobby,
maintained ("currently being refactored to support the i686 architecture").
**Take**: as a compact, readable, tested example of a self-contained OS with its own idioms (closer to Plan 9
than to POSIX) — useful when deciding *not* to inherit POSIX, and as proof that one person can hold kernel, FS,
network, shell and Lisp in one MIT-licensed tree; nothing to reuse directly (it uses the same ecosystem crates
any new kernel would use). **Skip**.

### 4.5 QuiltOS — "language-based OS" (historical)

Origin: fork of ryanra/RustOS. 89 stars, 6 forks, 187 commits; Apache-2.0 OR MIT. Requires **rustc 0.12.0**
(pre-1.0) [DOC README]. The README still calls the project "RustOS"; the goal is to "Implement the entire Rust
standard library *on bare metal*", with "Paging" dropped because "CPU memory protection is unecessary if you can
only execute safe code" and "Syscalls" dropped because programs can only call what `std` exports; "The issue of
`unsafe` is acknowledged as something to consider later"; the README admits "The current allocator never actually
frees data"; long-term plans were a "modular/secure driver interface, filesystem, network stack, and Port `rustc`
to RustOS" [DOC README, raw fetch 2026-11-30]. Kernel model: everything runs in kernel mode with no paging, syscalls or user mode;
safety is meant to come from Rust alone; goal "run the full Rust standard library on bare metal". ABI: none
(programs link against `std`). GUI: VGA output and basic keyboard; a partial RTL8139 driver. Maturity:
abandoned. **Why it is on the list**: it is the extreme point of the "trust the language" axis — the opposite
end from Redox (hardware isolation for everything) and a predecessor of the idea behind Fomos/Redshirt
(software isolation instead of rings) [INFERRED]. The reason it fails as a general-purpose OS is the same today: `unsafe`, device
DMA, third-party native code and compromised dependencies need a hardware boundary. **Skip**; keep as a
cautionary data point.

### 4.6 Emerald — a dependency-free learning kernel with a custom `std` port

Origin: Amjad50. 13 stars, 715 commits; **MIT**. Kernel model: monolithic x86_64 (Multiboot2 via GRUB, custom
target `x86_64-unknown-emerald`), written "from scratch" with the goal to "learn everything about the kernel
and low level details", avoiding external libraries. ABI: userspace programs are Rust against a **custom `std`
port** ("We have our own target `x86_64-unknown-emerald` which is a custom target for our OS, added to custom
fork of `rustc`"; "We have `emerald_std` which is the main dependency that `std` uses"; the fork is installed into
`extern/toolchain` and linked to rustup as `emerald`); "there is no libc" [DOC README, raw fetch 2026-11-30].
Boot is Multiboot2 → 32-bit protected mode → long mode in assembly; the README does not describe ACPI/APIC/PCI/SMP
or the scheduler. GUI: none (text/serial console). Maturity: learning project, QEMU; nightly CI artifacts; runs a shell and small
Rust apps; "The ISO file can be used to run on other VMs/hardware (not tested)" [DOC README, GitHub page
2026-11-30]; built with `cargo xtask run` from a GRUB ISO plus a virtual FAT directory holding the userspace
binaries. It has no external crates, hence no ecosystem code to reuse.
**Take**: a second, minimal example (with Hermit) of how to port `std` to a new kernel with no libc at all —
relevant if the new OS wants Rust-native programs without a C ABI. **Skip** otherwise.

### 4.7 Lee (Colin Finck) — could not be located

The assignment lists "Lee (Colin Finck)". I could not verify the project from this host: it is not among the
82 repositories on https://github.com/ColinFinck (pages 1 and 2 read 2026-11-30; his Rust-OS related repos
there are `rusty-hermit` (fork, 2020), `uefi-rs` (fork), `ntfs`, `nt-list`, `nt-hive`, and 2026-01 forks of
`rust`, `llvm-project`, `winit`, `nusb`, `hidapi-rs`, `region-rs`, `zerocopy` — consistent with an OS project
using a custom toolchain, winit, USB and HID); `https://github.com/ColinFinck/lee` returns 404; `https://lee.rs/`
is an unrelated parked page; two web searches returned nothing. What I can say with confidence: Colin Finck is a
long-time ReactOS developer and Rust OS developer (`eduOS-rs`, the `ntfs` crate — "usable from firmware level up
to user-mode", 604 stars, updated 2026-01-14) [GitHub/colinfinck.de], so [INFERRED] a project of his would plausibly
target NT/Windows-compatible driver models and x86_64. This is the one assignment item I could not deliver;
I recommend the coordinator ask the author's site directly (https://colinfinck.de) or the Rust OSDev monthly
digest (https://rust-osdev.com) before relying on it. **No take/skip verdict is possible** — see §7. I did
not add an eighth project in its place because nothing more relevant could be verified within the budget; the
searches surfaced candidates worth a follow-up (`open-nexus-OS/open-nexus-OS` — "Capability-based RISC-V OS in
Rust, 'from microkernel to desktop'"; `doublegate/VeridianOS`; `oro-os/oro`; `rudimk/themelios`) [CLAIM from
search-result snippets only, not opened].

## 5. Cross-cutting lessons

Caveat: I did not read Asterinas, Fomos, edos or Theseus. Statements about them below rest on the assignment's
framing ("kernel projects") and on public one-line descriptions; the four dedicated researchers should confirm.

### 5.1 Problems solved here that the four under deep study have not (to my knowledge) solved

| Problem | Who solved it | Evidence |
|---|---|---|
| **A complete userland**: display server, toolkit apps, compilers, interpreters, servers | Redox | Orbital + COSMIC apps, GCC 13, CPython, Node 24, Nginx, OpenSSH, Git, FFmpeg, GIMP, WebKitGTK3 [DOC book/important-programs.html; news 2026-10] |
| **A libc written in Rust** that GCC-targeted C code already compiles against | Redox (`relibc`) | 64 kloc Rust, 143 header modules, 344 tests [CODE] |
| **Packaging**: signed, content-addressed, delta-updating packages + recipe-based cross-build system | Redox (`pkgar` + Cookbook) | [DOC book/package-management.html] |
| **A checksummed, encrypted, CoW filesystem as a library** | Redox (`redoxfs`) | 11.5 kloc, MIT, runs on Linux via FUSE [CODE] |
| **Driver breadth on PC hardware** (AHCI, NVMe, IDE, xHCI, Intel/Realtek NICs, HD Audio, framebuffer, USB HID) | Redox; Hermit for VirtIO (split + packed) | [DOC drivers README; CODE hermit src/drivers] |
| **Fault tolerance as an explicit design**: supervisor task, generation-stamped task identity, restart with recorded fault | Hubris | [DOC doc/guide/supervision.adoc, doc/ipc.adoc] |
| **Boot resilience** (system keeps booting when a driver dies) | Redox | "allowing boot to continue even if certain important drivers exited or became blocked" [DOC news 2026-04] |
| **An upstream Rust `std` port** and C/C++ story | Hermit (`*-unknown-hermit`, newlib); Emerald (custom `std`, no libc) | [DOC README] |
| **Measurement discipline in CI** (startup, TCP bw/latency, alloc, mutex, fs) | Hermit; Redox (kernel profiler `kprof`, "acid" A/B runs) | [CODE benches/, .github/benchmarks/; DOC book/performance.html] |
| **Real-hardware bring-up loops** | Redox (laptops booting; System76 Galago Pro since 2019) | [DOC news 2019-11, 2026-08] |
| **Running a Linux distribution's userland incl. X11 and `apk` on a small Rust kernel** | Starry | [DOC docs/x11.md; git log] |

### 5.2 What the four under deep study did that these projects did not (for the synthesis to weigh)

[INFERRED — not verified by me] Asterinas: a production-oriented Linux-ABI kernel with a sound, small TCB
("framekernel", arXiv 2506.03876) and far wider syscall coverage than Starry. Theseus: intralingual design and
runtime-safe module/state transfer, which none of the projects here attempt (Redox's kernel is conventional Rust
with a lattice of locks). Fomos: the mature successor of Redshirt's idea — WASm-sandboxed *processes* with
native-code compatibility. None of these have (per public material) a desktop-class userland; Redox does.

### 5.3 Ideas that recur independently (evidence of convergence)

1. **Everything-is-a-capability-handle resource model.** Redox schemes (fd = scheme × number), Hubris
   descriptors + IDL leases (`sys/kern/src/descs.rs`), Tock capsules with explicit grants, Plan 9. Four
   independent designs converge on "open a handle, operate on the handle, no ambient authority".
2. **Drivers as isolated server tasks** with a narrow typed interface: Redox (scheme daemons), Hubris
   (`*-server` crates generated from IDL). The driver interface is a *protocol*, not a function table.
3. **`smoltcp` as the TCP/IP stack of Rust OSes**: Hermit [CODE Cargo features `smoltcp`], ArceOS, RuxOS,
   MOROS [DOC READMEs]. (Redox wrote its own `smolnetd` early; Starry's stack not checked.)
4. **VirtIO first**: Hermit, ArceOS, RuxOS, Starry, Redox (`virtio-{net,blk,gpu,fs,vsock}`) all target VirtIO
   before real devices — and all but Redox stop there.
5. **Linux/POSIX ABI as the compatibility target**: Starry, maestro, Asterinas (binary compat); Redox and
   Hermit (source compat via a libc/std). A new OS that wants existing software will need one of the two.
6. **EEVDF scheduling**: Redox adopted it in 2026 [CODE], following Linux 6.6. The algorithm is now the default
   choice for a fair, latency-aware scheduler.
7. **Tickless one-shot timers + deadline-ordered sleep queues**: Hermit [CODE]; Redox's `time:` scheme timers.
8. **Per-CPU ownership over shared run queues**: Redox (per-CPU `BTreeMap` queue, `try_write` skipping),
   Hermit (per-core `Rc<RefCell<Task>>`), ArceOS ("SMP with per-CPU run queues").
9. **Kernel-as-a-library**: Hermit, ArceOS/RuxOS, QuiltOS (the extreme), and Theseus — four independent arrivals.
10. **Supervision/restart as data**: Hubris; Redox's April-2026 boot resilience; MINIX 3 ancestry.
11. **CoW + checksums in the filesystem** (ZFS ideas, microkernel-sized): RedoxFS; Starry's file-backed CoW
    areas for `mmap`.
12. **WASM as the sandbox for untrusted code** instead of hardware rings: Redshirt (2019–2020), Fomos,
    Hermit-WASM (2026) — the idea returns whenever "fast, safe IPC" is the goal.

## 6. Reuse recommendations

| Component | Project | Licence | What it assumes about the kernel | Portability | Take / skip + why |
|---|---|---|---|---|---|
| `relibc` — POSIX libc in Rust | Redox | MIT | a PAL: fd read/write/openat, mmap, futex, signals, Unix sockets, epoll-like events; process core via `redox-rt` | **medium-high** (two backends exist; a third = `platform/<os>/` + runtime core) | **TAKE** as the POSIX layer or at least the reference implementation; the largest body of tested POSIX semantics in Rust |
| `redox-rt` — fork/exec/signal runtime | Redox | MIT | the `proc:` capability API (Authority/Attr/Regs/Start handles) | low-medium | **TAKE the design** (process control as handles); port the code only if that API is adopted |
| `redoxfs` — CoW, encrypted, checksummed FS | Redox | MIT | a 4 KiB-block device; **ordered/flushable writes** (not currently requested — add a barrier); errno from `redox_syscall` | **high** (3-method `Disk` trait; already on Linux via FUSE; `no_std` core) | **TAKE** as root-FS library after adding a pre-header flush and tests for power-loss ordering |
| `pkgar` format + package manager | Redox | MIT | files, BLAKE3, NaCl signatures | high | **TAKE** the format (signed header, per-entry hashes, delta by hash); repository format is unfinished |
| Scheme/capability resource model (design) | Redox kernel | MIT | — | design | **TAKE**: `openat`-relative routing to the scheme that owns the fd; ~25 syscalls + one typed `call`; no name resolution in the kernel |
| Lock-ordering lattice `sync/ordered.rs` | Redox kernel | MIT | `no_std` | high (713 lines) | **TAKE**, with the lesson that a lattice does not replace per-CPU design (four deadlock fixes in 2026) |
| `rmm` page-table crate | Redox kernel | MIT | x86_64 / aarch64 / riscv64 page tables, `Arch` trait, emulated arch for tests | medium | **MAYBE** — compare with the ecosystem crates the Rust-crates researcher covers; the emulated-arch test idea is worth copying |
| Frame allocator (`memory/mod.rs`) | Redox kernel | MIT | per-NUMA-section free lists + refcounted `PageInfo` | medium | **MAYBE** — reference for NUMA-aware allocation; tied to kernel types |
| Kernel heap: fixed 1 MiB linked-list allocator | Redox kernel | MIT | none | high | **REFERENCE only** — existence proof, not a design to copy for a desktop kernel |
| Drivers `nvmed`, `ahcid`, `xhcid`, `e1000d`, `rtl8168d`, `ihdad` | Redox `drivers` | MIT | Redox syscalls (`irq:`, `memory:`, PCI via `pcid`), `redox-scheme` | low-medium | **REFERENCE** for register-level sequences; skip code (tied to the scheme API; canonical repo now GitLab only) |
| `smolnetd` userspace network stack | Redox | MIT | Redox schemes | low | **SKIP** — use `smoltcp`, the convergent choice |
| Orbital display server + orbclient | Redox | MIT | `display:` scheme, framebuffer via `fmap` | low | **SKIP** (software-rendered stacking WM) — but keep its "display = mmap-able framebuffer + event scheme" as the minimal display protocol |
| Mesa/SDL/winit on a non-Linux OS | Redox ports | (upstream licences) | EGL + `liborbital` | medium | **NOTE**: proves Mesa's software path is portable to a new OS with a small EGL window-system layer |
| `libcosmic` | pop-os | MPL-2.0 | `winit` or Wayland backend; iced; wgpu or softbuffer | high (already on Redox via winit) | **HAND TO GUI RESEARCHER** — a Rust toolkit with real apps that already runs on a Rust microkernel |
| VirtIO core: PCI/MMIO transports, split + packed virtqueues | Hermit | MIT OR Apache-2.0 | PCI config access, DMA-capable memory, IRQs | high | **TAKE** as reference or direct reuse |
| Tickless timer + deadline-ordered blocked queue; per-core `Rc/RefCell` tasks | Hermit | MIT OR Apache-2.0 | per-CPU timer | medium-high | **TAKE** the pattern |
| `std` port pattern (`hermit-abi`, `hermit-builtins`) | Hermit | MIT OR Apache-2.0 | a rustc target JSON/custom target | high (design) | **TAKE** the pattern for the new OS's own `std` target |
| In-kernel async executor for devices/net | Hermit | MIT OR Apache-2.0 | `alloc`, interrupt hooks | medium | **MAYBE** — good fit for VirtIO; evaluate against a simpler io_uring-style ring (Redox's "ring buffers" work, Oct 2026) |
| Benchmark harnesses (`rust-tcp-io-perf`, `startup_benchmark`, mutex, alloc) | Hermit | MIT OR Apache-2.0 | none (user-space programs) | high | **TAKE** as the no-degradation gate's templates |
| Supervision pattern (supervisor task, fault notification, generation-stamped identity, El Jefe) | Hubris | MPL-2.0 | a task table, notifications, `read_task_state` | medium (design) | **TAKE** the design for driver/service restart |
| Idol IDL + stub generator | Hubris | MPL-2.0 | synchronous rendezvous + leases, Hubris ABI | low-medium | **MAYBE** — adopt the IDL idea; the generator is tied to Hubris |
| Heap-free kernel core + host arch port for unit tests | Hubris | MPL-2.0 | arch trait | high (practice) | **TAKE** the practice: keep the kernel core allocation-free where possible and test it on the host |
| Crate decomposition (`hal/alloc/mm/task/fs/net/display` + `std` facade) | ArceOS | Apache-2.0 (+ mixed) | — | design | **TAKE** the boundaries; skip code (WIP, licence mix) |
| Per-CPU run queues (vs RuxOS's single queue) | ArceOS | Apache-2.0 | per-CPU data | design | **TAKE** the choice for a desktop kernel |
| Area backends for `mmap` (CoW / file / shared / linear) | Starry | Apache-2.0 | Linux mmap semantics | medium | **TAKE** as reference |
| tty/pty with line discipline, termios, jobs | Starry | Apache-2.0 | Linux termios semantics | medium | **TAKE** as reference |
| Capsule/grant capability model | Tock | Apache-2.0 OR MIT | embedded, no MMU | design only | **TAKE** the idea for driver authority: typed handles, no ambient authority |
| WASM-in-ring-0 executables | Redshirt | GPL-3.0 | `wasmi` interpreter | low | **SKIP** code; **KEEP** the design argument for an opt-in sandbox (use a modern runtime instead) |
| Linux kernels `maestro` | maestro | AGPL-3.0 | — | low | **SKIP** (licence, 30 % syscalls) |
| `ntfs` crate (by Colin Finck) | ColinFinck/ntfs | (n/v) | none; "usable from firmware level up to user-mode" | high | **HAND TO CRATES RESEARCHER** if NTFS interchange is wanted (604 stars, updated 2026-01) |

## 7. Not verified

1. **Redox boot time** — no number in any source read (book, news 2015–2026). Not measured (no QEMU, no builds).
2. **Independent Redox performance numbers** — none found; all figures in §2.9 are author claims with unstated
   hardware. IPC latency of schemes is unknown beyond the kernel comment "more than 3% of base IPC overhead".
3. **`cosmic-comp` on Redox** — no evidence found; only COSMIC *applications* through winit are documented.
4. **Redox drivers' current home** — the GitHub mirror `redox-os/drivers` was archived 2026-04-28; the GitLab
   canonical repo and its post-April 2026 contents could not be fetched (timeouts/404). The Intel GPU driver
   and the "graphics API migration to Linux DRM API" (Oct 2026) are undocumented in what I could read.
5. **RedoxFS power-loss safety on Redox** — I verified the absence of a flush barrier in the library; I did not
   read Redox's `ahcid`/`nvmed` to see whether ordering is provided below it. No crash-consistency test
   (e.g. crash-only / ALICE-style) was found in the repo.
6. **Rust target tier** of `x86_64-unknown-hermit` / `aarch64-unknown-hermit` / `riscv64-unknown-hermit` — the
   README builds them with `-Zbuild-std`, but I did not open the rustc platform-support page.
7. **Hermit work stealing / task migration** — none found by grep; not proven absent (spawn placement not read).
8. **ArceOS and RuxOS** — not cloned; first-commit dates, latest activity and source structure unverified;
   "relation to Asterinas" is an inference.
9. **Tock internals** (grant/capsule mechanics, process ABI) — README-level only; origin attribution from memory.
10. **First-commit dates and latest activity** for maestro, MOROS, QuiltOS, Emerald, Redshirt, Tock — not read.
11. **Lee (Colin Finck)** — not located; no facts verified.
12. **Starry** — performance claims: none found; whether a KylinSoft fork is active was not checked; x86_64
    status beyond "work in progress" unknown.
13. **Hubris in production at Oxide** — inferred from the presence of product-named crates; not confirmed by a
    statement I read. RISC-V support not verified.
14. **The four deep-study projects** — not read by me; §5.2 is inferred from public descriptions.
15. **Redox package count** — the package server index (static.redox-os.org) timed out; not counted.
16. **Redox hardware compatibility list** (HARDWARE.md) — not read; "boots on real laptops" rests on news posts.
17. **GitHub API** — not used (0 of 4 calls); star counts are the rounded figures GitHub pages render.
18. **`doc.redox-os.org` currency** — the book says it may be outdated and its kernel-scheme list disagrees with
   the code (it lists `namespace`/`user`/`itimer` schemes; the code has no namespace resolver).
19. Which Mesa rasterizer Redox's "Mesa3D (OpenGL and EGL)" uses — not verified.
20. All numbers were obtained by reading; **nothing was built, run or timed**.

## 8. Sources

### Clones (read-only; `git clone --filter=blob:none` into /var/tmp/os-research/repos/)
- redox-os/kernel → `b1-redox-kernel` @ 8d5f77538b42d4468da5e821b373ac9df512e393 (2026-11-27); files read:
  README.md, Cargo.toml, src/main.rs, src/startup/mod.rs, src/scheme/{mod,serio}.rs, src/scheme/proc.rs,
  src/syscall/{mod,fs}.rs, src/syscall/number.rs, src/context/switch.rs (lines 505-694), src/sync/ordered.rs,
  src/allocator/mod.rs, src/memory/mod.rs (outline), rmm/README.md, rmm/src/allocator/frame/*, syscall/src/*,
  targets/, linkers/, .gitmodules; `git log` 2025-11..2026-11.
- redox-os/relibc → `b1-relibc` @ fb9c8eb0a7d1cccffa6ba0e541f08e0113091e3a (2026-11-28); README.md, LICENSE,
  Cargo.toml, `git ls-files` of src/, src/header, src/platform, tests/, redox-rt/; log since 2026-09.
- redox-os/redoxfs → `b1-redoxfs` @ c2d3d048a3dfb873c666f2e22fa0bf2c987b774f (2026-11-28); README.md, Cargo.toml,
  LICENSE, src/lib.rs, src/header.rs, src/filesystem.rs (34-113), src/transaction.rs (90-323, grep), src/disk/{mod,file}.rs,
  src/mount/fuse.rs (268-342), src/{htree,tree}.rs (head), src/key.rs (grep), src/tests.rs, tests/tests.rs,
  fuzz/fuzz_targets/fuse_fuzz_target.rs; git log.
- oxidecomputer/hubris → `b1-hubris` @ 969bac2bf47c98710842eb232fdd4a9c54e7dd7f (2026-11-20); README.mkdn,
  LICENSE.txt, `git ls-files` (top level, drv/, sys/, doc/), doc/tasks.adoc, doc/ipc.adoc,
  doc/guide/supervision.adoc (grep), sys/kern/src/* (grep).
- hermit-os/kernel → `b1-hermit-kernel` @ 5c4c3c8c5d30a816b258412c5617d872c3951037 (2026-11-27); README.md,
  Cargo.toml (features), `git ls-files`, src/scheduler/task/mod.rs (grep), src/drivers/* (listing),
  examples/hermit-wasm/README.md, tests/measure_startup_time.rs, benches/ (listing), LICENSE-MIT, LICENSE-APACHE.
- Starry-OS/Starry → `b1-starry` @ 2e075accf4fb0aefdd1d252ebd9ccf29727d9923 (2026-03-09); README.md, NOTICE,
  LICENSE, docs/x11.md, `git ls-files kernel/src`, git log.

### Web (all fetched 2026-11-30 UTC)
- https://github.com/redox-os/redox (stars, forks, watchers, commits, licence, "Mirror of gitlab.redox-os.org")
- https://github.com/redox-os/drivers (archived 2026-04-28; driver table)
- https://github.com/pop-os/libcosmic (stars, licence, features)
- https://github.com/hermit-os/kernel ; https://github.com/oxidecomputer/hubris ; https://github.com/Starry-OS/Starry ;
  https://github.com/arceos-org/arceos ; https://github.com/syswonder/ruxos ; https://github.com/tock/tock ;
  https://github.com/maestro-os/maestro ; https://github.com/vinc/moros ; https://github.com/QuiltOS/QuiltOS ;
  https://github.com/Amjad50/Emerald ; https://github.com/tomaka/redshirt ; https://github.com/ColinFinck?tab=repositories
  (pages 1 and 2) ; https://github.com/ColinFinck/lee (404) ; https://github.com/syswift/ruxos (404)
- Redox book: https://doc.redox-os.org/book/ , /book/schemes.html , /book/drivers.html , /book/hardware-support.html ,
  /book/gui.html , /book/important-programs.html , /book/package-management.html , /book/performance.html
- Redox news: https://www.redox-os.org/news/ and https://www.redox-os.org/news/index.xml (full feed); specifically
  this-month-261031 (Oct 2026), this-month-260930, this-month-260831, this-month-260630, this-month-260531,
  this-month-260430, this-month-260331, rsoc-eevdf (2026-08-22), eevdf (2026-05-30), rsoc-dwrr (2026-04-02),
  this-month-251231, this-month-251130 (Wayland/Smallvil), this-month-251031 (hwd), this-month-250930,
  development-priorities-2025-09, this-month-250831, rsoc-2025-fdtbl, this-month-250731, this-month-250531,
  this-month-250131, posix-conformance-testing (2024-12), release-0.9.0 (2024-09), this-month-240831,
  this-month-240531, this-month-240430, this-month-240330, kernel-10 (2024-03), porting-strategy (2024-02),
  development-priorities-2023-09, board-meeting-2023-06-21, rsoc-virtio-2 (2023), io_uring-1..5 (2020),
  pkgar-introduction (2020), focusing-on-rustc (2019), this-year-in-redox-18 (2016)
- Raw READMEs (via raw.githubusercontent.com, fetched 2026-11-30): tomaka/redshirt `docs/introduction.md`;
  vinc/moros `README.md` (branch `trunk`); Amjad50/Emerald `README.md` (branch `master`); arceos-org/arceos
  `README.md`; syswonder/ruxos `README.md`; QuiltOS/QuiltOS `README.md` (branch `master`). Failed (404):
  Amjad50/Emerald on `main`, maestro-os/maestro on `main`.
- https://nlnet.nl/project/RedoxOS-Signals (linked from kernel README; not opened)
- Search results (snippets only, not opened): https://www.reddit.com/r/rust/comments/ekingn/ (Redshirt announcement),
  https://arxiv.org/html/2506.03876v1 (Asterinas), https://github.com/flosse/rust-os-comparison ,
  https://github.com/open-nexus-OS/open-nexus-OS , https://github.com/doublegate/VeridianOS , https://github.com/oro-os/oro ,
  https://github.com/rudimk/themelios , https://github.com/ColinFinck/ntfs
- Attempted, failed: https://gitlab.redox-os.org/redox-os/drivers and /-/raw/main/README.md (404/timeout),
  https://static.redox-os.org/pkg/x86_64/ (timeout), https://lee.rs/ (parked page), doc.redox-os.org/book/windowing-and-graphics.html (reader error)

### Reproducible commands (all run with absolute paths from outside the clones)
```
git -C <repo> rev-parse HEAD ; git -C <repo> log -1 --format=%cI ; git -C <repo> symbolic-ref --short refs/remotes/origin/HEAD
git -C <repo> rev-list --count HEAD ; git -C <repo> rev-list --count --since=2025-11-30 HEAD
git -C <repo> log --format=%ad --date=format:%Y | sort | uniq -c ; git -C <repo> log --reverse --format='%h %aI %an' | head -1
find <repo>/src/<area> -name '*.rs' | xargs cat | wc -l
rg -o "SYS_[A-Z0-9_]+" <kernel>/src/syscall/ | sort -u | wc -l
rg -i "fsync|fdatasync|sync_all|sync_data|barrier|FUA" <redoxfs>/src
rg "extern crate alloc|use alloc|Vec<|Box<" <hubris>/sys/kern/src/*.rs <hubris>/sys/kern/src/arch/arm_m.rs
rg -i "steal|migrat|load balanc" <hermit>/src/scheduler
```

## Appendix A: Clone snapshots

| repo (canonical URL) | dir under /var/tmp/os-research/repos/ | HEAD SHA | HEAD commit date (cI) | default branch | cloned (UTC) | commits total / last 12 m |
|------|-----|----------|-------------|----------------|--------------|------|
| https://github.com/redox-os/kernel | b1-redox-kernel | 8d5f77538b42d4468da5e821b373ac9df512e393 | 2026-11-27T07:02:43-07:00 | master | 14:02:03–14:02:06 | 3415 / 557 |
| https://github.com/redox-os/relibc | b1-relibc | fb9c8eb0a7d1cccffa6ba0e541f08e0113091e3a | 2026-11-28T06:07:19-07:00 | master | 14:02:18–14:02:24 | 5508 / 2375 |
| https://github.com/redox-os/redoxfs | b1-redoxfs | c2d3d048a3dfb873c666f2e22fa0bf2c987b774f | 2026-11-28T06:05:36-07:00 | master | 14:02:18–14:02:24 | 579 / 122 |
| https://github.com/oxidecomputer/hubris | b1-hubris | 969bac2bf47c98710842eb232fdd4a9c54e7dd7f | 2026-11-20T20:08:25+01:00 | master | 14:02:18–14:02:24 | 2456 / 292 |
| https://github.com/hermit-os/kernel (ex rustyhermit/kernel) | b1-hermit-kernel | 5c4c3c8c5d30a816b258412c5617d872c3951037 | 2026-11-27T20:44:58Z | main | 14:02:18–14:02:24 | 13296 / 2294 |
| https://github.com/Starry-OS/Starry ("starry-night" in the assignment) | b1-starry | 2e075accf4fb0aefdd1d252ebd9ccf29727d9923 | 2026-03-09T15:16:29+08:00 | main | 14:03:05–14:03:08 | 647 / 34 |

All six cloned with `git clone --filter=blob:none` (history complete, blobs lazy). Snapshot commands:
`git -C <dir> rev-parse HEAD`, `git -C <dir> log -1 --format=%cI`, `git -C <dir> symbolic-ref --short refs/remotes/origin/HEAD`,
`git -C <dir> rev-list --count HEAD`, `git -C <dir> rev-list --count --since=2025-11-30 HEAD`,
`git -C <dir> log --reverse --format='%h %aI %an' | head -1`.

Root commits (first commit in this repository's history; note relibc's and redoxfs' history predates the 2017 repo split):
kernel b2fe179 2016-08-14 (ticki); relibc 3267409c 2018-03-01 (Jeremy Soller); redoxfs bc2d90f 2016-02-24 (Jeremy Soller);
hubris 02ae83a2 2020-04-01 (Cliff L. Biffle); hermit kernel 1ade5b08 2015-05-09 (Stefan Lankes; the repo was
rustyhermit/kernel, before that part of HermitCore for C); starry e3851ea 2024-07-23 (Yuekai Jia).

---

## Addendum — corrections after independent verification (2026-11-30)

Verification report: [`verify/07-landscape-os.md`](verify/07-landscape-os.md). Thirteen claim
groups were re-checked against the clones and the projects' own sources by a second party:
twelve confirmed in substance, five containing a refuted detail, none wrong in its
conclusions. The line counts were exact to the digit for the Redox kernel, relibc's `src/`,
Hermit and Starry, and relibc's activity figure reproduced exactly. The design claims that
matter most for planning held: RedoxFS writes data blocks and the header that points to them
without a flush, and its FUSE `fsync` is a no-op; Hubris's kernel has no heap and its
supervisor is an ordinary task; ArceOS and RuxOS list interrupt-driven and asynchronous I/O
as TODOs; Redox renders in software only. The corrections:

1. **§2.4, `relibc` answers the open questions.** It has a dynamic linker
   (`src/ld_so/linker.rs`), `dlopen` (`src/header/dlfcn`), descriptor passing (`SCM_RIGHTS`
   in `platform/redox/socket.rs`), epoll, and shared memory through `fmap` and the `shm:`
   scheme (no `memfd_create`). Its tree is 73,076 lines (64,170 in `src/`); it declares 139
   header modules (142 directories).
2. **§2.4 and §2.7, a native compiler on Redox.** GCC builds and runs *on* Redox ("native
   compilation (hosted compiler)"); rustc on Redox is "always crashing"; Clang is cross-only;
   Node is "working" and its recipe sits under `wip/`.
3. **§2.1, the syscall count.** 23 opcodes in total, `SYS_CALL` among them — not 25 plus
   `call`.
4. **§2.2, the kernel heap.** It starts at 1 MiB and grows in 1 MiB steps
   (`linked_list.rs`, `heap.extend`); it is not fixed.
5. **§2.5, RedoxFS's disk interface.** Four methods: `write_at_batched` was added on
   2026-07-30.
6. **§2.8, the LLM rule.** Redox's board barred LLM-generated contributions in March 2026
   (`this-month-260331.md`); the October post records a simplification of that rule, not its
   introduction.
7. **§2.6 and §2.7, graphics.** The "Wayland performance is not adequate" statement is from
   November 2025, not from August–October 2026. The driver graphics API's migration to a
   Linux-DRM-like API *finished* on 2026-09-30. COSMIC applications run on Redox through
   Orbital via `winit` and `orbclient`; Wayland compositors remain in work-in-progress recipes
   (one merged on 2026-11-30).
8. **§3.1, Hermit.** Its drivers are not virtio-only: there are also GEM, RTL8139, loopback,
   UART and PCI drivers. All four of its rustc targets are Tier 3 without host tools.
9. **§3.4, Starry.** 196 dispatch arms and 210 syscall numbers, not 211 arms.
10. **§3.3, licences inverted.** ArceOS is uniformly tri-licensed — `GPL-3.0-or-later OR
    Apache-2.0 OR MulanPSL-2.0`; RuxOS is the mixed one, with a core of `GPL-3.0-or-later OR
    Apache-2.0` across 40 manifests and 16 under MulanPSL-2.0.
11. **§5.3, WebAssembly.** Fomos contains no WebAssembly at all (0 of 67 files; see `02`,
    verification F12). "WASM as the sandbox" recurs in two projects — Redshirt (2019–2020)
    and Hermit's prototype — and in Agave OS, a later Fomos derivative; it is not a
    three-project trend.

Also recorded: the Hubris host port (merged 2026-11-09) runs the whole system on a host; Hubris
supports ARMv8-M only; `redox-os.org` and `gitlab.redox-os.org` were unreachable from this
host, so Redox quotations come from the site and book source repositories, and the names of the
`base` drivers could not be checked.
