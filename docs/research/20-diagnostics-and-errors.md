# 20 — Error, warning, info and diagnostics subsystem

| | |
|---|---|
| Status | v1 (2026-12-01); decision in [`../plan/18-decisions.md`](../plan/18-decisions.md) ADR-026 |
| Question | the owner asked (2026-12-01): analyze the error/warning/info handling subsystems of reference projects and design or adopt the best-in-class solution for Soliton — fast, convenient, flexible, short at call sites, yet descriptive in output |
| Method | source audit of eleven OS and kernel trees (`iritur-f`, `asterinas`, `redox`, `relibc`, `edos`, `theseus`, `dragonos`, `hubris`, `fuchsia`/Zircon, `linux`), official FXT and `defmt` specs, and 2026 crates.io error/logging metadata; static analysis (budgets are design targets pending M1 claims) |
| Sources | full notes with per-claim file/line citations: [`20-notes-diagnostics-and-errors.md`](20-notes-diagnostics-and-errors.md) |

---

## 1. The thesis: split costs along the boundary Soliton already draws

Every existing system in the survey makes an unnecessary trade:

* **Text-based kernel loggers** (Linux `printk`, Asterinas, DragonOS, edos, Redox, Theseus)
  pay formatting on target, lose machine structure, or worse — **allocate or lock on the
  log path** (edos allocates a `String` per log entry into an `ArrayQueue`; Redox and
  Theseus hold mutexes on the log path) `[CODE edos/kernel/src/logs.rs; b1-redox-kernel/src/log.rs; theseus/kernel/logger/src/lib.rs]`.
