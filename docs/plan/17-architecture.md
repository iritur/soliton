# 17 — Architecture

| | |
|---|---|
| Status | v1 (2026-11-30) |
| Satisfies | requirements `16-principles-and-requirements.md` §3 |
| Decisions | recorded with alternatives in `18-decisions.md`; every section names its decision records |

---

## 1. The system in one picture

```
┌───────────────────────────────────────────────────────────────────────────────┐
│  applications   native Rust: process + manifest + capability sandbox          │
│                 WebAssembly components: extensions and third-party code       │
├───────────────────────────────────────────────────────────────────────────────┤
│  UI and shell   widgets · render · text · layout · app runtime                │
│                 shell: panel, dock, launcher, notifications, lock, settings   │
├───────────────────────────────────────────────────────────────────────────────┤
│  components     services: boot · platform · storage · network · graphics      │
│                          audio · packages · policy · logs · crash             │
│                 drivers:  virtio · nvme · xhci · hda · nic · display …       │
│                 platform: Rust std target · POSIX library · dynamic linker    │
├───────────────────────────────────────────────────────────────────────────────┤
│  kernel         arch (x86-64) · core (objects, capabilities, IPC, memory)     │
│  "the frame"    sched · mem · abi (wire types, generated syscalls)            │
│                 the only code allowed to use `unsafe`; loads nothing after boot│
├───────────────────────────────────────────────────────────────────────────────┤
│  UEFI firmware · ACPI · x86-64 with IOMMU                                     │
└───────────────────────────────────────────────────────────────────────────────┘
```

Three ideas carry the whole design:

1. **A small kernel with a generated interface.** The kernel does scheduling, address
   spaces, capabilities, IPC, interrupts, DMA and nothing else. Everything that can crash
   is a component that restarts. (ADR-001, ADR-003)
2. **Rings for the hot path, messages for control, capabilities for authority.** Bulk data
   never crosses a boundary through a message; a component's authority is exactly its handles.
   (ADR-004)
3. **Isolation is a declared profile, not a doctrine.** The same component can run fused
   into a trusted domain or alone in its own address space; which one is a measured choice.
   (ADR-002)

---

## 2. Invariants

These are checked mechanically wherever a check exists (the last column names it); the rest
are review items listed honestly as such (study `06`, P02).

| # | Invariant | Source | Check |
|---|-----------|--------|-------|
| I1 | No kernel entry and no copy on a hot path without a written reason; the counts are published per path. | F A13, claim 0037 | kernel-entry counters, lint on path definitions |
| I2 | No ambient authority: a component holds what its manifest declares plus what was granted since. | F A22, Zircon, Redox | negative capability suite (fault boots; ADR-028) |
| I3 | `unsafe` only in the allow-listed kernel crates; its share of the tree is gated. | F A01, Asterinas | workspace lint + share gate |
| I4 | Kernel state is per-CPU; a word shared between cores names its ordering. | F A14 | `lint-percpu` |
| I5 | State outlives code: a place survives its occupant; restart is a new spawn. | F A25 | chaos tests in the simulator and at boot |
| I6 | Kernel and system components observe time, randomness and ordering only through an injected `Env`; `(seed, commit)` reproduces a run. Relaxed where floats affect neither ordering, identity nor persisted bytes. | F A16, A17 | determinism lint + trace-hash boot |
| I7 | A component's isolation level is declared in its manifest, never inferred. | F A23 | manifest lint |
| I8 | Every published number names a baseline, a workload and a one-command reproduction; a time is recorded only on the named measurement machine. | F A59–A61 | claims registry |
| I9 | Nothing is loaded into the kernel after boot. | `18` ADR-002 | kernel image attestation at boot |

---

## 3. The kernel

### 3.1 What is in it, and what is not

| In the kernel | Not in the kernel |
|---------------|-------------------|
| scheduling, threads, processes, jobs | file systems, page cache |
| address spaces, memory objects, copy-on-write, demand-paging protocol | networking stacks, sockets beyond kernel streams |
| the handle table, rights, capability derivation and revocation | device drivers (they are components) |
| IPC: channels, ports, events, timers, rings and their doorbells | a name space of any kind |
| interrupts, MSI-X, IOMMU domains, DMA mapping | graphics, input, audio policy |
| three clocks, timers | POSIX semantics (a library above) |

