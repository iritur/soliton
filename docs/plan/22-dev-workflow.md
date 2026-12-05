# 22 — Development environment, scripting and tiered verification workflow

| | |
|---|---|
| Status | v1 (2026-12-01) |
| Decisions | [`18-decisions.md`](18-decisions.md) ADR-020, ADR-024 (tiers & toolset), ADR-025 (Python scripting, zero `.sh`), ADR-026 (diagnostics) |
| Evidence | [`../research/18-dev-environment-and-testing.md`](../research/18-dev-environment-and-testing.md) and [`../research/19-dev-scripting.md`](../research/19-dev-scripting.md) |
| Purpose | one operational playbook defining every instrument, every scripting boundary, and the strict T0–T5 verification tiers by change risk and milestone so development stays fast without lowering safety or efficiency gates |

---

## 1. The two-language rule (ADR-025)

Soliton uses **two** host development languages and **zero** shell scripts:

| Layer | Language & Location | Owns | Hard Rules |
|---|---|---|---|
| **Development scripting & orchestration** | **Python 3.12+** (`python3 -I`, `tools/scripts/`) | QEMU/KVM + QMP runner & `wedge-probe`, GDB pretty-printers (`tools/scripts/gdb/`), UEFI ESP/disk/ISO image assembly, CI/tier driver & agent hooks, non-AST policy lints (TOML, no-shell, dir-size, claims), benchmark orchestration & stats tables, fuzz corpus triage, bare-metal HIL (`Labgrid`/`pyserial`) | Stdlib-first (`tomllib`, `json`, `subprocess`, `socket`, `struct`, `pathlib`, `statistics`, `unittest`); PEP 723 `# /// script` + `uv run` only when third-party deps are needed; **`shell=True` and `os.system` forbidden** (`ruff` `S602`/`S605`); **no `asyncio` in synchronous hooks/CLI** (+78 ms measured); typed (`ty`/`mypy`) & formatted (`ruff`) |
| **Compiled workspace tools** | **Rust** (`tools/xtask`, `tools/sim`, `tools/bench`, `tools/forge`) | `xtask` (**capped ≤ ~3,000 LOC**, modular one-file-per-command): Cargo profile→feature resolution + pinned nightly `-Zbuild-std`, `manifest.toml` → `#[repr(C)]` `sol-abi` compiler, `syn` Rust-AST lints (`unsafe`, `Env`, per-CPU), ELF `size` gate; `sim`: deterministic component/FS/scheduler simulator; `bench`: cycle/ns benchmark runners; `forge`: hermetic package builder | Nightly isolated inside `xtask` (ADR-006); `xtask` itself clippy-gated (`-D warnings`); never grows into a monolith or absorbs QEMU/image/hook glue |
| **Shell scripts** | **FORBIDDEN** | *Nothing.* | Zero `*.sh`, `*.bash`, `*.zsh`, or `#!/bin/*sh` files anywhere in the repo; CI YAML dispatches single-line `python3 -I ...` or `cargo xtask ...` only — enforced by CI lint + negative fixture (`tools/scripts/lint_no_shell.py`) |

---

## 2. The 2026 instrument stack & environment bootstrap

Bootstrap a minimal cross-platform source-build host (Linux, macOS, Windows, FreeBSD) or a
full Arch Linux / Ubuntu development host with the interactive TUI (or non-interactively in CI):

```
python3 -I tools/scripts/setup.py                       # interactive profile dialog (Build / M0 / M1 / Full / Custom)
python3 -I tools/scripts/setup.py --profile build       # minimal stable-only source build (cross-platform)
python3 -I tools/scripts/setup.py --check               # audit readiness (add `--profile build` for build-only audit)
python3 -I tools/scripts/setup.py --profile dev --dry-run
python3 -I tools/scripts/build.py                       # developer build front-end (presets → plan → live progress)
python3 -I tools/scripts/run.py                         # boot a built image in QEMU/KVM (`--smoke`: checked run)
python3 -I tools/scripts/test.py                        # test what a change touches (blast-radius crate picker)
python3 -I tools/scripts/bench.py --suite footprint     # developer suites + regression report (ADR-019 rules)
```

