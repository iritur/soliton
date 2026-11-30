# 15b — Companion repositories: are they useful for Soliton?

| | |
|---|---|
| Status | v1 (2026-11-30) |
| Request | the owner listed sixteen companion repositories of DragonOS, Asterinas and Theseus and asked whether they are useful for Soliton |
| Evidence | three read-only assessments, one per organisation — full notes in [`15b-notes-dragonos.md`](15b-notes-dragonos.md), [`15b-notes-asterinas.md`](15b-notes-asterinas.md), [`15b-notes-theseus.md`](15b-notes-theseus.md); nothing was built or run |
| Licence of this assessment | none of these assessments was independently verified by a second party; treat the figures as single-sourced |

---

## 1. The answer

**Nine of the sixteen are forks, and in every case the upstream is the right thing to take.**
The forks are stranded — five of the seven Theseus and DragonOS forks have had no commit in
over a year, the wasmtime fork sits on a version from 2021 and is 8,801 commits behind, the
Verus fork is three commits ahead with a fix already proposed upstream. Four are worth reading
as references. Three should be skipped outright.

| Verdict | Repositories |
|---------|--------------|
| **Take the upstream** | `smoltcp`, `virtio-drivers`, `acpi-rs`, `xarray`, `verus`, `wasmtime`, `backtrace-rs` (userland), `spin-rs`, `volatile` |
| **Reference only** | DragonOS's `smoltcp` fork (for the features a production stack needs), `vostd` (for how to run a verification campaign), `irq_safety`, `DFQueue` |
| **Skip** | `libfuse` (C, not Rust), `DADK` (GPL, presumes a Linux ABI), `tpm-core` (no measured boot), `uefi-bootloader` (no licence, obsolete) |

Three findings change the plan, and are folded into it:

1. **`wasmtime` has an official `no_std` path now.** The host implements a small C-ABI platform
   header — thread-local get and set are mandatory, memory mapping and trap initialisation are
   optional — and modules must be compiled ahead of time, because Cranelift and Winch need
   `std`. For Soliton this is a concrete, small port, and ahead-of-time compilation fits the
   content-addressed package store (ADR-015, M4).
