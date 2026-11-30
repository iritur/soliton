# 15 — Comparison of the studied operating systems

| | |
|---|---|
| Status | v1 (2026-11-30) |
| Inputs | studies `01`–`07`, `10`, `11`; verification reports in `verify/` |
| Rule | every figure keeps the study it comes from and, through it, its evidence class; nothing here was measured by the Soliton project |

---

## 1. What is compared, and how

Six operating systems were studied with one rubric (four named by the owner — Asterinas, Fomos,
edos, Theseus — plus DragonOS, added later, and the owner's own research OS F). Five wider
surveys supply the context (`07`–`11`). The comparison answers three questions a reader of the
plan will ask:

1. **What did each project prove, and what did it fail to prove?** (§3, §4)
2. **Which project is best in class on each dimension?** (§5)
3. **What does that imply for a project built by one engineer with AI agents?** (§6, §7)

A caution that applies to the whole document: with two exceptions (Asterinas's own daily
benchmark site and the Theseus papers) none of the projects publishes numbers against a stated
methodology on stated hardware. "Faster" claims below are the projects' own unless a study
says otherwise.

---

## 2. One-page verdict

| | Asterinas | Fomos | edos | Theseus | F (owner's) |
|---|---|---|---|---|---|
| **What it is** | Linux-ABI monolithic kernel in Rust, with a framework ("framekernel") that confines `unsafe` to one crate | A 13-day experiment in giving apps one explicit `Context` | One person's monolithic Rust kernel with a desktop, built through an AI-agent harness | Single-address-space, ring-0-only research OS; the reference for intralingual design | A research vehicle testing five bets about modern hardware; deliberately not a product |
| **Status (2026-11-30)** | active, v0.19.0 | dormant since 2023-09-03 | inactive since 2026-09-25 | dormant since 2024-09-22 | last commit 2026-10-04 |
| **Size (Rust lines)** | ~265k kernel | ~8k | 162k (kernel 80k) | 111k (kernel tree 79k) | ~305k own lines, of which the frame permitted to use `unsafe` is 110k |
| **Commits / authors** | 4,997 / 167 | 20 / 1 | 1,673 / 1 (80 active days) | 1,263 / (68 % one author) | 449 / 1 (≈5 weeks) |
| **Kernel model** | monolith; `#![deny(unsafe_code)]` in 33 of 64 kernel crate roots and no `unsafe` anywhere outside OSTD | none to speak of: apps in ring 0, one address space | monolith | library OS; one address space, no user mode | small kernel ("frame") + components over shared-memory rings |
| **Hardware isolation** | user/kernel + best-effort IOMMU | none | user/kernel only | none (one privilege level) | user/kernel + one IOMMU domain per component (VMware/QEMU only) |
| **Interface** | 245 Linux syscalls | `extern "C" fn _start(ctx: &mut Context)` | 124 Linux-shaped syscalls | none (function calls) | one SPSC ring per client, 8 door calls |
| **Drivers** | virtio (7 devices) + NVMe | virtio-gpu 2D, virtio-input | AHCI, NVMe, xHCI/HID/USB storage, e1000e, Intel HDA, virtio | IDE/PATA, PS/2, e1000/ixgbe/mlx5 | four virtio drivers at ring 3, a VT-d driver |
| **Storage** | ext2, exfat, overlayfs, virtiofs; no journaling FS | none | EFS (journaling, extent) | IDE + FAT | content-addressed generations (host models only) |
| **Networking** | smoltcp fork over virtio-net | none | in-kernel TCP/IP over e1000e | smoltcp 0.10 | none in the frame |
| **Graphics / UI** | DRM/KMS + simpledrm; Xorg without acceleration | full-frame virtio-gpu scanout, no compositor, bitmap font | kernel-mediated windows, CPU compositor with damage tracking, 6-widget toolkit | window manager + software compositor, 9×16 bitmap font | designed (scene graph, semantic layer); nothing above a text console runs |
| **Reliability** | a panic halts the kernel by default | a panic spins | supervisor init with restart backoff | unwinding on CPU exceptions (69 % of injected faults recovered) | place survives occupant; restart is a new spawn |
| **Toolchain** | nightly (22 features) | nightly, unpinned | nightly, forked `std` | nightly-2023-10-27, forked crates | pinned; stable features for above-frame code |
| **Licence** | MPL-2.0 | MIT | Apache-2.0 | MIT | Apache-2.0 OR MIT |
| **Best evidence produced** | open daily A/B data against Linux | none | before/after measurements for almost every optimisation | OSDI'20 measurements; honest negative results | an evidence *apparatus* (determinism, simulator, claims) — but no timing ever recorded |
| **Desktop suitability** | research demo | research demo | prototype | research demo | none (by design) |

DragonOS, added at the owner's request, in the same words (`05`):

| | DragonOS |
|---|---|
| **What it is** | a monolithic kernel in Rust that re-implements Linux's architecture so that Linux binaries run on it |
| **Status (2026-11-30)** | active; V0.4.0 (2025-12-22); 808 commits in 2026 after 20–92 per quarter in 2023–2025 |
| **Size (Rust lines)** | ~728k — kernel 568k, vendored about 131k |
| **Commits / authors** | 2,313 / founder 75 % |
| **Kernel model** | one crate of 25 modules; everything `pub`; no internal interfaces; no loadable modules |
| **Hardware isolation** | user/kernel |
| **Interface** | 280 live Linux syscall handlers registered through a link-section table |
| **Drivers** | virtio; no USB, GPU or audio |
| **Storage** | a vendored ext4 under a Linux-shaped VFS |
| **Networking** | a vendored `smoltcp` under a 92k-line Linux socket layer with conntrack and nftables |
| **Graphics / UI** | a framebuffer console and an in-kernel text UI |
| **Reliability** | the Linux process model; nothing beyond |
| **Toolchain** | upstream nightly, no fork; a stock Ubuntu userland |
| **Licence** | GPLv2 (kernel) |
| **Best evidence produced** | a public per-commit conformance dashboard: 6,192 gVisor syscall tests pass, 0 fail |
| **Desktop suitability** | none — no DRM, GPU, USB, audio, wireless or power management |

---

## 3. Dimension by dimension

Each row names the best-in-class project and what Soliton takes from it. The last column is a
pointer into the plan, not a justification; the justification is in the decision record.

| # | Dimension | Best in class, and why | What Soliton takes |
|---|-----------|------------------------|--------------------|
| D1 | Kernel model and trusted base | **Asterinas** for making the trusted base explicit (typed/untyped frames, `deny(unsafe_code)` everywhere else) — but the base is 50k lines and a panic halts the machine. **F** for the same discipline with a smaller rule set (three crates may use `unsafe`; per-CPU state; no locks). | `unsafe` forbidden outside an allow-listed kernel crate set, with the share **gated**; per-CPU state from the first allocation (ADR-001, ADR-002) |
| D2 | Execution | **edos** and **Redox** both reached EEVDF with per-CPU run queues in 2026; **Theseus** measured 0.35 µs context switches. Asterinas shows the failure mode: a 30× scheduler tail at 8 CPUs that nobody gated. | EEVDF fair class + real-time class with refusing admission; per-CPU queues; tail latency is a merge gate (ADR-007) |
| D3 | Memory | **Theseus** for the owning-resource types and 1.02 µs map/write/unmap; **Asterinas** for 0.098 µs page faults; all four lack huge pages, reclaim or both. | Memory objects with copy-on-write, owning handle types, huge pages first-class, per-component memory accounts (ADR-008) |
| D4 | IPC and ABI | **F** for a hardened ring protocol (no locks in shared memory, validate everything, epoch in the header); **Zircon** for rights as method masks and IDL-generated syscalls; **Redox** for 23 syscalls with no name resolution in the kernel. | Object-capability ABI generated from one definition; SPSC rings for every hot path (ADR-003, ADR-004) |
| D5 | Drivers and hardware | **edos** for breadth written in one year (AHCI, NVMe, xHCI/HID, e1000e, HDA); **Redox** for a decade of PC hardware; **Asterinas** for virtio + NVMe quality. None has a GPU or Wi-Fi. | Drivers as supervised components with one IOMMU domain each; port register-level code, not structure (ADR-009) |
| D6 | Storage | **edos** for the only journaling file system written in Rust this year that ships mkfs and fsck; **Redox** for RedoxFS (copy-on-write, encrypted, 11.5k lines) — with a durability gap found in study `07`. | RedoxFS after a pre-header flush barrier and power-cut tests; content-addressed system image (ADR-013) |
| D7 | Networking | All projects converge on **smoltcp**. Asterinas is 1.5–3.8× slower than Linux on virtio-net with a global lock. | smoltcp first, zero-copy rings between driver and stack, throughput gated against Linux (ADR-014) |
| D8 | Userland and app model | **Asterinas** runs an unmodified NixOS userland; **Redox** runs GCC 13 — which builds natively on Redox — CPython, nginx, OpenSSH and Git through relibc. | Rust `std` target on the Redox template; relibc as the POSIX layer; WebAssembly components for extensions (ADR-005, ADR-015) |
| D9 | Graphics and UI | **edos** for the only measured damage-tracking result (idle display traffic 263 MB/s → 0.085 MB/s); **F** for the only complete *design* (scene graph, fallback ladder, accessibility in the tree) — unbuilt. | Own retained widget engine on Vello/Parley/Taffy/AccessKit; scene-level compositor; damage-driven frames (ADR-010 … ADR-012, `19-ui-library.md`) |
| D10 | Reliability and evolution | **F** for "place survives its occupant"; **Hubris** for supervision as an ordinary task; **Theseus** for showing that in-place crate swapping is real but stale and unguaranteed. | Restart is a new spawn; no code loaded into a running kernel (ADR-002, ADR-016) |
| D11 | Tooling and verification | **F** for lints-as-policy, mutation features, hostile-peer fuzzing and claims with Linux baselines; **edos** for 21 guest suites under KVM and 36 post-mortems; **Asterinas** for five conformance suites with blocklists. | The F process apparatus in light form; edos-style boot CI from day one (ADR-020) |
| D12 | Performance evidence | **Asterinas** (daily, open, against Linux — on a weakened 1-vCPU baseline); **Theseus** (peer-reviewed). Everything else is anecdote. | Every efficiency budget is measured against Linux on the same machine (`16`, §5) |
| D13 | Maturity and maintenance | **Asterinas** (velocity, 167 authors), **Redox** (ten years) and **DragonOS** (active, but 75 % one author) are the only maintained projects. Three of the four projects the owner named are dormant or inactive. | Reuse means **forking**: every reused component is vendored, pinned and owned (ADR-020) |
| D14 | Modularity | **F** for compiled manifests and independently versioned components; **Redox** for Cargo-feature kernel configuration; **Theseus** for per-symbol dependency edges — and for why in-place swapping should not be the mechanism. **DragonOS** is the counter-example: one crate, everything `pub`, an abandoned configuration scheme. | Build-time kernel profiles exercised by every build + runtime component manager + versioned interfaces (ADR-002) |

---

## 4. Pros and cons, project by project

### 4.1 Asterinas (`01`)

**Pros**

1. The soundness argument is explicit and, where the study checked, implemented: typed versus untyped frames, `#![deny(unsafe_code)]` in most kernel crates and no `unsafe` in any of them, I/O allocators with sensitive ranges removed at boot, lock guards that are `!Send`.
2. Engineering discipline unmatched among the projects: 29 CI workflows, five third-party conformance suites with published blocklists, a machine-checked syscall-flag ledger, four boot protocols and SMP4 regression on every pull request.
3. Transparency: daily Linux-versus-Asterinas benchmark data published in the open, including results that undercut its own headline.
4. Real compatibility: a NixOS 26.05 userland with thirteen downstream patches — systemd, Xfce, Xorg, Firefox, Podman, nested QEMU; the Rust toolchain self-hosts.
5. It wins where a small kernel should win: boot 0.27 s against 0.82 s, page faults and fork/exec faster than the Linux baseline.
6. Vendor-neutral: MPL-2.0, no contributor agreement, published crates.

**Cons**

1. "On par with Linux" does not survive its own data: syscalls 1.4–1.7× slower, nginx 1.3–8×, iperf3 1.5–3.8×, file copy 12×, and a scheduler tail (schbench p99) 30× worse at 8 CPUs, every day.
2. No hardware isolation between kernel components; `PANIC_ON_OOPS = true` means one logic bug stops the machine. A fuzzer found 70 confirmed panics across Rust kernels in 2026.
3. Drivers are virtio and NVMe only, with a stated refusal ever to load Linux modules.
4. Storage: no journaling file system, 4 KiB-only mappings, no swap or reclaim.
5. Graphics: one simpledrm driver, Xorg without acceleration or page flips, no Wayland, no GPU, one GUI test in all of CI.
6. All headline benchmarks run on one vCPU against a deliberately weakened Linux; the benchmark alert does not block merges.
7. Nightly-only toolchain; documentation drift (the trusted base is 50k lines, the book says 10k).

**Lessons** (`01` §6.7): safe Rust does not stop logic bugs from halting a kernel — pair it with fault containment; gate multicore tail latency; benchmark against a default-configured baseline as well as a feature-matched one; fail closed when an IOMMU exists.

### 4.2 Fomos (`02`)

**Pros**

1. One genuinely good idea, cleanly shaped: the entire application ABI is a single explicit capability `Context` — version, time, log, framebuffer, allocator, store, input — so an app's authority is exactly what its Context holds.
2. An app is a re-entrant function carrying its own store, which makes "save and restart the app" a design question rather than an afterthought.
3. Forward compatibility by appending fields to a prefix-stable, versioned struct.
4. Apps are ordinary position-independent binaries built by Cargo with a custom target — no bespoke loader format.
5. It attracted wide attention (975 stars) to the idea that an OS can be small and legible.

**Cons**

1. It is a 13-day experiment: 20 commits, ~8k lines, none since September 2023.
2. Nothing the README promises exists in code: no sandboxing, no per-app contexts, no crash recovery, no quicksave, no persistence.
3. No privilege separation at all — apps run in ring 0 in one address space with no syscalls.
4. No storage, file system, network, SMP, compositor or window protocol; the display is a full-frame virtio-gpu scanout hard-coded to 1600×900.
5. No tests, no CI, an unpinned nightly; "fails to build" issues are unanswered.
6. One heap shared by kernel and apps; frames are never freed.

**Lesson**: a design idea is worth a paragraph, a design needs a measurement. Soliton keeps the capability-Context idea for its application model (ADR-015) and nothing else.

### 4.3 edos (`03`)

**Pros**

1. The best calibration point that exists for one engineer with AI agents: 162k lines, a bootable ISO, and 21 guest test suites under KVM in 13 months, on 80 active days.
2. Engineering hygiene well above the hobby median: documented `unsafe` under a deny lint, a machine-checked global lock order (53 ranks), a syscall fuzzer, in-kernel strace and a sampling profiler, 36 dated post-mortems, and an A/B measurement for almost every optimisation.
3. The only project studied that measured what damage tracking is worth: idle display traffic 263 MB/s → 0.085 MB/s, idle CPU 14 % → 0.36 %, composite p95 1,370 µs → 19 µs, terminal repaint per keystroke 544 µs → 23 µs.
4. A modern kernel core: EEVDF with per-thread slice requests, priority inheritance, demand paging, copy-on-write fork, a journaling extent file system with mkfs and fsck — and a scheduler whose p95 wake latency behind two CPU hogs is 11 µs for a thread that requests a short slice (about 1 ms at default settings).
5. Driver breadth written in a single year: AHCI, NVMe, xHCI with HID and USB storage, e1000e, Intel HDA, virtio.
6. A desktop that works end to end — terminal, file manager, editor, browser, SSH server, package manager — and boots to it in 0.85 s on four KVM cores.

**Cons**

1. No security boundary whatsoever: no permissions, no ASLR, KPTI or SMAP; any process can map the framebuffer and every window's pixels.
2. No GPU path and none planned: scalar per-pixel rasterisation, opaque blits, 1280×800 by default.
3. The window protocol is kernel-mediated shared memory with no synchronisation; the compositor polls the kernel twice per frame and paces with `thread::sleep`.
4. The toolkit is minimal: six widgets, box layouts, one bitmap-ish font without shaping, no accessibility, IME, HiDPI or drag-and-drop — and zero unit tests.
5. Userspace depends on a fork of `rust-lang/rust` on a pinned nightly; static binaries only.
6. Bus factor one, burst-driven, planning state outside the repository, two intermittent kernel hangs open, inactive for 66 days at the time of study.

**Lessons** (`03` §6): "draw nothing when nothing changed" beat every rasteriser optimisation; timer-based frame pacing is the root of jitter — a vsync or present-feedback event is the right primitive; a polling registry is not a protocol.

### 4.4 Theseus (`04`)

**Pros**

1. The reference realisation of intralingual design — the compiler, not the MMU, draws the safety boundary — with peer-reviewed measurements (OSDI 2020).
2. Resource ownership as linear types with `Drop` (`MappedPages`, `AllocatedPages`, `AllocatedFrames`): measurably competitive, 1.02 µs for map/write/unmap against Linux's 2.04 µs.
3. Type-state task handles: a non-`Clone` join handle whose drop reaps the task; an `!Send` exit handle minted once by the task itself.
4. Unwinding on CPU exceptions, not only Rust panics — rare, and honestly reported (69 % of injected faults).
5. A runtime linker that records per-symbol dependency edges from relocation entries — a general recipe for an updatable component graph.
6. Unusually honest documentation of its own weaknesses, including in its papers.

**Cons**

1. No isolation that matters: one privilege level, flat symbol namespaces, 362 `unsafe`-containing lines; any component can corrupt any other.
2. Total toolchain coupling: one object file per crate, hash-suffixed symbols, forked crates, a 2023 nightly; Rust's evolution breaks it.
3. The headline feature — live evolution by in-place crate swapping — has been untested for years, says "correctness not guaranteed", and its fault-triggered path rewrites every task's stack at unsafe constant offsets.
4. A 2017-vintage GUI: software compositor, 9×16 bitmap font, global locks, a spin-polling event loop; the project calls it in need of complete redesign.
5. IDE/PATA only, no USB, no AHCI or NVMe, no audio, no GPU; archiving user space in 2019–2020 narrowed the system for good.
6. Dormant: zero commits in 26 months; its author moved on.
7. Tests run only inside QEMU; no fuzzing, no sanitizers, no Miri.

**Lessons** (`04` §6): type systems do not prove resource uniqueness — verify the constructors of capability types once, then compose; safe references into DMA or MMIO memory are unsound — volatile accessors are the only safe API; coupling to compiler internals is a permanent tax.

### 4.5 DragonOS (`05`)

**Pros**

1. It runs a stock distribution — an unmodified Ubuntu 24.04 userland with glibc or musl — on a kernel written from scratch, and proves it in public: a per-commit conformance dashboard with 6,192 gVisor syscall tests passing and none failing.
2. An unusually complete cloud feature list for a community project: namespaces, cgroup v2, seccomp, eBPF, virtio-fs, vsock, balloon, kexec.
3. No toolchain fork: upstream nightly with `build-std` and JSON target specifications, and no custom `std`.
4. Engineering habits worth copying: link-section self-registration for syscalls and initcalls; self-tests compiled only into CI test kernels; a boot-callbacks trait; a deterministic `/etc` payload.
5. It is AI-agent-native — an `AGENTS.md`, agent skills, agent workflows — and its 2026 commit surge coincides with becoming so.

**Cons**

1. It is an architectural re-implementation of Linux rather than a contribution: one crate that holds the whole kernel, with no interface between subsystems — 6,076 `pub fn` against 2,592 `pub(crate)`, 155 `force_mut()` escape hatches and 158 `static mut` items. Its own `lib.rs` calls the type graph "one strongly-connected component".
2. Scalability ceilings are built in: per-CPU data capped at 16 CPUs, a 250 Hz tick, no load balancing or scheduling domains.
3. No performance evidence of any kind; the README's "≈10 % memory savings versus Linux" has no method, hardware or data; its ext4 glue module says in its first lines that it pays no attention to performance.
4. Nothing of a desktop exists above the syscall surface: no DRM, GPU, USB, audio, wireless or power management, no compositor or toolkit, and no real init — its service manager is dormant and not shipped.
5. Single-maintainer risk (75 % of commits are the founder's), a GPLv2 kernel whose "only" or "or later" status is not declared per file, a nightly toolchain with 17 unstable features.
6. A Kconfig-like configuration scheme was started, abandoned, and its code left in the tree.

**Lessons** (`05` §6): writing your own libc is a tar pit — about two years were lost before the project deleted its own and used the distribution's; a configuration system that is not exercised by every build rots; mirroring Linux forfeits Rust's ownership guarantees; measure before claiming.

### 4.6 F, the owner's research OS (`06`)

**Pros**

1. The most mature *process* apparatus of any project studied: 38 policy lints each with a fixture that must break it; mutation features that must turn the build red; RFCs that must state what would reverse them; a debt register of exit clauses that move and are never deleted; "a count may gate, a time may not."
2. Determinism as a property from the first commit — `(seed, commit)` reproduces a run — which makes a whole-system simulator, seed sweeps and "a finding is a command line" possible.
3. A hardened ring protocol with a written threat model: no locks in shared memory, every entry copied out and validated, an epoch in the header, `NEED_WAKEUP` suppression.
4. A capability model with a derivation tree in which a copy is a child, so revoke reaches every derivative.
5. Component lifecycle done right: compiled hashed manifests, a place that survives its occupant, restart as a new spawn, a typed state tree per component.
6. The fallback ladder for rendering — four rungs named ahead of need, refusal rather than silent degradation — is exactly the right answer to "GPU where available, fast CPU everywhere".

**Cons**

1. Nothing is measured. In five weeks it recorded no timing at all; its latency claims were refused because the required machine class was never available.
2. The design is ahead of the code in every product-facing area: no CPU scheduler, no renderer, no application, no UEFI path, never booted on bare metal.
3. Its own design document concludes "Do not build a general-purpose desktop OS."
4. The frame that was meant to be small is 110k lines — `kernel` 63k, `abi` 31k, `ring` 15k — all of it permitted to be `unsafe`, and its share is reported rather than gated.
5. Its litmus suite was shown not to catch the relaxed-ordering defect it guards.
6. The process costs are real: a 40k-line `xtask` in one file, 139 RFCs in five weeks.

**Lesson**: F supplies hypotheses and discipline; Soliton supplies the measurements and the product.

---

## 5. Measured numbers, side by side

Hardware and methodology differ per row; compare only within a row.

| Measurement | Project | Result | Reference system | Conditions | Source |
|-------------|---------|--------|------------------|-----------|--------|
| Boot to userspace | Asterinas | 0.27 s | Linux 0.82 s | 1-vCPU KVM, daily benchmark | `01` §3 |
| Boot to desktop | edos | 0.85 s | (was 3.6 s) | 4-core KVM, author's figure | `03` §3 |
| Context switch | Theseus | 0.35 µs | Linux 0.61 µs | Intel NUC i7, LMBench port | `04` (OSDI'20) |
| Map, write, unmap 4 KiB | Theseus | 1.02 µs | Linux 2.04 µs | same | `04` |
| IPC, 1-byte round trip | Theseus | 1.06 µs | Linux pipe 3.65 µs | same | `04` |
| IPC, cross-address-space | seL4 | ~1,339 cycles | — | i7-6700, fastpath, vendor | `11` |
| Page fault | Asterinas | 0.098 µs | Linux 0.127 µs | 1-vCPU KVM | `01` |
| Null syscall | Asterinas | 0.139 µs | Linux 0.087 µs | 1-vCPU KVM | `01` |
| Scheduler p99 at 8 CPUs | Asterinas | 100–185 ms | Linux 2.8–4.7 ms | schbench | `01` |
| Scheduler p95 wake latency | edos | 11 µs | about 1,008 µs at the default slice | two CPU hogs; the 11 µs thread requests a 250 µs slice; author's figure | `03`, verification E8 |
| Idle display traffic | edos | 0.085 MB/s | (was 263 MB/s) | author's figure | `03` |
| Composite p95 at idle | edos | 19 µs | (was 1,370 µs) | author's figure | `03` |
| File copy, ext2 | Asterinas | 107 MB/s | Linux 1,320 MB/s | 1-vCPU KVM | `01` |
| Block read, 1 MiB | edos | 983 / 996 MiB/s | — | AHCI / NVMe, author's figure | `03` |
| TCP throughput | Asterinas | 6.5 Gbit/s | Linux 9.5 Gbit/s | iperf3, virtio-net | `01` |
| 10G NIC throughput | Theseus | 19 Gbps | DPDK 20 Gbps | ixgbe, preprint | `04` |

Read every Asterinas row with its baseline in mind: that Linux is booted without transparent
huge pages, without PCID and with every virtio-net offload disabled, and has been since
August 2024 (`01`, verification A9). The ratios describe Asterinas against a handicapped
Linux. The other rows are their authors' own measurements on their own machines.

---

## 6. Calibration: what one engineer with agents can produce

| Data point | Rate | What it says |
|-----------|------|--------------|
| edos: 162k lines, 80 active days in 13 months | ~2k merged lines per active day, including a kernel, drivers, a file system, a TCP/IP stack and a desktop | Agents can produce a bootable, tested, broad system at a rate no solo developer matched before — but with zero unit tests in the UI layer and no security model |
| F: ~305k lines and 139 RFCs in about five weeks | extreme, with an apparatus that is itself ~100k lines | The same method produces discipline as readily as features; the cost is process volume that outgrows a single `main.rs` |
| Theseus: 111k lines in seven years, pre-agents | a research pace | The baseline for what "hand-written" means |
| Asterinas: 265k kernel lines in 4.5 years with 167 authors | a funded-team pace | Compatibility breadth (245 syscalls, NixOS userland) is a multi-person, multi-year item even with agents |
| DragonOS: 728k lines, 2,313 commits since 2022; 808 commits in 2026 after 20–92 per quarter in 2023–2025 | a community pace that tripled in the year it became agent-native | Agents raise a community project's rate too; none of that volume produced a measured number or an internal interface |

The plan's effort model (`21-roadmap.md` §2) uses the edos rate as its optimistic bound and
half of it as its realistic bound, and budgets the apparatus at a fixed share of every
milestone, because both edos and F show that measurement and containment are what get skipped
or overdone.

---

## 7. Convergence: what independent projects keep arriving at

Ideas that appear independently in three or more projects are treated as established practice
rather than as a choice to be re-argued:

| Idea | Where it appears |
|------|------------------|
| Capability handles with no ambient authority | Redox schemes, Hubris descriptors, Tock grants, F's derivation tree, Zircon, seL4, NOVA |
| Drivers as isolated servers behind a typed protocol | Redox, Hubris, F, Asterinas (framework components), Zircon |
| SPSC / submission-completion rings for bulk I/O | Linux io_uring, io_uring's relatives, F, Redox "ring buffers" (2026), virtio |
| `smoltcp` as the Rust TCP/IP stack | Asterinas, Theseus, Hermit, ArceOS, MOROS |
| virtio first | every project studied except Theseus and Fomos |
| EEVDF with per-CPU run queues | Linux 6.6, Redox (2026), edos |
| Per-CPU ownership instead of shared queues | Redox, Hermit, ArceOS, F |
| Tickless one-shot timers with deadline-ordered sleep queues | Hermit, Redox, F |
| Supervision and restart as data | Hubris, F, Redox (2026), edos, MINIX 3 |
| Copy-on-write with checksums in the file system | RedoxFS, F's generations, ZFS lineage |
| Damage tracking and "draw nothing when nothing changed" | edos (measured), SerenityOS, F (designed) |
| Unsafe code confined by workspace lint | F, Asterinas, edos |
| A shared `no_std` crate for every kernel/user boundary | edos, F (`abi`), Asterinas (`aster-rights`) |
| Agent-native development with a checked-in agent configuration | edos, F, DragonOS — and every one of them lacks a measured efficiency number except edos |
