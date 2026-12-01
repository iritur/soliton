---
name: soliton-memory
description: Read and write Soliton's durable project memory archive under .zcode/memories/ and regenerate INDEX.md.
when_to_use: Load before modifying a subsystem (to check recorded traps) or after a task to record a durable lesson.
---

# Soliton memory archive (`.zcode/memories/`)

## Before work (retrieve)
1. Grep `.zcode/memories/INDEX.md` for the subsystem, crate, or tool you are touching.
2. Read the **Traps** and **How to apply** sections of matching `.zcode/memories/records/*.md` files.

## After work (write via `soliton-memory-writer`)
- **Save only what is durable and non-obvious:** traps, hardware/VM quirks, verified measurement baselines, workflow/policy clarifications.
- **Never save:** routine commit summaries, task plans, or facts already in `docs/`.
- **Update rather than duplicate:** check `INDEX.md` first.
- **Format:**
  ```markdown
  ---
  summary: One sentence (<= 180 chars) describing the durable fact or trap.
  topics: comma, separated, keywords
  date: YYYY-MM-DD
  ---
  ```
  Followed by concise **Facts**, **Traps**, and **How to apply** sections.
- **Regenerate index:** `python3 -I .zcode/memories/gen_index.py` (check with `--check`).
- **Branch discipline:** land memory commits on `main` (or `zcode/memory-spool` when `main` is busy) — never inside a feature task branch.