Target size, to be gated from CI: the kernel image and its resident heap together under
2 MiB on the `minimal` profile. The comparable figures are seL4's 141 KiB verified image
(study `11`), Redox's 51k-line kernel and Asterinas's 50k-line trusted base — the budget is
deliberately between "proof kernel" and "trusted monolith".

### 3.2 Objects and rights (ADR-003)

| Object | Purpose |
|--------|---------|
| `Process`, `Job`, `Thread` | address space and handle table; resource and policy tree; 1:1 kernel threads |
| `VmObject`, `Vmar` | page memory (paged, contiguous, physical, pager-backed, with copy-on-write children); where it is mapped |
| `Channel` | message pipe with handle transfer — control plane |
| `Port`, `Event`, `Timer` | waiting: asynchronous packets, signalling, one-shot and periodic timers with slack |
| `Futex` | wait and wake on a word in shared memory — user-space locks |
| `Stream` | rate-paced byte queue for audio and video |
| `Interrupt`, `PciDevice`, `Resource`, `Iommu`, `Bti` | device access: an IRQ as an object; a PCI function; a privileged range; a DMA domain; a device-side address mapping |
| `Pager` | a user-space provider of pages for file-backed and swapped memory |
| `Profile` | scheduling parameters |
| `Ring` | a kernel-adopted shared-memory queue (§3.4) |
| `FrameArena` | a registered region of fixed-size frames whose ownership moves between a driver, a stack and an application over fill and completion rings — AF_XDP's model; a frame handed to an application is a revoke-protected mapping (`12` G2) |
| `ExceptionPort`, `Log` | faults and debugging; read-only mapping of per-CPU `sol-diag` binary log rings and the NMI/panic emergency lane (ADR-026) |

Rights are a **per-type mask of methods**, not a generic vocabulary — the practice of
Zircon, whose documentation marks the generic `READ`/`WRITE` rights "to be removed" while
every object type carries a `ZX_DEFAULT_<TYPE>_RIGHTS` mask and rights can only be reduced at
duplication (study `11`, verification R1). A handle is `(object, type, rights)`. Deriving can
only narrow. A derived handle is a **child** of the handle it came from, so a revoke reaches
every
descendant (F A20); a copy made for transfer is such a child.

### 3.3 The syscall surface is an artefact

Syscalls are declared once, in the `abi` crate, in a declarative macro; the dispatcher, the
user-space wrappers, the handle-ownership information (borrowed, consumed, produced), the
rights each call needs, and a generated reference table all come from that one definition
(precedents: Zircon's IDL syscalls and seL4's generated headers, study `11`; edos's
table-driven syscalls, study `03`). Every syscall must either name the ring operation that
replaces it on the hot path or state why it must exist (F A24). The surface is expected to
land between Zircon's 176 and Redox's 23: roughly 25 object types and 60–70 operations.

Four rules of that interface come straight from the reference kernels (`11` §3.4):

* **Handle ownership is in the type.** `&Handle` is borrowed, `Handle` by value is consumed,
  `&mut Handle` is produced — the compiler enforces what Zircon enforces by annotation.
* **A handle value carries a generation.** A value that has been closed can never name a new
  object; Zircon's documentation has to warn about exactly that race.
* **A user pointer is a newtype** that dereferences only through a checked copy routine,
  after Starnix's `UserAddress`.
* **The unimplemented is instrumented.** Every not-yet-implemented path is recorded with a
  ledger entry, after Starnix's `track_stub!`, so that what is actually exercised is known.

### 3.4 Rings — the hot path (ADR-004)

A ring is a single-producer, single-consumer queue in shared memory with one implementation
used by the kernel and by components (F A02–A05). Rules, each of which exists because its
absence caused a class of bug in some system:

| Rule | Why | Source |
|------|-----|--------|
| One ring per client, bounded, created with the client's limit | a dead peer must not corrupt or hang the survivor | F §06 |
| No lock in shared memory; cursors on their own cache lines | a peer that dies holding a mutex deadlocks the survivor | F A03 |
| Publish with Release, observe with Acquire, a `SeqCst` fence before testing the wake-up flag | store→load reordering is the one reordering x86 permits — a lost wake-up that is not a data race | F A04, RFC 0020 |
| Copy the entry out, then validate every field; indices only, never pointers | shared memory is untrusted input | F §06 |
| An epoch in the header | a restarted peer's stale tokens are discarded | F §06 |
| Ring the doorbell only if `NEED_WAKEUP` is set | under load the doorbell count goes to zero | F A05, io_uring, virtio |
| Entries carry an absolute deadline and a buffer triple from a registered set | per-operation deadline adherence without a second mechanism; no per-operation pinning | F A07, A29 |
| A deadline inherits downward and decays; it never promotes | otherwise a component that always claims urgency wins | F A08 |
| A ring operates only on handles its owner already holds | closes io_uring's largest attack surface: no file creation through a queue | `11`, `12` |