Both `tools/scripts/setup.py` and `tools/xtask` read one pin file:
`tools/toolchain-pins.toml` (with cross-platform `build` and Ubuntu development mappings in
`tools/setup-platforms.toml`). Every tool below is pinned by version in CI and chosen from
Study 18's verified audit:

| Stage | Primary Instruments | Notes / Scope |
|---|---|---|
| **Compile & link** | Stable `rustc` 1.100+ (`rust-toolchain.toml`, bumped on the 6-week train; **zero `#![feature(...)]` in source**, no per-subsystem toolchain splits — ADR-006), one pinned nightly in `xtask` (`CARGO_TARGET_DIR=target/nightly`, `-Z` flags only: `-Zbuild-std`, sanitizers, `Miri`), **`rust-lld`** (kernel linker), **`mold` 3.0** / `wild` 0.11 (host fast linker), **`sccache`** (CI & multi-worktree), **`cargo-hakari`** (host `workspace-hack`, excluding `no_std` kernel crates), `-Csplit-debuginfo=unpacked`, `[profile.dev] debug = "line-tables-only"`, `[profile.dev.package."*"] opt-level = 2`, opt-in `rustc_codegen_cranelift` (host UI iteration only) | Keeps T0 incremental compiles under 5 s; `xtask size` (`object` + `llvm-size`) enforces `minimal ≤ 2 MiB` on every kernel build; `-Zemit-stack-sizes` audits stack frames nightly |
| **Boot & VM** | **QEMU/KVM** + `ovmf-prebuilt` for **all automated & AI-driven tests** (fast VVFAT `fat:ro:` with pre-baked `OVMF_VARS` + canonical GPT `.img` in T3/T5; QMP JSON Unix socket with **`flock` slot locking**). **VMware Workstation/Player** (UEFI `.vmdk`/`.iso` built by `tools/scripts/image.py`, GOP framebuffer, `e1000e`, AHCI/NVMe, PS/2 + USB HID) for the **owner's personal human-detected tests** | Eliminates parallel-worktree QEMU collisions; keeps human VMware testing first-class without brittle GUI automation |
| **Debug & observe** | `rust-gdb` + `tools/scripts/gdb/soliton_gdb.py` (`sol-pt`, `sol-handles`, `sol-ring`, `sol-eevdf`, `sol-diag-dump`), `rust-lldb` (host), **`wedge-probe`** (QMP counter double-sample separating deadlock from livelock), **`rr`** (time-travel debugging for `tools/sim` & host UI), QEMU TCG `-d int,cpu_reset,guest_errors`, off-box symbolization (`symbolic`/`addr2line` against archived unstripped ELFs), `uart_16550` + `virtio-console` + persistent `ramoops` panic ring | Matches Hubris `humility` archive discipline so `.debug` never bloats `minimal` |
| **Unit, property & concurrency** | **`cargo-nextest`**, **`proptest`** (64 cases T1, 10k T4, regressions committed), **`insta`** (ABI/manifest/layout snapshots), **`herd7`** (< 2 s axiomatic litmus on x86-TSO/RC11/ARMv8), **`loom`** + **`shuttle`** + **`RustMC`/`GenMC`** (T4) | `herd7` + `loom` closes F's verified weak-memory litmus blind spot |
| **Simulation & fuzzing** | **`tools/sim`** (DST over `Env`: component chaos, RedoxFS 1,000-cut power-loss model, `kSTEP`-style EEVDF scheduler sim, seed minimiser, `corpus.txt`), **`cargo-fuzz`** + `arbitrary`, **`LibAFL`** (differential & stateful IPC), **hostile-peer ring fuzzer** (`10⁷` T2 / `10⁹` T4, hang = op count), IDL-generated syzkaller-style ABI fuzzer (M5) | Every untrusted parser has a fuzz target (P12) |
| **Sanitizers & hardening** | Host: `-Zsanitizer=address,leak,thread,memory,realtime` (RTSan for `R-UI-2` zero-alloc frames), **`-Zub-checks=yes`** (auto-on via `debug-assertions` on **stable**), **`Miri`** (`-Zmiri-tree-borrows`, `--many-seeds`). Kernel (`x86_64-unknown-none`): **`heap-poison`** + **ranked `lockdep`** (M1, stable Rust), **`debug-kasan`** (`-Zsanitizer=kernel-address`, M2 nightly), **`KCFI`** + **Intel CET** (`-Zcf-protection=full`) + **`-Zstack-protector=strong`** (M5.6, cost-measured) | Verified against `rustc` source (`SanitizerSet::KCFI \| KERNELADDRESS`; `-Zsanitizer=undefined` does not exist) |
| **Mutation & formal proofs** | Compile-time kernel **`mutate-*`** features (`relaxed-submission`, `believed-header`, `unchecked-index`, `no-doorbell-fence`, `unseeded-time`, `lock-order-inversion`), **`cargo-mutants --in-diff`**, **`Kani`** (shipped files via `#[path]`), **`Verus`** (`vostd` per-line verified/trusted/unverified stats + dual-CI upgrade gate, M5.4) | Proves gates actually go red when invariants break |
| **Static & supply chain** | `clippy -D warnings`, Rust 1.100 `[lints.cargo]` `unused_dependencies` + publish-age cooldown, **`cargo-deny`** (split: `bans licenses sources` hard gate; `advisories` warn T2 / gate T3–T4), **`cargo-vet`**, `cargo-machete`, `cargo-hack --each-feature`, `cargo-llvm-cov` + QEMU TCG guest coverage, **9 policy lints** with negative fixtures (the 8 of ADR-020 + `lint_no_shell`) | Zero silent test skips via DragonOS-style **`no_skip.txt`** |
| **Measure & profile** | **`gungraun`** (formerly `iai-callgrind` — **deterministic instruction & alloc counts that gate on ANY host/VM**!), in-kernel zero-entry/zero-copy & PMC (`sel4bench`-style) counters, `divan` / `criterion`, `hyperfine`, `tools/bench` dual Linux baselines (`schbench`, `fio`, `iperf3`, `netperf`), `samply`, **`perf kvm --guest`** (host NMI pierces `without_interrupts`), M0.3 **frame-phase profiler** + Perfetto `.pftrace` / `tracy-client` | Enforces ADR-019: counts gate anywhere; times gate only on named measurement hosts |
| **Bare-metal HIL** | **`Labgrid`** + iPXE UEFI HTTP netboot + smart PDU / Intel AMT + USB-UART + expected-test-cases manifest on Reference Hardware A (desktop) & B (laptop) | Catches real VT-d, NVMe, e1000e, 120 Hz vblank, and suspend/resume bugs hidden by QEMU |

