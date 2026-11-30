> **Soliton research dossier — full notes behind study [`15b`](15b-companion-repositories.md), Theseus's seven repositories.** Prepared 2026-11-30 by an automated researcher from clones of each repository and of each upstream; nothing was built or run, and these notes were not re-checked by a second party. Evidence classes are defined in [00-methodology.md](00-methodology.md) §3.3.

# Theseus companion repositories — reuse assessment for Soliton

Researcher: parallel-study researcher C3. Date of research: 2026-11-30.
Scope: seven companion repositories of theseus-os/Theseus (T1–T7), each with a verdict for Soliton.

Tags: [CODE path] read in a source tree at a recorded commit · [DOC url] official documentation or
README · [CLAIM url] a statement without independent evidence · [INFERRED] reasoning with premises.
Path abbreviations: `R` = `/var/tmp/os-research/repos`. `R/c3-<name>` is my clone of a repository;
`R/theseus` is the shared read-only Theseus clone. `upstream/main` / `upstream/master` name the
upstream ref fetched into the same clone.

## 0. Method and clone snapshots

**Rules followed.** Read-only research. Nothing from any clone was built, tested or executed. Each
repository was cloned into a new empty directory. Upstreams were added as a second remote inside the
same clone (no separate `c3-up-*` directory was needed). No history command was run on `R/theseus`
(only `rg`, `ls`, file reads and `git rev-parse HEAD`). Exactly one GitHub REST API call was made
(the wasmtime compare endpoint). crates.io data came from the crates.io API. No `git log -S/-G`, no
`git grep`, no sub-agents.

**Clone command** (T1–T7):
`git clone --depth 500 https://github.com/theseus-os/<name> R/c3-<name>`
(T7 → `c3-uefi-bootloader`, T6 → `c3-dfqueue`).
Upstreams: `git -C R/c3-<name> remote add upstream <url>` then
`git fetch --depth 500 upstream` (wasmtime: `... upstream main`).
Further fork branches: `git fetch --depth 500 origin <branch>` and a local branch to keep them
(`theseus-branch`, `nostd-branch`).

**Size command** (physical lines; includes tests, benches and fuzz; the single-file crate was
counted with `wc -l` directly):
`rg --files R/c3-<name> -g '*.rs' | xargs wc -l | rg 'total$'`
crates: `rg -l '^\[package\]' R/c3-<name> -g 'Cargo.toml' | wc -l`.

**Activity commands.** total commits: `git -C <repo> rev-list --count HEAD`, cross-checked with the
`"commitCount"` field of the repository's GitHub HTML page. First and last commit:
`git -C <repo> log --reverse --format='%h %cI %an | %s' | head -n 1` and `git -C <repo> log -1 ...`.
Last 12 months: `git -C <repo> log --since=2025-11-30 --format='%h' | wc -l`. Authors:
`git -C <repo> log --format='%an' | sort -u | wc -l`.

**Divergence command.** `git -C <repo> rev-list --left-right --count upstream/<default>...<fork
branch>` (left = upstream-only, right = fork-only); merge base: `git merge-base`.

**Snapshot table** (all clones made 2026-11-30):

| Directory | Fork HEAD (branch) | History present | Port branch | Upstream tip fetched |
|---|---|---|---|---|
| R/c3-irq_safety | `11bfab9f410a898df1e42ad6213488612e20c926` (master) | full, 22 commits | none | none (original) |
| R/c3-wasmtime | `35cdd53989b5eaa01691aac915d60cf609776ab6` (main; this is an upstream commit of 2021-10-14) | shallow 500 (3,623 commits) | `theseus-branch` = `2e651271303b812a1d18f2e2e6029ce56749e56c`; `nostd-branch` = `32ca8bf1881e233d72bfc6523298c153d3d55227` | `upstream/main` = `3588d3f496ce7c5c2c99f93eef46d356c0c7f1d8` (2026-11-30) |
| R/c3-backtrace-rs | `5e15d73d5fd588023ad716b2233f500c960a88ff` (master; equals upstream "Bump to 0.3.64") | shallow 500 (691 commits) | `theseus-branch` = `e7366a982487ea4a9b6ca6e490b3afd13a38be15` | `upstream/main` = `0ddbaba89ef7de1a950fcc927e44cf2d8d687caf` (2026-11-16) |
| R/c3-spin-rs | `5c4470db034ad11f6cc7a8a5c400607c024e9392` (master) | full, 375 commits | none | `upstream/master` (GitHub) = `9ad6b8ca8848432775354c146232cb64bc7d77b3` (2026-05-14) |
| R/c3-volatile | `73a307a2906c9f67fa4b951ce858d642c2fa669b` (master) | full, 27 commits | none | `upstream/main` = `6e288f14bb9bad6331d0d5c7f3813bc6d0977457` (2024-06-06) |
| R/c3-dfqueue | `3263d60f5405c38ffc6cc5f5bf90db39269cbaa3` (master) | full, 19 commits | none | none (original) |
| R/c3-uefi-bootloader | `661ea6245885307a3988713eeebcb7de723b7583` (master) | full, 46 commits | none | none (original) |

Note: with `--depth 500` the number of commits present can exceed 500, because depth counts
generations along each path.

**How Theseus consumes them at HEAD.** Theseus HEAD = `1fbfe567075a65ed749b6680db1aeb538819c70c`
(`git -C R/theseus rev-parse HEAD`). Sources: `R/theseus/Cargo.toml`, `R/theseus/Cargo.lock`,
`R/theseus/.gitmodules`, crate manifests [CODE].

| # | What Theseus uses | Where it comes from | Same as repository HEAD? |
|---|---|---|---|
| T1 | `irq_safety 0.1.1` | git `theseus-os/irq_safety#11bfab9f…` (`Cargo.lock:1668-1670`) | yes |
| T2 | `wasmtime 0.30.0` | in-tree submodule `ports/wasmtime` (`.gitmodules` → `theseus-os/wasmtime.git`) | the submodule files equal the fork's `theseus` branch: 899 of 899 files compared by blob hash are identical |
| T3 | `backtrace 0.3.64` | in-tree submodule `ports/backtrace` (→ `theseus-os/backtrace-rs.git`), installed by `[patch.crates-io] backtrace = { path = "ports/backtrace" }` (`Cargo.toml:120`) | 94 of 94 files identical to the fork's `theseus` branch |
| T4 | `spin 0.9.8` | git `theseus-os/spin-rs#5c4470db…`, declared in `libs/sync/Cargo.toml:9` | yes |
| T5 | `volatile 0.2.7` | `[patch.crates-io] volatile = { git = "https://github.com/theseus-os/volatile" }` (`Cargo.toml:104-105`) plus direct git dependencies | yes |
| T6 | `dfqueue 0.1.0` | in-tree submodule `libs/dfqueue` (→ `theseus-os/DFQueue`, `shallow = true`) | 6 of 6 files identical |
| T7 | `uefi-bootloader-api 0.1.0` | git `theseus-os/uefi-bootloader#661ea624…`; the loader binary is built by `tools/uefi_builder/{x86_64,aarch64}` | yes |

Every revision Theseus pins is the current HEAD of its repository: none of the seven has moved
since Theseus went dormant.

## 1. Verdict table

