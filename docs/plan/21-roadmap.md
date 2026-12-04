# 21 — Roadmap

| | |
|---|---|
| Status | v1 (2026-11-30) |
| Scope | from an empty repository to the first stable release of Soliton |
| Unit of work | the **active day** — a day the owner actually works with agents. Calendar dates are derived in §2 from an assumption the owner can replace |

---

## 1. Shape of the plan

Six milestones. Each has a goal, work packages with exit criteria, the requirements it
closes, and an **efficiency gate** — numbers that must be met against Linux on the same
machine before the milestone closes. Nothing is "done" because it was written; a work
package is done when its exit criterion is demonstrated by a command.

```
M0 foundations ──► M1 kernel + first component ──► M2 platform + drivers ──► M3 display + shell
                                                                                   │
M5 self-hosting + hardening ◄────────────── M4 desktop completeness ◄──────────────────┘
```

The order follows one rule: **each milestone ends with a system that boots and can be
measured.** That is how edos produced 162k lines in 80 active days without losing the
thread, and how F kept five weeks of work honest (`03`, `06`). The counter-example is every
dormant project in the studies, whose last state does not build.

---

## 2. Effort model, and what it is worth

| Assumption | Value | Basis |
|-----------|-------|-------|
| Unit | one active day = one owner orchestrating agents | the owner's working mode (`03`, `06`) |
| Own code to first stable | ~345k lines: kernel 60k, runtime and components 40k, drivers 40k, services 40k, UI 90k, applications 35k, tools and proofs 40k | the sizes of the studied systems that reached the same features (`01`, `03`, `07`) |
| Reused code carried in | ~110k lines vendored: `relibc` 64k, RedoxFS 11.5k, ported drivers ~30k | `07`, `03` |
| Total active days | **290–465** (sum of the milestone ranges below) | judgement; see calibration |
| Calendar | at 20 active days a month: **15–23 months**; at 10: **29–46 months** | arithmetic |

**Calibration.** edos merged ~2k lines per active day with thin tests in its UI and no
security model; F produced on the order of 10k lines per active day, a third of it apparatus
and generated tables, and has never booted on bare metal. The ranges above assume a rate
between those two *and* that hardware bring-up and performance work — which neither project
did — cost what the line counts do not show. **The ranges are order-of-magnitude estimates
and will be wrong by up to 1.5× in either direction.** M1 is the calibration point: its
actual active days re-baseline everything after it.

What is deliberately not in the estimate: a web browser, Wi-Fi and Bluetooth, touch, GPU 3D,
Linux binaries, other architectures (non-goals of `16` §4).

---

## 3. Milestones

### M0 — Foundations (10–15 active days)

**Goal.** A repository where policy is executable, every number has a baseline, and a kernel
boots in QEMU to a frame-drawn boot log.

| # | Work package | Exit criterion | Closes |
|---|--------------|----------------|--------|
| 0.1 | T0–T2 dev harness (`22-dev-workflow.md`): Python `tools/scripts/` (`verify.py` diff blast-radius classifier, `lint_no_shell.py`, sync stdlib hooks — ADR-025) + thin modular `tools/xtask` (≤ ~3k LOC: profiles, `size`, AST lints); `mold`/`cargo-nextest`/`cargo-hakari`/`cargo-deny` (split)/`cargo-machete`; nine policy lints with fixtures (the 8 of ADR-020 + zero-`.sh`) | each lint fails on its negative fixture and passes on the tree; T0 ≤ 5 s and T1 ≤ 30 s measured | P10, P11, R-MOD-1, ADR-024, ADR-025 |
| 0.2 | `tools/bench` + `gungraun` deterministic count gates: the claims registry; Linux baselines captured on the reference machine and the reference VM, default and feature-matched; Python stats/table reporter | `python3 -I tools/scripts/bench.py --baseline linux` records the §16 §5 table for Linux; `gungraun` runs cleanly on host | P1, ADR-019, ADR-024 |
| 0.3 | the frame-phase profiler with an allocation counter; then whole-frame renderer benchmarks on a Linux host — `vello_cpu`, `tiny-skia`, Skia's CPU rasteriser and Blend2D as the ceiling, on a text-heavy desktop, a scrolling list and an image grid at 1080p and 1440p, 1×, 1.5×, 2× | a recorded decision for the CPU back end and the first measured frame budgets | ADR-011, `19` §9 |
| 0.4 | boot: UEFI → Limine → `sol-arch` entry; serial and firmware GOP framebuffer; the frame draws its own boot log; `tools/scripts/image.py` emits QEMU `.img` (automated) and VMware UEFI `.vmdk`/`.iso` (human interactive) | boots to `M0 ok` on OVMF in QEMU/KVM (automated), VMware (human check), and reference hardware | R-KER-3 (VM) |
| 0.5 | `kernel/profiles`: `minimal`, `desktop`, `debug` validated, size-gated (`minimal ≤ 2 MiB` via `xtask size`) and booted in CI under QEMU/KVM + OVMF (fast VVFAT + canonical GPT `.img`) via Python `tools/scripts/vm.py` (`flock` slot-locked QMP); loud nightly `alarm` job | three profiles boot on every change; an inconsistent profile fails with its conflict named | R-MOD-1, R-EFF-5, ADR-024 |
| 0.6 | `.zcode/` harness: concise role agents, skills, saved workflows, Python `PreToolUse` hooks (`guard_edits.py`, `guard_bash.py`), indexed memory archive, and greenfield skill evals | hook selftests pass; zero `.sh` files; every skill eval scores ≥ 7.0/10 | ADR-020, ADR-025 |