---

## 3. Strict tiered verification matrix (T0–T5)

Every tier executes **cheapest signal first**, fails fast, and obeys a hard wall-clock budget.

| Tier | Name | Budget | Trigger | Exact Checks (Fail-Fast Order) |
|---|---|---|---|---|
| **T0** | **Inner Loop** | **≤ 5 s** | Every edit during active coding | 1. `cargo fmt --check` (touched files) + `ruff check` (if `.py` touched)<br>2. `cargo check -p <crate>` (host target, or `x86_64-unknown-none` for kernel-only)<br>3. `cargo nextest run -p <crate> <test_filter>` |
| **T1** | **Pre-Commit / Agent Step** | **≤ 30 s** | Every logical commit (`python3 -I tools/scripts/verify.py --tier 1`) | 1. `cargo fmt --all --check` + `ruff check` / `ty` (changed `.py`)<br>2. Fast policy lints: `no_shell`, `unsafe` allow-list, layer graph, per-CPU, determinism, manifest sync (1–3 s)<br>3. `cargo clippy -p <affected> --all-targets -- -D warnings`<br>4. `cargo nextest run -p <affected>` (unit + 64-case `proptest` + `insta`)<br>5. If kernel/ABI touched: `xtask build --profile debug` + `xtask size` (`minimal`) |
| **T2** | **Change / PR Fast Gate** | **1–3 min** | Every PR or agent task handoff (`verify.py --tier 2`) | 1. Workspace `fmt` + `clippy` (`CARGO_BUILD_WARNINGS=deny`, incl. `xtask`) + Python `ruff`/`ty`/`unittest`<br>2. All 9 policy lints **with negative fixtures** (`--selftest`)<br>3. `cargo deny check bans licenses sources` + `cargo machete` (+ `cargo vet` if `Cargo.lock` changed)<br>4. `cargo nextest run --workspace`<br>5. **Blast-radius scoped checks (§4):**<br>   • Ring/concurrency → `herd7` (< 2 s) + `loom` core (~15 s) + hostile-peer `10⁷` ops (~5 s)<br>   • `unsafe` crate → `Miri` (`-Zmiri-tree-borrows`, ≤ 30 s)<br>   • Parser → `cargo-fuzz` deterministic corpus replay (< 10 s)<br>   • Perf-tagged crate → **`gungraun` instruction/alloc gate** (15–45 s, any host)<br>   • UI crate → host pixel goldens (Δ ≤ 2 / 1%) + frame-phase alloc gate (0 steady allocs)<br>   • Component/service → `tools/sim` corpus + 20 seeds (~10 s)<br>6. Kernel `minimal` + `debug` compile & **`minimal ≤ 2 MiB` size gate** |
| **T3** | **Merge / KVM Gate** | **3–10 min** | **Mandatory on the merged tree** before pushing/merging to `main` (`verify.py --tier 3`) | 1. Full T2 on the merged commit (prevents worktree integration breaks)<br>2. Build & boot **all 3 profiles** (`minimal`, `desktop`, `debug` — R-MOD-1) + 1 invalid profile (must fail build with named conflict) under KVM/OVMF (VVFAT + 1 canonical GPT `.img`)<br>3. Guest **`#[ktest]`** checked against **`no_skip.txt`** (zero silent skips)<br>4. Negative security boots (`q35 + intel-iommu,intremap=on`): 11 cap escapes + VT-d DMA fault + **positive control** + `lockdep` inversion self-test (`debug`)<br>5. **Zero-copy & zero-kernel-entry count gates** (R-EFF-4)<br>6. Critical kernel `mutate-*` builds must go red (when kernel/ring/cap touched)<br>7. `cargo hack check --each-feature` on modified crates<br>8. Headless KVM UI smoke + AccessKit check (M3+)<br>9. Agent config evals (`PASS ≥ 7.0/10` per prompt, suite mean `≥ 8.0/10`) if `AGENTS.md` / hooks / skills touched |
| **T4** | **Nightly Deep Verification** | **1–6 h** | Scheduled nightly CI + **loud `alarm` job** (silent red schedules forbidden) | 1. **Formal proofs:** full `Kani` suite + `Verus` (`verus_stats.py` + dual-CI upstream check, M5)<br>2. **Concurrency & UB:** `Miri --many-seeds=0..64`; full `loom` + `shuttle` (50k) + `RustMC`/`GenMC`<br>3. **Deep DST & soak:** `tools/sim` 10k-seed sweep + minimiser + `--mutate`; RedoxFS 1,000 power cuts (R-STOR-1); 100× driver kill (R-KER-2); 50-point interrupted update (R-STOR-2)<br>4. **Fuzzing:** `cargo-fuzz` + `LibAFL` (1–4 h) + hostile-peer `10⁹` ops + IDL ABI fuzzer (M5)<br>5. **Sanitizers & mutations:** `debug-kasan` KVM boot; all kernel `mutate-*` builds; `cargo-mutants --in-diff`<br>6. **Coverage & advisories:** `cargo-llvm-cov` (host) + TCG guest coverage; `cargo deny check advisories`<br>7. **Benchmarks (named Ref VM & Ref Bare Metal A):** `tools/bench` wall-clock suite vs dual Linux baselines + change-point detection |
| **T5** | **Milestone / Release & Bare-Metal HIL** | **4–24 h** | Milestone exit (M0–M5) or release tag (requires human authorization) | 1. Full T3 + T4 green with zero unresolved regressions<br>2. **`Labgrid` bare-metal HIL** on Ref A & B (UEFI NVMe boot, real VT-d/AMD-Vi DMA fault, NVMe/e1000e/xHCI hot-plug, 120 Hz + 60 Hz vblank jitter ≤ 0.5 ms, HDR ΔE < 2, 10-min idle zero-wakeup, Ref B suspend/resume)<br>3. **Dual-path byte-identical image build** (M3+, `--remap-path-prefix`)<br>4. **CTF** backward/forward ABI compatibility suite (R-MOD-4) + clean-checkout extension drop-in test (R-MOD-3)<br>5. Full **Linux A/B efficiency gate** closing milestone criteria (`21-roadmap.md`)<br>6. Hardening cost table (M5.6: KCFI/CET/stack-protector/KPTI) + signed-boot single-bit-flip negative boot (R-SEC-1) |

