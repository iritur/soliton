# 18 Decision records

One entry per decision, newest number highest. Every entry carries
**What would reverse this.** — the condition under which we reopen it. A decision whose
reversal condition can never fire is not a decision, it is a belief; write those down
somewhere else.

---

## ADR-001 — Adopt edg-l/edos as the Soliton base

**Decision.** The greenfield Soliton tree (`iritur/soliton-greenfield`, parked at
`38ca82b`) is superseded by adopting edg-l/edos trunk `3580f7d4` as the base of the OS
that carries the Soliton name. The fork lives at `iritur/soliton`; `upstream` points back
at edg-l/edos for selective merges. The greenfield tree is parked, not deleted: its
harness, blog and memories remain the source template for this port.

**Why.** edos has, working and proven on real hardware, what the greenfield tree planned
on paper: SMP + COW fork + TLB shootdowns, a journaled FS with fsck, TCP/IP, USB, a
userspace compositor, ~139 programs on a forked real Rust std. The greenfield plan's
discipline (tiers, bench budgets, ADRs, agent harness) is portable; edos's working kernel
is not replaceable by documents. Starting from working code and adding discipline beats
starting from discipline and adding code.

**What would reverse this.** If merges from upstream become a dominant maintenance cost
while the enhancements that motivated adoption stall behind them, re-evaluate (hard-fork
or return to greenfield with the harness lessons baked in).

## ADR-002 — Verification tiers run on this tree as T0–T4

**Decision.** `tools/scripts/verify.py` is the authoritative gate: T0 iterate (<5 s),
T1 commit (<30 s), T2 hand off (1–3 min), T3 land (3–10 min: `make test` + `guest-check`
on KVM), T4 nightly (the six gates upstream CI never runs: nvme, storage, recovery,
orphan, ssh, profile). Tiers drive the repo's GNUmakefile targets, never a parallel copy
of cargo invocations. `tools/no_skip.txt` pins the checks that may never skip silently.

**Why.** Upstream already lost regressions to uncovered gates (`doc/ci.md` names six);
the tier ladder prices every change's blast radius instead of one gate for everything.

**What would reverse this.** If the tier contents misprice reality — T2 slower than its
budget on every run, or T3 letting through what it claims to catch — re-scope tiers; the
budget numbers are targets, not identity.

## ADR-003 — Python owns dev scripting; zero NEW shell scripts

**Decision.** New dev scripting is Python 3 (`python3 -I`, stdlib-first) in `tools/scripts/`
or `scripts/`. No new `.sh`/bash anywhere. The six shell scripts inherited from upstream
(`tools/lint-shell-legacy.txt`) are a burn-down inventory, not an amnesty: a rewritten
script deletes its line in the same commit, and the lint fails on stale inventory lines.

**Why.** Upstream is already 19-Python/6-bash; finishing the conversion keeps one language
for the harness, and `python3 -I` keeps agent-driven and CI-driven runs hermetic.

**What would reverse this.** If a gate proves genuinely impossible in stdlib Python
(neither `uv`-packaged nor portable), the ADR gets a narrow, written carve-out — not a
quiet shell script.

## ADR-004 — Rename to the Soliton identity: `sol-*` libraries, `soliton-*` binaries

**Decision.** The tree is renamed, staged: (1) user-facing names (binaries, ISO names,
scripts, docs), (2) `libs/` crates to `sol-*` and binaries to `soliton-*` (ADR-021 lineage
from the greenfield tree), (3) the forked Rust toolchain: fork `edg-l/rust`, rename the
target triple `x86_64-unknown-edos` → `x86_64-unknown-soliton` and `edos_rt` → `sol_rt`,
build in CI, flip the pin. Attribution (LICENSE, NOTICE) survives every step.

**Why.** The owner's decision; the identity is the product. Staging keeps each step
gate-green and reversible via the toolchain pin.

**What would reverse this.** If the toolchain rebuild/rename breaks reproducibility in a
way that costs more than the identity is worth, stop at stage (2) and keep the internal
target triple — the pin documents it.

