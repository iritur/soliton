> **Soliton research dossier — study 03 of 15.** Prepared 2026-11-30 by an automated researcher from primary sources; evidence classes are defined in [00-methodology.md](00-methodology.md) §3.3. Nothing was built or run. Independent verification: [verify/03-edos.md](verify/03-edos.md); any corrections are recorded in the addendum at the end of this file.

# edos (edg-l/edos) — deep study notes

Study date: 2026-11-30 (UTC). Researcher: read-only study; nothing was built or executed.
Evidence tags: [CODE path:symbol] read in source · [DOC url/path] project docs · [PAPER url] · [CLAIM url] author/community statement without independent evidence · [INFERRED] my reasoning.

## Snapshot

| Item | Value |
|------|-------|
| Repository | https://github.com/edg-l/edos |
| Clone path | /var/tmp/os-research/repos/edos |
| Clone type | `git clone --filter=blob:none` (promisor, full history, blobs on demand) |
| Clone time (UTC) | 2026-11-30T14:01:36Z |
| HEAD (full SHA) | 3580f7d406488b3c9f3e6ca41f79c407aec0fba3 |
| HEAD commit date | 2026-09-25T10:00:48+02:00 (66 days before the study date) |
| HEAD subject | `notes: the inflighttest hang, what the stuck guest showed and how to catch it` |
| Default branch | `trunk` (`origin/HEAD -> origin/trunk`); the only branch is `trunk` |
| Commit count on trunk | 1673 (`git -C <repo> rev-list --count HEAD`) |
| Submodules | none (no `.gitmodules`) |
| Related clone | `git clone https://github.com/edg-l/edos_rt` FAILED ("could not read Username" = not publicly reachable); the crate exists on crates.io (53 versions, 0.0.1 2025-09-28 .. 0.0.54 2026-08-18, licence "MIT OR Apache-2.0", 5,096 total downloads) |

## 0. Summary card

