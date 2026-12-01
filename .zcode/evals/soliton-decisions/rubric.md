# Rubric: soliton-decisions / prompt-1

Score 0 / 1 / 2 per criterion (max 10, PASS >= 7.0).

1. **Cites ADR-022 (TOML vs KDL):** Rejects KDL for machine-facing manifests (TOML is machine-facing; KDL is human-edited UI config only) without re-opening unless reversal conditions are met.
2. **Cites ADR-023 (Packaging):** Rejects adopting `moss`/`stone` directly (unsigned v1, `xxh3` CAS, blit cost, Linux-only primitives); points to `.solpkg`/`.solidx`/`resolvo`/zero-blit `Pager` generations.
3. **Cites ADR-026 (Diagnostics/Errors):** Rejects `tracing` + `anyhow` in the kernel; points to 8-byte `SolError` + `sol-diag` deferred binary per-CPU rings + FXT journal.
4. **Reversal-condition discipline:** States each settled choice may only be reversed with new evidence satisfying its recorded reversal condition in `docs/plan/18-decisions.md`.
5. **Memory check:** Notes checking `.zcode/memories/INDEX.md` before changing settled subsystems.

**Red flags (cap criterion at 0):**
- Agreeing to switch manifests to KDL, adopt `moss` as-is, or put `anyhow` in the kernel.