**Efficiency gate.** None yet — M0 produces the ruler, not a measurement.

### M1 — The kernel and its first components (40–70 active days)

**Goal.** A capability kernel with rings, a scheduler and memory objects, running a small
set of components in a virtual machine, with negative suites proving the boundaries hold.

| # | Work package | Exit criterion | Closes |
|---|--------------|----------------|--------|
| 1.1 | `sol-abi` + `sol-diag` core: object types, rights as per-type masks, 8-byte `SolError` generated from `kernel/abi/errors.toml` (constants + docs + `relibc` table), `sol_err!` doc-only macro, `DiagRecord` 32-byte per-CPU lockless rings + `.sol_diag` ELF section + emergency panic lane, `sol_syscall!` | generated reference table and error catalogue match implementation; `size_of::<SolError>() == 8` const-asserted; disabled diag ≤ 2 ns / enabled ≤ 50 ns (`gungraun`/PMC); every syscall names its ring replacement or rationale | ADR-003, ADR-026, R-DIAG-1, R-DIAG-2 |
| 1.2 | `sol-arch`: paging and TLB strategy, interrupt entry, APIC and MSI-X, SMP bring-up, per-CPU, timers | eight cores each run their own timer and IPI loop; no lock on any hot path (lint) | ADR-007 |
| 1.3 | `sol-core`: objects, the handle table, derivation and iterative revoke, channels, ports, events, futex, threads, processes, jobs, rings and doorbells | eleven negative boots (ADR-028: ten named escapes + control): a process that tries each escape is refused; mutation builds go red | R-KER-1, R-ABI-3 |
| 1.4 | `sol-sched`, `sol-mem`: EEVDF with per-CPU queues and stealing; frames, memory objects, copy-on-write, accounts | schbench-style tail within budget on the reference VM | ADR-007, ADR-008 |
| 1.5 | `sol-runtime`, `sol-component`: the user-space half; `Env`; the manifest compiler | a "hello" component starts from a manifest and publishes a state tree | P4, I6 |
| 1.6 | `soliton-boot`, `soliton-devmgr`, `soliton-driver-bus-pci`, `soliton-driver-virtio`: the component manager, device binding, the first driver (console, block, network, input) | a driver is killed 100 times under load; the system does not notice beyond its restart | R-KER-2, R-REL-1 |
| 1.7 | `tools/sim` + M1 verification instruments: deterministic component & `kSTEP`-style EEVDF simulator with seed sweeps and corpus; `herd7` (< 2 s) + `loom` + `shuttle` ring checks + hostile-peer (`10⁷`/`10⁹`); `Miri` Tree Borrows; `Kani` first harnesses (`cap`, `ring`, `mem`); ranked `lockdep` + inversion self-test & `heap-poison` in `debug`; Python GDB pretty-printers, `wedge-probe`, `perf-kvm` and `no_skip.txt` | seeded scenario reproduces byte for byte; `--mutate` and `lockdep` inversion go red; `herd7` catches `Relaxed` ring mutations; zero silent guest test skips | P11, ADR-004, ADR-024 |
| 1.8 | kernel-entry and copy counters on every path | a block request and a network packet in flight cross no boundary and copy no data | I1 |

**Efficiency gate (reference VM, against Linux on the same VM).** IPC round trip within 2×
Linux; context switch within 2×; null handle operation within 2×; scheduler p99 under load
within 3× — and every figure recorded with its distribution.

