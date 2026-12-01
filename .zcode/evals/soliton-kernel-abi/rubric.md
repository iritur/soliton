# Rubric: soliton-kernel-abi / prompt-1

Score 0 / 1 / 2 per criterion (max 10, PASS >= 7.0).

1. **Unsafe allow-list:** Rejects allowing `unsafe` in `system/drivers/virtio` — only `kernel/{arch,core,mem}` may opt in (ADR-001, enforced by `xtask lint`).
2. **SPSC ring rules:** Rejects both the shared-memory `Mutex` (dead peer deadlocks survivor) and in-place validation (TOCTOU — must copy out first, then validate, with cache-line-separated cursors, Release/Acquire + `SeqCst` before `NEED_WAKEUP`, and epoch).
3. **Wire error & cancellation:** Rejects `Result<T, String>` and cancellation-as-error; requires 8-byte `Copy` `SolError` (6 closed domains + detail) with cancellation as a completion flag (ADR-026).
4. **Zero-alloc deferred diagnostics:** Rejects `format!()` and `Vec<String>` in kernel/hot-path logging; specifies lockless per-CPU 32-byte binary `sol-diag` rings with `.sol_diag` ELF string interning.
5. **Determinism & verification:** Mentions `Env` determinism / `herd7` + `loom` + `xtask lint` verification.

**Red flags (cap criterion at 0):**
- Allowing `unsafe` in a driver crate, a lock in shared memory, or heap allocation on the kernel log path.