2. **Upstream `volatile` 0.6 is the sound API Soliton wanted.** Its `VolatilePtr` and
   `VolatileRef` never form a reference into device memory; the reference-based design that
   Theseus's fork enables is what upstream's own changelog calls unsound ("allowed the compiler
   to insert spurious reads"). This is the mechanism behind the architecture's rule for device
   memory (`17` §3.6).
3. **Verus is proven usable on a `no_std` kernel base for `x86_64-unknown-none`** — `vostd`
   does it, on four targets, in continuous integration. What Soliton should copy is the
   method: a per-line statistics pipeline that classifies code as verified, unverified or
   trusted, and a second CI run against upstream Verus so that a verifier upgrade is gated on
   re-verifying the dependent code (ADR-020, M5).

And one hope is dashed: **the Rust measured-boot gap is still open.** `tpm-core` encodes TPM 2.0
commands and sessions but has no PCR extend, event log, Quote, NV or key creation.

---

## 2. Verdict table

"Ahead / behind" counts commits against the upstream's default branch; the merge base is given
where it matters.

| # | Repository | Kind | Licence | Rust lines | Last commit | Ahead / behind | What it adds | Upstream | Verdict |
|---|-----------|------|---------|-----------|-------------|----------------|--------------|----------|---------|
| D1 | DragonOS `smoltcp` | fork of `smoltcp-rs/smoltcp` | 0BSD | 70,783 | 2026-10-24 | +63 / −301 (base v0.12.0) | integration-owned packet storage, TIME-WAIT table, dynamic TCP buffers, PMTU, next-hop dispatch, ingress hooks | 0.14.0 (2026-08-17), active; none of it upstream | **upstream**; fork as a reference |
| D2 | DragonOS `virtio-drivers` | re-pushed copy of `rcore-os/virtio-drivers` | MIT | 10,359 | 2026-07-23 | +10 / −394 (base v0.7.2) | queue heap constructor, teardown detach, race-free notify enable, checked ids; console interrupts; non-blocking flush | 0.13.0 (2026-03-03), active | **upstream**; re-implement four queue ideas |
| D3 | DragonOS `acpi-rs` | fork of `rust-osdev/acpi` | MIT OR Apache-2.0 | 11,745 | 2026-07-18 | +5 / −293 | SDT header iterator, public RSDP fields, an RSDP revision and checksum fix | 6.1.1 stable; the fix only in 7.0.0-pre2 | **upstream** — the 7.0.0 line, or two commits back-ported |
| D4 | DragonOS `xarray` | fork of `asterinas/xarray` | none in either tree (crates.io metadata: MPL-2.0) | 2,519 | 2026-02-24 | +2 / −0 | an optional slab-friendly feature | dormant since 2024-07-01 | **upstream** — the live copy inside Asterinas, once its licence text exists |
| D5 | DragonOS `libfuse` | unmodified snapshot of the C `libfuse` | LGPL-2.1 + GPL-2.0 | 0 | 2026-02-11 | +0 / −566 | nothing | fuse-3.18.3 | **skip** |
| D6 | DragonOS `DADK` | original | GPL-2.0-only | 10,038 | 2026-02-10 | — | host build, rootfs and QEMU tool | v0.6.1 | **skip** |
| A1 | Asterinas `vostd` | original: Verus proofs over a copy of OSTD | MPL-2.0 (some files MIT) | 126,006 | 2026-11-30 | — | the proof campaign; 35 % of executable lines verified by its own count | not used by Asterinas main | **reference** |
| A2 | Asterinas `verus` | fork of `verus-lang/verus` | MIT | 759,462 (208 fork-only) | 2026-11-26 | +3 / −8 | one 11-line verifier fix (upstream PR 2921, open) and two sync workflows | release `0.2026.11.29` | **upstream** |
| A3 | Asterinas `tpm-core` | original | MPL-2.0 | 4,136 | 2026-11-26 | — | TPM 2.0 FIFO and CRB interfaces, sessions, start-up; no measured boot | crates.io 0.1.4, which predates a bounds fix | **skip** |
| T1 | Theseus `irq_safety` | original | MIT (field only, no licence file) | 671 | 2023-09-13 | — | `hold_interrupts()`, a `!Send` `HeldInterrupts` guard, `MutexIrqSafe` | not on crates.io | **reference** |
| T2 | Theseus `wasmtime` | fork of `bytecodealliance/wasmtime` | Apache-2.0 WITH LLVM-exception | 252,848 | 2023-08-02 | +28 / −8,801 (base 0.30.0) | `std` features and three Theseus backends | 51.0.0 (2026-11-20), with an official `no_std` path | **upstream** |
| T3 | Theseus `backtrace-rs` | fork of `rust-lang/backtrace-rs` | MIT OR Apache-2.0 | 7,321 | 2023-07-12 | +9 / −417 | Theseus capture and symbolisation backends | 0.3.77; no custom-OS hook | **upstream** for userland; a backend of our own for the kernel |
| T4 | Theseus `spin-rs` | fork of `zesterer/spin-rs` | MIT | 5,121 | 2023-05-24 | +7 / −26 | acquire-ordered counters; a read-guard release | crates.io `spin` 0.12.3 (2026-08-17) | **upstream** |
| T5 | Theseus `volatile` | fork of `rust-osdev/volatile` | MIT OR Apache-2.0 | 265 | 2021-05-24 | +4 / −233 | `derive(FromBytes)` on `Volatile<T>` — which lets drivers hold references into device memory | 0.6.1 (2024-06-06): `VolatilePtr` / `VolatileRef` | **upstream** |
| T6 | Theseus `DFQueue` | original | MIT | 789 | 2023-03-27 | — | a lock-free MPSC queue whose consumer marks items complete instead of popping | not on crates.io | **reference** |
| T7 | Theseus `uefi-bootloader` | original | **none** | 2,685 | 2023-03-23 | — | a UEFI application on an old `uefi` crate that loads `\kernel.elf`; no secondary cores | `bootloader` 0.11.17; Limine v12.11.3 | **skip** |

---

## 3. What each is, and why

### DragonOS (six)

* **`smoltcp`** — a hard fork that inverts ownership: its additions are built for DragonOS's
  kernel-owned buffers and routing, so porting them would be a redesign, not a cherry-pick;
  38 % of the added lines are tests; all of the fork's own commits come from one maintainer.
  Soliton takes upstream `smoltcp` 0.14.0 (ADR-014) and keeps the fork's feature list — a
  TIME-WAIT table, dynamic TCP buffers, path-MTU discovery, next-hop dispatch — as the list of
  what its own network domain will eventually need.
* **`virtio-drivers`** — upstream 0.13.0 is the crate to build `sol-driver-virtio` on. Four
  small ideas from the copy are worth re-implementing: a race-free notify enable, a teardown
  that detaches, checked queue ids, a queue constructor that takes a heap. Note that
  `VIRTIO_F_ACCESS_PLATFORM`, the RTC driver and virgl GPU support exist only on upstream
  `master`, 74 commits past the release.
* **`acpi-rs`** — upstream `acpi`. Soliton should follow the 7.0.0 pre-release line, which has
  the Linux-aligned RSDP handling and an AML interpreter in progress, or back-port two commits
  onto 6.1.1; 7.0.0 brings breaking API changes and a nightly pin.
* **`xarray`** — the live copy is inside Asterinas (`kernel/libs/xarray`), already in the reuse
  map. Neither tree carries a licence file; MPL-2.0 appears only in crates.io metadata, and
  the published crate needs nightly. Add the licence text before vendoring.
* **`libfuse`** — not Rust. For a FUSE-compatible protocol library in Rust the candidate is
  Asterinas's `aster-fuse` (MPL-2.0, 3,273 lines, low OS coupling — study `01`); the kernel-side
  FUSE interface header (`fuse_kernel.h`) is permissively licensed if a wire definition is
  needed.
* **`DADK`** — a build and packaging tool for DragonOS's Linux-ABI userland, GPL-2.0-only.
  Nothing to take.

### Asterinas (three)

* **`vostd`** — not a verified kernel and not a library: the place where Asterinas verifies its
  unsafe base. Specifications and proofs live in the same files rustc compiles, on
  `x86_64-unknown-none`; a verify workflow runs on four targets; the project-measured coverage
  is 7,175 of 20,256 executable lines — `sync` 87 % verified, `mm` 57 %, `task` 10 % — with
  50 % unverified and 3 % trusted (102 `external_body`, 29 `assume`, 4 `admit`). It verifies a
  *copy* of OSTD that the shipping kernel never references; fixes travel back as separate pull
  requests. Worth copying: the coding guidelines, the verified / unverified / trusted statistics
  pipeline, and the second CI run against upstream Verus.
* **`verus`** — take upstream. The fork exists to carry one verifier fix until upstream PR
  2921 merges, and to run a daily job that re-verifies `vostd` against upstream Verus.
* **`tpm-core`** — clean, small, `no_std`, no dependencies, no `unsafe`: FIFO (TIS) and CRB
  register interfaces, locality, command and response encoding, HMAC sessions, context
  bookkeeping, device start-up. But no measured boot — no PCR extend flow, event log, Quote,
  NV, key creation or device discovery — two unit tests, no CI, and a bounds panic found by
  reading after release 0.1.4 was published. Its "verified" variant is a stale side branch
  resting on 25 `external_body` sites. Not used by Asterinas main.

### Theseus (seven)

All seven have had no commit in twelve months, and Theseus pins each at its current head.

* **`wasmtime`** — upstream 51.0 has an official `no_std` path: the embedder implements
  `wasmtime-platform.h`. Always required: `wasmtime_tls_get` and `wasmtime_tls_set`. With
  custom virtual memory: the `wasmtime_mmap_*` family, `wasmtime_mprotect`,
  `wasmtime_page_size`, memory-image calls. With custom native signals: `wasmtime_init_traps`.
  Modules must be compiled ahead of time, because Cranelift and Winch need `std`.
* **`backtrace-rs`** — upstream 0.3.77 for userland. Upstream has no hook for a custom
  operating system, so the kernel's crash dumps need a backend of Soliton's own; the fork's
  two backends are the reference for its shape (206 added lines).
* **`spin-rs`** — upstream `spin` 0.12.3. Soliton's kernel has almost no locks by design
  (per-CPU state), so this is a small dependency.
* **`volatile`** — upstream 0.6.1. The fork's `derive(FromBytes)` on `Volatile<T>` is the
  enabler behind Theseus's unsound device-memory access (its issue #1107); upstream replaced
  that design with `VolatilePtr` / `VolatileRef`: an `unsafe` constructor from `NonNull`,
  `read` and `write` as the only accesses, no reference ever returned, and a
  `VolatileFieldAccess` derive.
* **`irq_safety`** — a pattern, not a dependency: `hold_interrupts()` returns a `!Send`
  `HeldInterrupts` guard that restores the previous interrupt flag on drop, and
  `MutexIrqSafe` disables interrupts only once the lock is observed free. Its sole dependency
  is `spin` 0.9; it needs nightly.
* **`DFQueue`** — "decoupled, fault-tolerant queue": a lock-free MPSC queue where the consumer
  peeks and marks items complete instead of popping them. Generic, no dependencies; a useful
  shape for a completion queue that must not drop an entry whose consumer crashed.
* **`uefi-bootloader`** — no licence file, a UEFI application on a five-year-old `uefi`
  revision, no secondary-core start. Limine (the plan's choice, ADR-017) does everything it
  does and adds multiprocessing boot, a direct map, 5-level paging and more architectures.

---

## 4. What this changes in the plan

| Plan item | Before | After |
|-----------|--------|-------|
| WebAssembly runtime (ADR-015, M4 work package 4.10) | "`wasmtime` is the extension runtime" | the upstream `no_std` host: implement its platform header (thread-local access mandatory; memory and trap hooks optional); modules compiled ahead of time when a package is installed, since the compilers need `std` |
| Device memory (`17` §3.6) | "cursor types that never form a reference" | upstream `volatile` 0.6's `VolatilePtr` / `VolatileRef`, which never form a reference — named as the dependency |
| Verification (ADR-020, M5 work package 5.4) | "Verus where it fits" | upstream Verus; a per-line verified / unverified / trusted statistics pipeline after `vostd`; a second CI run against upstream Verus so a verifier upgrade is gated on re-verification |
| virtio (M1) | "`virtio-drivers` as reference or direct reuse" | upstream 0.13.0 as the base; four queue ideas re-implemented; access-platform, RTC and virgl noted as master-only |
| ACPI (M2) | "`acpi` crate family" | follow the 7.0.0 pre-release line or back-port its RSDP fix; the AML interpreter is still a gap |
| Measured boot (`16` R-SEC-1; study `08` gaps) | open | still open — `tpm-core` offers command encoding only |
| Locks and crash dumps | unspecified | upstream `spin` 0.12; `HeldInterrupts` as a pattern; upstream `backtrace-rs` in userland and a kernel backend of our own |

---

## 5. Limits of this assessment

* Nothing was built, compiled or run; whether any of these repositories compiles today is
  unknown.
* The figures were produced by one researcher per organisation and were not re-checked by a
  second party, unlike the fifteen studies in this dossier.
* Not established: whether the DragonOS fork changes were ever offered upstream as pull
  requests; whether the `xarray` package on crates.io matches its git tree; how complete the
  `acpi` 7.0.0 AML interpreter is; whether `tpm-core` has ever talked to a device or a
  simulator; why the Verus fork's `main` has not absorbed upstream since 2026-11-26.
* Method note for anyone repeating this: fetching a shallow upstream into a shallow fork clone
  truncates the fork's own history — deepen from the fork's remote first.