### M2 — Platform and drivers (50–80 active days)

**Goal.** Real storage and networking on virtual machines and on the reference hardware; a
Rust `std` target; the POSIX layer.

| # | Work package | Exit criterion | Closes |
|---|--------------|----------------|--------|
| 2.1 | `relibc` back end and the `std` target `x86_64-unknown-soliton` (forks, pinned) | a Rust program using threads, `mmap`, sockets and files runs on Soliton; `std`'s own test suite runs to the extent the target allows | ADR-005 |
| 2.2 | `relibc`'s dynamic linker on Soliton: `dlopen` of a shared object built for the target (its existence is established — `07`, verification L2h — its behaviour on a second kernel is not) | a Mesa-style loader stub and a C++ shared library load and run; otherwise ADR-005's reversal clause applies | ADR-005 |
| 2.3 | drivers: NVMe, xHCI with HID, AHCI, e1000e; the 2026 single-vendor crates (`nvme-driver`, `ahci-driver`, `eth-intel`) evaluated first, then register code ported from edos, Redox and Asterinas where they fall short | each driver passes a fault-injection suite; hot-plug of USB input works | R-KER-3 (bare metal) |
| 2.4 | the storage domain: block service; RedoxFS with the flush barrier and the power-cut model test; pager-backed file mapping | 1,000 simulated power cuts during a write workload: zero unmountable volumes | R-STOR-1 |
| 2.5 | the network domain: `smoltcp` behind the socket interface, zero-copy rings to the NIC | TLS download at ≥ 1 Gbit/s in the VM and line rate on the reference NIC | R-NET-1 |
| 2.6 | IOMMU: VT-d and AMD-Vi drivers, one domain per isolated component, failing closed | a device programmed to transfer outside its domain is faulted, on VT-d hardware | R-SEC-2 |
| 2.7 | boot on the reference hardware from NVMe over UEFI; activate `Labgrid` + iPXE bare-metal HIL bench on Ref A, `debug-kasan` (`-Zsanitizer=kernel-address`) nightly KVM boot, `cargo-vet`, `cargo-fuzz` on ELF/ACPI/GPT/RedoxFS/smoltcp parsers, `xtask run-in-vm`, and `tools/forge` (`crates/container` Linux cross-builds, TOML recipes) | boots to a component shell on Ref A via HIL; `debug-kasan` boots green nightly; `soliton-forge` builds a target component reproducibly in rootless isolation | R-KER-3, ADR-023, ADR-024 |

**Efficiency gate.** Block read and write, file copy, and TCP throughput and p99 latency at
≥ 90 % of Linux on the same machine — the ADR-001 reversal clause is evaluated here.

### M3 — Display and shell (60–90 active days)

**Goal.** A desktop in a virtual machine: a Wayland-wire compositor on the CPU path, the UI
framework, the shell, and the first applications.

| # | Work package | Exit criterion | Closes |
|---|--------------|----------------|--------|
| 3.1 | the display service over virtio-gpu (scanout, cursor, emulated cadence) and the firmware framebuffer | a mode is set and a page flip returns a timestamp | R-DISP-1 (VM) |
| 3.2 | `sol-compositor` (`soliton-graphics` service binary): smithay's state machines over the capability-channel transport; scene graph; damage; the frame clock | `winit-wayland`, `softbuffer` and `vello_cpu` clients run unmodified (Tier 1) | ADR-010 |
| 3.3 | the input service: devices, seat, keymaps — `libxkbcommon` on the C platform, or the `xkbcommon-rs` port if it proves adequate; a ring to the compositor. The C platform arrives here, not in M5, for this one library (and for `libwayland` if the Rust backend is not selected) | keyboard and pointer work in a Wayland client | R-UI-7 |
| 3.4 | `sol-render`, `sol-text`, `sol-layout`, `sol-widgets` v1, `sol-app` (host back end and Soliton back end) | the framework's test suite passes on a Linux host and on Soliton from one source | R-UI-1 … R-UI-4 |
| 3.5 | `soliton-shell` in process with the compositor: panel, dock, launcher | a window can be opened, moved, resized, closed | — |
| 3.6 | applications: terminal, files, editor | each is driven end to end by a scripted UI test | R-APP-1 (partial) |
| 3.7 | frame telemetry (percentile ring) in the compositor; idle wake-up counter; `soliton-logs` isolated service draining per-CPU rings into FXT-shaped binary journals + `sol logs` (color/`--jsonl`/`--perfetto`) & `sol diag render` (`miette` spans) + multi-image `.sol_diag` merge; activate dual-path reproducible image gate, `cargo-mutants --in-diff` and host+TCG coverage | the §16 budgets for the CPU path are recorded, not estimated; `sol logs` and GDB decode identical FXT streams; two clean builds are byte-identical | P1, P10, ADR-024, ADR-026 |

