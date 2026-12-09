# 22 Dev workflow

## 1. The loop

1. **Intent → task worktree.** One task, one worktree: `../edos-wt/<task-id>`, branch
   `zcode/task/<task-id>`. `trunk` stays clean.
2. **Iterate on T0.** `python3 -I tools/scripts/test.py` tells you what your diff owes
   before you run anything.
3. **Commit on T1.** Tested, logically complete units only: `type(scope): summary` + why
   + checks run.
4. **Hand off on T2.** `python3 -I tools/scripts/verify.py --tier 2` green.
5. **Land on T3.** Boot gates green on the KVM host; merge to `trunk`; push.
6. **Nightly on T4.** The six uncovered gates; a red nightly is an alarm, not a note.

## 2. Tier contents (ADR-002)

| Tier | Budget | Contents |
|---|---|---|
| T0 | < 5 s | `make -C kernel check`; policy selftests |
| T1 | < 30 s | fmt-check + clippy (`-D warnings`, all three cargo domains) + policy lints |
| T2 | 1–3 min | T1 + check-mkfs/check-fsck + host-tests + ci_yaml guard + no_skip audit |
| T3 | 3–10 min | T2 + `make test` (in-kernel suite) + `make guest-check` (21 suites, one boot) |
| T4 | nightly | T3 + nvme/storage/recovery/orphan/ssh/profile-check + soak |

Budgets are targets: a tier that cannot meet its budget is mis-scoped (ADR-002's
reversal condition), not extended.

## 3. Diff blast-radius table

`verify.py --classify --base trunk --json` maps changed paths to classes; `test.py`
maps classes to suites. The table is the contract:

| Class | Paths | min tier | Notes |
|---|---|---|---|
| kernel | `kernel/` | T3 | boots required; invariants in `doc/invariants/` bind |
| userspace | `programs/` | T3 | guest wave covers it |
| libs | `libs/` | T3 | ABI/format crates feed kernel *and* userspace |
| host-tools | `tools/*` (non-scripts) | T2–T3 | image producers; boots when images change |
| guest-driving | `scripts/` | T3 | failures only show on real boots |
| python-tooling | `tools/scripts/`, harness policy files | T2 | selftests prove it |
| policy-workspace | makefiles, toolchain pins, `.zcode/`, `.github/`, `limine.conf` | T3 | build/harness surface changes what gates run |
| docs-only | `doc/`, `docs/`, `*.md` | T1 | spell-check your claims |

Security review is routed by `needs_security_review()` — the TCB boundaries (kernel,
ABI libs, EFS common, init, sshd, lookupd, guest drivers, CI/harness) always flag.

## 4. Harness additions land with their pins

A new check that must never skip silently adds its own `policy:` line to
`tools/no_skip.txt` in the same commit. A check that cannot run yet documents the loud
skip with install instructions (owner rule) — silent passes are the enemy.

## 5. Known traps (cross-tree scars)

- **Stale-image trap:** diff the artifact QEMU actually loads against the file GDB
  reads, before debugging anything.
- **Exit-code-only verdicts lie:** QEMU startup failures share the suite's pass code;
  the serial log is the verdict.
- **`git add -A` sweeps untracked harness dirs.** Add files deliberately.
- **Disk rebuilds under a running gate:** `scripts/edos-vm stop` first; the qcow2 write
  lock otherwise reads as a test failure.
