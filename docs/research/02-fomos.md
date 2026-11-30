> **Soliton research dossier — study 02 of 15.** Prepared 2026-11-30 by an automated researcher from primary sources; evidence classes are defined in [00-methodology.md](00-methodology.md) §3.3. Nothing was built or run. Independent verification: [verify/02-fomos.md](verify/02-fomos.md); any corrections are recorded in the addendum at the end of this file.

# Fomos — deep study notes

STATUS: FINAL (written 2026-11-30, ~14:01–14:57 UTC). Scope note: the assignment text hints at WebAssembly, ACLs and
fast reboot/crash recovery. **None of those exist in Ruddle/Fomos** (keyword search of all `.rs/.c/.toml`: `wasm` → 0
matches; `acl|capabilit|permission|sandbox` → only PCI "Capabilities"; `restart|reboot|crash|checkpoint|snapshot|serialize|save(`
→ 0). They are treated below as *claimed* features; see §2.1, §2.11 and §7.

Evidence-class tags used throughout: **[CODE path:symbol]** read in source · **[DOC url]** project docs/README ·
**[PAPER url]** peer-reviewed paper or preprint · **[CLAIM url]** author/community statement without independent
evidence · **[INFERRED]** my own reasoning. Line numbers refer to the snapshot commit below.

## Snapshot

| Item | Value |
|------|-------|
| Repository | https://github.com/Ruddle/Fomos |
| Clone path | /var/tmp/os-research/repos/fomos (partial clone `--filter=blob:none`, full history, `--is-shallow-repository` = false) |
| HEAD (full SHA) | 336be2d5bb2733f27e593dec70034a4f59650efd |
| HEAD commit date | 2023-09-03T19:56:59+02:00 — "add macOS accelerator option" |
| First commit | ccc05c346eeacc124d23c79beb7742bf8d843c60, 2023-08-21T20:24:33+02:00 — "Initial commit" |
| Default branch | `main` (the only branch) |
| Tags / releases | none in git; GitHub "Releases" section empty |
| Clone time (UTC) | 2026-11-30T14:01:36Z – 14:01:38Z |
| Submodules | none (no `.gitmodules`) |
| Tracked files | 67 |

## 0. Summary card