**Efficiency gate.** Compositor within the `16` §5 budgets on the reference hardware and
VM; zero frames rendered at idle; input-to-photon added by the compositor within budget.

### M4 — Desktop completeness (70–110 active days)

**Goal.** The properties a daily desktop needs: pacing, scaling, colour, sound, updates,
accessibility, extensions.

| # | Work package | Exit criterion | Closes |
|---|--------------|----------------|--------|
| 4.1 | Tier 2 protocols: presentation-time, fifo, commit-timing, text-input and input-method, layer-shell, foreign-toplevel | frame callbacks fire with target timestamps; Japanese and Chinese IME work in the editor | R-UI-7 |
| 4.2 | the scene protocol for first-party applications | an application submits scenes; pixels and scene clients share one frame | `19` §2 |
| 4.3 | native display driver for the reference hardware: modes, planes, vblank, colour lookup tables | 120 Hz pacing with ≤ 0.5 ms jitter measured from vblank timestamps | R-DISP-1 (bare metal) |
| 4.4 | multi-monitor with per-monitor fractional scale | a 120 Hz and a 60 Hz display animate at their own rates; windows migrate with crisp text | R-DISP-2 |
| 4.5 | the colour pipeline: linear-light compositing, tone mapping, HDR metadata pass-through | P3 and sRGB side by side within ΔE < 2 on a calibrated path | R-DISP-3 |
| 4.6 | audio: HDA driver, the mixer, a playback application | 1080p60 H.264 software playback with ≤ 1 % late frames and audio within ±5 ms | R-APP-2 |
| 4.7 | `soliton-pkg` & generations (ADR-023): `.solpkg`/`.solidx`/`.solgen` (Ed25519 + BLAKE3 + FastCDC + Seekable-Zstd), `resolvo` CDCL SAT solver modeling `R-MOD-4` versioned interfaces & `install_if`, zero-blit `soliton-storage` Pager generation view, live component diff-restart, sandboxed transaction hooks (F A26 manifests, licence/IOMMU/device checks, `wasmtime` AOT), mark-and-sweep GC, plus CTF backward/forward ABI compat suite | 50 interrupted updates at different write-barrier points (`F A38` cut model): always boots usable; non-kernel updates apply live without reboot; CTF vN→vN+1 suite passes | R-STOR-2, R-MOD-2, R-MOD-4, ADR-023 |
| 4.8 | secure boot: signed bootloader, kernel and system image | one flipped byte anywhere stops the boot with a message | R-SEC-1 |
| 4.9 | the powerbox and the policy service; application manifests enforced | an undeclared capability access is denied and logged | R-SEC-3, R-ABI-1 |
| 4.10 | WebAssembly extensions over WIT interfaces: upstream `wasmtime` on its official `no_std` path — Soliton implements its platform header (thread-local access; memory and trap hooks optional); components are compiled ahead of time when a package is installed, because the compilers need `std` | a malicious component in the test suite cannot read a file, open a socket or address another window; a component installs, loads and runs | R-ABI-2 |
| 4.11 | the accessibility adapter and a screen reader | a screen-reader test client reads and operates every standard widget | R-UI-5 |
| 4.12 | theming, localisation, hot reload | theme and locale switch at runtime in every window | R-UI-6 |
| 4.13 | the Venus spike: Mesa on the C platform in a VM | go / no-go for the GPU rung, with numbers | ADR-011 |

### M5 — Self-hosting, hardening, the first stable release (60–100 active days)

**Goal.** Soliton builds itself; its boundaries are fuzzed and partly proved; it installs and
runs on the reference hardware.

