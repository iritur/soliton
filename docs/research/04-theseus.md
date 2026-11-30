> **Soliton research dossier — study 04 of 15.** Prepared 2026-11-30 by an automated researcher from primary sources; evidence classes are defined in [00-methodology.md](00-methodology.md) §3.3. Nothing was built or run. Independent verification: [verify/04-theseus.md](verify/04-theseus.md); any corrections are recorded in the addendum at the end of this file.

# Theseus (theseus-os/Theseus) — deep study notes

> STATUS: **final** (all sections written). Research date: 2026-11-30 (UTC). Read-only study; nothing was built or
> executed from the clone. Papers were read as streamed text (`curl -sL <pdf> | pdftotext - -`), never saved to disk.

## Evidence-class legend
- [CODE path:symbol] — read directly in source at the snapshot commit `1fbfe567`.
- [DOC url] — project docs / README / book / source comments describing design intent.
- [PAPER url] — peer-reviewed paper or preprint (PDF text read by me unless marked otherwise).
- [CLAIM url] — author/community statement without independent evidence.
- [INFERRED] — my own reasoning from the above.

## Snapshot
| repo | clone time (UTC) | HEAD | commit date | default branch |
|---|---|---|---|---|
| theseus-os/Theseus, blobless clone (`--filter=blob:none`), full history, path `/var/tmp/os-research/repos/theseus` | 2026-11-30T14:01:48Z–14:01:51Z | `1fbfe567075a65ed749b6680db1aeb538819c70c` | 2024-09-22T20:45:57+02:00 | `theseus_main` |
| submodules (shallow, initialized 2026-11-30T14:03:23Z) | — | `libs/core2` 50d84d93, `libs/dfqueue` 3263d60f, `libs/indexmap` 08f273cf, `ports/backtrace` e7366a98, `ports/region` 635bcf86, `ports/wasmtime` 2e651271 | — | — |

Other remote branches (last commit): `osdi20ae` ec634bc4 2020-09-04 (OSDI artifact-evaluation), `github_pages`
2024-09-22, `arm-cortex-m4-port` 2021-09-19, `new-scheduler-test` 2023-10-04, `std_dep` 2022-10-07,
`update-docker` 2023-11-23, `usb`/`usb_driver`/`revert-86-usb` 2018-11-17, two `dependabot` branches. 15 remote heads
in total, **0 tags**.

---

## 0. Summary card

Theseus is a **research OS written from scratch in Rust** built around *intralingual design*: every OS component —
drivers, file systems, networking, the window manager, the shell, applications — is a Rust crate that is compiled to a
relocatable ELF object file and loaded, at run time, into **one single address space at one privilege level**. The
kernel is itself a linker: when a crate references a symbol that is not yet loaded, the runtime finds the crate whose
name is the symbol's crate prefix, loads and relocates it on demand, and records every cross-crate relocation as a
bidirectional dependency edge. Protection comes from the Rust compiler instead of hardware: resources are owning values
(a `MappedPages` drop unmaps and frees; a `TaskRef` drop releases a task), a panic or CPU exception is turned into
DWARF stack unwinding that kills only the offending task, and crates can be replaced while the system runs
("live evolution") by rewriting the dependents' relocation entries [PAPER osdi20-boos.pdf §3–6; CODE
`kernel/mod_mgmt/src/lib.rs`, `kernel/crate_swap/src/lib.rs`]. The tree is a faithful, buildable implementation of the
papers (CI builds and boots it in QEMU), **but it is a kernel-only system**: userspace support was deleted in 2019, there
are no processes or privilege separation, no GPU, and the GUI is a software compositor over the boot framebuffer with a
hard-coded 9×16 bitmap font. Its lead author (68% of commits) has moved on to other Rust projects; **the default branch
has had no commit since 2024-09-22, and every issue I checked that was opened in Aug–Dec 2024 is unanswered**.