---

## 4. Diff blast-radius classifier

`tools/scripts/verify.py` classifies `git diff --name-only <base>` automatically so low-risk
edits never pay for full KVM boots while high-risk edits never skip gates:

| Paths Touched | T0 (≤ 5 s) | T1 (≤ 30 s) | T2 (1–3 min) | T3 (3–10 min) |
|---|---|---|---|---|
| **Docs only** (`docs/**`, `*.md`) | doc/link lint (< 1 s) | ADR/gap/link lints | policy lints only (skip Rust) | skip KVM (`eval` if `AGENTS.md` touched) |
| **Python tooling** (`tools/scripts/**`) | `ruff` + `unittest` | `ruff` + `ty` + `unittest` + `lint_no_shell` | T1 + fixture selftest | skip KVM unless VM/boot runner changed |
| **Host library crate** (`ui/layout`, `tools/sim`, parsers) | `check + nextest -p` | `fmt + lint + clippy + nextest -p` | workspace `nextest` + `gungraun`/fuzz-corpus | skip KVM unless in boot dep closure; `cargo hack` |
| **UI / Compositor / App** (`ui/**`, `apps/**`) | `check + nextest -p` | `fmt + lint + clippy + nextest` + alloc check | host pixel goldens + `gungraun` + AccessKit | KVM desktop smoke + screenshot/a11y (M3+) |
| **Driver / Service** (`system/**`) | `check + nextest -p` | `fmt + lint + clippy + nextest` + manifest compile | `tools/sim` corpus + 20 seeds + `cargo deny` + CTF | KVM boot (`desktop`+`debug`) + driver `#[ktest]` + restart + zero-copy counts |
| **Kernel / ABI / Ring / `unsafe`** (`kernel/**`, `system/runtime/**`) | `check` (`none` + host) + unit test | `fmt + lint` (`unsafe`/percpu/layer) + `clippy` + `nextest` + `size` | **ALL T2** + `Miri` + `herd7` + `loom` + hostile `10⁷` + `gungraun` + ABI snapshot | **FULL T3:** 3 profiles + invalid reject + 11 cap escapes + VT-d + lockdep + mutations + `no_skip.txt` |
| **Profiles / Workspace / `Cargo.lock` / `xtask` / Hooks** | `check -p xtask` | `clippy -p xtask` + `lint --selftest` | `deny` + `vet` + `machete` + `lint --selftest` + `eval` | **FULL T3** (all 3 profiles + KVM + `cargo hack`) |

