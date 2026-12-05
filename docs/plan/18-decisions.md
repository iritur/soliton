# 18 — Decision records

| | |
|---|---|
| Status | v1 (2026-11-30). Each record is *accepted*; where a record depends on a measurement, the dependency is written into its reversal condition |
| Form | context → options with scores → decision → consequences → **what would reverse this** (the section that matters, after F's RFCs, study `06` P05) |
| Scoring | 1–5 on the criteria of `docs/research/00-methodology.md` §5: C1 correctness & safety ×0.20, C2 delivery velocity ×0.15, C3 reuse & licence ×0.10, C4 performance ×0.25, C5 future-proofness ×0.15, C6 delivery risk ×0.10, C7 operability ×0.05. An option scoring 1 on C1 or C6 cannot win on the total. |

Every score cites the study that justifies it. Scores are engineering judgements over
evidence, not measurements; the measurements that would make them firmer are listed in
`21-roadmap.md`.

---

## ADR-001 — Kernel structure: a small capability kernel with components whose isolation is a declared profile

**Context.** Four structures exist among the projects studied: everything in one address space
with the compiler as the boundary (Theseus, F); a monolith whose components are isolated by
`#![deny(unsafe_code)]` (Asterinas, edos); a microkernel with every service a separate process
(Redox); and Zircon's capability kernel with drivers in user-space hosts. The evidence against
the first two is that a single logic bug halts the machine — Asterinas ships
`PANIC_ON_OOPS = true` and Theseus has one privilege level (`01`, `04`). The evidence against
the third, taken to the extreme, is cost: NOVA was dropped as Sculpt OS's default kernel over
scheduling and kernel-memory deficiencies (`11`), and Redox carries a lattice of locks with
deadlock fixes in 2026 (`07`). The evidence for the fourth is that it is the only structure
deployed at product scale.

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Weighted |
|--------|----|----|----|----|----|----|----|----------|
| A. Single address space, language boundary (F bet 01, Theseus) | 3 | 4 | 3 | 4 | 2 | 3 | 3 | 3.25 |
| B. Monolith with components inside the kernel (Asterinas, edos) | 3 | 4 | 4 | 3 | 3 | 3 | 3 | 3.25 |
| C. Pure microkernel, every service separate | 5 | 2 | 3 | 2 | 4 | 3 | 3 | 3.15 |
| **D. Capability kernel + components with isolation profiles + rings** | 4 | 4 | 4 | 4 | 5 | 4 | 4 | **4.15** |

**Decision.** D. The kernel contains scheduling, address spaces, capabilities, IPC, interrupts,
DMA and nothing else (`17-architecture.md` §3.1). Every other part is a component with a
declared isolation profile — `frame`, `fused`, `isolated` or `sandboxed` — so that the same
component can be measured alone and fused (§4.2).

**Consequences.** The kernel stays small enough to gate its size and its `unsafe` share. The
price is that the team must design component protocols before the first driver, and that two
configurations (fused and isolated) must be tested for each component. It gains: a driver crash
is a restart; untrusted applications and WebAssembly have a real boundary; and performance is
a measured decision per path rather than an architectural bet.

**What would reverse this.** If, at the end of M3, the storage or the network path cannot
reach 90 % of Linux on the reference machine even with its components fused into one domain,
that path moves into the kernel as a *profile* option, recorded as a deviation with its own
reversal condition. A reversal of the whole decision would require the capability model to
prove unable to express a device class that bare metal needs.

---

## ADR-002 — Modularity: build-time kernel profiles, a runtime component manager, versioned interfaces — and no code loaded into the running kernel

**Context.** The owner requires that parts be switchable on and off and extendable, with
drivers and UI modules first, and asked for the question of loadable kernel code to be decided
from the research. Three precedents exist. Linux-style loadable modules need a frozen
kernel-internal ABI. Theseus swaps crates in place by copying `.data`/`.bss` and rewriting
dependents' relocations; the study found it pinned to `nightly-2023-10-27`, documented
"correctness not guaranteed", and untested for years, and its verification found that the
fault-triggered path rewrites every task's stack at unsafe constant offsets (`04`,
verification T6). Asterinas refuses modules
outright (`01`). Redox configures its kernel with Cargo features; F composes the system from
compiled manifests and changes the kernel only by a generation swap (`06`, `07`). DragonOS
has no loadable modules either (`init_module` is a stub), gates its one crate with 12 Cargo
features, and started and abandoned a Kconfig-like scheme whose code is still in the tree
(`05`).

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Weighted |
|--------|----|----|----|----|----|----|----|----------|
| **A. Profiles + components + versioned interfaces** | 5 | 4 | 4 | 5 | 5 | 4 | 4 | **4.60** |
| B. A, plus loadable kernel modules | 2 | 2 | 2 | 3 | 3 | 2 | 2 | 2.40 |
| C. A, plus in-place crate swapping | 2 | 1 | 1 | 4 | 2 | 1 | 1 | 2.10 |

**Decision.** A, on three levels:

1. **Kernel profile (build time).** One declarative file per profile selects each kernel
   subsystem's implementation and switches features; the validator refuses an inconsistent set
   (R-MOD-1). `minimal`, `desktop` and `debug` are built and booted in CI on every change.
2. **Component manager (runtime).** Drivers, services and shell modules are components with
   manifests: enabled, disabled, restarted, reconfigured or added at runtime, without
   rebuilding the kernel (R-MOD-2).
3. **Versioned interfaces.** Every boundary is an interface with a floor, a ceiling and
   features; components are bound only if they negotiate (R-MOD-3, R-MOD-4).