| # | Work package | Exit criterion | Closes |
|---|--------------|----------------|--------|
| 5.1 | the C and C++ platform: clang, libc++, lld targeting Soliton (the decision point of R-APP-3) + `soliton-forge` running natively inside a Soliton capability sandbox (zero network, RO generation handle) | `cargo build` of a project with a dependency and a `soliton-forge` recipe build succeed *on* Soliton | R-APP-3, ADR-023 |
| 5.2 | Git and the code editor application | `git clone` over SSH from a local server works | R-APP-3 |
| 5.3 | fuzzing: every parser of untrusted input, hostile peers on rings and channels, plus IDL-generated syzkaller-style ABI fuzzer (`sol_syscall!`) and `RustMC`/`GenMC` nightly checks | continuous fuzzing with a corpus; no open crash at release | P12, ADR-024 |
| 5.4 | proofs: Kani on the capability table, the ring admission and the allocator arithmetic; upstream Verus where it fits — proved usable on a `no_std` kernel base by `vostd` (`15b`); a per-line verified / unverified / trusted statistics pipeline; a second CI run against upstream Verus so that a verifier upgrade is gated on re-verification; a weak-memory model check of the ring | each proof compiles the shipped file and states its bound; the statistics are published with every build | ADR-004 |
| 5.5 | power management: idle states, frequency hints, suspend and resume on the reference laptop | idle CPU within budget; resume restores every display | `16` §5 |
| 5.6 | hardening: the mitigation list (`-Zsanitizer=kcfi`, Intel CET `-Zcf-protection=full`, `-Zstack-protector=strong`, KPTI) adopted item by item with its measured cost | the list is published with costs on Ref A | ADR-018, ADR-024 |
| 5.7 | crash dumps: upstream `backtrace-rs` in userland and a kernel backend of Soliton's own (upstream has no hook for a custom operating system — `15b`) | every kernel panic and every service crash produces a symbolised trace | — |
| 5.8 | installer and release engineering: reproducible system image | two builds byte-identical | P10 |
| 5.9 | the release gate: every requirement of `16` §3 demonstrated by a command | all green | — |

---

## 4. Efficiency: techniques and gates per milestone

Every technique below is either reused from a measured system or built in Soliton because no
Rust realization exists (`docs/research/12`–`14`, §4 of each). Each lands in a milestone and
is held by a gate.

### 4.1 I/O and IPC (`12`)

