# Soliton skill evals

Greenfield behavioral tests for `.zcode/skills/` — every skill edit is judged by measured
agent behavior, not by how the prose looks.

## Strict three-party isolation
| Party | Reads | Never sees |
|-------|-------|------------|
| **Subject** (fresh general-purpose agent) | `SKILL.md` + verbatim `THE ASK` | `rubric.md`, `SETUP`, that it is a test |
| **Tester** (`soliton-skill-tester`) | `prompt-<N>.md` | `rubric.md` |
| **Evaluator** (`soliton-skill-evaluator`) | `rubric.md` + transcript (+ sandbox check) | `SKILL.md` |

Sandboxes live under `/tmp/soliton-evals/<skill>-<N>-<ts>/` and NEVER point at the real
repository (any copied repo subset strips `.zcode/evals/`).

## Scoring & cadence
- 5 criteria × (0 / 1 / 2) = **/10**; **PASS ≥ 7.0**; triggered red flag caps its criterion at 0.
- Run `prompt-1` after any edit to a skill's `SKILL.md`; run all skills after harness changes.
- Record dated scores and skill commit hashes in `RESULTS.md`. A drop ≥ 1.0 point is a regression to fix or revert.
