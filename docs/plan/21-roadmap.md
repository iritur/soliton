# 21 Roadmap

Sequenced waves; each wave's units merge only on a green T3.

## Wave 0 — takeover (2026-12-09)

- [x] Fork hosted at `iritur/soliton`, upstream preserved, trunk pushed.
- [x] Toolchain (`edos`, fork Rust std) installed from the pinned release asset.
- [ ] Baseline on untouched trunk: `make all` green; `make test`; `make guest-check`;
      tag the merge-base the harness measures against.

## Wave 1 — harness port (in flight)

- [x] Generic harness: `tui/`, `lock.py`, `lint_no_shell.py` + legacy inventory.
- [x] `vm.py` — QEMU/KVM gate runner on the edos device profile.
- [x] `verify.py` — tiers, classify/security tables, `no_skip.txt`.
- [x] `test.py` — blast-radius suite selector.
- [ ] `build.py` — preset wrapper over `make` (all/iso/hdd/test/smoke), provenance.
- [ ] `bench.py` — claim schema + first baselines (boot, image size, fsbench, perf-kvm).
- [ ] `setup.py` + `tools/toolchain-pins.toml` + `tools/setup-platforms.toml` catalogs.
- [ ] `tools/xtask` — doctor (host readiness), lint (naming map, ADR reversal check),
      size reporting, selftest; wired into `verify.py` T1.
- [ ] `.zcode/` — hooks, agents, skills, gated-change/bench workflows.
- [ ] `AGENTS.md` + `docs/plan/` (this wave) — done alongside.
- [x] CI: upstream's six jobs kept (better-scoped, cached); a `harness` job added
      (Python selftests + classifier smoke + ci_yaml guard + zero-new-shell audit).
- [ ] Fix upstream's hardcoded `/home/edgar/dev/edos-v2` paths (wedge-probe/resolve/ab).

## Wave 2 — Soliton rename (ADR-004)

1. User-facing names: binaries, ISO names, scripts, docs, toolchain link name.
2. `libs/` → `sol-*`, binaries → `soliton-*`; naming lint enforced.
3. Toolchain fork rename (target triple + `sol_rt`), CI-built, pin flipped.
   Accept the upstream-merge cost once this wave lands.

## Wave 3 — close the uncovered gates (first enhancement)

- [ ] Nightly workflow: nvme-check (~12 min), storage, recovery, orphan, ssh, profile
      checks on a KVM runner; run_log artifacts on failure; always-fail alarm job.
- [ ] Wire `guest-check` into `release prepare`.
- [ ] All six validated locally + one `workflow_dispatch` run before relying on schedule.

## Later enhancement tracks (owner picks per session)

- Performance program: Linux-baselined budgets on boot, IPC, sched, EFS paths (ADR-008).
- Soliton-idea infusion: determinism where cheap, error ABI wave (ADR-009), per-CPU
  discipline audits against `doc/invariants/`.
- Desktop/compositor polish (GUI_PLAN.md, window-lock soak as a gate).