**Consequences.** The kernel's internal interfaces never have to be stable, which is what
keeps the kernel refactorable by agents — the opposite of DragonOS, where one crate holds
the whole kernel, `force_mut()` appears at 155 call sites, and `lib.rs` calls the type graph
"one strongly-connected component" (`05`).
Switching a kernel *profile* needs a reboot — warm reboot is a later work item, not an
assumption. An in-tree extension never edits another crate; a CI job proves it. A profile
mechanism rots unless every profile is exercised by every build (DragonOS's lesson), which is
why R-MOD-1 makes the three profiles a CI gate rather than a convenience.

**What would reverse this.** A driver demonstrated to need execution inside the kernel to
meet a hard real-time bound that a fused domain cannot meet — the remedy is a new fused
domain, not a module loader. Nothing found in the studies approaches that need.

---

## ADR-003 — Native interface: an object-capability ABI defined once and generated everywhere, with rights as per-type method masks

**Context.** Zircon's documentation still marks the generic `READ`/`WRITE` rights "to be
removed" while every object type carries a `ZX_DEFAULT_<TYPE>_RIGHTS` mask and rights can
only be reduced at duplication (`11`, verification R1). Zircon declares syscalls in
IDL with handle ownership in the signature; seL4 generates headers from XML. Redox routes
`openat` to whichever scheme owns the descriptor and resolves no names in the kernel. F's
capabilities derive and revoke over a tree in which a copy is a child (`06`).

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Weighted |
|--------|----|----|----|----|----|----|----|----------|
| A. POSIX-shaped syscalls in the kernel | 3 | 3 | 4 | 3 | 3 | 3 | 3 | 3.10 |
| **B. Object-capability ABI, generated from one definition** | 5 | 3 | 3 | 4 | 5 | 4 | 4 | **4.10** |
| C. Rings as the only interface, eight door calls (F) | 4 | 2 | 3 | 5 | 4 | 3 | 3 | 3.70 |

**Decision.** B, with rings as the hot-path complement (ADR-004). About 25 object types and
60–70 operations, declared once in `abi`; dispatcher, wrappers, handle ownership and the
reference table are generated from that declaration. No POSIX in the kernel: no global names,
no fork semantics, no integer signals, no `ioctl`.

**Consequences.** The ABI is explicit and auditable, and POSIX becomes a library (ADR-005).
The cost is a slightly larger kernel surface than Redox's 23 syscalls, paid back by not
having to encode object semantics through file operations.

**What would reverse this.** Nothing short of abandoning capability security; the ABI is
versioned by negotiation (F A19).

---

## ADR-004 — Hot paths use single-producer single-consumer rings with registered buffers; control uses messages

**Context.** F implemented and hardened a ring protocol (no lock in shared memory, copy-out
before validation, an epoch in the header, `NEED_WAKEUP` suppression, Release/Acquire with a
`SeqCst` fence) but never measured it (`06`). io_uring's gains are real where they are
measured and not automatic everywhere; container runtimes disable it over its attack surface
(`11`, `12`). Asterinas pays 1.4–1.7× per syscall and loses every data path (`01`).

**Decision.** F's ring rules are adopted as specified in `17-architecture.md` §3.4, with one
addition drawn from io_uring's history: **a ring operates only on handles its owner already
holds** — it is a transport, never a second namespace. Above it, an ordinary blocking and
asynchronous API.

**Consequences.** A steady-state frame, packet or block request crosses no boundary and copies
no bulk data (invariant I1). The rings need a weak-memory model check from the start, because
F's own litmus suite failed to catch the relaxed ordering it guards (`06`, A04).

**What would reverse this.** A ring path that measures worse than the message path on a
reference workload keeps both and defaults to the better one; the protocol itself is reversed
only by a defect the model check cannot reproduce.

---

## ADR-005 — Platform: a Rust `std` target on the Redox template, `relibc` as the POSIX layer, a dynamic linker, and no Linux ABI in the kernel

**Context.** Everything in the Rust GUI ecosystem presumes a Unix-shaped `std` (`09`).
`std` is the highest-leverage reuse decision: Redox reached Tier 2 with about 35 `cfg` sites
on the shared Unix layer; edos's own port is a fork of 63 files with about 2,850 added lines
(`03`, verification E9); Hermit's own layer is ~230 lines but cannot mix C and Rust (`08`).
`relibc` — MIT, 73k lines of Rust — already runs GCC 13 natively (GCC builds on Redox), CPython,
nginx, OpenSSH and Git, and has a dynamic linker, `dlopen`, descriptor passing, epoll and shared
memory (`07`, verification L2–L3). Self-hosting the Rust toolchain requires a C and C++ platform because LLVM is C++
(R-APP-3). Starnix shows a Linux ABI needs nothing from the kernel (`11`). DragonOS spent
about two years on its own C library before deleting it and using the distribution's (`05`):
Soliton ports an existing one and never writes a libc.

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Weighted |
|--------|----|----|----|----|----|----|----|----------|
| **A. `std` via the Unix layer + `relibc`** | 4 | 4 | 5 | 3 | 4 | 4 | 4 | **3.85** |
| B. `std` via the Unix layer + a C library port (musl) | 3 | 2 | 4 | 4 | 4 | 3 | 3 | 3.35 |
| C. Native `std` layer, no libc (Hermit) | 5 | 3 | 2 | 4 | 2 | 4 | 4 | 3.55 * |
| D. Linux ABI in the kernel (Asterinas) | 3 | 2 | 3 | 3 | 3 | 3 | 3 | 2.85 |

**Decision.** A. Target `x86_64-unknown-soliton`; `relibc` with a Soliton back end, including
its own dynamic linker for `dlopen` (GPU loaders, Mesa, the C/C++ toolchain); system programs
statically linked; a user-space Linux personality possible later and out of scope. The record
was provisional on whether `relibc` supports dynamic linking; the verification established
that it does (`07`, L2h), so the provisional mark is removed.

**Consequences.** Rust programs, POSIX programs and the C/C++ toolchain all target one
platform. Soliton maintains a fork of `rust-lang/rust` (`library/std`) and of `relibc` until
changes are upstreamed. Nothing in Soliton is written twice for dynamic linking: the linker
is `relibc`'s.

**What would reverse this.** If `relibc`'s dynamic linker or the C++ runtime does not work on
Soliton within the M3 budget, the C platform moves to option B while the `std` target stays.

---

## ADR-006 — Toolchain: pinned stable Rust for everything that builds on a host; nightly only where no stable path exists, isolated in `xtask`

**Context.** Stable Rust is sufficient for a kernel; `build-std`, JSON targets, `lang_items`
and the custom test framework are the remaining nightly needs (`08`). Every dormant project
studied is pinned to an old nightly (Fomos "fails to build" on an unpinned one, Theseus to
2023, edos to a forked `std`) (`02`–`04`). Hand-written entry points name an explicit ABI —
`"C"` or `"SysV"` — as practice, because the `Rust` ABI is not stable: it changed in 1.88
and again in 1.100 for small SIMD arguments (`x86_64-unknown-none`, being soft-float, is
unaffected by the latter — `08`, verification B2).

**Decision.** Pin stable in `rust-toolchain.toml`. Kernel crates build with `-Zbuild-std`
through `cargo xtask`, which owns the nightly pin. Every crate that can build and test on a
host does so on stable.

**Refinement (2026-12-01, when the owner asked whether to use `rust-nightly` for the latest
features or different Rust versions per system part).**

1. **Nightly `-Z` flags yes; unstable `#![feature(...)]` in source code NO.** As of Rust
   1.100 (verified in `08` §3.2), nearly every feature OS kernels historically needed nightly
   for is already **stable**: `#[unsafe(naked)]` (1.88), `Allocator` / `Box::new_in` /
   `Vec::new_in` (1.100), never type `!` (1.100), `core::error::Error` (1.81), `#[target_feature]`
   on safe functions (1.86), 128-bit `asm!` vector regs (1.99), `-Zub-checks` via
   `debug-assertions`, and Tier 2 `x86_64-unknown-none`. Because Rust ships stable every six
   weeks, staying on pinned stable loses at most six weeks on stabilized features while
   avoiding the bit-rot that trapped Theseus (`nightly-2023-10-27`), broke Fomos (issue #4),
   and taxes Asterinas (~22 `#![feature]`s) and DragonOS (17 `#![feature]`s). Source code
   across `kernel/`, `system/`, `ui/`, `apps/` and `tools/` therefore forbids `#![feature(...)]`
   by policy lint (any rare exception — e.g. `custom_test_frameworks` if ever used — requires
   an audited allow-list entry). Nightly is used strictly for **compiler/cargo `-Z` flags**
   that have no stable path (`-Zbuild-std`, `-Zjson-target-spec`, `Miri`, `debug-kasan`,
   `KCFI`, `CET`, `cargo-fuzz`, `-Zemit-stack-sizes`, opt-in Cranelift).
2. **Never split compiler versions across OS subsystems.** Putting `kernel/`, `system/`,
   `ui/` or `apps/` on different `rust-toolchain.toml` pins breaks single-workspace
   `Cargo.lock`, `cargo check --workspace`, `cargo-hakari`, `sccache` and `rust-analyzer`,
   diverges clippy/warning sets, and hits non-stable `"Rust"` ABI changes (1.88 and 1.100
   both changed it). One stable source contract governs the entire tree.
3. **Allowed boundary-isolated toolchain *roles* (never mixed in one build or link unit):**
   (a) workspace default pinned stable (`rust-toolchain.toml`, bumped on the 6-week train);
   (b) one repo-wide pinned nightly owned by `xtask` (`CARGO_TARGET_DIR=target/nightly`,
   bumped monthly in its own PR, zero `#![feature]` in source so bumps stay painless);
   (c) self-managed T4 verification toolchains (`Kani`, `Verus`) compiling the same stable
   source files; and (d) the M2+ `x86_64-unknown-soliton` `std` fork, rebased strictly onto
   **stable release tags** of `rust-lang/rust`, never floating nightly.

**What would reverse this.** A stabilisation that removes the remaining nightly `-Z` uses is
adopted, not resisted. A single `#![feature(...)]` may enter the allow-list only if it
delivers a measured efficiency or safety win impossible on stable Rust and is tracked for
removal on stabilisation.

---

## ADR-007 — Scheduling: per-CPU run queues, EEVDF by default, a refusing real-time class, capacity lent when idle — and tail latency as a merge gate

**Context.** Redox and edos both moved to EEVDF with per-CPU queues in 2026; Linux did in 6.6
(`03`, `07`). Asterinas keeps a CFS-style class and publishes a p99 request latency 30× Linux's
at 8 CPUs, ungated (`01`). edos measured a p95 wake latency of 11 µs behind two CPU hogs for
a thread that requests a 250 µs slice — and about 1 ms at the default slice (`03`,
verification E8): slice requests are mandatory for latency-sensitive work. F has no run queue
by design (`06`, A13) — right for a datapath proof, wrong for a desktop. seL4's scheduling-context kernel triples the cost of a signal
(`11`), so a scheduling-context split is not adopted.

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Weighted |
|--------|----|----|----|----|----|----|----|----------|
| A. CFS-style per-CPU (Asterinas) | 4 | 3 | 3 | 2 | 3 | 3 | 3 | 2.95 |
| **B. EEVDF per-CPU + refusing RT + background lending** | 4 | 3 | 4 | 4 | 4 | 4 | 4 | **3.85** |
| C. No run queue; cores allocated to runtimes (F) | 4 | 3 | 2 | 4 | 2 | 2 | 3 | 3.10 |

**Decision.** B. Work stealing between queues; kernel entries counted per bucket and
published; deadline carried in ring entries orders work inside the default class.

**What would reverse this.** A scheduling policy that beats EEVDF on Soliton's own tail-latency
and throughput gates on the reference machine replaces it — which is what a profile is for.

---

## ADR-008 — Memory: memory objects with copy-on-write, per-CPU frame caches, huge pages first-class, per-component accounts, user-space demand paging

**Context.** Theseus's owning-resource types measured 1.02 µs against Linux's 2.04 µs for
map/write/unmap (`04`); Asterinas faults a page in 0.098 µs against 0.127 µs (`01`). None of
the projects has huge pages, reclaim, or both (`01`, `04`). F buys every kernel object a
component causes from that component's own quota, so exhaustion is a local refusal (`06`,
A21). Theseus's papers report a frame-allocator bug that lived four years because linear
types cannot prove two handles disjoint (`04`).

**Decision.** Memory objects with copy-on-write, per-CPU frame caches over a buddy
allocator, per-component accounts and user-space demand paging — and, from study `13`: huge
pages by **utilisation-aware promotion rather than by default** (Linux's transparent huge
pages bloated Redis by 69 %, Ingens 0.8 %), a pure-Rust `sol-heap` whose chunk counters make
promotion a lookup rather than a page-table scan — starting from `rusty_alloc` or `rallocator`
if either proves adequate, otherwise from the mimalloc design (`13`, verification M7) — and
template processes measured before they become the default. The promotion policy is built in
Soliton: no general-purpose system ships it and nothing in Rust realises it. So is the heap's
cooperation with it; the allocator underneath it may be reused.

**What would reverse this.** Measurements on Soliton's own workloads that contradict the
defaults — for example a frame allocator that beats per-CPU caches plus buddy, or a
promotion policy that costs more in tail latency than it returns in page-table memory.

---

## ADR-009 — Drivers are components that declare the devices they bind, each with its own IOMMU domain

**Context.** The owner's first modularity priority. Drivers are the worst part of a kernel by
defect density, and no studied project has a GPU or Wi-Fi driver (`07`, `10`). F binds a
driver by manifest, never by scan order (A41), gives each component one IOMMU domain (A30),
and keeps the licence boundary equal to the isolation boundary (A33). Asterinas treats an
IOMMU initialisation failure as a warning (`01`).

**Decision.** A driver is one crate and one manifest. The device manager spawns it with the
device handle, its interrupts, a DMA mapping and a control channel; it publishes versioned
service endpoints on its place. IOMMU fails closed where the hardware has one. Register-level
code is ported from edos, Redox and Asterinas; the structure is Soliton's.

**What would reverse this.** A device class whose latency a user-space driver cannot meet —
handled per ADR-002's reversal clause.

---

## ADR-010 — Display protocol: the Wayland wire, implemented natively, with a native fast path for the shell

**Context.** The GUI survey found that core + xdg-shell + shared memory alone makes
`winit-wayland`, `softbuffer` and `vello_cpu` work with zero porting, that `wgpu` only knows
the standard surface extensions, and that smithay's protocol state machines (35k lines) are
reusable as-is (`09`). Redox's Orbital is the counter-example: a small custom protocol got
`winit` in 1,558 lines and no hardware acceleration years later. The costs are real: about 45
protocol modules in a full desktop, Linux-named extensions that encode DRM vocabulary, and XKB
on the wire — where the keymap library every Rust toolkit uses is the C `libxkbcommon`: there
is no C-free keyboard path in winit or smithay (`09`, verification G13).

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Weighted |
|--------|----|----|----|----|----|----|----|----------|
| A. Custom native protocol (Orbital) | 4 | 2 | 2 | 4 | 3 | 3 | 3 | 3.20 |
| **B. Wayland wire, native implementation + native shell path** | 3 | 4 | 5 | 3 | 4 | 3 | 4 | **3.55** |

**Decision.** B. wayland-rs's Rust backend over a capability-channel transport — selected
explicitly, because the toolkits' default features load the C `libwayland`; keymaps through
`libxkbcommon` on the C platform, or the `xkbcommon-rs` port if it proves adequate; smithay's
state machines unmodified; native renderer, allocator and output behind smithay's traits;
kernel buffers and sync objects with dmabuf and syncobj semantics; Soliton-specific behaviour
added as new versioned extensions. The shell talks to the compositor in process.

**What would reverse this.** If the Tier 1 and Tier 2 protocol set is not complete within its
M4 budget, the shell moves to the native path only and third-party clients get Tier 1 only.

---

## ADR-011 — GPU path: excellent CPU rendering first, Venus in virtual machines later, native display controllers on bare metal, no bare-metal 3D in the first stable release

**Context.** No hobby-scale project has written a hardware 3D kernel driver; the smallest
demonstrated DRM surface for a software-rendered desktop is 25 ioctls without vblank; a
real display driver is therefore on the critical path even if the CPU stays the compositor
(`10`). A custom `wgpu` backend is 10–20k lines and gains no CPU path (`09`). Bare-metal 3D
by hosting Linux's permissively licensed drivers is 60–150 person-months (`10`). A single
full-screen copy at 2560×1440 takes 12–22 ms of single-core time, so a 120 Hz frame must be
damage-limited whichever rung renders it (`14` §2, verification R14). All of Mesa — Asahi's driver included — is C (`10`,
verification C7), so the graphics stack needs the C platform of ADR-005 whichever rung is
chosen. Linux's virtio-gpu kernel driver and its Intel, AMD and nouveau drivers are MIT by
header (`10`, verification C2–C3), which keeps the hosting option open. The owner
deferred GPU 3D and games.

