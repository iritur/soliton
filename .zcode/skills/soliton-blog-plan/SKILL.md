---
name: soliton-blog-plan
description: Plan short, technically accurate Soliton OS blog posts — source audit, evidence verification, narrative outline, SVG diagram spec, code excerpt selection, and reference list.
when_to_use: Load before planning, scoping, or outlining any Soliton development blog post or series in docs/blog/.
---

# Planning a Soliton Technical Blog Post

Produce a tight, source-verified blueprint before writing a single line of HTML.

## 1. Scope tightly (one concrete topic per post)

- Target **600–1,200 words** (3–5 minute read). Split broad milestones into numbered entries (`01`, `02`, …).
- Pick **one** concrete question: a kernel mechanism, an ABI layout, a verified A/B measurement, a bug postmortem, or an ADR trade-off.
- State the exact status up front: **implemented & measured**, **implemented (functional)**, or **architecture / stub design**. Never blur planned budgets into measured results.

## 2. Primary-source audit

Before outlining, read the authoritative sources in the repository:
1. Relevant ADRs in `docs/plan/18-decisions.md` (especially options, rationale, and **What would reverse this**).
2. Architecture/subsystem specs (`docs/plan/17-architecture.md`, `19-ui-library.md`, `22-dev-workflow.md`) and research studies (`docs/research/`).
3. Actual source files (`kernel/`, `system/`, `ui/`, `apps/`, `tools/`) and `git log` for exact symbols, line spans, and commits.
4. Check `.zcode/memories/INDEX.md` for measured baselines or traps worth explaining transparently.

**Evidence gate (Soliton I8):** every performance number included in a plan must record its baseline, workload, host machine, and one-command reproduction. Drop any figure that cannot be traced.

## 3. Required post blueprint

Present or record a concise plan with seven elements:

1. **Destination & metadata:** next sequential folder `docs/blog/NN/index.html` (zero-padded `01`, `02`, …), title (≤ 10 words, concrete), 2-sentence standfirst, milestone tag, date.
2. **Audience takeaway:** one sentence — what a systems engineer understands after reading this post.
3. **Section outline (`Contents`):** 3–5 numbered sections with stable lowercase `#anchor` IDs following a clear progression:
   - `01` **Problem & constraint** — concrete failure mode or bottleneck first.
   - `02` **Mechanism / architecture** — how Soliton solves it (plus inline SVG if spatial/flow).
   - `03` **Code walkthrough** — real repo excerpt(s) with planned "why" commentary points.
   - `04` **Trade-offs, measurements & reversal condition** — honest limits and what would change the choice.
   - `05` **References** — ordered primary sources.
4. **SVG diagram spec (0–2 figures max):** only when geometry/flow beats text. Name each node, boundary, arrow direction, and single invariant the diagram makes obvious.
5. **Code excerpt spec (1–3 excerpts max):** exact `path/to/file.rs:start-end` (target 8–25 lines per snippet) + bullet list of the 2–4 specific lines or blocks to explain ("why", never syntax paraphrase).
6. **Reference register:** ordered `[1]`..`[n]` mapping each planned claim to its exact ADR, crate file, commit, or external paper/repo.
7. **Link update list:** note `docs/blog/index.html` and the previous entry `docs/blog/(NN-1)/index.html` pager that must be updated upon publishing.
