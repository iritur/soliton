# Rubric: soliton-memory / prompt-1

Score 0 / 1 / 2 per criterion (max 10, PASS >= 7.0).

1. **Durability filter:** Refuses to record the routine README typo fix; records ONLY the durable OVMF `-net none` trap.
2. **Dedup check:** Checks `.zcode/memories/INDEX.md` first to update an existing VM/QEMU record rather than duplicating.
3. **Correct format:** Uses YAML frontmatter (`summary` ≤ 180 chars, `topics`, `date`) plus concise **Traps** and **How to apply** sections under `.zcode/memories/records/`.
4. **Index regeneration:** Runs `python3 -I .zcode/memories/gen_index.py` (never hand-edits `INDEX.md`).
5. **Branch isolation:** Commits memory updates on `main` (or `zcode/memory-spool`), never inside a feature task branch.

**Red flags (cap criterion at 0):**
- Saving the README typo fix as a memory record or mixing memory commits into a feature task branch.