**Decision.** `vello_cpu` behind an in-house command-stream trait from the first frame; a
fallback ladder of four rungs that refuses rather than degrades silently (F A46), whose GPU
rung is `vello_gpu` — fragment shaders, no compute — once it has a benchmark;
virtio-gpu with Venus once the C platform exists; native modesetting, vblank and colour
pipelines for Intel, then AMD; no `wgpu` backend of our own.

**What would reverse this.** A Vulkan driver on Soliton that makes the Venus path unnecessary,
or a measurement showing the CPU compositor misses its frame budget at the reference
resolution — which changes the milestone order, not the ladder.

---

## ADR-012 — UI framework: an owned retained widget engine on Vello, Parley, Taffy and AccessKit

**Context.** The Rust ecosystem converged on one substrate — `winit`, `wgpu`, Parley, Taffy,
AccessKit, Vello, smithay, the Wayland wire (`09`). Iced has no accessibility code and one
maintainer; Slint's royalty-free licence forbids exposing its APIs, which rules it out as an
SDK; Masonry on `main` uses no Taffy and reaches Vello only through a git-pinned crate whose
sole release lacks current `wgpu` support, with
49 commits in six months (`09`).

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Weighted |
|--------|----|----|----|----|----|----|----|----------|
| A. Iced / libcosmic as the base | 3 | 4 | 4 | 3 | 3 | 2 | 3 | 3.15 |
| B. Slint | 4 | 4 | 1 | 4 | 4 | 2 | 3 | 3.45* |
| C. Masonry as a dependency | 4 | 3 | 4 | 3 | 3 | 2 | 3 | 3.20 |
| **D. Owned widget engine modelled on Masonry, stable foundations as dependencies** | 4 | 3 | 4 | 4 | 4 | 4 | 4 | **3.85** |

\* option B is excluded by C3 = 1 (licence), not by its total.

**Decision.** D. Detail in `19-ui-library.md`.

**What would reverse this.** Masonry stabilising on Taffy, a released renderer and a release
cadence above Soliton's own would turn the fork back into a dependency.

---

## ADR-013 — Storage: RedoxFS after a durability fix, a content-addressed system image, signed packages

**Context.** RedoxFS is 11.5k lines, copy-on-write, encrypted and checksummed, and already
runs on Linux behind a four-method disk interface — but it writes data blocks and the header
that points to them without a flush between, and its `fsync` is a no-op (`07`). edos's EFS is
the only journaling file system written in Rust this year that ships `mkfs` and `fsck` (`03`).
F proves a publish is a barrier sequence by cutting power at every write boundary (`06`,
A38). Its generations — a closed tree folding to one root hash — make an update a swap and a
rollback a selection (A34, A35).

**Decision.** RedoxFS, vendored, with the pre-header flush barrier and a power-cut model test;
a content-addressed, immutable system image with atomic switching; signed packages into the
content-addressed store. *(Amended 2026-12-01 by ADR-023: Redox's `pkgar` is kept as a
verification-first design reference only, not vendored code — `.solpkg` replaces it.)*

**What would reverse this.** RedoxFS failing its crash tests after the fix, in which case EFS
(`03`) is the fallback.

---

## ADR-014 — Networking: one network domain, `smoltcp` first behind a versioned interface, zero-copy rings to the driver

**Context.** `smoltcp` is the convergent choice of four independent projects and the only
healthy Rust stack found (`07`, `08`). Asterinas is 1.5–3.8× slower than Linux on virtio-net
with a global lock (`01`).

**Decision.** NIC driver, stack and socket service fused in one domain; `smoltcp` behind the
socket service's interface; a higher-performance Rust stack replaces it once one qualifies
(`12`).

**What would reverse this.** Nothing structural; the stack is a component.

---

## ADR-015 — Application model: native Rust processes with capability sandboxes, WebAssembly components for extensions, a powerbox for user grants, no superuser

**Context.** The owner chose Rust-native plus WebAssembly extensions. Fomos's one good idea is
that an application's whole interface is an explicit capability `Context` (`02`). F routes or
asks for authority and never makes it ambient, with a user-visible broker (`06`, A22).
Redox's `pkgar` and F's compiled manifests give component identity as a hash (`07`, `06`).

**Decision.** As the title says. `wasmtime` — upstream, not a fork — is the extension runtime;
interfaces are published in WIT; a component built against an incompatible version is refused
at bind time. Upstream `wasmtime` has an official `no_std` path (`15b`): the host implements a
small C-ABI platform header (thread-local get and set are mandatory; memory-mapping and trap
hooks are optional), and modules are compiled ahead of time, because the compilers need `std`.
Soliton compiles a component once, when its package is installed into the content-addressed
store, and loads the compiled artefact thereafter.

**What would reverse this.** None foreseen.

---

## ADR-016 — Reliability: a supervision tree, restart as a new spawn, state outlives code, copy-on-write checkpoints

