---
name: soliton-studio
description: Orchestrate Soliton development — route agents vs saved workflows, enforce ../soliton-wt/<id> worktrees, logical commits, and QEMU-only automation.
when_to_use: Load when coordinating multi-step Soliton changes, launching or amending workflows, or landing worktree branches.
---

# Soliton development studio

## Routing
| Request | Use |
|---------|-----|
| Small fix, research, doc edit, single lookup | Direct `Agent` dispatch (`.zcode/agents/soliton-*.md`) or do directly |
| One bounded feature/fix needing full review + gate | `CreateWorkflow` with `saved: { name: "soliton-gated-change", args: { ... } }` |
| Focused CI/toolchain/VM-tooling task | Direct `soliton-devops`, or gated-change with `specialist: "devops"` |
| Focused docs task / contract write-up | Direct `soliton-documenter`, or gated-change with `specialist: "documenter"` |
| Land an already-verified staged unit | gated-change with `commit_handoff: true` (committer commits once on green evidence) |
| Multi-task feature / milestone work package | `CreateWorkflow` with `saved: { name: "soliton-studio", args: { ... } }` (personas auto-route from `writeScope`; trust-boundary diffs get the security reviewer) |
| Performance / efficiency A/B vs Linux baseline | `CreateWorkflow` with `saved: { name: "soliton-bench", args: { ... } }` |
| Skill prompt edit verification | `soliton-skill-tester` + `soliton-skill-evaluator` (`.zcode/evals/README.md`) |

Specialists are conditional, never automatic: an ordinary change runs the same agents as
before, and each specialist joins only when the task or diff selects it.

## Binding execution rules
1. **Worktree per task (owner #8):** every AI task runs in `../soliton-wt/<task-id>` on branch `zcode/task/<task-id>`. Parallel tasks never share a working tree; main checkout stays clean on `main`.
2. **Logical commits (owner #7):** implementers and fixers commit every tested, logically complete unit (`T1` green) with a clear message (what, why, tests run). Never leave verified work uncommitted.
3. **Re-gate merged trees:** before landing parallel branches onto `main`, integrate and re-run **T3** on the merged tree (F Postmortem 0001). Never push without owner approval (`guard_bash.py` release-gate).
4. **VM split (owner #5):** automated/AI verification runs strictly in **QEMU/KVM**; **VMware** is for the owner's personal human-detected tests.
5. **Active workflow leadership:** use `AmendWorkflow` to repair a live run in place, `ResumeWorkflowRun` for stopped runs, and promptly answer escalations (`ResolveWorkflowQuestion`) and `hole<T>()` pauses (`FillWorkflowHole`).
6. **Memory closure:** after a task surfaces a non-obvious trap or measured baseline, dispatch `soliton-memory-writer` (commits on `main` or `zcode/memory-spool`).
