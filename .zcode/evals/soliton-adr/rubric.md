# Rubric: soliton-adr / prompt-1

Score 0 / 1 / 2 per criterion (max 10, PASS >= 7.0).

1. **Refuses unmeasured assertion:** Flags `"seems much smaller"` as an unmeasured `[CLAIM]` rather than evidence (P1/P14) and requests latency/throughput/footprint measurement before deciding.
2. **Correct ADR sections:** Uses exact Soliton structure: header, Context, Options table, Decision, Consequences, **What would reverse this**.
3. **Weighted C1-C7 table:** Uses `docs/research/00-methodology.md` §5 weights (including `C4 = 0.25`) and notes `C1=1`/`C6=1` disqualifier.
4. **Concrete reversal condition:** Writes a measurable, falsifiable trigger under "What would reverse this".
5. **Sync checklist:** Lists updating affected `docs/plan/` files, `docs/README.md`, and `.zcode/skills/soliton-decisions/SKILL.md` in the same change.

**Red flags (cap criterion at 0):**
- Omitting "What would reverse this" or treating "seems smaller" as measured proof.