## ADR-005 — Config languages: TOML machine-facing, KDL human-facing UI, JSON interchange

**Decision.** Machine-facing files (toolchain pins, manifests, tool config) are TOML. KDL
only for human-edited UI configuration if such files arrive. JSON only as generated
interchange. No YAML outside GitHub CI and `.zcode/` headers.

**Why.** Matches upstream practice today (`.pin`, Cargo.toml) and the greenfield rule;
one less format to parse by hand.

**What would reverse this.** If a subsystem needs a config format these cannot express
honestly, that subsystem's ADR argues the exception.

## ADR-006 — Upstream merges are selective and deliberate

**Decision.** `upstream` (edg-l/edos) merges land one topic at a time, after a green T2,
into a task worktree, and never carry renames (the rename wave is ours, applied on our
side). We do not track upstream mechanically; we cherry-pick what serves the roadmap.

**Why.** Full rename divergence is chosen (ADR-004); mechanical tracking would multiply
every upstream merge by the rename surface.

**What would reverse this.** If upstream lands a fix we need and the topic cherry-pick
costs more than a merge, merge the topic with rename-aware conflict resolution and
record it in the commit.

## ADR-007 — The agent harness: verify.py authority, worktree discipline, guarded hooks

**Decision.** AI work runs in `../edos-wt/<task-id>` on `zcode/task/<task-id>`, commits
tested logical units, and hands off on a green T2 from `verify.py`; trunk lands on T3.
`.zcode/` carries the process hooks (edit/bash/stop guards), the specialist agent roles,
the skills and the gated-change/bench workflows ported from the greenfield tree.
Specialists are dispatched for focused tasks, never attached to every run.

**Why.** The greenfield tree's harness is proven (one-worktree parallelism, tests-hold,
policy pins); it is what makes an adopted tree safe for agents on day one.

**What would reverse this.** A hook that blocks honest work twice gets its rule
rewritten, with the scar recorded in AGENTS.md — the harness serves the work, not the
reverse.

## ADR-008 — Efficiency is measured against Linux on the same machine

**Decision.** Every performance claim carries a baseline, a workload and a one-command
reproduction; wall-clock claims only on the named machine, count-based claims anywhere.
`tools/scripts/bench.py` (port pending) stores quantile baselines in
`tools/bench/baselines/*.toml`, and merge gates use budgets, not vibes. First suites on
this tree: boot time, image size, `fsbench-run` throughput, `perf-kvm` profiles.

**Why.** Upstream has fsbench and perf-kvm but no budget framework; the greenfield tree's
claim-schema/quantile machinery is the missing half.

**What would reverse this.** If the framework's overhead distorts the measurements it
certifies, measure the framework and shrink it.

## ADR-009 — Direction (not yet law): a closed error ABI and lockless diagnostics

**Decision.** A future wave ports the greenfield error design onto this tree: an 8-byte
`Copy` error record generated from a single TOML source, and per-CPU lockless binary diag
rings for kernel logs, replacing ad-hoc print-based paths where they gate performance.
Until that wave lands, upstream's logging stays untouched.

**Why.** The syscall surface and logging are load-bearing; they deserve a design wave,
not opportunistic refits.

**What would reverse this.** If upstream lands its own error/diag design first, evaluate
adopting theirs instead of porting ours.

---

## Index

| ADR | Topic | State |
|---|---|---|
| 001 | edos adoption as the Soliton base | accepted 2026-12-09 |
| 002 | T0–T4 verification tiers, verify.py authority | accepted 2026-12-09 |
| 003 | Python dev scripting, zero NEW shell | accepted 2026-12-09 |
| 004 | Soliton/sol-* rename wave | accepted 2026-12-09 (staged) |
| 005 | Config languages | accepted 2026-12-09 |
| 006 | Selective upstream merges | accepted 2026-12-09 |
| 007 | Agent harness and worktree discipline | accepted 2026-12-09 |
| 008 | Linux-baselined efficiency claims | accepted 2026-12-09 (bench port pending) |
| 009 | Error ABI + diag rings direction | proposed |