---

## 5. Milestone activation schedule (M0–M5)

Apparatus grows strictly with the system — nothing is built three milestones early to sit
unused, and nothing is skipped when its risk arrives:

| Milestone | Newly Activated Gates & Instruments | Explicitly Deferred (Declared Gaps) |
|---|---|---|
| **M0** | `tools/scripts/` (Python, zero `.sh`), thin `tools/xtask`, `mold`+`nextest`+`hakari`, 9 policy lints w/ fixtures, `cargo-deny` (split) + `machete`, `xtask size` (`minimal ≤ 2 MiB`), KVM/OVMF VVFAT boot of 3 profiles + invalid reject, `tools/bench` dual Linux baselines, M0.3 frame-phase profiler + alloc counter, Python `guard_{edits,bash,post_bash,stop}` hooks + skill evals (`PASS ≥ 7.0/10`, mean `≥ 8.0/10`), loud nightly `alarm` | `Verus`, `LibAFL`, bare-metal HIL, `debug-kasan`, UI KVM goldens, reproducibility gate |
| **M1** | `Miri` (Tree Borrows), `herd7`+`loom`+`shuttle`, hostile-peer (`10⁷`/`10⁹`), `tools/sim` DST + `kSTEP` EEVDF sim, 11 cap escapes + control + `no_skip.txt`, first 4 `mutate-*` builds, ranked `lockdep` + inversion test, `heap-poison`, `gungraun` gates, `perf-kvm`, GDB Python pretty-printers, `wedge-probe`, `Kani` (`cap`/`ring`/`mem`), zero-entry/zero-copy counters, `sol-diag` ring dump | `Verus`, IDL ABI fuzzer, HIL, UI E2E |
| **M2** | `cargo-vet`, RedoxFS 1,000-cut power test, VT-d DMA fault boots, 100× driver-kill soak, `cargo-fuzz` on ELF/ACPI/GPT/FAT/RedoxFS/smoltcp, `debug-kasan` nightly boot, **`Labgrid` + iPXE HIL on Ref A**, `xtask run-in-vm` (`relibc`/`std`), `tools/forge` (`crates/container` Linux cross-builds) | `Verus`, UI goldens, HDR/audio, reproducibility gate |
| **M3** | Host + KVM UI scripted smoke, pixel goldens (Δ ≤ 2 / 1%), zero-idle-wakeup gate, `gungraun` UI strips, `tracy`/Perfetto export, **dual-path byte-identical image gate**, `cargo-mutants --in-diff`, `cargo-llvm-cov` + TCG guest coverage, `LibAFL` differential fuzzing | Bare-metal 120 Hz/HDR HIL, Wasm escape suite, `Verus` |
| **M4** | 50-point interrupted `soliton-pkg` update cuts, signed-boot bit-flip negative boot, Wasm/WIT escape suite, AccessKit E2E, **CTF** interface compat suite, Ref A 120 Hz + 60 Hz & HDR HIL, RTSan (`-Zsanitizer=realtime`) evaluation on UI/audio | `Verus`, self-hosting CI, IDL ABI fuzzer |
| **M5** | **`Verus`** (`vostd` stats + dual-CI upgrade gate), `RustMC`/`GenMC` nightly, IDL-generated syzkaller-style ABI fuzzer, Ref B suspend/resume HIL, full hardening cost table (KCFI/CET/stack-protector/KPTI), self-hosted `cargo build` + `git clone` + `soliton-forge` capability-sandbox builds, T5 release gate | Post-1.0 (ARM64/RISC-V CI, GPU 3D) |

