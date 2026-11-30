# verify-fomos — independent verification notes (2026-11-30)

Verifier pass over Ruddle/Fomos, primary sources only (the clone + the web). The report
`notes/fomos.md` was not opened. Read-only: nothing was built, run or modified inside the clone.
Three GitHub API calls were used in total (repository record, `/users/Ruddle/repos`,
`/search/repositories?q=fomos+in:name`); everything else came from git, rg, HTML pages, raw
files, the commits atom feed and the Wayback Machine.

## 0. Clone state

```
$ git -C /var/tmp/os-research/repos/fomos log -1 --format='%H %cd'
336be2d5bb2733f27e593dec70034a4f59650efd Sun Sep 3 19:56:59 2023 +0200

$ git -C /var/tmp/os-research/repos/fomos branch -a -vv
* main                336be2d [origin/main] add macOS accelerator option
  remotes/origin/HEAD -> origin/main
  remotes/origin/main 336be2d add macOS accelerator option

$ git -C /var/tmp/os-research/repos/fomos remote -v
origin  https://github.com/Ruddle/Fomos (fetch) [blob:none]
origin  https://github.com/Ruddle/Fomos (push)

$ git -C /var/tmp/os-research/repos/fomos for-each-ref        # only refs/heads/main, origin/main, origin/HEAD
$ git -C /var/tmp/os-research/repos/fomos tag -l              # (empty)
$ git -C /var/tmp/os-research/repos/fomos stash list | wc -l  # 0
$ git -C /var/tmp/os-research/repos/fomos status --short      # (clean)
```

67 tracked files, all present on disk.

## 1. Verdict table

All repo paths are relative to `/var/tmp/os-research/repos/fomos/`. `K/` = `bootloader/kernel/src/`.

