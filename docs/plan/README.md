# docs/plan/ — how this project is run

Read in this order:

1. `18-decisions.md` — the ADR ledger. Every decision carries a reversal condition;
   `xtask lint` (once ported) refuses an ADR without one.
2. `22-dev-workflow.md` — the verification tiers, the diff blast-radius table, and the
   agent loop discipline.
3. `21-roadmap.md` — what waves come next (harness port → rename → enhancement tracks).

Upstream's product documentation lives in `doc/` and stays untouched where possible —
merges from `upstream` (edg-l/edos) stay cheap while that holds. This directory is the
successor project's own governance layer.