| # | Repository | Kind | Licence | Size | Last commit | Ahead / behind upstream | What the fork adds | Upstream state | Verdict |
|---|---|---|---|---|---|---|---|---|---|
| T1 | theseus-os/irq_safety | original | MIT, declared in Cargo.toml only; no licence file | 671 LOC, 1 crate | 2023-09-13 | n/a | not a fork | not on crates.io | **REFERENCE ONLY** (kernel locks and IRQ state) |
| T2 | theseus-os/wasmtime | fork of bytecodealliance/wasmtime | Apache-2.0 WITH LLVM-exception (11 of 62 manifests have no field) | 252,848 LOC, 62 crates on `main`; port = 79 files, +2,063/−407 | 2023-08-02 (`theseus` branch); `main` 2021-10-14 | **28 ahead / 8,801 behind**, base 2021-10-14 | `std` features, three Theseus backend modules, path dependencies into the kernel tree | 51.0.0 (2026-11-20), very active, official no_std platform ABI | **TAKE THE UPSTREAM** (WASM extension runtime) |
| T3 | theseus-os/backtrace-rs | fork of rust-lang/backtrace-rs | MIT OR Apache-2.0, files present (7 of 8 manifests have no field) | 7,321 LOC, 8 crates on `master`; port = 9 files, +206/−24 | 2023-07-12 (`theseus` branch); `master` 2022-01-28 | **9 ahead / 417 behind**, base 2022-01-28 | Theseus capture and symbolise backends with path dependencies into the kernel tree | 0.3.77 (2026-10-27), active, no custom-OS hook | **TAKE THE UPSTREAM** for userland; REFERENCE ONLY for the kernel (crash dumps) |
| T4 | theseus-os/spin-rs | fork of zesterer/spin-rs (formerly mvdnes/spin-rs) | MIT, file and field | 5,121 LOC, 1 crate; fork diff 4 files, +66/−4 | 2023-05-24 | **7 ahead / 26 behind** GitHub master, base 2023-04-25 | acquire-ordered count methods, `RwLockReadGuard::release`, `pause` hint | crates.io 0.12.3 (2026-08-17), developed on Codeberg; no IRQ-safe lock | **TAKE THE UPSTREAM** (the few spinlocks) |
| T5 | theseus-os/volatile | fork of rust-osdev/volatile | MIT OR Apache-2.0 in Cargo.toml; no licence file in the fork | 265 LOC, 1 crate; fork diff 2 files, +10/−54 | 2021-05-24 | **4 ahead / 233 behind**, base v0.2.7 (2020-07-29) | zerocopy `FromBytes` derive; nightly-only | 0.6.1 (2024-06-06), quiet; pointer-based `VolatilePtr` / `VolatileRef` | **TAKE THE UPSTREAM** (device-memory accessors) |
| T6 | theseus-os/DFQueue | original | MIT, file and field | 789 LOC, 1 crate | 2023-03-27 | n/a | not a fork | not on crates.io | **REFERENCE ONLY** (IPC / ready-queue design) |
| T7 | theseus-os/uefi-bootloader | original | **none**: no licence file, no `license` field | 2,685 LOC, 2 crates | 2023-03-23 | n/a | not a fork | alternatives: rust-osdev `bootloader` 0.11.17, Limine v12.11.3 | **SKIP** (boot stays on Limine) |

## 2. Per-repository findings

### T1 — theseus-os/irq_safety