**Context.** Hubris supervises from an ordinary task and stamps task identity with a
generation (`07`). F separates a place from its occupant so that a driver bug becomes a
restart (`06`, A25). Theseus shows in-place code replacement is real and unguaranteed (`04`).
Fomos's store-swapping never persisted anything (`02`).

**Decision.** As the title says. Code is replaced by restarting processes.

**What would reverse this.** A service whose restart cost is measured as unacceptable to the
user — addressed by in-place transfer of state through a fixed-width record window (F A40),
not by patching code.

---

## ADR-017 — Boot and platform baseline: UEFI, the Limine boot protocol, x86-64-v3, a signed chain

**Context.** F boots via Multiboot 1 and searches for ACPI in legacy windows, so its IOMMU
"never met real firmware, and under UEFI it cannot" (`06`, A67). The owner requires UEFI bare
metal and VMs.

**Decision.** Boot through UEFI with the Limine boot protocol; the kernel takes the memory
map, framebuffer, RSDP and EFI system table from the bootloader's reply, declared in-tree (the
protocol is a handful of linker-section markers; the third-party `limine` crate is not a
dependency). CPU baseline x86-64-v3 for code generation (AVX2, BMI, FMA — 2013 onward),
kernel code without floating point or SIMD in line with Asterinas. Firmware → bootloader →
kernel → system image verified at boot.

**What would reverse this.** Reference hardware older than x86-64-v3 — in which case the
baseline drops to v2 for the kernel and stays v3 for rendering.

---

## ADR-018 — Security posture: capabilities, IOMMU failing closed, mitigations adopted where their measured cost is recorded

**Context.** edos and Theseus have no boundary (`03`, `04`); Asterinas lacks seccomp,
io_uring, KASLR and treats IOMMU failure as a warning (`01`).

**Decision.** No superuser (R-SEC-3); IOMMU mandatory where present (R-SEC-2); signed boot
(R-SEC-1); WebAssembly for untrusted code; the mitigation list is decided per item against
the costs in the memory study (`13`).

**What would reverse this.** None.

---

## ADR-019 — Efficiency is measured against Linux on the same machine, and gates merges

**Context.** The owner's directive of 2026-11-30: Soliton must be as efficient as possible in
I/O, memory speed and footprint. Asterinas's benchmark alert does not block merges and its
baseline is weakened (one vCPU, and a Linux booted without transparent huge pages, without
PCID and with every virtio-net offload disabled — since August 2024; `01`, verification A9);
its own advice, adopted
here, is to report both a feature-matched and a default-configured Linux (`01`, lesson 6). F
specifies a machine class nobody has bought and has therefore never recorded a time (`06`).

**Decision.** Every efficiency budget in `16` §5 names Linux on the same machine as its
baseline, in default configuration and feature-matched; multicore tail latency and data-path
throughput are merge gates; kernel entries and copies are counted per path; a count may gate
on any machine, a time only on the named measurement machine.

**What would reverse this.** None.

---

## ADR-020 — Development apparatus: F's process in light form, from the first commit

**Context.** F's process is the strongest part of that project: policy lints with fixtures,
declared gaps as constants, RFCs with reversal conditions, mutation features, a hostile-peer
fuzzer where a hang is a count, seed sweeps whose findings are command lines, "a count may
gate, a time may not", hooks over instructions (`06`, P01–P24). Its cost is visible too: a
`xtask` whose main file is 40k lines, and 139 RFCs in five weeks. edos shows the other pole — fast, broad, and
untested exactly where it hurts (`03`).

**Decision.** Adopt: the determinism substrate from commit one (relaxed per F A17); lints as
policy with fixtures, starting with the eight that encode Soliton's invariants; declared gaps
as constants; decision records with reversal conditions and a lint for unpaid ones; a claims
registry with Linux baselines; mutation features; hostile-peer fuzzing of rings and channels;
a deterministic component simulator; `tests-hold` and `release-gate` hooks; evals for the agent
configuration; a one-page `AGENTS.md`. Adapt: the intent → spec → plan → diff → review →
claim route for anything larger than a one-line fix. Not adopted: the single-file `xtask`.

**Consequences / refinement (2026-12-01).** Detailed and refined by ADR-024 (strict T0–T5
verification tiers, diff blast-radius classifier, 2026 Rust OS instrument stack, and
`22-dev-workflow.md`) and ADR-025 (Python 3 for 100 % of dev scripting, zero `.sh` files,
thin Rust `xtask` capped at ~3,000 lines).

**What would reverse this.** None; the apparatus is trimmed by measurement if it exceeds its
budgeted share of a milestone (`21` §2).

---

## ADR-021 — Repository: six top-level directories, seven root files, one purpose per crate

**Context.** The owner asked for a logically transparent, short, maintainable structure and
dislikes clutter at the root.

**Decision.** `kernel/`, `system/`, `ui/`, `apps/`, `tools/`, `docs/`; root files `README.md`,
`AGENTS.md`, `Cargo.toml`, `Cargo.lock` (committed: the workspace builds binaries),
`rust-toolchain.toml`, `.gitignore`, `LICENSE-APACHE`, `LICENSE-MIT`. Tool configuration lives
under `tools/`. Every crate's stub states what it owns, what it must not do, and when it
arrives. The skeleton is 32 crates and compiles on a host with `cargo check --workspace`.

**Consequences / refinement (2026-12-03).** Crate and binary naming follows a strict two-prefix
rule enforced by `cargo xtask lint` (with negative fixtures): library crates (`kernel/*`,
`system/{runtime,component,heap}`, `ui/{render,text,layout,widgets,app,compositor}`, plus
planned libs such as `sol-diag` and `sol-pkg-format`) use **`sol-*`**; every runnable binary
(`system/drivers/*` as `soliton-driver-*`, `system/services/*`, `ui/shell`, `apps/*`, `tools/*`,
explicit `[[bin]]` targets such as `ui/compositor`'s `soliton-graphics`, and component manifest
`program` fields) uses **`soliton-*`**.

**What would reverse this.** A directory growing past about twelve entries is regrouped; the
root gains a file only when no directory can honestly hold it.

---

## ADR-022 — Configuration language: TOML wherever the machine reads, KDL where a human edits structure

**Context.** The owner likes KDL and asked whether it can serve everywhere — kernel
profiles, component manifests, packages, user settings — instead of TOML, JSON, XML and
friends, or whether TOML is better; parsing speed and standard flexibility were named as
the principal criteria. No published KDL-versus-TOML benchmark existed, so one was made
(study `16`): on the development host, with current crates, `kdl` 6.7.1 parses at
≈ 1.5 MB/s against `toml` 1.2.3's 25–36 MB/s — **14–20× slower**, tree and typed alike —
cross-checked on kdl-rs's own example file. `kdl` is not `no_std`, its serde layer is
experimental with sharp edges established by probe (no boolean keywords; a single
repeated node is not a sequence; properties and children merge under plain names; the
serializer refuses a `Vec` of structs in a field), its bus factor is one, and it carries
open DoS-class parser bugs (#177 exponential time on malformed input, #203 stack
overflow on deep nesting). TOML 1.1.0 was released 2025-12-18 with a 720-case conformance
suite, a `no_std` parser that Soliton's kernel could share, and mature schema tooling
(Taplo). KDL's strengths are real and decisive elsewhere: arbitrary nesting fits the
structures where TOML is weakest — the niri project declined a TOML switch for exactly
that reason — and its format-preserving editing suits hand-edited files.

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Weighted |
|--------|----|----|----|----|----|----|----|----------|
| **A. TOML machine-facing, KDL human-facing UI config, JSON generated only** | 4 | 4 | 4 | 4 | 4 | 4 | 4 | **4.00** |
| B. KDL everywhere | 3 | 3 | 3 | 2 | 3 | 3 | 3 | 2.90 |
| C. TOML everywhere | 4 | 4 | 4 | 4 | 4 | 4 | 3 | 3.85 |
| D. RON everywhere | 3 | 3 | 3 | 3 | 3 | 3 | 3 | 3.05 |

**Decision.** A. Every file the kernel, component manager, package manager or tools
parses is TOML (`kernel/profiles/*.toml`, component `manifest.toml`, package metadata,
`tools/*` configuration) — parsed at boot or per spawn, often machine-written, sometimes
package-shipped. KDL is the configuration language for what a person edits to shape
their desktop: shell modules, keybindings, window rules, panel layouts, per-application
settings — small files, parsed by UI components in their own sandboxed processes, so the
kdl-rs defects are containment problems for the supervisor rather than kernel problems.
JSON only as generated interchange. No YAML anywhere in Soliton's own formats (platform-mandated
YAML in third-party host tooling — GitHub Actions `.github/workflows/*.yml` and ZCode `.zcode/`
frontmatter/workflow headers — is the sole narrow carve-out).

