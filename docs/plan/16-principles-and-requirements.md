# 16 — Principles and requirements

| | |
|---|---|
| Status | draft v1 (2026-11-30); budgets in §5 are replaced by measured values at M0 |
| Fixes | what "full-featured", "modular" and "as efficient as possible" mean for Soliton, in measurable terms |
| Owner decisions | 2026-11-30, four scoping rounds (recorded in `docs/research/00-methodology.md` §2) |

---

## 1. Product definition

**Soliton** is a greenfield, general-purpose desktop operating system written in Rust. It is
named after the *solitary wave*: a wave packet that keeps its shape and its speed over long
distances because dispersion and non-linearity cancel exactly. The name states the design
goal — *fast and stable at the same time* — and the engineering ideal behind it: a system in
which opposing pressures (safety against performance, isolation against communication,
generality against size) are balanced by construction rather than tuned afterwards.

Soliton targets x86_64 machines booted through UEFI and x86_64 virtual machines. Its kernel,
system services, native applications and UI framework are Rust. Its first stable release is
"full-featured" in the sense fixed by §3.

---

## 2. Design principles

The principles are ordered: when two conflict, the lower number yields to the higher one.

| # | Principle | What it rules out |
|---|-----------|-------------------|
| P1 | **Measured, not asserted.** Every performance claim is backed by a reproducible benchmark; any measured regression stops a change until the owner has seen the A/B evidence. | "Faster by design" arguments; micro-benchmarks standing in for end-to-end latency |
| P2 | **Least privilege by construction.** A component holds exactly the capabilities its manifest declares; there is no superuser and no ambient authority. | Setuid, global namespace lookups from sandboxed code, "trusted" drivers with kernel privilege |
| P3 | **Small trusted base.** The kernel contains only what cannot live elsewhere: scheduling, address spaces, capabilities, IPC, interrupts, IOMMU. Everything that can crash, crashes in user space and restarts. | File systems, networking stacks and drivers inside the kernel |
| P4 | **Ordinary Rust everywhere it can be.** The majority of the system is host-testable library code behind a thin hardware/OS abstraction; target-specific code is a small, audited surface. | Code that can only be exercised by booting a VM |
| P5 | **Reuse what is best; own what is core.** Proven components are taken as-is when their licence and quality qualify (criteria C3). The kernel ABI, the UI framework and the compositor are owned, because they *are* the product. | Not-invented-here rewrites; also: building a fourth text shaper because three exist |
| P6 | **One language for the system, many for extensions.** Rust is the system language; WebAssembly components are the extension language for third-party and untrusted code. | A C/C++ platform as the *primary* application ABI (it exists only for the toolchain, §3.4) |
| P7 | **Async by default.** Every kernel object is waitable; bulk data moves through shared memory; control moves through messages; nothing blocks a thread that can wait on a port. | One-thread-per-connection designs; blocking I/O on the UI or compositor thread |
| P8 | **The UI is a first-class subsystem, not a client.** Input, display, frame pacing and rendering are designed together with the kernel's latency classes and memory objects. | bolting a compositor onto a kernel that was never measured for frame latency |
| P9 | **State outlives code.** Services own their state through restart-safe mechanisms; code is replaced by restarting processes, never patched in place. | In-place code swapping; unsaved state lost on service restart |
| P10 | **Reproducible and reviewable.** Locked toolchain, vendored or pinned dependencies, licence allow-list, an audited `unsafe` allow-list, and a dependency graph that a machine checks. | Floating dependencies; `unsafe` outside the modules listed for audit |
| P11 | **Made for AI-agent development.** Crates are small, interfaces are written down before code, every crate runs its tests on a Linux host, and feedback loops are seconds long. A verification harness gates every change on evidence. | Monolithic crates; tests that need a full boot; conventions that live only in someone's head |
| P12 | **No feature without a test that fails when it is removed.** | Untested new functionality |
| P13 | **Composed, never edited into place.** Every part — kernel subsystem, driver, service, UI module — is a component with a written interface and declared dependencies; it is switched on or off, replaced or added through a profile or the component manager, never by editing another part's code. | `#ifdef` forests, components that reach into each other's internals, features that only exist if you patch the kernel |
| P14 | **Faster than the incumbent, or not claimed.** Efficiency is judged against Linux on the same hardware. An I/O path, a memory operation or a footprint figure is good only relative to that baseline; "different from Linux" has no value by itself. Where a technique is known to work and no good realization exists, Soliton builds it. | "Lean and fast" as an adjective; absolute numbers without a baseline; novelty as a goal |