Fomos (Ruddle/Fomos) is a two-week, one-person experiment by Thomas SIMON (GitHub "Ruddle", Strasbourg, France) that
asks whether an application can be nothing but a **freestanding function** that the kernel calls with one `&mut Context`
argument — no process, no syscall, no libc, no user mode. The whole tree is ~8 kLOC of Rust (≈6.9 kLOC non-blank/
non-comment; real logic ≈4–5 kLOC after two table-heavy files). Everything — kernel, drivers, apps — runs in **ring 0,
one address space, one core**, on a single-threaded async executor woken by a 1 kHz LAPIC timer. Drivers are polling
tasks for virtio-input and virtio-gpu over the modern virtio PCI transport; the display is one **1600×900 software
RGBA framebuffer** shared by all apps and pushed to the scanout with full-frame `TransferToHost2d`+`ResourceFlush` in
a tight loop. Three demo apps are compiled into the kernel image (`include_bytes!`): a PNG wallpaper, a Bézier "ink"
cursor, and a draggable console window with a bitmap font and a toy scripting REPL. There is **no isolation, no
preemption, no storage, no file system, no network, no SMP, no tests, no CI**, and the project stopped 13 days after
its first commit. Its value for a new OS is almost entirely conceptual: the "app = function + explicit Context" ABI
(and the author's blog manifesto behind it), plus a few small reusable snippets. The README's sandboxing,
transparent-restart and quicksave "advantages" are prose — nothing in the tree implements them. Repository status:
**not archived, not renamed, not superseded — dormant since 2023-09-03** (3 years, ~3 months at the time of writing).

| Item | Value | Evidence |
|---|---|---|
| Origin / author | Thomas SIMON, GitHub `Ruddle`, Strasbourg (France); self-described "Software engineer, consultant / Looking for work !"; solo "night time project" | [DOC README.md L1] "You can support this night time project by hiring me for a day time job !"; [CLAIM https://github.com/Ruddle] |
| First commit | ccc05c346eeacc124d23c79beb7742bf8d843c60 — 2023-08-21T20:24:33+02:00 ("Initial commit"); the real code arrived 27 min later as "Code dump" (e53c20a) | [CODE git log] |
| Latest commit | 336be2d5bb2733f27e593dec70034a4f59650efd — 2023-09-03T19:56:59+02:00 ("add macOS accelerator option") | [CODE git log]; API `pushed_at` 2023-09-03T17:57:01Z |
| Latest release | **None.** No git tags, GitHub Releases empty. The only versioned artefact is the side-product crate `fomoscript` 0.2.5 on crates.io (2023-09-04) | API; https://crates.io/api/v1/crates/fomoscript |
| Licence | MIT, "Copyright (c) 2023 Thomas SIMON" (single `LICENSE` at root; no per-file licences, no third-party notices) | [CODE LICENSE] |
| Repository status | **Active flag but dormant**: `archived: false`, `disabled: false`, not a fork, not a mirror; 0 commits in the 13 quarters since (2023-Q4 … 2026-Q4) | https://api.github.com/repos/Ruddle/Fomos (2026-11-30) |
| Governance / funding | None. One contributor, no CONTRIBUTING/CODE_OF_CONDUCT/SECURITY files, no organisation, no sponsorship link; README asks to be hired | [CODE tree]; [DOC README.md] |
| Stated goals | "I wanted to experiment with Non-Unix OS ideas. Exo-kernels are interesting, but it is mostly a theory. This project helps me understand the challenges involved in that pattern." "I am trying to know if it is possible to have an OS-App ecosystem that does not suppose ANY implicit configuration." "I want a flat contract between an app and the OS." | [DOC README.md §Why, §What is unique] |
| Owner's own caveats | "we are a long way from any production use"; security under cooperative scheduling is "the most controversial issue"; "having native GPU driver is near impossible without interest from GPU vendors"; a server OS "is a nice target" | [CLAIM https://github.com/Ruddle/Fomos/issues/1] (2023-08-30) |
| Self-description | "Experimental OS, built with Rust"; "Disclaimer: I am an advanced beginner in kernel development." | [DOC README.md]; [DOC https://thomassimon.dev/ps/3] |
| Stated non-goals / missing | "Permanent storage (should be easy since virtio is already implemented)", "Gpu support (virgl wip)", "Networking", "A nice abstraction for apps to share data and functionnalities between themselves"; "The rest should live in userland." | [DOC README.md §Missing] |
| Architecture only | x86_64, UEFI via `bootloader` 0.11.x, QEMU/KVM with `virtio-vga-gl` + SDL | [DOC docs/BUILD.md]; [CODE bootloader/src/main.rs] |
| Where it continued | Author's blog post "The flat OS kernel utopia" (2023-08-23); `Ruddle/fomoscript` (last crate publish 2023-09-04, repo page "updated Mar 12, 2024"); `Ruddle/taffy` fork (HEAD = the commit pinned in `app_console/Cargo.lock`, i.e. no later change). **No successor OS repo** on the author's account (later repos: RemoteCam, homecatalog, simunda, TMA — none OS-related). No fork carries the work forward (§1). | [CLAIM https://github.com/Ruddle?tab=repositories]; API forks list |

Final state of the tree (what a user gets at HEAD): boots to a wallpaper with a trailing cursor and one console
window; console commands `>pid >time >lang en|fr >reset >help >eval <expr> >repl`; the last two commits (2023-09-03)
only add `docs/BUILD.md` and the macOS `-accel hvf` hint. `app_test` and `app_c` are present but not linked into the
kernel [CODE main.rs:409-410].

## 1. Metrics (measured on the clone, 2026-11-30)

All numbers below are from commands run against the clone at HEAD 336be2d unless a URL is given.

| Metric | Value | Source / command |
|---|---|---|
| Stars | 975 | https://api.github.com/repos/Ruddle/Fomos fetched 2026-11-30 (`stargazers_count`); HTML page agrees |
| Forks | 23 | same (`forks_count`) |
| Watchers (subscribers) | 22 (API) / page shows 9 "watching" | same (`subscribers_count`); the two numbers differ, both recorded |
| Open issues | 5 (0 closed, 0 PRs ever) | https://github.com/Ruddle/Fomos/issues |
| `archived` | **false** | API. Not archived, not disabled, not a fork, `mirror_url` null |
| created_at / pushed_at | 2023-08-21T18:24:32Z / 2023-09-03T17:57:01Z | API |
| updated_at (last star/activity touch) | 2026-11-19T23:02:45Z | API |
| Commits | 20 | `git -C <repo> rev-list --count HEAD` |
| Contributors | 1 (Thomas SIMON) | `git -C <repo> shortlog -sne HEAD` |
| Commit author vs committer | author = Thomas SIMON; committer also shows "GitHub <noreply@github.com>" (web-UI commits) | `git log --format='%cn <%ce>' \| sort -u` |
| Active days | 6 (2023-08-21, 08-27, 08-29, 08-30, 09-02, 09-03) | `git log --format='%ad' --date=short \| sort \| uniq -c` |
| Lifetime | 13 days between first and last commit | derived |
| Repo size | 12,151 KiB (API `size`); dominated by `assets/demo.mp4` 3.66 MB, `bootloader/ovmf` 2.10 MB, `app_background/src/qr.png` 1.56 MB | API + `git ls-tree -r -l HEAD` |

### Commits per quarter

| Quarter | Commits |
|---|---|
| 2023-Q3 | 20 |
| every other quarter (2023-Q4 … 2026-Q4) | 0 |

Command: `git -C <repo> log --format='%ad' --date=format:'%Y-Q' HEAD | sort | uniq -c`. Per month: 2023-08 → 17,
2023-09 → 3. Bus factor: **1**. No co-author trailers (`git log --format='%b' | rg -c 'Co-authored-by'` → 0).

### LOC by language (raw `wc -l`)

Command pattern: `find <repo> -name '<ext>' -not -path '*/.git/*' | xargs wc -l`.

| Language / kind | Files | Lines |
|---|---|---|
| Rust (`.rs`) | 28 | 7,978 |
| C (`.c`) | 1 | 15 |
| Shell (`.sh`) | 2 | 20 |
| TOML | 12 | 252 |
| JSON (target specs, vscode) | 5 | 93 |
| Markdown | 3 | 337 |
| **Total source (rs+c+sh)** | **31** | **8,013** |

Rust refinement: 7,293 non-blank lines (`rg -c '\S' -g '*.rs'` summed); 418 comment-only lines; **6,875 non-blank
non-comment lines** (`find … | xargs cat | rg -v '^\s*(//|$)' | wc -l`). Two files are mostly tables:
`app_console/src/st.rs` (1,921 lines, of which ≈1,530 are the `xmap` key-string table, L54–1585) and
`bootloader/kernel/src/drivers/virtio_gpu.rs` (1,409 lines, of which ≈820 are virgl format/command enums, L588–1409).
Real logic is therefore on the order of 4–5 kLOC. Git's own total for the whole history: 10,373 insertions
(`git diff --shortstat <first> HEAD`).

### Size by top-level directory (bytes of tracked blobs; `git ls-tree -r -l HEAD`)

| Directory | Bytes | Source lines (rs/c/sh/toml/md/json) |
|---|---|---|
| assets (demo.mp4) | 3,660,680 | 0 |
| bootloader (kernel + loader + ovmf 2,097,152) | 2,283,364 | 4,856 |
| app_background (incl. qr.png 1,562,481) | 1,573,141 | 249 |
| app_console | 61,304 | 2,814 |
| app_cursor | 10,335 | 293 |
| app_test | 1,979 | 90 |
| app_c | 618 | 23 |
| docs | 1,821 | 86 |
| root files (README, LICENSE, build.sh, .gitignore, .vscode) | ~10,200 | — |

### Crates

- In-tree: **6 Cargo packages** — `kernel` (`bootloader/kernel`), `loader` (`bootloader`), and four app packages that
  all declare `name = "func"` (`app_background`, `app_console`, `app_cursor`, `app_test`); plus one C program
  (`app_c`). There is **no root Cargo workspace**: `bootloader/Cargo.toml` has `[workspace] members = ["kernel"]` and
  every app carries its own `[workspace]` table, so apps are built one by one by `build.sh`.
- Out-of-tree, author-published: `fomoscript = "0.2.1"` from crates.io (the console's scripting language) and
  `taffy` from `git+https://github.com/Ruddle/taffy#44b858f3f9d6e2dffb4da719d5bf98e92a75af05` (a fork of the taffy
  flexbox crate, version string 0.3.11) — [CODE app_console/Cargo.toml, app_console/Cargo.lock].

### Tests and CI

- **Zero tests**: `rg -c '#\[test\]|#\[cfg\(test\)\]' -g '*.rs'` → 0; `rg 'assert!|assert_eq!|debug_assert'` → 0.
  Every package sets `test = false, bench = false` on its binary.
- **No CI**: `git ls-files | rg -i 'github|gitlab|ci|Makefile|justfile|flake|Dockerfile|clippy|rustfmt'` matches only
  `pci.rs`. No `.github/`, no rustfmt.toml, no clippy config.
- Error handling by count (rg): 25 `panic!(`, 53 `.unwrap()`, 19 `.expect(`, 140 lines containing `unsafe`,
  2 TODO/FIXME markers. The kernel `#[panic_handler]` is `log::error!("{:?}", info); loop {}`
  [CODE bootloader/kernel/src/main.rs:53-57] — any kernel fault halts the machine.
- Reproducibility: `rust-toolchain` files contain the bare string `nightly` (no date pin). Issue #4 "Fails to build"
  (2024-05-20) reports data-layout mismatch, `__stack_chk_fail` and ahash `stdsimd` errors on a 2024 nightly; no
  owner reply [CLAIM https://github.com/Ruddle/Fomos/issues/4]. I did not attempt a build (read-only study).

## 2. Architecture

Fomos is a **single-address-space, single-privilege-level, cooperative** x86_64 kernel. Everything — kernel, drivers
and applications — runs in ring 0 in one address space on one core; "apps" are freestanding Rust functions that the
kernel calls in a round-robin loop. There are no processes, no syscalls, no user mode, no file system, no network.

### 2.1 Kernel model & privilege structure (critical)

- **Monolith, no protection.** The GDT has only kernel code/data segments and a TSS [CODE gdt.rs:8-21]; there is no
  user code/data selector, no `iretq`/`sysret` path, no CPL switch anywhere. The author states it plainly: "Right now
  it is not implemented, any app can casually check the ram of another app" [DOC README.md §Disadvantages/Security].
- **App = function.** ABI: `pub extern "C" fn _start(ctx: &mut Context) -> i32` [DOC README.md §What is unique];
  kernel side `type FuncType = extern "C" fn(arg: &mut Context) -> i32` [CODE app.rs:48]. The ELF entry point is
  `transmute`d into that fn pointer and called directly [CODE app.rs:128-134, 211].
- **No syscalls.** All OS services are C-ABI function pointers inside the `Context` struct
  [CODE app.rs:11-22]: `log`, `calloc`, `cdalloc`, a framebuffer slice `fb`, an `input` snapshot, and `store: &mut
  Option<Box<T>>` for persistent app state. The README's "How about system calls — None" [DOC README.md].
- **Sandboxing is an argued advantage, not an implemented feature.** README §Advantages claims instrumentation /
  sandboxing "for free" because the Context is a struct whose functions can be wrapped [DOC README.md], with
  pseudo-code only. In the tree there is no wrapper, no ACL, no capability object, no per-app Context, no WebAssembly.
  Every app receives the identical Context built in the same loop iteration [CODE main.rs:416-425], including
  `&mut` write access to the **whole** screen buffer.
- **Security plans (prose only):** "I have plans to have data security without context switch, and without giving
  every damn app its own virtual memory stack" [DOC README.md]. In issue #2 the owner calls an interpreter/WASM
  "a very small price to pay for security" but adds a level of indirection, and says "Let's try both approach!"
  (2023-08-31) [CLAIM https://github.com/Ruddle/Fomos/issues/2]. In issue #1 he names security under cooperative
  scheduling "the most controversial issue" (2023-08-30) [CLAIM https://github.com/Ruddle/Fomos/issues/1].
- **Verified vs asserted:** single address space + ring-0 execution + shared heap + shared framebuffer are verified
  in code. Any isolation, ACL, capability or WASM mechanism is asserted only.

### 2.2 Boot path

1. `loader` crate (`bootloader/`) uses `bootloader = "0.11.3"` (lock: 0.11.4, Philipp Oppermann's UEFI/BIOS
   bootloader) with the unstable `bindeps` artifact-dependency feature to link the kernel as a `x86_64-unknown-none`
   binary [CODE bootloader/Cargo.toml, bootloader/build.rs:1-31, bootloader/.cargo/config.toml].
2. `build.rs` writes `uefi.img` and `bios.img`; `bootloader/src/main.rs` runs QEMU with
   `--enable-kvm -nodefaults -m 600M -smp 2 -device virtio-mouse-pci -device virtio-keyboard-pci -nic
   user,model=virtio-net-pci -device virtio-vga-gl -display sdl,gl=on -serial stdio -pflash ./ovmf …`
   [CODE bootloader/src/main.rs:11-48]. `bootloader/ovmf` (2 MiB) is checked in.
3. Kernel entry: `entry_point!(kernel_main, config = &BOOTLOADER_CONFIG)` with `Mapping::Dynamic` physical memory and
   a 128 KiB kernel stack [CODE main.rs:195-202].
4. `kernel_main` [CODE main.rs:204-429]: GDT → IDT → logger (GOP framebuffer + COM1) → `OffsetPageTable` →
   `BootInfoFrameAllocator` → map the first 64 GiB of physical RAM at the offset with 2 MiB pages (L233-270) →
   128 MiB heap → ACPI (RSDP → HPET info → APIC) → LAPIC timer 1 kHz + IOAPIC redirection → `interrupts::enable()`
   (L328) → PCI bus scan → virtio device init → software framebuffer `FB` → async executor with driver tasks + app loop.
5. Boot time is **not measured or published** anywhere I could find; the only "timing" instrumentation is
   `LAST_FLUSH_MS` [CODE virtio_gpu.rs:499-513] whose log line is commented out.
6. Application processors from ACPI are enumerated and logged but never started [CODE main.rs:338-344]; `-smp 2` is
   therefore unused. x86_64 only [DOC docs/BUILD.md].

### 2.3 Execution model (critical)

- **Single-threaded async executor** [CODE task/executor.rs:63-147] of the "Combining Futures with Tasks" /
  "Async/Await" shape from Philipp Oppermann's blog (README credits the blog): `BTreeMap<TaskId, Task>`,
  `crossbeam::queue::ArrayQueue(100)` for ready and spawn queues, `TaskWaker` pushing ids back. `SimpleExecutor`
  with a dummy waker is dead code [CODE executor.rs:8-52].
- **Idle = `hlt`.** When both queues are empty the executor does `interrupts::enable_and_hlt()` and then wakes every
  yielder [CODE executor.rs:128-147]. Since device interrupts are disabled (§2.6) the only wake source is the 1 kHz
  LAPIC timer, so each `yield_once().await` costs up to 1 ms when nothing else is ready.
- **App scheduler** = one async task that loops over a `Vec<App>` and calls each in turn, then steps the input state
  and yields [CODE main.rs:402-426]. `App::call` swaps the app's `Option<Box<()>>` store in and out of the Context
  around the call [CODE app.rs:203-216]. Apps are statically baked into the kernel image with `include_bytes!` from
  prebuilt `app_*/target/x86_64/release/func` artifacts [CODE main.rs:405-411]; there is no loader, no storage, no
  spawn API. `app_test` and `app_c` are commented out of that array.
- **Cooperative by design:** "Apps are cooperative in Fomos, They can just return … and assume that they are gonna be
  called through their only function `start` again soon" [DOC README.md §How about system calls]. No preemption, no
  watchdog: an app that loops or panics hangs the system (app panic handlers end in `loop {}`
  [CODE app_console/src/st.rs:1-12]).
- **Timers:** `TIME_MS` is incremented in the LAPIC-timer handler; `Timer`/`a_sleep` futures register wakers in a
  128-slot array (`add_waker` silently returns slot 0 when full) [CODE interrupts.rs:79-171]; `wait_block(ms)` is a
  busy loop of `nop`s [CODE interrupts.rs:99-115].
- **Scheduling claim vs reality:** README feature list says "No context switches once booted" [DOC README.md] —
  verified in the sense that no ring transition or address-space switch exists; but there *is* a hardware interrupt
  every millisecond.

### 2.4 Memory management (critical)

- **Paging:** one `OffsetPageTable` over the bootloader's page tables [CODE memory.rs:12-35]; the entire physical
  range is mapped read/write at `physical_memory_offset` (64 GiB with 2 MiB pages) [CODE main.rs:233-270]. No
  per-app page tables, no NX enforcement policy, no SMAP/SMEP.
- **Physical allocator:** `BootInfoFrameAllocator` walks the UEFI memory map, hands out 4 KiB frames in batches of 32
  [CODE memory.rs:42-100]. **There is no `deallocate_frame`** — physical pages are never returned.
- **Virtual helpers:** `create_virt_from_phys` (MMIO BARs, counter starting at 0x_5000_0000_0000) and
  `create_identity_virt_from_phys[_n]` (DMA buffers; panics if the requested run is not physically contiguous)
  [CODE main.rs:127-193]. DMA therefore requires physically contiguous allocation obtained by luck of the frame
  allocator order.
- **Heap:** one global `linked_list_allocator::LockedHeap` of 128 MiB at 0x_4444_4444_0000, mapped with the
  `USER_ACCESSIBLE` flag (vestigial) [CODE allocator.rs:41-82]. The comment says "100 KiB" while the constant is
  128 MiB (stale comment).
- **App heap = kernel heap.** Apps declare `#[global_allocator] static mut ALLOCATOR: AllocFromCtx`
  whose two `extern "C"` pointers are re-bound from `ctx.calloc`/`ctx.cdalloc` at the top of every `_start` call
  [CODE app_console/src/st.rs:1883-1921; app_console/src/main.rs:200]. Kernel side, `calloc`/`cdalloc` call the same
  `LockedHeap` [CODE main.rs:82-94]. Memory is shared, unaudited; any app can read/free any other app's objects.
- **ELF loading** [CODE app.rs:57-134]: `xmas_elf` parses a PIE; the image is copied into one 4096-aligned heap
  allocation sized by the highest segment vaddr (`min_virt` forced to 0, L76-81); only `PT_LOAD` is handled; only
  `.rela.dyn` relocations are applied and **every relocation is treated as `R_X86_64_RELATIVE`** (the type field is
  read at L104 but never checked). No symbol resolution, no TLS, no `PT_GNU_STACK`, no verification.
- There is no memory protection, no accounting, no OOM policy (`allocate_frame().unwrap()`), no swap, no
  copy-on-write, no reclamation.

### 2.5 IPC & ABI (critical)

- **ABI = `#[repr(C)] struct Context<'a, T>`** passed by reference across a C function-pointer call
  [CODE app.rs:11-22]. Versioning is "append-only struct + `version: u8`": the README shows an older 5-field Context
  used by `app_test` that still works because new fields were appended [DOC README.md §More about Context]. The
  kernel always writes `version: 1` [CODE app.rs:33] and never branches on it; `app_test` increments its own copy
  [CODE app_test/src/main.rs:37]. The C example uses the same prefix [CODE app_c/main.c].
- Layouts are duplicated by hand in every app's `st.rs` (kernel `Input`/`KeyState`/`InputEvent` vs app copies) with
  no shared crate, no ABI check, no test. `store` is `Option<Box<()>>` on the kernel side and `Option<Box<Store>>` on
  the app side — same niche layout, different types [INFERRED: relies on layout coincidence].
- **No IPC between apps.** README lists "A nice abstraction for apps to share data and functionnalities between
  themselves" as missing [DOC README.md §Missing]. Apps communicate only through the shared framebuffer
  (e.g. `app_console` blurs whatever the wallpaper app drew).
- **libc/std:** none. Apps are `#![no_std]` + `extern crate alloc`, built with `build-std =
  ["core","compiler_builtins","alloc"]` for a custom `x86_64.json` target (`llvm-target: x86_64-unknown-none`,
  `relocation-model: pie`, `panic-strategy: abort`, `disable-red-zone: true`, `+sse3`) and
  `RUSTFLAGS="-C relocation-model=pie -C link-arg=-pie"` [CODE build.sh, app_*/x86_64.json, app_*/.cargo/config.toml].
  Third-party `no_std` crates work (taffy, vek, libm, imagine, noto-sans-mono-bitmap) as long as they only need
  `core`+`alloc`. The C app builds with `gcc -nostdlib -static -fPIE -pie` [CODE app_c/build.sh].
- **Packaging:** none. Apps are build artifacts consumed by the kernel's build (`include_bytes!`); no manifest,
  signature, or runtime install.

### 2.6 Module & driver model (critical)

- No driver framework, no bus abstraction beyond a PCI type, no hot-plug, no power management. Drivers are async
  functions spawned onto the single executor [CODE main.rs:391-400].
- **PCI:** legacy CF8/CFC port I/O, brute-force scan of 256×32×8 [CODE pci.rs:38-100, 192-228]; BAR parsing incl.
  64-bit BARs [CODE pci.rs:142-179]. No ECAM/MMCONFIG.
- **virtio (modern PCI transport, virtio 1.x layout)** [CODE virtio.rs:82-477]: parses `VIRTIO_PCI_CAP_*`
  capabilities (common/notify/device/pci-config), drives `VirtioPciCommonCfg`, sets up split queues. Only two device
  types are recognised: Input (id 18) and GPU (id 16) [CODE virtio.rs:70-79]. No block, no net.
  - Each descriptor, and each ring, gets its **own identity-mapped 4 KiB page** (`len: 4096`) [CODE virtio.rs:365-411].
  - Device→driver interrupts are **disabled**: the avail-ring flags word is set to 1 (`VRING_AVAIL_F_NO_INTERRUPT`)
    [CODE virtio.rs:402-403]; completion is found by polling `next_used()` [CODE virtio.rs:562-580] in a task that
    yields between polls. MSI-X code is commented out [CODE virtio.rs:196-300].
  - GPU driver features = `0b11`; other devices = 0 [CODE virtio.rs:339-346]. No memory barriers around ring
    publication [INFERRED: fine under x86-TSO, not portable].
  - Requests are written by `transmute`-style generic `add_request<T>` (copies any `T` into the descriptor page)
    and completion awaited through a 256-slot `IdWaker` table [CODE virtio_gpu.rs:45-47, 515-586].
- **virtio-input** [CODE virtio_input.rs:11-40]: 40 lines; converts evdev-style events into a global `Input` snapshot
  (absolute/relative pointer, key state).
- **virtio-gpu** [CODE virtio_gpu.rs:49-511]: see §2.10.
- **Virgl** = `CtxCreate` + `ResourceCreate3d` + a single `Submit3d` that creates a surface, binds it and issues one
  `VIRGL_CCMD_CLEAR` [CODE virtio_gpu.rs:260-428]. That is the entire "Nearly support Virgl™" feature; the 3D context
  is never used again and nothing is presented from it. The submit buffer is a fixed `[u32; 512]` (2 KiB).
- **Timer/IRQ:** LAPIC timer in TSC-deadline mode at 1 kHz [CODE main.rs:288-310]; HPET is probed but unused; IOAPIC
  entries 0–23 are redirected to vectors 50–73, but 22 of the 24 handlers are empty logging stubs
  [CODE interrupts.rs:275-373].

### 2.7 Storage & file systems

**None.** README §Missing: "Permanent storage (should be easy since virtio is already implemented)" [DOC README.md].
`.gitignore` mentions `replay.bin`, but no block driver, no partition parsing, no file system, no VFS exists
[INFERRED from the full file list: 67 files, none storage-related]. The README's "Restart, sleep, change of
hardware" advantage (`disk.load(app.id)` / `disk.save(app.id, ctx)`) is explicitly **pseudo-code** [DOC README.md].

### 2.8 Networking

**None.** QEMU is started with `-nic user,model=virtio-net-pci` [CODE bootloader/src/main.rs:26], but the kernel has
no virtio-net driver, no sockets, no TCP/IP stack. README §Missing: "Networking" [DOC README.md].

### 2.9 Userland

Five example apps [DOC README.md §Features], three of which are linked into the kernel at HEAD:

| App | Lang | What it does | Linked at HEAD? |
|---|---|---|---|
| `app_background` | Rust | decodes a bundled PNG (`qr.png`, 1.5 MB, via `imagine`) into `Store`, re-scales it to the full screen every call (nearest neighbour, full-screen loop) [CODE app_background/src/main.rs:42-56] | yes |
| `app_cursor` | Rust | draws a Bézier signed-distance "ink trail" between the last two pointer positions, colour-coded by click state, scanning the full screen per call [CODE app_cursor/src/main.rs:75-103] | yes |
| `app_console` | Rust | draggable/resizable window with frosted-glass blur, taffy flexbox layout, bitmap text, a shell (`>pid >time >lang >reset >help >eval >repl`) and a `fomoscript` interpreter/REPL [CODE app_console/src/main.rs] | yes |
| `app_test` | Rust | logs "Writting from pid: N" each call (oldest Context version) [CODE app_test/src/main.rs] | commented out (main.rs:409) |
| `app_c` | C | logs "[pid:N] Hello from C!" [CODE app_c/main.c] | commented out (main.rs:410) |

No browser, editor, file manager, terminal emulator (the console is a window, not a shell over a file system), or
settings app. No init, no service manager, no user accounts.

### 2.10 Graphics/UI stack (critical)

- **Display path:** virtio-gpu 2D scanout. The driver issues `GetDisplayInfo`, `GetCapsetInfo`, `GetEdid`, then
  **overrides the mode to a hard-coded 1600×900** [CODE virtio_gpu.rs:130-131], creates resource 1
  (`R8G8B8A8_UNORM`), attaches a physically contiguous identity-mapped backing buffer (1 + bytes/4096 pages)
  [CODE virtio_gpu.rs:144-192], `SetScanout` to it [CODE virtio_gpu.rs:196-208], and hands that buffer to the
  kernel's software `FB` via `FB::update(ptr, w, h)` [CODE framebuffer.rs:215-219]. The UEFI GOP framebuffer and
  `FB::flush` are no longer used after boot (`fb.flush` commented out, main.rs:383).
- **Presentation:** a task loops `join!(TransferToHost2d, ResourceFlush)` over the **entire** 1600×900 rectangle as
  fast as the device answers [CODE virtio_gpu.rs:469-509]; a frame-limiter (`while elapsed < 10`) exists only as a
  comment [CODE virtio_gpu.rs:503-506]. No vsync, no damage/flush-rects, no page flipping, no fences — apps draw
  into the scanout buffer while it may be scanned out [INFERRED: tearing possible]. A second task issues
  `TransferToHost2d` in a loop without flush [CODE virtio_gpu.rs:448-468] (purpose unclear).
- **Windowing model:** none. One shared `FBShare { pixels: &mut [RGBA], w, h }` is handed to every app
  [CODE framebuffer.rs:184-227]. Z-order = call order (wallpaper → cursor → console). Windows are an app-level
  convention: `app_console` implements move (drag inside), 4-edge resize (within 10 px), and activation by click,
  entirely itself [CODE app_console/src/main.rs:298-373]. No compositor, no focus manager, no overlapping policy.
- **UI toolkit / renderer:** none. `app_console` uses **taffy** (flexbox) to lay out a 20 px header plus body
  [CODE app_console/src/main.rs:375-450] and then paints with per-pixel loops, calling `taffy.layout()` lookups
  **per pixel** [CODE app_console/src/main.rs:464-515]. Blur is a separable 5-tap Gaussian computed on a ¼-resolution
  two-buffer history [CODE app_console/src/main.rs:113-157, 244-283]. Everything is CPU scalar code; no SIMD, no
  GPU rendering beyond the scanout copy.
- **Fonts/text:** `noto-sans-mono-bitmap` size 16, a single pre-rasterised monospace bitmap, blended with
  `pixel.max(channel)` [CODE app_console/src/main.rs:518-601]. No shaping, no hinting variants, no scaling, no
  sub-pixel AA, one font, one size.
- **Input:** global `Input { mouse_x, mouse_y, keys: [KeyState; 1024], history_ring: [InputEvent; 64] }` copied into
  the Context [CODE globals.rs:24-108]; `KeyState` is a 6-state edge-tracking enum (OnFromOff, OffFromOn,
  OnTransientOff, OffTransientOn) stepped once per app loop. Every app sees all input; the event ring is 64 entries
  so an app that is slow misses events [INFERRED]. Keymap is an embedded 255×6 string table with EN/FR layouts
  [CODE app_console/src/st.rs:54-1598].
- **Frame-rate / boot-time numbers:** none published (see §3).

### 2.11 Reliability & evolution (critical)

- **Fast reboot / crash recovery: NOT implemented.** What the README offers is an argument: because app state lives
  in `Context.store` on the heap and the stack is discarded on every return, "A restart can be made completely
  transparent to an app" and "Quickload and quicksave of an app complete state is trivial" — followed by pseudo-code
  calling `disk.load(app.id)` / `disk.save(app.id, ctx)` [DOC README.md §Advantages/Restart]. No such function
  exists in the tree, there is no block device and no file system (§2.7). What *does* exist is in-RAM persistence
  across calls: `App::call` moves the `Option<Box<()>>` from the `App` into the Context before the call and back
  after it [CODE app.rs:203-216]; the first call starts with `None` (`store: None` in `App::new`, app.rs:200).
- **Kernel panic:** `#[panic_handler]` logs and spins forever [CODE main.rs:53-57]; every CPU exception handler
  (page fault, GP, invalid opcode, double fault…) also panics [CODE interrupts.rs:187-273]. Nothing survives; the
  machine must be reset by the hypervisor. **No timing is claimed anywhere** for reboot or recovery.
- **App crash:** an app's `panic!` handler logs "panic" + message and spins [CODE app_console/src/st.rs:1-12] — one
  faulty app freezes the kernel. There is no supervisor, no restart counter, no isolation.
- **App-level reset only:** the console's `>reset` command drops its own `Store` and returns
  [CODE app_console/src/main.rs:687-692] — an in-memory factory reset of one app, initiated by the app itself.
- **Evolution:** the ABI evolution story is "append fields to `Context`" [DOC README.md §More about Context]. There is
  no stable-ABI crate, no version negotiation, and the kernel never inspects `ctx.version` [CODE app.rs:33].
  Hardware change ("could be made opaque and obvious, in an opt-in manner, again through the Context") is prose
  [DOC README.md].

### 2.12 Tooling & developer experience

- Build: `./build.sh` builds each app with cargo + RUSTFLAGS, then `cargo run --release` in `bootloader/`, which
  builds UEFI/BIOS images and launches QEMU [CODE build.sh, bootloader/src/main.rs]. Requires nightly (unpinned),
  `x86_64-unknown-none` target, `build-std`, SDL-enabled QEMU with virgl (`virtio-vga-gl`, `sdl,gl=on`) and KVM
  [DOC docs/BUILD.md]. `docs/BUILD.md` is marked "Draft version".
- Debug: serial log (`uart_16550`, COM1), `log` crate at `Trace`; an `iced_x86` disassembler dump of an app on load
  behind `App::new(bytes, show=true)` [CODE app.rs:138-194]; a commented-out `int3()` [CODE main.rs:218]; GDB stub
  options commented in the QEMU args. `.vscode/settings.json` wires rust-analyzer to the five Cargo projects.
- No formatter config, no lints config, no CI, no tests (§1).

## 3. Performance evidence

### Published numbers

**None.** The README, `docs/BUILD.md`, the author's blog post, the GitHub issues, the HN and Lobsters threads contain
no boot time, frame rate, latency, memory or throughput measurement. The only timing instrumentation in the tree is a
`LAST_FLUSH_MS` atomic whose `log::info!` is commented out [CODE virtio_gpu.rs:499-513] and commented-out
`"step 0 FB {}ms"` logs in `FB::flush` [CODE framebuffer.rs:246-253]. Nobody — author or third party — has published a
number for Fomos, so nothing has been independently reproduced.

### Constants derivable from code (not measurements)

| Quantity | Value | How derived |
|---|---|---|
| Timer tick (idle wake-up granularity) | 1 ms | `wanted_freq_hz = 1000` [CODE main.rs:308-309]; executor `hlt`s when idle and wakes yielders afterwards [CODE executor.rs:136-144] → each `yield_once().await` can cost up to one tick [INFERRED] |
| Screen size | 1600×900 = 1,440,000 px, RGBA8 | hard-coded override of the display mode [CODE virtio_gpu.rs:130-131] |
| Bytes per presented frame | 5,760,000 (full-frame transfer + flush every loop) | `display_info.pmodes.rect` used as the rect for both commands [CODE virtio_gpu.rs:469-498] |
| Heap | 128 MiB at 0x_4444_4444_0000 | [CODE allocator.rs:46-47] |
| VM | 600 MB RAM, `-smp 2` (second vCPU unused) | [CODE bootloader/src/main.rs:16,21]; [CODE main.rs:338-344] |
| Kernel stack | 128 KiB | [CODE main.rs:198] |
| Driver buffers | 4 KiB per descriptor; 1 + bytes/4096 contiguous pages for the scanout (≈1,407 pages) | [CODE virtio.rs:377-391]; [CODE virtio_gpu.rs:161-165] |
| Executor capacity | 100 tasks per queue; 128 timer wakers; 256 GPU request wakers; 64-event input ring | [CODE executor.rs:77-78]; [CODE interrupts.rs:154-157]; [CODE virtio_gpu.rs:45-47]; [CODE globals.rs:6] |

Per-frame CPU work implied by the code (all on one core, unmeasured): `app_background` re-samples the wallpaper into
all 1.44 M pixels every call [CODE app_background/src/main.rs:44-56]; `app_cursor` runs a 1.44 M-iteration loop
with an early distance test [CODE app_cursor/src/main.rs:75-103]; `app_console` does a 5-tap separable blur at
¼ resolution (360×225) plus a per-pixel window paint that queries the taffy layout for every pixel and re-blits all
text [CODE app_console/src/main.rs:244-283, 464-601]. [INFERRED] This design cannot reach interactive frame rates
outside an accelerator-assisted emulator; it is a demo, not a renderer.

### Qualitative reports (no numbers)

- Issue #1, commenter edimoldovan (2023-09-05), after switching from `virtio-vga-gl`/SDL to plain `virtio-vga` under
  QEMU on an ARM64 host emulating x86_64: it ran "though graphics were slow" [CLAIM https://github.com/Ruddle/Fomos/issues/1].
- BUILD.md: without KVM "emulation [is] extremely slow" [DOC docs/BUILD.md].

### Claimed but never measured

| Claim | Where | Status |
|---|---|---|
| "No context switches once booted" (implied performance benefit) | README §Features [DOC]; HN commenters speculate it "is likely to actually improve performance" [CLAIM HN 37316309] | True as a description (no ring/address-space switch), benefit unquantified; a 1 kHz timer interrupt still occurs |
| "Quickload and quicksave of an app complete state is trivial" / "A restart can be made completely transparent to an app" | README §Advantages [DOC] | Not implemented; pseudo-code only (§2.11). No reboot or recovery time is claimed anywhere |
| "Sandboxing, instrumentation, debugging … A lot of stuff comes free" | README §Advantages [DOC] | Not implemented |
| "Nearly support Virgl™" | README §Features [DOC] | One `VIRGL_CCMD_CLEAR` submitted once; nothing rendered from the 3D context (§2.6) |
| Boot time, frame rate, input latency | — | Never stated |
| "Permanent storage (should be easy since virtio is already implemented)" | README §Missing [DOC] | Not attempted |

## 4. Published evaluations

No peer-reviewed paper, conference talk, thesis or benchmark exists for Ruddle/Fomos. Everything below is community
discussion or author prose. All of it dates from Aug–Sep 2023 except two later bug reports.

| # | Venue, year | Kind | Main findings | Link |
|---|---|---|---|---|
| 1 | Author's blog, 2023-08-23 | Design manifesto ("The flat OS kernel utopia") | Diagnoses modern OSes as "multiple layers of opinionated abstractions" (permissions, audio, HDR, X/GDM/Gnome, snaps) that make apps "increasingly difficult to build, and … decreasingly powerful". Proposes: start from scratch and "build as little as possible"; "What if apps were just functions?"; no implicit std; a single-user OS; kernel should "only … multiplex hardware in the least opinionated way" and implement no "software only" concern (TCP stack as an importable library); adopt mobile-style permission prompts on desktop; "What if nothing was implicit?" Lists "be isolated by default" as a first-class goal — which the code does not deliver. Calls Fomos "mostly a thought experiment" and gives the "probability that any other way will end up being better once implemented" as "near 0". | [DOC https://thomassimon.dev/ps/3] (body is embedded JSON in the page; read with `curl … \| tr '\n' ' ' \| rg -o 'id="jdata"…'`) |
| 2 | Hacker News, 2023-08-30, 382 points, 150 comments | Community critique | Themes: (a) no address-space separation → "there is no safety between executables"; "Either Fomos has no security boundaries, or the security boundary looks a lot like syscalls" (yencabulator); (b) cooperative scheduling: a non-yielding app halts the machine "for good" (danhau); aseipp calls the README's Blender argument "a red herring"; treis suggests reserving one core for the OS; (c) comparisons to unikernels (progval), Classic Mac OS ("It calls you for each event, and you can't block. It sucked." — Animats), exokernels ("I'm not sure you can be an exokernel and cooperatively scheduled" — monocasa); (d) WASM suggested (goombacloud); (e) the loader is "still loaded from ELF executables", so the delta vs. other OSes is only the Context struct (DSMan195276). Author replies: "The opposite could work: OS is cooperative, unless some threshold of resource usage is triggered" — "optimistically cooperative & pessimistically preemptive"; on versioning he prefers "the simplicity in having only one runtime interface"; "An app is its own callback", with "an small app-level executor" as a possible way to regain async. Quotes were read through a summarising fetch of the thread; wording is close to but not guaranteed verbatim. | [CLAIM https://news.ycombinator.com/item?id=37316309] |
| 3 | Lobsters, 2023-08-30, score 21, 8 comments | Expert critique | David Chisnall: exokernels were "rebranded" as hypervisors; the injected function-table resembles a vDSO and "adding a system call is an ABI (and possibly API) breaking change"; the concurrency model is like Contiki's cooperative coroutines; the README presents ideas from "Contiki, Singularity/Midori, Redux" without credit; compat shims end up "in the kernel"; a single app refusing to return froze Windows 3.x. snej: "a naive reimplementation of dynamic libraries" plus coroutines. pointlessone doubts the model for "highly stateful (large GUI) apps" and games; asks about threads/multi-core. No author participation. | [CLAIM https://lobste.rs/s/eoyuf6/fomos_experimental_os_built_with_rust] |
| 4 | GitHub issue #1 "Any future plans? Maybe a server version?", 2023-08-30 → 2023-09-05, 9 comments | Q&A with owner | Owner: server target "nice", easier than desktop; "having native GPU driver is near impossible without interest from GPU vendors"; "we are a long way from any production use"; open questions = security under cooperative scheduling ("the most controversial issue") and "how slim a kernel can be". Also documents that a fresh clone did not run for a newcomer (missing `qemu-system-x86_64`, Homebrew QEMU without SDL, KVM assumptions) — the origin of `docs/BUILD.md`. | [CLAIM https://github.com/Ruddle/Fomos/issues/1] |
| 5 | GitHub issue #2 "maybe using WASM would address the security issues", 2023-08-31 | Suggestion + owner reply | Owner: an interpreter is "a very small price to pay for security" but "adds another level of indirection between the app developer and the hardware"; Wasm "seems like great choice once you accept to ship an interpreter in an OS"; "Let's try both approach!" Nothing implemented. | [CLAIM https://github.com/Ruddle/Fomos/issues/2] |
| 6 | GitHub issue #3 "Some questions about Fomos", 2023-10-02 | Unanswered questions | Threads, kernel size target, plugin system, Raspberry Pi as driver target, cross-platform ergonomics. No owner reply. | [CLAIM https://github.com/Ruddle/Fomos/issues/3] |
| 7 | GitHub issue #4 "Fails to build", 2024-05-20 | Bug report, unanswered | `./build.sh` fails on a then-current nightly: data-layout mismatch of the custom target vs `x86_64-unknown-none` defaults, `undefined reference to __stack_chk_fail`, ahash `feature(stdsimd)` removed. Consistent with the unpinned `nightly` toolchain file. | [CLAIM https://github.com/Ruddle/Fomos/issues/4] |
| 8 | GitHub issue #5 "Unsoundness in to_bytes", 2024-12-04 | Bug report with Miri PoC, unanswered | `pub fn to_bytes<T>(t: &T) -> &[u8]` [CODE virtio.rs:15-21] returns padding bytes as `&[u8]`; Miri flags UB on a struct with padding. | [CLAIM https://github.com/Ruddle/Fomos/issues/5] |
| 9 | Reddit r/rust, 2023-08-29 (u/RuddleWork), 1 point, 0 comments | Self-submission | Link to the repo only. | [CLAIM https://www.reddit.com/r/rust/comments/164li1c/fomos_experimental_rust_os/] (read via https://api.pullpush.io/reddit/search/submission/?ids=164li1c) |
| 10 | In-repo demo `assets/demo.mp4` (3.66 MB) | Video | README: "there are 3 apps running in the video. A background app, a cursor app, and a console app." Not analysed frame-by-frame here (§7). | [DOC README.md L7-9] |

## 5. Reusability inventory

Everything in-tree is MIT (single root `LICENSE`). Sizes are raw `wc -l` of the named files at HEAD. Nothing in the
tree is production quality; the most valuable exports are ideas, listed after the table.

| Component | Path | ~LOC | Licence | External deps | Coupling to this OS (what it assumes) | Portability to another kernel | Integration effort |
|---|---|---|---|---|---|---|---|
| Context-passing app ABI (design + kernel side) | `bootloader/kernel/src/app.rs` (Context L11-46, `App` L48-216) + `app_*/src/st.rs` (Context copy) | ~250 | MIT | `xmas-elf` | direct C call from ring 0 into code in the same address space; `store` typed `Option<Box<()>>` in kernel vs `Option<Box<T>>` in app; layouts hand-duplicated | idea: **high**; code: low | **M** — keep the `#[repr(C)]` shape and `version` byte, replace the loader, and put a real privilege/sandbox boundary under the call |
| ELF loader (PIE, `PT_LOAD`, `.rela.dyn`) | `app.rs:57-134` | 80 | MIT | `xmas-elf` | base vaddr forced to 0; every reloc applied as `R_X86_64_RELATIVE`; code copied into W+X heap; no bounds/permission checks | low | **M** — add reloc-type switch, W^X mapping, alignment, error paths |
| `AllocFromCtx` `GlobalAlloc` shim | `app_console/src/st.rs:1883-1921` (same in `app_background`, `app_cursor`) | 39 | MIT | `core::alloc` only | two `extern "C" fn(size, align) -> ptr` / `fn(ptr, size, align)` supplied by the host, re-bound on every call through a `static mut` | **high** | **S** — works for any freestanding Rust+`alloc` guest hosted by a function-table ABI (WASM host, library OS, hypervisor) |
| Edge-tracking input state machine (`KeyState`, `Input`, 64-event ring) | `bootloader/kernel/src/globals.rs` | 108 | MIT | `crossbeam` `AtomicCell` | one global snapshot copied into each Context | **high** | **S** — swap `GLOBAL<T>` for your own cell; add per-window routing |
| evdev key enum + EN/FR keymap table | `app_console/src/st.rs:54-1804` | ~1,750 | MIT | none | pure data; X11 keysym names resolved by a hand-written `match` (≈22 names → chars) | high (as data) | **S** — prefer real xkb data |
| virtio modern PCI transport | `bootloader/kernel/src/virtio.rs` | 704 | MIT | `x86_64` paging, `alloc` | uses `crate::main` identity-map helpers and `crate::pci::Pci`; one 4 KiB page per descriptor/ring; device interrupts disabled (polling); feature bits `0b11` (GPU) / 0; no memory barriers | low | **L** — needs barriers, full feature negotiation, indirect descriptors, interrupts, a generic DMA allocator |
| virtio-gpu driver + virgl constant tables | `bootloader/kernel/src/drivers/virtio_gpu.rs` | 1,409 (≈590 logic) | MIT | `x86_64`, `futures`, `spin`, `lazy_static` | depends on `FB`, `Spawner`, `yield_once`, identity-mapped contiguous memory; 1600×900 hard-coded | low | **L** — useful as a typed checklist of command structs; verify every layout against the spec (`debug_name: [char; 64]` at L771 is 256 bytes where the spec has 64) |
| virtio-input driver | `bootloader/kernel/src/drivers/virtio_input.rs` | 40 | MIT | `crate::virtio`, `globals::INPUT` | writes the global `Input` | medium | **S** |
| Single-threaded async executor + `yield_once` | `bootloader/kernel/src/task/executor.rs`, `task/mod.rs` | 237 | MIT | `futures`, `crossbeam` `ArrayQueue`, `lazy_static`, `x86_64` `hlt` | idle path does `enable_and_hlt`; fixed queues of 100 | high | **S** — but it is Philipp Oppermann's blog executor; use a maintained one |
| Timer/waker plumbing (`TIME_MS`, `Timer`, `a_sleep`, `wait_block`) | `bootloader/kernel/src/interrupts.rs:78-175` | ~100 | MIT | `futures` `AtomicWaker`, `spin`, `lazy_static` | global 128-slot waker array, wake-all on every tick; `wait_block` busy-spins | medium | **S** |
| x86 bring-up (GDT/IDT, LAPIC/IOAPIC, PCI CF8 scan, offset paging, frame allocator, heap, serial logger, GOP writer) | `gdt.rs`, `interrupts.rs`, `local_apic.rs`, `ioapic.rs`, `pci.rs`, `memory.rs`, `allocator.rs`, `logger.rs`, `serial.rs`, `framebuffer.rs` (writer) | ≈1,050 | MIT | `x86_64` 0.14, `acpi` 4.1, `raw-cpuid`, `linked_list_allocator`, `uart_16550`, `noto-sans-mono-bitmap`, `conquer-once`, `spinning_top` | blog-series baseline plus additions; 64 GiB offset mapping; frames never freed; 24 copy-pasted IRQ stubs | low (x86_64 only) | **M** — fine as a reference; the upstream blog and `x86_64` crate examples are equally good |
| Console app (window drag/resize, frosted blur, bitmap text blit, shell, REPL host) | `app_console/src/main.rs` | 815 | MIT | `taffy` (fork), `fomoscript`, `vek`, `noto-sans-mono-bitmap` | draws into the shared screen; closure keeps a raw pointer into its own `Store` | medium | **S–M** — demo code, algorithmically naive |
| Wallpaper scaler, Bézier cursor | `app_background/src/main.rs`, `app_cursor/src/main.rs` | 172 | MIT | `imagine`, `vek`, `libm`, `arrform` | shared screen | medium | **S** |
| `fomoscript` interpreter (external crate) | https://github.com/Ruddle/fomoscript @ 4093646cd451fe7bba855379299a30b47d846e19; crates.io 0.2.5 | not measured | MIT | `no_std` per repo description | none; API seen at call sites: `Ctx::new`, `insert_code`, `parse_next_expr`, `eval`, `set_var_absolute`, native fn `Rc<dyn Fn(N,N,N,N)->N>` | high | **S–M** — a toy; source not read |
| `taffy` fork (external) | https://github.com/Ruddle/taffy @ 44b858f3f9d6e2dffb4da719d5bf98e92a75af05 (= HEAD, = lockfile pin) | n/a | MIT | — | fork of taffy 0.3.x with `alloc`,`flexbox` | high | **S** — use upstream taffy |

### Ideas worth copying even if the code is not reused

1. **One explicit capability Context as the *entire* app ABI.** A `#[repr(C)]` struct of function pointers and handles
   passed to the entry function makes every side effect visible in the type [CODE app.rs:11-22]. Per-app ACLs then
   reduce to *constructing a different Context per app* — wrap or replace functions (the README's `alloc_log`
   example) [DOC README.md §Advantages]. Fomos never does this (one identical Context for all apps, built in the loop
   [CODE main.rs:416-425]); **who would create the ACLs is the open design slot**: in a new OS the launcher/compositor
   builds the Context from a manifest plus user grants, and a sandbox boundary underneath enforces it.
2. **Append-only, prefix-stable ABI + `version` field** — an old 5-field Context still runs [DOC README.md §More about
   Context; CODE app_test/src/main.rs:10-17]. Cheap forward compatibility, but it needs real version negotiation and a
   layout test (Fomos has neither).
3. **App = re-entrant function + explicit persistent `store`; the stack is scratch.** Makes "checkpoint the app"
   conceptually equal to "save the store". **Lesson from its failure mode:** Fomos's store is an opaque `Box<T>`
   holding pointers (`Vec`, `Rc`, a raw pointer into itself [CODE app_console/src/main.rs:647-655]) and is therefore
   *not* serialisable — the "quicksave is trivial" claim cannot hold for real apps. To make it true, app state must
   live in a flat linear memory (a WASM instance) or a relocatable heap; otherwise a CRIU-style snapshot is needed.
4. **Polled input snapshot with per-key edge detection** shared with apps (game-style) — simple and low-latency;
   add a focus/router and per-app queues instead of one 64-entry global ring.
5. **One full-screen RGBA buffer as the universal app surface** — the smallest possible GUI contract; usable only
   with a compositor that owns buffers, plus damage tracking and double buffering.
6. **"Optimistically cooperative & pessimistically preemptive"** (author, HN): cooperative by default, escalate to
   preemption/kill on a resource threshold. In the same family as watchdog/budget schedulers [INFERRED analogy].
7. **Apps are ordinary `cargo build --target x86_64.json` PIE binaries — no linker script, no std, no libc**; the host
   relocates them. Third-party `no_std` crates work unchanged; a C program needs only `gcc -nostdlib -fPIE -pie`
   [CODE app_c/build.sh]. Good developer ergonomics worth preserving.
8. **Freestanding Rust `alloc` through two function pointers** (`AllocFromCtx`): a host can give memory to a `no_std`
   guest with no platform layer at all — directly applicable to WASM hosts and library-OS designs.
9. **Driver tasks that poll and yield** keep the kernel free of interrupt reentrancy, at the price of up to one timer
   tick per poll and CPU burn — "drivers are async tasks" is the keepable half, polling is not.
10. **The blog's scoping questions** (single-user OS; kernel multiplexes hardware only and ships no "software-only"
    concern; mobile-style permissions; nothing implicit) are a useful checklist — tempered by the Lobsters/HN
    objections that compatibility then migrates into the kernel and that threads, multi-core and stateful GUI apps are
    unaddressed.

## 6. Critical assessment

### Strengths

- **Small and legible.** A complete boot-to-GUI image in ≈5 kLOC of real logic; the kernel can be read in an hour.
- **Candid documentation.** The README has explicit "Disadvantages" (security not implemented; cooperative vs
  preemptive) and "Missing" (storage, GPU, networking, IPC) sections, and the blog calls the project "mostly a thought
  experiment" with "near 0" odds.
- **It demonstrates something real:** freestanding Rust *and C* programs using `alloc` and off-the-shelf `no_std`
  crates purely through a struct of function pointers — no libc, no std, no syscall — and running third-party layout
  (taffy) and image-decoding (imagine) code that way.
- **Modern virtio from scratch:** PCI capability walk, common-config queue setup, virtio-gpu 2D pipeline with a
  virgl context, virtio-input, in ≈2 kLOC, working under QEMU with GL (demo video; two outsiders ran it in issue #1).
- **An original, clearly argued framing** of "app as function / Context as the whole contract", with a worked
  forward-compatibility example (old Context still running).

### Weaknesses

- **No isolation at all.** Apps execute in ring 0 with the full machine visible; the heap is shared; app code runs from
  pages mapped `PRESENT|WRITABLE` [INFERRED from allocator.rs:72-74 + app.rs:79 — no W^X]. The README admits it.
- **No preemption or watchdog.** Any infinite loop or panic in any app or driver freezes the machine; the kernel
  panic handler spins forever [CODE main.rs:53-57].
- **Not a general-purpose OS:** no storage, file system, network, SMP (second vCPU unused), power management, wall
  clock, users, or installable apps (apps are `include_bytes!`-baked into the kernel image).
- **No tests, no CI, unpinned `nightly`** — reported unbuildable nine months later (issue #4), never answered.
- **Visible soundness/correctness problems** (by reading): `to_bytes` UB (issue #5, Miri PoC); `transmute` of an ELF
  entry to a fn pointer [CODE app.rs:128-134]; all relocations treated as `R_X86_64_RELATIVE` [CODE app.rs:99-123];
  one `static mut none` used as the store cell for every app [CODE app.rs:23-40]; `debug_name: [char; 64]` [CODE
  virtio_gpu.rs:771]; 24 copy-pasted IRQ handlers of which 22 are empty; `IO_APIC_0` single cell for all IOAPICs
  [CODE ioapic.rs:7-25]; stale comments ("100 KiB" heap that is 128 MiB).
- **GUI stack is a demo:** one shared framebuffer with z-order = call order, no compositing, no damage, no vsync,
  full-screen software redraw and full-frame device transfer on every loop, per-pixel layout queries, one 16 px
  monochrome bitmap font, no input focus.

### Engineering risks if built upon

Unsound loader/ABI layer; cross-app raw pointers; DMA without barriers or IOMMU; reliance on QEMU-specific device
behaviour (hard-coded 1600×900, feature bits `0b11`/0, no `VIRTIO_F_VERSION_1` visible among negotiated features
[INFERRED from virtio.rs:339-346]); no recovery path from any fault; an ABI duplicated by hand in every app with no
shared crate or layout test.

### Maturity by subsystem

| Subsystem | Rating | Justification |
|---|---|---|
| Boot, paging, heap, interrupts/APIC | research demo | boots in QEMU/UEFI only (per reports); frames never freed; every fault panics |
| Scheduler / execution model | research demo | single-threaded cooperative round-robin; no preemption, no SMP |
| App loader & ABI | research demo | static PIE + RELATIVE relocs only; hand-duplicated layouts; no install path |
| virtio transport | prototype (QEMU-only proven) | modern layout works under QEMU; polling-only, no barriers, one page per descriptor |
| virtio-gpu display path | prototype (QEMU-only proven) | 2D scanout + continuous full-frame flush; hard-coded mode |
| GPU acceleration (virgl) | research demo | one clear command, never presented |
| Input | research demo | virtio keyboard/mouse → global snapshot; no focus, 64-event ring |
| Windowing / compositor | absent | windows are an app convention |
| UI toolkit / text | research demo | taffy for one window; 16 px bitmap font |
| Applications | research demo | wallpaper, cursor, console/REPL; no browser, editor, file manager |
| Storage / file system | absent | — |
| Networking | absent (device attached in QEMU, no driver) | — |
| Security / isolation | absent | stated as unimplemented |
| SMP / power / timekeeping | absent | HPET probed, unused; APs never started |
| Tests, CI, release engineering | absent | 0 tests, 0 CI, no tags, unpinned toolchain |

### What is missing for a full-featured desktop OS

Practically everything except the boot path and a scanout: a privilege boundary (address spaces or a WASM runtime)
with IPC; preemptive, multi-core scheduling; storage drivers and a file system; a network stack; a display model
(per-window buffers, compositor, vsync, damage, real GPU rendering); a UI toolkit with shaped text; input routing and
focus; app packaging/installation; real-hardware drivers; update/signing/security story; tests, CI, pinned toolchains.

### Maintenance risk

**Maximal.** Bus factor 1; last commit 2023-09-03; last owner reply in the tracker 2023-09 (issue #1); issues #3, #4
and #5 (through 2024-12) unanswered; the author's profile reads "Looking for work !" and none of his later repositories
is OS-related; of 23 forks none shows substantive divergence (same 12,151 KiB size, ≤2 stars). Treat the repository as
frozen; anything reused must be re-validated from scratch.

### Lessons from its mistakes

1. **Do not list advantages you have not built.** "Sandboxing… Restart… comes free" met a code base with none of it,
   and the community critique (HN, Lobsters) targeted exactly that gap first.
2. **Cooperative-only in a shared address space is a non-starter for general-purpose use.** Build the boundary first
   (preemption, isolation — possibly WASM, as issue #2 proposes), then keep the Context idea as the ABI *on top* of it.
3. **Persistence needs serialisable state.** An opaque pointer-rich `Box<T>` store cannot be quicksaved; design app
   state as flat/relocatable memory from day one if transparent restart is a goal.
4. **Pin the toolchain and add a boot smoke test in CI**, or the project stops building within a year.
5. **Generate the ABI from one source and layout-test it**; hand-copied `#[repr(C)]` structs in five places drift.
6. **Even a demo should let a compositor own buffers** — shared-screen, per-pixel redraw cannot scale.
7. **Know the prior art** (Chisnall's point): library OS / exokernel / Contiki protothreads / Windows 3.x / Classic Mac
   OS already mapped cooperative, callback-driven multitasking and its failure modes.

## 7. Open questions / not verified

1. **Never built or run** (read-only study, rule 1). Boot time, frame rate, input latency and memory use are unknown;
   whether HEAD builds on a 2026-11 nightly is unknown (issue #4 reports it did not build in 2024-05). All
   "it runs" statements rest on the author's demo video and on two outsiders' reports in issue #1 (Sept 2023).
2. **`assets/demo.mp4` not viewed.** Only the README's description of it was used.
3. **Possible name collision — unconfirmed.** A web-search summary asserted a *second, unrelated* OS named "Fomos"
   that embeds Wasmtime and runs WASM "in kernel space" with a Context instead of syscalls, at
   `https://github.com/fomos-rs/fomos`, covered by fasterthanlime (2023-04-25) and InfoQ (2023-06). I could **not**
   verify this: the URL returns 404 (both `git clone` and fetch), `fasterthanli.me` was unreachable from this host
   (HTTP 000), HN Algolia (title and URL searches for "fomos") and Lobsters search show only Ruddle/Fomos, and the
   Reddit submission the summary cited is by `RuddleWork` and links to Ruddle/Fomos. The search tool also produced two
   mutually inconsistent attributions, so it is not reliable here. **Do not attribute WASM sandboxing or ACLs to
   Ruddle/Fomos**; if the synthesis needs the WASM variant, it must be sourced separately.
4. **Forks not diffed.** The API returned 20 of 23 forks (list truncated); all have the upstream size (12,151 KiB) and
   ≤2 stars, so [INFERRED] none diverged substantially. The three with a later `pushed_at` (artisdom 2024-11-14,
   westernbear 2024-08-11, lordunix 2024-06-03) were not inspected.
5. **External crates not read:** `Ruddle/fomoscript` source, and the diff of `Ruddle/taffy` vs upstream taffy. The
   per-version download figures for `fomoscript` came through a summarising fetch; only the crate totals (8,758 all
   time, 23 recent, 7 versions 0.1.0→0.2.5 between 2023-08-31 and 2023-09-04, MIT) were checked against the API JSON.
6. **virtio conformance.** Whether QEMU accepts the feature negotiation as written (`driver_feature = 0b11` for the
   GPU, 0 for input; `VIRTIO_F_VERSION_1` not visibly set) and whether the transport is correct on real hardware was
   not verified. The single virgl clear is never presented, so its effect is unobservable from the code.
7. **Quotes.** HN/Lobsters/issue text was read through summarising fetches; short quotes are close to the original
   but not guaranteed verbatim. The blog post text was extracted directly from the page's embedded JSON.
8. **Counters.** GitHub's HTML page shows "9 watching" while the API reports `subscribers_count: 22`; both are recorded,
   not reconciled. Star history was not retrieved.
9. **Timing of "yield".** The claim that an idle `yield_once()` costs up to one 1 ms tick is derived from
   `Executor::run` [CODE executor.rs:128-147], not measured; when other tasks are ready the executor does not `hlt`
   and yielders are woken immediately, so the app loop cadence depends on device completion timing.
10. **Run-time behaviour of the blur/taffy path** (e.g. whether `get_rect` per pixel is as slow as it reads) is
    inferred, not measured.

## 8. Sources

### Repository and commit hashes

- https://github.com/Ruddle/Fomos — clone at `/var/tmp/os-research/repos/fomos` (2026-11-30T14:01:36Z).
  - HEAD `336be2d5bb2733f27e593dec70034a4f59650efd` (2023-09-03T19:56:59+02:00, "add macOS accelerator option")
  - first commit `ccc05c346eeacc124d23c79beb7742bf8d843c60` (2023-08-21, "Initial commit"); `e53c20a` ("Code dump", +27 min)
  - 20 commits, all listed in §1; no tags.
- Files read in full: `README.md`, `LICENSE`, `docs/BUILD.md`, `build.sh`, `.gitignore`, `.vscode/settings.json`,
  `bootloader/{Cargo.toml,build.rs,src/main.rs,.cargo/config.toml,rust-toolchain}`,
  `bootloader/kernel/{Cargo.toml,Cargo.lock}`, and every file under `bootloader/kernel/src/` (`main.rs`, `app.rs`,
  `allocator.rs`, `framebuffer.rs`, `gdt.rs`, `globals.rs`, `interrupts.rs`, `ioapic.rs`, `local_apic.rs`, `logger.rs`,
  `memory.rs`, `pci.rs`, `serial.rs`, `virtio.rs`, `task/executor.rs`, `task/mod.rs`, `drivers/mod.rs`,
  `drivers/virtio_gpu.rs`, `drivers/virtio_input.rs`); `app_background/{Cargo.toml,Cargo.lock,.cargo/config.toml,
  .cargo_x86/config.toml,x86_64.json,rust-toolchain,src/main.rs,src/st.rs}`; `app_console/{Cargo.toml,Cargo.lock,
  .cargo/config.toml,x86_64.json,src/main.rs,src/st.rs}`; `app_cursor/{…,src/main.rs,src/st.rs}`;
  `app_test/{…,src/main.rs}`; `app_c/{README.md,build.sh,main.c}`.
- Not opened: `assets/demo.mp4`, `app_background/src/qr.png`, `bootloader/ovmf` (binary blobs).

### Web (all fetched 2026-11-30)

- https://api.github.com/repos/Ruddle/Fomos (2 calls; first timed out) and
  https://api.github.com/repos/Ruddle/Fomos/forks?sort=stargazers&per_page=100 (1 call) — 3 of the 4 permitted API calls used.
- https://github.com/Ruddle/Fomos · https://github.com/Ruddle/Fomos/issues · …/issues/1 …/issues/2 …/issues/3 …/issues/4 …/issues/5
- https://github.com/Ruddle (profile) · https://github.com/Ruddle?tab=repositories&type=source · https://github.com/Ruddle/Ruddle.github.io
- https://crates.io/api/v1/crates/fomoscript · `git ls-remote` on https://github.com/Ruddle/fomoscript (HEAD 4093646cd451fe7bba855379299a30b47d846e19) and https://github.com/Ruddle/taffy (HEAD 44b858f3f9d6e2dffb4da719d5bf98e92a75af05)
- https://thomassimon.dev/ps/3 ("The flat OS kernel utopia", 2023-08-23; body in `<script id="jdata" type="application/json">`) · https://thomassimon.dev/rss
- https://news.ycombinator.com/item?id=37316309 · https://hn.algolia.com/api/v1/search?query=fomos&tags=story&hitsPerPage=50 · https://hn.algolia.com/api/v1/search?query=fomos&restrictSearchableAttributes=url&hitsPerPage=30
- https://lobste.rs/s/eoyuf6/fomos_experimental_os_built_with_rust · https://lobste.rs/search?q=fomos
- https://api.pullpush.io/reddit/search/submission/?ids=164li1c (→ https://www.reddit.com/r/rust/comments/164li1c/fomos_experimental_rust_os/)
- Attempted, failed: https://github.com/fomos-rs/fomos (404), https://fasterthanli.me/articles/you-cant-do-that-in-a-kernel-or-can-you (unreachable from this host),
  https://www.reddit.com/… (403), https://github.com/Ruddle/Fomos/forks (JS-rendered, empty via fetch).

### Commands used for measured numbers (repo = `/var/tmp/os-research/repos/fomos`)

```
git -C <repo> rev-parse HEAD; git -C <repo> rev-list --count HEAD; git -C <repo> shortlog -sne HEAD
git -C <repo> log --format='%ad' --date=format:'%Y-Q' HEAD | sort | uniq -c
git -C <repo> diff --shortstat ccc05c346eeacc124d23c79beb7742bf8d843c60 HEAD
find <repo> -name '*.rs' -not -path '*/.git/*' | xargs wc -l            # 7,978
rg -c '\S' <repo> -g '*.rs' --no-filename | awk '{s+=$1} END {print s}'  # 7,293
find <repo> -name '*.rs' -not -path '*/.git/*' | xargs cat | rg -v '^\s*(//|$)' | wc -l   # 6,875
rg -c '#\[test\]|#\[cfg\(test\)\]' <repo> -g '*.rs'                      # 0
rg -n -i '<pattern>' <repo> -g '*.rs' -g '*.c' -g '*.toml'               # absence checks in §2/§7
git -C <repo> ls-tree -r -l HEAD | awk '{ split($5,a,"/"); s[a[1]]+=$4 } END { for (k in s) print s[k], k }'
```

---

## Addendum — corrections after independent verification (2026-11-30)

Verification report: [`verify/02-fomos.md`](verify/02-fomos.md). Thirteen decision-relevant claims were re-checked against the clone and the web by a second party: nine confirmed, four corrected, none refuted or unverifiable. The corrections:

1. **§2.11 and §7, absences.** "restart, crash, snapshot and save( occur nowhere" holds for every `.rs`, `.c` and `.sh` file. The words do occur in prose — `README.md` lines 165–188 and 212–213, and once in `Cargo.lock` (`wasi-snapshot-preview1`). The conclusion is unchanged: no code implements sandboxing, instrumentation, restart or quicksave.
2. **§2.10, display path.** The scanout is driven by two concurrent tasks, a transfer loop and a flush loop (`bootloader/kernel/src/drivers/virtio_gpu.rs:448–509`), not by one loop. 5.76 MB is the resource extent the transfer covers; the flush is a scanout request that carries no pixel data, and neither command makes the guest copy 5.76 MB. A `backbuffer` exists (`framebuffer.rs:179`) and is never used. There is still no vsync, no damage tracking and no double buffering.
3. **§1, issues.** "Fails to build" describes issue #4 only (2024-05-20, unpinned nightly, no owner reply). Issue #3 is "Some questions about Fomos"; issue #5 is "Unsoundness in to_bytes", a function that is never called.
4. **§7, namesakes.** There is no `fomos-rs` organisation and no WebAssembly OS named Fomos; the search-engine summaries that suggested one were not evidence. A third-party derivative does exist: **Agave OS** (`load1n9/agave`, "Started from Fomos", a WebAssembly/WASI runtime; 17 stars; last commit 2026-04-26). The WebAssembly-sandbox lineage is therefore Redshirt → Fomos (the capability `Context`) → Agave OS, and not Fomos itself.
