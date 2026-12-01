# 18 — Development environment, toolchain instruments and tiered verification

| | |
|---|---|
| Status | v1 (2026-12-01); decision in [`../plan/18-decisions.md`](../plan/18-decisions.md) ADR-024; operational spec in [`../plan/22-dev-workflow.md`](../plan/22-dev-workflow.md) |
| Question | the owner asked (2026-12-01): analyze Rust OS development environments and best practices across projects; specify the complete modern toolset (compile, debug, unit/integration/fuzz/sanitize/benchmark/smoke) and define strict testing tiers by change risk and milestone so development stays fast |
| Method | source inspection of `rust-lang/rust` (`75a3786a`, 2026-11-30) and nine OS repositories (`asterinas`, `vostd`, `edos`, `iritur-f`, `hubris`, `dragonos`, `redox`, `hermit`, `sel4`), live crates.io version/licence checks (2026-12-01), and 2025–2026 literature; static analysis |
| Sources | full catalog with per-claim tags and crates.io versions: [`18-notes-dev-environment-and-testing.md`](18-notes-dev-environment-and-testing.md) |

---

## 1. Compiler and sanitizer reality, verified in `rustc` source

Direct inspection of `rust-lang/rust` (`75a3786a`, 2026-11-30) settled three claims that
are routinely misstated in blog posts `[CODE b2-rust]`:

1. **`x86_64-unknown-none` supports exactly `SanitizerSet::KCFI | KERNELADDRESS`.**
   Both kernel KASAN (`-Zsanitizer=kernel-address`, needing a 1/8th virtual shadow region
   and `__asan_*` runtime hooks) and forward-edge KCFI (`-Zsanitizer=kcfi`) work on nightly
   x86_64 `no_std` today `[CODE compiler/rustc_target/src/spec/targets/x86_64_unknown_none.rs:25]`.
   Stock `x86_64-unknown-none` already defaults to inline stack probes (`StackProbeType::Inline`);
   `-Zstack-protector=strong` is available on nightly; `shadow-call-stack` is ARM64/RISC-V
   only — its x86_64 counterpart is Intel CET (`-Zcf-protection=full`).
2. **`-Zsanitizer=undefined` does not exist in `rustc`.** The Rust-native replacement is
   `-Zub-checks=yes` (non-unwinding panic on null/misaligned deref, invalid discriminants,
   and `unsafe` precondition violations), **enabled automatically by `debug-assertions`
   even on stable Rust 1.100** `[CODE compiler/rustc_session/src/options.rs:1392–1416]`.
3. **`x86_64-unknown-linux-gnu` supports `SanitizerSet::REALTIME` (RTSan)** alongside
   address/leak/thread/memory/cfi/kcfi/safestack `[CODE x86_64_unknown_linux_gnu.rs:12–20]`
   — making host-side enforcement of `R-UI-2` (zero allocations on steady-state UI frames)
   and audio callback discipline directly checkable.
4. **Rust 1.100 built-ins:** `[lints.cargo]` `unused_dependencies` and RFC 3923
   `minimum-publish-age` (supply-chain publish cooldown) are built into Cargo.

---

## 2. Best practices transferred from studied projects

Every mechanism below is taken from an inspected OS and mapped to a concrete Soliton gap:

| Source | Mechanism verified in source | What it solves in Soliton |
|---|---|---|
| **edos** | Headless QMP/VNC driver (`edos-vm`) with `flock` slot lock; **`wedge-probe`** (samples `nm`-resolved counters twice via QMP to separate deadlock from livelock non-destructively); **`perf-kvm`** (host NMI profiling pierces `without_interrupts` shadows); **53-rank `lockdep`** with negative inversion self-test; `heap-poison` + `fault-inject` features | Safe parallel VM runs, deadlock triage, profiling inside IRQ-off code, day-one stable-Rust memory/lock checking before KASAN |
| **iritur/f** | Executable process (P01–P24) in light form: 8 policy lints with negative fixtures, compile-time kernel `mutate-*` features, hostile-peer fuzzer (`10⁷`/`10⁹` ops, hang = count not timeout), `tests-hold`/`release-gate` hooks, agent evals (`≥ 0.95`), count-gates-anywhere vs time-on-named-host | Prevents both edos's untested boundaries and F's 40k-line `xtask` / unbought measurement host |
| **Hubris** | Modular `xtask` (`one file per command`, clippy-gated itself), `sizes.rs` ELF section save/compare, `humility`-style archive-backed offline symbol/state inspection | Enforces `R-EFF-5` (`minimal ≤ 2 MiB`) on every PR without shipping `.debug` inside the boot image |
| **DragonOS** | **`no_skip.txt`** explicit manifest of guest tests that MUST execute (catches silent suite skips) | Closes the silent-skip failure mode in KVM `#[ktest]` runs |
| **Asterinas / `vostd`** | Structured guest `#[ktest]` runner; `verus_stats.py` per-line verified/trusted/unverified LoC pipeline + dual-CI upstream Verus upgrade check | Clean guest test execution and honest formal-proof telemetry (M5.4) |
| **Hermit** | `cargo-hack --each-feature` profile matrix; `CARGO_BUILD_WARNINGS=deny`; **`cargo-deny` split** (`bans licenses sources` hard-gating; `advisories` warning in PRs, hard-gating nightly/merge) | Keeps dormant kernel profiles from rotting (ADR-002) and stops midnight CVEs from wedging emergency PRs |
| **Redox** | `redoxer`-style `xtask run-in-vm` for `std`/`relibc` userland tests | Exercises `x86_64-unknown-soliton` `std` crates from M2 onward |
| **Fuchsia** | **CTF (Compatibility Test Suite)** — frozen vN client binaries tested against vN+1 services/kernel | Mechanizes `R-MOD-4` versioned-interface compatibility |
| **seL4** | `sel4bench` PMC cycle harnesses; **Proof Sync** decoupling multi-hour proofs from fast PR gates; checked-in GDB macros | Cycle-accurate IPC regression tracking without stalling daily iteration |
| **FoundationDB / `kSTEP` (OSDI '26)** | Single-process Deterministic Simulation Testing (DST) with seed minimiser; **`kSTEP`** deterministic CPU scheduler testing | Extends `tools/sim` to cover both RedoxFS 1,000-cut durability (`R-STOR-1`) and EEVDF starvation/slice-latency invariants |
| **`herd7` + `loom` + `shuttle`** | Axiomatic litmus checks (`herd7`, < 2 s on x86-TSO/RC11/ARMv8) + stateless/PCT concurrency checks | Closes F's verified gap where stress litmus tests failed to catch `Relaxed` ring mutations even on AArch64 `[CODE iritur-f/docs/test-taxonomy.md:128–140]` |
| **Labgrid + LAVA 2026.01** | `Labgrid` + iPXE UEFI HTTP boot + smart PDU + USB-UART + expected-test-cases manifest | Maintainable 2-machine bare-metal HIL bench for Reference Hardware A & B (M2.7–M5) |

---

## 3. Selected 2026 instrument stack

All crates.io versions verified 2026-12-01 (`18-notes` §§2–6):

* **Compile & size:** `rust-lld` (mandatory kernel linker); `mold` 3.0 / `wild` 0.11 (host fast linking); `sccache` 0.20.1 (CI & multi-worktree agent caches); `cargo-hakari` 0.9.39 (host `workspace-hack`, excluding `no_std` kernel crates); `cargo-nextest` 0.9.152; `-Csplit-debuginfo=unpacked` + `debug = "line-tables-only"` in `[profile.dev]` + `[profile.dev.package."*"] opt-level = 2`; opt-in `rustc_codegen_cranelift` for host UI iteration only; `xtask size` (`object` 0.41.0 + `llvm-size`) gating `minimal ≤ 2 MiB` + `cargo-llvm-lines` 0.4.48 + `-Zemit-stack-sizes`; fast UEFI boot via `ovmf-prebuilt` 0.2.9 + QEMU VVFAT (`fat:ro:`) with pre-baked `OVMF_VARS` + canonical GPT `.img` in T3/T5.
* **Debug & observe:** `rust-gdb` + Python pretty-printers (`tools/scripts/gdb/`); `rust-lldb` on host; QMP monitor + `wedge-probe`; `rr` 5.10.0 time-travel debugging for `tools/sim` and host UI; QEMU TCG `-d int,cpu_reset,guest_errors` + TCG coverage plugin; off-box symbolization via `symbolic` 13.9.0 / `addr2line` 0.27.1 / `gimli` 0.34.0; `uart_16550` + `virtio-console` + persistent `ramoops`-style panic ring.
* **Test, fuzz & prove:** `cargo-nextest`, `proptest` 1.12.0, `insta` 1.49.0; `herd7` (< 2 s) + `loom` 0.7.3 + `shuttle` 0.9.10 + `RustMC`/`GenMC` (T4); `tools/sim` DST; `cargo-fuzz` 0.13.2 + `arbitrary` 1.5.0 + `LibAFL` 0.16.1 + hostile-peer ring fuzzer + IDL-generated syzkaller-style fuzzer (M5); `cargo-mutants` 27.1.0 (`--in-diff`) + kernel `mutate-*` features; `Miri` (Tree Borrows + `--many-seeds`); `Kani` 0.68.0 + `Verus` (`vostd` pipeline, M5.4); `Labgrid` + iPXE HIL.
* **Sanitize & audit:** host ASan/LSan/TSan/MSan/RTSan + `-Zub-checks=yes` (stable via `debug-assertions`); kernel `heap-poison` + ranked `lockdep` (M1, stable Rust) + `debug-kasan` (`-Zsanitizer=kernel-address`, M2 nightly) + `KCFI` / CET `-Zcf-protection=full` / `-Zstack-protector=strong` (M5.6, cost-measured); `clippy`, `cargo-deny` 0.22.2 (split), `cargo-vet` 0.10.3, `cargo-machete` 0.10.1, `cargo-hack` 0.6.46, `cargo-llvm-cov` 0.9.2, 8 `xtask`/Python policy lints with negative fixtures.
* **Measure & profile:** **`gungraun` 0.20.1** (formerly `iai-callgrind` — deterministic instruction & allocation counts that **gate on any host/VM**!), in-kernel zero-entry/zero-copy & PMC counters, `divan` 0.1.21 / `criterion` 0.8.2, `hyperfine` 2.0.0, `tools/bench` dual Linux baselines (`schbench`, `fio`, `iperf3`, `netperf`), `samply` 0.13.1, `perf kvm --guest`, M0.3 frame-phase profiler + Perfetto `.pftrace` / `tracy-client` 0.19.1.

---

## 4. Strict tiered verification workflow (T0–T5)

The full operational specification — commands, diff blast-radius classifier, M0–M5
activation schedule, and AI-agent loop rules — is promoted into
[`../plan/22-dev-workflow.md`](../plan/22-dev-workflow.md) and decided in **ADR-024**. Summary:

| Tier | Budget | When | Core purpose |
|---|---|---|---|
| **T0 Inner Loop** | **≤ 5 s** | Every edit (agent/human) | `fmt` + `cargo check -p <crate>` + targeted `nextest` — zero VM boots |
| **T1 Pre-Commit / Step** | **≤ 30 s** | Every logical commit | Workspace `fmt`, fast policy lints, `clippy -D warnings` on affected crates, crate `nextest` + 64-case `proptest` + `insta`, kernel compile + `size` if touched |
| **T2 Change / PR Fast Gate** | **1–3 min** | `xtask verify --fast`, PR/handoff | Workspace `nextest`, all 8 lints + negative fixtures, `cargo-deny`/`machete`/`vet`, **blast-radius-scoped** `herd7`/`loom`/`Miri`/`gungraun`/fuzz-corpus/UI-goldens/`sim`, `minimal ≤ 2 MiB` |
| **T3 Merge / KVM Gate** | **3–10 min** | **On the merged tree** before `main` | Full T2 + boot all 3 profiles (`minimal`/`desktop`/`debug`) + reject invalid profile under KVM/OVMF, `#[ktest]` + `no_skip.txt`, 11 cap escapes + VT-d DMA fault + positive control + lockdep inversion, zero-entry/copy counts, critical `mutate-*` red, `cargo-hack`, KVM UI smoke, agent evals (`≥ 0.95`) |
| **T4 Nightly Deep** | **1–6 h** | Scheduled nightly (+ loud alarm job) | `Kani` + `Verus` stats, `Miri --many-seeds` + `loom`/`shuttle` 50k + `RustMC`, `sim` 10k seeds + RedoxFS 1,000 power cuts + 100× driver kill + 50 update cuts, 1–4 h fuzz + `10⁹` hostile-peer, `debug-kasan` boot, all mutations + `cargo-mutants --in-diff`, coverage (host + TCG), `tools/bench` wall-clock vs dual Linux baselines |
| **T5 Milestone / Release & HIL** | **4–24 h** | Milestone close / release (human auth) | T3 + T4 green + `Labgrid` bare-metal HIL on Ref A & B (NVMe/e1000e/VT-d/120 Hz/HDR/10-min idle/suspend-resume), dual-path byte-identical image build, CTF ABI compat + clean-checkout extension drop-in, full Linux A/B gate, hardening cost table |

**Criteria scores (ADR-024):**

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Weighted |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| A. Ad-hoc Cargo + manual QEMU (edos/Redox baseline) | 2 | 4 | 4 | 3 | 3 | 3 | 2 | 2.95 |
| B. Monolithic everything-on-every-PR gate (un-tiered F) | 5 | 1 | 3 | 4 | 4 | 3 | 3 | 3.50 |
| **C. Risk- & phase-tiered T0–T5 workflow + deterministic count gates + modular `xtask`/Python** | 5 | 5 | 5 | 5 | 5 | 4 | 5 | **4.90** |

---

## 5. Not verified

* `mold` 3.0 / `wild` 0.11 link speed and `rustc_codegen_cranelift` speedup were not
  benchmarked on Soliton's crates (currently stubs).
* Exact LLVM 21/22 `__asan_*` symbol set for a custom Rust `no_std` KASAN kernel and
  `-Zsanitizer=realtime` attribute ergonomics were not empirically compiled.
* `RustMC` and `libafl_qemu` system-mode UEFI stability were not tested live.
* QEMU VVFAT + `ovmf-prebuilt` cold boot time must be measured at M0.4 (`hyperfine`)
  against the ≤ 1.0 s VM boot budget.

## 6. Sources

* Full notes with all crates.io versions, compiler file/line references, and literature
  links: [`18-notes-dev-environment-and-testing.md`](18-notes-dev-environment-and-testing.md).