**Identity.** Original project: the GitHub page has no "forked from" line [DOC
https://github.com/theseus-os/irq_safety]. Not published on crates.io: `GET
/api/v1/crates/irq_safety` returns 404 [DOC https://crates.io/api/v1/crates/irq_safety]. Still used
by Theseus at HEAD as a git dependency `irq_safety 0.1.1` at `11bfab9f…` [CODE
R/theseus/Cargo.lock:1668-1670], declared in `libs/sync_irq/Cargo.toml:8`,
`kernel/task/Cargo.toml:14`, `kernel/tlb_shootdown/Cargo.toml:10`. 13 locked packages depend on it:
`tlb_shootdown`, `task`, `sync_irq`, `rtc`, `ota_update_client`, `nano_core`,
`memory_initialization`, `memfs`, `heapfile`, `cls_allocator`, `cls`, `captain`, `ap_start`. The
pinned revision is the repository HEAD.

**Licence.** `license = "MIT"` in `Cargo.toml:8`. No licence file is tracked: `git ls-files` lists
`.gitignore`, `Cargo.toml`, `README.md` and four `src/*.rs`. One manifest, so nothing diverges, but
the MIT text and a copyright line are absent from the repository.

**Size.** 671 lines of Rust in 4 files (`rwlock_irqsafe.rs` 282, `mutex_irqsafe.rs` 227,
`held_interrupts.rs` 139, `lib.rs` 23); 1 crate.

**Activity.** 22 commits, full history (`rev-list --count HEAD` = 22 = GitHub `commitCount`). First
commit 2017-11-16 ("publishing to github"). Last commit 2023-09-13 (`11bfab9`, "aarch64: support
enabling/disabling FIQs separately from regular IRQs (#10)"). 0 commits since 2025-11-30. 5 author
names: Kevin Boos 16 commits, Klim Tsoutsman 2, Zhiyao Ma 2, snoword 1, Nathan Royer 1. No tags, no
release; manifest version 0.1.1.

**Divergence from upstream.** Not applicable.

**Specific findings** [CODE R/c3-irq_safety/src at `11bfab9`].
- `hold_interrupts() -> HeldInterrupts` (`held_interrupts.rs:24-30`) records whether interrupts were
  enabled and disables them. `Drop` re-enables them only if they were enabled before (`:32-39`).
  `impl !Send for HeldInterrupts` (`:17`), so the guard cannot migrate to another CPU.
- `enable_interrupts()`, `disable_interrupts()`, `interrupts_enabled()` (`:47-139`), plus aarch64-only
  `enable_fast_interrupts()` / `disable_fast_interrupts()`. Architectures are selected with inline
  `asm!`: x86 and x86_64 (`sti`, `cli`, `pushfq`), aarch64 (`msr daifclr, #2`, `msr daifset, #2`,
  `mrs daif`), arm (`cpsie i`, `cpsid i`, `mrs primask`). A `compiler_fence(SeqCst)` precedes or
  follows each state change.
- `MutexIrqSafe<T>` with `MutexIrqSafeGuard`: `lock`, `try_lock`, `is_locked`, `get_mut`,
  `into_inner`, `unsafe force_unlock` (`mutex_irqsafe.rs:74-198`). `RwLockIrqSafe<T>` with read and
  write guards: `read`, `try_read`, `write`, `try_write`, `reader_count`, `writer_count`, plus
  unsafe force methods (`rwlock_irqsafe.rs`).
- The names in the assignment do not exist at HEAD. `rg -i 'lock_held_by_current_task|hold_irqs|
  HoldInterrupts'` over the tree returns nothing. The real names are `hold_interrupts` and
  `HeldInterrupts`, and there is no "held by current task" tracking.
- The guarantee, as implemented (`mutex_irqsafe.rs:137-179`): `lock()` loops over `try_lock()`.
  `try_lock()` returns `None` immediately when the spin mutex is already locked, so interrupts are
  not disabled while spinning. Otherwise it disables interrupts, takes `spin::Mutex`, and returns a
  guard whose fields are dropped in declaration order: `guard` first, then `_held_irq`. The lock is
  therefore released before interrupts are re-enabled. The lock is not re-entrant.
- Dependencies: only `spin 0.9` (`default-features = false`; features `mutex`, `spin_mutex`,
  `rwlock`, `once`, `barrier`). There is no Theseus dependency: a case-insensitive search for
  "task" or "theseus" in the tree has no match. The crate needs nightly: `#![feature(negative_impls)]`
  (`lib.rs:11`).
- Self-description [DOC R/c3-irq_safety/README.md]: "Offers identical behavior to the regular `spin`
  crate's Mutex and RwLock, with the added behavior of holding interrupts for the duration of the
  Mutex guard." And: "Also provides a interrupt "holding" feature without locking, see the
  `HeldInterrupts` type." Supported architectures: x86, x86_64, aarch64, arm.

**Verdict: REFERENCE ONLY.** Plan need: soundness of the few kernel locks and of interrupt state.
The crate is 671 lines with one dependency, is unpublished, has no licence file, needs nightly and
has been untouched since 2023. For a per-CPU kernel like Soliton's the design is the useful part: an
RAII guard that saves the interrupt flag, disables interrupts, restores the flag on drop, is
`!Send`, and is taken only after the lock is observed free. That is a small amount of in-kernel code
that can be tied to a per-CPU interrupt-depth counter. Take the design, not the crate.

### T2 — theseus-os/wasmtime

**Identity.** GitHub fork of bytecodealliance/wasmtime [DOC
https://github.com/theseus-os/wasmtime]. The fork has 15 branches (`git ls-remote --heads`). Two
matter: `main` is the upstream commit `35cdd539…` of 2021-10-14 ("fix typo in
stability-platform-support.md") with 0 fork-only commits, and `theseus` (`2e651271…`, 2023-08-02)
continues `no_std_support` (`32ca8bf1…`, 2022-05-17). The fork is not published separately: it keeps
`name = "wasmtime"`, version 0.30.0 [CODE `crates/wasmtime/Cargo.toml` at base and at `theseus`].
crates.io `wasmtime` is upstream's (51.0.0). Still used by Theseus at HEAD: yes, as the in-tree
submodule `ports/wasmtime`, whose files equal the `theseus` branch (899 of 899 files under
`crates/runtime/src`, `crates/jit/src`, `crates/wasmtime/src`, `crates/environ/src` and `cranelift`
have identical blob hashes).

**Licence.** A root `LICENSE` and a `LICENSE` in each crate directory; `license = "Apache-2.0 WITH
LLVM-exception"` in 51 manifests. 11 of 62 manifests carry no `license` field: `fuzz/`,
`examples/{wasi,tokio,fiber-debug}/wasm/`, `docs/rust_wasi_markdown_parser/`,
`cranelift/peepmatic/crates/{fuzzing,test}/`, `crates/misc/run-examples/`, `crates/c-api/macros/`,
`crates/wasi-nn/examples/classification-example/`, `crates/test-programs/wasi-tests/`. By path these
are examples, tests and fuzzers, plus one proc-macro crate [INFERRED from paths].

**Size.** Fork `main`: 252,848 lines of Rust in 703 files, 62 crates. The port branch differs from
its base by 79 files, +2,063/−407 lines; 975 of those changed lines are in `Cargo.lock`.

**Activity.** Fork `main`: 9,037 commits (GitHub `commitCount`); 3,623 are within depth 500 (oldest
in the window 2020-01-17). `theseus` branch: 28 fork-only commits, first 2021-10-14, last 2023-08-02
("Fix wasmtime-runtime build of `helpers.c` on macOS hosts for Theseus"). 2 authors (Kevin Boos 27,
Klim Tsoutsman 1). 0 commits since 2025-11-30. No fork release (54 tag refs on the fork, inherited
from upstream).

**Divergence from upstream.** `theseus` against fork `main`: 0 behind, 28 ahead; merge base
`35cdd539…` (2021-10-14). Against `upstream/main` (`3588d3f4…`, 2026-11-30) no merge base is
reachable in the clone, because the upstream depth-500 window only reaches back to 2026-10-08
(`112e232b`). The one GitHub API call resolved it:
`GET /repos/bytecodealliance/wasmtime/compare/35cdd539…...main` returned `status: "ahead"`,
`ahead_by: 8801`, `behind_by: 0` [DOC
https://api.github.com/repos/bytecodealliance/wasmtime/compare/35cdd53989b5eaa01691aac915d60cf609776ab6...main].
Result: **fork 28 ahead, upstream 8,801 ahead**; the merge base is the fork's base commit, which
upstream reports as an ancestor of `main`. There is no merge commit in the fork-only range: the fork
never merged upstream after 2021-10-14.

**What the fork changes.** From the 28 commit messages and `git diff 35cdd539 theseus-branch`. No
README states a purpose: `rg -i theseus` over README and CHANGELOG files of either branch has 0
matches.
1. A `std` cargo feature (`default = ["std"]`) on `wasmtime-types`, `wasmtime-environ`,
   `wasmtime-runtime`, `wasmtime-jit` and `wasmtime`; `std::` items are replaced by `core`, `alloc`,
   `core2`, `thiserror_core2` and `hashbrown` behind `cfg`.
2. `[target.'cfg(target_os = "theseus")'.dependencies]` with **path dependencies into the Theseus
   source tree**: `../../../../kernel/{catch_unwind, thread_local_macro, memory, task,
   signal_handler, external_unwind_info, sync_block}` and `../../../../ports/theseus_std` [CODE
   `theseus-branch:crates/runtime/Cargo.toml`, `crates/jit/Cargo.toml`]. The same manifests say:
   "non-Theseus builds may not work any more on this branch." The branch builds only from inside a
   Theseus checkout.
3. Three Theseus backend modules. `crates/runtime/src/traphandlers/theseus.rs` registers Theseus
   signal handlers (InvalidAddress, IllegalInstruction, BusError, ArithmeticError) and uses a
   per-thread `jmp_buf` with `wasmtime_longjmp`. `crates/jit/src/unwind/theseus.rs` registers the
   `.eh_frame` of JIT code with the Theseus unwinder (`register_unwind_info`, `deregister_unwind_info`).
   `crates/runtime/src/instance/allocator/pooling/theseus.rs` turns the commit and decommit
   operations for memory and table pages into no-ops.
4. `crates/runtime/build.rs` compiles `helpers.c` with Theseus-specific compiler options.
5. Dependency substitutions: a forked `object` (no_std write), `wasmparser 0.81` from the
   `theseus-os/wasm-tools` branch `no-std-wasmparser`, `bincode 2.0.0-rc.1`, `spin 0.9.4`,
   `lazy_static` with `spin_no_std`, `rand` with `small_rng`, a `region` port. Theseus's root
   manifest introduces them with "Below are patches for wasmtime-related crates" [CODE
   R/theseus/Cargo.toml:117-123].
6. Fixes for `nightly-2023-06-22` (commit `7bf32fea`).

**Upstream state.** Very active. `main` tip 2026-11-30. At least 500 commits since 2025-11-30 (the
depth cap) from 85 authors in that window. crates.io 51.0.0 (2026-11-20). Workspace version
`52.0.0-dev`, `rust-version = "1.98.0"` [CODE `upstream/main:Cargo.toml:229-234`]. The fork's crate
layout is gone upstream: `crates/runtime/Cargo.toml` and `crates/jit/Cargo.toml` do not exist at
`upstream/main`, which has 38 top-level crates under `crates/`. Upstream provides what the fork was
created for, with a different design: an embedder-implemented platform ABI.
- The `wasmtime` crate has a non-default `std` feature [CODE
  `upstream/main:crates/wasmtime/Cargo.toml:336-348`] and a `custom-virtual-memory` feature [CODE
  `:387-397`].
- Docs [DOC https://docs.wasmtime.dev/stability-platform-support.html, "Support for #![no_std]"]:
  without `std`, a subset of features is supported (runtime, gc, component-model, pulley, async,
  debug, debug-builtins, demangle, anyhow). "This also notably does not include Cranelift or Winch
  at this time meaning that no_std platforms must be used in AOT mode". The embedder must implement
  the equivalent of a C header, `wasmtime-platform.h`. The API "is not guaranteed to be stable at
  this time".
- `examples/min-platform/README.md` [CODE `upstream/main:examples/min-platform/README.md`]: "This
  example is built in Wasmtime's CI with `x86_64-unknown-none` for example as a Rust target".
  `custom-virtual-memory` and `custom-native-signals` are "off-by-default and are optional
  performance optimizations". "Wasmtime effectively requires one pointer of thread-local memory and
  otherwise all other dependencies can be internalized."

**Specific question: stranded or usable?** The fork pins no toolchain (no `rust-toolchain` file is
tracked) and was last adapted to `nightly-2023-06-22`. It is stranded on wasmtime 0.30.0 of October
2021: 8,801 commits behind, on a crate layout (`wasmtime-jit`, `wasmtime-runtime`) that no longer
exists upstream. [INFERRED] The port cannot simply be rebased, because upstream replaced the problem
with its own platform ABI. The fork's remaining value is as an inventory of what a host OS must
supply.

**Specific question: what a no_std host for wasmtime needs.** Upstream's own list [CODE
`upstream/main:examples/min-platform/embedding/wasmtime-platform.h`]:
- always: thread-local storage for one pointer, `wasmtime_tls_get(slot)` and `wasmtime_tls_set(slot, ptr)`;
- with `custom-virtual-memory`: `wasmtime_mmap_new`, `wasmtime_mmap_remap`, `wasmtime_munmap`,
  `wasmtime_mprotect`, `wasmtime_page_size`, and the copy-on-write image calls
  `wasmtime_memory_image_new`, `_map_at`, `_free`;
- with `custom-native-signals`: `wasmtime_init_traps(handler)`, fault delivery with the faulting program counter;
- optional features `custom-sync-primitives` (a lock and rwlock family, `wasmtime_sync_*`) and
  `custom-fiber` (`wasmtime_fiber_init`, `wasmtime_fiber_switch`);
- a global allocator; modules compiled ahead of time elsewhere, or the Pulley interpreter; WIT
  handling at build time, because the `wit-parser` and `wave` features require `std` [CODE
  `upstream/main:crates/wasmtime/Cargo.toml:382-385`].

The fork's 2021 inventory agrees in substance: trap handling with the faulting address,
`.eh_frame` registration for JIT frames, memory mapping and protection, TLS, `catch_unwind`,
thread-locals, blocking sync primitives.

**Verdict: TAKE THE UPSTREAM.** Plan need: the WebAssembly extension runtime with WIT interfaces.
Take crates.io `wasmtime` 51.x with `default-features = false` and implement `wasmtime-platform.h` in
Soliton. The fork is a reference checklist of host interfaces only: it builds nowhere but inside
Theseus and is 51 major releases stale.

### T3 — theseus-os/backtrace-rs

**Identity.** GitHub fork of rust-lang/backtrace-rs [DOC
https://github.com/theseus-os/backtrace-rs]. Branches: `master` (`5e15d73…`, 2022-01-28, the upstream
commit "Bump to 0.3.64", 0 fork-only commits) and `theseus` (`e7366a9…`, 2023-07-12). Not published
separately; crates.io `backtrace` is upstream's (0.3.77). Still used by Theseus at HEAD: yes, as the
in-tree submodule `ports/backtrace` [CODE R/theseus/.gitmodules], installed by
`[patch.crates-io] backtrace = { path = "ports/backtrace" }` [CODE R/theseus/Cargo.toml:120]. 94 of
94 files of the `theseus` branch are identical to the port. Locked dependents: `wasmtime`,
`wasmtime-runtime`, `test_backtrace`.

**Licence.** `LICENSE-APACHE` and `LICENSE-MIT`; `license = "MIT/Apache-2.0"` in the root manifest
(the slash form). 7 of 8 manifests carry no `license` field: `crates/without_debuginfo`,
`macos_frames_test`, `line-tables-only`, `as-if-std`, `cpp_smoke_test`, `dylib-dep`, `debuglink`.
By name these are test and support crates [INFERRED].

**Size.** Fork `master`: 7,321 lines of Rust in 54 files, 8 crates. The port changes 9 files,
+206/−24 lines.

**Activity.** `master`: 773 commits (GitHub `commitCount`); 691 within depth 500 (oldest in the
window 2015-11-09). `theseus` branch: 9 fork-only commits, 2022-02-23 to 2023-07-12; 2 authors
(Kevin Boos 8, Klim Tsoutsman 1). 0 commits since 2025-11-30. No fork release; the 111 tags in my
clone are upstream tags (newest `backtrace-v0.3.77`).

**Divergence from upstream.** `theseus` against `upstream/main`: **417 behind, 9 ahead**. Merge base
`5e15d73…` (2022-01-28). The 9 commits are linear, so upstream was never merged after the fork point.

**What the fork changes.** From the commit messages and `git diff 5e15d73 theseus-branch`. The
branch's README has no statement of purpose (`rg -i theseus`: 0 matches).
- `src/backtrace/theseus.rs` (64 lines): `trace()` drives Theseus's `stack_trace::stack_trace(…)` and
  builds a `backtrace::Frame` from each frame's return address and stack pointer.
  `module_base_address()` returns `None`.
- `src/symbolize/theseus.rs` (71 lines): resolves an address against Theseus's `CrateNamespace`
  sections. `filename`, `lineno` and `colno` return `None` ("TODO: use debuginfo").
- The `cfg_if!` selection in `src/lib.rs`, `src/capture.rs`, `src/types.rs`, `src/print.rs`,
  `src/backtrace/mod.rs` and `src/symbolize/mod.rs` is widened to
  `any(feature = "std", target_os = "theseus")`, with `core`, `alloc` and `theseus_std` replacements.
- `Cargo.toml`: `[target.'cfg(target_os = "theseus")'.dependencies]` with path dependencies
  `../../kernel/stack_trace`, `../../kernel/thread_local_macro`, `../../kernel/sync_block`,
  `../../kernel/memory`, `../../ports/theseus_std` and `spin 0.9.4`. For other targets `addr2line`
  is downgraded 0.17 to 0.16 and `object` moved 0.27 to 0.28.
Commit subjects: "Initial port of backtrace functionality to Theseus. Still missing symbolication
and other features.", "symbolication (resolving symbols) works on Theseus now", "backtrace crate is
fully ported to Theseus", "Replace `mutex_sleep` with `sync_block` (#1)".

**Upstream state.** Active: 50 commits since 2025-11-30 from 17 authors; tip 2026-11-16; crates.io
0.3.77 (2026-10-27); edition 2024, `rust-version = "1.88.0"` [CODE `upstream/main:Cargo.toml`].
Capture backends at `upstream/main` are `miri`, `libunwind` (unix and sgx), `win64`, `win32`, and for
everything else `noop` [CODE `upstream/main:src/backtrace/mod.rs:166-206`]. Symbolisation is `gimli`
(with per-platform `libs_*` and `mmap_*` modules) or `dbghelp`. There is no extension point for a
custom operating system: an unknown target gets `noop` capture. Upstream does not provide what the
fork was created for.

**Verdict: TAKE THE UPSTREAM for userland; REFERENCE ONLY for the kernel.** Plan need: crash dumps.
Upstream `backtrace` is the right dependency wherever it has a backend (userland, once that targets a
std-capable environment). For the kernel the fork shows the two integration points, the `trace`
implementation and the `resolve` implementation, but taking it would mean a copy that is 417 commits
stale with path dependencies into Theseus. [INFERRED] For Soliton's kernel the practical route is an
in-kernel unwinder plus `gimli`, `addr2line` and `object` used directly for symbolisation.

### T4 — theseus-os/spin-rs

**Identity.** GitHub fork of zesterer/spin-rs, home of the `spin` crate [DOC
https://github.com/theseus-os/spin-rs]. The fork was created from mvdnes/spin-rs: its manifest says
`repository = "https://github.com/mvdnes/spin-rs.git"`, and a fetch from that URL still resolves.
Branches: `master` (`5c4470d…`) and `spinlock` (a copy of an upstream branch, not inspected). On
crates.io, `spin` is upstream's: latest 0.12.3, MIT, repository now
`https://codeberg.org/zesterer/spin` [DOC https://crates.io/api/v1/crates/spin]. The fork's version
0.9.8 was never published from the fork. Still used by Theseus at HEAD: yes, as the git dependency
`spin 0.9.8` at `5c4470db…`, declared in `libs/sync/Cargo.toml:9`. Exactly one locked package depends
on it (`sync`, Theseus's own sync wrapper); 85 packages use the registry `spin 0.9.4` and one uses
`0.5.2`.

**Licence.** `LICENSE` file (MIT); `license = "MIT"`; nothing diverges.

**Size.** 5,121 lines of Rust in 12 files, 1 crate. The fork diff touches 4 files, +66/−4.

**Activity.** 375 commits in full history (first 2014-07-10, "Initial commit", Mathijs van de Nes).
Fork HEAD 2023-05-24 ("Add reader/writer count heuristic methods with acquire ordering (#4)").
Fork-only: 7 commits (4 ordinary, 3 merges), 2021-04-14 to 2023-05-24, by 2 authors. 47 author names
in the full history. 0 commits since 2025-11-30. No tags.

**Divergence from upstream.** Against `upstream/master` on GitHub (`9ad6b8c…`, 2026-05-14): **26
behind, 7 ahead**. Merge base `77754ce…` (2023-04-25, "Moved use of MSRV-breaking method"). The fork
did merge upstream: `5d716b1` (2023-01-24, "Merge branch 'master' of github.com:mvdnes/spin-rs"),
`9ff1905` (2023-04-25, "Merge branch 'mvdnes:master' into master") and the pull-request merge
`df1b699`. The GitHub repository is itself behind the released crate (see upstream state).

**What the fork changes** [CODE `git diff 77754ce HEAD`, R/c3-spin-rs]. No README states a purpose.
- `SpinMutex::is_locked_acquire()` (`src/mutex/spin.rs`), `RwLock::reader_count_acquire()` and
  `RwLock::writer_count_acquire()` (`src/rwlock.rs`): the existing heuristic counters with
  `Ordering::Acquire`. [INFERRED] Theseus probes lock state with them.
- `RwLockReadGuard::release(self) -> usize`: drops a read guard and returns the number of readers
  left, with a test.
- `relax.rs`: on x86_64, `asm!("pause")` replaces `core::sync::atomic::spin_loop_hint()`. Commit
  `8770942`: "Force busy-wait loops to use the `pause` asm instruction instead of
  `core::hint::spin_loop()`, which only works correctly if "sse2" is enabled".
- `Cargo.toml`: `edition = "2018"`.

**Upstream state.** Active, in two places. GitHub `master` is 0.11.0 (2026-05-14; CHANGELOG: a
`rustc-dep-of-std` feature, `LazyLock`, MSRV 1.71) with 10 commits since 2025-11-30 from 6 authors.
crates.io 0.12.3 was published 2026-08-17 and points to Codeberg `zesterer/spin`, whose latest
commit is "Bumped version" on 2026-08-17 [DOC https://codeberg.org/zesterer/spin]. None of the fork's
four additions exists at GitHub `master`: a search for the names in `src/mutex/spin.rs`,
`src/rwlock.rs` and `src/relax.rs` returns nothing [CODE `upstream/master`]. Upstream has no
interrupt-safe or IRQ-saving lock; its features are `mutex`, `spin_mutex`, `ticket_mutex`,
`use_ticket_mutex`, `rwlock`, `once`, `lazylock`, `barrier`, `lock_api`, `std`, `portable-atomic`
[DOC `upstream/master:README.md`]. The same README recommends reading an article on why
"spinlocks considered harmful" before using the crate.

**Verdict: TAKE THE UPSTREAM** (crates.io `spin` 0.12.x). Plan need: the few spinlocks outside the
kernel's per-CPU core. The fork's additions are four small accessors Soliton does not need. IRQ
saving is a wrapper Soliton writes itself (see T1).

### T5 — theseus-os/volatile

**Identity.** GitHub fork of rust-osdev/volatile [DOC https://github.com/theseus-os/volatile]. The
fork was created from an older location: its manifest says `repository =
"https://github.com/phil-opp/volatile"`, and `git fetch https://github.com/mvdnes/volatile` now fails
with a credential prompt, which means the repository is gone. Branches: `master` (`73a307a…`) and
`const-generics` (a copy of an upstream branch, not inspected). On crates.io, `volatile` is
upstream's: 0.6.1 (2024-06-06), MIT OR Apache-2.0. The fork's version 0.2.7 was not published from
the fork. Still used by Theseus at HEAD: yes. The root manifest patches it in with the comment "use
our own version of volatile which supports zerocopy" [CODE R/theseus/Cargo.toml:104-105], and
`libtheseus/Cargo.toml:41` and `tlibc/Cargo.toml:46` depend on it directly. The lock shows
`volatile 0.2.7` at `73a307a…` used by 15 packages: `apic`, `e1000`, `early_printer`, `gic`, `hpet`,
`intel_ethernet`, `ioapic`, `iommu`, `ixgbe`, `mlx_ethernet`, `multicore_bringup`,
`nic_initialization`, `pci`, `uart_pl011`, `vga_buffer`. The registry `volatile 0.4.4` is used by one
package (`x86_64`).

**Licence.** `license = "MIT OR Apache-2.0"` in `Cargo.toml`. The fork tracks no licence file (its
files are `.gitignore`, `Cargo.toml`, `Changelog.md`, `src/lib.rs`), whereas `upstream/main` has
`LICENSE-APACHE`, `LICENSE-MIT` and `SECURITY.md`.

**Size.** 265 lines of Rust in 1 file, 1 crate. The fork diff touches 2 files, +10/−54.

**Activity.** 27 commits in full history (first 2016-10-03, "Initial commit: Create a simple
volatile wrapper type", Philipp Oppermann). Fork HEAD 2021-05-24 ("Update zerocopy"). Fork-only: 4
commits, 2019-09-30 to 2021-05-24, one author (Kevin Boos). 4 author names in the full history. 0
commits since 2025-11-30. No fork release; the 8 tag refs on the fork are inherited.

**Divergence from upstream.** Against `upstream/main` (`6e288f14…`, 2024-06-06): **233 behind, 4
ahead**. Merge base `0f6be4f…` (2020-07-29, "Release version 0.2.7"). The 4 commits are linear; no
upstream merge afterwards.

**What the fork changes** [CODE `git diff 0f6be4f HEAD`, R/c3-volatile/src/lib.rs]. The fork has no
README. The fork-only commit messages: "add support for optionally deriving the
`zerocopy::FromBytes` trait for all wrapper structs" (2019-09-30), "Upgrade to zerocopy 0.3.0",
"Update to Rust 1.54.0, changes to const_fn feature", "Update zerocopy".
- Adds the optional dependency `zerocopy = { version = "0.5.0", optional = true }`, on by default,
  and `#[cfg_attr(feature = "zerocopy", derive(FromBytes))]` on `Volatile<T>` (`src/lib.rs:39`),
  `ReadOnly<T>` (`:141`) and `WriteOnly<T>` (`:183`); adds `#[repr(transparent)]` to the latter two.
- Makes `new` unconditionally `const`, adds `#![feature(const_fn_trait_bound)]` (`:27`) and removes
  the `const_fn` feature. The crate needs nightly.

**Where the unsoundness of Theseus issue #1107 lives.** The issue is titled "MappedPages is unsound
when the backing memory is MMIO or DMA regions" (author tatetian, opened 2024-09-16, state open, no
comments visible) [DOC https://github.com/theseus-os/Theseus/issues/1107]. It names Theseus's own
`MappedPages`, not the `volatile` fork. Verified in `R/theseus/kernel/memory/src/paging/mapper.rs`
at Theseus HEAD [CODE]:
- the safe functions `as_type<T: FromBytes>(&self, byte_offset) -> Result<&T, …>` (`:863`; body
  `unsafe { &*(start_vaddr as *const T) }` at `:893-895`), `as_type_mut` (`:904`), `as_slice`
  (`:968`), `as_slice_mut` (`:1020`) and the `into_borrowed*` family (`:1076-1101`) return `&T`,
  `&mut T`, `&[T]` or `&mut [T]` into mapped memory, whether that memory is RAM, MMIO or DMA;
- there are 58 such call sites in `R/theseus/kernel` (`rg` line count of `.as_type…::<`,
  `.as_slice…::<` and `.into_borrowed`).

The fork's part is to enable the pattern: `derive(FromBytes)` on `Volatile<T>` lets `Volatile<Reg>`
serve as `T`, so drivers obtain a `&Volatile<Reg>` that points into device memory. Example:
`R/theseus/kernel/apic/src/lib.rs:273` derives `FromBytes` on a struct whose fields are
`Volatile<u32>` (`:287`, `:297`, `:299`). The issue says the drivers are "probably ok" because they
use `Volatile` fields; the next paragraph gives the reason that is still not sound.

**Why `&Volatile<T>` into device memory is unsound, and what upstream offers instead.**
- Upstream's README, section "Why is there no `VolatileCell`?" [DOC `upstream/main:README.md`]:
  "Rust and LLVM consider `&` and `&mut` references as _dereferencable_. This means that the compiler
  is allowed to freely access the referenced value without any restrictions. So no matter how a
  `VolatileCell` type is implemented, the compiler is allowed to perform non-volatile read
  operations of the contained value". The 0.5.0 changelog entry [DOC `upstream/main:Changelog.md`]:
  "The previous reference-based design was unsound because it allowed the compiler to insert
  spurious reads."
- A concrete non-volatile read inside the fork [CODE `src/lib.rs:38`]: `#[derive(Debug, Default)]`
  on `Volatile<T>` yields a `Debug` implementation that formats `self.0`, a plain read of device
  memory through the shared reference. Safe code reaches it with `{:?}`. (The `Clone` implementation
  at `:130-134` is volatile: it calls `self.read()`.)
- Upstream 0.6.1 wraps raw pointers [CODE `upstream/main`]. `VolatilePtr<'a, T, A = ReadWrite>`
  (`src/volatile_ptr/mod.rs:29`) is created by `unsafe fn new(pointer: NonNull<T>)`
  (`src/volatile_ptr/operations.rs:27`); `read()` is `ptr::read_volatile` (`:86-91`) and `write()`
  is `ptr::write_volatile` (`:111-116`). The other operations are `update`, `as_raw_ptr`,
  `restrict`, `read_only`, `write_only` and an `unsafe map`. None of them returns a `&T`.
  `VolatileRef<'a, T, A>` (`src/volatile_ref.rs:30`) "behaves like a Rust reference type": `new` is
  `unsafe` (`:59`), and `from_ref` (`:104`) and `from_mut_ref` (`:118`) only wrap references to
  ordinary memory. Per the README, "`VolatilePtr` can be freely copied, but not sent across threads
  because this could introduce mutable aliasing."
- Access rights are types: `Readable`, `Writable`, `Copyable`, `ReadWrite`, `ReadOnly`, `WriteOnly`,
  `NoAccess` (`src/access.rs:16-80`).
- `#[derive(VolatileFieldAccess)]` (feature `derive`, crate `volatile-macro` 0.6.0) generates, per
  field, a method on `VolatilePtr<'a, Struct, A>` that returns `VolatilePtr<'a, Field, A::Restricted>`
  [CODE `volatile-macro/src/volatile.rs:87,138`]. This is field-projected volatile access without
  ever forming a reference, which is what the fork's zerocopy derive was for.
- Stable Rust by default; nightly only behind the `unstable` and `very_unstable` features [CODE
  `src/lib.rs:34-41`]. `#![no_std]`, categories `no_std`, `no-std::no-alloc` [CODE
  `upstream/main:Cargo.toml`].

**Upstream state.** Last commit 2024-06-06 ("chore: Release", which is 0.6.1); 0 commits in the
last 12 months; licence files present. Quiet, released and stable in version terms.

**Verdict: TAKE THE UPSTREAM** (`volatile` 0.6.1). Plan need: volatile accessors as the only safe
API for device memory. In Soliton the `unsafe` constructor `VolatilePtr::new` belongs in the kernel's
unsafe crates; drivers then hold `VolatilePtr` values whose uses are safe and never form references.
Do not use the fork: it is nightly-only, four years behind, and built on the reference-based design
that upstream documents as unsound.

### T6 — theseus-os/DFQueue

**Identity.** Original project: the GitHub page has no "forked from" line [DOC
https://github.com/theseus-os/DFQueue]. Not on crates.io (`GET /api/v1/crates/dfqueue` returns no
crate data). Still used by Theseus at HEAD: yes, as the in-tree submodule `libs/dfqueue`
(`.gitmodules`: `url = https://github.com/theseus-os/DFQueue`, `shallow = true`); 6 of 6 files are
identical. Locked dependents: `captain`, `shell`, `libterm`. Branches: `master` and `evaluation`
(`e60df40…`, not inspected).

**Licence.** `LICENSE-MIT`, "Copyright (c) 2017 Kevin Boos"; `license = "MIT"`; nothing diverges.

**Size.** 789 lines of Rust in 2 files (`lib.rs` 673, `mpsc_queue.rs` 116); 1 crate.

**Activity.** 19 commits in full history. First 2017-07-24 ("Initial working commit"). Last
2023-03-27 (`3263d60`, "Placate clippy by not using `box` shortcut (#2)"). 0 commits since
2025-11-30. 2 authors (Kevin Boos 17, Iron(III) Oxide 2). No tags.

**What a "dependency-following queue" is.** That phrase occurs nowhere in the repository. The README
expands DFQ differently [DOC R/c3-dfqueue/README.md]: "DFQ is a **D**ecoupled, **F**ault-tolerant
**Queue** that permits multiple producers and a single consumer. DFQ is compatible with `no_std` and
is interrupt-safe by being entirely lock-free and mostly wait-free." The consumer does not pop. It
calls `peek()` and then `mark_completed()` on an item; "Because each producer retains ownership of
the data items it queues, a producer can query the status of that item's handling by the consumer to
see if it is still on the queue or if something has gone wrong and it has failed. If a failure has
occurred, that producer can enqueue that item again, but of course its original position in the
queue will be lost." Underneath is "a direct port of Rust's std::sync::mpsc::Queue", a port of the
non-intrusive MPSC node-based queue by 1024cores (commit `a8cf64e`), from which the pop operation
was removed.

**Does it need Theseus's task model? No** [CODE R/c3-dfqueue/src at `3263d60`]. The crate has no
dependencies at all, is generic over `T`, uses `#![no_std]` with `extern crate alloc` (`lib.rs:22,30`)
and no nightly feature. A case-insensitive search for "task" or "theseus" in `src/` has no match.
API: `DFQueue::new`, `into_consumer`, `into_producer`; `DFQueueConsumer::{obtain_producer, peek}`;
`DFQueueProducer::{obtain_producer, get_consumer, enqueue}`; `QueuedData::{is_completed,
is_enqueued, has_failed}`; `PeekedData::mark_completed`. Every item is a `QueuedData<T>(Arc<
InnerQueuedData<T>>)` (`lib.rs:224`), so each `enqueue` allocates [INFERRED from the type; not
measured]. Soundness rests on `unsafe impl<T: Send> Send/Sync for MpscQueue<T>`
(`mpsc_queue.rs:36-37`) and for `InnerQueue<T>` (`lib.rs:336-337`); there are 10 `unsafe {` blocks.

**Upstream state.** Not applicable (original project).

**Verdict: REFERENCE ONLY.** Plan need: IPC and ready-queue design. The reusable part is the idea: a
lock-free MPSC queue whose consumer marks items complete instead of removing them, so any holder of
an item can retire a failed one. The crate is unpublished, dormant since 2023, and allocates per
item, which does not fit a per-CPU kernel that avoids shared queues. Write an intrusive variant if a
queue is needed at all.

### T7 — theseus-os/uefi-bootloader

**Identity.** Original project: the GitHub page has no "forked from" line [DOC
https://github.com/theseus-os/uefi-bootloader]. Its own header states the origin [CODE
`uefi-bootloader/src/main.rs:1-3`]: "This crate heavily borrows from rust-osdev/bootloader, some
modules such as `logger` are downright copied. Ideally the modifications would be upstreamed one
day." A two-crate workspace: `uefi-bootloader` (the UEFI application; `.cargo/config.toml` sets the
target `x86_64-unknown-uefi`) and `uefi-bootloader-api` (the `BootInformation` types). Neither name
is on crates.io. Still used by Theseus at HEAD: yes. `uefi-bootloader-api 0.1.0` at `661ea624…` is a
git dependency of `kernel/nano_core` (`Cargo.toml:35-36`, feature `uefi`); the loader is built by
`tools/uefi_builder/{x86_64,aarch64}`. One branch (`master`). No README, no CHANGELOG.

**Licence.** **None.** No licence file is tracked, and neither manifest has a `license` field
[R/c3-uefi-bootloader/uefi-bootloader/Cargo.toml, R/c3-uefi-bootloader/uefi-bootloader-api/Cargo.toml].
No licence grant exists beyond GitHub's view-and-fork terms.

**Size.** 2,685 lines of Rust in 17 files, 2 crates.

**Activity.** 46 commits in full history. First 2022-12-28 ("Initial commit"). Last 2023-03-23
(`661ea62`, "aarch64: fix usage of context prior to `jump_to_kernel` (#3)"). 0 commits since
2025-11-30. 2 authors (Klim Tsoutsman 43, Nathan Royer 3). No tags.

**What the crate does** [CODE R/c3-uefi-bootloader/uefi-bootloader/src at `661ea62`].
- Flow (`main.rs:41-95`): get the framebuffer through the Graphics Output Protocol, install a
  framebuffer logger, read the RSDP address from the UEFI configuration table, then `load_kernel()`,
  `load_modules()`, `exit_boot_services()`, `set_up_mappings(framebuffer)`, `create_boot_info(…)`,
  `jump_to_kernel(…)`.
- Kernel loading (`kernel.rs`): reads `\kernel.elf` from the root of the EFI System Partition through
  the Simple File System Protocol, parses ELF64 with `goblin` 0.6.1, maps every `PT_LOAD` segment at
  its linked virtual address and fills it from the file (`context.rs:112-169`), and copies the ELF
  section table out for the kernel. A segment whose `p_paddr == 0x10_0000` is allocated at exactly
  that physical address (`context.rs:118-124`). [INFERRED] This is a Theseus link-layout rule.
- Modules (`modules.rs`): every file in a `\modules` directory on the same volume is loaded
  page-aligned ("Theseus modules must not share pages"); a missing directory means no modules.
- Page tables (`arch/x86_64/memory.rs:219-236`, `:36-49`, `mappings.rs`): builds a **fresh, empty
  PML4** containing the kernel segments, an 18-page stack with a guard page, the framebuffer, an
  identity mapping of the `jump_to_kernel` routine only, and a recursive entry at PML4 index 510.
  The kernel receives no identity mapping of physical memory. `mappings.rs:12` notes "TODO: Enable
  nxe and write protect bits on x86_64".
- Hand-off (`arch/x86_64/mod.rs:7-23`): `mov cr3`, `mov rsp`, `jmp` to the entry point, with `rdi`
  pointing to `BootInformation` (framebuffer, RSDP address, memory regions, modules, ELF sections).
- **Secondary cores: no.** The tree has no code for starting application processors (a search for
  secondary, AP startup, SMP and mpspec terms has no match).
- Dependencies (`uefi-bootloader/Cargo.toml`, `Cargo.lock`): the `uefi` crate from git
  (`rust-osdev/uefi-rs` at `39cba0ba…`, reported as 0.19.1; the root manifest patches `uefi-macros`
  from the same repository), `goblin` 0.6.1, `x86_64` 0.14.10, `spin` 0.9.6, `zerocopy` 0.6.1,
  `noto-sans-mono-bitmap`, `derive_more`, `paste`, `plain`, `log`, `cfg-if`; aarch64 adds `bit_field`,
  `cortex-a` 8.1 and `tock-registers` 0.8. Nightly features: `step_trait`, `abi_efiapi`,
  `maybe_uninit_slice`, `maybe_uninit_write_slice` (`main.rs:6`) and `pointer_byte_offsets` (API crate).

**Works without Theseus?** The two crates contain no Theseus dependency, so the code is not bound to
Theseus by imports. The kernel-side contract is specific, though: an ELF64 image named `kernel.elf`
at the partition root, linked for its final virtual addresses, entered in long mode with `rdi`
pointing to `BootInformation`, under page tables that map only the items listed above. [INFERRED] A
different kernel could satisfy that contract, but the `p_paddr` rule, the `\modules` directory and
the boot stack size are Theseus choices, and there is no licence under which to reuse the code.

**Upstream state.** Not applicable (original project). The comparison the assignment asks for:

| | theseus-os/uefi-bootloader | rust-osdev `bootloader` 0.11.17 | Limine boot protocol, v12.11.3 |
|---|---|---|---|
| Licence | none | MIT OR Apache-2.0 [DOC README] | BSD-2-Clause [DOC repository page] |
| Architectures, firmware | x86_64 and aarch64, UEFI | "An experimental x86_64 bootloader that works on both BIOS and UEFI systems" [DOC README] | x86-64, aarch64, riscv64, loongarch64 (UEFI), plus IA-32 for the bootloader [DOC README] |
| Kernel format | ELF64, fixed name `kernel.elf` | ELF kernel, configuration in a special ELF section [DOC README] | no format enforced, "ELF is strongly recommended" [DOC PROTOCOL.md] |
| Page tables at hand-off | fresh PML4; no physical identity map; NXE and WP not enabled | optional physical-memory mapping and optional recursive mapping, as configuration [DOC `BootInfo`] | identity mapping only at base revision 0; higher-half direct map with a reported offset; 4- or 5-level paging on request; on x86-64 WP and NX enabled [DOC PROTOCOL.md] |
| Handed to the kernel | framebuffer, RSDP, memory regions, modules, ELF sections | `BootInfo`: memory regions, framebuffer, RSDP, TLS template, ramdisk, kernel and stack placement, plus the two optional mappings [DOC `BootInfo`] | request and response structures: framebuffer, memory map, RSDP, modules, stack size, kernel file and address, DTB, entropy, firmware tags and more [DOC PROTOCOL.md] |
| Secondary cores | not started | no field for it in `BootInfo` [DOC `BootInfo`] | the MP request "will prompt the bootloader to bootstrap the secondary processors" [DOC PROTOCOL.md] |
| Toolchain | nightly | nightly, `bindeps`, `llvm-tools-preview` [DOC README] | not applicable to the kernel; "If booted by EFI, boot services are exited" [DOC PROTOCOL.md] |
| Maintenance | last commit 2023-03-23 | crates.io release 2026-07-27 | release 2026-11-28 [DOC releases feed] |

**Verdict: SKIP.** Plan need: boot path. Soliton boots through Limine, which already does everything
this loader does (ELF load, page tables, framebuffer, memory map, RSDP, modules) and adds secondary
processor start-up, a reported direct-map offset, 5-level paging, more architectures and a release
this week. The Theseus loader is unlicensed, unmaintained since 2023, nightly-only, tied to a 2023
`uefi`-crate revision (crates.io is at 0.41.0, 2026-09-21) and carries a Theseus layout rule. An
honest comparison for a Rust UEFI loader: writing one gives control over the hand-off ABI and the
virtual-memory layout, at the cost of owning UEFI firmware quirks, page-table setup, the ELF loader
and multi-processor start-up. This loader shows the floor for the easy subset without secondary
cores: 2,685 lines. If Soliton ever wants that control, the rust-osdev `bootloader` crate is the
middle path (REFERENCE ONLY: x86_64 only, no secondary-core start-up, nightly with `bindeps`).

## 3. Cross-cutting observations

**Do the forks carry changes upstream lacks?**
- T4: yes, four small accessors (`is_locked_acquire`, `reader_count_acquire`, `writer_count_acquire`,
  `RwLockReadGuard::release`). They are absent from upstream GitHub `master` (0.11.0) and were not
  checked against the Codeberg 0.12.x tree. Soliton does not need them.
- T3: yes, structurally. The port's capture and symbolise backends show where a custom OS must hook,
  and upstream still has no hook: unknown targets fall to `noop` capture.
- T2: no. Upstream replaced the need with its platform ABI, and the fork's crate layout no longer
  exists upstream.
- T5: no. Upstream replaced the fork's purpose with `#[derive(VolatileFieldAccess)]` on a
  pointer-based API, and documents the fork's design as unsound.
- T1, T6 and T7 are originals.

**Are they stranded on an old toolchain?** No fork carries a `rust-toolchain` file. All four port
branches ended between 2021 and 2023, and T1, T5 and T7 need nightly feature gates
(`negative_impls`, `const_fn_trait_bound`, `step_trait`, `abi_efiapi`, `maybe_uninit_slice`,
`maybe_uninit_write_slice`, `pointer_byte_offsets`) whose present status I did not verify, because
nothing was built. The clearer stranding is in the dependencies: T2 sits on wasmtime 0.30.0 (8,801
commits behind), T3 on backtrace 0.3.64 (417 behind), T4 on spin 0.9.8 (26 behind GitHub master),
T5 on volatile 0.2.7 (233 behind). All seven repositories have 0 commits since 2025-11-30, and
Theseus pins each of them at its current HEAD.

**What does a no_std host for wasmtime need?** One thread-local pointer is the only unconditional
requirement; virtual memory, copy-on-write images and native trap delivery are opt-in features; sync
primitives and fibers are further optional features; modules must be compiled ahead of time or run on
Pulley, because Cranelift and Winch need `std` (details and symbol names in T2). The Theseus fork's
inventory from 2021 agrees, and adds two items that matter for crash dumps: registering JIT
`.eh_frame` with the OS unwinder, and resuming the guest after a handled trap.

**Licence hygiene of the set.** Two repositories have no licence file (T1; the T5 fork), and one has
no licence at all (T7). In T2 and T3 only the library manifests declare a licence. Every upstream
Soliton would take instead is permissively licensed and ships licence files: `spin` (MIT),
`volatile`, `backtrace` and `bootloader` (MIT OR Apache-2.0), `wasmtime` (Apache-2.0 WITH
LLVM-exception), Limine (BSD-2-Clause).

**One motif, three times.** T1's guard, T5's lesson and T2's ABI agree: interrupt state and device
memory should be reached only through types that never hand out a reference, and the contract
between a host OS and an embedded runtime should be a small explicit ABI. The T2 and T3 ports did the
opposite: path dependencies from the third-party crate into the kernel tree.

## 4. Not verified

- Nothing was built. Compile status is unknown for every crate, as is the present status of the
  nightly feature gates named in section 3. "Stranded" statements rest on versions and dates.
- The Codeberg tree of `spin` 0.12.x was not cloned. T4's "absent upstream" claims hold for GitHub
  `master` (0.11.0) only.
- The wasmtime behind-count (8,801) is from the GitHub compare API, not from a local `rev-list`.
  Fork `main` totals (9,037 and 773 commits) are the GitHub HTML `commitCount`, not a full clone.
- For T2 and T3 the "first commit" of the shared history is depth-limited (oldest in the window:
  2020-01-17 and 2015-11-09).
- T7: "no secondary-core start-up" is the absence of matching code in a 2,685-line tree, not a
  statement by the author.
- T7: the purpose of the `p_paddr == 0x10_0000` rule is inferred; the code has no comment on it.
- T7: Limine protocol facts come from a WebFetch summary of `PROTOCOL.md` made by a small model. The
  quoted sentences are what it returned; exact offsets and the complete request list were not read
  first-hand.
- T7: the implementation language of Limine, and the image size or boot time of any loader, were not
  examined.
- T7: for the rust-osdev `bootloader` crate it was not verified whether it starts application
  processors; the `BootInfo` page lists no such field and the README is silent. The crate's README
  calls itself experimental.
- T5: issue #1107 is reported as open with no visible comments from one page fetch. The claim that
  the fork's derived `Debug` performs a non-volatile read is read from the code, not shown by a test.
- T5: upstream's slice operations and `unstable` features were not read; only the operations listed
  in T5 were checked.
- T6: per-item allocation is inferred from the `Arc` in `QueuedData`; not measured. The `evaluation`
  branch was not inspected.
- T1: the doc comment at `mutex_irqsafe.rs:9-18` mentions a "runtime" and a "deschedule function";
  no such code exists in the crate, and I did not trace where the text came from.
- The brief's statement that Theseus is pinned to `nightly-2023-10-27` was not re-verified here.
- crates.io absence of `irq_safety`, `dfqueue`, `uefi-bootloader` and `uefi-bootloader-api` rests on
  empty or 404 API responses for those exact names.
- GitHub page statistics (stars, forks, open issues) were not collected, and the extra branches
  (`spinlock`, `const-generics`, `evaluation`, `no_std_support` beyond its tip) were not inspected.
- Whether any chosen upstream builds for Soliton's targets was not tested.

## 5. Sources

**Local trees** (commits in the table of section 0).
- `/var/tmp/os-research/repos/c3-irq_safety`, `c3-wasmtime`, `c3-backtrace-rs`, `c3-spin-rs`,
  `c3-volatile`, `c3-dfqueue`, `c3-uefi-bootloader`, each with its upstream ref where one exists.
- `/var/tmp/os-research/repos/theseus` at `1fbfe567075a65ed749b6680db1aeb538819c70c`
  (`Cargo.toml`, `Cargo.lock`, `.gitmodules`, `kernel/memory/src/paging/mapper.rs`,
  `kernel/apic/src/lib.rs`, `kernel/nano_core/Cargo.toml`, `libs/sync/Cargo.toml`,
  `libs/dfqueue`, `ports/backtrace`, `ports/wasmtime`, `ports/README.md`).

**Web.**
- https://github.com/theseus-os/irq_safety
- https://github.com/theseus-os/wasmtime
- https://github.com/theseus-os/backtrace-rs
- https://github.com/theseus-os/spin-rs
- https://github.com/theseus-os/volatile
- https://github.com/theseus-os/DFQueue
- https://github.com/theseus-os/uefi-bootloader
- https://github.com/theseus-os/Theseus/issues/1107
- https://api.github.com/repos/bytecodealliance/wasmtime/compare/35cdd53989b5eaa01691aac915d60cf609776ab6...main
- https://crates.io/api/v1/crates/{irq_safety,dfqueue,uefi-bootloader,uefi-bootloader-api,volatile,spin,backtrace,wasmtime,bootloader,uefi}
  and `/versions` for `volatile`, `spin`, `backtrace`, `wasmtime`, `bootloader`, `uefi`
- https://codeberg.org/zesterer/spin
- https://docs.wasmtime.dev/stability-platform-support.html
- https://raw.githubusercontent.com/rust-osdev/bootloader/main/README.md
- https://docs.rs/bootloader_api/latest/bootloader_api/
- https://docs.rs/bootloader_api/latest/bootloader_api/info/struct.BootInfo.html
- https://github.com/limine-bootloader/limine
- https://raw.githubusercontent.com/limine-bootloader/limine/HEAD/README.md
- https://github.com/limine-bootloader/limine/releases.atom
- https://github.com/limine-bootloader/limine-protocol/blob/trunk/PROTOCOL.md
