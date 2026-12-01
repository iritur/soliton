# Study 20 — Error, Warning, Info & Diagnostic/Logging Subsystems

Status: COMPLETE (2026-12-01).
Researcher: study-20-diagnostics.
Scope: (A) error representation, propagation, reporting — kernel `no_std`, ABI wire, services, UI, CLI; (B) logging/warnings/info/tracing/telemetry; (C) best-of-the-best synthesis for Soliton (`sol-diag` + `sol-abi::Error` + `soliton-logs`).

Tag legend: [CODE path@repo] read in a cloned source tree · [DOC url] official documentation or crates.io metadata · [CLAIM url/statement] published claim without verified evidence · [INFERRED] my reasoning (premises stated) · [POST url] published claim WITH numbers.

Soliton context read: `/home/dimmus/soliton/docs/research/06-f-decisions.md` (A18, A27 rows), `/home/dimmus/soliton/docs/plan/17-architecture.md` (§3.2 `Log` object, §3.4 ring rules, §4.4 state and diagnostics, §12 efficiency table). **No file under `/home/dimmus/lumen` was read or modified.**

Repos used (HEAD at time of reading):
`asterinas@8c3943b21`, `b1-redox-kernel@8d5f7753`, `b1-relibc@fb9c8eb0`, `edos@3580f7d`, `theseus@1fbfe567`, `dragonos@cf2dd5db`, `b1-hubris@969bac2b`, `b5-fuchsia@c44e0552`, `b4-linux@fe6ff8d5`, `verify-effmem-linux` (full Linux printk tree), `iritur-f@773b4f4`, `b2-rust@75a3786` (partial: `library/std` only).

---

## 0. Soliton's standing context (what is already decided)

| Fact | Source |
|---|---|
| A18 **ADOPT**: structured errors `-((domain<<16)\|code)`, six domains; "cancellation is not an error"; 26 refusal counters gate | [DOC /home/dimmus/soliton/docs/research/06-f-decisions.md:213] |
| A27 **ADOPT**: every component publishes a typed state tree; schema written before first instruction; "diagnostics, the test oracle and a person read the same answer" | [DOC 06-f-decisions.md:222] |
| Architecture §4.4: "Errors are structured — a domain and a code — and cancellation is not an error (F A18). Peers negotiate a floor, a ceiling and features; nobody demands equality (F A19)." | [DOC /home/dimmus/soliton/docs/plan/17-architecture.md:327–332] |
| §3.2 kernel object table: `ExceptionPort, Log` — "faults and debugging; structured kernel log" | [DOC 17-architecture.md:100] |
| §3.4 ring rules (per-client bounded rings, no locks in shared memory, Release/Acquire publish, copy-out-then-validate, epoch, NEED_WAKEUP doorbell) — the transport any logging ring must reuse | [DOC 17-architecture.md:131–147] |
| §12 efficiency: "Kernel entries: zero on a steady-state UI frame…"; "Locks: none on a hot path; per-CPU state"; "Instruments: a frame-phase profiler with an allocation counter exists before any optimisation does" | [DOC 17-architecture.md:452–475] |
| Components list includes `logs` and `crash` services; "isolated by default … policy, logs, crash — blast radius" | [DOC 17-architecture.md:22, 306] |

So the synthesis below is constrained: the error wire format is F's A18 (already adopted), the state tree is F's A27 (already adopted), and the log pipeline must be lockless, per-CPU, zero-kernel-entry on steady-state frames, and consumed through a `logs` component.

---

# Part A — Error representation, propagation & reporting

## A.1 F (iritur-f) — the six-domain structured error (Soliton's A18 source)

**Wire encoding.** A negative `Cqe.result` is `-((domain << 16) | code)`; `Cqe.ext` (a full `u64`) carries a per-domain detail; `Cqe.flags` is where non-error outcomes live [CODE iritur-f/abi/src/lib.rs:190–238, 307–318].

```rust
// abi/src/lib.rs — the whole packing story, const, 4 instructions
pub const fn pack(domain: u8, code: u16) -> i32 {
    -(((domain as i32) << 16) | code as i32)
}
pub const fn unpack(result: i32) -> Option<(u8, u16)> {
    if result >= 0 { return None; }
    let raw = result.unsigned_abs();
    Some((((raw >> 16) & 0xFF) as u8, (raw & 0xFFFF) as u16))
}
```
[CODE iritur-f/abi/src/lib.rs:532–546]

**Six domains, closed forever** — "a service may add codes freely and may not add domains. Six is a number that fits in the head, which is the property `errno` lost by growing" [CODE abi/src/lib.rs:307–343; DOC iritur-f/docs/rfc/0010-structured-errors.md]:

| Domain | Meaning | Detail word (per-domain contract) |
|---|---|---|
| `AUTHORITY` (1) | capability missing/wrong right | offending capability index |
| `ADMISSION` (2) | reservation refused | e.g. largest budget that would have been granted; bytes the account holds; the class field as written; core index |
| `RESOURCE` (3) | quota/budget/device limit | the limit |
| `PEER` (4) | peer gone/restarted/version | new epoch; **highest version the refusing side speaks** ("its ceiling rather than its floor, because the refused peer's question is *what would I have had to say*"); missing feature bits; last occupant's epoch |
| `ARGUMENT` (5) | malformed entry | the offending field |
| `DEVICE` (6) | hardware failure | the device's own status |

**Domain assignment discipline (R08)** is the part most imitators miss: F documents, per code, *why* it is in its domain and not the neighbouring one. Example: `ADMISSION::NOT_HELD` — "refused rather than served at the ceiling with a flag, because a caller that lost nothing by writing `HARD` would write it on every entry … the entry is well-formed; what it asks for is a promise nobody made to its author" [CODE abi/src/lib.rs:373–379]; `ADMISSION::NO_STATE_TREE` vs `ARGUMENT` — "the record is well formed and the supply is sound. What is missing is something the component has to have declared before it starts" [CODE abi/src/lib.rs:409–425]; `ADMISSION::NO_RUNG` against `DEVICE`'s pull — "nothing failed … a machine that satisfies no rung's requirement is refused a compositor rather than given the lowest one, because a refusal is answerable" [CODE abi/src/lib.rs:427–451]. Each code's doc comment names the task that added it — the error catalogue is an audited ledger, not a dump.

**Cancellation is a flag, not an error.** `cflags::CANCELLED = 1 << 1`; also `SHORTFALL = 1 << 2` ("the operation ran, and ran below what the entry asked … Not an error, because the request completed — but never silent") and `NOTICE = 1 << 3` [CODE abi/src/lib.rs:276–305]. RFC 0010: "**Cancellation is a completion flag, not an error code** … **Partial completion is an explicit count**, never inferred from a short result" [DOC rfc/0010-structured-errors.md:22–26]. `NO_CQE` refuses success completions but still delivers refusals: "a bug the system agreed to keep quiet about" [CODE abi/src/lib.rs:248–259].