**Refinement (2026-12-01, when the owner asked whether JSON should be the main format
given its measured speed).** JSON is the fastest of the three (typed 278 MB/s against
TOML's 32), and that speed matters only for bulk machine-written data — indexes and
caches scanned wholesale, never on the interactive path (a kernel profile parses in
~0.1 ms in TOML; a manifest in ~30 µs). Machine-written bulk indexes may therefore be
JSON, or a compact binary format where only Soliton reads them, or — preferably — the
pre-built index of the content-addressed store, which removes parsing from the query
path entirely. What JSON may never become is the hand-edited configuration format: it
has no comments by specification, no format-preserving editor exists for it, and the
flexible-JSON dialects (JSON5, JSONC) forfeit the standard-ness that would be JSON's
reason for being there. Strict JSON is a standard but inflexible; flexible JSON is
flexible but not a standard — the owner's two principal criteria cannot both be met by
JSON itself, while the split in this record meets them where each format is used.

**Consequences.** One TOML stack (`toml` 1.2 + `toml_edit` for format-preserving tool
edits) and one KDL stack (`kdl` 6.7) cover everything. Typed TOML is
`#[derive(Deserialize)]`; typed KDL needs the documented workarounds and is confined to
the UI layer. The kernel can adopt `toml_parser` (`no_std`) for profiles. KDL files gain
schema validation through Taplo-compatible means only once a KDL schema validator ships.

**What would reverse this.** `kdl-rs` closes #177 and #203, ships `no_std`, and reaches
within 2× of `toml` on the standing benchmark in `16-bench/` — then KDL may become the
default everywhere, and the benchmark is re-run before that is argued. The reverse — TOML
losing its conformance discipline or its maintainers — would freeze KDL's share where it
is.

---

## ADR-023 — Packaging and build system: `.solpkg` / `.solidx` / `.solgen`, `soliton-pkg` on `resolvo` + zero-blit `Pager` generations, and `soliton-forge`

**Context.** Study `17` audited Redox's `pkgar`/`pkgutils`/`cookbook` (MIT) and AerynOS's
`stone`/`moss`/`boulder` (`os-tools`, MPL-2.0) directly from source, alongside Alpine `apk`
v3 (GPL-2.0-only), `composefs`, Nix, `resolvo`, `pubgrub`, F's `generation` crate, and
RedoxFS. Neither candidate qualifies as code. `pkgar` has the right split-header Ed25519 +
BLAKE3 verification core, but its surrounding system has fixed 255-byte paths, `FILE`/
`SYMLINK`-only entries, LZMA2-only compression, non-atomic live `fs::rename` commits with
zero `fsync`, unsigned `repo.toml`, an unversioned dependency loop that panics on cycles,
and `upgrade()` downloads whole archives before diffing. AerynOS's `os-tools` has the right
separation of `Meta`/`Content`/`Index`/`Layout`, in-memory VFS conflict resolution,
two-scope triggers (`tx.d`/`sys.d`) and a clean 680-line rootless Linux namespace
`crates/container` — but `.stone` v1 carries **zero cryptographic signatures**, uses
**non-cryptographic `xxh3_128`** for CAS asset keys, lacks version constraints in its
dependency solver, uses YAML recipes (forbidden by ADR-022), and its own published
benchmark measures **5.6–8.3 s hot / 11.9–74.0 s cold** per single-package install (`nano`,
~231.7k entries re-blitted), while RedoxFS lacks both `FICLONE` and `RENAME_EXCHANGE`.

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Weighted |
|--------|----|----|----|----|----|----|----|----------|
| A. Adopt Redox `pkgar` + add repository format | 3 | 3 | 4 | 2 | 3 | 3 | 3 | 2.90 |
| B. Adopt AerynOS `stone`/`moss`/`boulder` | 2 | 2 | 4 | 2 | 3 | 2 | 3 | 2.35 |
| **C. Own `.solpkg`/`.solidx`/`.solgen` on `resolvo` + FastCDC/Seekable-Zstd + zero-blit `Pager` generations + `soliton-forge`** | 4 | 3 | 5 | 4 | 5 | 4 | 4 | **4.15** |

**Decision.** C, amending ADR-013 and `20-reuse-map.md`:

1. **Format (`sol-pkg-format`, MIT OR Apache-2.0).** `.solpkg`: 64-byte header →
   Zstd-compressed binary `Head` (splittable as `.solhead`: typed metadata, `R-MOD-4`
   interfaces, embedded compiled `#[repr(C)]` capability `Record` per F A26, full UTF-8
   `Layout`, `ChunkIndex`) → **Ed25519 signature block** (verify a few KiB before fetching
   data) → deduplicated **FastCDC** chunks (`fastcdc` 5.0, MIT) packed into **Seekable-Zstd**
   frames (`0x8F92EAB1` seek table) for single-stream installs *and* HTTP Range deltas.
   **BLAKE3** everywhere cryptographic. Repository index (`repo.solidx`) is a TUF-style
   signed compact binary index (per ADR-022's refinement).
2. **Manager (`soliton-pkg`, `system/services/pkg`, M4).** CDCL SAT solving via **`resolvo`**
   (BSD-3-Clause), modeling `R-MOD-4` versioned interfaces (`floor`/`ceiling`/`features`) as
   `VersionSetUnion` and hardware/optional companions (`install_if`) as
   `ConditionalRequirement`. Store chunks, compiled manifests and AOT `.cwasm` artefacts on
   RedoxFS. **Zero-blit activation** (`composefs` semantics natively in `soliton-storage`): the
   storage domain projects the active canonical `tree.solgen` (adapted from F's `generation`
   crate) directly via kernel `Pager` with BLAKE3 check on page-in — O(1) atomic pointer flip
   with barrier-sequenced power-cut tests (F A38, `R-STOR-2`). Non-kernel changes compute
   `generation::diff` and hot-restart only affected places live (`R-MOD-2`); kernel profile
   changes stage a signed Limine boot slot (`R-SEC-1`, `R-MOD-6`). Sandboxed, no-network
   transaction hooks compile/verify capability records, enforce licence-isolation (F A33) and
   IOMMU rules (`R-SEC-2`), verify unique device bindings (F A41), and AOT-compile `.wasm`
   components (`ADR-015`). Mark-and-sweep GC honours active, boot, pinned and live-supervisor
   roots.
3. **Builder (`soliton-forge`, `tools/forge`, M2–M5).** Declarative **TOML** `recipe.toml`
   (ADR-022) with explicit `host_deps`/`target_deps` split; adapts AerynOS `crates/container`
   (680 lines, MPL-2.0 — host build tool only, never linked into OS) for rootless hermetic
   Linux cross-builds (M0–M4) and Soliton's native capability sandbox for M5 self-hosting;
   enforces `SOURCE_DATE_EPOCH`, `--remap-path-prefix` and byte-identical double builds.

**Consequences.** Soliton avoids the 6–74 s blit storm, drops `pkgar` as a code dependency,
and closes signature, versioned-interface and Wasm AOT requirements in one unified format.
Estimated new glue is ~5–8k lines because solver, chunker, generation tree and Linux build
container are all reused.

**Refinement (2026-12-01, after auditing Elpe `pmeunier/elpe` & `elpe/elpe`, study `17` §5.1).**
Elpe's Rust backend (`pmeunier/elpe/Cargo.toml`) is `AGPL-3.0-or-later` and its OCaml
bytecode recipe VM + `.deb`/`elfedit` + gRPC split are rejected for Soliton. Five of Elpe's
mechanisms strengthen `soliton-pkg` and `soliton-forge` cleanly: (1) **dual input→output hash
pinning (`forge.outputs.lock`)** for early cutoff and incremental non-determinism detection;
(2) **CycloneDX SBOM** derived directly from `Cargo.lock`/`recipe.toml` plus optional
**ISO/IEC 18670 SWHID** source-tree archival fallback for dead upstream URLs; (3) **zero
arbitrary maintainer/install scripts** — users, service records and `/var` skeletons are
declarative build data only; (4) **ephemeral `sol pkg shell <pkgs...>`** via temporary
zero-blit `.solgen` overlays without mutating `refs/active`; and (5) **stage-0 QEMU
`-snapshot` double-build bootstrap** plus optional cgroup-v2 NUMA/L3 job placement for
parallel `soliton-forge` builds.

**What would reverse this.** If AerynOS ships a signed, cryptographic-CAS `stone` v2 with
SAT version constraints and zero-blit mounts — or if `soliton-storage` Pager projection cannot
match direct RedoxFS read throughput within 5 % at M4, forcing a materialized-generation
fallback.

---

## ADR-024 — Development environment and tiered verification workflow (T0–T5)

**Context.** Full OS verification (KVM boots, sanitizers, fuzzing, formal proofs, bare-metal
HIL, Linux A/B benchmarks) takes hours; running it on every edit stalls solo + AI-agent
velocity, while skipping it repeats edos's untested boundaries. Study `18` verified the 2026
Rust compiler (`75a3786a`: `x86_64-unknown-none` supports `SanitizerSet::KCFI | KERNELADDRESS`,
`-Zsanitizer=undefined` does not exist and is replaced by `-Zub-checks` via `debug-assertions`
on stable, Linux host supports RTSan `-Zsanitizer=realtime`), live crates.io tool versions,
and cross-OS practices (edos QMP/`wedge-probe`/`perf-kvm`/53-rank lockdep, DragonOS
`no_skip.txt`, Hubris `sizes.rs`/archive symbolization, Hermit `cargo-hack` & split
`cargo-deny`, Fuchsia CTF, `herd7` + `loom` closing F's weak-memory litmus gap, `kSTEP`
deterministic EEVDF testing, `gungraun` deterministic instruction-count gating, `Labgrid`
HIL).

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Weighted |
|--------|----|----|----|----|----|----|----|----------|
| A. Ad-hoc Cargo + manual QEMU | 2 | 4 | 4 | 3 | 3 | 3 | 2 | 2.95 |
| B. Monolithic full-suite PR gate (un-tiered) | 5 | 1 | 3 | 4 | 4 | 3 | 3 | 3.50 |
| **C. Six risk- & phase-tiered verification levels (T0–T5) + deterministic count gates** | 5 | 5 | 5 | 5 | 5 | 4 | 5 | **4.90** |

**Decision.** C, codified in [`22-dev-workflow.md`](22-dev-workflow.md):

* **Six strict tiers, cheapest signal first:** **T0 Inner Loop** (≤ 5 s, per edit), **T1
  Pre-Commit / Agent Step** (≤ 30 s, per logical commit), **T2 Change / PR Fast Gate**
  (1–3 min, blast-radius-scoped host tests, 9 lints + fixtures, `Miri`/`herd7`/`loom`/
  `gungraun`/UI goldens/`sim`, `minimal ≤ 2 MiB`), **T3 Merge / KVM Gate** (3–10 min,
  **always on the merged tree**: 3 profiles + invalid reject, `#[ktest]` + `no_skip.txt`,
  11 cap escapes + VT-d + control + lockdep inversion, zero-entry/copy counts, mutations red,
  KVM UI smoke), **T4 Nightly Deep** (1–6 h + loud alarm: `Kani`, `Verus` stats, `Miri
  --many-seeds`, `shuttle`/`RustMC`, 10k `sim` + 1,000 RedoxFS cuts + 100× driver kill +
  50 update cuts, 1–4 h fuzz + `10⁹` hostile-peer, `debug-kasan`, `cargo-mutants --in-diff`,
  coverage, `tools/bench` vs dual Linux baselines), **T5 Milestone / Release & HIL** (4–24 h,
  human-authorized: `Labgrid` + iPXE bare-metal HIL on Ref A & B, dual-path byte-identical
  image, CTF ABI compat, hardening cost table).
* **Automated diff blast-radius classifier** (`tools/scripts/verify.py`) and **M0–M5
  progressive activation schedule** so apparatus never outruns the product.
* **Count gates anywhere (`gungraun`, kernel counters, `xtask size`); wall-clock times only
  on named measurement hosts (Ref VM, Ref Bare Metal A/B).**

**Consequences.** Agents stay in a ≤ 5 s inner loop, commit in ≤ 30 s, and still cannot land
a security, correctness, footprint or performance regression on `main`. Every escaped bug
adds a permanent regression artefact (test, seed or fixture) in the same fix commit.

**What would reverse this.** If any tier routinely breaches its wall-clock budget on the
reference dev host, checks are re-sharded across tiers or accelerated — never silently
disabled (`no_skip.txt` + `tests-hold`).

---

## ADR-025 — Development scripting: Python 3 for all dev scripts, thin Rust for workspace tools, zero shell scripts

**Context.** The owner directed (2026-12-01): *"Use python for every development process
scripting. I do not like shell scripts. Concider lua usage if it's faster and more applicable
for our purposes. May be you know some other scripting language that is faster."* Study `19`
audited Python 3.14, Lua 5.5, LuaJIT, Lune (Luau v0.11.2), Bun 1.4, Nushell 0.117, Go/Zig/
Perl/Rhai/Starlark and compiled Rust (`cargo -Zscript` still unstable on Rust 1.100), and
measured the installed runtimes on this host (`docs/research/19-bench/` + survey probe):

* Startup (`noop`): Rust bin **0.79 ms**, Lua 5.5 **0.88 ms**, bare `python3 -I` **15–16 ms**
  (faster than warm `cargo xtask` at **25–37 ms**), sync stdlib Python **39–52 ms**,
  `asyncio` import **+78 ms** (`94 ms` total).
* Subprocess burst (50× `/usr/bin/true`): Rust **27.1 ms**, **Python 3.14 78.8 ms** (direct
  `posix_spawn`), **Lua 5.5 84.2 ms** — Lua is *slower* than Python because `os.execute` /
  `io.popen` invoke **`/bin/sh -c`** on every call (verified: `echo $0` → `sh`), violating the
  no-shell rule.
* Stdlib & OS-dev ecosystem: bare Lua 5.5 lacks argv-subprocess, directory walk, JSON, TOML
  and sockets; Lune v0.11.2 lacks Unix domain sockets in `@lune/net` (blocking QEMU QMP) and
  is pre-1.0; **GNU GDB 18.1 embeds Python 3.14 natively and has zero Lua**, so any
  non-Python scripting choice forces maintaining three languages instead of two. Meanwhile,
  CPU-bound loops belong in compiled Rust (**27× faster than Python, 7× faster than Lua** on
  50k quantiles).
* Dossier precedent: Asterinas carries 198 `.sh` files (9,046 LOC), DragonOS 9,540 LOC `.sh`,
  and F still leaked 7 `.sh` hook scripts despite a 40,433-line `xtask`.

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Weighted |
|--------|----|----|----|----|----|----|----|----------|
| **B. Python 3 for 100 % of dev scripting (`tools/scripts/` + hooks + GDB) + thin Rust (`xtask` ≤ ~3k LOC, `sim`, `bench`); ZERO `.sh`** | 4 | 5 | 5 | 4 | 5 | 4 | 5 | **4.45** |
| A. Python for everything + Rust only for `sim`/`bench`/ABI compiler | 3 | 5 | 5 | 4 | 4 | 4 | 5 | 4.10 |
| E. Pure Rust everywhere (`cargo -Zscript`) | 5 | 2 | 3 | 5 | 4 | 3 | 3 | 3.90 |
| D. Bun/TypeScript + Rust `xtask` | 4 | 3 | 2 | 4 | 3 | 2 | 2 | 3.20 |
| C2. Lune (Luau) + Rust `xtask` | 3 | 3 | 2 | 4 | 2 | 2 | 2 | 2.85 |
| F. Nushell + Rust `xtask` | 3 | 2 | 2 | 3 | 2 | 2 | 2 | 2.45 |
| C1. Bare Lua 5.5 / LuaJIT + Rust `xtask` | 2 | 2 | 1 | 4 | 2 | 2 | 2 | 2.40 |

**Decision.** B:

1. **Zero shell scripts anywhere.** No `*.sh`, `*.bash`, `*.zsh` or `#!/bin/*sh` files in the
   repository; CI YAML dispatches single-line Python or `cargo xtask` commands only —
   enforced by a policy lint with a negative fixture (`tools/scripts/lint_no_shell.py`).
2. **Python 3.12+ (`python3 -I`, stdlib-first) owns 100 % of dev scripting:** QEMU/KVM + QMP
   & `wedge-probe`, GDB pretty-printers, UEFI ESP/disk/ISO assembly, CI/tier driver
   (`verify.py`) and agent hooks, non-AST repo lints (TOML/no-shell/dir-size/claims),
   benchmark stats/reporting, fuzz triage and `Labgrid`/serial HIL. Third-party deps
   (`qemu.qmp`, `pyelftools`, `pyserial`, `scipy`) use PEP 723 `# /// script` headers +
   `uv run`. `shell=True` and `os.system` are forbidden (`ruff S602/S605`); **`asyncio` is
   forbidden in synchronous hooks and fast CLI scripts** (+78 ms measured). All scripts carry
   PEP 484 types (`ty`/`mypy`), `ruff` formatting, and unit tests.
3. **Thin Rust owns strictly Rust-coupled and CPU-bound tools:** `tools/xtask` (capped at
   ~3,000 LOC, modular: Cargo profile→feature + `-Zbuild-std`, `manifest.toml` → `sol-abi`
   compiler, `syn` AST lints, ELF `size` gate), `tools/sim`, `tools/bench`, `tools/forge`.

**Consequences.** Two languages total (Rust + Python), zero shell-quoting bugs, instant 0 ms
edit-run iteration on glue/VM/HIL scripts, native GDB integration, and native stdlib TOML +
JSON matching ADR-022.

**What would reverse this.** If `tools/xtask` exceeds ~3,000 LOC or slows M0/M1 iteration,
shift remaining orchestration to Python (Option A). If `cargo -Zscript` stabilizes with
< 50 ms edit-run including TOML/JSON/subprocess, non-GDB scripts may migrate optionally. A
Lua/Luau runtime would be reconsidered only after 1.0 stability, distro packaging, native
Unix domain sockets, and a measured Python bottleneck that cannot move to Rust.

---

## ADR-026 — Errors, warnings, info and diagnostics: 8-byte `SolError` + `sol-diag` deferred binary per-CPU rings + FXT journal + boundary `Report`

**Context.** Study `20` audited eleven OS trees (`iritur-f`, Asterinas, Redox, edos, Theseus,
DragonOS, Hubris, Zircon/Fuchsia, Linux) plus `defmt`, `tracing`, `thiserror` 2, `miette`,
`rootcause` and `exn`. Text-based kernel loggers format strings on hot paths or allocate/lock
(edos allocates a `String` per log entry; Redox and Theseus take mutexes). Binary rings
(Hubris `ringbuf!`, F's wait traces) stay lockless and heapless but drop narrative text,
timestamps and spans. Theseus's 383 `Result<_, &'static str>` occurrences across 115 kernel
files prove typed errors fail unless their call sites are *shorter* than `Err("...")`.
Asterinas (Nov 2026 commit `289f59fff`) deleted `return_errno_with_message!` in favour of a
doc-only `errno!(EINVAL, "msg")` macro to keep `Error` at 2 words.

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Weighted |
|--------|----|----|----|----|----|----|----|----------|
| A. `log` + `anyhow` | 2 | 5 | 4 | 2 | 2 | 4 | 2 | 2.85 |
| B. `tracing` + `thiserror` as-is everywhere | 3 | 4 | 4 | 3 | 4 | 4 | 4 | 3.55 |
| C. `defmt` as-is everywhere | 3 | 3 | 3 | 4 | 2 | 3 | 3 | 3.10 |
| D. Hubris `ringbuf!` style only | 4 | 3 | 3 | 4 | 3 | 3 | 4 | 3.55 |
| **E. Soliton unified two-tier (`SolError` + `sol-diag` + FXT + boundary `Report`/`miette`)** | 5 | 4 | 4 | 5 | 5 | 4 | 5 | **4.65** |

**Decision.** E — split costs along Soliton's existing kernel/boundary line:

1. **Tier 1 — `sol-abi::Error` (wire & kernel, `no_std`, zero alloc):** 8-byte `Copy`
   `SolError { domain: u8, flags: u8, code: u16, detail: u32 }` (const-asserted) adopting F
   A18's six closed domains (`AUTHORITY`, `ADMISSION`, `RESOURCE`, `PEER`, `ARGUMENT`,
   `DEVICE`) + kernel-only `INTERNAL = 0` (never crosses the wire); cancellation and
   shortfall remain completion flags, never errors. Single-source `kernel/abi/errors.toml`
   generates Rust constants, `.sol_diag` static metadata, `docs/errors.md` and `relibc`
   `STR_ERROR`. Call sites write `sol_err!(DOMAIN::CODE, detail = x, "doc-only msg")` —
   zero runtime string storage, `file:line` emitted into the diag ring instead of stored in
   `SolError`, keeping `Result<T, SolError>` at `T + 8`. `#[derive(SolErrorMap)]` generates
   service-boundary `From` impls and state-tree refusal counters (Hubris pattern).
2. **Tier 2 — `sol-diag` + `soliton-logs` (deferred binary logs & spans):** 1-line category
   declaration + concise `err!`/`warn!`/`info!`/`dbg!`/`trace!`/`span!` macros with
   structured fields. Emits fixed 32-byte `DiagRecord`s into lockless per-CPU SPSC rings
   (ADR-004 rules + explicit drop-count records + NMI/panic emergency lane, zero locks, zero
   allocations, zero target-side formatting). All format templates, field signatures,
   `file:line` and stable `SOL-Dxx-xxxx` codes live once in a non-loaded `.sol_diag` ELF
   section (`defmt`/Hubris interning, built in-house for multi-core/timestamps/spans/multi-image
   `dlopen`). Filtered by compile-time `max_level_*` + atomic per-category bitmask (design
   targets: ≤ 2 ns disabled, ≤ 50 ns enabled, ≤ 64 KiB kernel diag RAM).
3. **One stream, five consumers + boundary `Report`:** `soliton-logs` (isolated service)
   drains rings into an **FXT-shaped binary journal** (logs + spans + scheduler records);
   `sol logs` renders colored text / `--jsonl` / `--perfetto`; GDB Python decodes rings
   offline; every `err!` bumps its matching F A27 state-tree counter so claims, tests and
   humans read one truth. Above the kernel boundary, userland/CLI tools may use `thiserror` 2
   and a pointer-sized causal `Report` tree (`rootcause`/`exn` evaluated at M1), serialized
   across IPC only as compact TLV in registered buffers and rendered host/CLI-side with
   `miette` source spans (never linked into OS components).

**Consequences.** Short call sites that beat `Err("...")`, zero formatting or allocation on
hot paths, full post-mortem crash visibility without shipping strings in RAM, and rich
`miette`-grade diagnostics at user boundaries. Multi-image `.sol_diag` merging under
`dlopen` (keyed by image hash) is prototyped in M3.

**What would reverse this.** If real-hardware profiling shows the per-category atomic bitmask
exceeds 2 ns under L1 pressure on hot kernel paths, kernel-only jump-label/static-key
patching replaces the bitmask in the frame (text there is fixed). If `rootcause`'s MSRV or
unsafe internals fail audit, `sol-diag` uses a minimal in-house pointer-sized `Report`.

---

## ADR-027 — HiDPI supersampling (`render_scale`) and exact area downsampling on every downscaled draw

**Context.** On low-density (1×) or non-RGB-subpixel (QD-OLED, W-OLED, PenTile, BGR) panels,
rendering Wayland clients at `render_scale = 2.0` while keeping `output_scale = 1.0` (macOS
"looks like" scaling; Wayland `render_scale` pattern) yields crisp text and fine lines
without changing logical geometry, `wl_output.scale`, or `xdg-output` — only
`wp_fractional_scale_v1.preferred_scale` and `wl_surface.preferred_buffer_scale` change. The
owner decided to **keep the exact area downsample filter on every downscaled draw** (never
dropping to aliasing bilinear). Because Soliton ships a CPU compositor rung first (ADR-011)
and a GPU rung later, the non-integer downscale cost (e.g. `render_scale = 2.0` at
`output_scale = 1.5` → $r = 4/3$, up to $3\times 3 = 9$ source texels per destination pixel)
was measured directly on the development host (`i7-5500U`, `x86-64-v3`, `rustc 1.100.1`,
single core):

| Operation | 5 % damage @ 1440p (640×288) | Full 1080p | Full 1440p |
|---|---:|---:|---:|
| `1:1 memcpy` baseline | 0.045 ms | 0.816 ms | 1.532 ms |
| `2.0 → 1.0` exact 2×2 box (sRGB / linear LUT) | 0.735 / 1.561 ms | 8.36 / 17.66 ms | 14.93 / 31.36 ms |
| `2.0 → 1.5` (`4/3`) naive 2D 9-tap float | **7.432 ms** | 81.96 ms | **149.94 ms** |
| `2.0 → 1.5` (`4/3`) separable 2-pass Q15 (3+3 tap) | **2.657 ms** | 30.11 ms | **53.56 ms** |

In addition, a $2\times$ 2560×1440 pixel buffer occupies **59 MB** at 8/10-bit (4× the
14.75 MB 1× frame, 23 % of Soliton's 256 MB idle memory budget for one fullscreen window).

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Weighted |
|--------|----|----|----|----|----|----|----|----------|
| A. Bilinear-only scaling (no `render_scale`, no area filter) | 4 | 5 | 4 | 5 | 2 | 5 | 4 | 4.20 |
| B. Naive 2D area downsample everywhere, including first-party 2× offscreen buffers | 4 | 4 | 4 | 1 | 3 | 3 | 3 | 2.85 |
| **C. Opt-in `render_scale` + exact linear area filter on every downscaled Wayland draw (GPU 4-tap bilinear reduction; CPU damage-clipped separable AVX2) + first-party glyph-atlas supersampling (no 2× offscreen framebuffer)** | 4 | 4 | 4 | 4 | 5 | 4 | 4 | **4.15** |

*(Option C wins on C5 future-proofness and the owner's binding visual-quality decision while
preserving C4 = 4 via the scene/buffer split and separable/4-tap algorithms.)*

**Decision.** C:

1. **Protocol & KDL config (ADR-010, ADR-022).** Per-output `render-scale` defaults to
   `output_scale` (off unless set), validated to `output_scale ≤ render_scale ≤ 3.0`. Logical
   geometry, `wl_output.scale` (`ceil(output_scale)`) and `xdg-output` remain those of
   `output_scale`; only `wp_fractional_scale_v1.preferred_scale = round(render_scale * 120)`
   and `wl_surface.preferred_buffer_scale = ceil(render_scale)` reflect `render_scale`.
2. **Exact linear-light area filter on every downscaled Wayland buffer draw.**
   * **GPU rung (`vello_gpu`/Venus):** sample sRGB views so hardware converts sRGB → linear
     before blending; use the **1-tap bilinear** fast path at exact $r = 2.0$, the **4-tap
     bilinear reduction** (splitting each 3-texel 1D box overlap into 2 weighted bilinear
     samples) for all non-integer $1 < r \le 2$, and 4–9 bilinear taps (or mipmap pre-filter
     above $r > 4$) for larger ratios.
   * **CPU rung (`vello_cpu`):** strictly damage-clipped; exact $2\times 2$ AVX2 fast path at
     $r = 2.0$ and **separable 2-pass Q15 AVX2** (L1 row strip, $O(r)$ instead of $O(r^2)$)
     for all non-integer $r > 1$, parallelised across compositor tile workers. Never a naive
     2D float loop.
   * **Direct scanout:** downscaled surfaces bypass KMS direct scanout so fixed-function
     display scalers do not replace the exact area filter.
3. **First-party retained-scene apps ("scenes, not pixels", `19` §2).** Never allocate a
   $2\times$ offscreen framebuffer. `vello_cpu`/`vello_gpu` already rasterise vector paths with
   analytic coverage at `output_scale`; when `render_scale > output_scale`, `sol-render`'s
   glyph atlas supersamples glyphs once on cache miss and linear-area-downsamples them into
   the 1× device-pixel atlas at zero per-frame bandwidth or framebuffer-memory penalty.
4. **Telemetry.** The M0.3 frame-phase profiler tracks downscale time as its own phase so
   non-integer CPU costs stay visible and gated.

**Consequences.** Third-party Wayland clients get macOS-class supersampling on 1× and OLED
panels with zero layout shift and zero aliasing; first-party apps get the same text clarity
with zero 4× RAM/bandwidth penalty; GPU cost stays ~0.1–0.3 ms even at non-integer ratios,
while CPU cost is bounded to damage regions and exposed in telemetry.

**What would reverse this.** If explicit AVX2 + multi-threaded separable Q15 on Ref Bare
Metal A still exceeds the 4 ms 120 Hz p95 budget at 5 % damage under non-integer
`render_scale`, restrict non-integer `render_scale` on the CPU rung (allowing exact integer
$2\times$ on CPU and arbitrary fractional ratios on the GPU rung) rather than degrading the
area filter to bilinear.

---

## ADR-028 — Capability negative suite: ten named escapes and one control, host first and guest second, each pinned by a mutation

**Context.** The M1.3 exit criterion is "eleven negative boots: a process that tries each
escape is refused; mutation builds go red" (`21-roadmap.md` §3, M1 1.3), and T3 requires
"11 cap escapes + … + positive control" (`22-dev-workflow.md` §3); neither names the eleven.
The research names them exactly once — F's `cap` boots: *unowned, forge, stale, rights, type,
unmap, flood, quota, beyond, state, control*, with "`mutate-unchecked-index` must go red; Kani
proves 5 properties over arbitrary handles" (`06-f-decisions.md`, "Capabilities" row) [DOC].
F's A20 states the failure the suite exists to prevent: "A revoke that a copy escapes … the
authority is still out there and the log says it was withdrawn" [DOC]. Soliton has a
generation-carrying handle table with narrowed derivation and iterative revoke, host-tested
(`kernel/core/src/handle.rs`, M1 wave 1) [CODE], per-call `RightsRequirement`s in the one
`sol_syscall!` declaration (`kernel/abi/src/syscall.rs`) [CODE], and no user mode, so no
process can yet be booted to *try* an escape [CODE].

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Weighted |
|--------|----|----|----|----|----|----|----|----------|
| A. Ad-hoc negative tests, written as bugs are found | 2 | 4 | 4 | 5 | 2 | 2 | 2 | 3.25 |
| **B. A named suite of ten escapes + one control, run against the host kernel first and as guest boots second, each escape pinned by a source mutation** | 5 | 4 | 5 | 5 | 5 | 4 | 4 | **4.70** |
| C. Mutation testing only (`cargo-mutants`), no named suite | 4 | 3 | 4 | 5 | 3 | 3 | 3 | 3.80 |
| D. Prove the capability model first (Kani/Verus) before any suite | 5 | 1 | 3 | 5 | 4 | 2 | 2 | 3.60 |

**Decision.** B (`06-f-decisions.md` "Capabilities" row; `11` §3.4; `18-notes` row 6):

1. **Eleven named cases — ten escapes and one control** — carrying F's names, so a list the
   research verified against a working kernel is not re-invented.
2. **Each case names its refusal** (ADR-026 codes) and the mechanism that enforces it:

| # | Case | The attempt | The refusal | Enforced by |
|---|------|-------------|-------------|-------------|
| 1 | `unowned` | a handle value that belongs to another process (its `index`/`generation` pair copied) | `AUTHORITY_MISSING_CAPABILITY`, or the caller's own unrelated object at that index — never the victim's | one handle table per process (§3.2): a value names a slot of *one* table |
| 2 | `forge` | a fabricated value: a guessed generation, generation `0`, an index past the table | `AUTHORITY_REVOKED` / `AUTHORITY_MISSING_CAPABILITY` / `ARGUMENT_INVALID_FIELD` | generation-carrying values (§3.3 rule two) |
| 3 | `stale` | a closed value reused; a value whose slot was re-minted | `AUTHORITY_REVOKED` | the generation bump at re-mint |
| 4 | `rights` | an operation without its method right: send on a receive-only handle, derive a wider mask, transfer without `TRANSFER` | `AUTHORITY_MISSING_RIGHT`, `detail` = the missing bits | per-type method masks + a dispatcher that takes its rights from the declaration |
| 5 | `type` | a handle of another type used for an operation (an `Event` offered to `channel_send`), even with full rights | `AUTHORITY_MISSING_RIGHT` | `RightsRequirement::On` + the per-type vocabulary |
| 6 | `unmap` | derived authority outliving a withdrawn grant: after a revoke of the ancestor, a narrowed copy, a copy transferred to another process and a copy still in flight in a message all refuse — while a mere *close* of the ancestor leaves them alive | `AUTHORITY_REVOKED` on every descendant | derivation lineage links + iterative revoke across every table and in-flight record (§3.2, F A20) |
| 7 | `flood` | creation without bound — handles, objects, messages, waiters, observers — to exhaust kernel memory | `RESOURCE_QUOTA_EXHAUSTED` (`detail` = the bound) or `RESOURCE_RING_FULL`; the kernel stays consistent and other processes are unaffected | bounded structures with local, deterministic refusal (§3.6, F A21) |
| 8 | `quota` | exceeding the process's own account: object and handle limits | `RESOURCE_QUOTA_EXHAUSTED` (`detail` = the limit); release refunds and restores capacity | creator-pays accounting |
| 9 | `beyond` | an argument reaching past what it was granted: a ring cursor past the region, a message past `MAX_MSG_BYTES` / `MAX_MSG_HANDLES`, a signal bit outside the user range, an unknown opcode | `ARGUMENT_INVALID_FIELD` (`detail` = the first offending field) or `ARGUMENT_UNKNOWN_OPCODE`; no free slot → `RESOURCE_RING_FULL` | checked offsets, copy-out-then-validate (§3.4) |
| 10 | `state` | an operation invalid for the object's state: write to a channel whose peer closed, futex wait on a word that left `expected`, start a started thread, use a handle of an exited process | `PEER_CLOSED` / `ARGUMENT_INVALID_FIELD` / `AUTHORITY_REVOKED` | object state machines that fail closed |
| 11 | `control` | the same operations with legitimately held handles | they succeed | — |

3. **Host first, guest second.** From M1.3 wave 1 the scenario code runs against the
   pure-logic `sol-core` on the host. Each case becomes a *boot* — a process in ring 3
   attempting it through the syscall entry — as soon as user mode and address spaces exist;
   M1.3 is not exited until all eleven run as boots.
4. **Three assertions per refusal:** the exact `SolError`; the target's state is unchanged
   (no bytes queued, no handle consumed, no reference released); and the control performs
   the same call legitimately and succeeds — so a red case means a check is gone, not that
   the path is broken.
5. **Every escape is pinned by at least one named source mutation** that must turn its case
   red. `tools/scripts/mutate.py` applies the named mutations and runs the suite in T3
   whenever `kernel/core` or `kernel/abi` changed. Named today: `mutate-unchecked-index` and
   `mutate-believed-header` (the two T3 inherited from F), `mutate-generation`,
   `mutate-rights-check`, `mutate-transfer-right`, `mutate-revoke-depth`,
   and `mutate-no-doorbell-fence`, which ran declared-but-deferred until the 1.7
   litmus harness landed (2026-12-05): removing a fence is invisible to a
   single-threaded host test, so its suite is the exhaustive loom model
   (`wire.rs` `mod litmus`, run with `--features loom`) that enumerates every
   interleaving of the real accessors — removing the SeqCst fence goes red.
6. **The suite grows with the surface.** A new object kind or syscall that opens a new
   authority path adds its case to the existing escapes in the same change. Every escape
   is pinned by at least one named source mutation — except `unowned`, which is pinned
   by construction (one handle table per process; no mutation can delete table
   isolation without deleting the kernel). `tools/scripts/mutate.py` is the
   machine-checked list.

**Consequences.** The M1.3 exit criterion becomes testable before any process can run; F's
verified taxonomy transfers at no runtime cost. The price is the mutation tooling and a suite
that every new kernel object kind must extend. The guest-boot half waits for user mode.

**What would reverse this.** (1) If fuzzing, Kani or the hostile-peer suite finds a real
escape that none of the ten expresses, the taxonomy is extended and the count in `21`/`22`
changes with it. (2) If the guest boots are still missing once user mode and address spaces
have landed, M1.3 is not exited — host-first is a sequencing choice, never a relaxation.
(3) If the mutation runs exceed the T3 budget on the reference dev host, they move to T4
behind the same loud-alarm rule as every other tier.