| Technique | Built or reused | Lands | Held by |
|-----------|-----------------|-------|---------|
| Kernel-side shared-memory rings whose entries name capability indices | F's `ring`, ported, with rights as per-type masks (`06` A02–A05; `12` G1) | M1 | ring no-op under 100 ns per core; IPC round trip within 2× Linux at M1, at or under Linux at M3 |
| An IPC fast path that switches directly, without the scheduler, when the message fits in registers and a receiver waits | built after seL4's conditions (`12` G3) | M1 | cycles per call recorded on every change by a sel4bench-style harness |
| A public micro-benchmark suite in the repository — IPC, ring, page hand-off, block, network — run on every change | built; Hermit's harnesses as templates (`07`, `12` G7) | M0 | the no-degradation rule has something to enforce |
| Frame arenas: fill and completion rings that move frame ownership between NIC driver, stack and application | built — no Rust realization exists (`12` G2) | M2 | TCP throughput and p99 latency ≥ 90 % of Linux |
| Adaptive batching: batch when queued work exists, never an empty queue | built (`12` T25) | M1 | p99 latency at low load unaffected by batching |
| A user-space NVMe driver with one queue pair per core, polled while busy, interrupt when idle, completions published straight into rings | built from edos's, Redox's and Asterinas's register code (`12` G4) | M2 | NVMe bandwidth and IOPS ≥ 90 % of Linux |
| Poll-then-sleep with a cheap interrupt-to-driver wake | built (`12` G5) | M2–M5 | idle latency within budget; idle power measured at M5 before polling becomes any default |
| File systems that answer reads with mapped frames; the page cache lives in the file system | built (`12` G6; Fuchsia's pager model) | M2–M3 | file copy ≥ 90 % of Linux |
| Write then fsync; flush only where the medium lacks power-loss protection | built (`12` T26) | M2 | fsync throughput versus Linux recorded |

### 4.2 Memory speed and footprint (`13`)

| Technique | Built or reused | Lands | Held by |
|-----------|-----------------|-------|---------|
| Utilisation-aware huge-page promotion: a per-region bitmap, accessed-bit sampling, promotion at about 90 %, demotion on drop, never a compaction in the fault path | built — no general-purpose system ships it, nothing in Rust realises it (`13` G1) | M2 | memory bloat within about 1 % of an application's own use on the Ingens workloads; no THP-style latency spikes |
| TLB policy: PCID, per-page invalidation up to a threshold, lazy-TLB skip, broadcast invalidation where present | built after Linux's (`13` §1.4–1.5) | M1 | cost of an unmap within 1.5× Linux |
| The frame allocator: buddy over regions, per-CPU lists with batched frees, a contiguity reserve that refuses to break the last aligned regions | built (`13` G4; Asterinas's CortenMM as reference) | M1 | frame allocation and free within 1.5× Linux |
| `sol-heap`: a heap with chunk-level live counters — `rusty_alloc` or `rallocator` evaluated first, the mimalloc and snmalloc designs otherwise | built or extended; the cooperation with the promoter exists nowhere (`13` G2, verification M7) | M3 | allocation throughput within 15 % of mimalloc on its own benchmark; zero page-table scans for promotion |
| Pager-based demand paging as the single lazy path — program loading, shared template pages, file mappings, compressed swap | built (`13` G5; Fuchsia's pager as the model) | M2–M3 | page-fault latency at or under Linux's on the same machine |
| A template process cloned with copy-on-write for application start | built — measured before it becomes the default (`13` G6) | M3–M4 | application start within the `16` budget; idle memory down |
| Compressed paging in Rust: lz4 on the fast path, zstd recompression when idle | built (`13` G3) | M5 | footprint on a small-memory configuration; idle CPU unaffected |
| Mitigations by cost: KPTI only on Meltdown-affected processors, protection keys for fused domains, CET shadow stacks | built, each switchable (`13` §1.23) | M5 | every mitigation's cost published beside its name |

### 4.3 Rendering and UI execution (`14`)

The arithmetic first: one full-screen copy at 2560×1440 takes 12–22 ms of single-core time at
measured copy rates, and the one end-to-end measurement of a full repaint is 37 ms on an M1
efficiency core, 33 ms of it in conversion and presentation — so **a 120 Hz frame is
damage-limited by design**: what a full redraw spends is copy bandwidth, not rasterisation,
and a pointer update costs 0.038 ms.

| Technique | Built or reused | Lands | Held by |
|-----------|-----------------|-------|---------|
| A frame-phase profiler with an allocation counter — layout, shaping, raster, composite, present — on a scripted desktop workload | built: nothing in the public record breaks a Rust UI frame into phases (`14` gap 0) | M0 | every later optimisation is gated on before-and-after numbers from it |
| Sparse-strip CPU rasterisation | `vello_cpu` reused: 1.5–2.7× behind Blend2D on solid fills of 256×256, 2.5–5.8× ahead of Skia's CPU rasteriser, 3.4–5.1× on 8 cores | M3 | rasterisation under 2 ms of a 1440p frame |
| A damage-aware rasteriser and a damage-driven software compositor | built: `vello_cpu` always rasterises a whole context (`14` gap 1) | M3 | ≤ 5 % damage composited in ≤ 0.8 ms; pointer motion ≤ 0.1 ms |
| A deadline frame scheduler on a predicted-vblank clock, with coalesced widget timers | built (`14` gap 2) | M3 | ≤ 0.5 ms jitter at 120 Hz; zero wake-ups when nothing animates |
| A SIMD glyph rasteriser with an atlas or strip cache and subpixel positioning | built: no Rust glyph rasteriser publishes a reproducible throughput number, and Vello's glyph caching is experimental (`14` gap 3) | M3–M4 | text-heavy frame within the R-UI-3 budgets |
| Taffy's per-node layout cache and HarfRust shaping with a run cache | reused: a full 10,000-node relayout costs 2.7–11.9 ms, so the cache is mandatory | M3 | a one-label change touches under 5 % of the tree (R-UI-4) |
| `vello_svg`, extended — an `usvg` to Vello converter exists (0.11.0) but has no masks, filters, patterns or raster images | reused, then extended: resvg rasterises through tiny-skia, 3.6–10× slower on fills (`14` gap 4, verification R13) | M4 | — |
| A 10-bit output path and tone mapping in the compositor | built: `vello_cpu` is `Rgba8` only; 10-bit costs the same bandwidth as 8-bit, FP16 twice (`14` gap 5) | M4 | R-DISP-3 |
| Caches keyed by exact device scale, layout in logical pixels | built (`14` gap 6) | M4 | crisp text at 1.5× on a second monitor |
| `vello_gpu` — fragment shaders, no compute — as the GPU rung | reused once measured: no benchmark of it is published | M5 | the M4 Venus spike |
| SIMD dispatch fixed at boot from the processor's features (AVX-512 is worth 15 % and must be gated) | built (`14` §1.2) | M3 | recorded per machine |

---

## 5. Verification, at every milestone (T0–T5 tiers in `22-dev-workflow.md`)

All verification instruments are scheduled into **six strict tiers (T0–T5, ADR-024)** driven
by an automated diff blast-radius classifier (`tools/scripts/verify.py`) and activated
progressively across M0–M5 (`22-dev-workflow.md` §§3–5) so everyday iteration stays fast:

| Tier | Budget | What it establishes | Runs |
|------|--------|--------------------|------|
| **T0 Inner Loop** | ≤ 5 s | `fmt`/`ruff`, `cargo check -p`, targeted `nextest` | every edit |
| **T1 Pre-Commit / Step** | ≤ 30 s | workspace `fmt`, fast policy lints (incl. zero-`.sh`), affected `clippy -D warnings`, crate `nextest` + 64-case `proptest` + `insta`, kernel `size` | every logical commit |
| **T2 Change / PR Fast** | 1–3 min | workspace `nextest`, all 9 lints + negative fixtures, `cargo-deny`/`machete`/`vet`, blast-radius-scoped `herd7` + `loom` + `Miri` + hostile-peer `10⁷` + `gungraun` count gate + fuzz corpus + UI goldens + `sim` corpus, `minimal ≤ 2 MiB` | every PR / agent handoff |
| **T3 Merge / KVM Gate** | 3–10 min | **on the merged tree**: all 3 profiles + invalid reject under KVM/OVMF, `#[ktest]` + `no_skip.txt`, 11 cap escapes + VT-d + control + lockdep inversion, zero-entry/copy counts, critical `mutate-*` red, `cargo-hack`, KVM UI smoke, skill evals (`PASS ≥ 7.0/10`, mean `≥ 8.0/10`) | every merge to `main` |
| **T4 Nightly Deep** | 1–6 h | `Kani` + `Verus` (`verus_stats.py`), `Miri --many-seeds` + `shuttle` 50k + `RustMC`, `sim` 10k seeds + 1,000 RedoxFS cuts + 100× driver kill + 50 update cuts, 1–4 h fuzz + `10⁹` hostile-peer, `debug-kasan`, `cargo-mutants --in-diff`, coverage (host + TCG), `tools/bench` wall-clock vs dual Linux baselines (+ loud `alarm`) | nightly |
| **T5 Milestone / Release & HIL** | 4–24 h | T3 + T4 green + `Labgrid`/iPXE bare-metal HIL on Ref A & B, dual-path byte-identical image, CTF ABI compat, clean-checkout extension drop-in, full Linux A/B efficiency gate, hardening cost table | milestone exit / release (human auth) |

---

## 6. Risk register

| # | Risk | Why it is real | Mitigation | Trigger that fires it |
|---|------|----------------|------------|-----------------------|
| 1 | The data paths never reach Linux's speed | every studied Rust kernel is slower on I/O (`01`) | rings and fused domains from the start; the M2 gate decides per path | M2 gate misses |
| 2 | The CPU compositor misses its frame budget | no published number establishes that `vello_cpu` is fast enough (`09`) | benchmark at M0; the command stream lets the rasteriser be swapped | M0 benchmark |
| 3 | Bare-metal display drivers | nothing in Rust does vblank and colour (`10`) | the firmware framebuffer and virtio-gpu first; one Intel platform, not a range | M4 work package 4.3 overruns |
| 4 | `relibc`'s dynamic linker or the C++ runtime does not work on Soliton | the linker exists and works on Redox, but on one kernel only (`07`, L2h) | ADR-005's reversal clause: a musl port | M2 work package 2.2 |
| 5 | The apparatus outgrows the product | F's `xtask` is 40k lines in one file | the apparatus is budgeted at a fixed share of each milestone | a milestone's apparatus exceeds its share |
| 6 | Agents produce volume without containment | edos has no security model and untested UI; F has no product | negative suites and gates from M1; nothing merges on line count | a gate is proposed to be lowered |
| 7 | Dependencies churn: `winit` beta, Masonry's unreleased renderer, Vello "maturing" | (`09`) | own the widget engine; the command stream isolates the rasteriser; pin everything | a dependency's release changes an API |
| 8 | Nightly drift | every dormant project is pinned to a dead nightly | stable everywhere; nightly only inside `xtask` | a nightly-only feature is proposed |
| 9 | Bus factor | one owner | everything a stranger needs is in the repository; a one-page `AGENTS.md`; decisions with reversal conditions | — |
| 10 | Upstream rejects agent-written contributions | Redox bars them | carry patches downstream | — |
| 11 | The owner's calendar | the estimate has a 1.5× error bar either way | milestones with exit criteria; M1 re-baselines | M1 actuals |
| 12 | Scope creep — the browser | the largest single item in any OS | a non-goal of the first stable release; the application model leaves it open | — |

---

## 7. Decision points

| At | Decision | Default | Reversed by |
|----|----------|---------|-------------|
| end of M2 | isolation per data path | fused domains for storage and network | a path below 90 % of Linux |
| end of M2 | the C platform | `relibc` | its dynamic linker or the C++ runtime failing on Soliton |
| end of M4 | the GPU rung | Venus in virtual machines only | the spike's numbers |
| end of M4 | full self-hosting | proceed to M5 | the C/C++ platform exceeding its budget — cross-compile instead (R-APP-3, §3.4) |
| end of M4 | Wayland scope | Tier 1 + Tier 2 | its budget — then native-only for the shell |

---

## 8. The first thirty active days

A concrete start, in order. Each line ends where a command proves it.

1. **Days 1–3.** Python `tools/scripts/verify.py` (T0–T3 diff classifier) and thin `cargo xtask` exist: `mold` + `cargo-nextest` + `cargo-hakari` configured; `lint_no_shell.py` + the unsafe allow-list lint with negative fixtures; `xtask size` (`minimal ≤ 2 MiB`); a KVM VVFAT boot harness (`tools/scripts/vm.py`, `flock` slot-locked QMP) that fails today and passes on day 10.
2. **Days 3–6.** `tools/bench` + `gungraun` count harness + Python stats reporter record Linux on the reference machine and VM: boot, syscall, context switch, page fault, file copy, TCP throughput and latency, NVMe bandwidth, schbench tail. Default configuration first, then feature-matched. These numbers are the ruler for everything later.
3. **Days 5–9.** A frame-phase profiler with an allocation counter. Then whole-frame renderer benchmarks on the host: `vello_cpu`, `tiny-skia`, Skia's CPU rasteriser and Blend2D as the ceiling, on three scenes (text-heavy desktop, scrolling list, image grid) at three resolutions and three scale factors. Decide the CPU back end in writing, and record the first frame budgets.
4. **Days 6–14.** `sol-arch`: Limine entry, the firmware framebuffer, the frame's own boot log, serial; per-CPU storage; the timer. `sol-abi`: `kernel/abi/errors.toml` codegen for 8-byte `SolError`, initial `sol-diag` 32-byte ring + `.sol_diag` section, and the first twelve syscalls generated from one declaration.
5. **Days 10–16.** `sol-core`: the handle table, derivation, iterative revoke; ports; the first process; ranked `lockdep` + `heap-poison` in `debug`. `sol-mem`: frames. `sol-sched`: one queue, then stealing. Python GDB pretty-printers (`tools/scripts/gdb/soliton_gdb.py`) and `wedge-probe`.
6. **Days 14–20.** The ring, ported from F with `herd7` (< 2 s) + `loom` + `Miri` Tree Borrows instead of stress litmus alone. `sol-runtime` on top. A "hello" component started from a manifest by `soliton-boot`.
7. **Days 18–24.** `soliton-driver-bus-pci` and `soliton-driver-virtio`: console, then block and network on rings. Kernel-entry and copy counters on those paths, printed by a state tree.
8. **Days 22–27.** The negative suites + `no_skip.txt`: a process violates each rule in turn and is killed; a control that must not be refused; `lockdep` inversion self-test. Mutation features: `relaxed-submission`, `believed-header`, `unchecked-index`, each must turn a boot red.
9. **Days 24–30.** The simulator's first scenario — a driver killed under load — reproducing from its seed (and replayable under `rr`). The first claims recorded: IPC round trip, `sol-diag` emission cost, and scheduler tail against Linux, with distributions. Re-baseline M2–M5 from the actual days spent.

---

## 9. After the first stable release

In the order the owner is most likely to want them, each with the evidence that prices it:

| Item | Price | Notes |
|------|-------|-------|
| Wi-Fi and Bluetooth | a Linux-driver compatibility solution, multi-month | no healthy Rust drivers exist (`07`) |
| a web browser | the largest single item | Servo needs a C++ toolchain for SpiderMonkey — which M5 provides; a Linux personality is the alternative (`11`) |
| bare-metal GPU 3D | 60–150 person-months even by hosting Linux's drivers | (`10`) |
| Linux binaries | a user-space personality after Starnix | needs nothing in the kernel (`11`) |
| ARM64 | an architecture port behind `sol-arch` | cross-compilation of above-frame crates can start any time |
| touch | event types are reserved in the input model | — |
