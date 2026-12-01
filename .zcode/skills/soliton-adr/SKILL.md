---
name: soliton-adr
description: When a Soliton choice needs an ADR in docs/plan/18-decisions.md and how to score C1-C7 with a mandatory reversal condition.
when_to_use: Load when drafting, amending, or reversing an Architecture Decision Record in docs/plan/18-decisions.md.
---

# Writing a Soliton ADR (`docs/plan/18-decisions.md`)

## When an ADR is required
Write or refine an ADR whenever a choice is expensive to reverse: kernel/ABI contracts, isolation boundaries, on-disk/wire formats, toolchain/scripting/config rules, major dependencies, or reversing an existing ADR. Small local refactors do not need one.

## Required structure (match existing ADRs verbatim)
1. **Header:** `## ADR-NNN — <Subsystem>: <crisp decision statement>`
2. **Context:** evidence-tagged facts (`[CODE]`, `[DOC]`, `[PAPER]`, `[CLAIM]`, `[INFERRED]`, or host measurements). Never cite unverified claims as measured facts.
3. **Options table:** score every credible option `1–5` on `docs/research/00-methodology.md` §5 weights:
   `C1 Safety 0.20 · C2 Velocity 0.15 · C3 Reuse/Licence 0.10 · C4 Performance 0.25 · C5 Future-proof 0.15 · C6 Delivery risk 0.10 · C7 Operability 0.05`.
   An option scoring `1` on `C1` or `C6` cannot win on weighted total.
4. **Decision:** concrete rules and boundaries.
5. **Consequences:** costs accepted and capabilities gained.
6. **What would reverse this (mandatory):** concrete measurable trigger that re-opens the decision.

## Sync rule
In the same change, update any affected section of `docs/plan/{16,17,20,21,22}`, `docs/README.md`, `.zcode/skills/soliton-decisions/SKILL.md`, and `AGENTS.md`.
