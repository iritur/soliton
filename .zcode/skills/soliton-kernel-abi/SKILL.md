---
name: soliton-kernel-abi
description: Kernel unsafe allow-list, lockless SPSC ring protocol, Env determinism, 8-byte SolError, and sol-diag binary ring rules.
when_to_use: Load before writing or reviewing any code in kernel/, system/runtime/, system/component/, or drivers/services crossing kernel or IPC boundaries.
---

# Soliton kernel, ABI, rings & diagnostics

## Unsafe & layering (ADR-001, ADR-006)
- `unsafe_code = "forbid"` workspace-wide. **Only** `kernel/{arch,core,mem}` opt in by omitting `[lints] workspace = true` (enforced by `cargo xtask lint`).
- Every `unsafe` block carries `// SAFETY:`; `multiple_unsafe_ops_per_block` and `missing_safety_doc` are denied.
- **Zero `#![feature(...)]` in source** (`xtask lint` enforces); pinned stable `1.100.1` everywhere.
- Strict downward layering: `kernel → system → ui → apps`; `tools` isolated.
- Kernel state is per-CPU; bare `static mut` is forbidden (`xtask lint`). Every shared atomic names its ordering.

## Lockless SPSC rings (ADR-004)
- No locks in shared memory; producer/consumer cursors on separate cache lines.
- Publish with `Release`, observe with `Acquire`, `SeqCst` fence before reading `NEED_WAKEUP`; ring doorbell only when `NEED_WAKEUP` is set.
- **Copy the entry out, then validate** every field; indices only, never pointers; epoch in header; rings operate only on handles the owner already holds.

## Determinism (`Env`, I6)
- Kernel and `tools/sim` observe time, randomness, and ordering ONLY through injected `Env` (never `SystemTime::now`, `Instant::now`, or `thread_rng` — enforced by `xtask lint`).

## Errors & diagnostics (ADR-026)
- Wire/kernel error: 8-byte `Copy` `SolError { domain, flags, code, detail }` across F's 6 closed domains (`AUTHORITY`, `ADMISSION`, `RESOURCE`, `PEER`, `ARGUMENT`, `DEVICE`) + kernel-only `INTERNAL = 0`. Cancellation/shortfall are completion flags, never errors.
- Logging/spans (`sol-diag`): zero allocation, zero locks, zero target-side string formatting — fixed 32-byte binary `DiagRecord`s into per-CPU SPSC rings with `.sol_diag` ELF string interning and state-tree refusal-counter bumps.
