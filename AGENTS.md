# AGENTS.md — the one page an agent reads before touching anything

If it grows past what fits on a screen, something in it has stopped being a convention and
become a document — move it to `docs/`.

## Status

This tree is the **Soliton** OS, adopted from [edg-l/edos](https://github.com/edg-l/edos)
(trunk `3580f7d4`, 2026-12-09; Apache-2.0 — see `NOTICE`). Upstream `remote upstream` is kept
for selective merges. The greenfield Soliton predecessor is parked
(`iritur/soliton-greenfield`). The dev harness (tiers, bench, agent apparatus) is being
ported onto this tree wave by wave; read `docs/plan/README.md` first, then
`docs/plan/18-decisions.md`, then `doc/invariants/` (the kernel's own binding invariants).

## Commands

```
make all                    # programs + kernel + bootable ISO (fetches OVMF/Limine on first use)
make run                    # boot the ISO in QEMU/KVM (q35, 4 cores, virtio-gpu, e1000e, HDA)
make run-headless           # VNC for humans, QMP for agents (scripts/edos-vm shot|type|log|qmp)
make test                   # in-kernel scheduler suite, KVM headless, verdict = rc1 + TESTS PASSED
make guest-check            # one desktop boot, 21 guest suites judged by exit code
make check-mkfs check-fsck  # host-side EFS tool unit tests
make clippy fmt-check       # -D warnings / report-only, all three cargo domains
python3 -I tools/scripts/verify.py --tier 2    # THE gate: policy lints, tiers, no_skip
python3 -I tools/scripts/test.py               # blast radius -> the suites a diff touches
python3 -I tools/scripts/vm.py --selftest      # QEMU/KVM gate runner (flock slots + QMP)
python3 -I tools/scripts/setup.py --check      # host readiness audit
```

## Architecture

`kernel/` — the no_std kernel (one crate, nightly, `x86_64-unknown-none`): memory, threads
and scheduler, fs (EFS + FAT32), drivers, net, syscalls, window. `programs/` — the userspace
workspace (139 members) built against the **forked Rust std** (channel `edos`, target
`x86_64-unknown-edos`; pin in `toolchain/edos.pin`). `libs/` — the ABI and format crates
shared across the boundary (`syscall-abi`, `efs-common`, `window-abi`, `edos-*-abi`, ...).
`tools/` — host tools (`efs-mkfs`, `efs-fsck`, `grab-repo`). `scripts/` — the guest-driving
Python (`edos-vm` et al). `doc/` — upstream product docs (do not restructure; merges stay
cheap). `docs/plan/` — this project's governance: plans, ADRs, tiers.

## Conventions

- **Verification tiers.** T0 iterate (<5 s), T1 commit (<30 s), T2 hand off (1–3 min),
  T3 land (3–10 min, boots on KVM), T4 nightly (the six gates upstream CI never runs).
  `verify.py` is authoritative; `tools/no_skip.txt` entries may never skip silently.
- **Python owns dev scripting** (ADR-003). `python3 -I`, stdlib-first, zero NEW shell
  scripts; the six inherited shell scripts are a burn-down inventory
  (`tools/lint-shell-legacy.txt`) — when you rewrite one, delete its line in the same commit.
- **One worktree per task.** AI tasks run in `../edos-wt/<task-id>` on branch
  `zcode/task/<task-id>`; `trunk` stays clean. Commit every tested, logically complete unit
  (`type(scope): summary` + why + checks run). Push is autonomous; destructive git history
  ops are not.
- **VM split.** QEMU/KVM runs *all* automated tests. VMware is reserved for the owner's
  personal human-detected tests; nothing here launches it.
- **VMware/QEMU honesty.** A boot verdict comes from the serial log, never from an exit
  code alone — QEMU startup failures share the suite's pass code (`make test` contract).
  Diff the running artifact against the debugged file before debugging (the stale-image
  trap: a refreshed ELF in one path, an older one embedded in the image).
- **Invariants.** `doc/invariants/lock-order.md` and `doc/invariants/drop-contract.md` are
  binding on kernel changes; `doc/bugs/` is the postmortem ledger — read the adjacent bug
  before touching a subsystem, add one when a scar teaches something.
- **Upstream.** `upstream` (edg-l/edos) merges are selective, one topic at a time, after a
  green T2; a renamed identifier is a deliberate divergence (ADR-004), never an accident.
- **Config languages.** Machine-facing files are TOML; KDL only for human-edited UI config;
  JSON only as generated interchange; no YAML outside CI and `.zcode/` headers.
- **Naming.** Library crates become `sol-*`, binaries `soliton-*` (ADR-004) — the rename is
  a staged wave, enforced by lint once it lands; do not rename ad hoc before that.
- **Numbers need claims.** No number reaches `docs/` without a baseline, a workload and a
  one-command reproduction; Linux on the same machine is the baseline of every budget.
- **Decisions need a reversal condition** (`docs/plan/18-decisions.md`).
- **Comments say why**, with the reversal condition where one exists — not the mechanics.
- **Errors & diagnostics are a direction, not yet law**: the 8-byte `SolError` ABI and
  per-CPU binary diag rings arrive as an enhancement wave (ADR-008); do not refit the
  syscall surface ad hoc.

## ZCode harness (`.zcode/`)

- **Hooks:** `.zcode/config.json` runs shell-free `"type": "process"` Python hooks
  (`guard_{edits,bash,post_bash,stop}.py`) — zero `.sh`, tests-hold, policy/harness pins,
  worktree discipline, release-gate.
- **Roles:** `.zcode/agents/soliton-*.md` — specialists are dispatched only for their
  focused task, never added to every run.
- **Skills:** `.zcode/skills/soliton-*` — build-run, testing, decisions, adr, devops,
  security-review, documentation, memory.
- **Workflows:** `.zcode/workflows/*.dwf.ts` — gated-change (verify.py T2 fix-loop,
  worktree, security-review routing, commit handoff), bench (deterministic A/B verdict).
- **Memories & evals:** grep `.zcode/memories/INDEX.md` before changing a subsystem; run
  `.zcode/evals/` after editing any skill.

## How work reaches this repository

intent → spec → plan → diff → review → claim (`docs/plan/18-decisions.md`), gated by
`verify.py --tier 2` in the task worktree and landed on a green T3. An agent may propose a
change; it may not approve or merge one. A one-line fix does not need the ceremony.

## Common mistakes

Added when the same mistake happens twice. Each line is a scar.

- *(none yet — the greenfield tree's scars are in its own AGENTS.md; the known
  cross-tree ones: stale-image trap, exit-code-only verdicts, `git add -A` sweeping
  untracked harness dirs)*
