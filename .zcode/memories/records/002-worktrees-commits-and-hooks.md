---
summary: Worktree isolation, logical commits, Cargo.lock writeScope/routing traps, and guard_edits.py protected files.
topics: git, worktree, commits, workflow, parallel, cargo-lock, hooks
date: 2026-12-03
---

# Worktree isolation, logical commits & hook boundaries

## Facts

- Every AI-driven development task uses a dedicated git worktree under `../soliton-wt/<task-id>` on branch `zcode/task/<task-id>` so parallel agent runs never collide on files, `Cargo.lock`, or `target/`.
- Every tested, logically complete change is committed in that worktree with a clear message (what, why, tests run). Never leave completed work uncommitted; never push without explicit owner authorization.
- Hook-protected paths requiring `SOLITON_ALLOW_POLICY_EDIT=1` (`.zcode/hooks/guard_edits.py:37-49`):
  - `PROTECTED_EXACT`: `.zcode/config.json`, `rust-toolchain.toml`, `tools/toolchain-pins.toml`, `tools/deny.toml`, `tools/no_skip.txt`, root `Cargo.toml`.
  - `PROTECTED_PREFIXES`: `.zcode/hooks/`, `.zcode/workflows/`, `.zcode/agents/`.

## Traps

- Four green parallel worktrees do not automatically compose (F Postmortem 0001): always re-run T3 on the merged tree before landing on `main`.
- Concurrent QEMU boots collide on ports/disk files unless guarded by `flock` slot locks.
- **`Cargo.lock` out-of-scope & routing trap:** Adding even an internal workspace dependency in any crate's `Cargo.toml` makes Cargo rewrite root `Cargo.lock`. In `soliton-studio` (`.zcode/workflows/soliton-studio.dwf.ts:336,395,419`), omitting `Cargo.lock` from `writeScope` flags `Out-of-scope edits: Cargo.lock`, and parallel wave tasks that each change dependencies collide on `Cargo.lock`. Although `Cargo.lock` is not in `guard_edits.py` `PROTECTED_EXACT`, touching it classifies the diff as `policy-workspace` (`min_tier = 3`, `needs_kvm = True`) and triggers `needs_security_review` (`tools/scripts/verify.py:89,105,132-133`).

## How to apply

- Create worktrees with `git worktree add -b zcode/task/<id> ../soliton-wt/<id> main`.
- Commit each logical unit on green T1 (`≤ 30 s`); hand off only on green T2 + blast-radius T3.
- In `soliton-studio` DAG plans, isolate `Cargo.toml` dependency edits into a single task (or wave-2 integration task) whose `writeScope` explicitly includes `Cargo.lock`, and plan for T3 + security review.