| Item | Value | Evidence |
|---|---|---|
| Origin / affiliation | Created by **Kevin Boos** as his PhD work at **Rice University** (advisor Lin Zhong); continued as "Research Engineer at Rice and Yale University" (2020) after Zhong moved to **Yale**. KISV'23 lists Boos as "Theseus Systems". GitHub profile today: "Principal Architect at @futurewei-tech", "Working on Project Robius, Robrix, and Makepad". | [PAPER osdi20 author affiliations] [DOC theseus-os.com/kevinaboos] [PAPER kisv2023ijaz.pdf] [github.com/kevinaboos] |
| First commit | `3cf34608` 2017-05-15 "Initial commit, with early history wiped." (real start earlier; PLOS'17 paper already describes it) | [CODE git log] |
| Latest commit | `1fbfe567` 2024-09-22 "Makefile: add support for building on FreeBSD (#1103)" | [CODE; github.com commits page] |
| Latest release | **None** — 0 tags, 0 GitHub releases | [CODE `git tag -l`; github.com repo page] |
| Licence(s) | **MIT** only (`LICENSE-MIT`); one Apache-licensed third-party file set (`LICENSE-APACHE` in tree). Submodules carry their own licences (not checked). | [CODE] |
| Repository status | **Dormant**. 3.2k stars, 189 forks, 41 open issues, 29 open PRs; newest issue 2024-12-25; last activity of any kind: one comment 2025-08-11 (#1014). README still says "under active development". | [github.com pages, 2026-11-30] [DOC README L17] |
| Governance / funding | Single-maintainer research project (squash-merge PRs). Funding acknowledged: NSF awards **#2130257, #2112562** (KISV'23); "Futurewei Technologies is funding our ongoing open-source work on Theseus OS" (June 2021); personal GitHub Sponsors. An NSF award 2416594 "CSR: Small: Lightweight Correctness of System Software Leveraging Rust" (2024) appears in a search snippet — **not verified** (award page empty). | [PAPER kisv2023ijaz.pdf ack.] [DOC theseus-os.com/kevinaboos] [CODE .github/FUNDING.yml] |
| Stated goals | "experiment with novel OS structure, better state management, and how to leverage intralingual design principles to shift OS responsibilities like resource management into the compiler"; "useful in high-end embedded systems or edge datacenter environments"; fault recovery "without redundancy"; "easier and more arbitrary live evolution" | [DOC README L13–18] |
| Stated non-goals / admitted gaps | "not yet mature"; all code must be safe Rust (unsafe languages "require hardware protection"); "because userspace support is currently disabled"; aarch64: "most of the core subsystems are complete" but not all crates; the display subsystem "is in need of complete redesign. It is inefficient and poorly implemented" | [DOC README] [CODE task/src/lib.rs L783] [DOC book/src/subsystems/display/display.md] |

---

## 1. Metrics

### 1.1 GitHub (github.com HTML pages fetched 2026-11-30; no REST API used)
| Metric | Value |
|---|---|
| Stars | 3.2k |
| Forks | 189 |
| Watchers | 37 |
| Open issues | 41 |
| Open pull requests | 29 |
| Commits (page header) | 1,263 |
| Releases / tags | 0 / 0 |
| Languages bar | not captured by the fetch (see §1.3 for measured LOC) |

### 1.2 Git history (local clone)
- Commits: **1263** (`git -C $R rev-list --count HEAD`); merge commits: **0**.
- Distinct authors (`git log --format='%aN' | sort -u | wc -l`): **47**.
- **Bus factor**: Kevin Boos **856/1263 = 67.8%**; top-2 (Boos + Klim Tsoutsman 105) 76.1%; top-3 (+AryanSefidi 48)
  79.9%. Others: Nathan Royer 46, Ramla Ijaz 36+6, snoword 22, NamiLiy 16, hecatia-elegua 16, apham727 13,
  amab8901 13, Bowen Liu 10.
- Authors per year: 2017:3 · 2018:11 · 2019:14 · 2020:6 · 2021:11 · 2022:15 · 2023:10 · 2024:4.

Commits per quarter (`git log --format='%cI' | awk '{y=substr($0,1,4); m=substr($0,6,2)+0; q=int((m-1)/3)+1; print y"Q"q}' | sort | uniq -c`):

| Quarter | Commits | Quarter | Commits | Quarter | Commits | Quarter | Commits |
|---|---|---|---|---|---|---|---|
| 2017Q2 | 71 | 2019Q3 | 22 | 2021Q4 | 23 | 2023Q4 | 28 |
| 2017Q3 | 68 | 2019Q4 | 18 | 2022Q1 | 29 | 2024Q1 | 1 |
| 2017Q4 | 67 | 2020Q1 | 44 | 2022Q2 | 34 | 2024Q2 | 0 |
| 2018Q1 | 123 | 2020Q2 | 47 | 2022Q3 | 76 | 2024Q3 | 4 |
| 2018Q2 | 87 | 2020Q3 | 13 | 2022Q4 | 94 | 2024Q4 | 0 |
| 2018Q3 | 29 | 2020Q4 | 16 | 2023Q1 | 99 | 2025Q1–2026Q4 | **0** |
| 2018Q4 | 13 | 2021Q1 | 18 | 2023Q2 | 64 | | |
| 2019Q1 | 29 | 2021Q2 | 25 | 2023Q3 | 39 | | |
| 2019Q2 | 39 | 2021Q3 | 43 | | | | |

**Velocity 2025–2026: zero commits, zero new issues, one issue comment (2025-08-11).**

### 1.3 LOC by language (tracked files at HEAD; raw `wc -l`, blanks and comments included)
Command: `git -C $R ls-tree -r --name-only HEAD | grep -E '\.rs$' | sed "s|^|$R/|" | xargs -d '\n' cat | wc -l` (same pattern per extension).

| Extension | Files | Lines |
|---|---|---|
| `.rs` | 410 | **110,862** |
| `.toml` (274 Cargo.toml + Cargo.locks + book/cfg) | 277 | 6,423 |
| `.md` | 46 | 2,686 |
| Makefile | 6 | 1,347 |
| `.asm` | 6 | 1,245 |
| `.sh` | 16 | 590 |
| `.h` | 7 | 588 |
| `.ld` | 3 | 313 |
| `.s` | 4 | 266 |
| `.c` | 3 | 145 |
| `.py` | 1 | 63 |
| **all tracked files** | **849** | **146,273** |

`.rs` lines by top-level directory: kernel **78,710** (275 files) · applications 10,823 (64) · ports 7,485 (8; mostly
`ports/theseus_std`) · libs 7,087 (25) · tools 2,916 (15) · tlibc 2,360 (10) · old_crates 1,271 (9) · libtheseus 88 ·
compiler_plugins 70 · theseus_features 52.

### 1.4 Crates
`Cargo.toml` count per top-level dir: **kernel 171** (159 directories + 12 nested crates such as `acpi/madt`,
`cls/cls_macros`, `displayable/text_display`) · applications 57 · libs 19 · tools 13 · old_crates 8 · tlibc 1 ·
libtheseus 1 · theseus_features 1 · compiler_plugins 1 · 6 git submodules (see Snapshot). `Cargo.lock` lists ~438
packages. At OSDI'20 time the paper reported "246 crates of which 176 are first-party" [PAPER osdi20 §1].

### 1.5 Tests and CI
- `.github/workflows/test.yaml`: **QEMU Test** on PRs → `make test` = build with `--features theseus_tests
  --features first_application/qemu_test`, boot in QEMU with `isa-debug-exit`, exit code 17 = pass, 10-min timeout.
- `.github/workflows/check-clippy.yaml`: `make clippy ARCH=x86_64` and `ARCH=aarch64` on PRs.
- `.github/workflows/docs.yaml`: book + rustdoc + cspell on push/PR; deploys to the `github_pages` branch on push to
  `theseus_main`.
- **Test inventory**: 20 `test_*` application crates + `unwind_test` (21). The runner `applications/qemu_test` spawns
  each `test_*.o` as an application task and joins it; it **ignores 3**: `test_libc`, `test_panic`, and
  `test_channel` — comment: "`test_channel` has a bug that causes deadlock" [CODE qemu_test `ignore()`]. `unwind_test`
  is not matched by the `test_` prefix, so CI does not run it. In-crate unit tests exist (`frame_allocator/src/test.rs`
  227 lines, `memory_structs/src/test.rs`) but only run inside the OS. Benchmarks: `bm`, `channel_eval`, `heap_eval`,
  `rq_eval`, `scheduler_eval` + `kernel/libtest` (HPET/PMU helpers). **No host-run unit tests, no fuzzing, no
  sanitizers, no coverage.** Whether `test_ixgbe`/`test_mlx5` pass in QEMU CI is not verified.
- Last CI run: not checked (Actions page not fetched); badges in README point at the three workflows.

### 1.6 Size by top-level directory (tracked files / `.rs` lines)
kernel 456 / 78,710 · applications 122 / 10,823 · libs 54 / 7,087 · ports 13 / 7,485 · tools 46 / 2,916 · tlibc 23 /
2,360 · old_crates 23 / 1,271 · book 43 / 0 (md) · scripts 10 / 0 · libtheseus 5 / 88 · cfg 8 / 0 · docker 4 ·
extra_files 16 · compiler_plugins 3 / 70 · theseus_features 2 / 52 · c_test 3 · github_pages 3.

---

## 2. Architecture

### 2.1 Kernel model & privilege structure (critical)
**Model.** Single address space (SAS), single privilege level (SPL), modular, everything — kernel, drivers, libraries,
apps — in ring 0 [DOC book/src/design/design.md "Theseus is a safe-language OS, in which everything runs in a single
address space (SAS) and single privilege level (SPL)"; book/src/design/idea.md "we run all code at Ring 0 … rendering
hardware privilege levels obsolete"]. The custom target `cfg/x86_64-unknown-theseus.json` sets `"os": "theseus"`,
`panic-strategy: unwind`, `relocation-model: static`, `code-model: large`, `tls-model: local-exec`, SSE/AVX disabled
(`+soft-float`), `disable-redzone: true`, `merge-functions: disabled`. `MemoryManagementInfo`/`MmiRef` (the per-task
"address space") still exists on every `Task`, but the page-table switch on context switch is commented out ("Since
there is only a single address space (as userspace support is currently disabled)") [CODE task/src/lib.rs L801–820].

**What the safe-language design guarantees (project says).** Memory safety + type safety + ownership replace hardware
protection; the compiler sees the whole program "without gaps", so invariants about OS semantics can be enforced
[PAPER osdi20 §2–3]. **What I verified.** The kernel tree has **602 lines containing `unsafe`**
(`grep -rn "unsafe" kernel applications libs ports/theseus_std tlibc --include='*.rs' | wc -l`) and 62 `extern "C"`
items in `kernel/`. The paper itself reported "72 unsafe code blocks or statements across 21 crates" in 2020 and
 classifies unsafe code as *innocuous* vs *infectious* [PAPER osdi20 §8]. The runtime linker patches other crates'
code with `unsafe` remap+write [CODE mod_mgmt `perform_relocations`, crate_swap L424–453]. So the TCB is: rustc+LLVM
(pinned **nightly-2023-10-27**), `core`/`alloc`, every `unsafe` block, the linker, the unwinder and the context-switch
asm. Safety is *relative to that base*, and the authors say so: "Theseus must trust the Rust compiler and its
core/alloc libraries to uphold safety without soundness holes" [PAPER osdi20 §8].

**Isolation between tasks without address spaces.** Tasks are *cooperative by type*: they share types directly
(`Arc`, channels); separation is provided by aliasing rules and by the ability to unwind a misbehaving task.
`KillReason::{Requested, Panic, Exception}` is the complete set of "fault" outcomes [CODE task_struct]. There is no
confidentiality/integrity boundary: any crate can call any other crate's `pub` symbol (the symbol map is flat per
namespace) — namespaces exist for *versioning/evolution*, not for security [INFERRED from mod_mgmt design; DOC
book/misc/crate_namespaces.md]. There is exactly **one privilege boundary** and **zero** memory-protection boundaries
between tasks. The MMU is used only for convenience mapping (and W^X on text/rodata of loaded crates).

**Toolchain coupling (verified in tree).** The loader keys on rustc's symbol-hash suffix (`name::h<hash>`,
`SECTION_HASH_DELIMITER = "::h"`) [CODE crate_metadata L121]; requires one object per crate (`Cargo.toml`:
`codegen-units = 1`, `incremental = false` — "That messes up our module loading"); depends on `.eh_frame`/
`.gcc_except_table` layout; needs the synthetic relocation symbols `__THESEUS_CLS_SIZE` / `__THESEUS_TLS_SIZE`
[CODE mod_mgmt L2294–2327]; and patches `libc`, `volatile`, `getopts`, `core2`, `bincode`, `wasmparser`,
`target-lexicon`, `noline` with Theseus-specific git forks (`[patch.crates-io]` in Cargo.toml). "Fuzzy" hash-less
matching exists but is "potentially dangerous" [CODE mod_mgmt L505–515]. Consequence: nothing in the tree has been
validated against a compiler newer than a 2023 nightly.

### 2.2 Boot path
[CODE `kernel/nano_core/src/{lib.rs,bios.rs,uefi.rs}`, `kernel/captain/src/lib.rs`, Makefile L20–60, L193–262]
1. **Bootloader**: default **GRUB** ISO via `grub-mkrescue` (BIOS + **Multiboot2**; `boot_info` wraps the
   `multiboot2` crate 0.14). Alternatives: **Limine** (pre-built pinned to commit `3f6a330`, "newer versions … may not
   work") and **UEFI/OVMF** (`tools/uefi_builder`; the *only* path on aarch64: "aarch64 only supports booting via
   UEFI"). Crates travel as bootloader modules, optionally packed as one `modules.cpio.lz4`.
2. **nano_core** (291 lines): IRQs off → serial logger → early IDT → early printer on the boot framebuffer →
   `memory_initialization::init_memory_management` (kernel text/rodata/data mappings, stack+guard page, heap,
   recursive paging) → `state_store::init` → `mod_mgmt::init` (modules become read-only `MemFile`s under
   `/namespaces/_kernel` (`k#…`) and `/namespaces/_applications` (`a#…`)) → `parse_nano_core` (nano_core parses its own
   image so later crates can link against it). Under `cfg(loadable)` it then loads `captain` and `panic_wrapper` as
   crates and calls `captain::init` through a symbol lookup + unsafe fn cast; in the default build they are linked
   statically.
3. **captain::init** (238 lines): TSC clock → ACPI early → interrupt controllers → full IDT (`exceptions_full`) →
   `scheduler::init` → `spawn::init` (bootstrap task per CPU) → AP bring-up → `tlb_shootdown::init` → per-core heaps →
   PAT → `window_manager::init` → `device_manager::init` → `task_fs::init` → console detection →
   `first_application::start` (shell on x86_64, `hello` on aarch64, `qemu_test` in test builds) → cleanup bootstrap
   tasks → IRQs on → `schedule()`.
   aarch64 gates out: window manager, per-core heaps, full exception handlers ("aarch64 simply logs exceptions and
   crash; porting exceptions_full hasn't been done yet") [CODE captain L139–141, 154, 167, 182].

### 2.3 Execution model (critical)
**Task = thread with an owned stack** [CODE `kernel/task_struct/src/lib.rs`].
`Task { inner: IrqSafeMutex<TaskInner{ saved_sp, kstack: Stack, pinned_cpu, kill_handler, env, restart_info, waker }>,
id, name, running_on_cpu: AtomicCell<OptionalCpuId>, runstate: AtomicCell<RunState>, suspended, mmi: MmiRef,
is_an_idle_task, app_crate: Option<Arc<AppCrateRef>>, namespace: Arc<CrateNamespace>, tls_area: TlsDataImage }`;
`RunState = Initing | Runnable | Blocked | Exited | Reaped` with CAS transitions in `block()`/`unblock()`.

**How task state is owned and moved (the type-level design).**
- `TaskRef(Arc<TaskRefInner>)` — shareable handle; global `TASKLIST: IrqSafeMutex<BTreeMap<usize, TaskRef>>`.
- `JoinableTaskRef` is deliberately **not `Clone`** (`static_assertions::assert_not_impl_any!(JoinableTaskRef:
  Clone)`): exactly one owner may join; its `Drop` clears `joinable`, making the task an *orphan* that is auto-reaped
  [CODE task L366–437].
- `ExitableTaskRef` is **`!Send + !Sync`** and can be obtained **once**, by the task itself at first execution
  (`init_current_task`) — "a task is the only one who should be able to mark itself as exited" [CODE task L460–557].
- `BootstrapTaskRef::finish(self)` = `drop(self)` → removes from runqueue + `mark_as_exited` [CODE spawn L132–167].
- "Current task" is a `#[thread_local] static CURRENT_TASK: RefCell<Option<TaskRef>>` in each task's TLS image; a
  context switch re-points the TLS base register at the next task's `TlsDataImage` [CODE task `set_as_current_task`].
- New tasks inherit `mmi`, `namespace`, shared `env`, and `app_crate` from the spawner through `InheritedStates`
  ("Theseus doesn't have a true parent-child relationship between tasks") [CODE task_struct L618–659].

**Task-switching mechanism.** A classic **stack switch** — there is **no slot/continuation abstraction** in this tree
(checked: `grep` for continuation-like types finds only CPU-local-storage "slots" in `cls`). On spawn,
`setup_context_trampoline` writes a register `Context` at the top of the new stack with the task id in the first
register and the return address set to `task_wrapper`; `func`+`arg` are boxed and the raw pointer stored at the
*bottom* of the stack. First switch-in "returns" into `task_wrapper`, which reads the id, initialises TLS, re-boxes the
closure, and calls `catch_unwind::catch_unwind_with_arg(func, arg)`. Switching stores `saved_sp` and jumps through the
`context_switch` asm routine under a `PreemptionGuard` (preemption disabled, interrupts enabled); with
`simd_personality` there are nine regular/SSE/AVX variants. After the switch, the previous task's `TaskRef` removed from
its TLS slot is dropped from CPU-local storage (`DROP_AFTER_TASK_SWITCH`) so the stack is never freed while in use
[CODE task `task_switch_inner`, L841–871].

**Blocking / awaiting.** `block()` sets `RunState::Blocked`; the caller then drops a `ScheduleOnDrop` which calls
`schedule()` **from inside the blocked task's own stack**, which stays parked until `unblock()`. Consequences
[INFERRED from code]: (a) blocking never grows a stack — depth is just call depth — but (b) every waiter holds a whole
stack: `KERNEL_STACK_SIZE_IN_PAGES = 16` (64 KiB; 32 pages in debug) + guard page, fixed, never grown or shared.
`WaitQueue::wait_until(condition)` implements "block until predicate". The `dreadnought` async executor (195 lines,
2022-12) is, in its own words, "very experimental … We currently spawn an OS thread (task) per future … Calling it an
executor is generous" — so `async` gives **no** stack savings here [CODE kernel/dreadnought/src/lib.rs].
Idle tasks are `spin_loop()`s ("TODO: put this core into a low-power state") [CODE spawn `idle_task_entry`].

**Exit, join, unwind.** Exit value is `ExitValue::Completed(Box<dyn Any + Send>) | Killed(KillReason)`; the typed
`TaskJoiner<R>` is commented out ("requires many sweeping changes") [CODE spawn L535–563]. `join()` installs a
`core::task::Waker` (`waker_generic`) that unblocks the joiner when the task stores its exit value, with
Release/Acquire fences on both sides [CODE task `JoinableTaskRef::join`, `internal_exit`].
- Panic → `panic_entry` (lang items) → `panic_wrapper` → `unwind::start_unwinding`: a `StackFrameIter` over `.eh_frame`
  (parsed with `gimli`, plus `external_unwind_info`) walks frame by frame, parses the LSDA (`.gcc_except_table`,
  `lsda.rs`), jumps into each landing pad, which returns into `_Unwind_Resume` → `continue_unwinding()`. The
  personality function is bypassed ("we use a custom unwinding flow") [CODE unwind/src/lib.rs header, L120–128].
  Landing pads run the normal `Drop` glue, so locks/guards are released.
- Page faults and other exceptions go to `exceptions_full` ("task-aware, and will kill a task on an exception"), which
  unwinds the faulting task rather than panicking the system [CODE exceptions_full header].
- **No unwinding on aarch64**: `#[cfg(not(target_arch = "x86_64"))] let result = Ok(task_entry_func(task_arg));`
  [CODE spawn L736–738]. **`TaskRef::kill()` does not unwind** ("Currently this immediately kills the task without
  performing any unwinding cleanup … TODO FIXME"), and `internal_exit` hits a `todo!()` when the task being killed is
  not the running one ("Unhandled scenario … task wasn't running but its current task TLS variable needs to be cleaned
  up!") [CODE task L196–253]. `dreadnought`'s `abort()` uses that `kill` ("the aborted task isn't unwound"). Open
  tracking issue #770 "Unwind cancelled tasks".
- **Restartable tasks**: `spawn_restartable` stores `RestartInfo { func: Box<dyn Any>, argument: Box<dyn Any> }`
  (needs `F: Clone`) and on exit/kill spawns a fresh instance with the same name/pinning; with
  `cfg(use_crate_replacement)` `fault_crate_swap::self_swap_handler` first swaps the crate that was flagged as faulty
  and fixes up the function/argument pointers [CODE spawn `task_restartable_cleanup_final`].

**Schedulers implemented.** One trait `task::scheduler::Scheduler { next, add, busyness, remove, as_priority_scheduler,
drain, tasks }` + `PriorityScheduler`; one `Arc<PreemptionSafeMutex<dyn Scheduler>>` per CPU in a global `SCHEDULERS`
vector; `add_task` chooses the **least busy** CPU.
| Crate | Policy | Selection |
|---|---|---|
| `scheduler_round_robin` | `VecDeque`, first runnable, move to back, idle task otherwise | **default** |
| `scheduler_priority` | priority queue | `make THESEUS_CONFIG=priority_scheduler` |
| `scheduler_epoch` | token-based proportional share: `tokens_i = max(Σprio,100)·(prio_i+1)/Σprio`, MAX_PRIORITY 40, default 20 | `THESEUS_CONFIG=epoch_scheduler` |
`set_policy()` drains and refills runqueues when the policy is replaced at run time; `inherit_priority()` /
`PriorityInheritanceGuard` give priority inheritance [CODE task/src/scheduler.rs]. Timeslice 8 ms
(`CONFIG_TIMESLICE_PERIOD_MICROSECONDS = 8000`). The policy is a build-time `cfg`, yet the tree *does* have a
`dyn Scheduler` interface — i.e. the conventional "common scheduler interface" the OSDI paper argued against
[PAPER osdi20 §7.1] has since been introduced [INFERRED; CODE scheduler.rs L27]. No energy-aware, deadline or
fair-share policy; #1096 (MLFQ) open.

**SMP.** x86_64: APs via `ap_start` + `multicore_bringup`, per-CPU scheduler/idle/bootstrap task/heap,
`#[cls::cpu_local]` CPU-local storage, TLB shootdown by IPI (`tlb_shootdown`), `cpu::CpuId`. aarch64: "no multicore
support on aarch64 at the moment" [CODE captain L167].

**Interrupts & timers.** x86_64: IDT (`interrupts`, `locked_idt`), LAPIC/IOAPIC (`apic`, `ioapic`), PIC, HPET, TSC,
RTC, PMU (`pmu_x86`); aarch64: GIC (`gic`), generic timer. Handlers are registered per-IRQ (`interrupt_handler!`
macro, `EoiBehaviour`); the scheduler's `timer_tick_handler` advances `sleep` ticks, sends EOI, then `schedule()`.
`irq_safety` (separate repo, pinned) and `preemption` supply hold-interrupts / hold-preemption guards used as proof of
exclusive access [DOC book/src/subsystems/task.md — not read in full].

### 2.4 Memory management (critical)
Crates and sizes: `memory` 2,596 · `frame_allocator` 1,954 · `page_allocator` 1,255 (+218 test) · `pte_flags` 1,096 ·
`memory_structs` 789 · `slabmalloc` 1,205 / `_safe` 959 / `_unsafe` 1,097 · `multiple_heaps` 646 · `memory_aarch64`
511 · `memory_x86_64` 295 · `page_attribute_table` 165 · `stack` 138 · `tlb_shootdown` 128 · `heap` 102.

**The ownership model (state spill-free memory).** Three linear, non-`Clone` resource types [CODE
page_allocator/src/lib.rs:208, frame_allocator/src/lib.rs, memory/src/paging/mapper.rs:499]:
- `AllocatedPages<P: PageSize>` — a range of virtual pages; `Drop` returns them to `FREE_PAGE_LIST`.
- `AllocatedFrames<P>` / `UnmappedFrames` — a range of physical frames.
- `MappedPages { page_table_p4: Frame<Page4K>, pages: AllocatedPages, flags: PteFlagsArch }` — "represents ownership of
  those pages; if this object falls out of scope … the pages will be unmapped and then also de-allocated";
  `assert_not_impl_any!(MappedPages: DerefMut, Clone)`; `Drop` → `unmap()` (which returns frames) and then the
  `AllocatedPages` drop frees the pages. There are variants for 4 KiB/2 MiB/1 GiB (`Normal4K/Huge2M/Huge1G`; huge-page
  range conversions "TODO"), `split()`, `remap()`, `as_type::<T: FromBytes>()`, `as_slice()`, and borrowed views
  `BorrowedMappedPages`/`BorrowedSliceMappedPages<T, Mutability, B>` that hand out real `&T`/`&[T]` tied to the owner.
  There is no VMA tree: "clients directly own MappedPages objects, a form of distributed bookkeeping" [PAPER osdi20
  §7.3]. `allocate_pages_deferred()` allocates pages and frames together at map time — **eager mapping, no demand
  paging** (issue #1116 asks about lazy mapping; unanswered).
- **Known soundness hole**: the safe API yields `&T`/`&[u8]` into MMIO/DMA memory that devices may change at any time;
  filed as #1107 ("the safe API of MappedPages is unsound … it fails to take into considerations the situations when
  the backing memory is externally modifiable"), open since 2024-09-16 with no reply [CLAIM issue text; INFERRED from
  mapper.rs `as_slice`].
- **Known uniqueness hole**: nothing in the type system stops two `AllocatedFrames` covering the same frame range; a
  bookkeeping bug produced exactly that and lived "four years" in the frame allocator (stalling NIC work "for over one
  month") until the KISV'23 work found it; the 4-line fix is commit `68cc3aed` "Frame Allocator: avoid creating
  duplicate free regions during init (#1105)" (2024-09-03) [PAPER kisv2023ijaz §5.4; CODE git show 68cc3aed].

**Paging structure.** x86_64 four-level tables addressed through the **recursive P4** trick: `RECURSIVE_P4_INDEX = 510`,
kernel heap at P4 index 511−3, a second recursive slot `UPCOMING_PAGE_TABLE_RECURSIVE_P4_INDEX = 508` for building a
new table before switching [CODE kernel_config/src/memory.rs; page_allocator L81–123]. `PageTable { mapper: Mapper,
p4_table: AllocatedFrames }` — the root table is itself an owned frame; aarch64 uses the same generic `Mapper` over
`pte_flags::PteFlagsAarch64` (`memory_aarch64`). TLB flush per address + shootdown IPI. PTE flags are modelled as
`PteFlags` (portable) + `PteFlagsArch` bitflags (x86_64: NX, PAT/WC, device; aarch64: device memory).

**Physical/virtual allocators.** Both use a red-black tree of free chunks backed initially by a fixed
`StaticArrayRBTree` (32 entries) so that early boot can allocate before the heap exists, then an intrusive RB tree on
the heap ("only makes one attempt to merge deallocated pages … lazily merged only when running out of address space")
[CODE page_allocator header, `static_array_rb_tree.rs`]. No buddy allocator, no per-NUMA-node lists.

**Heaps.** `heap::GLOBAL_ALLOCATOR` starts as one fixed heap (`KERNEL_HEAP_INITIAL_SIZE` 64 MiB release / 256 MiB
debug, at a fixed `KERNEL_HEAP_START`); `multiple_heaps::switch_to_multiple_heaps()` then installs **one slab
`ZoneAllocator` per CPU** (`slabmalloc`), with 11 size classes 8 B … 4 KiB (+ an 8 KiB−metadata class), 8 KiB object
pages with a bitmap, per-page `MappedPages` metadata, and page-granular fallback to `allocate_pages` for large
requests [CODE multiple_heaps header]. Three variants exist because the OSDI paper measured the price of safety:
`slabmalloc_unsafe` (raw pointers), `slabmalloc` (partially safe), `slabmalloc_safe` (fully safe but fixed-size, cannot
grow). Result: the safe heap costs up to **+22.5%** (threadtest 20.27 s → 24.82 s; shbench 3.99 s → 4.89 s) [PAPER
osdi20 Table 2].

**How crate metadata consumes memory.** Every loaded crate keeps `LoadedCrate { sections: HashMap<Shndx,
Arc<LoadedSection>>, text/rodata/data_pages: Option<(Arc<Mutex<MappedPages>>, Range)>, global_sections,
tls_sections, cls_sections, data_sections, reexported_symbols: BTreeSet<Shndx|StrRef> }` and one `LoadedSection` **per
public symbol** with name `StrRef`, type, flags, offset/size, parent `Weak`, and two `RwLock<Vec<_>>` of
`StrongDependency`/`WeakDependent` (each holding a `RelocationEntry`) [CODE crate_metadata L200–272, mod_mgmt
`perform_relocations`]. Plus a `qp_trie` symbol-map entry per demangled symbol string. Private `.rodata` sections
without dependents are dropped from the map to save space. **No number for this overhead is published** (§3).

### 2.5 IPC & ABI (critical)
- **There is no syscall ABI and no stable calling-convention boundary.** "IPC" is *ITC* — Inter-Task Communication —
  i.e. direct calls into shared Rust objects [CODE sync_channel header]. Everything is a plain function call with the
  Rust ABI of the *same* compiler; cross-crate calls go through absolute relocations resolved by symbol name.
- **Channels**: `sync_channel` — bounded MPMC (`mpmc` queue, power-of-two capacity ≥ 2) + `WaitQueue`s for blocked
  senders and receivers, `ChannelStatus::{Connected, SenderDisconnected, ReceiverDisconnected}`, errors `WouldBlock`
  / `ChannelDisconnected`; "This is not a zero-copy channel" [CODE sync_channel L1–120]. `rendezvous` — unbuffered
  synchronous channel (507 lines). `WaitQueue<P: DeadlockPrevention>` (Spin default) with `wait_until`, `notify_one`,
  `notify_all`. `unified_channel` is an excluded experiment; `apps/test_channel` deadlocks and is skipped in CI.
- **Costs** (paper): a 1-byte round trip over the async channel is **1664 cycles**; a hand-written fastpath (shared
  atomic) is **687 cycles** vs seL4's 401-cycle oneway fastpath on the same Intel NUC, no Meltdown mitigations [PAPER
  osdi20 §7.3].
- **Live-evolved primitive**: the OSDI evaluation swapped the synchronous rendezvous channel to an async buffered one
  while messages were in flight, median downtime **385 µs** [PAPER osdi20 §7.1] — on the 2020 artifact branch; the
  maintainer stated in 2024 "I haven't tested live evolution functionality in quite a while … I hope it still works on
  the current main branch" [CLAIM issue #1099, 2024-06-28].
- **Kernel↔application boundary**: an application is a crate with `main(Vec<String>) -> isize`, found by symbol name
  `<crate>::main::<hash>` and cast with `unsafe { section.as_func::<MainFunc>() }()`; the argument is an owned
  `Vec<String>` built by the spawner — so even the "command line" is a typed, owned value with no serialization
  [CODE spawn L189–266]. `#[no_mangle]` symbols and C code have no place in the model (see 2.9).

### 2.6 Module & driver model (critical)
**Cell = crate = one `.o`.** [DOC book/src/design/design.md; PAPER osdi20 §3] A *cell* (paper term) is a Rust crate at
implementation time, a single relocatable object file after build, and at run time "a set of loaded memory regions with
per-section bounds and dependency metadata". There is no "base kernel" exemption apart from the `nano_core` image.

**Build pipeline** [CODE Makefile L225–262; `cfg/partial_linking_combine_sections.ld`; tools/]:
1. `cargo build` with the custom target; `codegen-units = 1` → one `.o` per crate; multi-member `.rlib`s are
   un-archived and `ld -r`-merged into one `.o`.
2. `tools/copy_latest_crate_objects` copies each `.o` to `build/isofiles/modules/` and renames it with the crate hash
   and a type prefix: `k#keyboard-36be916209949cef.o` (kernel), `a#ps.o` (application); `CrateType::{Kernel,
   Application, Userspace, Executable}` → namespaces `_kernel`, `_applications`, `_userspace`, `_executables`
   [CODE crate_metadata `CrateType`].
3. `merge_sections=yes` → **partial relink** of each object with a linker script that merges all per-function
   `.text.*`/`.rodata.*` sections into `.theseus_merged` ("shrinks their size and most importantly, accelerates their
   loading and linking at runtime") and strips `gcc_except_table*` symbols. The loader detects `.theseus_merged` and uses
   a fast path (`load_crate_with_merged_sections`) that creates one section entry per symbol [CODE mod_mgmt
   L1088–1182].
4. Everything is put on the GRUB/Limine/UEFI image as modules.

**Runtime linking (demand loading).** [CODE mod_mgmt] `CrateNamespace { name, dir, crate_tree: Mutex<Trie<StrRef,
CowArc<LoadedCrate>>>, symbol_map: Mutex<Trie<StrRef, WeakSectionRef>>, recursive_namespace, tls_initializer,
fuzzy_symbol_matching }`. `load_crate()` = `load_crate_sections` (parse ELF with `xmas_elf`, must be `ET_REL`;
allocate page groups for text/rodata/data; map writable for now) → `perform_relocations` (walk every non-empty
`SHT_RELA` section except `.rela.debug*`; for each entry the source is either in the same crate (internal) or looked up
by **demangled name**; missing → `get_symbol_or_load` → `load_crate_for_missing_symbol` loads every crate whose file
name starts with the symbol's crate prefix, recursively) → remap text RX, rodata R → `add_symbols` → insert into
`crate_tree`. Each relocation records `StrongDependency` on the target and `WeakDependent` on the source. `load_crates`
loads a set before relocating any (handles cycles). TLS sections feed a system-wide `TlsInitializer`; CLS sections use
the `__THESEUS_CLS_SIZE` relocation. The recursive namespace lets an *application* namespace link against the *kernel*
namespace below it; `create_application_namespace()` makes one per shell. `AppCrateRef::drop` unloads an application
crate when its last task exits. `clone_on_write()` copies a namespace with shared `CowArc` crates.
- **What metadata**: section type/flags/size/offset, the shndx, the demangled name with hash, two dependency lists with
  relocation entries, the object-file `FileRef`, debug-symbol file, and four `MappedPages` handles per crate.
- **Dependency tracking is derived from relocation entries, not `Cargo.toml`** — "much more precise" [DOC design.md].

**Live evolution — what was actually demonstrated.** Three case studies on the `osdi20ae` artifact (Intel NUC
6i7KYK), with Figure 2 stage times: (a) ITC channel layer replaced under running applications, median downtime
**385 µs**, total ≈ **19.5–21.3 ms**; (b) round-robin → priority scheduler + priority runqueue swapped while tasks ran
(≈ 21–22 ms; no pause needed); (c) Ethernet **driver** + network update client replaced together while downloads were in
flight, checksums verified (≈ **65.6 ms** total; "Load new cells" 63–65 ms) [PAPER osdi20 §7.1, Fig. 2]. The
mechanism in the tree (`crate_swap::swap_crates`): load replacements into a temp namespace using the live namespace as
backup → **copy matching `.data`/`.bss` byte-for-byte** (name match without hash) → for every old global section,
remap each dependent writable, **rewrite its relocation**, swap Weak/Strong edges → optional re-export of new symbols
under old names → run `StateTransferFunction`s found by name and cast unsafely → remove old symbols, cache old crates
(`UNLOADED_CRATE_CACHE`) for an instant swap-back → move object files. The paper also describes a build-server push
("committing to its repository, which triggers our build server") implemented as `ota_update_client` + `applications/upd`
(PAPER osdi20 §6.1; CODE ota_update_client header).
- **Limits, in the code's own words**: "# Warning: Correctness not guaranteed — This function currently makes no
  attempt to guarantee correct operation after a crate is swapped … the responsibility is currently left to the
  caller"; deep-copying a crate shared across namespaces is **unimplemented**; old crates are not freed while any task
  still runs their code; "FIXME SAFETY: None. swap_crates should probably be unsafe" (state-transfer fn cast); a
  "FIXME: currently we use a hack" for choosing the target namespace of dependency crates [CODE crate_swap L115–120,
  255–258, 511, 651]. A changed struct layout is silently memcpy'd (UB). No stack-frame rewriting: tasks keep executing
  old code until they return through a rewritten call site. **Not a hot-patch of running frames.**
- **Fault recovery**: `fault_crate_swap` (cfg `use_crate_replacement`) swaps a corrupted crate "to a different
  address" and adjusts the restartable task's function/argument pointers; `fault_log` keeps the boot-time list of
  exceptions/panics (`print_fault_log` app). Paper result: of **665 manifested faults** out of **800,000** injected in
  QEMU (0.083% manifested), **461 (69%) recovered** (50 by restarting the task, 411 by reloading a crate); **204
  (31%) failed**: 94 incomplete unwinding, 62 faults inside the unwinder, 30 hung tasks, 18 failed cell replacement
  [PAPER osdi20 §7.2, Table 1]. Against MINIX 3 on 13 hand-found IPC faults: Theseus recovered 11 (2 hangs), MINIX 3
  kernel-crashed 11 and lost a message in 2.

**Driver model.** There is none beyond "a driver is a crate". `captain::init` → `device_manager::init` hard-codes the
order: serial ports → PS/2 → PCI enumeration → per-device match on class/vendor/device IDs → driver `init()`
returning an object registered in a global list [CODE device_manager/src/lib.rs L33–140]. Drivers register interrupt
handlers directly. Because a driver is a cell, it can in principle be swapped (case (c) above), but that was the only
published driver swap and it is untested today.

### 2.7 Storage & file systems
- **Block storage**: `ata` (1,127 lines) — **IDE/PATA only, programmed I/O, "Support for DMA is not yet implemented"**
  [CODE ata header]; `storage_manager`: "We currently only support IDE controllers for ATA drives" [CODE
  storage_manager L55]. No AHCI, NVMe, virtio, SD/MMC or USB mass storage. `block_cache` (188) and `block_allocator`
  (133) provide a write-through cache layer.
- **VFS**: `fs_node` traits `File`/`Directory`/`FsNode` (192 lines) + `vfs_node` (91) + `root` (100); `memfs`
  (RamFile over `MappedPages`, "allocates memory at page-size granularity, so it's inefficient with memory when
  creating small files"), `heapfile` (Vec-backed), `task_fs` (a `/proc`-like window into tasks and their MMI, 479
  lines). The crate object files themselves live in this VFS.
- **On-disk FS**: **FAT** only, via the third-party `fatfs` 0.4 (git-pinned) depended on by `device_manager`
  [CODE Cargo.toml/Cargo.lock]. No ext4/btrfs/ZFS-like FS, no journaling FS of its own.
- The OSDI paper concedes FS state spill: "Theseus's current tradeoff is to support legacy FS standards at the cost of
  accepting state spill in the FS cells" [PAPER osdi20 §8].

### 2.8 Networking
- **Stack**: `smoltcp 0.10` (no_std TCP/IP) wrapped by `kernel/net` (387 lines: `register_device`,
  `NetworkInterface`, `SocketSet`, ephemeral ports, default interface); `http_client` (333) on top; `ping`
  application.
- **NIC drivers**: `e1000` (807; the default in QEMU), `ixgbe` for Intel 82599 10GbE (2,074 lines; RSS, 5-tuple
  filters, MSI interrupts, and **language-level NIC virtualisation**: a `VirtualNIC` hands an application its own Rx/Tx
  queues "without kernel mediation" via hardware filters — `virtual_nic`, `nic_queues`, `nic_buffers`,
  `nic_initialization`), `mlx5` + `mlx_ethernet` for Mellanox ConnectX-5 100GbE (4,545 lines; command queue, one
  send/queue receive queue — partial). `intel_ethernet` shares descriptor definitions. `iommu` = Intel VT-d (351 lines).
- **Soundness question** on the ixgbe driver is open (#1106, 2024-09-16, no reply). Issues #960 (infinite-loop bug in
  ixgbe), #1091 (mlx3) open.
- The verified `ixgbe_hybrid` driver of the 2024 preprint is **not** in this tree (no Prusti specs anywhere in the repo).

### 2.9 Userland
- **No user mode.** `syscall`, `spawn_userspace`, `userspace` crates were removed in May 2019 ("Removed lots of unsafe.
  Removed old cruft, and some syscall/userspace stuff", commit `23644a9f`) and survive only under `old_crates/`.
- **Applications are crates** in `applications/`: `shell` (1,466 lines; built-ins seen in code: `jobs`, `fg`, `bg`,
  `clear`; everything else is spawned as another crate) and external ones `cat`, `cd`, `ls`, `pwd`, `ps`, `less`,
  `mkdir`, `rm`, `kill`, `date`, `ping`, `lspci`,
  `loadc` (load a crate), `ns` (new namespace), `swap` (crate swap), `upd` (OTA update), `wasm` (run a `.wasm`),
  `pmu_sample_*`, `rq`, `deps`, `hull`, plus test/benchmark apps. Apps are spawned with a fresh application namespace
  per shell (`Ctrl+Alt+T`).
- **std-equivalent**: Rust `core` + `alloc` are used directly; `ports/theseus_std` (7,485 lines) ports `fs`, `os_str`,
  `path` from `std`; `libs/core2`, `libs/stdio`, `getopts`, `noline` (line editor), `percent_encoding` fill other gaps.
  `libtheseus/` is only a "Sample test of a dynamically-linked library atop Theseus kernel crates" (88 lines) — not a
  real libc. `tlibc` (2,360 lines) is a libc for **C programs**, "experimental … a proof-of-concept library that's
  missing most standard libc functionality" [DOC book/src/c/tlibc.md]; it is built as an `rlib` + partial link because
  "There is no clear point of separation between the lowest level of user code and the highest level of kernel code".
  `test_libc` is skipped in CI.
- **WebAssembly**: `wasi_interpreter` (1,752 lines) + a forked `wasmtime` port (`ports/wasmtime`) behind the `wasmtime`
  feature; this is the only sandboxing mechanism in the system [INFERRED: a wasm interpreter is the one place untrusted
  code can be confined].
- **aarch64 / RISC-V / real hardware**: aarch64 boots via UEFI (virt/QEMU, "arm_boards"), has GIC + generic timer + a
  serial console and statically linked apps, but "No framebuffer … windowing/input … NIC … storage … multicore …
  unwinding on aarch64"; issue #1049 "Does not get as far as shell prompt on AArch64" is open since 2023-09 with a
  reproduction on Apple M2/Asahi in 2024. **RISC-V: zero mentions** in `kernel/`, `cfg/`, the Makefile and the book
  (grep) — not supported. The `arm-cortex-m4-port` branch (2021) is an embedded Cortex-M experiment. **Real
  hardware**: README — "tested … on Intel NUC devices, various Thinkpad laptops, and Supermicro servers … only … via
  USB or PXE using a traditional BIOS bootloader"; papers used an Intel NUC 6i7KYK (i7-6770K class), a 36-core
  Supermicro 119u-7, and Xeon Gold 6252N machines. No driver exists for anything but the devices listed above, so
  "runs on real machines" means "boots and draws a terminal" [INFERRED].

### 2.10 Graphics/UI stack (critical)
The book's own verdict: "the display subsystem in Theseus is in need of complete redesign. It is inefficient and
poorly implemented, as it was simply a means to the end of being able to interact with the system, and unfortunately has
not been a focus of any significant effort" [DOC book/src/subsystems/display/display.md].

- **Display**: the boot-time linear framebuffer (VBE/UEFI GOP), mapped **write-combining via PAT** when available, else
  uncachable; `Framebuffer<P: Pixel>` = `BorrowedSliceMappedPages<P>`; `AlphaPixel` ARGB [CODE framebuffer/src/lib.rs].
  No GPU driver, no modesetting API beyond what the bootloader/grub.cfg sets, no page flip, no vsync, no double
  buffering of the screen. QEMU default uses the multiboot video mode; `ramfb` for aarch64 QEMU.
- **Window manager** (`window_manager`, 800 lines): one global `Mutex<WindowManager>` holding `hide_list`,
  `show_list`, `active` (`Weak<Mutex<WindowInner>>`), three full-screen buffers — `bottom_fb` (wallpaper), `top_fb`
  (cursor + floating move border), `final_fb` (the screen) — and `refresh_*` functions that take **bounding-box dirty
  regions**. Windows are rectangles with a title bar/border drawn by the `window` crate (511 lines; "It handles the
  commonly used interactions like moving the window or close the window"); `Super+Arrow` tiles to half-screen,
  `Ctrl+Alt+T` opens a shell. No stacking policy beyond "active on top", no workspaces, no resize handles.
- **Event loop**: a single task `window_manager_loop` polling two MPMC `Queue<Event>` (capacity 100):
  `key.pop().or_else(|| mouse.pop()).or_else(|| { scheduler::schedule(); None })` — yield-spin, never blocks
  [CODE L648–712]. Coalesces mouse moves; keyboard → active window, mouse → window under cursor, with an acknowledged
  bug ("the logic below here is actually incorrect -- it could send mouse events to an invisible window below others",
  L368). Each window has its own event queue.
- **Compositor**: `compositor::Compositor` trait (199 lines) with `FramebufferUpdates { src, coordinate }` and
  `CompositableRegion`; `framebuffer_compositor` (272) is the only implementation — pure-software alpha blend in
  software that **caches row-blocks by hash of their pixels** (`CACHE_BLOCK_HEIGHT`) to skip unchanged blocks. No
  damage tracking across frames, no GPU, no clipping to visible regions beyond bounding boxes.
- **Shapes/geometry**: `shapes` (122 lines) — `Coord`, `Rectangle`, `Line`, `Ellipse`, `Triangle` value types;
  `framebuffer_drawer` (192) — pixel/line/rectangle/bitmap blit; `color` (86). No paths, curves, anti-aliasing,
  transforms.
- **Text**: `font` (1,036 lines) = `FONT_BASIC: [[u8; 16]; 256]`, `CHARACTER_WIDTH = 9`, `CHARACTER_HEIGHT = 16` — a
  hard-coded **VGA-style bitmap font**, 256 glyphs; `framebuffer_printer` (235) blits it. `text_terminal` (3,155 lines)
  is a VT100/xterm/ANSI terminal emulator over UTF-8 `String`s (so it parses Unicode input) but can only *render* the
  256-glyph font; `libterm` (807) puts a terminal in a window. `displayable` + `text_display` are the tiny "widget"
  abstraction ("Currently, we have implemented …" a text box only). Issue #864 "add support for unicode" open.
- **Apps with windows**: the terminal is effectively the only GUI application in-tree; `window`'s doc points to
  `applications/new_window` as a demo, which does not exist at HEAD.
- **Unfinished redesign**: issue #956 "Finish porthole, our new graphics api (and window manager)" (2023-05-09, open);
  no `porthole` crate exists at HEAD.
- **Documented performance**: none. No frame-rate, latency or memory figure for the GUI exists in the papers, README or
  book (the OSDI fault workload mentions "graphical rendering" only as a load generator).

### 2.11 Reliability & evolution (critical)
- **Three layers of recovery** [PAPER osdi20 §6.2; CODE]: (1) *unwind the task* for panics and CPU exceptions
  (`exceptions_full` → `unwind`), (2) *restart the task* if it was spawned restartable (`RestartInfo`), (3) *swap the
  crate* if its text/data were corrupted (`fault_crate_swap`). `fault_log` records everything since boot.
- **Measured**: 69% of manifested injected faults recovered; the dominant failure (94/204) is "the lack of asynchronous
  unwinding in Rust/LLVM" — unwind tables only cover panic call sites, so a fault at an arbitrary instruction may clean
  up imprecisely [PAPER osdi20 §7.2]. 62/204 failures were faults inside the unwinder itself.
- **What is weak in the current tree**: `kill()` skips unwinding and has an open `todo!()` path [CODE task
  L196–253]; aarch64 has no unwinding at all; `exceptions_full` is x86_64-only; the idle/WM loops busy-poll so a
  livelock is invisible to the scheduler; `test_channel` deadlocks and is ignored in CI; MMIO/DMA memory is exposed
  through safe references (#1107); frame uniqueness is unproven (fixed once by `68cc3aed`). There is **no watchdog, no
  heap/stack exhaustion handling beyond `alloc_error_handler`, no memory protection between tasks**, and a single
  infinite-loop in a higher-priority task starves the system.
- **Evolution**: crate swap works by rewriting relocations of *dependents*; a task already inside an old function keeps
  running old code; state transfer is a raw copy of `.data/.bss` plus an optional named hook; correctness after the
  swap is explicitly not guaranteed [CODE crate_swap]. The 2024 maintainer statement that it is untested (#1099)
  stands.
- **Verification work** (not in tree): KISV'23 + arXiv:2501.00248 add Prusti-verified constructors for
  pages/frames/PCI devices ("representation creators"), typestates for `Pages`/`Frames` and for NIC queues, and an
  "intralingual HAL" for 82599 registers; proof-to-implementation ratio **1:76** (KISV: 17 spec SLOC / 1298 impl) and
  **1:117** for memory, **1:8.3** for the ixgbe driver (preprint); total Prusti verification ≈ **135 s** (KISV) to
  **922 s** (preprint) on a desktop CPU [PAPER both].

### 2.12 Tooling & developer experience
- **Build**: `make run` (GRUB ISO + QEMU), `make full`, `make ARCH=aarch64 run` (UEFI), `make bootloader=limine`,
  `make host=yes` (KVM), `make usb drive=sdc`, PXE, `make orun`/`run` headless or graphical, `nographic`. Hosts: Linux
  (Debian/Arch/Fedora), WSL2, macOS (Homebrew script), FreeBSD (last commit), Docker (`docker/`, KVM not available in
  the container). Requires `nasm`, `grub-mkrescue`, `xorriso`, `mtools`, `qemu`; aarch64 needs a cross-gcc.
- **Custom tools** (`tools/`): `copy_latest_crate_objects`, `grub_cfg_generation`, `limine_compress_modules`,
  `uefi_builder`, `serialize_nano_core`, `elf_cls`, `diff_crates`, `demangle_readelf_file`, `sample_parser`,
  `receive_udp_messages`, `theseus_cargo`, `get_tty`. `compiler_plugins/application_main_fn.rs` lint is "currently
  disabled" [CODE spawn L247].
- **Debug**: patched-GDB recipe in README; `make gdb`; QEMU `isa-debug-exit` for tests; logs on serial + optional VGA
  mirror; `logger` crate with categories.
- **Config knobs**: `THESEUS_CONFIG=<cfg>` → `--cfg` (e.g. `epoch_scheduler`, `simd_personality`, `loadable`,
  `use_crate_replacement`), Cargo features in `theseus_features` (`theseus_apps`, `theseus_tests`,
  `theseus_benchmarks`, `wasmtime`, `everything`). No runtime configuration system, no package manager, no update
  mechanism other than `ota_update_client`.
- **Docs**: rustdoc + mdBook (43 files, 2.6k lines), with **stubs**: `design/intralingual.md` is "TODO: finish this"
  and `subsystems/display/display.md` is a two-line warning. `contribute/` follows Rust's style rules; CI enforces
  clippy and spelling only (no `rustfmt --check` in CI although `rustfmt.toml` exists).
- **Known bit-rot**: pinned `nightly-2023-10-27`; #1112 "Build tlibc fail" (2024-11), #1110 "Boot failed when build
  from docker" (2024-10) — both unanswered. Building today on a current host is unverified by me (not attempted).

---

## 3. Performance evidence

All numbers below are the authors' own; **none has an independent reproduction that I could find**. Hardware differs
between experiments — do not compare across rows from different setups.

| # | Metric | Value | Source | Hardware / method | Independent repro? |
|---|---|---|---|---|---|
| 1 | ITC channel crate swap, median downtime | **385 µs** | OSDI'20 §7.1 | Intel NUC 6i7KYK, 4c/8t 2.6 GHz, 32 GB; swap issued while messages in flight | none found |
| 2 | Total live-evolution time, 3 case studies | ≈ 19.5–21.3 ms (ITC), ≈ 21–22 ms (scheduler), ≈ 65.6 ms (NIC + update client); "Load new cells" 63–65 ms of the NIC case | OSDI'20 Fig. 2 | same NUC; values read from figure axis labels by me | none found |
| 3 | Fault recovery rate | 461/665 = **69%** recovered; 800,000 injected, 0.083% manifested | OSDI'20 §7.2 Table 1 | QEMU fault injector (bit flips, quadword overwrites, skipped instructions) targeting a task's stack/heap/crate memory | none found (AE branch has scripts) |
| 4 | vs MINIX 3 IPC faults | Theseus 11/13 recovered (2 hangs); MINIX 3: 11 kernel crashes, 2 lost messages | OSDI'20 §7.2 | 13 hand-inspected deterministic faults | none found |
| 5 | null "syscall" (call `curr_task()`) | Linux 0.28 ± 0.01 µs; Theseus **0.02 ± 0.00**; Theseus static 0.02 | OSDI'20 Table 3 | NUC; LMBench ported to Rust; mean of 100,000; timer period 42 ns | none found |
| 6 | context switch (2 threads yielding) | Linux 0.61 ± 0.06; Theseus **0.35 ± 0.00**; static 0.34 | OSDI'20 Table 3 | same | none found |
| 7 | create process / spawn "Hello, World!" (fork+exec vs app-crate load+spawn) | Linux 567.78 ± 40.4; Theseus **242.11 ± 0.88**; static 244.35 | OSDI'20 Table 3 | same; [INFERRED] the Theseus figure is dominated by loading+linking the app crate, since the static build is equally slow | none found |
| 8 | map+write+unmap 4 KiB | Linux 2.04 ± 0.15; Theseus **1.02 ± 0.00**; static 0.99 | OSDI'20 Table 3 | same | none found |
| 9 | IPC 1-byte RTT | Linux pipe 3.65 ± 0.35; Theseus async channel **1.06 ± 0.00**; static 1.03 | OSDI'20 Table 3 | same | none found |
| 10 | ITC fastpath / async channel RTT | **687 cycles** / **1664 cycles** (seL4 oneway fastpath 401 cycles, Singularity channel 1415 cycles cited) | OSDI'20 §7.3 | NUC, no Meltdown mitigations | none found |
| 11 | Runtime linking overhead vs static kernel | "generally negligible" (≤ 0.02 µs per operation in Table 3) | OSDI'20 §7.3 | NUC | none found |
| 12 | Heap: safe vs unsafe slab bookkeeping | up to **+22.5%** (threadtest 20.27→24.82 s; shbench 3.99→4.89 s; partially-safe 20.52 / 4.54) | OSDI'20 Table 2 | NUC; threadtest = 100 M 8-byte allocs, shbench = 20 M 1–1000 B | none found |
| 13 | Map/remap/unmap 4 KiB, MappedPages vs red-black VMA tree | MappedPages "slightly better"; both roughly flat as total mappings grow 10²→10⁵. Axis ranges read from the figure: Map 0–2.5 µs (ns axis 0–2500), Remap 0–5 µs, Unmap 0–70 µs | OSDI'20 Fig. 3 | NUC; [INFERRED] only plot ranges are available to me, no tabulated values | none found |
| 14 | Runqueue search cost without state spill | grows with runqueue count (4→72); negligible for spawn+exit of an empty task | OSDI'20 Fig. 4 | 36-core/72-thread Supermicro 119u-7 | none found |
| 15 | Map+write+unmap 4 KiB, original vs Prusti-verified memory subsystem | 1.99 µs both (σ < 42 ns) | KISV'23 §6.1 | Intel Xeon Gold 6252N 2.30 GHz, HT off; 100,000 iterations | none found |
| 16 | ixgbe max bidirectional throughput | ixgbe_hybrid **19 Gbps** vs DPDK 20 Gbps (−5%); ixgbe_hybrid(restricted) 20 Gbps | arXiv:2501.00248 §6.1 Fig. 3 | Xeon Gold 6252N; RFC 2544, two 10 Gbps links, two 82599 per machine, MoonGen tester in a VM with PCI passthrough, DUT on Theseus or Ubuntu 18.04 (DPDK 23.11.2, TinyNF, safe_rust) | none found (preprint) |
| 17 | Proof effort | spec:impl = **1:76** (KISV; 17:1298 SLOC), **1:117** memory and **1:8.3** ixgbe (preprint); verify time 135.5 s (KISV) / 922 s total (preprint) | KISV'23 Table 1; preprint Table 2 | Prusti 2023-08-22, Ubuntu 20.04, Core i7-1260P | none found |

Implementation size at publication: "~38000 lines of from-scratch Rust code, 900 lines of bootstrap assembly code, 246
crates of which 176 are first-party, and 72 unsafe code blocks … across 21 crates", "roughly four person-years"
[PAPER osdi20 §1] — versus 110,862 `.rs` lines / ~228 first-party crates measured today (§1).

**Claimed but nobody measured (in the papers or docs I read):**
- Any GUI number: frame rate, window-move latency, terminal rendering speed, compositor cost, framebuffer memory.
- Memory cost of crate metadata (one `LoadedSection` + trie entries per public symbol) and total RSS of a booted
  system; boot time itself.
- Cost of `TLS_INITIALIZER::invalidate()` and TLS re-instantiation when a crate with TLS data is loaded.
- Symbol-map lookup cost as the namespace grows (trie of demangled strings, string allocation per lookup via `demangle()`).
- SMP scalability beyond the 72-runqueue microbenchmark; lock contention on `TASKLIST`, `WINDOW_MANAGER`,
  `FRAME_COMPOSITOR` (each a single global lock).
- Real-application throughput on `smoltcp` (only driver-level RFC 2544), disk I/O bandwidth (ATA PIO only).
- Crate swap on the 2024 tree (last measurement 2020).
- Fault recovery on real hardware (all fault-injection numbers are from QEMU).
- Energy/idle power (idle tasks spin).
- Cost of the *yield-polling* WM loop and idle tasks on a busy desktop.

---

## 4. Published evaluations

| # | Exact title | Venue, year | Authors (affiliation) | Main findings — positive | Main findings — negative / cost | Link |
|---|---|---|---|---|---|---|
| 1 | Theseus: an Experiment in Operating System Structure and State Management | **OSDI 2020** (14th USENIX Symposium on OSDI), pp. 1–19, ISBN 978-1-939133-19-9 | Kevin Boos (Rice), Namitha Liyanage (Yale), Ramla Ijaz (Rice), Lin Zhong (Yale) | Runtime-persistent cell bounds + intralingual design give live evolution of IPC, scheduler and NIC driver with sub-millisecond downtime (385 µs) and 69% recovery from injected hardware faults; base performance ≥ Linux on 5 LMBench ports (Table 3) | Safe heap bookkeeping +22.5%; 31% of manifested faults not recovered, mainly because LLVM has no asynchronous unwind tables; 72 unsafe blocks needed; "it is difficult to use Rust lifetimes to sufficiently express the relationship between a task and arbitrary memory regions"; Rust's cyclic dependencies "halt further decomposition" into cells; no correctness guarantee after a swap; FS keeps state spill; performance "not a primary goal" | usenix.org/conference/osdi20/presentation/boos ; files at files.usenix.org/s3fs-public/cdn/osdi20-boos.pdf ; artifact branch `osdi20ae` |
| 2 | Leveraging Rust for Lightweight OS Correctness | **KISV '23** (1st Workshop on Kernel Isolation, Safety and Verification), 23 Oct 2023, Koblenz; ACM ISBN 979-8-4007-0411-6/23/10; DOI 10.1145/3625275.3625398 | Ramla Ijaz (Yale), Kevin Boos ("Theseus Systems"), Lin Zhong (Yale) | Hybrid proof (type system + Prusti + informal) verifies page/frame allocators with 1:76 spec:impl ratio, ~135 s verification, zero run-time cost | Intralingual design "cannot guarantee there is no unexpected overlap between the actual values of two separate instances of the same linear type" → real four-year-old frame-allocator bug; type-based assumptions can be silently broken ("a heedless developer implementing Clone for Pages"); cannot reason about raw primitive values at the hardware boundary; Prusti limitations (no comparison ops on user types, panics on generics) forced code duplication | yecl.org/publications/kisv2023ijaz.pdf ; dl.acm.org/doi/10.1145/3625275.3625398 |
| 3 | Combining Type Checking and Formal Verification for Lightweight OS Correctness | arXiv:2501.00248 [cs.OS], v1 31 Dec 2024 (**preprint**; no journal reference on arXiv as of 2026-11-30) | same authors | Extends #2 to a verified ixgbe 82599 driver: 19 vs 20 Gbps DPDK; intralingual HAL exposes previously unreported bugs in ixy, Redox and RedLeaf ixgbe drivers; ratio 1:8.3 for the driver | Smaller verified coverage than end-to-end work → weaker guarantees and "a larger TCB"; trusted specs needed for `core`/`alloc` functions; results not reproduced | arxiv.org/abs/2501.00248 |
| 4 | Theseus: Rethinking Operating Systems Structure and State Management | PhD dissertation, Rice University, 2020 (defended June 2020 per author's page) | Kevin Boos (advisor Lin Zhong) | **Not read** — repository URL redirects; content presumably a superset of #1 | — | scholarship.rice.edu/handle/1911/109201 (not retrievable in this session) |
| 5 | Exploring Intralingual Design in Operating Systems | Master's thesis, Rice University (year not verified) | Ramla Ijaz | **Not read** | — | scholarship.rice.edu/handle/1911/109609 |
| 6 | A Characterization of State Spill in Modern Operating Systems | **EuroSys 2017**, DOI 10.1145/3064176.3064205 | Kevin Boos, Emilio Del Vecchio, Lin Zhong (Rice) | Introduces *state spill* (states one component holds for another) as the root obstacle to process migration, fault isolation, live update; "modularity is necessary but insufficient" | Motivational study, no Theseus implementation numbers | yecl.org/publications/boos2017eurosys.pdf |
| 7 | Theseus: a State Spill-free Operating System | **PLOS 2017** (SOSP 2017 workshop) | Kevin Boos, Lin Zhong (Rice) | Early design: eliminate state spill with Rust ownership; "runtime composable OS" | Position paper; superseded by #1 (book says so) | theseus-os.com/kevinaboos/docs/theseus_plos2017.pdf |
| 8 | Correct and Performant Device Drivers via Intralingual Design | **OSDI 2022 poster** | Theseus group | In-progress formal verification + intralingual design for drivers | Poster only | usenix.org/conference/osdi22/poster-session |

Talks (slide decks listed in `book/src/misc/papers_presentations.md`): OSDI'20 talk; "Theseus: a Rust-native OS for Safety
and Reliability" (Sept 2023, GOSIM); "How Theseus uses Rust, plus Rust challenges" (early 2022); "How Safe-language OSes
work"; PhD defense (2020). I did **not** read the slide decks, so the "Rust challenges" deck's contents are unverified
here; the negative Rust findings above come from the papers themselves.

**On the assignment's mention of a EuroSys'22 paper**: I found no Theseus paper at EuroSys 2022. The closest well-known
"costs of Rust for kernels" study is a different project (not verified here) — flagged in §7.

**How the published work relates to the tree.** #1 corresponds to the `osdi20ae` branch (2020-09-04); `theseus_main`
carries the same architecture four years later with: `cells` renamed `crates` in code (the book: "In our academic
papers, `LoadedCrates` are called `LoadedCells`"), a `dyn Scheduler` trait with three policies, `AppCrateRef`
per-task unloading, the `dreadnought` executor, aarch64 support, and the frame-uniqueness fix from #2. The Prusti-verified
memory and NIC code of #2/#3 is **not merged** (0 mentions of Prusti in the repository).

---

## 5. Reusability inventory (critical)

All paths under `/var/tmp/os-research/repos/theseus/`; sizes are raw `.rs` line counts (`find <dir> -name '*.rs' | xargs
wc -l`). Licence for everything in-tree: **MIT** (submodules: not checked). "Coupling" lists what the code assumes.
Portability and effort are my estimates [INFERRED].

| Component | Path | ~LOC | Licence | External deps | Coupling to this OS | Portability | Effort |
|---|---|---|---|---|---|---|---|
| `MappedPages`/`AllocatedPages`/`AllocatedFrames` ownership types, mapper, page-table code | `kernel/memory`, `page_allocator`, `frame_allocator`, `memory_structs`, `pte_flags`, `page_table_entry` | 2,596 + 1,255 + 1,954 + 789 + 1,096 + ~130 | MIT | `xmas_elf`? no; `intrusive_collections`, `static_assertions`, `bitflags`, `zerocopy` (FromBytes), arch crates | `kernel_config` constants (recursive P4 index, heap start), `boot_info`, `irq_safety`/`sync_irq` locks, `no_drop`, `cls_allocator`; x86_64 + aarch64 only | **medium-high** for the type design; the code needs a second kernel's lock/boot-info types | **M** (types) / **L** (whole paging stack) |
| Unwinder (`.eh_frame` walker, LSDA parser), panic entry, catch_unwind, backtrace | `kernel/unwind` (1,342), `panic_entry` (134), `panic_wrapper` (117), `catch_unwind` (117), `debug_info` (971), `stack_trace` (89) | ~2,770 | MIT | `gimli`, `fallible_iterator`, `rustc_demangle` | Needs a `CrateNamespace` to find frames' sections (mod_mgmt), `interrupts` for exception-frame adjust, x86_64 register layout | **medium** (gimli-based logic is generic; namespace lookup must be replaced) | **M–L** |
| Task refs with type-state (`JoinableTaskRef`, `ExitableTaskRef`), `Task`, spawn builder, restartable tasks | `kernel/task` (1,158+300), `task_struct` (659), `spawn` (1,018) | ~3,135 | MIT | `spin`, `crossbeam_utils`, `static_assertions`, `debugit`, `no_drop` | `mod_mgmt` (namespaces, TLS image), `memory::Stack`, `cls`, `preemption`, `context_switch` asm, `waker_generic` | **medium** (the *pattern* is highly portable; the code is entangled) | **L** |
| Schedulers (RR, priority, epoch) + `Scheduler` trait | `scheduler_round_robin` (~80), `scheduler_priority` (~190), `scheduler_epoch` (223), `task/src/scheduler.rs` (300) | ~800 | MIT | `spin` | `TaskRef`, `PreemptionSafeMutex`, per-CPU `cls` | medium | **M** |
| Context switch (regular/SSE/AVX) + stack trampoline | `context_switch*`, `stack` (138) | ~600 | MIT | none | x86_64 asm, `Context` struct, `spawn` protocol (task id in first register) | low (x86_64 only; aarch64 variant exists) | **M** |
| CPU-local storage macro + TLS image builder | `cls` (702), `thread_local_macro` (615), `local_storage_initializer` (548), `early_tls` (45), `cls_allocator` (77) | ~1,990 | MIT | `proc-macro` crates (`cls_macros`) | Works in two modes (statically linked or runtime-loaded); the loader must honour `__THESEUS_CLS_SIZE`; x86_64 FS/GS base | **medium-high** for `cls` in static mode; low for the dynamic part | **M** |
| Synchronisation: channels, wait queue, locks, MPMC queue, dependency-following queue | `sync_channel` (523), `rendezvous` (507), `wait_queue` (93), `waker`/`waker_generic` (~190), `libs/sync` (661), `libs/sync_irq` (32), `libs/mpmc_queue` (264), `libs/dfqueue` (789, submodule) | ~3,060 | MIT | `mpmc`, `crossbeam_utils`, `core2` | `wait_queue`/channels call `task::block/schedule` | **high** for `dfqueue`, `mpmc_queue`, `sync` (generic); medium for channels (need a block/unblock hook) | **S–M** |
| Runtime linker / crate metadata / namespaces | `mod_mgmt` (4,495 incl. `parse_nano_core`), `crate_metadata` (1,430), `crate_metadata_serde` (167), `crate_name_utils` (~90) | ~6,180 | MIT | `xmas_elf`, `goblin` (reloc), `rustc_demangle`, `qp_trie`, `hashbrown`, `bincode`, `lz4_flex`, `cpio_reader` | Everything: VFS (`fs_node`/`memfs`), page tables, `CowArc`, per-arch relocation writers, rustc symbol hashes | **low** | **XL** |
| Crate swap + fault-triggered swap | `crate_swap` (1,103), `fault_crate_swap` (509), `apps/swap` (229), `apps/upd` (351) | ~2,190 | MIT | `by_address`, `lazy_static` | `mod_mgmt`, VFS file moves | low | **XL** |
| Memory-safe slab allocators (3 variants) + per-core heaps | `slabmalloc` (1,205), `slabmalloc_safe` (959), `slabmalloc_unsafe` (1,097), `multiple_heaps` (646), `heap` (102) | ~4,000 | MIT | none significant | `MappedPages` for backing pages, `apic` id as heap key | **medium-high** | **M** |
| Terminal emulator (VT100/xterm/ANSI) | `text_terminal` (3,155 incl. ansi modules), `libterm` (807) | ~3,960 | MIT | `unicode-segmentation`, `unicode-width`, `noline` | Display via a callback/trait into `libterm`/window manager | **medium-high** for `text_terminal`; medium for `libterm` | **M** |
| Bitmap font + text blitter + 2-D drawing primitives | `font` (1,036), `framebuffer_printer` (235), `framebuffer_drawer` (192), `shapes` (122), `color` (86) | ~1,670 | MIT | none | Generic over `Framebuffer<P>`; `font` data is pure | **high** | **S** |
| Software compositor with row-block cache | `compositor` (199), `framebuffer_compositor` (272) | ~470 | MIT | none | `Framebuffer`, `shapes` | **high** | **S–M** |
| Framebuffer type | `framebuffer` (360) | 360 | MIT | `volatile` (Theseus fork) | `MappedPages`, PAT, `early_printer` | medium | **S** |
| Window manager + window types | `window_manager` (800), `window` (511), `window_inner` (184), `event_types` (98), `displayable` (183) | ~1,780 | MIT | `mpmc`, `keycodes_ascii`, `mouse_data` | Global `Mutex<WindowManager>`, spawn task, `mod_mgmt` (spawns shells) | low-medium | **L** |
| PS/2 controller, keyboard, mouse, keymap | `ps2` (1,153), `keyboard` (215), `mouse` (116), `libs/keycodes_ascii` (423), `libs/mouse_data` (~80) | ~1,990 | MIT | `pc-keyboard`-like own parser, `bitfield` | Interrupt registration, MPMC event queues, `io` port wrappers | **medium-high** | **M** |
| PCI enumeration + config space | `pci` (1,105) | 1,105 | MIT | `bilge`/bitfields | `memory::MappedPages` for MMIO, `io` | medium | **M** |
| ACPI (MADT, DMAR, HPET, tables) | `acpi` + sub-crates (1,998), `apic` (939), `iommu` (351) | ~4,290 | MIT | `acpi` crate, `raw-cpuid` | Page-table mapping for DMAR, interrupts, x86_64 | medium (x86_64) | **L** |
| Interrupt/exception infrastructure | `interrupts` (1,087), `interrupt_controller` (~450), `exceptions_early` (257), `exceptions_full` (441), `gdt` (311), `tss`, `gic` (~900), `generic_timer_aarch64` | ~4,500 | MIT | `x86_64`, `locked_idt` | Ties into the unwinder (exception → unwind) and CLS | medium | **L** |
| ATA/IDE driver + storage traits + block cache | `ata` (1,127), `storage_device` (108), `storage_manager` (69), `block_cache` (188), `block_allocator` (133) | ~1,625 | MIT | `bitflags` | `pci`, `interrupts`, `spin` | medium-high (PIO only) | **M** |
| VFS traits + memfs + taskfs | `fs_node` (192), `vfs_node` (91), `root` (100), `memfs` (161), `heapfile` (107), `task_fs` (479), `path` (628+339) | ~2,100 | MIT | none | `MappedPages` (memfs), `task` (task_fs) | medium-high | **M** |
| smoltcp glue + NIC drivers | `net` (387), `e1000` (807), `ixgbe` (2,074), `mlx5` (681), `mlx_ethernet` (3,864), `intel_ethernet` (418), `nic_*` + `virtual_nic` (~500), `http_client` (333) | ~9,060 | MIT | `smoltcp 0.10`, `nic_buffers` | `pci`, `interrupts`, `MappedPages` DMA, `nic_queues` | low-medium (register-level code is portable; DMA/buffer plumbing is Theseus-specific) | **L** per driver |
| std port, libc | `ports/theseus_std` (7,485), `tlibc` (2,360) | ~9,850 | MIT (theseus_std ports Rust std — Apache/MIT) | forked `libc` | VFS traits, `app_io`, partial-link build steps | medium | **L** |
| WASI interpreter | `wasi_interpreter` (1,752) + `ports/wasmtime` submodule | 1,752+ | MIT/Apache (wasmtime) | forked `wasmtime` | `fs_node`, `task`, custom target | low | **XL** |
| Logger, app_io, state_store, environment, sleep/time | `logger` (411), `app_io` (225), `state_store` (225), `environment` (92), `sleep` (178), `time` (353) | ~1,485 | MIT | `log` | small couplings (CLS, task) | **high** for `logger`/`time` | **S–M** |
| Async executor `dreadnought` | `dreadnought` (195) | 195 | MIT | `futures` | task block/unblock | low value (thread-per-future) | **S** |
| Build tools (crate-object copier, GRUB cfg generator, section-merging linker script) | `tools/copy_latest_crate_objects`, `tools/grub_cfg_generation`, `cfg/partial_linking_combine_sections.ld` | ~600 | MIT | cargo | rustc output layout | medium for anyone doing runtime loading | **M** |

**Ideas worth copying even if the code is not reused**
1. **Resource = owning linear type with `Drop`**: `MappedPages`/`AllocatedPages`/`AllocatedFrames`, `assert_not_impl_any!(T: Clone)`,
   `split()` that returns two owners, deferred-then-mapped conversion. This is the single most transferable idea and it
   fits a Rust compositor's buffer/swapchain/plane objects directly.
2. **Type-state task handles**: a non-`Clone` `JoinableTaskRef` whose `Drop` orphans+auto-reaps; an `!Send + !Sync`
   `ExitableTaskRef` minted once; `finish(self) = drop(self)`. Eliminates zombie/reap bookkeeping in the scheduler.
3. **One `<F, A, R>` generic triple from spawn to cleanup**, so the failure handler can re-spawn a task with the right
   types (restartable tasks).
4. **Per-symbol bidirectional dependency edges recorded from relocation entries** — a general recipe for any runtime
   updatable component graph (also useful for "what must be re-linked if I change X").
5. **Demand loading keyed by crate-qualified symbol name** + recursive namespaces (app namespace over kernel namespace)
   as a cheap multi-instance model.
6. **Exceptions → unwind the faulting task** (DWARF-based, no frame pointers), and the measured lesson that *synchronous*
   unwind tables limit this to ~69% of hardware faults — relevant if a new OS wants fault containment without
   processes.
7. **`#[cls::cpu_local]` CPU-local storage that works both statically linked and runtime-loaded** (FS-relative, with a
   synthetic size relocation).
8. **"State spill" as a design review checklist** and *opaque exportation* (clients own their resource representations;
   servers keep no per-client table).
9. **Intralingual HAL** (KISV'23/preprint): register structs with typed accessors that make reserved-bit writes and
   disabled-queue operations unrepresentable; typestates `Enabled/Disabled` for Rx/Tx queues; a verified generic
   "representation creator" so uniqueness is proven once and inherited by composition.
10. **Partial relink to merge sections** (`ld -r` with a combine script) to make per-symbol runtime loading cheap.
11. **Named state-transfer hooks** invoked between load and unload during a swap.

---

## 6. Critical assessment

**Strengths**
- A coherent, end-to-end realisation of a radical idea, with published, quantified evidence and an artifact branch.
- The ownership-as-resource memory design is clean, well documented, and measurably competitive (Table 3).
- Task management with unusually careful lifetime handling (TLS deinit after switch, `DROP_AFTER_TASK_SWITCH`,
  bootstrap-task cleanup via a dedicated task).
- Unwinding-based fault containment that works for Rust panics *and* CPU exceptions — rare in research kernels.
- Three scheduler policies behind one small trait; per-CPU heaps; TLB shootdown; PAT; real 10G/100G driver work.
- Honest documentation of its own weaknesses (book warnings, `FIXME`s, paper §8).

**Weaknesses**
- **No isolation that matters for security**: one privilege level, flat symbol namespaces, 602 `unsafe` lines; any
  component can call or corrupt any other through a bug that the compiler cannot see (MMIO aliasing #1107, frame
  overlap). It is a fault-tolerance design, not a protection design.
- **Total toolchain coupling**: one `.o` per crate, hash-suffixed symbols, DWARF tables, `tls-model`, forked crates,
  compiler pinned to a 2023 nightly. Rust evolution (new `cfg`s, symbol changes, `-Zbuild-std` details) breaks it —
  see #1112/#1110.
- **Single-threaded GUI of 2017 vintage**: software compositor, bitmap font, global locks, spin-polling event loop;
  the project itself calls it in need of a redesign.
- **Incomplete platform**: IDE/PATA only, no USB, no AHCI/NVMe, no audio, no GPU, aarch64 without graphics, no
  RISC-V, no user mode, libc is a proof of concept.
- **Headline feature is stale**: live evolution untested for years (#1099); correctness after a swap never guaranteed.
- **Weak test discipline**: tests only run inside QEMU; a deadlocking test is skipped rather than fixed; no fuzzing,
  no sanitizers, no miri.

**Engineering risks for anyone depending on it**
- Bus factor ≈ 1 (68% one author) and that author now works on Robius/Robrix/Makepad; 29 PRs and 41 issues unattended.
- Unfixed known-unsound APIs (#1107), open `todo!()` on a common path (`kill` of a non-running task), no unwinding on
  aarch64.
- No releases/tags → no stable commit to target other than `1fbfe567`.
- Licence is permissive (MIT) but forks of `libc`, `wasmtime`, `volatile`, etc. must be tracked.

**Maturity by subsystem**

| Subsystem | Level | Justification |
|---|---|---|
| Boot (GRUB/Limine/UEFI), nano_core/captain | **prototype** | boots in CI and on listed real machines; no release engineering |
| Memory (ownership types, paging, allocators) | **prototype** (design: state of the art) | solid design, measured; one four-year uniqueness bug; unsound MMIO API; eager mapping only |
| Tasking / scheduling / SMP | **prototype** | three policies, per-CPU runqueues; `kill` todo; aarch64 no SMP |
| Unwinding / fault recovery | **research demo** | 69% QEMU recovery; x86_64 only; no async unwind tables |
| Runtime linker / namespaces | **prototype** | in daily use for every boot; hard-coupled to rustc; correctness after swap not guaranteed |
| Crate swap / live evolution | **research demo** | demonstrated 2020; untested since |
| Interrupts, timers, ACPI, PCI | **prototype** | sufficient for QEMU + a few real boxes |
| Storage (ATA PIO, FAT, memfs, VFS) | **research demo** | PIO-only IDE, third-party FAT |
| Networking (smoltcp, e1000/ixgbe/mlx5) | **prototype** | e1000 works in QEMU; ixgbe measured in the preprint; mlx5 partial; open soundness/loop issues |
| Window manager / compositor / text | **research demo** | own docs call for redesign; bitmap font; spin-poll loop |
| Userland / std / libc | **research demo** | shell + ~15 utilities; libc PoC; no user mode |
| aarch64 port | **experimental** | boots to serial console; no graphics/NIC/storage/SMP/unwind |
| Tooling, docs, CI | **prototype** | QEMU test, clippy, docs deploy; docs have stubs |

**What is missing for a full-featured desktop OS**
Processes/privilege separation or a credible software isolation story; a security model (users, permissions, sandboxing
beyond wasm); a display pipeline (modesetting, vsync, double buffering, GPU/2-D acceleration); scalable fonts and text
shaping; a real widget toolkit; USB/HID and audio stacks; AHCI/NVMe and a journaling file system; Wi-Fi/Bluetooth; power
management and idle states (idle tasks currently spin); a package/update mechanism with signatures; toolchain currency;
and above all maintainers.

**Maintenance risk: high.** Zero commits in 26 months, unanswered issues since Aug 2024, compiler pin 2 years stale.
The owner's focus moved to Project Robius/Robrix/Makepad (his GitHub profile). Treat Theseus as an archived research
artifact.

**Lessons from its mistakes (with evidence)**
- *Type systems do not prove resource uniqueness*: the frame-overlap bug (KISV'23 §5.4; fix `68cc3aed`, 4 lines, four
  years late). Lesson: verify the constructors of your capability types once, then compose.
- *Safe references into DMA/MMIO are unsound*: #1107 (unanswered). Lesson: make volatile/`ReadVolatile` accessors the
  only safe API for device memory.
- *Headline features rot without tests*: #1099 ("I hope it still works on the current main branch"); `test_channel`
  deadlock skipped in CI (`qemu_test::ignore`).
- *Killing without unwinding leaks*: `TaskRef::kill` TODO + `todo!()` path; issue #770.
- *Coupling to compiler internals is a tax*: `codegen-units = 1`, `incremental = false`, forked crates,
  `rust-toolchain.toml` pin, #1112, #1110.
- *Dropping user mode narrows the system*: commit `23644a9f` (2019) removed syscalls/userspace; C support remains a PoC.
- *Half-finished rewrites linger*: USB reverted in 2018 (`revert-86-usb` branch), `porthole` (#956), book
  `intralingual.md` "TODO: finish this".
- *Busy-polling as a substitute for blocking*: idle tasks and the WM loop call `schedule()` in a spin.
- *Claims vs code drift*: paper says no common scheduler interface is needed; the tree has `dyn Scheduler`
  [INFERRED].

---

## 7. Open questions / not verified
- I did not build or boot Theseus; "it builds today" is unverified (CI badge state and Actions history not read).
- GitHub language percentages and contributor count were not captured; stars/forks are page-rounded ("3.2k", "189").
- Figure 2/3/4 values of OSDI'20 were read from axis labels in extracted text; exact per-stage times may differ.
- Whether `test_ixgbe`/`test_mlx5` run in QEMU CI, and the last green CI run date.
- The PhD and Master's theses (repository URLs redirect); the OSDI'22 poster; the talk decks (incl. "Rust challenges").
- Any EuroSys'22 Theseus paper — none found; possibly confused with other Rust-kernel cost studies.
- NSF award 2416594 details (award page returned no data); Ramla Ijaz's thesis year.
- An "ASPLOS 2023 intralingual" paper I expected to exist could not be found; the 2024 arXiv preprint is the
  only extension I could verify.
- Memory footprint of crate metadata; symbol-map scaling; GUI performance — no data exists that I could find.
- Independent reproductions of any performance number — none found.
- Licences of the six submodules and of forked crates were not inspected.
- The assignment's hint about a "slot/continuation-like" task abstraction: none exists in this tree; if such a design
  was described elsewhere (e.g. in a talk), I did not find it in code, book or papers read.
- Whether `#[cls::cpu_local]` works in a plain statically-linked kernel without the rest of Theseus (docs say yes; not
  tested).

---

## 8. Sources

**Repository (clone at `1fbfe567075a65ed749b6680db1aeb538819c70c`)**
- `README.md`, `Cargo.toml`, `Makefile`, `rust-toolchain.toml`, `.gitmodules`, `.github/workflows/{test,check-clippy,docs}.yaml`, `.github/FUNDING.yml`
- `cfg/x86_64-unknown-theseus.json`, `cfg/aarch64-unknown-theseus.json`, `cfg/partial_linking_combine_sections.ld`
- `kernel/nano_core/src/{lib.rs,bios.rs}`, `kernel/captain/src/lib.rs`, `kernel/first_application/src/lib.rs`, `kernel/device_manager/src/lib.rs`
- `kernel/task/src/{lib.rs,scheduler.rs}`, `kernel/task_struct/src/lib.rs`, `kernel/spawn/src/lib.rs`, `kernel/scheduler/src/lib.rs`, `kernel/scheduler_round_robin/src/lib.rs`, `kernel/scheduler_epoch/src/lib.rs`, `kernel/dreadnought/src/{lib.rs,task.rs}`
- `kernel/unwind/src/lib.rs`, `kernel/catch_unwind/src/lib.rs`, `kernel/panic_entry`, `kernel/panic_wrapper`, `kernel/exceptions_full`, `kernel/fault_crate_swap`, `kernel/fault_log`, `kernel/ota_update_client` (headers)
- `kernel/mod_mgmt/src/lib.rs`, `kernel/crate_metadata/src/lib.rs`, `kernel/crate_swap/src/lib.rs`
- `kernel/memory/src/{lib.rs,paging/mod.rs,paging/mapper.rs}`, `kernel/page_allocator/src/lib.rs`, `kernel/frame_allocator/src/lib.rs`, `kernel/page_table_entry/src/lib.rs`, `kernel/heap/src/lib.rs`, `kernel/multiple_heaps/src/lib.rs`, `kernel/slabmalloc*`, `kernel/kernel_config/src/{memory.rs,time.rs}`
- `kernel/sync_channel/src/lib.rs`, `kernel/wait_queue/src/lib.rs`, `old_crates/{syscall,spawn_userspace}/src/lib.rs`
- `kernel/net/src/lib.rs`, `kernel/{e1000,ixgbe,mlx5,mlx_ethernet,virtual_nic,iommu}` (headers), `kernel/{ata,storage_manager,fs_node,vfs_node,memfs,task_fs,block_cache}` (headers)
- `kernel/{window_manager,window,window_inner,compositor,framebuffer_compositor,framebuffer,font,text_terminal,libterm,displayable,shapes,color,framebuffer_drawer,framebuffer_printer}` (headers; `window_manager` read in full)
- `applications/qemu_test/src/lib.rs`, `applications/test_async/src/lib.rs`, `applications/shell/src/lib.rs` (grep)
- `ports/theseus_std`, `tlibc`, `libtheseus` (headers/manifests), `theseus_features/Cargo.toml`
- `book/src/misc/papers_presentations.md`, `book/src/design/{idea.md,design.md,intralingual.md}`, `book/src/subsystems/task_invariants.md`, `book/src/subsystems/display/{display.md,window_manager.md}`, `book/src/c/tlibc.md`, `book/src/misc/crate_namespaces.md`
- Commits: `3cf34608` (first), `23644a9f` (userspace removal), `fda25c37`/`4bb6e12d` (dreadnought), `68cc3aed` (frame allocator fix), `1fbfe567` (HEAD), `ec634bc4` (`osdi20ae`)
- Git commands used: `git clone --filter=blob:none`, `git submodule update --init --depth 1`, `rev-list --count`, `log`, `ls-tree`, `ls-remote --symref/--tags`, `tag -l`, `show --stat`.

**Web (fetched 2026-11-30)**
- https://github.com/theseus-os/Theseus ; /commits/theseus_main ; /issues ; /issues?q=is:issue+is:open+sort:updated-desc
- https://github.com/theseus-os/Theseus/issues/1049 , /1099 , /1107 , /1110 , /1116
- https://github.com/kevinaboos
- https://www.theseus-os.com/kevinaboos/ (author page)
- https://www.usenix.org/conference/osdi20/presentation/boos ; https://www.usenix.org/system/files/osdi20-boos.pdf (text extracted)
- http://www.yecl.org/publications/kisv2023ijaz.pdf (text extracted); https://dl.acm.org/doi/10.1145/3625275.3625398 (403)
- https://arxiv.org/abs/2501.00248 ; https://arxiv.org/pdf/2501.00248 (text extracted)
- https://www.yecl.org/publications/boos2017eurosys.pdf ; https://www.theseus-os.com/kevinaboos/docs/theseus_plos2017.pdf (headers)
- https://scholarship.rice.edu/handle/1911/109201 (redirect, not read); https://www.theseus-os.com/kevinaboos/docs/boos_cv.pdf (PDF not fetchable)
- https://www.nsf.gov/awardsearch/showAward?AWD_ID=2416594 (empty)
- Search results (unverified snippets): dblp (bot-protected), KISV archive page, ADS listing of NSF 2416594.

---

## Addendum — corrections after independent verification (2026-11-30)

Verification report: [`verify/04-theseus.md`](verify/04-theseus.md). Fifteen claim groups were
re-checked against the clone and the papers by a second party: eleven confirmed, four corrected
in a detail, none refuted. Every published measurement held exactly — OSDI'20 Table 3 (0.35
against 0.61 µs for a context switch, 1.02 against 2.04 µs for map/write/unmap, 1.06 against
3.65 µs for IPC, 242.11 against 567.78 µs for a spawn), the 385 µs channel swap, 69 % of 665
manifested faults recovered out of 800,000 injected, the 1.99 µs verified memory subsystem of
KISV'23 on a Xeon Gold 6252N, and 19 Gbps against DPDK's 20. The corrections:

1. **§2.11, live evolution and running stacks.** "Running frames are not patched" is true only
   of `crate_swap::swap_crates`. The fault-triggered path
   (`kernel/fault_crate_swap/src/lib.rs`, lines 281–332) patches *every* task's stack with
   unsafe writes at constant offsets, and the OSDI'20 paper lists "updating on-stack
   references" as part of the swap. Together with the maintainer's June 2024 note that he has
   not tested live evolution "in quite a while", the mechanism is an unvalidated prototype, not
   a transferable design.
2. **§2.1, when user space was removed.** Commit `23644a9f` (2019-05-08) archived the syscall
   and D-Bus layers; the user-space spawn path was archived on 2020-02-11 in `4dfe67c1`.
3. **§1, sizes.** 410 files and 110,862 lines is the whole tracked repository; the kernel tree
   alone is 275 files and 78,710 lines. The kernel tree has 362 lines containing `unsafe`, not
   602. The 171 kernel crates and 57 application manifests are exact.
4. **§4 and §6, papers and the frame-allocator bug.** The paper says the faulty path "had not
   occurred in over four years of … usage"; the function itself dates from 2021-02-10 and the
   fix is `68cc3aed` (2024-09-03, four lines). The workshop is the "1st Workshop on Kernel
   Isolation, Safety and Verification" (Koblenz, 2023-10-23). The Prusti-verified code is not
   merged: pull request #976 has been an open draft since 2023-06-21.
5. **Details sharpened.** The context switch is inline `asm!`
   (`kernel/context_switch_regular/src/x86_64.rs`), not a separate assembly file; the kernel
   stack is 16 pages in release builds and 32 in debug; the USB revert (`318562b2`,
   2018-11-17) sits on `origin/revert-86-usb` and is not an ancestor of `main`.