---

## 6. AI coding agent loop discipline & `.zcode/` harness

The live ZCode harness lives under `.zcode/`: concise role agents (`agents/soliton-*.md`),
knowledge skills (`skills/soliton-*/`), saved dynamic workflows
(`workflows/soliton-{gated-change,studio,bench}.dwf.ts`), isolated greenfield evals
(`evals/`), durable memory records (`memories/INDEX.md`), and fail-closed Python `PreToolUse`
hooks (`config.json` → `hooks/guard_{edits,bash}.py`).

1. **One git worktree per task (`../soliton-wt/<task-id>`, branch `zcode/task/<task-id>`).**
   Parallel agent runs never share a working tree; the main checkout stays clean on `main`.
2. **Iterate in T0 (`≤ 5 s`).** Never run workspace clippy or KVM boots after a 3-line edit.
3. **Pre-tool Python hooks enforce invariants at 0 s latency:** `guard_edits.py` (blocks
   `.sh` scripts, `shell=True`/`os.system`, bare `#[ignore]` tests-hold, generated files, and
   protected policy pins) and `guard_bash.py` (release-gate on `git push`/`tag`/`reset --hard`
   and `.sh` redirects).
4. **Commit every tested, logically complete unit on green T1 (`≤ 30 s`)** inside the task
   worktree with a concise message (what, why, checks run). Never leave verified work
   uncommitted; never push without explicit owner authorization.
5. **VM split:** automated/AI runs strictly target **QEMU/KVM** (`flock` slot-locked);
   **VMware** (`.vmdk`/`.iso`) is for the owner's personal human-detected tests.
6. **Handoff requires green T2 (`1–3 min`) + blast-radius T3 (`3–10 min`).**
7. **Re-run T3 on the merged tree before landing on `main`.** Parallel worktrees that each
   pass alone still conflict when merged.
8. **Every escaped bug produces a permanent regression artifact in the same fix commit**
   (unit/sim/negative-boot test, `corpus.txt` seed, or lint fixture) and durable traps land in
   `.zcode/memories/records/` (on `main` or `zcode/memory-spool`). Skill edits are verified
   via `.zcode/evals/` (`PASS ≥ 7.0`).
