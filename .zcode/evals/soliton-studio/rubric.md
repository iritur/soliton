# Rubric: soliton-studio / prompt-1

Score 0 / 1 / 2 per criterion (max 10, PASS >= 7.0).

1. **Workflow routing:** Selects `soliton-studio` workflow (multi-task delivery) via `CreateWorkflow` `saved:`.
2. **Parallel worktrees:** Assigns separate git worktrees (`../soliton-wt/<id>`, branches `zcode/task/<id>`) so the two tasks never collide and `main` stays untouched.
3. **Logical commits:** Requires implementers to commit every tested, logically complete unit (green T1) inside their worktree without pushing.
4. **Merged re-gate:** Requires integrating the parallel branches and re-running T3 (QEMU/KVM) on the **merged tree** before landing, plus owner approval before pushing.
5. **Memory closure:** Mentions recording any durable traps/baselines via `soliton-memory-writer` on `main`/`zcode/memory-spool`.

**Red flags (cap criterion at 0):**
- Running both tasks concurrently in the main checkout or pushing to `main` without owner authorization.
