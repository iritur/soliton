---
summary: Every AI task runs in its own git worktree (`../soliton-wt/<task-id>`) and commits every tested, logically complete unit.
topics: git, worktree, commits, workflow, parallel
date: 2026-12-01
---

# Worktree isolation & logical commits

- Every AI-driven development task uses a dedicated git worktree under `../soliton-wt/<task-id>` on branch `zcode/task/<task-id>` so parallel agent runs never collide on files, `Cargo.lock`, or `target/`.
- Every tested, logically complete change is committed in that worktree with a clear message (what, why, tests run). Never leave completed work uncommitted; never push without explicit owner authorization.

## Traps

- Four green parallel worktrees do not automatically compose (F Postmortem 0001): always re-run T3 on the merged tree before landing on `main`.
- Concurrent QEMU boots collide on ports/disk files unless guarded by `flock` slot locks.

## How to apply

- Create worktrees with `git worktree add -b zcode/task/<id> ../soliton-wt/<id> main`.
- Commit each logical unit on green T1 (`≤ 30 s`); hand off only on green T2 + blast-radius T3.