| # | claim (short) | verdict | evidence |
|---|---|---|---|
| F1 | HEAD 336be2d…; 20 commits, one author, 2023-08-21..2023-09-03, none later; no tags/releases; MIT; not archived, no status/successor notice; ~975 stars, 23 forks, 5 open issues | **CONFIRMED** (every number exact) | `git rev-list --count HEAD` → 20; `git shortlog -sne HEAD` → `20 Thomas SIMON <thomas.simon.work@gmail.com>`; `git log --format='%h %ad %cd' --date=iso` → first ccc05c3 2023-08-21 20:24:33 +0200, last 336be2d 2023-09-03 19:56:59 +0200 (author and committer dates both inside the range; one commit 5392c57 has author 20:54 / commit 22:22 on 08-21). `git tag -l` empty; only ref is `main`. `LICENSE:1-3` "MIT License / Copyright (c) 2023 Thomas SIMON". `curl -s https://api.github.com/repos/Ruddle/Fomos`: `stargazers_count 975`, `forks_count 23`, `open_issues_count 5`, `archived false`, `pushed_at 2023-09-03T17:57:01Z`, `spdx_id MIT`, `has_discussions false`. https://github.com/Ruddle/Fomos (HTML): "Releases" header with none listed, no archived banner; https://github.com/Ruddle/Fomos/issues lists exactly 5 issues, all open, no PRs. Status notice: none — `rg -i 'deprecat\|archiv\|abandon\|successor\|no longer\|discontinu\|paused\|unmaintained\|renamed'` over the tree hits only `README.md:222 "- Gpu support (virgl wip)"`; README:1 reads "You can support this night time project by hiring me for a day time job !"; `docs/BUILD.md:3` "Draft version". |
| F2 | Absences: "wasm" nowhere; restart/reboot/crash/checkpoint/snapshot and `save(` nowhere; no disk driver, FS, network driver; sandboxing / instrumentation / transparent restart / quicksave are README pseudo-code | **CORRECTED** — substance holds (nothing is implemented, "wasm" = 0), but "occur nowhere" is literally false for four of the words and for `save(` | `rg -i --no-ignore --hidden -uu -g '!.git' 'wasm' <repo>` → 0 matches (exit 1). Per-word counts (same flags): `restart` 4 — all in `README.md:165,168,179,184` (section "Restart, sleep, change of hardware" + pseudo-code `if restart_request{`); `reboot` 0; `crash` 2 — `README.md:212,213` (prose about Blender / WebGL on other OSes); `checkpoint` 0; `snapshot` 1 — `bootloader/Cargo.lock:1079 version = "0.11.0+wasi-snapshot-preview1"` (a dependency version string); `save\(` 1 — `README.md:180 disk.save(app.id, ctx)`. In `.rs`/`.c`/`.sh`/`.toml`/`.json` sources: all six terms = 0. Pseudo-code identifiers `alloc_log`, `special_app`, `normal_apps`, `restart_request`, `disk.load`, `disk.save` occur **only** in README.md:149-188 (`rg` over the tree). No disk driver: `K/virtio.rs:65-79` `DeviceType { Input, Gpu }`, `device_id_to_type` maps only 18 (input) and 16 (GPU), everything else → `None` and is skipped; 0 matches for ahci/nvme/ata/virtio-blk/scsi (`create_disk_image` in `bootloader/build.rs:19,25` is the bootloader crate building the boot image, not a driver). No file system: 0 matches for `filesystem`, `file ?system`, `ext[234]`, `\bfat\b`; the only `fs` is README pseudo-JS `fs.writeFile` (README:205). No network driver — **but a NIC is mentioned**: `bootloader/src/main.rs:26 cmd.arg("-nic").arg("user,model=virtio-net-pci");` (the QEMU launcher attaches a virtio-net NIC that no driver claims) and `README.md:223 "- Networking"` under "# Missing". |
| F3 | Apps in ring 0, one address space, one core, no syscalls; compiled into the kernel with `include_bytes!`; each app gets `&mut` to the whole framebuffer; README line "any app can casually check the ram of another app" | **CONFIRMED** | Ring 0: `K/gdt.rs:10-11` only `kernel_code_segment()` / `kernel_data_segment()` (+TSS), no user segment; apps are plain function calls `K/app.rs:211 (self.func)(arg)`; `rg -i 'syscall\|sysret\|ring ?[03]\|user.?mode\|privilege'` over kernel + apps → 0. One address space: single PML4 taken from CR3 (`K/memory.rs:12-14,23-35`), one `OffsetPageTable`, no CR3 switch anywhere. One core: APs are only logged (`K/main.rs:342-344`), never started, although QEMU gets `-smp 2` (`bootloader/src/main.rs:21`). No syscalls: `README.md:109 "None. Lets try to put everything into _Context_ functions. No voodoo cpu instruction magic."` `include_bytes!`: `K/main.rs:405-411` — `include_bytes!("../../../app_background/target/x86_64/release/func")`, same for `app_console`, `app_cursor` (3 of the 5 example apps; `app_test`, `app_c` commented out). Whole framebuffer: `K/framebuffer.rs:184-189 FBShare { pixels: &'a mut [RGBA], w, h }`, `:221-227 share()` hands out `&mut self.pixels[..]`; `K/main.rs:419` builds a fresh `Context::new(log_fn, fb.share(), calloc, cdalloc, &input)` per app per round. Quote present: `README.md:195 "Right now it is not implemented, any app can casually check the ram of another app ^^. This is going to be a hard problem to solve. …"` |
| F4 | Entry `extern "C" fn _start(ctx: &mut Context) -> i32`; Context = version byte, time, log, pid, fb, calloc/cdalloc, store, input; compatibility by appending; kernel never reads version | **CONFIRMED** | `K/app.rs:48 type FuncType = extern "C" fn(arg: &mut Context) -> i32;`; app side `app_console/src/main.rs:198-199 #[no_mangle] pub extern "C" fn _start(ctx: &mut Context<Store>) -> i32`; README:38. Definition `K/app.rs:11-22`: `version: u8, start_time: u64, log: extern "C" fn(*const u8, u32), pid: u64, fb: FBShare<'a>, calloc: extern "C" fn(usize, usize) -> *mut u8, cdalloc: extern "C" fn(*mut u8, usize, usize), store: &'a mut Option<Box<()>>, input: &'a globals::Input`. Appending: `README.md:101 "…it can add new functionalities for other App by just appending to the context the new functions (here calloc, cdalloc, store, and input)."`; old 5-field Context in `app_test/src/main.rs:10-17`. Version never read by the kernel: `rg 'version' K/` → only `K/app.rs:13` (field) and `:33 version: 1` (write); the only reader/writer elsewhere is the app itself (`app_test/src/main.rs:37 ctx.version += 1;`). Note: `app_test` and `app_c` (whose Context has 4 fields, no `fb`: `app_c/main.c:1-8`) are not compiled into the image at HEAD (`K/main.rs:409-410`), so the "old Context still works" claim is not exercised by the default image. |
| F5 | Kernel moves the app's `Option<Box<()>>` store in/out of the Context around each call (app.rs:203-216) | **CONFIRMED** (lines exact) | `K/app.rs:203-216` quoted in §2.1: `*arg.store = None; … let self_store = self.store.take(); *arg.store = self_store; let res = (self.func)(arg); self.store = arg.store.take();`. `arg.store` points at `static mut none: Option<Box<()>>` (`K/app.rs:23,40`), i.e. a kernel static used as the per-call slot. |
| F6 | Kernel panic logs then spins; app panic spins in ring 0 | **CONFIRMED** | Kernel: `K/main.rs:53-57 #[panic_handler] fn panic(info: &PanicInfo) -> ! { log::error!("{:?}", info); loop {} }`. Apps: `app_console/src/st.rs:1-12` logs `"panic"` + info through `ctx.log`, then `loop {}`; `app_background/src/st.rs:1-12` and `app_cursor/src/st.rs:1-12` first execute `int3()` (kernel's `breakpoint_handler`, `K/interrupts.rs:187-189`, logs and returns), then log, then `loop {}`; `app_test/src/main.rs:4-7` just `loop {}`. Since the call is a same-ring function call, the spin freezes the whole kernel (no return to the executor). |
| F7 | Single-threaded async executor woken by a 1 kHz LAPIC timer; one task calls apps round-robin; device interrupts disabled, drivers poll | **CONFIRMED** (mechanism precised) | Executor: `K/task/executor.rs:63-68,96-147` (`Executor` with `BTreeMap<TaskId, Task>`, `run_ready_tasks`, `run() -> !`); the loop ends with `interrupts::disable(); if task_queue.is_empty() && spawn_queue.is_empty() { enable_and_hlt() } else { enable() }` then wakes `YIELDERS` (`:136-144`) — so when every task has yielded the CPU **halts until the next interrupt**, which is the timer. Timer: `K/main.rs:307 lapic.set_lvt_timer((1 << 17) + 48); :308 let wanted_freq_hz = 1000; :309 lapic.set_init_count(freq / wanted_freq_hz);` (periodic, vector 48; `freq` = TSC nominal frequency, i.e. 1 kHz is nominal and assumes APIC-timer clock == TSC); handler `K/interrupts.rs:79-93` (EOI, `TIME_MS += 1`, wakes registered sleepers; `a_sleep`/`Timer` at `:116-150` are defined and imported at `K/main.rs:63` but never used by any task). One task, round-robin: `K/main.rs:402-426` — `loop { … for app in apps.iter_mut() { let mut arg = Context::new(…); app.call(&mut arg); } globals::INPUT.update(\|e\| e.step()); yield_once().await; }` in fixed order background → console → cursor. Device interrupts disabled: `K/virtio.rs:402-403 //DISABLE DEVICE TO DRIVER NOTIFICATION (Interrupt)` + `(cap_common.queue_driver as *mut u16).write_volatile(1);` (avail-ring flag NO_INTERRUPT); drivers poll the used ring: `K/drivers/virtio_input.rs:18-38`, `K/drivers/virtio_gpu.rs:58-70` (`next_used()` loop + `yield_once()`). CPU interrupts themselves stay enabled (`K/main.rs:328 interrupts::enable()`). |
| F8 | One page table, 64 GiB offset mapping; one 128 MiB heap shared by kernel + apps; apps' GlobalAlloc forwards via two function pointers; frames never freed; every relocation treated as R_X86_64_RELATIVE; app code runs from writable memory | **CONFIRMED** (each part) | Page table: `K/main.rs:229 memory::init(virtual_full_mapping_offset)` (dynamic offset, `:197 config.mappings.physical_memory = Some(Mapping::Dynamic)`); `:235 Size2MiB` pages, `:240 let max_phys = PhysAddr::new(Size1GiB::SIZE * 64 - 1);`, `:247-268` maps all of it, flags `:251 PRESENT, WRITABLE` (no NO_EXECUTE anywhere in the kernel: `rg 'NO_EXECUTE' K/` → 0). Heap: `K/allocator.rs:43-44 #[global_allocator] pub static ALLOCATOR: LockedHeap`, `:46 HEAP_START = 0x_4444_4444_0000`, `:47 HEAP_SIZE = 128 * 1024 * 1024; // 100 KiB` (stale comment); kernel `calloc`/`cdalloc` call this allocator (`K/main.rs:82-94`). Two function pointers: `app_console/src/st.rs:1893-1921` (`app_background/src/st.rs:90-117`, `app_cursor/src/st.rs:90-117`): `AllocFromCtx { a: extern "C" fn(usize, usize) -> *mut u8, d: extern "C" fn(*mut u8, usize, usize) }`, `unsafe impl GlobalAlloc` → `(self.a)(layout.size(), layout.align())` / `(self.d)(ptr, …)`, `swap(ctx)` sets `ptr.a = ctx.calloc; ptr.d = ctx.cdalloc;`, `#[global_allocator] pub static mut ALLOCATOR`. Frames never freed: `K/memory.rs:80-99` implements only `allocate_frame`; `rg 'deallocate_frame\|unmap' K/` → only the empty ACPI `unmap_physical_region` (`K/main.rs:115`). (Heap blocks *are* recycled inside the 128 MiB heap by `ALLOCATOR.dealloc`; page frames never are.) Relocations: `K/app.rs:99-123` — reads `.rela.dyn`, `:104 let typ = r.get_type() as usize;` is computed and never used, `:114 p64.write(add as u64 + global_off);` for every entry, i.e. base + addend = R_X86_64_RELATIVE semantics for all. Writable code: app image allocated from the heap `K/app.rs:79 ALLOCATOR.alloc(Layout::from_size_align_unchecked(cap, 4096))`, entry pointer transmuted and called (`:128-134`, `:211`); heap pages mapped `K/allocator.rs:72-73 PageTableFlags::PRESENT, WRITABLE, USER_ACCESSIBLE` — no NO_EXECUTE bit. |
| F9 | virtio-gpu 2D scanout hard-coded 1600×900; a loop pushes full-frame transfer + flush (5.76 MB each), no vsync/damage/double buffering; no compositor, z-order = call order; one 16 px bitmap font; console uses taffy and queries layout per pixel | **CORRECTED** (right in substance; the loop/byte-count detail is off) | 1600×900: `K/drivers/virtio_gpu.rs:130-131 display_info.pmodes.rect.w = 1600; …h = 900;` (overrides the device's mode; used for `ResourceCreate2d` `:146-157` and `SetScanout` `:196-210`, resource_id 1, scanout 0, R8G8B8A8). Correction: there is **not one loop but two concurrent tasks**: `:448-468` a spawned task `loop { request(VirtioGpuCmdTransferToHost2d { r: display_info.pmodes.rect, resource_id: 1, offset: 0 }).await; }`, and `:469-509` a second `loop { join!(request(VirtioGpuCmdResourceFlush { r: display_info.pmodes.rect, resource_id: 1, … })).await }` in which the transfer call is commented out (`:472-485`), as is the pacing (`:503-506 // while elapsed < 10 { yield_once().await; … }`) and a `yield_once()` (`:508`). Each loops as fast as the device answers. Byte count: 1600×900×4 = 5,760,000 B = 5.76 MB is the **resource extent covered by the transfer**; the flush is only a scanout request carrying a rectangle, and neither command makes the guest CPU copy 5.76 MB (the backing is attached once at `:177-192`; the transfer is a host-side copy) — so "5.76 MB each" is wrong for the flush. No vsync (no fence/vblank wait, pacing commented out), no damage tracking (always the full rect), no double buffering (single resource; `FB.backbuffer` is allocated at `K/framebuffer.rs:179,195,211` and never used; apps draw straight into the scanned-out resource `K/drivers/virtio_gpu.rs:165-175` while the transfer task may copy it). No compositor / z-order: `K/main.rs:405-421` — fixed order background, console, cursor, each drawing into the same buffer; no compositor module exists. Font: `noto_sans_mono_bitmap` with `RasterHeight::Size16`, `FontWeight::Regular` only (`K/framebuffer.rs:23,32`; `app_console/src/main.rs:525-528,568-571`; only the `size_16` feature is enabled in `bootloader/kernel/Cargo.toml` and `app_console/Cargo.toml`). Side note: the kernel framebuffer logger's `write_str` is a no-op at HEAD (`K/framebuffer.rs:154-162`, loop commented out), so the font is effectively used by the console app only. Taffy per pixel: `app_console/src/main.rs:16 use taffy::prelude::*;`, tree rebuilt and `compute_layout` every call `:375-450`, closure `get_rect` → `taffy.layout(node).unwrap()` `:452-457`, called inside the per-pixel double loop `:464-482` (`:476 let (cx, cy, cx2, cy2) = get_rect(header_node);`). `taffy` resolves to the author's fork `git+https://github.com/Ruddle/taffy` (`app_console/Cargo.lock:108-110`, v0.3.11). |
| F10 | 7,978 lines of Rust in 28 files; 15 lines of C; no tests; no CI config | **CONFIRMED** (exact) | `git -C <repo> ls-files \| grep -c '\.rs$'` → 28; `git -C <repo> ls-files \| grep '\.rs$' \| while read -r f; do cat "<repo>/$f"; done \| wc -l` → 7978; `wc -l app_c/main.c` → 15. Tests: `rg '#\[(test\|cfg\(test\)\|bench\|tokio::test)' <repo>` → 0; no `tests/` directory; every `Cargo.toml` sets `[[bin]] test = false, bench = false` (`bootloader/kernel/Cargo.toml`, `app_*/Cargo.toml`). CI: `git ls-files \| grep -i -E '\.github\|\.gitlab\|travis\|circleci\|azure-pipelines\|jenkins\|appveyor'` → nothing (only `.vscode/settings.json`); hidden entries at top level are `.git`, `.gitignore`, `.vscode`. Context: the 7,978 include 86 lines of host-side Rust (`bootloader/build.rs` 31, `bootloader/src/main.rs` 55) and large data tables (`app_console/src/st.rs` 1,921 lines, of which `xmap` key names ≈ `:54-1585`; `K/drivers/virtio_gpu.rs` 1,409 lines, of which virgl enums ≈ `:588-1391`); non-blank, non-comment Rust lines = 6,875. |
| F11 | Issues #3 and #4 ("Fails to build", unpinned nightly) and #5 (memory unsafety) exist, no owner reply | **CONFIRMED** for existence + silence; **CORRECTED** if #3 was called "Fails to build" — #3 is "Some questions about Fomos" | https://github.com/Ruddle/Fomos/issues/3 — "Some questions about Fomos", LouChiSoft, opened Oct 2 2023, Open, 0 comments. https://github.com/Ruddle/Fomos/issues/4 — "Fails to build", mateodif, opened May 20 2024, Open, 0 comments; body is a `./build.sh` log: "data-layout for target … differs from LLVM target's", "undefined reference to `__stack_chk_fail`", `error[E0635]: unknown feature stdsimd` in ahash 0.8.3 (locked at `bootloader/Cargo.lock:17-18`), reporter "followed BUILD.MD and made sure to install and default to nightly". The repo pins no date: `bootloader/rust-toolchain` and all four `app_*/rust-toolchain` contain just `nightly`. https://github.com/Ruddle/Fomos/issues/5 — "Unsoundness in to_bytes", lwz23, opened Dec 4 2024, Open, 1 comment (lwz23 himself, Dec 5 2024, PoC + Miri "Undefined Behavior: using uninitialized data"); the function is `K/virtio.rs:15-22` (`core::intrinsics::transmute(t)` to `*const u8`, `slice::from_raw_parts`), defined but never called. No comment by Ruddle on any of the three. Owner's last issue activity overall: Sep 3 2023 in #1; #2 reply Aug 31 2023. |
| F12 | Another OS named Fomos, in particular a WebAssembly-based one ("fomos-rs" organisation)? | **CORRECTED** — no `fomos-rs`, no WASM OS named Fomos; but one third-party WASI derivative exists under another name | `https://github.com/fomos-rs` → HTTP 404 (WebFetch). Wayback: `https://archive.org/wayback/available?url=github.com/fomos-rs` → `{"archived_snapshots": {}}`; same for `github.com/fomos-rs/fomos`; CDX `url=github.com/fomos-rs*` → no records; `github.com/AaronLei/fomos*` → no records and the page is 404. GitHub search API `q=fomos+in:name&sort=stars` (top 100): no `fomos-rs`; OS namesakes are only `NathanMcMillan54/FOMOSv2-CL` ("FOMOS stands for: Free, Open source, Mobile, Operating, System.", Rust, 25★, created 2020-08-29, last push 2021-09-03, archived Jul 16 2025, "A Command line version of FOMOS, based off Novusk", no wasm mention, no link to Ruddle) plus `FOMOSv1-Yellow` (4★) and `FOMOSv3-Blue` (3★). `https://github.com/fomos` is a user account with 0 public repositories. `fomos.org` is a Singapore mission alliance (unrelated); `fomos.rs` does not resolve. crates.io `q=fomos` → only `fomoscript` (Ruddle's). **Derivative found:** https://github.com/load1n9/agave — "Agave OS is a simple operating system written in Rust with WASI support … Started from [Fomos](https://github.com/Ruddle/Fomos) and the second edition of Writing an OS in Rust … Also contains code from Theseus OS", "WASM Runtime - Execute WebAssembly applications", 17★, 1 fork, 165 commits, not a GitHub fork, latest commit 2026-04-26 (`https://github.com/load1n9/agave/commits/main.atom`). Unrelated same-design-space project: `Askannz/munal-os` (WASM sandboxing, unikernel, cooperative; 816★; README does not mention Fomos). The only WASM trace tied to Ruddle/Fomos: issue #2 "maybe using WASM would address the security issues" (wtholliday, Aug 31 2023) where Ruddle answered "The Wasm format seems like great choice once you accept to ship an interpreter in an OS … Let's try both approach !" — no code followed (0 "wasm" in the tree). Caveat: the WebSearch backend returned model-written summaries with no result links that asserted `github.com/fomos-rs/fomos` and "Aaron Lei / AaronLei/fomos"; both contradict the 404s and the Wayback index above and are not evidence. |
| F13 | Author's later repos are unrelated to Fomos (no successor) | **CONFIRMED** (one Fomos-derived, non-OS repo to note) | `curl -s 'https://api.github.com/users/Ruddle/repos?per_page=100&sort=pushed'` → 31 public repos (complete, < 100). Pushed after Fomos (2023-09-03): yjump (Rust, 2023-09-07; "Stupid terminal game"), oxidator ("RTS game/engine in Rust and WebGPU", 2023-09-11), EconomySimulator (JavaScript, 2023-09-19), Ruddle/Ruddle (profile README, 2023-09-27; no Fomos status text), RemoteCam (Kotlin, 2023-12-01), **fomoscript** ("toy scripting language, built with rust, no_std", created 2023-08-31, pushed 2024-03-12, 5★), homecatalog (Shell, 2025-07-13), simunda (TypeScript, 2025-11-26), TMA (2025-12-16; a text-markup format). Older: natify, Ruddle.github.io, forks of 512kb.club/taffy/content/suzaku/Delta/oracle-of-bacon/911-calls/android-exercises/material-contacts-apispark/emn_git_exo/akka-sharding-example, webturn, systag, rotorify, rustfield, simple-node-game, DemoContractor, ExpressAngularExercice, Bismuth (2015, C). None is an OS or continues Fomos. `fomoscript` is the interpreter extracted from Fomos's console app (commit ac99a89 "add REPL, extracted interpreter to other crate"), consumed as `fomoscript = "0.2.1"` (`app_console/Cargo.toml`, `app_console/Cargo.lock:27-29`) — a dependency, not a successor. Profile: 104 followers, 31 public repos, pinned Fomos/oxidator/RemoteCam/natify/rustfield/fomoscript. Only public repos are visible; private repos and gists cannot be checked. |

## 2. Quoted passages

### 2.1 F5 — `bootloader/kernel/src/app.rs:203-216`

```rust
    pub fn call(&mut self, arg: &mut Context) -> i32 {
        *arg.store = None;

        arg.pid = self.pid;

        let self_store = self.store.take();

        *arg.store = self_store;
        let res = (self.func)(arg);

        self.store = arg.store.take();

        res
    }
```

### 2.2 F4 — `bootloader/kernel/src/app.rs:11-22, 48`

```rust
#[repr(C)]
pub struct Context<'a> {
    pub version: u8,
    pub start_time: u64,
    pub log: extern "C" fn(*const u8, u32),
    pub pid: u64,
    pub fb: FBShare<'a>,
    pub calloc: extern "C" fn(usize, usize) -> *mut u8,
    pub cdalloc: extern "C" fn(*mut u8, usize, usize),
    pub store: &'a mut Option<Box<()>>,
    pub input: &'a globals::Input,
}
...
type FuncType = extern "C" fn(arg: &mut Context) -> i32;
```

### 2.3 F2 — README passages (verbatim)

`README.md:149-163`:

```
#### Sandboxing, instrumentation, debugging

Every functionnality and side effect given to an app goes explicitely through the _Context_. The _Context_ is just a struct, we can wrap or replace anything in it.
Lets instrument an app we'll call `special_app`. Over simplification :

    loop {
        for normal_app in normal_apps.iter_mut() {
            app._start(Context::new(alloc,..));
        }
        // special_app alloc instrumentation
        fn alloc_log(..){log("allocation detected!"); return alloc(..);}
        special_app._start(Context::new(alloc_log,..));
    }
```

`README.md:165-189`:

```
#### Restart, sleep, change of hardware

An app memory lives in its context. The stack is fleeting. It is reset after each yield and doesn't mean much in Fomos.
Since the _Context_ is explicit, it can be stored. A restart _can_ be made completely transparent to an app.

Pseudo code:

    //kernel just started
    ...
    let app = App::new(..);
    let ctx = disk.load(app.id).unwrap_or(Context::new(..));
    loop{
        app._start(ctx);
        if restart_request{
            disk.save(app.id, ctx)
            break;
        }
    }
    //handle restart
    ...

Quickload and quicksave of an app complete state is trivial.
Note that some change of hardware could make an app bug. It would be a problem if it was transparent. However, it could be made opaque and obvious, in an opt-in manner, again through the _Context_.
```

`README.md:193-195`:

```
### Security

Right now it is not implemented, any app can casually check the ram of another app ^^. This is going to be a hard problem to solve. I have plans to have data security without context switch, and without giving every damn app its own virtual memory stack.
```

`README.md:219-226`:

```
# Missing

- Permanent storage (should be easy since virtio is already implemented)
- Gpu support (virgl wip)
- Networking
- A nice abstraction for apps to share data and functionnalities between themselves

The rest should live in userland.
```

Implementation status: none of the quoted capabilities exists in code. The only hook points are
`App::call` (`K/app.rs:203-216`) and `Context::new(…)` (`K/main.rs:419`), which pass the plain
kernel functions `log_fn`, `calloc`, `cdalloc` to every app. The console's `>reset` command
(`app_console/src/main.rs:687-692`, "Clear the app memory") drops the app's own store — an
in-app memory reset, not a restart or a save.

### 2.4 F7 — executor tail, `bootloader/kernel/src/task/executor.rs:128-147`

```rust
    pub fn run(&mut self) -> ! {
        loop {
            while let Some(e) = self.spawn_queue.pop() {
                self.spawn(e);
            }

            self.run_ready_tasks();

            x86_64::instructions::interrupts::disable();
            if self.task_queue.is_empty() && self.spawn_queue.is_empty() {
                x86_64::instructions::interrupts::enable_and_hlt();
            } else {
                x86_64::instructions::interrupts::enable();
            }
            while let Some(e) = YIELDERS.pop() {
                e.wake();
            }
        }
    }
```

### 2.5 F8 — relocation loop, `bootloader/kernel/src/app.rs:99-123` (abridged)

```rust
                if let Some(rela) = elf.find_section_by_name(".rela.dyn") {
                    if let Ok(SectionData::Rela64(arr)) = rela.get_data(&elf) {
                        for r in &arr[0..] {
                            let off = r.get_offset() as usize;
                            let add = r.get_addend() as usize;
                            let typ = r.get_type() as usize;      // computed, never read
                            if off >= program_header.virtual_addr() as usize
                                && off < program_header.virtual_addr() as usize + program_header.mem_size() as usize
                            {
                                unsafe {
                                    let global_off = owned_code.as_ptr() as u64;
                                    let p64 = owned_code.as_ptr().offset(off as isize) as *mut u64;
                                    p64.write(add as u64 + global_off);
                                }
                            }
                        }
                    }
                }
```

## 3. Exact commands (size and absence counts)

```
R=/var/tmp/os-research/repos/fomos
git -C $R ls-files | grep -c '\.rs$'                                   # 28
git -C $R ls-files | grep '\.rs$' | while read -r f; do cat "$R/$f"; done | wc -l   # 7978
wc -l $R/app_c/main.c                                                  # 15
git -C $R ls-files | grep '\.rs$' | while read -r f; do cat "$R/$f"; done | grep -v -c -E '^\s*(//|$)'   # 6875
rg -n --no-ignore --hidden -uu -g '!.git' '#\[(test|cfg\(test\)|bench|tokio::test)' $R      # 0
git -C $R ls-files | grep -i -E '\.github|\.gitlab|travis|circleci|azure-pipelines|jenkins|appveyor'  # none
rg -i --no-ignore --hidden -uu -c -g '!.git' 'wasm' $R                 # no output, exit 1
rg -i --no-ignore --hidden -uu -n -g '!.git' 'restart|reboot|crash|checkpoint|snapshot' $R
rg --no-ignore --hidden -uu -n -g '!.git' 'save\(' $R                  # README.md:180 only
rg -n --no-ignore 'version' $R/bootloader/kernel/src                   # app.rs:13 (field), app.rs:33 (write)
rg -n --no-ignore 'NO_EXECUTE|deallocate_frame|unmap' $R/bootloader/kernel/src
```

GitHub API calls (3 of 3 used):

```
curl -s https://api.github.com/repos/Ruddle/Fomos
curl -s 'https://api.github.com/users/Ruddle/repos?per_page=100&sort=pushed'
curl -s 'https://api.github.com/search/repositories?q=fomos+in:name&per_page=100&sort=stars&order=desc'
```

## 4. Reliability judgement

The report's decision-relevant claims held: the repository is frozen (last push 2023-09-03, no
tag, no release, no status notice, no successor by the author), sandboxing / instrumentation /
transparent restart / quicksave are README pseudo-code with zero implementation, and the
privilege model (ring 0, one address space, one core, no syscalls, whole-framebuffer `&mut`)
is exactly as described. The ABI, the store swap (lines exact), both panic behaviours, the
executor, the six memory facts, the size counts and the three issues are all confirmed.
What did not hold is detail-level: "occur nowhere" (F2) is false for `restart`, `crash`,
`snapshot` and `save(` outside the sources; F9's "a loop … 5.76 MB each" is two unsynchronised
tasks and the flush carries no pixel data; F11's parenthetical must not be read as describing
#3. The correction with the most planning weight is F12: there is no `fomos-rs` and no
WebAssembly OS named Fomos, but a third-party WASI derivative, `load1n9/agave` ("Started from
Fomos", latest commit 2026-04-26), does exist — anyone treating Fomos as a dead end with no
WASM-sandboxed descendant should look at Agave OS before deciding.