P14 ranks with P1 — the two are the core the other principles yield to — and is numbered last
only to keep the references to P2–P13 stable.

---

## 3. Requirements

Requirement IDs are stable and are referenced by the roadmap (`21-roadmap.md`). Each
acceptance criterion is measurable on the reference configurations of §5.

### 3.1 Applications that define "full-featured" (owner decision, 2026-11-30)

| ID | Requirement | Acceptance criterion |
|----|-------------|----------------------|
| R-APP-1 | **Core desktop applications**, all native Rust and built with Soliton UI: terminal emulator, file manager, text editor, settings, calculator, image viewer, system monitor. | Each listed application opens, performs its core task and can be restarted by the supervisor without rebooting. A scripted UI test drives every application end to end on a VM. |
| R-APP-2 | **Media playback**: audio playback with per-application volume; video playback of H.264 1080p60 in software. | A 3-minute 1080p60 H.264 file plays with no dropped frame budget violation (≤ 1 % late frames) on the reference hardware; audio stays within ±5 ms of its deadline (measured by the audio service's late-callback counter). |
| R-APP-3 | **Developer tools running on Soliton itself**: the Rust toolchain (`rustc`, `cargo`, `std`), Git, a code editor. | `cargo build` of a "hello world" plus one dependency succeeds *on* Soliton, producing a runnable Soliton binary; `git clone` over SSH from a local server succeeds; the editor edits, builds and launches the same project. |

### 3.2 Application model (owner decision: Rust native + WebAssembly extensions)

| ID | Requirement | Acceptance criterion |
|----|-------------|----------------------|
| R-ABI-1 | Native applications are ordinary Rust programs statically linked against the Soliton runtime, described by a declarative manifest listing the capabilities they need. | An application that attempts an undeclared capability access is denied and the denial is logged with the manifest line that was violated. |
| R-ABI-2 | Third-party and untrusted code runs as WebAssembly components against published WIT interfaces (UI, storage, network), with no capability the host did not grant. | A malicious component in the test suite cannot read a file, open a socket, address another window or exceed its memory quota. |
| R-ABI-3 | No application can address another application's memory, windows or devices; all sharing is explicit (handles). | Verified by the kernel's capability tests and by a fuzzed IPC test suite with zero escapes. |

### 3.3 Platform requirements

| ID | Requirement | Acceptance criterion |
|----|-------------|----------------------|
| R-KER-1 | The kernel provides only: scheduling, address spaces and memory objects, capabilities and IPC, timers and clocks, interrupt and DMA binding (with IOMMU), and process control. | A dependency audit shows no file system, network stack or device driver in the kernel crate graph. |
| R-KER-2 | A crashed driver or service restarts without rebooting and without taking down its clients' state. | Fault-injection test: kill each driver and each core service 100 times; the system stays usable and recovers within 500 ms. |
| R-KER-3 | The system boots on UEFI bare metal (reference hardware, §5) and in QEMU/KVM. | Boot to an interactive shell on both; hardware database records what was tested. |
| R-DISP-1 | Frame pacing is refresh-rate independent (60–240 Hz) with per-monitor fractional scale factors (e.g. 1.25×, 1.5×, 2×). | On a 120 Hz and a 60 Hz display driven simultaneously, a moving window animates at the right rate on each; frames are due within ±0.5 ms of their target. |
| R-DISP-2 | Multi-monitor: independent mode sets, resolutions, scale factors, hot-plug and rearrangement. | Hot-plugging a display never restarts the compositor; windows migrate with correct scale and crisp text. |
| R-DISP-3 | HDR and wide-gamut: compositing in linear light with per-surface colour spaces, SDR-to-HDR tone mapping, and HDR metadata pass-through where the display path supports it. | A P3 and an sRGB image displayed side by side measure within ΔE < 2 of reference on a calibrated HDR display path; an HDR video file's metadata reaches the display. |
| R-NET-1 | Ethernet networking in VMs (virtio-net) and on bare metal (reference NICs), with TCP/UDP/DHCP/DNS and TLS. | `https` download from a local server at ≥ 1 Gbit/s in a VM; large transfers run at line rate for the reference NIC. |
| R-STOR-1 | A crash-safe, copy-on-write root file system with checksummed metadata; power loss never leaves an unmountable volume. | 1 000 power-cut simulations during a write workload; zero unmountable volumes, zero silent data corruptions detected on remount check. |
| R-STOR-2 | System software is a content-addressed image updated transactionally via signed `.solpkg` packages and zero-blit immutable generations (`ADR-023`); an update either completes or leaves the previous image intact, with O(1) rollback and live restart of changed non-kernel components. | Interrupted-update test at 50 different write-barrier points (`F A38` cut model); the system always boots to a usable state; non-kernel component updates apply without reboot. |
| R-DIAG-1 | Errors on the kernel/wire boundary are structured 8-byte `Copy` values (`SolError`, 6 closed domains + detail, cancellation as flag — `ADR-026`) generated from one catalogue; userland boundaries attach causal chains and source-span diagnostics without kernel allocation. | `size_of::<SolError>() == 8` const-asserted; zero allocations on error/log paths in kernel & components (lint + test); every error code maps to generated docs and a state-tree refusal counter. |
| R-DIAG-2 | Logging, warnings, info and spans (`sol-diag`) use lockless per-CPU binary rings with deferred ELF-interned formatting, drop counters and an NMI/panic emergency lane (`ADR-026`). | Zero kernel entries and zero allocations on steady-state logging; disabled check ≤ 2 ns, enabled record ≤ 50 ns on Ref Bare Metal A; offline GDB and `sol logs` decode identical output from one FXT journal. |
| R-SEC-1 | Boot integrity: firmware → bootloader → kernel → system image are verified at boot. | A single byte flipped anywhere in the chain prevents boot with a clear message. |
| R-SEC-2 | Every device DMA goes through an IOMMU on hardware that provides one. | Driver tests with a deliberately mis-programmed device cannot write outside its granted buffers (verified on Intel VT-d reference hardware). |
| R-SEC-3 | No superuser. Administrative actions require possession of a capability granted by the policy service after user authentication. | Test suite: no code path grants capabilities by user ID. |
| R-REL-1 | Supervision: every service and driver has a declared restart policy, watchdog and dependency. | The supervisor's tree is complete (no unsupervised service) — enforced by a build-time check over manifests. |

### 3.4 Consequence of R-APP-3 (self-hosting) — stated explicitly

`rustc` contains LLVM, which is C++. Self-hosting the toolchain therefore requires a C and
C++ platform library on Soliton (a libc, libc++/libc++abi/compiler-rt, and a linker), even
though applications themselves are Rust-native. The plan treats this as a separate, optional
workstream with two exits: (a) full self-hosting on Soliton, or (b) cross-compilation from a
Linux host if (a) proves out of proportion. The decision point is the end of M4 in `21-roadmap.md` (§7).
Nothing in the kernel ABI or application model depends on it.

### 3.5 UI framework requirements (detail in `19-ui-library.md`)

| ID | Requirement | Acceptance criterion |
|----|-------------|----------------------|
| R-UI-1 | GPU-accelerated rendering where a GPU path exists, a high-performance CPU path everywhere, through one renderer API. | The same application binary runs unmodified on both paths and produces pixel-identical output on the reference test scenes (tolerance: per-channel Δ ≤ 2 on 1 % of pixels). |
| R-UI-2 | Steady-state frames do not allocate; partial redraws are driven by damage regions. | Allocation counter in debug builds reports zero heap allocations for a frame with no visual change and ≤ 50 for a one-widget change. |
| R-UI-3 | Modern text: shaping with font fallback, bidirectional text, variable and colour fonts, subpixel positioning, per-monitor scale-aware rasterization. | Conformance corpus (Latin, Arabic, Hebrew, Devanagari, CJK, emoji) renders with no missing glyphs and caret navigation is correct in RTL text. |
| R-UI-4 | Layout engine supporting flexbox and grid with incremental relayout. | Relayout after a one-label text change touches < 5 % of the tree (instrumented counter). |
| R-UI-5 | Accessibility: every standard widget exposes name, role, state, value and actions to an accessibility bus; full keyboard operability. | A screen-reader test client can read and operate every standard widget; keyboard-only test drives all first-party applications. |
| R-UI-6 | Theming with compiled themes, hot reload, light/dark/high-contrast, full localization (ICU-grade plurals, dates, bidi). | Switching theme or locale at runtime updates every window without restart. |
| R-UI-7 | Input: keyboard (configurable layouts), pointer, scroll, drag-and-drop, IME composition, global shortcuts. | IME composition for Japanese and Chinese works in the text editor with candidate positioning. |

### 3.6 Modularity and extensibility (owner requirement, third scoping round, 2026-11-30)

| ID | Requirement | Acceptance criterion |
|----|-------------|----------------------|
| R-MOD-1 | **Build-time kernel profiles.** One declarative profile selects the implementation of each kernel subsystem (scheduler policy, frame allocator, IOMMU, …) and switches optional features on or off; an inconsistent set is rejected at build time with the reason. | At least three profiles — `minimal`, `desktop`, `debug` — are built and booted in CI on every change; an intentionally inconsistent profile fails the build with a named conflict. |
| R-MOD-2 | **Runtime components.** Any driver, service or shell module can be enabled, disabled, restarted or reconfigured at runtime, without rebuilding the kernel or rebooting; the component manager resolves the consequences (dependents stop first, restart after). | From a running desktop: disable the audio service, enable it again, install a new driver package and bind a device to it — no reboot, no kernel rebuild; each step is a scripted test. |
| R-MOD-3 | **Extension without core edits.** A new driver, file system, network stack, scheduler policy or UI module is added by adding one crate and one manifest, with zero edits elsewhere. | A CI job copies a sample extension of each kind into a clean checkout and builds and runs it. |
| R-MOD-4 | **Versioned interfaces.** Every interface that crosses a component boundary is defined in an IDL with an explicit version and is checked when components are bound together. | A component built against an incompatible interface version is refused at bind time with a diagnostic naming both versions. |
| R-MOD-5 | **Priority order** (owner decision): drivers and devices first, then UI and shell modules; other kinds of parts follow. | Reflected in the milestone order of `21-roadmap.md`. |
| R-MOD-6 | **Code in the running kernel.** Decided from the research (ADR-002): none. The kernel that boots is the kernel that was built and signed; a kernel profile changes by reboot, a component by restart. | Mutation and negative boots confirm that the kernel has no load path. |

### 3.7 Efficiency (owner directive, fourth scoping round, 2026-11-30)

The directive: Soliton must be as efficient as possible — fastest I/O, fastest memory
management, smallest memory footprint — and must not be merely "something different from
Linux". Where a technique is known to work and no good realization exists, Soliton builds it.

| ID | Requirement | Acceptance criterion |
|----|-------------|----------------------|
| R-EFF-1 | **The baseline is Linux on the same machine**, in its default configuration and in a feature-matched one; both are recorded. | `tools/bench` holds both baselines for every metric in §5 before any budget is evaluated. |
| R-EFF-2 | **Data paths**: block read and write, file copy, TCP and UDP throughput and p99 latency. | ≥ 90 % of Linux at the end of M2; every path still below 100 % at the first stable release carries a written decision in the technique ledger. |
| R-EFF-3 | **Tail**: scheduler p99 and I/O p99 under load on eight cores. | within 1.5× Linux; a merge that worsens either is not merged. |
| R-EFF-4 | **No boundary and no copy on a hot path**: a frame, a packet and a block request in flight. | kernel-entry and copy counters read zero on the steady-state paths; the counters are published in a state tree. |
| R-EFF-5 | **Footprint**: kernel image and resident heap; system at idle. | kernel ≤ 2 MiB resident on the `minimal` profile; system at idle ≤ 256 MiB; both measured, not estimated. |
| R-EFF-6 | **Nothing at idle**: no frame, no packet, no wake-up beyond timer slack. | idle counters read zero over a ten-minute idle period on the reference hardware. |
| R-EFF-7 | **Every technique is accounted for.** For each technique in the efficiency ledger (`docs/research/12`–`14`): adopt an existing realization, build it in Soliton, or reject it with the reason. | the ledger has no empty row at M2, M3 and M5. |

---

## 4. Explicit non-goals for the first stable release

A non-goal here is a scheduling decision, not a judgement that the capability is unwanted.

| Non-goal | Stance |
|----------|--------|
| Web browser | Not in the first stable release (owner decision, 2026-11-30). The application model leaves the door open; `21` records the options for later. |
| Wi-Fi and Bluetooth on bare metal | Ethernet first; wireless later. There are no healthy Rust Wi-Fi drivers; any wireless story implies a Linux-driver compatibility solution. |
| Touch input | Mouse and keyboard only; the input model reserves the event types. |
| GPU 3D / games | The GPU abstraction is designed for it; native 3D drivers are out of scope. |
| Unmodified Linux binaries | No Linux ABI compatibility tier in the kernel. Re-evaluated only if a need cannot be met natively. |
| X11 / Wayland compatibility | Not required as such. The compositor speaks the Wayland wire (ADR-010) so that existing toolkits run unmodified; X11 itself is not supported. |
| ARM64, RISC-V | Architecture-specific code is isolated behind an interface, nothing more. |
| Multi-seat, servers, mobile | Out of scope. |

---

## 5. Reference configurations and initial budgets

Budgets are *initial targets*; M0 of the roadmap replaces them with measured values before
any performance-sensitive decision is frozen (principle P1). Every budget is also expressed
as a **ratio to Linux** on the same configuration, measured at M0; where an absolute target
and the ratio disagree, the ratio governs (principle P14).

| Configuration | Definition |
|---------------|------------|
| **VM — QEMU/KVM (automated & AI)** | QEMU/KVM, 4 vCPUs (x86-64-v3), 4 GB RAM, OVMF, `virtio-blk` / `virtio-net` / `virtio-gpu` / `virtio-input`, QMP + `flock` slot lock, 1920×1080. **All automated CI and AI-driven tests run here.** |
| **VM — VMware (human interactive)** | VMware Workstation/Player, UEFI firmware, 4 vCPUs, 4 GB RAM, UEFI GOP framebuffer, `e1000e`, AHCI/NVMe, PS/2 + USB HID, booted from `.vmdk`/`.iso`. **Owner's personal human-detected interactive tests; never automated in CI/AI.** |
| **Bare metal A** (desktop) | 4-core/8-thread x86-64-v3 CPU ≥ 3 GHz, 16 GB RAM, Intel or AMD integrated graphics with DisplayPort, 2560×1440@120 Hz primary + 1920×1080@60 Hz secondary, NVMe, Ethernet (Intel or Realtek) |
| **Bare metal B** (laptop, Ethernet-docked) | same class; used to validate power management and sleep |

| Budget (initial target) | VM | Bare metal A |
|------------------------|----|--------------|
| Boot: firmware handoff → interactive shell | ≤ 1.0 s | ≤ 2.0 s |
| IPC round trip, small message, cross-process | ≤ 2 µs | ≤ 1 µs |
| Thread context switch, same process | ≤ 0.7 µs | ≤ 0.4 µs |
| Kernel operation on a handle (no contention) | ≤ 150 ns | ≤ 80 ns |
| Compositor: full redraw 2560×1440, CPU path — a 60 Hz frame; a 120 Hz frame never redraws in full. Unproven: a single full-screen copy is 12–22 ms of single-core time (`19` §9) | — | ≤ 16 ms on one core |
| Compositor: frame work at 120 Hz with ≤ 5 % damage, p95 | ≤ 6 ms | ≤ 4 ms |
| Compositor: steady state (≤ 5 % damage), CPU path | ≤ 1.5 ms | ≤ 0.8 ms |
| Input → photon latency added by the compositor | ≤ 1 frame + 4 ms | ≤ 1 frame + 2 ms |
| Frame deadline jitter at 120 Hz | n/a | ≤ 0.5 ms |
| Application launch (terminal) to first frame | ≤ 150 ms | ≤ 100 ms |
| Idle: total CPU used by the system | ≤ 1 % of one core | ≤ 1 % of one core |
| Idle: resident memory of kernel + services | ≤ 256 MB | ≤ 256 MB |

---

## 6. Quality gates (apply to every change, enforced by the harness)

| Gate | Rule |
|------|------|
| Safety | `#![forbid(unsafe_code)]` everywhere except crates on the audited allow-list; every `unsafe` block carries a safety comment (`clippy::undocumented_unsafe_blocks` = deny); kernel `minimal` resident image ≤ 2 MiB (`xtask size`). |
| Structure | A machine-checked layer graph: dependencies point downward only; violations fail the build. Zero shell scripts (`*.sh`, `shell=True`, `os.system` — ADR-025): all dev scripting is Python 3 (`tools/scripts/`). |
| Tests | Every new behaviour ships with a test that fails when it is removed; every parser of untrusted input has a fuzz target that runs continuously; guest test runs enforce `no_skip.txt` (zero silent skips); checks run on the strict T0–T5 tier schedule (`22-dev-workflow.md`, ADR-024), with T3 always re-run on the merged tree. |
| Performance | Deterministic instruction and allocation counts (`gungraun`, kernel counters) gate every PR on any host; wall-clock regressions against dual Linux baselines on named hosts stop merges pending owner A/B review (ADR-019). |
| Licence | `cargo deny` (split: `bans licenses sources` hard-gating, `advisories` warning in T2 / gating in T3–T4) + `cargo vet` on lock changes; allow-list compatible with `MIT OR Apache-2.0`; GPL code only in separately built, process-isolated components. |
| Reproducibility | Locked toolchain and dependencies; the system image and `.solpkg` artefacts build twice byte-identically across different paths (gate activated at M3). |