Above the ring sits an ordinary API — blocking and asynchronous — so that no application
author ever writes against one (F's own client library was never built; "if writing against
one feels worse than a blocking read, nobody writes native apps").

Doorbells have three implementations behind one abstraction: polling, an inter-processor
interrupt, and user-level interrupts. The third is deferred, not abandoned — F calls user
interrupts "the single largest upgrade available" to its ring bet and owes them to silicon
(`06`, verification F8a); its code refuses to construct until a machine advertises them and a
measurement exists.

### 3.5 Scheduling (ADR-007)

| Class | Policy | Admission | Used by |
|-------|--------|-----------|---------|
| real-time | earliest deadline first | **refusing** — a request that cannot be met is refused, not granted late | audio, MIDI; optional |
| default | EEVDF (fair, latency-aware) with weights and per-thread slice requests | none | everything interactive: compositor, input, shell, apps |
| background | EEVDF at low weight, lends its capacity freely | none | indexing, package verification, caches |
| idle | runs when nothing else does | none | reclamation, compaction |

Per-CPU run queues with work stealing; no global run queue (Redox, Hermit, ArceOS, F all
arrived here independently, study `07`). The display pipeline's deadline is carried in its
ring entries and orders work inside the default class — "deadline all the way down" adapted
to a system that also has to be fair. Kernel entries are counted per bucket and published
(F A13). A real-time reservation that would sit idle lends its capacity at the lowest
priority — Soliton rejects F's anti-work-conserving rule (A11) because it is wrong for a
laptop, and keeps the refusal (A09) because it is right for audio.

The gate that Asterinas does not have: **tail latency is a merge gate.** Its scheduler's p99
request latency at 8 CPUs is 30× Linux's, every day, and its benchmark alert does not block
merges (study `01`). Soliton's budget is in `16` §5.

### 3.6 Memory (ADR-008)

* **Frames**: a buddy allocator per NUMA node with per-CPU caches (the design of Asterinas's
  CortenMM allocator, study `01`), sized from firmware-provided memory maps.
* **Memory objects**: paged, contiguous, physical, pager-backed; children are copy-on-write
  snapshots. A process is created from a manifest; a **template** process can be cloned with
  copy-on-write, which gives fast application start and shared text pages without a dynamic
  linker on the hot path (§5).
* **Owning handles**: `MappedPages`, `PinnedFrames`, `DeviceMapping` — linear types with
  `Drop`, after Theseus, whose ownership design measured 1.02 µs against Linux's 2.04 µs for
  map/write/unmap (study `04`).
* **Typed versus untyped memory**: device and user memory is untyped and reachable only
  through cursor types that never form references (Asterinas, study `01`); safe references
  into DMA memory are unsound (Theseus issue #1107). The dependency is upstream `volatile`
  0.6, whose `VolatilePtr` and `VolatileRef` make a reference into device memory
  unrepresentable (`15b`).
* **Huge pages by promotion, never by default.** Linux's transparent huge pages bloated
  Redis by 69 % where Ingens bloated it 0.8 % — with 18 % more throughput and 41 % less p90
  tail latency (`13` §1.2). No general-purpose system ships utilisation-aware promotion and
  nothing in Rust realises it (`13` G1). Soliton promotes a 2 MiB region when it is about
  90 % utilised — at mapping time when the allocator marks an arena dense, on reaching the
  threshold, or in the background — demotes as soon as utilisation drops, and never compacts
  in the fault path. Large mappings, I/O buffers and the kernel's direct map are huge from the
  start: page tables cost 2 MiB per GiB of 4 KiB mappings against 4 KiB per GiB with 2 MiB
  pages at the leaf level, plus 12 KiB of upper levels either way (`13` §1.6, verification M3).
* **A heap that cooperates with the promoter.** The Rust crates of mimalloc and snmalloc bind
  the C and C++ implementations; two pure-Rust allocators of that class exist — `rusty_alloc`
  2.6.0, a remake of mimalloc, and `rallocator` 0.4.0 — with maturity unassessed (`13` G2,
  verification M7). What none of them provides is cooperation with the promoter. `sol-heap`
  therefore starts by evaluating those two, and extends or replaces: per-thread heaps, 64 KiB
  slabs carved from 2 MiB-aligned chunks, chunk-level live counters, so that the promoter
  learns a region's utilisation without a page-table scan.
* **TLB policy**: PCID per process; per-page invalidation up to a threshold and a full flush
  beyond it; lazy-TLB CPUs skipped on a shootdown; broadcast invalidation where the processor
  has it; frames freed only after every CPU has acknowledged (`13` §1.4–1.5; Asterinas's
  RCU-drop).
* **Per-component accounts**: every kernel object a component causes to exist is charged to
  its account; exhaustion is a local, deterministic refusal (F A21).
* **Demand paging** by user-space providers through `Pager` — file systems supply shared
  pages; a swap service may supply compressed ones.

### 3.7 Time, interrupts, IOMMU

Three clocks (F A15): a monotonic clock is the only one with ordering authority; wall time is
a datum with an uncertainty and no ordering; civil time lives above the kernel. Timers are
tickless with slack. A user-mode time page (the vDSO idea) answers the clock question
without a kernel entry.

Nothing is delivered asynchronously to a component: every event is an entry drained at a
polling point, which is why the system never needs the concept of async-signal-safety
(F R05). POSIX signals, where POSIX needs them, are synthesised by the platform library
through exception ports (§5).

One IOMMU domain per isolated component (F A30); a device address with no translation is a
fault the unit records, not a transfer that lands. The IOMMU fails closed when the hardware
has one — Asterinas's "warning only" is the counter-example (study `01`, lesson 7).

### 3.8 Processes, applications, signals

Processes start from a manifest and a bootstrap channel of handles; nothing is inherited
(F A22). `process_clone` creates a copy-on-write clone of a template — used for application
pre-warming and by the POSIX library to implement `fork`, which Soliton keeps because
`relibc`'s process runtime is built on it (study `07`), but which native applications do not
need. Exceptions are delivered on ports; the platform library turns them into POSIX signals
for POSIX programs (stack-overflow guard, `SIGPIPE`); native Rust code sees `Result`.

### 3.9 Kernel profiles (ADR-002)

One declarative file per profile selects the implementation of each kernel subsystem and
switches optional features:

```toml
# kernel/profiles/desktop.toml
scheduler   = "eevdf"          # the policy crate linked into soliton-kernel
frames      = "buddy-percpu"
iommu       = "required"       # required | optional | off
smp         = { max_cpus = 256 }
huge_pages  = ["2M", "1G"]

[features]
pager = true
rings = true
intel_vtd = true
amd_vi = true
debug-tracing = false
fault-injection = false
```

`cargo xtask profile check` turns a profile into Cargo features and refuses an inconsistent
set with the conflict named (`iommu = "required"` without an IOMMU driver, for example).
`minimal`, `desktop` and `debug` are built and booted by CI on every change (R-MOD-1).
The kernel loads no code after boot: the image that boots is the image that was built
and signed.

---

## 4. Components

### 4.1 Manifests are compiled, not parsed

A component is described by `manifest.toml` — identity, program, isolation profile,
capabilities needed and endpoints provided, device bindings for a driver, resource quotas,
restart policy, state-tree schema. A tool compiles it into a fixed-layout record; the
component's identity is the hash of record plus image (F A26). Nothing above that tool ever
sees TOML: two readers of a format is how formats diverge.

### 4.2 Isolation profiles (ADR-002)

| Profile | Address space | IOMMU domain | `unsafe` | For |
|---------|---------------|--------------|----------|-----|
| `frame` | kernel | — | allowed (allow-listed crates) | the kernel |
| `fused` | shared with its domain | one per domain | forbidden | trusted system components whose boundary cost is measured as unacceptable |
| `isolated` | own | own | forbidden | drivers and services that face untrusted input or untrusted hardware |
| `sandboxed` | own | none | forbidden | applications; WebAssembly inside |

A **domain** is a set of fused components in one process, supervised and restarted as a
unit. The default topology below is a starting point that measurement is expected to move;
`strict` mode runs every component isolated (R-MOD-2):

| Domain | Components fused by default | Why fused |
|--------|-----------------------------|-----------|
| platform | ACPI tables, PCI bus, power | tiny, boot-critical, no untrusted input |
| storage | block driver, block service, file system, system image | a read must not cross three boundaries |
| network | NIC driver, TCP/IP stack, sockets | a packet must not cross two boundaries |
| graphics | display driver, compositor | a frame must not cross a boundary |
| audio | codec driver, mixer | deadline adherence |
| isolated by default | USB host stack (untrusted devices), file system for removable media, policy, logs, crash | blast radius |

The licence boundary equals the isolation boundary (F A33): code that cannot be linked into
a permissive image is never linked into one — it runs behind a ring.

A fused domain does not give up every boundary. Its components hold separate protection keys
for their private memory, and a key switch costs about 28–260 cycles, against 2–4 µs for a
kernel-mediated address-space switch — of which the bare CR3 write is only about 226 cycles
(`13` §1.23, verification M8–M9) — an integrity boundary at a small fraction of the price of
a process boundary. This is evaluated in M4 before it becomes a rule.

### 4.3 Lifecycle

A **place** is a slot identified by its manifest's hash and an endpoint capability; an
instance occupies it; clients hold the endpoint, which survives every occupant (F A25). A
connect to an empty place pends with three outcomes: a channel, `PEER_GONE`, `PEER_EMPTY`
when the deadline passes. Restart is a new spawn with a new handle table and a higher epoch;
policy — never, on fault, always; backoff and a maximum inside a budget window read from
`Env` — is declared in the manifest; exhaustion retires the place. Supervision is a tree
rooted in the boot component (Hubris's pattern, study `07`).

### 4.4 State, errors and diagnostics (ADR-026)

Every component publishes a typed state tree whose schema is written before its first
instruction (F A27); diagnostics, the test oracle and a person read the same answer.

* **Structured wire errors (`sol-abi::Error`).** An 8-byte `Copy` `SolError { domain, flags,
  code, detail }` adopting F's six closed domains (`AUTHORITY`, `ADMISSION`, `RESOURCE`,
  `PEER`, `ARGUMENT`, `DEVICE`) plus kernel-only `INTERNAL = 0`, generated from a single
  `kernel/abi/errors.toml` alongside docs and `relibc` `STR_ERROR`. Cancellation and
  shortfall are completion flags, never errors (F A18). Call sites construct errors with
  `sol_err!(DOMAIN::CODE, detail = x, "doc-only msg")` — zero runtime string storage,
  `file:line` emitted to the diagnostic ring so `Result<T, SolError>` stays `T + 8`.
  `#[derive(SolErrorMap)]` generates boundary `From` impls and bumps refusal counters in the
  state tree. Above the kernel boundary, services and CLI tools attach causal `Report` trees
  (compact TLV in registered buffers across IPC; `miette` span rendering host/CLI-side only).
* **Deferred binary logging & spans (`sol-diag` + `soliton-logs`).** Components emit fixed
  32-byte `DiagRecord`s (`err!`/`warn!`/`info!`/`dbg!`/`trace!`/`span!`) into lockless
  per-CPU SPSC rings (ADR-004 rules + drop counters + NMI/panic emergency lane), filtered by
  compile-time `max_level_*` and an atomic per-category bitmask. Format strings, field
  signatures and locations live once in a non-loaded `.sol_diag` ELF section — zero
  formatting, zero locking and zero allocation on hot paths. `soliton-logs` drains every ring
  into an FXT-shaped binary journal rendered by `sol logs` (colored text, JSONL, Perfetto) or
  decoded offline by GDB.
* **Version negotiation.** Peers negotiate a floor, a ceiling and features; nobody demands
  equality (F A19).

### 4.5 Authority

Authority is routed (manifest) or asked for through a **powerbox** broker that shows the
request to the user — there is no name a component can present to be given something
(F A22). The powerbox is *the* desktop grant mechanism: file pickers, device access, screen
sharing.

---

## 5. Platform layer (ADR-005, ADR-006)

| Layer | Choice | Why |
|-------|--------|-----|
| Rust `std` | target `x86_64-unknown-soliton` on the Redox template: the shared Unix platform layer plus a `libc` | the GUI ecosystem and the toolchain presumes Unix-shaped `std` (studies `08`, `09`); Redox reached Tier 2 with ~35 `cfg` sites |
| POSIX | `relibc` (MIT) with a Soliton back end | 73k lines of Rust; GCC 13 builds natively on Redox through it, and it brings a dynamic linker, `dlopen`, descriptor passing and epoll (study `07`, verification L2–L3) |
| Dynamic linking | `relibc`'s own dynamic linker, validated on Soliton | it exists and works on Redox (`07`, verification L2h); `dlopen` is needed for GPU loaders, Mesa and the C/C++ toolchain |
| System programs | statically linked | fast start, small attack surface; text shared through templates |
| C/C++ platform | clang, libc++, lld targeting Soliton | self-hosting the Rust toolchain (R-APP-3) and Mesa |
| C libraries the GUI substrate loads | `libxkbcommon` (no Rust keymap implementation that winit or smithay uses — `09`, verification G13); `libwayland` unless the Rust backend is selected explicitly | keymaps are on the Wayland wire; the toolkits' default features load the C library |
| Linux binaries | none; a user-space Linux personality remains possible later | Starnix shows a Linux ABI needs nothing in the kernel (study `11`) |

Files are page-mapped rather than copied through messages wherever a file system can supply
pages; sockets and pipes are rings; only control traffic is a message.

---

## 6. Devices and drivers (ADR-009)

1. The platform domain reads ACPI tables from the UEFI system table (never from legacy
   scans — F's IOMMU never met real firmware because it did, A67), enumerates PCI, and hands
   each function to the device manager as a `PciDevice` handle with its BARs and MSI-X
   allocation.
2. A driver **declares the device it binds** — vendor, device, class, ACPI ID — in its
   manifest; the topology is a function of manifests, never of bus scan order (F A41).
3. The device manager spawns the driver with the device handle, its interrupts, a `Bti`
   for DMA, a control channel and a log; the driver publishes its service endpoints
   (block, network, input, display, audio) on its place.
4. Driver protocols are versioned interfaces (`device-pci`, `block`, `net`, `input`,
   `display`, `audio`); data moves on rings with registered buffers.
5. A driver crash is a restart; its clients reconnect through the endpoint they already
   hold. A driver that exhausts its restart budget retires its place; the device manager
   reports the device as failed, and the system keeps running.

Driver sources, by priority: virtio (VMs), NVMe, xHCI with HID, AHCI, Intel and Realtek
NICs, HDA audio, PS/2 and i8042, then native display controllers (Intel, then AMD) for
modesetting, vblank and colour. There are no maintained Rust crates for most of these
(study `08`); register-level code is ported from edos (Apache-2.0), Redox (MIT) and Asterinas
(MPL-2.0), and the structure is Soliton's.

---

## 7. Storage, packages and the system image (ADR-013, ADR-023)

* **Root file system**: RedoxFS — copy-on-write, checksummed, encrypted, 11.5k lines, MIT —
  vendored, with the pre-header flush barrier that study `07` found missing, and a power-cut
  model test for every write boundary (F A38).
* **Content-addressed store & zero-blit generations**: `/sol/store/{chunks,manifests,aot}/`
  keyed exclusively by cryptographic **BLAKE3** on RedoxFS. A generation is a closed tree of
  fixed-width nodes (`tree.solgen`, adapted from F's `generation` crate, F A35) folding to
  one root hash. Rather than blitting hundreds of thousands of hardlinks (`moss` measured
  6–74 s per transaction, study `17`), `soliton-storage` projects the active `tree.solgen`
  directly as the read-only system view via kernel `Pager` with BLAKE3 verification on
  page-in (`composefs` semantics natively in user space). Activation is a barrier-sequenced
  O(1) pointer swap (`refs/active`); `generation::diff` restarts only changed non-kernel
  components live (`R-MOD-2`); a reboot is needed only when the kernel differs; rollback is
  selecting the previous root.
* **Packages & builder (`.solpkg` / `.solidx`, `soliton-pkg` + `soliton-forge`)**: split-friendly
  signed container — Zstd binary `Head` (metadata, `R-MOD-4` interfaces, embedded compiled
  capability `Record` per F A26, UTF-8 `Layout`, `ChunkIndex`) → Ed25519 signature block →
  **FastCDC** chunks in **Seekable-Zstd** frames (HTTP Range deltas). Solved with `resolvo`
  (BSD-3-Clause) over a TUF-style signed binary `repo.solidx`. Sandboxed, network-free
  transaction hooks compile/verify manifests, enforce licence-isolation (F A33) and IOMMU
  (`R-SEC-2`), verify unique device bindings (F A41), and AOT-compile `.wasm` components
  (`ADR-015`). `soliton-forge` builds hermetic TOML recipes (`recipe.toml`) using adapted
  rootless Linux namespaces (`crates/container`) at M0–M4 and Soliton's native capability
  sandbox at M5.

---

## 8. Networking (ADR-014)

One network domain: NIC driver and stack in one process. `smoltcp` first — the convergent
choice of four independent projects (study `07`) — behind the socket service's versioned
interface, replaceable by a higher-performance Rust stack once one qualifies (study `12`).
Sockets are kernel streams or rings; a packet never crosses a boundary on the fast path.

---

## 9. Graphics and UI (ADR-010, ADR-011, ADR-012; detail in `19-ui-library.md`)

| Part | Role |
|------|------|
| display service | owns display controllers; mode sets, planes, vblank, colour pipelines |
| compositor | speaks the Wayland wire (native implementation, smithay's protocol state machines); keeps a scene graph; tracks damage; schedules frames; composites on Vello (GPU) or `vello_cpu`; applies the colour pipeline for HDR |
| input service | devices to seat events; XKB keymaps; delivers to the compositor on a ring |
| UI framework | own retained widget engine; Vello command stream; Parley text; Taffy layout; AccessKit |
| shell | panel, dock, launcher, notifications, lock screen, settings — a component built from switchable modules |

The compositor descends a **fallback ladder** of four rungs — GPU compute, hybrid, exact
CPU raster, tessellating floor — and refuses to start rather than silently dropping to the
lowest one; a machine that satisfies none gets no compositor (F A46). Within a frame it
degrades in a fixed order instead of missing the deadline (F A48), re-reads the pointer
position immediately before submitting (late latch, F A49), and draws nothing when nothing
changed — the single largest measured win in study `03`.

---

## 10. Security (ADR-018)

Capability model with no superuser; powerbox for user grants; one IOMMU domain per isolated
component; signed boot chain (firmware → bootloader → kernel → system image); WebAssembly
for untrusted code; mitigations adopted from Linux where their measured cost is acceptable
and recorded. Every driver faces untrusted input by construction: it talks to hardware.

---

## 11. Reliability and evolution (ADR-016)

Supervision tree; restart as a new spawn; typed state trees; a crash service receiving
exceptions on ports; copy-on-write snapshots of application address spaces as checkpoints
(the one idea worth keeping from Fomos, now on a base that can realise it); watchdogs per
CPU and per service. Code is replaced by restarting processes, never patched in place — the
lesson of Theseus, whose in-place crate swapping is real, stale and explicitly unguaranteed
(study `04`).

---

## 12. Efficiency architecture (ADR-004, ADR-007, ADR-008, ADR-019)

*(completed from studies `12`–`14`; the rules below are already fixed by the owner's
directive and by the evidence of studies `01`, `03`, `06`.)*

| Front | Rule | Evidence that it matters |
|-------|------|--------------------------|
| Kernel entries | zero on a steady-state UI frame and on a packet or block request in flight; counts published | F A13; Asterinas pays 1.4–1.7× per syscall and loses every data path (`01`) |
| Copies | none for bulk data: rings with registered buffers, page-mapped files, zero-copy socket paths | F bet 02; io_uring literature (`12`) |
| Locks | none on a hot path; per-CPU state | F A14; Redox's lock-order deadlocks in 2026 (`07`) |
| Tail | scheduler p99 and I/O p99 are merge gates | Asterinas's ungated 30× tail (`01`) |
| Rendering | damage-driven frames; zero work at idle; cached glyphs and scenes | edos: 263 → 0.085 MB/s, 14 % → 0.36 % CPU (`03`) |
| Footprint | kernel under 2 MiB resident; system idle under 256 MiB; text shared through templates and a content-addressed store | `16` §5 |
| Memory | huge pages, PCID, per-CPU frame caches, copy-on-write everywhere | Theseus, Asterinas latencies (`01`, `04`) |
| Measurement | Linux on the same machine, default configuration *and* feature-matched, is the baseline of every budget | Asterinas lesson 6 (`01`); F A60 |
| Batch against latency | batch size is a latency knob: a batch of about 16 cuts the CPU cost of a read from 10,200 to 5,400 cycles — 1.9×; the paper's prose says 5–6×, its own table does not — while SSD write latency rises from 11.5 µs to 24 µs at a batch of 8 under load; adapt per ring, and never batch an empty queue | `12` §1.1 (arXiv:2512.04859, verification E2b–E2c) |
| Copy thresholds | copy small payloads (below about 1 KiB; zero-copy transmit pays only above about 10 KB) and hand over frames above — up to 2.5× against epoll, and about half the memory bandwidth per unit of network throughput | `12` §1.2 (verification E2d–E2h) |
| IPC fast path | a direct switch that bypasses the scheduler when the message fits in registers and a receiver is waiting; target 700–800 cycles per call | seL4 (`11` §3.3, `12` G3) |
| Polling | poll while busy, sleep when idle; no kernel thread polls on a component's behalf — the driver polls its own ring; power is measured before polling becomes a default | `12` §1.4, T4, T20 |
| Durability | write, then fsync, as two operations — never `O_SYNC` | `12` §1.5 |
| Ring security | a ring's opcode set stays small — submit, complete, register, notify — and entries never carry file descriptors or credentials | io_uring's history (`11`, `12` T29) |
| Huge pages | by utilisation-aware promotion, never by default: 69 % memory bloat under Linux's transparent huge pages against 0.8 % under Ingens, which also gained 18 % throughput | `13` §1.2, G1 |
| Faults | a trap costs on the order of 2,700 cycles before any work is done; faults are made fewer (512× fewer with 2 MiB pages) and operations batched | `13` §1.7 |
| The heap | a heap whose chunk counters make promotion a lookup, not a scan — `rusty_alloc` or `rallocator` if either proves adequate, otherwise the mimalloc design | `13` G2, verification M7 |
| Isolation inside a fused domain | protection keys between components: 28–260 cycles a switch | `13` §1.23 |
| A 120 Hz frame | damage-limited by design: a single full-screen copy at 2560×1440 takes 12–22 ms of single-core time, while a pointer update costs 0.038 ms | `14` §2, verification R14 and R4 |
| Rasteriser | `vello_cpu` on sparse strips — 1.5–2.7× behind Blend2D on solid fills of 256×256, 2.5–5.8× ahead of Skia's CPU rasteriser, weaker below about 32 px — with a damage-region entry point of our own | `14` §1.1–1.2, verification R2 |
| Layout | Taffy's per-node cache is mandatory, not optional: a full 10,000-node relayout costs 2.7–11.9 ms | `14` §1.4 |
| Instruments | a frame-phase profiler with an allocation counter exists before any optimisation does | `14` gap 0 |

---

## 13. Development architecture (ADR-020, ADR-024, ADR-025; playbook in `22-dev-workflow.md`)

* **One workspace, six top-level directories** — `kernel/`, `system/`, `ui/`, `apps/`,
  `tools/`, `docs/` — with `unsafe_code = "forbid"` at the workspace root and an explicit
  allow-list for the kernel crates.
* **Two host languages, zero shell scripts (ADR-025).** Python 3 (`python3 -I`, stdlib-first
  + PEP 723/`uv`, `tools/scripts/`) owns 100 % of development-process scripting (QEMU/KVM +
  QMP & `wedge-probe`, GDB pretty-printers, UEFI/disk image assembly, CI/tier driver, agent
  hooks, non-AST repo lints, benchmark stats, fuzz triage, `Labgrid` HIL). Thin compiled
  Rust owns `tools/xtask` (capped ≤ ~3k LOC, modular: Cargo profiles/`-Zbuild-std`, manifest
  binary compiler, `syn` AST lints, ELF `size` gate), `tools/sim`, `tools/bench` and
  `tools/forge`. Zero `*.sh` files anywhere (enforced by CI lint + negative fixture).
* **Nine policy lints**, each with a negative fixture that must fail it: the unsafe
  allow-list and share, the layer graph, the per-CPU rule, determinism, manifest validity,
  licence allow-list, profile consistency, declared gaps/unpaid reversals, and no-shell.
* **Six strict verification tiers (T0–T5, ADR-024)** driven by an automated diff
  blast-radius classifier and activated progressively across M0–M5 (`22-dev-workflow.md`):
  T0 inner loop (≤ 5 s), T1 pre-commit (≤ 30 s), T2 PR fast gate (1–3 min, deterministic
  `gungraun` counts, `herd7`/`loom`/`Miri`, UI goldens, `sim`), T3 merge/KVM gate
  (3–10 min on the merged tree, 3 profiles, `no_skip.txt`, 11 cap escapes, VT-d, lockdep,
  mutations), T4 nightly deep (1–6 h + loud alarm: `Kani`, `Verus`, `debug-kasan`, 10k `sim`,
  power cuts, fuzzing, Linux baselines), T5 milestone/release & `Labgrid` bare-metal HIL.
* **Claims registry and decision records:** every published number names a baseline, a
  workload and a one-command reproduction; counts gate on any machine, times only on named
  measurement hosts; every ADR carries a reversal condition with an automated unpaid-due lint.