* **Fixed binary rings** (Hubris `ringbuf!`, F's wait traces) stay zero-alloc and
  lockless, but give up narrative formatting, monotonic timestamps, and hierarchical spans
  `[CODE b1-hubris/lib/ringbuf/src/lib.rs; iritur-f/abi/src/trace.rs]`.
* **Flat integer errnos** (Redox, Linux, Zircon `zx_status_t`) stay tiny on the wire, but
  conflate causes (`EINVAL` names nothing) and lose provenance; **stringly errors**
  (Theseus: **383 `Result<_, &'static str>` across 115 kernel files vs 14 typed-error
  files** `[CODE rg theseus/kernel]`) prove that unless typed errors are *shorter* to write
  than `Err("...")`, developers fall back to unmatchable strings.
* **Rich error-report crates** (`anyhow`, `miette`, `error-stack`, `rootcause`) produce
  great human diagnostics, but allocate and pull heavyweight trees — unacceptable inside
  the kernel or hot paths.

Soliton refuses the trade by splitting the subsystem along its existing trust/allocation
boundary: **8-byte `Copy` errors and lockless 32-byte binary diagnostic rings below the
boundary; pointer-sized causal trees, compact TLV chains, and rich span rendering above it**
(ADR-026).

---

## 2. What the source audit established

### 2.1 Error representation across OSes and 2026 Rust crates

| System / Crate | Representation & Size | What to adopt or avoid |
|---|---|---|
| **F (`iritur-f`, A18)** | Wire `-((domain<<16)\|code)` + `Cqe.ext` detail; **6 closed domains** (`AUTHORITY`, `ADMISSION`, `RESOURCE`, `PEER`, `ARGUMENT`, `DEVICE`); cancellation (`CANCELLED`) and `SHORTFALL` are flags, never errors `[CODE abi/src/lib.rs:276–546]` | **Adopt verbatim.** Strongest discipline in the set: every code argues *why this domain and not the neighbour* (R08), and `detail` answers the caller's next question (e.g., highest supported version). |
| **Asterinas** (`8c3943b21`) | `ostd::Error` (7-variant `Copy`); kernel `Error { errno, &'static Location }` = **2 words** (`2dc99cdf9`). In Nov 2026 (`289f59fff`), **deleted `return_errno_with_message!`** in favour of `errno!(EINVAL, "doc-only msg")` (message neither evaluated nor stored) `[CODE kernel/core/src/error.rs]` | **Adapt and improve:** adopt the doc-only construction macro, but emit `file:line` into the binary diag ring instead of storing `Location` inside `Error`, cutting `Result<T, SolError>` from `T + 16` to **`T + 8`**. |
| **Hubris** (`969bac2b`) | `Copy` service enums deriving fixed-size wire codecs (`hubpack`) + **`#[derive(counters::Count)]`** `[CODE drv/sprot-api/src/error.rs]` | **Adapt:** `#[derive(SolErrorMap)]` generates both `From<E> for SolError` and per-variant state-tree refusal counters automatically. |
| **Zircon & edos** | `zx_status_t` generated from `errors.fidl` by `zither`; edos `errnos!` macro generates enum + `ALL_ERRNOS` + `name()` from one list `[CODE errors.h; edos/kernel/src/syscalls/mod.rs:775–810]` | **Adopt:** generate Rust constants, `.sol_diag` tables, `docs/errors.md`, and `relibc` POSIX `STR_ERROR` from **one** `kernel/abi/errors.toml`. |
| **Linux `netlink_ext_ack`** | `(errno, static msg, bad_attr offset)` + automatic tracepoint on error `[CODE include/linux/netlink.h:70–114]` | **Adopt idea:** error construction emits a diagnostic event; `ARGUMENT` detail names the offending field. |
| **Theseus** (`1fbfe567`) | 383 `Result<_, &'static str>` vs 14 typed-error files `[CODE]` | **Warning:** ergonomics must beat `Err("...")` or typed errors fail in practice. |
| **2026 Rust crates** (`crates.io`) | `thiserror` 2.0.21 (`no_std`, `core::error::Error`); `miette` 7.6.0 (spans/codes/help, Apache-2.0); `rootcause` 0.13.0 (pointer-sized `Report`, error **trees**, MSRV 1.89); `exn` 0.3.1 (`no_std + alloc` typed error trees) | **Adopt selectively:** `thiserror` 2 in services/CLI; evaluate `rootcause`/`exn` for boundary `Report` trees; `miette` **host/CLI (`sol diag render`) only**, never linked into OS components. |

### 2.2 Logging, tracing and telemetry across OSes

| System | Mechanism | Verdict for Soliton |
|---|---|---|
| **Ferrous `defmt` 1.2.0** | Format strings interned in ELF section; target emits index + raw binary args `[DOC defmt book]` | **Adopt mechanism, build our own:** `defmt` is MCU-only (single global logger, custom linker script, no timestamps/CPU IDs/spans, no multi-image merge for `dlopen`). |
| **Hubris `ringbuf!`** | Compile-time typed `Copy` event rings, dedup, per-variant counters, offline `humility`/GDB decode `[CODE lib/ringbuf/src/lib.rs]` | **Adapt:** add monotonic timestamp delta, CPU ID, span ID, and unified journal drain. |
| **Fuchsia FXT** | 64-bit word-aligned binary trace container; 16-bit string & 8-bit thread interning; sequential lossy-tolerant records carrying **both logs and scheduler events** `[DOC fuchsia.dev trace-format]` | **Adopt as journal/trace container format** (specification only, zero external dependency). |
| **Linux `printk_ringbuffer` + tracepoints** | Lockless descriptor states (`state_var`), `fail` counter, NMI/panic safety; `static_branch_unlikely` NOP patching `[CODE printk_ringbuffer.h; jump_label.h]` | **Adapt** lockless drop counters + NMI/panic emergency lane; use **atomic per-category bitmask** (~1–2 ns target) instead of W^X-hostile text patching (reversal condition recorded). |
| **Tokio `tracing` 0.1.44** | Callsite metadata, structured key-value fields, hierarchical spans, compile-time `max_level_*` stripping | **Adopt concepts, not crate in kernel:** `&dyn Subscriber` dispatch and `std` assumptions are wrong for the frame; keep its structured-field + span UX. |
| **F `state.rs` (A27)** | Live typed read-only state tree published per component; byte-hashed snapshots | **Already adopted:** bridge every `err!` to its matching refusal counter so tests, claims, and humans read one truth. |

---

## 3. Best-of-the-best Soliton design (ADR-026)

### 3.1 Tier 1 — `sol-abi::Error` (wire & kernel, `no_std`, zero alloc)

```rust
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SolError {
    pub domain: u8,   // 1..=6 (F A18 closed domains); 0 = INTERNAL (kernel-only, never on wire)
    pub flags: u8,    // in-process modifiers (e.g. PARTIAL); cancellation stays a completion flag
    pub code: u16,    // per-service code space generated from kernel/abi/errors.toml
    pub detail: u32,  // per-domain contract (cap index, limit, highest version, field id, device status)
}
const _: () = assert!(core::mem::size_of::<SolError>() == 8);
```

* **Call-site ergonomics (shorter than `Err("...")`):**
  ```rust
  return Err(sol_err!(RESOURCE::QUOTA_EXHAUSTED, detail = left, "frame quota while pinning"));
  ```
  The string literal is compile-time documentation only (zero runtime bytes, Asterinas
  `289f59fff`); when the category's runtime mask is set, the macro emits one 32-byte
  diagnostic record with `file:line` into the per-CPU ring. `Result<T, SolError>` stays
  `size_of::<T>() + 8`.
* **Service boundary enums:** `#[derive(SolErrorMap)]` generates `From<LocalErr> for SolError`
  and bumps the component's state-tree refusal counter automatically.
* **Cross-IPC causal chains:** the wire carries only `SolError`; a service returning a
  causal trail writes a compact TLV `[root_code, n, (code_id, file_id, line)...]` into an
  already-registered buffer (ADR-004 — never allocating in the kernel).
* **Single-source codegen:** `kernel/abi/errors.toml` generates Rust constants + `Display`
  names, `.sol_diag` static descriptors, `docs/errors.md`, and `relibc` POSIX `STR_ERROR`.

### 3.2 Tier 2 — `sol-diag` + `soliton-logs` (deferred binary logging & spans)

* **Ergonomic call sites:**
  ```rust
  sol_diag::category!(static NET = "net"; level: Info, ring: 4096);
  let _s = span!(NET, "rx_poll", queued = q);
  info!(NET, "interface up", mtu = mtu, ifindex = idx);
  warn!(NET, "rx ring overrun", dropped = d);
  err!(NET, SolError::new(DEVICE::DMA_ERR, status), "tx timeout on queue {}", q);
  ```
* **Zero-format 32-byte `DiagRecord` (`#[repr(C, align(8))]`):**
  `{ desc: u32, span: u32, t: u32, meta: u32, a: u64, b: u64 }` — `desc` indexes the
  image's non-loaded `.sol_diag` ELF section holding format templates, field signatures,
  source locations, and stable codes (`SOL-D03-0007`).
* **Transport & panic safety:** per-CPU lockless SPSC rings following ADR-004 (no locks,
  cache-line-separated cursors, Release/Acquire, epoch), lossy by policy with explicit
  in-stream `dropped` records, plus a per-CPU **NMI/panic emergency lane** drained first by
  `soliton-crash`. Timestamps come from the user-mode TSC page (epoch record every 4,096
  entries for 32-bit delta reassembly).
* **Filtering:** compile-time `max_level_*` features strip disabled levels completely;
  runtime filtering checks one `AtomicU32` per-category bitmask (`load; test; branch`).
* **One stream, five consumers:**
  1. `soliton-logs` (isolated service) maps every component's ring read-only, orders by
     `(t, cpu)`, and writes an **FXT-shaped binary journal**.
  2. `sol logs` renders colored text, `--jsonl`, and `--perfetto` flamegraphs.
  3. `sol diag render` decodes TLV error chains and renders `miette`-grade source spans for
     TOML/KDL/manifests/CLI (host/CLI only — `miette` is never linked into OS components).
  4. `tools/scripts/gdb/soliton_gdb.py` walks `.sol_diag` symbols to dump rings offline
     after crashes (Hubris `humility` model).
  5. Every `err!` increments the matching F A27 state-tree counter — keeping test oracles,
     claims, and human logs strictly consistent.

### 3.3 Design budgets (targets gated at M1/M3 per I8)

| Metric | Target |
|---|---|
| Disabled event (bit clear) | ≤ 2 ns (one L1 load + test + branch) |
| Enabled event (steady state) | ≤ 50 ns (TSC + 32-byte store + index bump; zero alloc/lock/fmt) |
| `Result<T, SolError>` size | `size_of::<T>() + 8` (const-asserted) |
| Kernel diag RAM | ≤ 64 KiB total (4–16 KiB per CPU) |
| `.sol_diag` ELF section | ≤ ~2 % of `.text` (not loaded into runtime RAM) |
| Steady-state kernel entries & allocations for logging | **0** (invariant I1, policy lint) |

---

## 4. Criteria scores (ADR-026 options)

Mapped to the dossier's `00-methodology.md` §5 weights (full 7-criterion diagnostic table in
`20-notes` §C.7):

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Weighted |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| A. `log` + `anyhow` | 2 | 5 | 4 | 2 | 2 | 4 | 2 | 2.85 |
| B. `tracing` + `thiserror` as-is everywhere | 3 | 4 | 4 | 3 | 4 | 4 | 4 | 3.55 |
| C. `defmt` as-is everywhere | 3 | 3 | 3 | 4 | 2 | 3 | 3 | 3.10 |
| D. Hubris `ringbuf!` style only | 4 | 3 | 3 | 4 | 3 | 3 | 4 | 3.55 |
| **E. Soliton unified two-tier (`SolError` + `sol-diag` + FXT + boundary `Report`/`miette`)** | 5 | 4 | 4 | 5 | 5 | 4 | 5 | **4.65** |

---

## 5. Open risks and not verified

* **Multi-image `.sol_diag` merging (`dlopen`/Mesa):** per-image header records keyed by
  image hash resolve descriptor-index collisions across DSOs; prototype in M3.
* **Bitmask vs jump labels:** if L1 cache pressure pushes disabled checks past 2 ns on the
  reference machine, kernel-only static-key patching is the reversal path.
* **Not verified (static study):** all nanosecond overhead figures (ours, `tracing`,
  `defmt`, static keys) are design targets or `[CLAIM]`s pending M1 `gungraun`/PMC
  measurements; Fuchsia Inspect's VMO layout timed out on fetch (FXT *was* verified from
  official spec); `rootcause`/`exn` runtime internals were read from docs/crates.io, not
  benchmarked.

## 6. Sources

* Full notes with per-file/line citations across eleven OSes and crates.io (2026-12-01):
  [`20-notes-diagnostics-and-errors.md`](20-notes-diagnostics-and-errors.md).