**Success carries its own telemetry**: `Cqe.timestamp` — "when the service actually finished the work … Eight bytes that give whole-system deadline accounting with no instrumentation build" [CODE abi/src/lib.rs:227–233].

**The state tree is where refusal counters live** (A27): hierarchical typed tree, node = live word in a published mapping; kinds SUBTREE/COUNTER/GAUGE/MOUNT; per-node atomicity with published skew timestamps; byte-hash snapshots; schema block with permanent node ids; `ADMISSION::NO_STATE_TREE` refuses any component that does not publish one [CODE abi/src/state.rs:1–180; DOC rfc/0013-state-tree.md]. "A writable state tree is a control plane … an authority path that has escaped the capability system" — mutation only via capability-gated ring opcodes [DOC rfc/0013-state-tree.md:146–152].

**Frame wait traces** (a third channel — between logs and state): fixed-width records of every wait a frame entered, with `dropped_waits` counter and `complete: false` when truncated ("a trace that could silently drop one would make *names every wait* a sentence with no observation behind it"), **no clock in the record** so a trace is byte-identical for one seed — durations would go "in a second record keyed by the entry ordinal" [CODE abi/src/trace.rs:1–150].

**Kernel-side logging**: deliberately minimal — serial port + boot-log-on-framebuffer ("the frame draws the log when nothing else can", RFC 0081; A51 **ADOPT** in dossier); "Two cores writing to one serial port produce interleaved" output accepted at bring-up; observability load-bearing is the state tree, not print [CODE kernel/src/screen.rs:874–986, smp.rs:496; DOC 06-f-decisions.md A51 row].

