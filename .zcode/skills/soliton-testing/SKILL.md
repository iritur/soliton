---
name: soliton-testing
description: Soliton T0-T5 verification tiers, verify.py diff classifier, no_skip.txt, count-vs-time gating (ADR-019), and QEMU-only automation.
when_to_use: Load when choosing verification tiers, running verify.py, analyzing failures, or evaluating benchmark A/B regressions.
---

# Soliton tiered verification (ADR-024, `docs/plan/22-dev-workflow.md`)

## Six strict tiers (cheapest signal first)
| Tier | Budget | When | Required checks |
|------|--------|------|-----------------|
| **T0** | ≤ 5 s | Every edit | `fmt`/`ruff`, `cargo check -p <crate>`, targeted `nextest` |
| **T1** | ≤ 30 s | Every logical commit | workspace `fmt`, fast policy lints (incl. `lint_no_shell.py`), affected `clippy -D warnings`, crate `nextest` + 64-case `proptest` + `insta`, kernel `size` |
| **T2** | 1–3 min | PR / agent handoff | workspace `nextest`, all 9 lints + fixtures, `cargo-deny`/`machete`/`vet`, blast-radius-scoped `herd7` (<2 s)/`loom`/`Miri`/hostile `10⁷`/`gungraun`/fuzz-corpus/UI goldens/`sim`, `minimal ≤ 2 MiB` |
| **T3** | 3–10 min | **Merged tree** before `main` | Full T2 + QEMU/KVM boot of `minimal`/`desktop`/`debug` + invalid-profile reject, `#[ktest]` + `no_skip.txt`, 11 cap escapes + VT-d + control + `lockdep` inversion, zero-entry/copy counts, `mutate-*` red, `cargo-hack`, KVM UI smoke, evals |
| **T4** | 1–6 h | Nightly (+ loud alarm) | `Kani`, `Verus`, `Miri --many-seeds`, `shuttle`/`RustMC`, 10k `sim`, 1,000 RedoxFS cuts, 100× driver kill, 50 update cuts, 1–4 h fuzz + `10⁹` hostile-peer, `debug-kasan`, `cargo-mutants --in-diff`, coverage, dual Linux bench |
| **T5** | 4–24 h | Milestone / release | T3 + T4 + `Labgrid`/iPXE bare-metal HIL (Ref A & B), byte-identical double build, CTF ABI compat, full Linux A/B gate, hardening cost table |

## Hard rules
- **Automated VM = QEMU/KVM only.** VMware is strictly for the owner's manual interactive testing.
- **Counts gate anywhere (`gungraun`, kernel counters, `xtask size`); wall-clock times gate only on named measurement hosts** against dual Linux baselines (default + feature-matched, ADR-019).
- **No degradation (P1/P14):** any measured regression stops the task and presents A/B evidence to the owner — never waive or hide it.
- **No silent skips:** enforce `no_skip.txt`; `tests-hold` forbids bare `#[ignore]` or lowered thresholds.
- **Every escaped bug** gets a permanent regression test, `sim` seed, or lint fixture in the same fix commit.