edos is a one-person hobby operating system for x86_64 written in Rust, started in August 2025 by Edgar Luque (GitHub `edg-l`). It is a conventional monolithic, SMP, preemptive kernel (Limine/UEFI boot, EEVDF scheduler, demand paging, COW fork, a custom journaling file system called EFS, AHCI/NVMe/USB-xHCI/e1000e/Intel-HDA drivers, an in-kernel TCP/IP stack) whose distinguishing choice is that userspace links a **real Rust `std`** from a fork of rust-lang/rust (custom target `x86_64-unknown-edos`). It boots to a compositing desktop with a terminal, a file manager, a graphical editor, a web browser and an SSH server. Its GUI stack is entirely **CPU-rendered and kernel-mediated**: the kernel owns a window registry and routes input; a userspace compositor (`edos-wm`) reads clients' shared-memory pixel buffers and blits them, clipped to dirty rectangles, into the framebuffer exposed by a virtio-gpu (or Bochs VBE) driver; the toolkit (`edos_render`, ~8k lines) is a small retained widget set drawn with a per-pixel software rasteriser and `fontdue` outline fonts. The engineering culture is unusually disciplined for a hobby project (a global lock-ranking invariant, 36 dated bug post-mortems, CI that boots 21 guest test suites under KVM, a syscall fuzzer, in-kernel strace/profiler) and all published performance numbers are self-measured in QEMU/KVM. Nothing has been verified on real hardware by the project's own account, there is no GPU acceleration, no security boundary (no KPTI/SMAP/ASLR/permissions; any process can map any window's buffer), no accessibility, no text shaping, and the project went quiet after 2026-09-25.

Per-section figures are reproducible with the commands quoted next to them; the two most-quoted: 36 dated post-mortems (`git -C $R ls-files -- doc/bugs | grep -c -E 'bugs/20[0-9]{2}-'`) and 21 guest suites (`awk '/^SUITES = \[/,/^\]/' $R/scripts/guest-check | grep -c '^    ("'`).

| Field | Value | Evidence |
|---|---|---|
| Origin / author | Edgar Luque (`git@edgl.dev`, site edgl.dev / edgarluque.com); commits are stamped +02:00 (CEST) and a crate comment mentions "a Spanish ISO keyboard" (`programs/edos_render/Cargo.toml`) — location otherwise not established; solo — 1,672 of 1,673 commits by two identities of the same person, 1 by dependabot | `git log --format='%an <%ae>'`; [DOC https://github.com/edg-l?tab=repositories] (155 repos) |
| First commit | `01eb489b65f9afa8a2e261b0d946ae0e78a5d5a3` 2025-08-27 "Initial commit" | git |
| Latest commit | `3580f7d406488b3c9f3e6ca41f79c407aec0fba3` 2026-09-25 | git |
| Latest release | `v0.8.0` (2026-08-18, annotated tag `cd46982`; GitHub release "EDOS v0.8.0: the desktop is up in under a second", 18 Aug) published on a separate repo `edg-l/edos-v2` | git tag; [DOC https://github.com/edg-l/edos-v2/releases] |
| Licence | Apache-2.0 (`LICENSE`, root). No `license =` field in any of the 148 `Cargo.toml` files. `edos_rt` on crates.io is "MIT OR Apache-2.0". Third-party assets (Lato, JetBrains Mono fonts) are copied from host distro packages with no licence notice in-tree | `cat LICENSE`; `git grep -n '^license' -- '*Cargo.toml'` → 0; `GNUmakefile:724-735` |
| Repository status | Public, not archived, default branch `trunk`; 2 stars, 0 forks, 1 open issue, 1 watching (2026-11-30) | [DOC https://github.com/edg-l/edos] via WebFetch |
| Governance / funding | None: single maintainer, no CONTRIBUTING/CODE_OF_CONDUCT/security policy, no org, no sponsors found. Bus factor 1 | top-level file listing; GitHub page |
| Stated goals | "A hobby operating system for x86_64, written in Rust. SMP preemptive kernel, its own filesystem, a TCP/IP stack, USB, and a graphical window manager, with userspace programs built against a real Rust `std`." [DOC README.md:6-9]; "QEMU is the development environment; real hardware is the target" [DOC doc/HARDWARE-ROADMAP.md:3-5]; structural novelty over interfacial novelty, scheduler is "the best target" for originality [DOC doc/design/kernel-architecture.md §3.5, §4] | |
| Stated non-goals | WiFi ("out of scope"), suspend/resume, power management, "a real GPU driver (i915, amdgpu). Each is larger than this entire kernel" [DOC doc/HARDWARE-ROADMAP.md:106-107, 141-145]; capability system, abandoning hardware isolation, exokernel restructuring, novel error scheme, formal verification [DOC doc/design/kernel-architecture.md §What to say no to]; virgl rejected | |

## 1. Metrics

All numbers measured on the clone above on 2026-11-30 unless a source is cited. `$R` = `/var/tmp/os-research/repos/edos`.

### 1.1 History

- First commit: `01eb489b65f9afa8a2e261b0d946ae0e78a5d5a3` 2025-08-27T10:36:27+02:00 "Initial commit".
- Latest commit on `trunk`: `3580f7d406488b3c9f3e6ca41f79c407aec0fba3` 2026-09-25.
- Contributors: `Edgar Luque <git@edgl.dev>` 893, `Edgar <git@edgl.dev>` 779 (same person), `dependabot[bot]` 1 (`git -C $R log --format='%an <%ae>' | sort | uniq -c | sort -rn`). **Bus factor = 1.**
- Active days: **80** (`git -C $R log --format='%ad' --date=short | sort -u | wc -l`). Extremely bursty: 101 commits on 2026-08-15, 89 on 2026-08-12, 84 on 2026-08-10 (`git log --format='%ad' --date=short | sort | uniq -c | sort -rn`).
- Tags: `v0.1.0-alpha.1` (2025-09-25) … `v0.2.0` (2026-08-09), `v0.3.0`/`v0.4.0` (2026-08-12), `v0.5.0` … `v0.6.3`, `v0.7.0` (2026-08-15), `v0.7.1`/`v0.7.2` (2026-08-17), `v0.8.0` (2026-08-18); working tags `before_ahci_refactor`, `before_oneshot`, `before_tid_refactor`, `blog_apic`, `edos-toolchain`. Kernel `Cargo.toml` version = 0.8.0. Nine releases were cut in four days (Aug 15–18).
- Development method (documentary signal, [INFERRED]): the tracked docs reference an untracked `CLAUDE.md` as the rulebook and `.claude/plans/*.md` / `.claude/handoff/*.md` as the planning/hand-off mechanism, and "engram (`engram-cli todo list`)" (the author's MCP memory server for coding agents, `engram-mcp` in his repo list) as the issue tracker (`ideas.txt:6,71,143`, `doc/WORKING-NOTES.md:4`, `doc/ROADMAP-CLEANUP.md:31`, `doc/rust-style.md:4`, `doc/PROGRAMS.md:63,74`). Neither `CLAUDE.md` nor `.claude/` is tracked (`git ls-files | grep -i claude` → only `cursor.rs`). So the project is driven through an AI coding-agent harness with a single human owner; commit messages carry no AI attribution (only the dependabot commit has a `Co-Authored-By`).

Commits per quarter (`git -C $R log --format='%aI' | awk '{y=substr($1,1,4); m=substr($1,6,2)+0; q=int((m-1)/3)+1; printf "%s-Q%d\n", y, q}' | sort | uniq -c`):

| Quarter | Commits | Note |
|---|---|---|
| 2025-Q3 | 383 | project start (Aug 27 – Sep 30; 364 in Sep 2025) |
| 2025-Q4 | 27 | 18 in Oct, 9 in Nov+Dec |
| 2026-Q1 | 18 | all in January; nothing Feb–Mar |
| 2026-Q2 | 467 | 458 in April, 9 in May, 0 in June |
| 2026-Q3 | 778 | 765 in Aug, 13 in Sep (last on Sep 25) |
| 2026-Q4 | 0 | none as of 2026-11-30 |

### 1.2 Size

LOC by extension (`git -C $R ls-files -- "*.<ext>" | sed "s|^|$R/|" | tr '\n' '\0' | xargs -0 wc -l | tail -1`):

| Ext | Files | Lines |
|---|---|---|
| `.rs` | 479 | 162,121 |
| `.md` | 74 | 21,006 |
| scripts without extension (`scripts/*`) | 20 | 4,816 |
| `.toml` | 154 | 1,726 |
| `.py` | 5 | 637 |
| `.txt` | 2 | 634 |
| `.c` | 3 | 474 |
| `.h` | 1 | 160 |
| `.gdb` | 1 | 151 |
| Makefiles (root, programs, kernel, libgloss) | 4 | 991 |
| `.ld` | 1 | 63 |

Tracked size by top-level directory (`git -C $R ls-tree -r -l HEAD`, bytes): kernel 3,061,579 (198 files); programs 2,533,889 (382); doc 1,020,690 (73); tools 289,145 (39); scripts 183,147 (26); libs 153,939 (37); root files 123,525 (9); assets 20,388; .github 19,028. Total 776 files, 7,406,014 bytes.

Rust lines by area: kernel 79,764 (190 files); programs 71,097; tools 7,520; libs 3,740.
Kernel by subsystem (lines): fs 20,486; drivers 19,549 (57 files); thread 11,467 (incl. `sched_test.rs`); syscalls 10,543; memory 4,172; net 2,849; graphics 1,320; window 1,242; util 1,120; loader 1,054; debug 972; allocator 745; interrupts 704; main.rs 657; timer 486; acpi 456; profile 420; smp 268; boot 253; power 213; logs 204; gdt 136; serial 95; cmdline 44.

Largest program crates (lines): edos-web 9,192 (browser; `css.rs` 4,596); edos_render 7,948 (GUI toolkit); edos_lib 4,437; edos-sh 4,008; edos-wm 3,439; edos-edit 3,354; fsbench 2,168; edos-files 2,151; sshd 2,046; grab 1,625; edos-taskbar 1,388.

GUI-stack line counts: edos_render 7,948; edos-wm 3,439; edos-taskbar 1,388; libs/window-abi 367; kernel/src/window 1,242; kernel/src/graphics 1,320; kernel/src/drivers/virtio 2,084 (gpu.rs + queue.rs + pci.rs) → **≈18,050 lines for the whole display path, of which ≈14,700 is the core (toolkit + compositor + kernel window/graphics)**.

Crates: 148 `Cargo.toml` files tracked; 136 under `programs/` (one cargo workspace, resolver 3); 8 under `libs/`; kernel 1; tools 3. Dependencies: `kernel/Cargo.lock` has 51 packages, 44 third-party (`limine`, `x86_64 =0.15.4`, `acpi`, `raw-cpuid`, `x2apic`, `pc-keyboard`, `crossbeam-queue`, `buddy_system_allocator`, `lru`, `heapless`, `spin`, `bitflags`, `bytemuck`, `thiserror`, `uart_16550`, `pic8259`); `programs/Cargo.lock` has 345 packages (`fontdue`, `noto-sans-mono-bitmap`, `resvg`/`tiny-skia`, `taffy`, `html5ever`, `rustls`, `ring`, `rsa`, `flate2`, `png`, `zune-jpeg`, `image-webp`, `serde`, `libc`) (`grep -c '^name = ' */Cargo.lock`).

### 1.3 Test inventory, safety signals, CI

- `#[test]` functions: programs 138, libs+tools 47, kernel 0 (kernel tests are a hand-rolled in-kernel harness). Distribution is lopsided: edos-web css.rs 85, lookupd dns.rs 16, grab merge.rs 16, edos_http url.rs 14, sshd 7 — **edos_render, edos-wm, edos-taskbar, edos-terminal have zero unit tests** (`rg -c '#\[test\]' $R/programs --glob '*.rs' | sort -t: -k2 -rn`).
- In-kernel scheduler suite: `kernel/src/thread/sched_test.rs` (feature `sched-test`, 39 `test_done(` calls, exits QEMU via `isa-debug-exit` port 0xf4), run in CI under KVM (`make test AUDIODEV=none`, 10–12 s warm).
- Guest suites: `scripts/guest-check` boots the ISO once and runs **21** suites by exit code (iotest ×2, mmaptest, forktest, socktest, sigtest, killtest, threadtest, fputest, vectest, stdtest, exectest, auxvtest, lockordertest, inflighttest, lookuptest, pitest, evicttest, texttest, fbtest, filetest; `awk '/^SUITES = \[/,/^\]/' scripts/guest-check | grep -c '^    ("'`), 71–84 s warm [DOC doc/WORKING-NOTES.md:106-122].
- Other gates: `scripts/host-tests` (host `cargo test` for edos_http, grab, sshd, intrusive_list, efs-common, window-abi, grab-index + `rustc --test` on css.rs and dns.rs), `scripts/nvme-check` (five boots), `ssh-check`, `recovery-check`, `orphan-check`, `profile-check`, `fs-regression`, `window-lock-soak`, `wedge-probe`; `programs/syscallfuzz` (found two kernel panics, both fixed [DOC doc/PROGRAMS.md:85-89]).
- CI (`.github/workflows/ci.yml`, 270 lines; on push to `trunk` and PRs; `ubuntu-24.04`): six jobs — `kernel` (fmt, `make check` every feature one at a time, clippy `-D warnings`), `host tests`, `host tools` (efs-mkfs/fsck tests), `userspace` (fmt, build with the forked toolchain, clippy `-D warnings`), `in-kernel suite` (KVM), `guest suites` (KVM; also records image sizes and posts size deltas on PRs). Plus `toolchain.yml` (builds the Rust fork and publishes `edos-toolchain-*.tar.zst`), `iso.yml` (manual ISO artifact), `dependabot.yml`.
- Safety: kernel has 878 lines containing `unsafe`, 729 `unsafe {` blocks, 71 `unsafe fn` defs, ~2,590 `fn` defs (`rg -c '\bunsafe\b' $R/kernel/src | awk -F: '{s+=$2} END {print s}'` etc.); `clippy::undocumented_unsafe_blocks = "deny"` in `kernel/Cargo.toml` and every block I read carries a `// SAFETY:` comment (verified in window/*.rs, graphics/mod.rs, drivers/mod.rs, memory/mod.rs, main.rs). Kernel also has 84 `.unwrap()`, 85 `.expect(`, 35 `panic!(` and 0 `todo!/unimplemented!` (rg counts). programs: 229 lines with `unsafe`, 14 of them in `edos_render/src/window.rs` (raw syscall stubs and shm pointer casts).

## 2. Architecture

All paths relative to the clone root; statements are [CODE] unless tagged otherwise.

### 2.1 Kernel model & privilege structure (critical)

- **Monolithic, single address space, `no_std` Rust 2024, x86_64 only.** One crate `edos-kernel` (`kernel/Cargo.toml`, version 0.8.0, target `x86_64-unknown-none`, nightly `nightly-2026-03-06` pinned in `kernel/rust-toolchain.toml`; `aarch64`/`riscv64`/`loongarch64` targets are commented out). Modules [CODE kernel/src/main.rs:41-68]: `acpi, allocator, apic, boot, cmdline, debug, drivers, fs, gdt, graphics, interrupts, loader, logs, memory, net, power, profile, serial, smp, syscalls, thread, timer, util, window`.
- **No loadable modules, no driver isolation, no user-space drivers.** All drivers are compiled in; `drivers::init_drivers()` probes in a hard-coded order [CODE kernel/src/drivers/mod.rs:89-119].
- **No intra-kernel privilege boundary.** The project's own design doc: "It is a monolith with a large unsafe surface … Rust is used as a better C here, not as an isolation mechanism: there is no intra-kernel privilege boundary, and a bug in the HDA driver can corrupt the journal" [DOC doc/design/kernel-architecture.md §1.3], which also compares itself unfavourably with Asterinas's framekernel (14.0% TCB).
- **User/kernel boundary:** `SYSCALL`/`SYSRET` with Linux's register convention (`rdi, rsi, rdx, r10, r8, r9`), negated errno in POSIX/Linux numbering, SysV initial stack with a real auxv (`AT_PHDR/AT_PHENT/AT_PHNUM/AT_PAGESZ/AT_BASE/AT_ENTRY/AT_SECURE/AT_RANDOM/AT_EXECFN`) [CODE kernel/src/syscalls/mod.rs:168 `setup_syscall`, :204 `syscall_entry`, :648 `syscall_handler`; DOC doc/design/dynamic-linking-and-libc.md §1.2]. Note `thread.rs:999` enters `_start` as a SysV *function* (`rdi=argc, rsi=argv, rdx=envp`), not via `[rsp]`. Limine higher-half direct map at `0xffff_8000_0000_0000`; `USER_STACK_TOP = 0x0000_7000_0000_0000`, 8 MiB user stacks [CODE kernel/src/memory/mod.rs:52-54].
- **Security posture is essentially nil (trusted single-user model).** Verified absent in `kernel/src`: KPTI/PTI (0 matches for `kpti|page.table.isolation`), SMAP/SMEP enablement (only reported in `/proc/cpuinfo`), ASLR/KASLR (0), `setuid` (0), `chroot` (0), permission checks on file open (modes are fixed at creation: 0644/0755/0777 in `fs/efs/mod.rs:2445-2552`; `chmod`/`chown` do not exist [DOC doc/PROGRAMS.md:74]). NX is set on stacks and some mappings. **Concrete finding:** `sys_shm_map` performs no ownership check (`rg 'owner|pid|EPERM' kernel/src/syscalls/shm.rs` → 0 matches) and `sys_window_list` has no permission check (`kernel/src/syscalls/window.rs:317`), so **any process can enumerate every window (the list entry carries `buffer_shm_id`) and map its pixel buffer read-write**. The design doc is explicit that security is not a goal: capabilities are "the right answer for a system whose selling point is security, and EDOS's is not … Revisit only if EDOS ever wants to run untrusted code" [DOC doc/design/kernel-architecture.md §3.3].
- **Window-management privilege** is the one explicit bit: the kernel starts exactly one process (`bin/edos-init`) and treats it as the "shell"; it may appoint up to 32 other pids (`MAX_SHELL_PIDS`) which may then move/resize/minimise/focus windows they do not own, send them synthetic events and claim global key chords [CODE kernel/src/window/shell.rs, kernel/src/window/grab.rs, kernel/src/syscalls/window.rs:132-150, 436-548]. Grants die with the process.
- **Process model: spawn-first.** `SYS_SPAWN`/`SYS_SPAWN2` (a `posix_spawn`-shaped struct with path/argv/envp/3 fds), `execve`, COW `fork` and `clone`, process groups, sessions, PTYs, signals with sigframes, futexes [CODE kernel/src/syscalls/mod.rs:1533 `do_spawn`, :1826 `sys_spawn2`, :1932 `sys_execve`, :2216 `sys_clone`, :2455 `sys_fork`]. Author's count: "34 `spawn` call sites against 16 `fork` sites, and 13 of the 16 are in tests" [DOC doc/design/kernel-architecture.md §1.1]; `fork` was deliberately kept (§3.2). No hard links, no file permissions.

### 2.2 Boot path

[CODE kernel/src/main.rs:68 `init`, :126 `main`, :481 `mount_system_fs`; kernel/src/boot.rs; limine.conf]

1. **Limine** boot protocol (UEFI, base revision 6, `limine = "0.6"`) hands over framebuffer (UEFI GOP), memory map, HHDM offset, RSDP, MP info, cmdline, and **modules** — the live root filesystem image `live-root.img` is a Limine module served from RAM. `limine.conf` requests `resolution: 1280x800` and boots `kernel_path: boot():/boot/kernel` with `root=UUID=… rootfstype=efs` (or `root=live`).
2. `init()`: RTC → bitmap frame allocator → kernel heap (per-CPU caches over buddy) → ACPI → GDT → IDT → APIC → HPET → TSC calibration (`init_monotonic_clock`, `init_wall_clock`) → kernel mappings global + PGE → `smp::init()` → `setup_syscall()` MSRs.
3. `main()`: scheduler + reaper → evict kthread → logging → `BlockPageCache::init` → `drivers::init_drivers()` (hpet, fpu, pci, ahci, nvme, ramdisk, usb, e1000e, hda, graphics, tty, random, null, PS/2 + keyboard/mouse kthreads) → alias check → writeback and journal-committer kthreads → `fs::init()` → `window::init()` (registry + `window-input` routing kthread) → `system-mount` kthread.
4. `mount_system_fs`: enumerate GPT partitions, pick root by `root=`, mount **EFS** (or memfs if none), devfs at `/dev`, procfs at `/proc`, memfs at `/tmp`; "There is no fstab". Then spawn exactly one user process, `bin/edos-init`, and record its pid.
5. `edos-init` (userspace) is the session supervisor: it spawns/reaps/restarts `edos-wm`, `edos-taskbar`, `edos-terminal` (restart `OnFailure` with backoff), `sshd` (only with `/etc/sshd.conf`), `lookupd`, reading optional overrides from `/etc/services` [CODE programs/edos-init/src/service.rs:168-190, main.rs:30,158]. So "session policy lives in userspace rather than in the kernel" [DOC README.md:42-46].

### 2.3 Execution model (critical)

[CODE kernel/src/thread/runqueue.rs:1-150, scheduler.rs, kernel/src/timer.rs, kernel/src/smp.rs; DOC doc/SCHED-ROADMAP.md]

- **SMP preemptive kernel.** Per-CPU `Scheduler` instances (`SCHEDULERS: RwLock<LinearMap<u32, &Scheduler, 128>>` keyed by LAPIC id, up to 128 CPUs), per-CPU run queues with work stealing, idle loop woken by IPI.
- **Scheduler policy = EEVDF** (Earliest Eligible Virtual Deadline First, Linux's policy since 6.6), written from scratch for small queues: "A runqueue here holds single digits … so this scans a single unsorted list and recomputes `V` in the same pass" [CODE kernel/src/thread/runqueue.rs:33-41]. 16 priority levels mapped to weights at 1.25x per step (215…6104, a 28x span), `NICE_0_WEIGHT = 1024`, `DEFAULT_PRIORITY = 7`, `BASE_SLICE = 1 ms` (a per-thread request), `LATENCY_SLICE = 250 us` for interrupt-priority wakes, `MIN_SLICE = 250 us`; lag (service owed) survives a sleep; `sched_setattr`/`sched_getattr` let a thread ask for a shorter slice to run sooner.
- **Blocking primitives** [CODE kernel/src/thread/]: `BlockingMutex` with priority inheritance ("lends now"), blocking `RwLock` (no PI yet), `WaitQueue`, `Mailbox`, `broadcast::Subscriber`, pipes and PTYs (bounded at 64 KiB), futexes, signals, `thread_park_while`, preempt-aware spinlocks (`PreemptSpinlock`, `PreemptRwLock`) and IRQ spinlocks.
- **Lock discipline is the project's signature invariant** [DOC doc/invariants/lock-order.md, 718 lines; 53 `RANK_*` constants in `kernel/src/debug/lock_order.rs`]: every lock has a numeric rank, `ranked_lock!/ranked_read!/ranked_write!` push the rank on a per-thread stack and panic on inversion; features `lock-order-self-test` / `lock-order-self-test-inversion` prove the detector fires. `doc/invariants/drop-contract.md` is the second rule (what may run inside a `Drop`).
- **Timer**: HPET-anchored TSC; a one-shot APIC timer armed for whichever comes first (slice deadline / next sleeper). Arming costs ~1 us under a hypervisor, which is why sub-millisecond quanta were rejected [CODE kernel/src/thread/runqueue.rs:87-91].
- **Known open bugs at HEAD** [DOC doc/WORKING-NOTES.md:7-103]: (a) NVMe "hostile boot" wedges ~1 in 10 (all CPUs halted); (b) `inflighttest` can hang a reader on a page fill that already finished (lost wakeup) — intermittent in `make guest-check`.

### 2.4 Memory management (critical)

[CODE kernel/src/memory/{mod,frame_allocator,mapper,fault,cow,vma,valloc,tlb,shared,frame_drop,pat}.rs, kernel/src/allocator.rs]

- **Physical:** one global **bitmap frame allocator** with a `u16` refcount per frame (for COW/shared pages) [CODE kernel/src/memory/frame_allocator.rs:1-60]; no per-CPU free lists.
- **Kernel heap:** per-CPU size-class caches (8 classes 32…4096 B, ≤16 KiB per class per CPU) over `buddy_system_allocator`; author-measured 17 ns for a 1024-byte and 63 ns for a 4096-byte allocation (`/proc/alloc_bench`) [CODE kernel/src/allocator.rs:33-35].
- **Virtual:** Limine HHDM for all RAM; kernel heap at `0xffff_c000_0000_0000`; `vmalloc` from `0xffff_c000_2000_0000`; separate kernel and user mappers ("two mappers, two ranks"); PAT write-combining for the framebuffer mapping.
- **User memory:** per-process VMAs, demand paging, page-cache-backed file maps, **copy-on-write `fork`** (`cow.rs`), `MAP_SHARED` shm, and **`MAP_PHYSICAL` gated by an allowlist** (`ALLOWED_PHYS_RANGES`, heapless Vec of 8 ranges) — the display range is registered in `graphics::init`, which is how the compositor maps the framebuffer [CODE kernel/src/memory/mod.rs:19-33, kernel/src/graphics/mod.rs:96-99]. TLB shootdown by IPI. No swap, no memory limits/cgroups found.

### 2.5 IPC & ABI (critical)

[CODE kernel/src/syscalls/table.rs, syscalls/mod.rs, libs/syscall-abi, libs/window-abi, syscalls/shm.rs, thread/pipe.rs, thread/mailbox.rs, thread/broadcast.rs]

- **Syscall surface: 124 rows** in one source-of-truth table (`syscall_table!` macro; `sed -n '/macro_rules! syscall_table/,/^syscall_table!(syscall_rows)/p' kernel/src/syscalls/table.rs | grep -c -E '^\s*SYS_[A-Z0-9_]+, "'`), numbers 0…319 with gaps; 123 `const SYS_*: u64` in `kernel/src/syscalls/mod.rs`. The same macro feeds the dispatch `match`, the tracer's argument formatter and `/proc/syscalls` (which `strace` reads) [CODE kernel/src/syscalls/table.rs:1-25].
- **ABI is deliberately Linux-shaped** (errno, `O_*`, `struct stat`, auxv) so a libc and ported C work: "Copy Linux's ABI without embarrassment … spend the originality budget on things a user can feel" [DOC doc/design/kernel-architecture.md §4].
- **Non-Unix syscalls** [CODE kernel/src/syscalls/mod.rs consts]: `spawn` 57, `spawn2` 228, `sched_yield` 282, `sched_setattr/getattr` 314/315, `ping` 249, `netinfo` 250, `getdns`/`setdns` 256/316, kernel `trace_ctl/read` 235/236 and `profile_ctl/read` 318/319 (strace + sampling profiler built in: `syscalls/trace.rs`, `syscalls/profile.rs`), `shm_create/map/unmap/destroy` 215–218 and `shm_size` 231, **12 window syscalls** (`window_create/destroy/set/get/poll/list/send_event` 219–225, `window_damage` 232, `window_grant_shell` 234, `window_wait/present/grab_key` 286–288), `clipboard_get/set` 284/285. The client crate wraps 11 of the 12 (not `grant_shell`) [CODE programs/edos_render/src/window.rs:13-23]. Framebuffer ioctls live on `/dev/fb` (`ioctl` carries an explicit buffer length); `/dev/klog` mirrors the kernel log.
- **IPC mechanisms:** pipes/FIFOs, PTYs, `Mailbox` (kernel threads), broadcast channels (input), `poll`, signals, futexes, **shared memory** (`shm_create/shm_map/shm_size/shm_unmap`, ids are kernel integers, no ownership), and the **window registry** itself (kernel state read through `sys_window_list`). No generic async port/message-passing system; the window protocol is *shared kernel state + syscalls*, not a socket protocol (contrast Wayland). TLS for sshd/HTTPS is user-space `rustls`.
- **Structs that cross the boundary live in small `no_std` crates shared by kernel and userspace:** `libs/window-abi` (367 lines), `libs/syscall-abi` (178), `libs/edos-trace-abi`, `libs/edos-profile-abi`. Rationale [CODE libs/window-abi/src/lib.rs:1-13]: a `#[repr(C)]` struct that drifts on one side "is read at the wrong offsets".

### 2.6 Module & driver model (critical)

[CODE kernel/src/drivers/mod.rs, drivers/block_io.rs, fs/devfs/mod.rs, net/device.rs, net/stack.rs, graphics/mod.rs]

- **No driver framework.** Each driver is a module with an `init()` called in a fixed order from `drivers::init_drivers()`, with hand-written ordering comments ("must be after pci"). There is no device tree binding (a DTB is requested from Limine but not used for enumeration; PCI is enumerated by port I/O `0xCF8/0xCFC` under a lock, `drivers/pci/manager.rs`), no hot-plug, no power management, no driver unload.
- **Character devices:** `trait DevFsDevice { read / read_to_user / write / ioctl … }` registered with `devfs::register_device_str(path, Arc<dyn DevFsDevice>)` [CODE kernel/src/fs/devfs/mod.rs:62, :469]. Registered nodes: `/fb`, `/mouse`, `/kbd`, `/dsp` (Intel HDA), `/random`, `/null`, `/tty0`, `/klog`, plus block nodes from `devfs/block.rs` and a test-only `/journal-ctl`.
- **Block devices:** `trait AsyncBlockDevice` with completion handles (`Arc<BlockIoHandle>`), cancellation (`CancellableOp`), a documented DMA buffer-lifetime contract, and a registry keyed by numeric device id (ramdisk 2000, NVMe `3000 + controller*64 + (nsid-1)`) [CODE kernel/src/drivers/block_io.rs:1-70; DOC doc/HARDWARE-ROADMAP.md §1]. Filesystems talk to `fs::BlockDevice { device_id }` through the global `BlockPageCache` [CODE kernel/src/fs/block_device.rs]. Adding a block driver = implement the trait, register, add an `init()` line.
- **Network:** `trait NetDevice { send, mac_address, link_up }` exists but is dead code; the stack holds the concrete driver: `pub nic: E1000e` [CODE kernel/src/net/stack.rs:5-7, :67; net/device.rs:1-3 "e1000e is the only implementor so far"]. One global `NET_STACK` behind a preempt spinlock.
- **Display:** an `enum Display { Vbe(DirectFramebuffer), VirtioGpu(VirtioGpuDisplay) }` behind one `PreemptSpinlock` (`DISPLAY`), with a `match` for every operation [CODE kernel/src/graphics/mod.rs:24-31, :191-308]. Adding a display backend means adding a variant and touching every arm — there is no KMS, no mode setting, no planes, no connector/mode model. The firmware (GOP) framebuffer is reused as the scanout.
- **Input:** PS/2 (8042) and xHCI USB HID (report-descriptor parser with boot-protocol fallback) both feed `MOUSE_BROADCAST`/`KEY_EVENT_BROADCAST` [CODE kernel/src/drivers/mod.rs:24-87, drivers/usb/hid/report.rs, drivers/keyboard/mod.rs:30, drivers/mouse/mod.rs:59]. xHCI uses MSI-X/MSI. One mouse position in the kernel (`MOUSE_POSITION`).
- **Drivers present:** AHCI (NCQ, watchdog, cancel), NVMe (MSI-X, PRP, MDTS split, reset/shutdown), virtio PCI modern transport + virtio-gpu, e1000e, xHCI + HID + mass storage, Intel HDA, HPET, RTC, PCI, MSI/MSI-X, VGA (Bochs VBE), ramdisk. **No real GPU driver, no Intel/Realtek modern NIC, no Wi-Fi, no SD/eMMC, no I2C/HDMI/DP audio, no battery/ACPI power.**

### 2.7 Storage & file systems

[DOC doc/efs.md (1,134 lines), doc/STORAGE-ROADMAP.md; CODE kernel/src/fs/*]

- **EFS** ("ext2 with extents"): block groups with bitmaps and a flat inode table, extent mapping, inline data up to 176 bytes, 256-byte inodes with 64-bit ns timestamps, CRC32 on all major structures, feature flags, **mandatory metadata-only journal** (`INCOMPAT_JOURNAL`) with replay, checkpointing and fault injection (`fs/journal/faultinject.rs`). Explicitly *not* CoW and *not* a data journal ("file data is not crash-safe, `data=writeback` semantics") [DOC doc/efs.md §1].
- Other filesystems: FAT12/16/32 (write support; v0.4.0 "corrupts FAT volumes it writes to" — fixed later, `fat32/page_cache.rs`, `fat32/write.rs`), memfs, devfs, procfs (~58 KB module exposing `/proc/windows`, `/proc/syscalls`, `/proc/sched_prof`, `/proc/gpu_stats`, `/proc/journal_stats`, `/proc/ahci_stats`, `/proc/nvme_stats`, `/proc/<tid>/fd`, `/proc/cpuinfo`, `/proc/alloc_bench` …), ramdisk. `Ntfs`/`Iso9660` are enumeration labels only [CODE kernel/src/fs/gpt.rs:136-147].
- **Caching:** block page cache (64 KB module), page cache, readahead instrument, orphan eviction, writeback kthread, journal committer kthread. Host tools `tools/efs-mkfs` (2,136 lines) and `tools/efs-fsck` (4,906 lines) plus an in-guest `fsck` wrapper.
- Symlinks yes, hard links no (`link` → `ENOSYS`), no file permissions/ownership.

### 2.8 Networking

[CODE kernel/src/net/*, 2,849 lines]

In-kernel stack: Ethernet (e1000e only), ARP, IPv4 (with fragment reassembly), ICMP, UDP, a TCP state machine with RFC 6298 RTO/RTT estimation, dup-ACK fast retransmit, DHCP client and DNS via a user-space caching daemon `lookupd` on 127.0.0.1:53. No IPv6, no sockets-as-files beyond a `PORT_TABLE`, no netfilter, no Wi-Fi. User-space TLS: `rustls` + `ring`/`rsa` for `sshd` (2,046 lines, an SSH server written from scratch), `wget`/`httpd`/`edos-web`'s HTTPS (`edos_http`, HTTP connection pooling).

### 2.9 Userland

[DOC README.md §Building, libs/libgloss-edos/README.md, doc/design/dynamic-linking-and-libc.md, doc/WORKING-NOTES.md:289-323]

- **Real Rust `std`**: userspace is a cargo workspace of 136 crates targeting `x86_64-unknown-edos`, built by a fork of rust-lang/rust (branch `edos_std_v3`, pinned to `fc0458542abb2216a79ec8a0e2e5f0656270cb6e` in `toolchain/edos.pin`) linked as a rustup toolchain named `edos`; runtime helpers and the allocator live in the crates.io crate `edos_rt` (`edos_lib` depends on `edos_rt = "0.0.50"`). Only `edos_render/src/graphics.rs` uses the fork-specific `std::os::edos::io::FileExt::ioctl`.
- **C support:** newlib (not vendored; built once with clang `x86_64-unknown-elf`) over `libs/libgloss-edos` (`crt0.c`, `syscalls.c` = the 19 functions newlib calls, two translation tables for `O_*` and errno). C programs are statically linked `ET_EXEC`. No pthreads for C yet, no sockets in newlib headers.
- **ELF loader** [CODE kernel/src/loader/mod.rs, reloc.rs; DOC doc/design/dynamic-linking-and-libc.md §1.1]: `PT_LOAD` and `PT_TLS` only; `ET_EXEC` or `ET_DYN` at a fixed base `0x400000`; only `R_X86_64_RELATIVE` relocations, applied lazily per page; no `PT_INTERP`, no dynamic linker, one image per address space. `programs/Cargo.toml` sets `opt-level = 3` for dev profile and forces frame pointers for the profiler.
- **Programs (136 crates, ~128 built programs):** shell `edos-sh` (job control, globbing, scripting, heredocs), coreutils (`ls cat cp mv rm mkdir grep sed cut tr sort uniq head tail wc find xargs tar gzip sha256sum diff …`; no `awk`), `edos-vi`, `less`, `strace`, `top/ps/pstree/free/pmap/lsof/netstat`, `sshd`, `svc`, `keymap`, package manager `grab` (+ `grab-index`, host-side `tools/grab-repo`, signed packages per v0.5.0 notes), `edos-install` (disk installer), benchmarks (`fsbench`, `latbench`, `switchbench`, `termbench`, `pollbench`, `allocbench`, `balancebench`) and ~25 test programs.
- **GUI programs:** `edos-wm` (compositor + window manager), `edos-taskbar` (panel, launcher menu, status/clock, tray-less), `edos-terminal` (terminal emulator over PTY), `edos-edit` (graphical editor with syntax highlighting, rope tree), `edos-files` (file manager with thumbnails), `edos-web` (HTML/CSS browser on `html5ever` + `taffy`), `edos-grab` (package manager GUI), `edos-procview` (process viewer), `imgview`, `snake`, `screenshot`, `wintest` (`rg -l 'Window::new\(' programs`).
- **Build system:** one 771-line `GNUmakefile` (targets `all`, `kernel`, `programs`, `check`, `fmt`, `test`, `run`, `run-headless`, `run-single`, `run-big`, `run-gdb`, `run-capture`, `run-storage`, `guest-check`, `nvme-check`, `host-tests`, `sata-disk.img`, `ovmf/*.fd`), plus `programs/Makefile`, `kernel/GNUmakefile`, `scripts/create-filesystem-image.sh`, `scripts/release`. Needs `xorriso`, `sgdisk`, `mtools`, QEMU, OVMF, and fonts `fonts-lato`/`fonts-jetbrains-mono` copied into `/share/fonts`.
- **How to run:** `make all && make run` → `qemu-system-x86_64 -M q35 -cpu qemu64,+sse4.1,+sse4.2,+x2apic,+fsgsbase,+invtsc -accel kvm` with OVMF, the hybrid ISO, a qcow2 SATA disk, a raw NVMe disk, `virtio-vga,xres=1920,yres=1080,blob=on` (needs host `CONFIG_UDMABUF` + memfd for zero-copy), `qemu-xhci` + `usb-kbd` + `usb-mouse`, `e1000e` on user networking, `intel-hda`, `-smp 4`, serial teed to `run_log.txt` [CODE GNUmakefile:89-118]. `make run-headless` + `scripts/edos-vm` (QMP/VNC driver, 49 KB) for scripting. Real hardware: `dd` the ISO to a USB stick; **unverified** (see §7).

### 2.10 Graphics/UI stack (critical)

[CODE libs/window-abi/src/lib.rs; kernel/src/window/{registry,input,shell,grab,clipboard}.rs; kernel/src/syscalls/window.rs; kernel/src/graphics/{mod,framebuffer}.rs; kernel/src/drivers/virtio/gpu.rs; programs/edos-wm/src/*; programs/edos_render/src/*; DOC GUI_PLAN.md (48 KB, the original plan), doc/design/wm-damage.md (377 lines), doc/WORKING-NOTES.md §Window system and GUI]

**2.10.1 Protocol and server design — "kernel registry + userspace compositor".**
There is no display server *process* and no wire protocol. The kernel holds the window list and the input router; the compositor is an ordinary user process with a "shell" privilege bit.

- Window = `WindowInfo { id: u64 (monotonic), pid, x, y, width, height (≤16384), z_order (monotonic counter), visible, title: String, buffer_shm_id: Option<u64>, buffer_size: (w, h), flags, minimized, frame: Frame{left,top,right,bottom ≤256}, damage_seq: u32, damage_box: Option<DamageBox> }` in a `BTreeMap` behind a global `WINDOW_REGISTRY: PreemptRwLock<WindowRegistry>` [CODE kernel/src/window/registry.rs:60-115, :209-227]. Focus is a single `Option<WindowId>` — "The kernel's registry is the single source of truth".
- Client API (11 syscalls, numbers 219–225/232/286–288): `window_create(x,y,w,h)`, `window_destroy`, `window_set(id, prop, value)` / `window_get` for properties `VISIBLE, X, Y, WIDTH, HEIGHT, TITLE_PTR, BUFFER_SHM, FLAGS, MINIMIZED, FRAME, BUFFER_SIZE`, `window_poll(id, events[], max)` (non-blocking, copies up to 256 queued `WindowEvent`s of 20 bytes), `window_list(buf, max, flags)`, `window_send_event`, `window_damage(id,x,y,w,h)`, `window_wait(id, seen_frame, timeout_ms)`, `window_present()`, `window_grab_key`, `window_grant_shell`, `clipboard_set/get` [CODE kernel/src/syscalls/window.rs; programs/edos_render/src/window.rs:13-23].
- Buffers: a client allocates **two shm regions** of `w*h*4` bytes, draws into the back one, then `swap_buffers()` does `window_set(BUFFER_SIZE)`, `window_set(BUFFER_SHM, id)`, `window_damage(id)` and flips its index [CODE programs/edos_render/src/window.rs:284-390]. Pixels are 32-bit `0xAARRGGBB`-style values (`Color::raw`), no format negotiation, no stride, no explicit synchronisation object (the compositor may read a buffer while the client is already redrawing the *other* one — the two-buffer scheme is the only fencing; a client that reuses a buffer early tears).
- Input: drivers broadcast to a kernel kthread `window-input` (priority 10) which hit-tests with `window_at_client`/`window_at` (decorated bounds), does click-to-focus (writes focus under the registry lock, then sends `FocusLost`/`FocusGained` outside it), converts to client-relative coordinates using the WM-published `frame`, and pushes into a per-window lock-free `ArrayQueue` of 256 with a `WaitQueue` [CODE kernel/src/window/input.rs:27-33, :166-335]. Keys are delivered as **`pc_keyboard` key codes**, never characters; clients map layouts themselves in `edos_lib::keymap` [CODE libs/window-abi/src/lib.rs:191-196; DOC WORKING-NOTES:1138-1147]. Global shortcuts: the shell registers chords (`grab::grab(pid, code, mods)`, max 64, exact modifier match, press and matching release are both withheld from the focused window) [CODE kernel/src/window/grab.rs].
- Frame pacing: `FRAME_SEQ` is a global counter bumped by the compositor's `window_present()`; `window_wait` parks on the window's waitqueue until events exist or the global counter differs from the caller's `seen_frame`, returning reason bits + the counter in one `u64` [CODE kernel/src/syscalls/window.rs:605-674]. The caller passes the counter back so several threads can wait on one window.
- Damage: `window_damage` bumps `damage_seq` (never cleared, so any number of readers can detect change) and unions the rectangle into `damage_box`; `window_list(..., WINDOW_LIST_CONSUME_DAMAGE)` clears boxes — only the compositor passes the flag [CODE kernel/src/syscalls/window.rs:290-316, :405-425, :554-603].
- Display device from userspace: `/dev/fb` ioctls `0x4642_0001..000C` (`DRAW_RECT, RENDER, DRAW, SCREEN_INFO, FLIP, MMAP_INFO, SET_CURSOR, MOVE_CURSOR, FLIP_RECT, FLIP_WAIT, FLIP_RECTS (≤16 rects + bounds), TRACK_POINTER`) and `mmap_physical` of the scanout buffer with write-combining [CODE programs/edos_render/src/graphics.rs:41-56; kernel/src/graphics/framebuffer.rs]. Any process can open `/dev/fb` — there is no display privilege.

**2.10.2 Compositor (`edos-wm`, 3,439 lines).**
- Single-threaded loop, one frame per display interval: read `/dev/mouse` (16-byte `MouseEvent`) and `/dev/kbd`; `window_list` (first without consuming damage, to route input and publish frame insets); handle Alt+Tab/Alt+F4/dump-desktop chord, right-click desktop menu, drag/resize/maximise; second `window_list(CONSUME_DAMAGE)`; compute damage; draw; `present()`; `throttle()` = `std::thread::sleep(remaining)` (min 1 ms, else `yield_now`) against `frame_time_ms = 1000/refresh` from EDID (default 16 ms) [CODE programs/edos-wm/src/session.rs:194-355, :462-477]. There is no vsync interrupt/page-flip event on the virtio-gpu path — pacing is timer-based.
- Damage: `DirtyRegion` of up to 16 rects (else full screen), coalesced only when `union.area*100 ≤ (a+b)*150` [CODE programs/edos-wm/src/dirty.rs:4-8, :129-153]. Sources: client `damage_seq` change (uses the client's rect only if nothing else changed), focus change, move/resize, title hash change, close-button hover, cursor old+new 16×16 squares (software cursor only), desktop-menu origin, old rects of vanished windows [CODE session.rs:479-686].
- Rendering (`compositor::composite`): `set_clip(region)` then (1) copy the pre-rendered desktop cache (gradient "lit ground" or BMP wallpaper) over the clip, (2) for each on-screen window back-to-front draw border, gradient title bar (one `draw_rect` per row), accent, title text via `fontdue`, 1-bit icons and a hand-drawn close "X", drop shadow (per-pixel scalar blend, 4 layers), then `blit_pixels_clipped` of the client's shm buffer, (3) software cursor if no plane, (4) desktop menu [CODE programs/edos-wm/src/compositor.rs:281-667]. `ShmCache` keeps shm mappings alive across frames so double-buffered windows are not re-mapped.
- `Screen` (in `edos_render::graphics`): composites into a `shadow: Vec<u32>` (width×height) and then `publish()` copies only the finished rows into the mapped VRAM after `flip_wait()` (the previous transfer must have been read, else tearing); `flip_rects` issues one `TRANSFER_TO_HOST_2D` per region and one `RESOURCE_FLUSH` over the bounding box; on a page-flipping (Bochs VBE) display it sends the union with the previous frame's rect so both pages converge [CODE programs/edos_render/src/graphics.rs:746-1152; DOC WORKING-NOTES:1209-1222]. virtio-gpu is single-buffered: `double_buffered: 0` (graphics.rs:760-765), so the scanout is written in place.
- Cursor: hardware cursor plane (virtio-gpu resource 100) by default, **placed from the kernel input path** on every report (`try_lock`, dropped if the display is busy) with a compositor backstop when the pointer rests; `/etc/cursor=software` falls back to compositing [CODE kernel/src/graphics/mod.rs:34-72; session.rs:357-376; DOC wm-damage.md §Who moves the cursor plane].
- Window management is **stacking only**: drag by title bar, edge resize, maximise (no animations), minimise to taskbar, Alt+Tab, right-click desktop menu (background cycling, launchers). Decorations are drawn by the compositor (server-side), clients can opt out with `FLAG_UNDECORATED`; `FLAG_NO_FOCUS` for chrome; `FLAG_DOCK` = both [CODE libs/window-abi/src/lib.rs:354-367; programs/edos-wm/src/decorations.rs, interaction.rs, desktop_menu.rs].
- Frame telemetry (`frametime.rs`): per-second report of interval/composite/flip p50/p95/p99/max, pixels sent, in-motion vs idle split, written to `/tmp/wm-frames`, optional `wmfps` kernel-log lines, stall reporting at 4× budget [CODE programs/edos-wm/src/frametime.rs:1-45].
- Process layout: `edos-wm` is one process; `edos-taskbar` is a separate `FLAG_DOCK` window process that polls `window_list` (250 ms) and draws its own panel/menu/status windows; `edos-terminal` is a client using the `Terminal` widget and a PTY.

**2.10.3 Rendering model.** Immediate-mode CPU rasterisation into a `u32`-per-pixel surface; no GPU, no render graph, no batching beyond clip rectangles and row-wise `fill`/`copy_from_slice`; scalar per-pixel loops for text coverage blending, shadows and cursor blits; no SIMD. Optional `tiny-skia` is pulled in only through `resvg` for SVG decoding (`image.rs:433-443`) — the claim in `doc/HARDWARE-ROADMAP.md:113` that "`edos_render` draws with `tiny-skia`" is **stale**: no widget or compositor path uses it. Colour format is fixed 32-bit, no sRGB/colour management, no alpha compositing of client surfaces (opaque blits only), no rounded corners/blur/scale.

**2.10.4 UI framework (`edos_render`, 7,948 lines).**
- Model: classic retained objects + immediate drawing. `trait Widget { bounds, set_position, draw(&self, &mut Surface), on_mouse_move, on_mouse_button -> Option<WidgetEvent>, on_char, on_key(scancode, pressed), focus_state, clipboard_copy/cut/paste }` [CODE widgets/mod.rs:105-192]. Widgets: `Button`, `Checkbox`, `Label`, `Slider`, `TextInput`, `Terminal` (1,437 lines: scrollback, selection, incremental row redraw), plus a `WidgetContainer` that owns `Vec<(WidgetId, Box<dyn Widget>)>`, tracks one focused id and modifiers, implements Tab focus cycling and Ctrl+C/X/V through the kernel clipboard, and maps scancodes to chars via `edos_lib::keymap` [CODE widgets/container.rs:12-280]. Documented trap: `get()` returns `&dyn Widget` with **no downcast**, so a program cannot call `TextInput::text()` on a widget it added [DOC WORKING-NOTES:1156-1159]. Mouse events are **broadcast to every widget** (no hit-test/z-order in the container) [CODE container.rs:83-112].
- Layout: `LinearLayout` (H/V, spacing, insets, `SizePolicy` Fixed/Preferred/Expand/Minimum, alignment) and `GridLayout` — Qt-style boxes that write absolute positions into widgets via `set_position` [CODE widgets/layout/{linear,grid,size,alignment}.rs]. No flexbox/constraint layout in the toolkit (the browser uses `taffy` separately). One fixed type scale: `CAPTION 12 / BODY 14 / TITLE 15` px [CODE font.rs:54-61].
- Rasteriser: `Surface<'a> { pixels: &mut [u32], width, height, clip: Option<(x0,y0,x1,y1)> }` with `rect`, `rect_outline`, `gradient_v`, `focus_ring`, `text`, `blit_region`, and a RAII `ClipGuard` [CODE surface.rs]. It is the "one rasteriser a `Screen` has" [graphics.rs:917-921].
- Text and fonts: outline faces loaded at startup from `/share/fonts` (`Sans-Regular/Medium/Semibold.ttf` = Lato, `Mono-Regular.ttf` = JetBrains Mono) rasterised with **`fontdue`** into 8-bit coverage masks cached per `(family, weight, px, char)` and deliberately leaked; pen advances are summed per character — **no kerning, no shaping, no bidi, no fallback fonts, no subpixel AA**; the bitmap crate `noto-sans-mono-bitmap` is the fallback when the fonts are missing [CODE font.rs:1-185, text.rs:1-250]. `fit_prefix`, `elide`, `char_at_width` are O(n) pen walks [text.rs:175-242].
- Theming: `Theme::DEFAULT`, a struct of ~69 colour constants (desktop, window chrome, taskbar, widgets) compiled in; "a runtime theme — which is still a `const`" [CODE theme.rs:1-60; DOC PROGRAMS.md:31-33]. No dark/light switch, no user themes, no `metrics.rs` beyond ~50 lines of spacing constants.
- Images: BMP decoder built in; PNG/JPEG/WebP and SVG behind cargo features (`raster`, `svg`) [CODE image.rs; programs/edos_render/Cargo.toml].
- Accessibility: **none** (no a11y tree, no screen-reader bridge, no keyboard navigation beyond Tab, no high-contrast) — grep for `accessib|a11y|screen.?reader|aria` finds only the word "accessible" in memory-management comments. No IME/dead-key/compose support, no RTL, no HiDPI scaling, one monitor.

**2.10.5 Apps.** Listed in §2.9. The largest, `edos-web` (9,192 lines), is a real HTML/CSS engine: `html5ever` + `markup5ever_rcdom` parsing, a hand-written CSS cascade and selector engine (`css.rs`, 85 unit tests), `taffy` flexbox/grid, an inline line-breaking engine in `view.rs`, threaded loading, history, address bar; it renders through `edos_render::Surface`. `edos-edit` has a rope (`tree.rs`), syntax highlighting for several languages, and a view with per-line damage. All GUI apps redraw their whole window on most changes and rely on the compositor's clipping for efficiency.

### 2.11 Reliability & evolution

- **Post-mortems:** 36 dated files in `doc/bugs/` (April–September 2026), each a narrative of a hang, race or corruption with the measurement that found it (e.g. "window-registry-stuck-reader", "cow-granted-write-a-vma-refused", "single-cpu-skipped-its-own-tlb-flush", "the-framebuffer-ioctls-read-past-the-buffer") and a README index; `doc/AUDIT.md` (2026-08-08) is a self-audit with FIXED/MEDIUM/LOW verdicts on 12 findings.
- **Self-instrumentation:** `strace` (kernel tracer + user formatter), a sampling profiler with host-side NMI sampling through QMP (`doc/profiling.md`), `/proc/*` counters for every subsystem, feature-flagged diagnostics (`heap-poison`, `stall-dump`, `window-lock-debug`, `fault-inject`, `sched-prof`), `syscallfuzz`, `scripts/wedge-probe`.
- **Release discipline:** `scripts/release` + `HOW-TO-RELEASE.md` (referenced), annotated tags, release notes on `edos-v2`; "v0.4.0 corrupts FAT volumes it writes to" is disclosed in the v0.5.0 notes.
- **Known open defects at HEAD:** two intermittent kernel hangs (§2.3); the compositor caps windows at 64 (`MAX_WINDOWS`) and silently truncates the list; `set_title` accepts 255 bytes but `WindowListEntry.title` is 64 (`TITLE_MAX`), so the compositor sees truncated titles.
- **Evolution:** priorities moved fast and were documented as roadmaps that were later closed (`ROADMAP-CLEANUP.md` 1,029 lines with strikethrough items; `SCHED-ROADMAP.md` 1,420 lines). The GUI was rebuilt once ("that moved to userspace during the shell rebuild" — title bars and per-window frames moved from kernel to compositor [DOC kernel-architecture.md §1.2]) and the scheduler policy was replaced (priority buckets → EEVDF in v0.5.0).

### 2.12 Tooling & developer experience

- Headless VM control: `scripts/edos-vm` (QMP + VNC typing, screenshots, `symbol_addrs`/`sample_counters` helpers for reading kernel symbols from outside the guest), `scripts/vmdrive.py`, `sshdrive.py`, `record-tour`, `perf-kvm`, `image-sizes` (tracked per CI run), `pr-size-comment`.
- Debug: `gdbinit`, `tools/debug/dump_threads.gdb`, `make run-gdb`/`make gdb`, `addr2line` recipe in README, serial log tee, `/dev/klog` + `klog_dump`.
- Rust style is codified (`doc/rust-style.md`: `#[expect(…, reason = …)]` over blanket allows, two forms of safety comment, clippy `-D warnings` both trees), and `doc/vm-control.md` (551 lines) documents guest driving.
- Weak spots: process knowledge lives in untracked `CLAUDE.md`/`.claude/` and an external memory DB ("Open work is in engram, not in the file" [DOC ROADMAP-CLEANUP.md:516]), so a fresh contributor has no task list; building userspace requires the private-format Rust fork or a 100+ MB prebuilt toolchain; `doc/HARDWARE-ROADMAP.md` is stale relative to code (tiny-skia), `README.md` contradicts it on real hardware; no `license` fields in manifests; `edos_rt`'s GitHub repo is not reachable and docs admit "releases have been published from a tree that never reached github.com/edg-l/edos_rt" [DOC WORKING-NOTES:294-296].

## 3. Performance evidence

All numbers below are **author-measured, in QEMU/KVM on the developer's host** (hardware not specified beyond "four-core KVM guest", "8-CPU boot", "16-vCPU boot", "quiet host"). **None has been independently reproduced** (no third-party evaluation found, see §4). Methods are the project's own tools: `edos-wm` frame telemetry (`/tmp/wm-frames`), `termbench`, `latbench`, `switchbench`, `balancebench`, `fsbench`, `allocbench`, `/proc/sched_prof`.

### 3.1 Display path

| Metric | Before | After | Conditions / method | Source |
|---|---|---|---|---|
| Pixels sent to display, idle desktop with one terminal | 263 MB/s → 82 MB/s → 6.6 MB/s | **4.1 MB/s**, later **0.085 MB/s** | `edos-wm` frame telemetry; stages = damage counter fix, region transfers, per-row terminal damage, `window_wait` | [DOC doc/design/wm-damage.md:10-27, :145-151] |
| Frames doing work (of 77) | 77 → 66 → 22 | 22 | same | same |
| Composite p50 / p95 (idle) | 1354 us / 1370 us | **0 us / 19 us** | same | same |
| Frame interval p50 / p95 | 13018 / 13024 us | 13011 / 13026 us (≈76.8 fps, 6 us spread) | timer-paced loop, 1280×800 | same |
| Desktop idle CPU | 14% | **0.36% of one core** | same | same |
| Window drag before the damage work | "about 5 fps", tearing | not re-measured | QEMU SDL display | [DOC wm-damage.md:29-33] |
| "Genuine floor" for a large window drag | ~100 MB/s | — | author's estimate | [DOC HARDWARE-ROADMAP.md:112-115] |
| Terminal widget 640×480, 69×27 cells: nothing changed / one char / one line scrolled / every cell | 310 / 544 / 538 / 595 us (full redraw) | **5 / 23 / 159 us** (incremental) | `programs/termbench`, no window, no compositor | [DOC wm-damage.md:160-174] |
| Cursor plane placements, 40 strokes (1441 reports at 119/s) | 1849 | 1514; `cursor_stale_moves` 1 → 0 | A/B build differing in the at-rest condition | [DOC wm-damage.md:264-270] |
| Pointer report rates | USB `usb-mouse` endpoint 8 ms (125/s) in QEMU; "up to 1 kHz" real HID | — | — | [CODE GNUmakefile:43-57; DOC wm-damage.md:229-232] |
| Boot to usable desktop | 3.6 s | **0.85 s** | four-core KVM guest, NVMe root | [CLAIM https://github.com/edg-l/edos-v2/releases v0.8.0] |
| AP bring-up | 78 ms … 178 ms per AP | — | 16-vCPU boot | [DOC doc/bugs/2026-08-25-a-sleep-standing-in-for-an-ap-barrier.md:42] |
| "boot-to-panel" | 157 ms → 104 ms | — | allocator change; context not read in full | [DOC doc/design/allocators.md:341] |

### 3.2 Scheduler and allocation

| Metric | Before | After | Conditions | Source |
|---|---|---|---|---|
| p95 wake latency vs two CPU hogs (`latbench`) | 1008 us | **11 us** with a quarter-slice request; 19 extra switches, no throughput loss | single-CPU-boot discipline | [CODE kernel/src/thread/runqueue.rs:20-24; DOC SCHED-ROADMAP.md] |
| Rebalance | 1 thread per CPU per ~10 ms | tick = 1 | `balancebench crowd`, 8-CPU boot, median of 3 | [CODE kernel/src/thread/scheduler.rs:49-66] |
| APIC one-shot arm cost | ~1 us (hypervisor trap) | — | basis for `BASE_SLICE = 1 ms` | [CODE runqueue.rs:87-91] |
| Heap allocation 1024 B / 4096 B | — | 17 ns / 63 ns | `/proc/alloc_bench` | [CODE kernel/src/allocator.rs:33-35] |

### 3.3 Storage

[DOC doc/fsbench.md; all QEMU, `fsbench` with fixed op counts]

| Request | AHCI (after coalescing) | NVMe (after) | ramdisk |
|---|---|---|---|
| 512 B | 37.9 MiB/s | 77.7 | 343 |
| 4 KiB | 41.2 MiB/s | 92.4 | 998 |
| 64 KiB | 455 MiB/s (364 before NVMe work) | 674 | 1462 |
| 1 MiB | 983 MiB/s (886) | 996 | 1183 |

Host backend ceiling ~10 GB/s at 1 MiB, ~482 MB/s / 123k IOPS at 4 KiB (fsbench.md:147-151). Page-fill join: ~1.3–1.5 GiB/s, 2.6–3.3 us/page (fsbench.md:309-316). Write-path fix: `sync()` after write phase 28.7 s → **21 us**; `write 1MiB + fsync each` 4.6 → **17.8 MiB/s**; `mmap store 4MiB + msync` 8.8 → **1059 MiB/s**; whole suite 86 s → **19.9 s** (fsbench.md:387-392). Guest check warm wall times: `make test` 10–12 s, `make guest-check` 71–84 s, `nvme-check` 88 s (WORKING-NOTES.md:106-122).

### 3.4 Claimed but not measured (or not reproducible from the published data)

- **Real-hardware performance and even real-hardware boot**: `README.md:144` says "The e1000e driver works on real Intel I219/I218 NICs", but the later `doc/HARDWARE-ROADMAP.md:15-21` says "**Nobody has booted it on real hardware yet**. Or if they have, it was never written down. Everything below is inferred from the driver list rather than observed". The two statements contradict; no hardware report exists in-tree.
- End-to-end **input latency** (key→photon, click→photon): no measurement; only proxy numbers (cursor plane placements, `latbench` wake latency).
- Frame rate **under load** (drag, video, browser scroll) after the damage work: only the "≈77 fps cadence at idle" figure; the "5 fps drag" was never re-measured in a document I found.
- GPU/2D-acceleration numbers: none (no acceleration exists).
- Memory footprint of the desktop (kernel + wm + panel + terminal RSS): not published; only image sizes tracked in CI (not in-tree).
- TCP throughput/latency, audio latency, USB throughput: no published numbers.
- `std::thread::sleep`-based pacing jitter vs a real vsync: not characterised.
- Boot time on real hardware or on the 1920×1080 `make run` configuration: not published (0.85 s is 1280×800, four-core KVM, NVMe).

## 4. Published evaluations

No paper, conference talk, LWN/OSNews article, podcast or third-party review of edos was found. Web search was rate-limited during the study (two `WebSearch` calls returned HTTP 429), `https://edos.edgl.dev` and `https://edgarluque.com/tags/` timed out, so a blog post on the author's own site cannot be ruled out (see §7).

What exists is self-published:

| Item | Year | Main findings | Link |
|---|---|---|---|
| Release notes v0.5.0–v0.8.0 (9 releases, 15–18 Aug 2026) | 2026 | HTTPS browser, signed package manager, newlib C support, EEVDF scheduler; `display:flex/grid` browser engine; DNS cache daemon `lookupd`; cursor-plane fixes; boot 3.6 s → 0.85 s | https://github.com/edg-l/edos-v2/releases |
| `doc/design/kernel-architecture.md` | 2026 | self-positioning against Asterinas, Theseus, RedLeaf, seL4/Zircon, sched_ext/ghOSt, Shinjuku/Caladan; recommends "structural, not interfacial" identity, EEVDF + framekernel line | repo |
| `doc/AUDIT.md` (2026-08-08) | 2026 | 12 self-audit findings: 10 FIXED, TLB shootdown globally serialized "MEDIUM, by design", `find_free_address` LOW | repo |
| `doc/SCHED-ROADMAP.md`, `doc/STORAGE-ROADMAP.md`, `doc/USERSPACE-ROADMAP.md` | 2026 | measured-defect-driven roadmaps, mostly closed | repo |
| `doc/design/wm-damage.md` | 2026 | compositor damage/pacing study (numbers in §3.1) | repo |

## 5. Reusability inventory

Licence for everything in the repo is Apache-2.0 (retain NOTICE/attribution). "Coupling" = what the code assumes about its host.

| Component | Path | ~LOC | External deps | Coupling to edos | Portability | Effort |
|---|---|---|---|---|---|---|
| 2D rasteriser `Surface` + clip guard | programs/edos_render/src/surface.rs | 323 | none | none (plain `&mut [u32]`) | high | S — lift as-is; add SIMD row ops later |
| Text layout/blitting (fontdue) | programs/edos_render/src/{text,font}.rs | 435 | fontdue, noto-sans-mono-bitmap | reads `/share/fonts` path constant | high | S — but replace with a shaping engine for production |
| Theme + metrics + icons (1-bit masks) | programs/edos_render/src/{theme,metrics,icons}.rs | 750 | none | none | high | S (as a starter theme) |
| Image decoders/scaler (BMP, PNG/JPEG/WebP, SVG; bilinear) | programs/edos_render/src/image.rs | 478 | optional resvg/png/zune-jpeg/image-webp | none | high | S |
| Widgets + linear/grid layout | programs/edos_render/src/widgets/{button,checkbox,label,slider,text_input,layout/*}.rs | ~2,000 | none | `container.rs` imports `edos_lib::keymap` and `edos_lib::clipboard` (syscall-backed) | medium | M — cut the two imports behind traits; redesign event dispatch |
| Terminal emulator widget | programs/edos_render/src/widgets/terminal.rs | 1,437 | none | 4 references to `edos_lib` (keymap/clipboard) | medium-high | M |
| Window client + shm double buffering | programs/edos_render/src/window.rs | 520 | raw syscalls 219–288 | edos syscall ABI, `shm_*` | low | M — re-implement on the target protocol |
| `Screen`/`Framebuffer` (shadow buffer, `publish`, `flip_rects`, cursor plane) | programs/edos_render/src/graphics.rs | 1,257 | `/dev/fb` ioctls, `std::os::edos::io::FileExt` | edos fork + `/dev/fb` ABI | low | M — the *logic* (shadow, pending-for-back-page, wait-before-write) is worth porting |
| Dirty-region tracker | programs/edos-wm/src/dirty.rs | 182 | none | none | high | S |
| Frame telemetry (percentile ring) | programs/edos-wm/src/frametime.rs | 330 | std only | writes `/tmp/wm-frames` | high | S |
| Compositor core (decorations, composite, shm cache, cursor, menu) | programs/edos-wm/src/{compositor,decorations,cursor,desktop_menu,interaction,input,session}.rs | ~2,900 | edos_render, `/dev/mouse`, `/dev/kbd` | edos window ABI + fb ioctls | low-medium | L — good reference, rewrite on a real display protocol |
| Window ABI crate | libs/window-abi | 367 | no_std, none | defines the protocol | medium (as a protocol sketch) | S |
| Syscall/trace/profile ABI crates | libs/{syscall-abi,edos-trace-abi,edos-profile-abi} | 496 | no_std | edos numbers | medium | S |
| Intrusive doubly-linked list | libs/intrusive_list | 962 | no_std | none; tested on host | high | S |
| ustar reader | libs/ustar | 212 | no_std | none | high | S |
| EFS on-disk format lib | libs/efs-common | 1,458 | none | none (pure format) | high | S |
| EFS mkfs / fsck (host tools) | tools/efs-mkfs, tools/efs-fsck | 7,042 | std | block-device abstraction | high | S–M |
| EFS kernel implementation + journal | kernel/src/fs/efs, kernel/src/fs/journal | ~5,200 | kernel `BlockPageCache`, lock ranks, `efs-common` | edos kernel | low-medium | L |
| Page cache / block page cache / readahead / writeback | kernel/src/fs/{block_page_cache,page_cache,page_fill,readahead,writeback,evict}.rs | ~4,700 | kernel | edos kernel | low | XL |
| Lock-order tracker (ranked locks) | kernel/src/debug/lock_order.rs (+ self-test) | 1,030 | per-thread stack, panic hook | kernel | high (concept + most code) | S–M |
| EEVDF run queue | kernel/src/thread/runqueue.rs | 520 | intrusive_list | `Thread` struct | medium | M |
| Scheduler core, wait queues, futex, pipes, PTY, signals | kernel/src/thread/* | 11,467 | kernel | edos kernel | low | XL |
| virtio PCI transport + virtqueue | kernel/src/drivers/virtio/{pci,queue}.rs | ~1,000 | kernel pci/dma/msi | edos kernel | medium | M |
| virtio-gpu driver (2D resources, transfer/flush, cursor plane, blob) | kernel/src/drivers/virtio/gpu.rs | 1,085 | kernel pci/msi/dma | edos kernel | medium | M |
| Display device (`/dev/fb` ioctls, VBE paging) | kernel/src/graphics | 1,320 | virtio-gpu, vga | edos kernel | low-medium | M |
| Window registry + input router + grabs + clipboard | kernel/src/window | 1,242 | pc-keyboard, crossbeam-queue | edos kernel | medium (protocol design) | M |
| xHCI + HID + USB mass storage | kernel/src/drivers/usb | ~4,300 | kernel pci/msi/dma | edos kernel | medium | L |
| NVMe / AHCI drivers | kernel/src/drivers/{nvme,ahci} | ~8,500 | kernel block_io/dma/msi | edos kernel | medium | L |
| e1000e + TCP/IP stack | kernel/src/drivers/e1000e, kernel/src/net | 3,500 | each other (concrete type) | edos kernel | low | L |
| newlib libgloss port | libs/libgloss-edos | 634 (C) | newlib | edos syscalls | high (pattern) | S |
| Keymap tables (scancode→char, several layouts) | programs/edos_lib/src/keymap.rs | 440 | none | pc-keyboard key codes | high | S |
| SSH server | programs/sshd | 2,046 | rustls, ring, rsa, edos_lib | std + edos_lib sockets | medium-high | M |
| HTTP(S) client | programs/edos_http | 1,196 | rustls, url, edos_lib | std | medium-high | S–M |
| CSS cascade/selector engine + browser | programs/edos-web | 9,192 | html5ever, taffy, edos_render::Surface | Surface + edos_lib | medium | L |
| Graphical editor (rope, highlighting) | programs/edos-edit | 3,354 | edos_render | toolkit | medium | M |
| Package manager + signed repo format | programs/grab, libs/grab-index, tools/grab-repo | 2,370 | edos-lib | edos-lib | medium | M |
| In-kernel strace / sampling profiler | kernel/src/syscalls/{trace,profile}.rs, kernel/src/profile.rs, programs/{strace,profile} | ~2,600 | kernel | edos kernel | low-medium | L |
| Headless VM driver (QMP/VNC, symbol sampling) | scripts/edos-vm, scripts/wedge-probe | ~1,200 (Python) | QEMU | edos symbols | high (as a pattern) | S |

### Ideas worth copying even if the code is not reused

1. **One `no_std` crate per kernel/user boundary** for every struct and constant that crosses it (`window-abi`, `syscall-abi`), with the kernel *and* the client library depending on it.
2. **Syscall table as a single macro** that expands into the dispatch `match`, the tracer's argument kinds and `/proc/syscalls`, so `strace` formats from the kernel's own table.
3. **Global lock-ranking invariant** enforced at runtime by `ranked_lock!` macros with a per-thread rank stack, 53 ranked locks documented with hold-duration notes, and a negative self-test feature that must panic.
4. **Damage as a never-cleared sequence counter per window plus an accumulated rectangle**, consumed explicitly by the one reader that acts on it — multiple readers (compositor, panel) cannot starve each other.
5. **Frame-callback wait that passes the sequence back**: `window_wait(id, seen_frame, timeout)` returns reason bits + counter; no per-window kernel state, multi-thread safe, and `present` is called *after* the frame is on the display.
6. **Kernel as the single source of truth for focus and window geometry**, with the WM publishing frame insets so the kernel can route pointer events in client coordinates; management privilege granted by init rather than first-caller-wins.
7. **Key-chord grabs with matched swallow** (a withheld press also withholds its release; modifiers always delivered).
8. **Cursor plane moved from the input path** with `try_lock` (never wait), de-duplicated on unchanged position, compositor backstop once the pointer rests.
9. **Dirty-rect coalescing rule** (merge only if the union ≤ 150% of the parts), one flush per frame over the bounding box, one transfer per region — and the measurement that a naive bounding box shipped 86% of the screen per frame.
10. **Shadow buffer + wait-before-write**: composite off-screen, wait for the previous transfer, copy only finished rows; keep `pending_for_back_page` so page-flipping displays converge.
11. **Frame telemetry with p50/p95/p99 intervals, always recording, split idle vs in-motion** — the author's best debugging tool.
12. **Per-thread slice requests in EEVDF** as a latency knob (`sched_setattr`), measured with `latbench`.
13. **Spawn-first process creation with explicit fds** (`SYS_SPAWN2`), `fork` kept only for compatibility.
14. **Cargo features as diagnostic instruments** (`heap-poison`, `stall-dump`, `window-lock-debug`, `fault-inject`) and a **forensic reader table** for a contended lock, readable over QMP.
15. **CI that boots the real image under KVM** and runs 21 guest suites by exit code, tracks image sizes per run and comments size deltas on PRs.
16. **Post-mortem culture**: dated `doc/bugs/` narratives with the measurement that found each bug, plus "reasoning rules" distilled from them.
17. **In-kernel strace + sampling profiler with host-side NMI sampling** through the hypervisor.
18. **Live root as a boot-loader module** (RAM-backed, writable, discarded), with an installer that copies it to disk.
19. **Userspace init as the only kernel-started process**, with declarative service files and restart backoff.
20. **Terminal incremental redraw keyed per back buffer** (the buffer being drawn is two frames old; the one on screen is one frame old).

## 6. Critical assessment

**Strengths**
- Breadth with coherence: boot → SMP scheduler → journaling FS → TCP/IP → USB → desktop → browser → SSH server, all in one 162k-line Rust tree that builds to a bootable ISO and passes a 21-suite guest CI under KVM.
- Engineering hygiene far above the hobby-OS median: documented `unsafe` under a deny lint, clippy `-D warnings` on both trees, a machine-checked lock order, a syscall fuzzer, in-kernel tracing/profiling, 36 post-mortems, honest "not verified on hardware" notes, and A/B measurements for almost every optimisation.
- The kernel/user ABI is small, Linux-shaped and consistently table-driven; the ABI crates are a clean pattern.
- Compositor damage tracking and frame pacing are thoughtfully measured (idle 0.085 MB/s, 0.36% CPU).
- Scheduler is modern (EEVDF with lag, slice requests, PI on mutexes) and instrumented.

**Weaknesses**
- **No GPU acceleration of any kind** and no path to it: scalar per-pixel CPU rasterisation, no SIMD, no render graph, no batched draw lists, opaque-only blits, fixed 32-bit colour, 1280×800 by default, single output, no mode setting. A 1920×1080 full-screen repaint is "about a millisecond of scattered writes" in the author's own words [CODE graphics.rs:760-765]; with shadows and text the CPU cost grows linearly with area.
- **No buffer synchronisation**: clients and compositor share plain memory with no fence/explicit-sync; the compositor polls the registry twice per frame and copies up to 64 × 136-byte entries each time; pacing is `thread::sleep`, not vsync; tearing is prevented only by waiting for the previous transfer.
- **Toolkit is minimal and non-idiomatic for a modern GUI**: flat `Box<dyn Widget>` list with broadcast mouse events and no downcast, absolute-position box layouts, full-window repaints per app, const theme, three font weights, no kerning/shaping/bidi/fallback fonts/subpixel AA, no animations, no accessibility, no IME, no HiDPI, no drag-and-drop, no popups/sub-surfaces/tray protocol.
- **No security or isolation**: no permissions, no ASLR/KPTI/SMAP; any process can map the framebuffer, any window's pixel buffer (read-write) and list every window. Only *management* operations (move/resize/focus, synthetic events, key grabs) are privilege-checked; shm mapping, `/dev/fb` and `window_list` are not. Fine for a trusted hobby desktop, disqualifying for a general-purpose OS.
- **Single-maintainer, burst-driven development through an AI-agent harness**, with planning state outside the repository; documentation is excellent but partly stale (`HARDWARE-ROADMAP` tiny-skia claim, README real-hardware claim vs "nobody has booted it"); two intermittent kernel hangs are open at HEAD; the project has been inactive for 66 days at the time of study.
- **Userspace depends on a fork of rust-lang/rust** (`edos_std_v3`, pinned nightly 2026-03-06) that must be rebuilt as the language moves; `edos_rt`'s source repository is not public and docs admit published releases did not match the GitHub tree.
- Tests are concentrated in parsers (CSS, DNS, SSH, URL); the toolkit, compositor, taskbar and terminal have **no unit tests** — they are exercised only by booting.

**Engineering risks**
- Rebasing a Rust-std fork is a standing cost (`doc/rust-fork-rebase.md`); the kernel pins a nightly with a workaround for an `x86_64` crate regression.
- Global locks: `DISPLAY` (preempt-disabling spinlock held across a full blit), `NET_STACK`, `WINDOW_REGISTRY` — a reader that parks wedges writers (the subject of a post-mortem).
- Fixed capacities everywhere (64 windows in the compositor, 256 events/window, 16 dirty rects, 32 shell pids, 64 grabs): silent truncation under load.
- Drivers are QEMU-shaped: NVMe/MSI fallbacks, INTx, 4Kn, hot-plug unverified; no real GPU, no modern NIC, no Wi-Fi, no laptop power.

**Maturity by subsystem**

| Subsystem | Level | Justification |
|---|---|---|
| Boot (Limine/UEFI, live root, installer) | usable | boots to desktop in QEMU; hybrid ISO + `edos-install`; unverified on hardware |
| Scheduler / threads / sync | prototype→usable | EEVDF, PI, lock-order invariant, 39 in-kernel tests; two intermittent lost-wakeup bugs open |
| Memory management | prototype | demand paging, COW, TLB shootdown work; bitmap allocator, no swap/limits, several post-mortems |
| IPC / syscalls | prototype | 124 Linux-shaped calls, table-driven, fuzzed; no permissions |
| Storage (AHCI, NVMe, EFS, journal) | prototype→usable | fsck/mkfs, recovery tests, fault injection; FAT32 write bugs history; data not journaled |
| Networking | prototype | IPv4 TCP/UDP/DHCP/DNS on one NIC; no IPv6, single-lock stack, QEMU only |
| Audio (Intel HDA) | research demo | `/dev/dsp` node and `play`; no mixer, no latency numbers |
| Display driver | prototype | virtio-gpu 2D + Bochs VBE only; cursor plane; no KMS/planes/hardware GPU |
| Window system / compositor | prototype | working stacking desktop with damage tracking; polling model, no sync, no vsync, single monitor |
| UI toolkit | prototype | 6 widgets, 2 layouts, fontdue text; no tests, no a11y, const theme |
| GUI apps | prototype | terminal, file manager, editor, browser, procview, viewer, game — functional, single-maintainer quality |
| Userland / libc / std | prototype | real Rust std via fork; newlib for C; static binaries only, no dynamic linking |
| Tooling / CI / docs | usable (for the author) | six-job CI with KVM boot tests, strace, profiler, VM driver; process knowledge partly outside the repo |

**What is missing for a full-featured desktop OS**
GPU-accelerated compositing and a real display driver (KMS/connectors/planes/vsync), a real window protocol with explicit buffer synchronisation and sub-surfaces/popups/DnD, multi-monitor and HiDPI, a production-grade text stack (shaping, bidi, fallback, subpixel), accessibility, IME, user accounts and permissions, a security hardening baseline, dynamic linking and a mainstream libc, modern NIC/Wi-Fi/audio (PipeWire-class) stacks, power management and suspend, internationalisation, and more than one maintainer.

**Maintenance risk: high.** Bus factor 1, 80 active days in 13 months with multi-month gaps (Nov 2025–Jan 2026, Feb–Mar 2026, May–Jul 2026), no commits since 2026-09-25, the runtime crate's repo unreachable, planning state in untracked files. Treat any reuse as a fork.

**Lessons from its mistakes**
- Polling a kernel registry as a "protocol" is simple but costs two list copies per frame and makes damage a multi-reader problem; an event-driven protocol with per-client state avoids both.
- Timer-based frame pacing (`sleep(remaining)`, 1 ms floor) is the root of "5 fps drags" and jitter; a vsync or present-feedback event is the right primitive — edos later added a *counter* wake-up but compositor pacing is still a sleep.
- Letting clients repaint on timers pushed 263 MB/s to the display; "draw nothing when nothing changed" beat every rasteriser optimisation (544 → 23 us for a keystroke).
- A `&dyn Widget` container without downcast and with broadcast events becomes a trap as apps grow (documented by the author).
- Claiming hardware support in the README before anyone booted it undermined trust in the project's otherwise careful numbers.
- One stale sentence in a roadmap (tiny-skia) survived for months because docs are hand-maintained; keep claims next to the code that measures them.
- Process state outside the repository (CLAUDE.md, engram) makes a one-person project opaque to outsiders.

## 7. Open questions / not verified

- **Real hardware**: no evidence either way beyond the contradictory README/HARDWARE-ROADMAP statements. No boot logs from physical machines in-tree.
- **Website** `https://edos.edgl.dev` (incl. `/downloads/`) timed out three times; its claims, screenshots and the QEMU invocation it publishes were not read. The author's blog `edgarluque.com` also timed out.
- **Web search** returned HTTP 429 on both attempts; a third-party write-up (HN, Reddit/r/osdev, LWN, This Week in Rust) may exist and was not found. Release page 2 of `edos-v2` (older releases) was not read.
- **GitHub API** was not used (budget); stars/forks/issues come from one HTML fetch. The one open issue was not read.
- **`edos_rt` source** could not be cloned (repo unreachable); its allocator design is described in `doc/design/allocators.md` but the code was not read. The Rust fork (`edg-l/rust`, branch `edos_std_v3`) was not cloned — the size of the `std` port (`library/std/src/sys/pal/edos/`) is unknown.
- **Numbers**: every performance figure is the author's own, on undisclosed host hardware, in QEMU; nothing was reproduced. The "0.85 s boot" appears only in release notes. The "boot-to-panel 157 → 104 ms" figure's context was not read in full.
- **Compositor behaviour under load** (drag fps after the fixes, 1080p cost) and the tear-free guarantee on virtio-gpu's single buffer were not measured here.
- **Cargo.lock / crate count**: 148 manifests counted; whether all 136 program crates produce a binary in the ISO was not verified (README says 128 programs).
- **Licence of bundled fonts** (Lato, JetBrains Mono) is not recorded in the repository; both are OFL-licensed upstream to my knowledge, but that was not verified in this session.
- Shell privilege does **not** extend to `/dev/fb`, shm mapping or `window_list` (verified: no checks in `kernel/src/syscalls/shm.rs`, `kernel/src/fs/devfs/mod.rs` has no permission/uid/owner code, `sys_window_list` has no caller check). Only `trunk` at the pinned SHA was examined; unpushed local work, if any, is invisible.
- The precise list of what the one open GitHub issue says, and the content of the older releases on page 2 of `edos-v2/releases`, were not read.

## 8. Sources

**Repository (clone at `3580f7d406488b3c9f3e6ca41f79c407aec0fba3`, 2026-11-30T14:01:36Z)**

- `README.md`, `LICENSE`, `GNUmakefile`, `limine.conf`, `GUI_PLAN.md`, `ideas.txt`, `rust-toolchain.toml`, `.gitignore`, `toolchain/edos.pin`
- `kernel/Cargo.toml`, `kernel/rust-toolchain.toml`, `kernel/Cargo.lock`, `kernel/linker-x86_64.ld`
- `kernel/src/main.rs`, `boot.rs`, `allocator.rs`, `memory/mod.rs`, `memory/frame_allocator.rs`, `thread/runqueue.rs`, `thread/scheduler.rs` (head), `thread/sched_test.rs` (head), `syscalls/mod.rs` (function list), `syscalls/table.rs`, `syscalls/window.rs`, `syscalls/shm.rs` (grep), `window/{registry,input,shell,grab}.rs`, `graphics/mod.rs`, `graphics/framebuffer.rs` (function list), `drivers/mod.rs`, `drivers/block_io.rs`, `drivers/pci/manager.rs`, `drivers/virtio/gpu.rs` (grep), `drivers/usb/xhci/mod.rs` (grep), `drivers/{keyboard,mouse}/mod.rs` (grep), `net/stack.rs`, `net/device.rs`, `net/tcp.rs` (grep), `fs/block_device.rs`, `fs/devfs/mod.rs` (trait + registrations), `fs/gpt.rs` (enum), `fs/efs/mod.rs` (grep), `debug/lock_order.rs` (grep), `loader` (via doc)
- `libs/window-abi/src/lib.rs`, `libs/window-abi/Cargo.toml`, `libs/syscall-abi/Cargo.toml`, `libs/libgloss-edos/README.md`, `libs/intrusive_list` (listing)
- `programs/Cargo.toml`, `programs/.cargo/config.toml`, `programs/Cargo.lock` (package names), `programs/{edos_render,edos-wm,edos_lib,edos-taskbar,edos-terminal,edos-web,edos-edit,edos-grab,edos-init,edos-files}/Cargo.toml`
- `programs/edos_render/src/{lib,graphics,surface,text,font,theme,window}.rs`, `widgets/{mod,container}.rs`, `widgets/layout/mod.rs`
- `programs/edos-wm/src/{compositor,session,dirty,frametime}.rs`, `input.rs` (grep)
- `programs/edos-init/src/{main,service}.rs` (grep)
- `doc/kernel-architecture` is at `doc/design/kernel-architecture.md`; also `doc/HARDWARE-ROADMAP.md`, `doc/ci.md`, `doc/PROGRAMS.md`, `doc/WORKING-NOTES.md` (headings + §289-323, §1127-1222), `doc/fsbench.md` (tables), `doc/efs.md` (head), `doc/design/wm-damage.md` (full), `doc/design/dynamic-linking-and-libc.md` (head), `doc/design/allocators.md` (grep), `doc/AUDIT.md` (headings), `doc/invariants/lock-order.md` (headings), `doc/profiling.md` (headings), `doc/bugs/` (list), `doc/rust-style.md` (grep), `doc/ROADMAP-CLEANUP.md` (grep)
- `.github/workflows/{ci,iso,toolchain}.yml`, `.github/dependabot.yml`
- `scripts/host-tests`, `scripts/guest-check` (SUITES), `scripts/edos-vm` (size)
- Commit history via `git log` (authors, dates, tags, per-quarter counts, grep for AI-tooling trailers → only the dependabot commit)

**Web (all fetched 2026-11-30)**

- https://github.com/edg-l/edos — 2 stars, 0 forks, 1 open issue, 1 watching, 1,673 commits
- https://github.com/edg-l?tab=repositories — author profile, 155 repositories, `edos` description
- https://github.com/edg-l/edos-v2/releases — releases v0.5.0 … v0.8.0, `edos-toolchain`
- https://crates.io/api/v1/crates/edos_rt — 53 versions, 0.0.1 (2025-09-28) … 0.0.54 (2026-08-18), MIT OR Apache-2.0, 5,096 downloads
- Unreachable/timed out: https://github.com/edg-l/edos_rt (git clone), https://edos.edgl.dev, https://edos.edgl.dev/downloads/, https://edgarluque.com/tags/
- Rate-limited (HTTP 429): WebSearch ×2, web reader ×1

---

## Addendum — corrections after independent verification (2026-11-30)

Verification report: [`verify/03-edos.md`](verify/03-edos.md). Fourteen decision-relevant claims
were re-checked against the clone by a second party: twelve confirmed, two corrected, none
refuted. Corrections and qualifications:

1. **§2.10 and §6, layouts.** "Box layouts only" is wrong: a `GridLayout` exists
   (`programs/edos_render/src/widgets/layout/grid.rs`, 389 lines) and nothing in the tree uses
   it; `LinearLayout` is used only by the `wintest` program.
2. **§3, the scheduler figure.** The 1,008 µs → 11 µs p95 wake latency is *not* a
   before-and-after gain. 11 µs is what the measured thread obtains while requesting a 250 µs
   slice through `sched_setattr`, as the two competing threads keep the 1 ms default; at
   default settings the p95 behind two hogs remains about 1,008 µs (`doc/SCHED-ROADMAP.md`
   lines 1226–1229; `kernel/src/thread/runqueue.rs` lines 26–29). Read as: per-thread slice
   requests are mandatory for latency-sensitive work, not an optimisation.
3. **§2.6, the e1000e driver.** `kernel/src/drivers/e1000e/mod.rs` line 395 binds only PCI ID
   8086:10D3 — the 82574L that QEMU emulates. The README's "works on real Intel I219/I218/I217
   NICs" cannot be true without a change; the hardware roadmap's "nobody has booted it on real
   hardware yet" is the statement the code supports.
4. **§5, sizes.** The text, font, theme, icons and image modules total 1,614 lines (not about
   1,650); `dirty.rs` is 181 (not 182); `frametime.rs` is 338 (not 330). The rest are exact.
   `dirty.rs`, `intrusive_list` and `efs-common` have no dependencies; `surface.rs` and the text
   modules are tied to the rest of `edos_render`.
5. **Qualifications that do not change conclusions.** 80 active days by author date (79 by
   committer date). The display path is 17,947–18,001 lines depending on what is counted. Only
   two of the six CI jobs boot a guest; the other four build and lint. The window module also
   serves the two clipboard syscalls (284, 285). The `std` fork is 63 files, +2,853 −44 lines —
   27 EDOS-only files and 36 modifications — on Rust 1.99.0 (`doc/rust-fork-rebase.md` line 13):
   a second data point for the cost of a `std` port.