**Verdict for Soliton**: A18 is already adopted — this study confirms it is the best wire error design in the survey set (see scoring §C.7). What F lacks and Soliton must add: an ergonomic in-process error type for components (F's services speak raw `pack`), a userland `Report`/causal chain for boundaries (CLI/UI/config), and a real deferred log pipeline (F leans on state tree + serial only; its own docs concede bring-up logging is interleaved serial lines).

## A.2 Asterinas — errno + `#[track_caller]` location, and the macro refactor

**Two-layer error model.**
- `ostd::Error`: a 7-variant `Copy` enum (`InvalidArgs, NoMemory, PageFault, AccessDenied, IoError, NotEnoughResources, Overflow`) for the底层 kernel crate [CODE asterinas/ostd/src/error.rs:5–22].
- `aster_kernel::error::Errno`: full 133-value POSIX `Errno` as `#[repr(i32)]` enum; `Error { errno: Errno, location: &'static Location<'static> }` — **two machine words on x86-64**, stated verbatim in the commit that introduced it: "Replace the stored message with the construction location … This keeps both Error and Result<(), Error> at two machine words on x86-64. Track callers through constructors and conversions from external errors. Preserve the original location when propagating" [CODE asterinas/kernel/core/src/error.rs:159–194; CODE git show 2dc99cdf9].

**The 2026-11 macro refactor is the important precedent.** Commit 289f59fff "Introduce `errno!` and replace kernel error return macros": `return_errno!` / `return_errno_with_message!` were **removed**; the replacement is

```rust
errno!(EINVAL)                    // bare
errno!(EINVAL, "Bio is too big")  // message documents the source, is neither evaluated nor stored
return Err(errno!(...))           // explicit at call site
```
"Construct errors with errno!(EINVAL) or errno!(EINVAL, \"message\"), keeping existing messages as source documentation without evaluating or storing them. Resolve variant names inside the macro so callers need not import Errno variants" [CODE git show 289f59fff; CODE kernel/core/src/error.rs:196–205].

That is a measured trade: the descriptive string costs **zero runtime bytes** (compile-time documentation only) and the debug info lives in `Location::caller()` instead. Compare the old style — `return_errno_with_message!(Errno::EINVAL, "…")` — which F's survey brief mentions; Asterinas itself deleted it in favour of shorter call sites.

**Bridge layer**: one `impl From<ostd::Error> for Error` mapping 7 variants to errnos; dozens of per-crate `From` impls (block, io_util, cpio, utf8…) each mapping a crate enum to errno+message [CODE kernel/core/src/error.rs:220–360].

**Verdict**: adopt the *shape* — small `Copy` core error + `#[track_caller]` + a construction macro with optional compile-time-only message. Improve on it: Soliton's error stays 1 word on the wire (4-byte packed) and 8 bytes in-process (domain/code/flags/detail), and the location is not stored in the error at all — it is emitted once into the diag ring at construction (§C.2), so `Result<T, SolError>` never exceeds `size_of::<T>() + 8`.

## A.3 Redox — the thin errno wire, mux/demux

`syscall::Error { errno: i32 }` — a 4-byte `Copy` struct, nothing else. `mux`/`demux` translate between `Result<usize>` and the raw syscall return (`-errno as usize`), with a static `STR_ERROR` table for `text()` [CODE b1-redox-kernel/syscall/src/error.rs:1–58]. libredox/relibc use `Error::mux(...)` at every syscall shim and `Error::new(EINVAL)` inline [CODE b1-relibc/src/platform/redox/libredox.rs:52,302–345]. Kernel logging is a `Mutex<VecDeque<u8>>` 1 MiB byte ring served via a `log` scheme + serial + VGA — plain text, locks on the write path [CODE b1-redox-kernel/src/log.rs:7–66].

**Lesson**: maximal ABI simplicity and POSIX compatibility, but the single integer is exactly the flat space F's RFC 0010 rejects ("`EINVAL` is the most common answer a Linux syscall gives and it names nothing at all" [DOC iritur-f rfc/0010:30–34]). Redox's own kernel needs `preserve` flags and scheme-level reading to get anything structured.

## A.4 edos — errno enum + per-module typed errors, userland-visible errno slot

- `errnos!` declarative macro generates the `Errno` enum **plus** `ALL_ERRNOS` and `name() -> &'static str` "so the values and names reach userspace without a second copy of the list" [CODE edos/kernel/src/syscalls/mod.rs:775–810].
- Kernel internals use richer per-module enums (`VmaError`, `ElfLoadError`, `UAccessError`, `SharedMemoryError`, `StackSetupError`, `DevFsError`…) converted to `Errno` at the syscall boundary [CODE edos/kernel/src/memory/vma.rs:126, loader/mod.rs:82, fs/mod.rs:69, thread/mod.rs:86].
- Threads carry `errno: Errno` slots (`Errno::Clear = 0` default) — errno-as-thread-state like POSIX, not per-call returns [CODE edos/kernel/src/thread/mod.rs:76, thread.rs:1278].

**Lesson**: the "typed inside, errno at the boundary" pattern is exactly what a POSIX personality needs; Soliton's relibc-equivalent will need the same converter wall.

## A.5 Theseus — measured: `&'static str` errors dominate, typed errors are rare

Measured on the actual tree: **383 occurrences of `Result<_, &'static str>` across 115 files in `kernel/`, vs 14 files with typed error enums** [CODE rg count theseus/kernel@1fbfe567]. Theseus historically argued `&'static str` is cheap (no alloc, unique call-site strings), but the cost is un-actionable errors: callers cannot match on variants, and the same string repeats at every propagation site. Its `kernel/logger` is the `log` crate facade over serial writers with an early fixed buffer, `IrqSafeMutex`, and per-writer `Vec<Arc<IrqSafeMutex<dyn Write>>>` [CODE theseus/kernel/logger/src/lib.rs:1–140].

**Lesson**: a zero-cost *typed* path must be as short as `Err("msg")` or engineers will not use it — hence Soliton's 1-line macro ergonomics requirement (§C.2). Theseus is the counter-example that keeps the ergonomics bar honest.

## A.6 DragonOS — POSIX enum + structured kernel-side log records

- `SystemError`: `#[repr(i32)]` enum of the full errno set (bilingual doc comments), `FromPrimitive`/`ToPrimitive` [CODE dragonos/kernel/crates/system_error/src/lib.rs:9–120].
- Kernel logging: `log` crate facade; `KernelLogger::log` writes **both** a kmsg-style bounded ring (`BoundedLogRecord`, capacity-bounded, UTF-8-boundary-safe truncation with a unit test) and, above a console threshold, a colourized console line with `(file:line)` prefix [CODE dragonos/kernel/src/libs/printk.rs:251–345].
- `klog_types::AllocatorLog`: `#[repr(C)]` fixed-layout record {id, type, time, source, pid, crc64 checksum} with `validate_checksum()`/`is_valid()` over a `StaticThingBuf` — a kernel-side *binary, checksummed* event ring for allocator forensics [CODE dragonos/kernel/crates/klog_types/src/lib.rs:10–100].

**Lesson**: DragonOS independently arrives at (a) facade macros, (b) bounded UTF-8-safe text ring, (c) binary typed records with checksums for post-mortem — i.e. it already wants Soliton's two-tier design but implements the binary tier ad hoc for one subsystem.

## A.7 Hubris (Oxide) — error enums that cross the wire and count themselves

`SprotError` — a `Copy` enum of *wrapped child error enums* (`Protocol(SprotProtocolError), Spi(SpiError), Update(…), Sprockets(…), Watchdog(…)`) deriving `Serialize, Deserialize, SerializedSize` (hubpack — fixed-size wire), `counters::Count`, with manual `From<SprotError> for SpError` / `for RotError` mapping tables per remote peer [CODE b1-hubris/drv/sprot-api/src/error.rs:27–74]. Every error enum in Hubris's APIs follows this: `Copy + hubpack + Count`.

**Lesson**: this is the best *userland/service* error pattern in the set: typed, copyable, fixed-size-serializable across IPC, and every variant has a counter by derive. Soliton's component-boundary error derive should do all four at once (§C.2).

## A.8 Fuchsia / Zircon — flat negative status, generated, plus FIDL domain errors

- `zx_status_t`: `ZX_OK (0)` + ~50 `ZX_ERR_*` negative-i32 defines — **generated** ("DO NOT EDIT. Generated from FIDL library zx (//zircon/vdso/errors.fidl) by zither") [CODE b5-fuchsia/zircon/system/public/zircon/errors.h:1–10]. Note `ZX_ERR_CANCELED (-23)` *is* a status — F's A18 refuses exactly that conflation.
- FIDL methods declare `error Status` or **domain-specific error enums** in the protocol — richer than the flat status where it matters [CLAIM knowledge; consistent with errors.h generation].
- Kernel debuglog: `zx_debuglog_write/read`, `LOG_RECORD_MAX = 256` byte plain-text records, resource-gated handle [CODE b5-fuchsia/zircon/vdso/debuglog.fidl:6–100].
- **FXT (Fuchsia Trace Format)** — verified from the official spec [DOC https://fuchsia.dev/fuchsia-src/reference/tracing/trace-format]: 64-bit word-aligned records; header word = 4-bit type + 12-bit size-in-words (+ type bits); 16-bit **string refs** (MSB=0 → index into per-provider string table, max 32767; MSB=1 → inline); 8-bit **thread refs** (index into 255-entry thread table or inline koid pair); event record = timestamp + thread + category + name + up to 15 typed args; event types Instant/Counter/Duration begin/end/complete/Async begin/instant/end/Flow begin/step/end; **log record (type 9)** embeds syslog lines inside a trace archive; scheduling records (context switches, wakeups); "records are written sequentially so partial traces survive abnormal termination"; consumers must tolerate unknown record types by skipping to the record boundary. Magic `0x16547846`.
- **Inspect**: VMO-backed typed state tree (the A27 cousin) — see Not verified (fetch failed; format details from knowledge only).

**Lesson**: (1) *generate* the error catalogue from a single source (zither pattern) — Soliton should do the same from a manifest (§C.4); (2) FXT's interning + 8-byte alignment + lossy-tolerant sequential records is the best-documented binary trace format in the set and the right template for `.sol_diag`.

## A.9 Linux — extack: structured errors across the syscall boundary

`struct netlink_ext_ack { const char *_msg; const struct nlattr *bad_attr; const struct nla_policy *policy; const struct nlattr *miss_nest; u16 miss_type; u8 cookie[…]; char _msg_buf[…] }` with `NL_SET_ERR_MSG(extack, msg)` storing a **static** string and firing a tracepoint (`do_trace_netlink_extack`) on every use; `NL_SET_ERR_MSG_FMT` splices format into a bounded buffer [CODE b4-linux/include/linux/netlink.h:70–114]. This is the only mainstream-kernel mechanism that returns *(errno, message, bad-attribute-offset)* triple across the syscall boundary — i.e. F's detail-word idea, generalized to "point at the offending request field". `-errno` itself needs no comment.

## A.10 Rust error ecosystem, 2026 (live crates.io metadata, fetched 2026-12-01)

| Crate | Ver | License | MSRV | no_std | Model | Key fact |
|---|---|---|---|---|---|---|
| thiserror | 2.0.21 | MIT/Apache-2.0 | 1.77 | **yes** (default = `std`, disable for no_std; `core::error::Error` since 1.81) | derive for enum errors | "derive(Error)"; the standard typed-errors crate [DOC crates.io/api/v1/crates/thiserror] |
| snafu | 0.9.2 | MIT/Apache-2.0 | 1.65 | yes (disable `std`) | context selectors | richer than thiserror (context, backtraces, provider API unstable) [DOC crates.io/…/snafu] |
| anyhow | 1.0.105 | MIT/Apache-2.0 | 1.68 | std-gated | type-erased chain | "Flexible concrete Error type built on std::error::Error" [DOC] |
| eyre | 0.6.14 | MIT/Apache-2.0 | 1.65 | std-gated | anyhow + customizable Report handler | [DOC] |
| miette | 7.6.0 | Apache-2.0 | 1.70 | no | graphical diagnostics protocol: source spans, error codes, help text, URLs, fancy renderer | 67 versions by zkat; `fancy` feature pulls backtrace/terminal/unicode deps [DOC crates.io/…/miette] |
| ariadne | 0.6.0 | MIT | n/a | no | self-contained pretty diagnostics (arpeggio-style) | [DOC] |
| error-stack | 0.8.0 | MIT/Apache-2.0 | 1.83 | tagged no_std, but `std` default and required by backtrace/eyre/spantrace | context + type-erased **attachments**, causal tree | hashbill/hash [DOC] |
| rootcause | 0.13.0 (2026-06-14) | MIT/Apache-2.0 | **1.89** (edition 2024) | `std` feature only | **pointer-sized `Report`, error trees** (not just chains), optional typing, hooks (creation+formatting), `ReportCollection` for multiple children, `Cloneable` and `Local` markers; compat adapters for anyhow1/error-stack05–07/eyre06 | rootcause-rs/rootcause [DOC crates.io + README fetch] |
| exn | 0.3.1 (stable), 0.4.0-rc.1 (2026-08-25) | Apache-2.0 | 1.85 | no_std + alloc ("soft guarantee") | context-aware concrete error on `core::error::Error`, **tree** of typed context, type-erasure when a single type can't be named | fast/exn [DOC crates.io + README fetch] |
| defmt | 1.2.0 | MIT/Apache-2.0 | 1.81 | yes | deferred formatting: interned format strings, device sends indices+binary args | "Output object format must be ELF", custom linker script, host decoders (defmt-decoder/print), transports RTT/ITM/semihosting [DOC defmt book + crates.io] |

**Stack-size discipline** (the survey's specific worry): `size_of::<Result<T, E>>` — Redox `Error` = 4 B; F packed error = 4 B on the wire, `Cqe` detail is out-of-band; Asterinas `Error` = 16 B (errno enum 4 + fat `&'static Location` 8 + tag ⇒ 2 words as stated in commit 2dc99cdf9); `anyhow::Error`/`eyre::Report` = 8 B (thin pointer to heap); `rootcause::Report` = pointer-sized [DOC README]; `error-stack::Report` = 8 B (heap context stack). The failure mode to design against is *not* pointer-chasing — it is an enum error that accretes a `String`/`Location`/`Backtrace` inline and doubles every `Result` on the stack. Both Asterinas commits and rootcause's design exist purely to cap this.

**core::error::Error stable since Rust 1.81** [CLAIM; not verifiable in the partial local rust checkout — only `library/std` present].

---

# Part B — Logging, warnings, info, tracing & telemetry

## B.1 Ferrous `defmt` — deferred formatting by interning

Mechanism (official book): "instead of converting e.g. 255u8 to the string \"255\" on the device, the raw binary value is transmitted. String literals are collected into a table at compile time, and at runtime the device sends table indices rather than full strings" [DOC https://defmt.ferrous-systems.com/introduction.html]. Format strings live in a dedicated ELF section; custom linker script required; "Output object format must be ELF" — that single constraint is what makes it a non-starter *as-is* for a shared-library/dynamic-link world (Soliton ships `relibc`'s dynamic linker, Mesa, dlopen [DOC soliton 17-architecture.md:349–352]) and for multiple independent binaries unless each carries its own table and the decoder merges per-image. Version 1.2.0, MIT/Apache-2.0, MSRV 1.81 [DOC crates.io]. The dossier already lists defmt 1.2.0 as "**take/evaluate** — deferred formatting over a wire; Asterinas, Hermit, Starry lock it" [DOC /var/tmp/os-research/notes/building-blocks.md:207].

## B.2 Hubris `ringbuf!` — compile-time typed event rings, decoded offline

`ringbuf!(Type, N, init)` expands to a `static StaticCell<Ringbuf<Type, u16, N>>` of `RingbufEntry { line: u16, generation, count, payload: T }` — **T: Copy**, dedup by `PartialEq` folding repeats into `count` (opt-out `no_dedup`), `counted_ringbuf!` adds per-variant counters via `#[derive(counters::Count)]`, and a `disabled` cargo feature compiles the whole ring to nothing while keeping type-checking [CODE b1-hubris/lib/ringbuf/src/lib.rs:239–312, 494–500]. Decoding is **entirely offline**: `humility ringbuf` walks the ELF's symbols and pretty-prints `ADDR NDX LINE GEN COUNT PAYLOAD` [CODE lib.rs:166–200]. Zero formatting on target; the payload enum *is* the schema.

**Lesson**: the strongest "diagnostic events as typed data" precedent. Its limits: per-task static rings (single-core-ish assumption), no timestamps (ordering by generation only), no cross-task correlation — Soliton needs monotonic ns + cpu + span id.

## B.3 Fuchsia — three channels: syslog, FXT, Inspect

- syslog/debuglog: 256-byte text records via resource-gated syscall [CODE debuglog.fidl].
- FXT: binary, word-aligned, interned strings/threads, lossy-tolerant, includes *log records* and *scheduling records* in the same stream [DOC fuchsia.dev trace-format].
- Inspect: hierarchical typed snapshot in a VMO (see Not verified).
- Architecture: components write to a LogSink; the Archivist multiplexes logs/trace/inspect [CLAIM knowledge].

**Lesson**: Soliton's `logs` component + state tree splits the same responsibilities; FXT proves one binary container can carry logs *and* traces *and* scheduler events, which simplifies the decoder story.

## B.4 Linux — printk ringbuffer + static keys/tracepoints

- `printk_ringbuffer`: descriptor ring (`prb_desc { atomic_long_t state_var; blk_lpos }`) where `state_var` packs **descriptor ID + 2-bit state** (reserved/committed/finalized/reusable) so a writer reserves–commits–a reader finalizes without locks; separate data ring; `printk_info { u64 seq; u64 ts_nsec; u16 text_len; u8 facility; u8 flags:5; u8 level:3; u32 caller_id; … }`; `fail` counter for records that could not even be reserved; designed NMI/panic-safe (reserved/reusable dance + finalize-by-read) [CODE verify-effmem-linux/kernel/printk/printk_ringbuffer.h:12–137].
- Static keys: `static_branch_unlikely` — "an unconditional branch … in the default (off) case … the total effect is a single NOP"; patching is a slow path with machine-wide sync [CODE b4-linux/include/linux/jump_label.h:30–65].
- Tracepoints: `if (static_branch_unlikely(&__tracepoint_##name.key)) __do_trace_##name(args);` — disabled cost is one NOP + branch [CODE b4-linux/include/linux/tracepoint.h:297–324]. (The oft-quoted "~0–1 ns disabled" follows from this; exact ns [CLAIM].)
- extack doubles as a *tracepoint emitter* for structured errors [CODE netlink.h:98–106].

## B.5 Tokio `tracing` / `tracing-core`, `log`+`kv`, slog, ftlog

- tracing 0.1.44 / tracing-core 0.1.36 (MSRV 1.65, MIT): callsite + `Interest` cache + subscriber dispatch; compile-time `max_level_*` and `release_max_level_*` features; `std` optional in tracing-core (pulls once_cell when on) [DOC crates.io]. Disabled-event path: level check + cached interest load + branch [CLAIM knowledge; published ns numbers not verified]. Span/event fields are **structured key-value**; hierarchical spans; dynamic reload filters exist (EnvFilter) [CLAIM]. Dispatch is dynamic (a `&dyn Subscriber` call per enabled event) — that is the part too heavy for a kernel hot path.
- log 0.4.35: facade, `kv` feature family (`kv_unstable*`, value-bag/sval/serde), same max-level feature scheme; 1.64B downloads [DOC crates.io].
- ftlog 0.2.18: async appender with `random_drop` overload policy and optional `tsc` clock — interesting *policy* ideas for the consumer side [DOC crates.io].
- systemd-journald: structured fields + indexed journal [CLAIM knowledge].

## B.6 The survey OSes' logging, ranked by evidence

| System | Mechanism | Formatting on hot path | Alloc on log path | Structured | Evidence |
|---|---|---|---|---|---|
| F | serial + framebuffer boot log; **state tree** = telemetry; frame wait trace (fixed-width, byte-reproducible) | none (state tree) / serial text at bring-up | none | typed counters + fixed-width traces | [CODE screen.rs, state.rs, trace.rs] |
| Hubris | per-task `ringbuf!` typed events; humility/GDB decode | none | none | payload enums | [CODE lib/ringbuf] |
| Linux | printk_ringbuffer (text) + tracepoints/FXT-equivalents + BPF ringbuf | text formatting for printk (deferred commit) | printk: no (static bufs) | tracepoints typed; extack string | [CODE printk_ringbuffer.h, netlink.h] |
| Asterinas | ostd `log!` facade (emerg..debug), `STATIC_MAX_LEVEL` const + runtime AtomicU8; Log trait contract: "must be heapless and lock-free (or IRQ-disabled spinlock)… console flushing is best-effort… should be short" | `format_args` deferred to backend; AsterLogger formats with owo-colors at print | none required by contract | no (text) | [CODE ostd/src/log/logger.rs:52–79, comps/logger/aster_logger.rs] |
| Theseus | `log` facade → serial writers, early fixed buffer | fmt at write | no (writers) | no | [CODE kernel/logger] |
| DragonOS | `log` facade → kmsg bounded ring (UTF-8-safe truncation, unit-tested) + threshold console; `AllocatorLog` crc64 binary records | fmt at write | **yes** (`String` per record, `ArrayQueue<String>` in edos; Dragon uses bounded record) | partially (allocator log) | [CODE printk.rs:251–345, klog_types] |
| edos | `ArrayQueue<String>` + klogger kthread + devfs `klog` device (writeable so a harness can read a guest's verdict) | fmt into `String` | **yes** | no | [CODE edos/kernel/src/logs.rs:15–59] |
| Redox | `Mutex<VecDeque<u8>>` 1 MiB + `log` scheme + serial/VGA | fmt at write | no (byte ring) | no | [CODE b1-redox-kernel/src/log.rs] |

Two failure modes recur and are worth naming as requirements-justification: **allocation on the log path** (edos formats into `alloc::string::String`; a logging OOM is a classic) and **locks on the log path** (Redox `Mutex`, Theseus `IrqSafeMutex`); Linux's printk and Hubris's rings are the two designs that avoid both, and neither of those two does *structured* payload in the text channel.

---

# Part C — Best-of-the-best synthesis for Soliton

## C.1 The design in one paragraph

Soliton gets **one error type and one diagnostic pipeline, in two tiers**. Tier 1 (`sol-abi::Error`): an 8-byte `Copy` structured error — F's six closed domains + per-service 16-bit codes + flags + per-domain detail — identical on the wire and in-process, cancellation and shortfall as flags, never a string, never an allocation, `Result<T, SolError>` never bigger than `T + 8`. Tier 2 (`sol-diag`): a deferred binary diagnostic stream — per-CPU lockless rings of fixed 32-byte records whose *schema lives in an ELF section* (`.sol_diag`), format strings interned (defmt/Hubris discipline), emitted by one-line macros, filtered by compile-time max-level plus a per-category atomic bitmask, formatted **never** on target — the `logs` component, host tools, a GDB script and the crash service decode the same stream into colored text, JSONL, Perfetto traces, flamegraphs and post-mortem dumps, cross-referenced against each component's typed state tree (F A27). A userland-only `Report` (rootcause/exn-style pointer-sized causal tree, serialized across IPC as compact TLV, rendered miette-style for config/manifest/CLI errors) attaches the human narrative **at boundaries only**, where allocation is acceptable.

## C.2 `sol-abi::Error` — exact layout

```rust
// sol-abi/src/error.rs — the wire crate: repr(C), fixed-width, no generics, no Drop.
// Every change is an ABI change. Review it as one.   [pattern: iritur-f abi crate header]

/// Wire form: a negative i32 exactly like F A18 (adopted, dossier 06 row A18).
/// In-process form: 8 bytes, Copy. detail is the Cqe.ext discipline: per-domain meaning,
/// documented at every code.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SolError {
    pub domain: u8,      // closed set of 6 + INTERNAL (kernel-only, never crosses the wire)
    pub flags: u8,       // bit0 CANCELLED?, see below; spare
    pub code: u16,       // per-service code space; 0 reserved
    pub detail: u32,     // per-domain: cap index / budget granted / limit / epoch / field id / device status
}
const _: () = assert!(core::mem::size_of::<SolError>() == 8);

pub const fn pack_wire(e: SolError) -> i32 {           // for Cqe.result / syscall return
    debug_assert!(e.domain <= 6);
    -(((e.domain as i32) << 16) | e.code as i32)       // detail rides Cqe.ext, as in F
}

/// INTERNAL: kernel bugs. Exists so a kernel-internal invariant break is representable
/// without spending a peer-visible domain (F refuses to grow domains; Zircon spends -1 on it).
pub const INTERNAL: u8 = 0;   // never legal on the wire: pack_wire refuses it in debug, the
                              // dispatcher rewrites INTERNAL -> INTERNAL_FAULT notice otherwise
```

Domains: adopt F's six verbatim (AUTHORITY, ADMISSION, RESOURCE, PEER, ARGUMENT, DEVICE) with per-code doc comments stating **why this domain and not the neighbour** (F's R08 discipline) and the detail contract. Codes: per-service spaces (the ring's opcode space is already per-service [CODE iritur-f lib.rs:39–51]; the error code space follows the same rule). **Cancellation is `cflags::CANCELLED` on the completion, not an error** (adopted A18); SolError's `flags` byte is reserved for *in-process* modifiers (e.g. `PARTIAL` with `detail` = count, mirroring F's "partial completion is an explicit count").

Ergonomics — the Theseus lesson (§A.5) says it must be *shorter than* `Err("...")`:

```rust
// one-line construction at call site; message is compile-time documentation only (Asterinas 289f59fff);
// location is NOT stored in the error — it is emitted once into the diag ring (tier 2):
return Err(sol_err!(RESOURCE::QUOTA_EXHAUSTED, detail = budget.left, "frame quota while pinning"));
// propagation adds context to the *diag stream*, not to the 8-byte value:
LX-STYLE: let v = op().map_err(|e| e.propagate!(STORAGE::READ, "reading superblock"))?;
```

`#[track_caller]` on constructors; the macro expands to `SolError{..}` + one conditional `diag::event!(ERR, code, loc, detail)` when the category's runtime bit is set. Component-boundary enums that want `hubpack`+`Count` (Hubris §A.7) use a small derive `#[derive(SolErrorMap)]` generating `From<XxxError> for SolError` + refusal-counter constants in the state tree — replacing Asterinas's dozens of hand-written `From` impls with one generated table.

**Cross-IPC causal chains without leaking or allocating in kernel**: the *wire* carries only `SolError` (8/4 bytes). A service that wants to hand back a causal chain attaches a **TLV blob** to its reply via an existing registered-buffer mechanism (never inline): `err_chain_tlv = [u32 root_code][u16 n][n × (u32 code_id, u32 file_id, u32 line)]`, all ids into the sender's `.sol_diag` table which the receiver already shares by image hash (F A26 identity rule). The kernel never parses it [INFERRED from ADR-004 "bulk data never crosses a boundary through a message"].

## C.3 `sol-diag` — the deferred binary log/span pipeline

**Call-site API** (the whole ergonomic surface):

```rust
// 1-line category declaration per file (categories are stable, grep-friendly ids):
sol_diag::category!(static NET = "net"; level: Info, ring: 4096);

span!(NET, "rx_poll", queued = q);                 // opens a span; returns SpanGuard (Drop closes)
info!(NET, "interface up", mtu = mtu, ifindex = idx);
warn!(NET, "rx ring overrun", dropped = d);
dbg!(NET, "desc {:#x} owner {}", d.status, d.owner);   // fmt-string events: interned, host-formatted
trace!(NET, "doorbell", pend = p);
err!(NET, SolError::new(DEVICE::DMA_ERR, status), "tx timeout on queue {}", q);
err!(NET, quota_err,);                              // error event from an existing SolError value
```

- Structured fields (`mtu = mtu`) are packed binary; string-template text is interned and host-formatted. Both coexist: fields for machines, templates for humans.
- Compile-time stripping: `sol_diag/max_level = "info"` features (tracing/log scheme); below that the macro expands to nothing.
- Runtime filter: one `AtomicU32` bitmask per 32 categories (atomic per-category enable), loaded once per macro invocation — the disabled path is `load; test; ret` (≈1–2 ns); tracepoint-style patching (Linux jump labels) is *not* used: it needs code patching (W^X, SMP sync) that a component model with per-image text sharing makes awkward; the bitmask load hits L1 and is versionable [INFERRED; measured decision deferred to claims registry per I8].

**Record layout** — one fixed 32-byte record, aligned 8 (FXT's alignment rule so the ring is directly mappable and parseable):

```rust
#[repr(C, align(8))]
pub struct DiagRecord {
    pub desc: u32,       // index into the image's .sol_diag descriptor table
    pub span: u32,       // span id (per-cpu counter + cpu bitfield) — 0 = none
    pub t: u32,          // low 32 bits of monotonic delta from ring epoch (u64 reassembled by reader)
    pub meta: u32,       // cpu:10 | level:3 | kind:3 | field_len:8 | seq_hi:8
    pub a: u64, pub b: u64, // packed binary fields (typed by the descriptor's field signature)
}
```
`desc` names: category, level, format-string offset+len, field type signature (e.g. `u32,str,u64`), source file/line (interned file table), stable error code binding (`SOL-D03-0007`). Everything descriptive lives **once** in `.sol_diag` per image (defmt interning; Hubris line+payload discipline; FXT string-table discipline) — target memory cost is the ring only.

**Transport**: Soliton's own ring rules, unchanged (ADR-004 §3.4): one ring per component, bounded, no locks, cursors on own cache lines, Release publish / Acquire consume, epoch for restarted peers, doorbell only on NEED_WAKEUP. Differences from a data ring: (a) **lossy by policy** — the producer never blocks: on full ring it drops and bumps a `dropped` counter *in the record stream* (a record that says "N dropped", printk's `fail` counter idea, Hubris's count idea); (b) **NMI/panic-safe emergency lane**: a small per-CPU reserved region written with a single `mov` sequence after switching to a paranoia-safe tsc stamp; the crash service drains it first [pattern: printk descriptor states + F's panic path]; (c) kernel records enter the *same* record format into a kernel-owned per-CPU ring that the `logs` component maps — the kernel never formats and never takes a kernel entry for logging.

**Clock**: per-CPU TSC page (vDSO idea, §3.7) → rdtsc + scale is ~15–25 cycles; timestamps are monotonic deltas with a boot-epoch record in the stream header (F's "monotonic clock is the only one with ordering authority").

**Consumer** (`soliton-logs` component + host tools — one format, many views):
- `logs` component maps every component's diag ring (read-only), reassembles global order by (t, cpu), writes the system journal as **FXT-shaped binary** (adopt FXT: sequential 8-byte-aligned records, string interning, log records + scheduler records in one container, lossy-tolerant [DOC fuchsia trace-format]) rotated in the content-addressed store.
- `sol logs` CLI: colorized human text (DragonOS's level colours, Asterinas's owo-colors precedent), filtering by category/level/span/code; `--jsonl` for tooling; `--perfetto` export for flamegraphs; span reconstruction from span ids.
- `sol diag render`: miette-style rendering **of the TLV error chains** — source spans for manifest.toml/KDL/CLI, stable code `SOL-D03-0007`, help text and doc URL from the generated catalogue (§C.4). miette/ariadne are used **host-side / in `sol diag` only** — never linked into OS components (their dependency trees — backtrace, syntect, terminal_size — violate the footprint budget) [INFERRED from building-blocks take/evaluate policy].
- GDB/`humility`-style: a GDB Python script walks a core/namespace's `.sol_diag` symbols and pretty-prints rings exactly like Hubris's offline decode [CODE hubris lib.rs:166–238].
- Crash service: drains emergency lanes + kernel rings into the crash record; post-mortem = last N records + state-tree snapshot hash (the two-hash comparison of F E2 lands here).
- **State-tree bridge**: every `err!` bumps the matching refusal counter node; the diagnostic view renders log-tail + tree side by side; the test oracle keeps reading only the tree (F's "one answer" property preserved — logs are events, tree is now).

## C.4 Codegen — the catalogue is an artifact, not prose

Adopt Zircon's zither discipline: `sol-abi/diag.toml` (or the manifest tool's input) declares domains, per-service codes with doc comments, detail contracts, help texts, URLs; the build generates (1) `sol-abi::error` constants + `Display` names, (2) the `.sol_diag` descriptor tables' static parts, (3) `docs/errors.md` (the human catalogue), (4) `STR_ERROR`-equivalent tables for the POSIX personality (edos's `ALL_ERRNOS` + `name()` precedent, Redox's `STR_ERROR`). "Two readers of a format is how formats diverge" — one source, four artifacts [DOC soliton 17-architecture.md:278–284; CODE errors.h "DO NOT EDIT. Generated…"].

## C.5 What is adopted, adapted, built

| Decision | Source | Status for Soliton |
|---|---|---|
| 6-domain packed wire error, cancellation=flag, per-domain detail word | F RFC 0010 / A18 | **adopt** (already in dossier) |
| Domain-vs-domain assignment argued per code (R08 discipline) | F abi comments | **adopt** as review rule |
| `#[track_caller]` + compile-time-only messages via construction macro | Asterinas 2dc99cdf9 + 289f59fff | **adapt** — location goes to diag stream, not into the error value (keeps Result at T+8 vs Asterinas's T+16) |
| typed-inside, errno-at-boundary converter wall | edos, Asterinas `From` impls | **adapt** — via generated `SolErrorMap` derive + POSIX personality table |
| wire-error catalogue generated from single source | Zircon zither errors.h | **adopt** |
| service error enums: Copy + fixed-size serialization + per-variant counters | Hubris sprot-api | **adapt** into `SolErrorMap` derive |
| pointer-sized userland `Report`, error *trees* (not chains), hooks | rootcause 0.13 (and exn) | **adopt the design; vendor or re-implement small** — rootcause MSRV 1.89/edition-2024 is fine for Soliton's toolchain; evaluate exn's `core::error::Error` integration |
| rich span diagnostics (codes, help, URLs, source spans) for config/CLI | miette 7 / ariadne | **adopt host-side only** (`sol diag render`), never in components |
| deferred formatting, interned strings, ELF section, offline decode | defmt book; Hubris ringbuf | **adopt the mechanism; build our own section + decoder** (defmt as-is: MCU transports, single global logger, linker-script constraints, no timestamps/cores/spans) |
| typed per-task event rings with dedup + offline pretty-print | Hubris ringbuf | **adapt** into per-component diag rings with timestamps+cpu+span (Hubris lacks all three) |
| NMI/panic-safe ring structure, fail counter, descriptor states | Linux printk_ringbuffer | **adapt** (Soliton rings are SPSC per-CPU, simpler than printk's MPSC; keep `fail`/drop counters and the emergency lane) |
| word-aligned binary container with interning, lossy-tolerant reads, logs+traces in one stream | Fuchsia FXT | **adopt as the journal/trace container format** (vendor the spec's header discipline; no dependency, it's a format) |
| typed hierarchical snapshot tree, read-only, byte-hashed | F RFC 0013 / A27 (≈ Fuchsia Inspect) | **adopt** (already in dossier) |
| static-key/jump-label NOP patching for tracepoints | Linux | **not adopted** (W^X + text-patching conflicts with shared-text templates; atomic bitmask suffices at 1–2 ns) [INFERRED — measure before reversing per I8] |
| `tracing`/`tracing-core` as-is | tokio-rs | **not as-is** — dynamic subscriber dispatch and once_cell/std deps are wrong for the kernel; **adopt concepts**: callsite-static descriptors (our `.sol_diag` table), Interest caching (our bitmask), max_level features, span tree semantics |
| `thiserror` 2 for component enums | dtolnay | **adopt where `core::error::Error` is wanted** (userland/services/CLI); the kernel wire type stays hand-rolled `SolError` (thiserror brings nothing to a repr(C) wire crate) |
| `log` facade | rust-lang/log | **not adopted in-kernel** (text-shaped, global; DragonOS/Theseus/Redox show its ceiling); POSIX personality maps `log` → sol-diag for ecosystem compat |

## C.6 Budgets (to be gated per I8 — numbers below are design targets, not measurements)

| Budget | Target | Rationale |
|---|---|---|
| disabled event (bit clear) | ≤ 2 ns | one L1 load + test + branch |
| enabled event (steady state) | ≤ 50 ns | tsc read + 32-byte store + index bump; no alloc, no lock, no fmt |
| span open/close | ≤ 60 ns each | two records |
| `Result<T, SolError>` size | `size_of::<T>() + 8` | const-asserted |
| kernel diag memory | ≤ 64 KiB total, per-CPU rings 4–16 KiB | kernel image budget 2 MiB (§3.1) |
| per-component ring | 4–64 KiB, quota'd in manifest | per-component accounts (§3.6) |
| `.sol_diag` per image | ≤ ~2 % of text | interning only; comparable to defmt tables [CLAIM scale] |
| `sol logs` render latency | 1 M records < 1 s host-side | tool comfort |
| zero alloc on any log/error path in kernel & components | lint-checked | edos's `String` queue is the counter-example |
| kernel entries for logging | 0 (steady state) | I1 |

## C.7 Criteria scoring (C1 hot-path cost, C2 footprint, C3 descriptive richness, C4 call-site ergonomics, C5 tooling, C6 robustness (panic/NMI/early-boot/multi-core), C7 cross-boundary coherence — same numbers for claims/tests/humans)

Scale 0–5 per cell. [INFERRED] judgments from the evidence above; scores to be re-derived from measurements when implementations exist.

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Σ |
|---|---|---|---|---|---|---|---|---|
| `tracing` + `thiserror` as-is | 3 (disabled ~few ns; enabled = dynamic dispatch + field cost) | 2 (subscriber machinery, std deps in components) | 5 | 4 | 5 (tokio-console, Perfetto bridges exist) | 3 (no NMI story; alloc-capable backends) | 2 (log data ≠ state data; separate stores) | 24 |
| `defmt` as-is | 4 (interning + packed write) | 5 (tiny) | 2 (no spans/typed state; text-level fields) | 3 (`defmt::info!` fine, but global logger, linker-script coupling) | 3 (defmt-print; MCU transports; no multi-image merge story) | 3 (single global logger; no per-CPU rings; no panic lane beyond panic-message feature) | 2 (device-only view; no state tree tie) | 22 |
| `log` + `anyhow` | 2 (fmt + global lock in backends; stringly) | 3 | 2 (text; anyhow chain is alloc) | 5 (shortest) | 3 | 2 (mutex backends — Redox/Theseus style) | 1 | 18 |
| Hubris `ringbuf!` style only | 4 | 4 (statics sized at compile time) | 3 (typed payloads, no text, no timestamps) | 3 (per-event enum variants are verbose) | 4 (humility/GDB) | 4 (static, no alloc; no NMI lane) | 3 (counters derivable; no unified journal) | 25 |
| Linux printk+tracepoints shape (ports concept) | 4 (tracepoints NOP; printk is text-heavy) | 3 | 3 | 2 (C macros, verbose) | 4 (ftrace/BPF ecosystems unavailable to us) | 5 (NMI/panic proven) | 2 | 23 |
| **Soliton unified two-tier (`sol-abi::Error` + `sol-diag`)** | **5 disabled / 4 enabled** | **4** (rings+tables, quota'd) | **5** (structured fields + spans + codes + tree + TLV chains) | **4–5** (1-line category; 1-line macros; construction shorter than `Err("…")`) | **5** (one stream → text/JSONL/Perfetto/GDB/crash; catalogue codegen) | **5** (lockless SPSC, emergency lane, drop counters, epoch) | **5** (refusal counters = tree nodes = claim numbers; trace-hash reproducibility kept by separating duration records) | **33–34** |

The unified design wins not by beating any single precedent on its home criterion but by refusing the trade each precedent makes: text-based systems (Linux printk, Asterinas, DragonOS, edos, Redox, Theseus) pay formatting and give up structure; ring-based systems (Hubris, F's trace) give up narrative text and timestamps; rich-report systems (anyhow/miette/rootcause) pay allocation. Soliton splits those costs along the boundary line the architecture already draws: 8-byte errors and binary rings below the boundary; trees, chains and pretty rendering above it.

## C.8 Open design risks (name now, measure later)

1. **Multi-image `.sol_diag` merging**: dynamic linking (relibc dlopen, Mesa) means multiple descriptor tables in one process; the journal must key records by image hash (F A26 identity). Unresolved detail: interning collisions across images — proposed: table-local indices + per-image header record in the stream.
2. **Timestamp reassembly**: 32-bit deltas require an epoch record per ring wrap; a reader that skips must resynchronize via epoch records every K entries (cheap: 1 per 4096).
3. **Bitmask filter vs static keys**: if measurements show the load+test costs >2 ns under real cache pressure, revisit jump-label-style patching for the *kernel image only* (text is already fixed there; W^X applies) — the reversal condition is written down per ADR discipline.
4. **rootcause MSRV churn**: 0.13 needs 1.89/edition-2024 — acceptable for host tools; if used in components, pin and audit its `internals` pointer code (unsafe in a non-kernel crate needs its own allow-list entry per I3).

---

## Not verified

- **Fuchsia Inspect VMO format** (block layout, generation-count seqlock): official page fetch timed out (2026-12-01); details in §C.5 table marked from knowledge only. The FXT format *was* verified from the official spec.
- **Exact ns overheads**: tracing disabled/enabled event cost, static-key tracepoint "~0–1 ns", defmt per-call ns ("~10–50 ns" from the study brief), bitmask-filter 1–2 ns / enabled 20–50 ns — none measured here; all tagged design targets or [CLAIM]. Soliton budgets in §C.6 are targets pending the claims registry.
- **`core::error::Error` stabilization (Rust 1.81)**: local rust checkout is partial (`library/std` only); verified indirectly via thiserror 2.0.21 no-std category and snafu's `rust_1_81` marker feature [DOC crates.io].
- **defmt licence/multi-core limits**: licence verified via crates.io (MIT/Apache-2.0); "multi-core/desktop limits" are inferred from the book's stated constraints (ELF-only, single global logger, custom linker script) — the book's concurrency chapter was not fetched.
- **snafu/anyhow/eyre/miette/ariadne/error-stack/exn/rootcause runtime behaviour**: crates.io metadata verified; runtime internals (stack sizes, alloc counts) from READMEs/docs fetches (rootcause, exn) or knowledge — not built or benchmarked here.
- **FIDL domain-specific error enums**: consistent with errors.h generation and general FIDL knowledge, but no FIDL file with an `error Enum` was read in the partial b5-fuchsia tree.
- **Theseus `&'static str` counts**: measured by `rg` over `kernel/` only (115 files / 383 occurrences vs 14 enum files); `applications/` and `crates/` not counted, so the kernel-internal ratio may differ from the whole-tree ratio.
- **systemd-journald / slog / tracing-appender**: mentioned from knowledge, not verified in this pass (out of the OS-kernel scope; they matter only to the host-side tools).
- **F's refusal-counter count "26"**: cited from the dossier's A18 row [DOC 06-f-decisions.md:213]; not re-counted in the F tree.

## Addendum — evidence index (key files)

- F: `abi/src/lib.rs` (Cqe/Sqe/error module/pack/unpack/cflags), `abi/src/state.rs` (tree v0), `abi/src/trace.rs` (wait trace), `docs/rfc/0010-structured-errors.md`, `docs/rfc/0013-state-tree.md`, `kernel/src/screen.rs` (boot log), `kernel/src/smp.rs` (serial interleave note).
- Asterinas: `ostd/src/error.rs`, `kernel/core/src/error.rs` (+ commits `2dc99cdf9`, `289f59fff`), `ostd/src/log/{logger,macros}.rs`, `kernel/core/comps/logger/src/aster_logger.rs`.
- Redox: `syscall/src/error.rs`, `src/log.rs`; relibc `src/platform/redox/{libredox,ring}.rs`.
- edos: `kernel/src/syscalls/mod.rs` (errnos! macro), `kernel/src/logs.rs`, per-module error enums.
- Theseus: `kernel/logger/src/lib.rs`; rg counts for `&'static str`.
- DragonOS: `kernel/crates/system_error/src/lib.rs`, `kernel/src/libs/printk.rs`, `kernel/crates/klog_types/src/lib.rs`.
- Hubris: `lib/ringbuf/src/lib.rs`, `drv/sprot-api/src/error.rs`.
- Fuchsia: `zircon/system/public/zircon/errors.h`, `zircon/vdso/debuglog.fidl`; FXT spec (fuchsia.dev).
- Linux: `include/linux/netlink.h` (extack), `kernel/printk/printk_ringbuffer.h`, `include/linux/jump_label.h`, `include/linux/tracepoint.h`.
- Rust ecosystem: crates.io API fetches 2026-12-01 (thiserror 2.0.21, snafu 0.9.2, anyhow 1.0.105, eyre 0.6.14, miette 7.6.0, ariadne 0.6.0, error-stack 0.8.0, rootcause 0.13.0, exn 0.3.1/0.4.0-rc.1, defmt 1.2.0, tracing 0.1.44, tracing-core 0.1.36, log 0.4.35, ftlog 0.2.18); rootcause/exn READMEs; defmt book introduction; fuchsia.dev trace-format.
- Soliton: `/home/dimmus/soliton/docs/research/06-f-decisions.md`, `/home/dimmus/soliton/docs/plan/17-architecture.md`.
