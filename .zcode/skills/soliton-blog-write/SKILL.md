---
name: soliton-blog-write
description: Write and publish clean HTML Soliton OS blog posts in docs/blog/ — simple transparent prose, annotated code parts, cross-linked references, inline SVG diagrams, and file:// + HTTP link integrity.
when_to_use: Load when writing, editing, annotating code, drawing SVG diagrams, or publishing HTML blog entries under docs/blog/.
---

# Writing & Publishing Soliton Technical Blog Posts

Write clean, calm, technically exact HTML posts matching the active Japanese-minimalist theme in `docs/blog/css/style.css`.

## 1. Prose style: simple, transparent, professional

- **Short & direct:** 2–4 sentences per paragraph; one concrete idea per paragraph; active voice.
- **Mechanism first:** explain *what happens in memory, on the wire, or on the CPU* before naming abstractions.
- **Define on first use:** briefly gloss Soliton-specific terms (`frame`, `fused`, `SolError`, `Pager`, `T0–T3`) when first introduced in a post.
- **Honest engineering voice:** state trade-offs, unsolved gaps, and ADR reversal conditions plainly.
- **Zero fluff:** no hype ("revolutionary", "blazingly fast", "game-changer"), no filler openings ("In today's modern computing landscape…"), no emojis anywhere.

## 2. Code parts commenting (why, not syntax)

- Copy real, verified code from the repository and label the header with exact path and lines (`kernel/abi/src/lib.rs · lines 10–26`).
- Keep snippets concise (**8–25 lines**, **≤ 78 characters wide**) so they read cleanly without horizontal scrolling on desktop.
- Use the active theme's semantic syntax classes (`tok-kw`, `tok-ty`, `tok-cm`, `tok-st`, `tok-nu`) sparingly — black ink stays dominant.
- **Annotate parts transparently** using the active theme's commentary pattern (linked numbered pills, line-range `<dl>`, or `Lxx` badges right below the snippet):
  - **Good comment:** explains the invariant, memory ordering, cache-line layout, failure mode prevented, or link to an ADR.
  - **Bad comment:** restates Rust syntax ("defines a public struct", "returns Ok").

## 3. Reference usage & bidirectional footnotes

- Cite every architectural claim, design precedent, or measurement inline with a superscript link immediately after the punctuation or clause:
  ```html
  <p id="cite-1">...<a class="cite" href="#ref-1" aria-label="Reference 1">[1]</a></p>
  ```
- In `#references`, give every entry `id="ref-N"`, full provenance (ADR number, repo file path, commit hash, or paper/spec title + year), and a return link `<a href="#cite-N" aria-label="Return to citation N">&hookleftarrow;</a>`.
- Keep citation numbers strictly sequential (`[1]`, `[2]`, …) in order of first appearance.

## 4. Inline SVG technical diagrams

- Draw diagrams as clean inline `<svg viewBox="...">` directly inside the HTML — never external raster images or third-party chart embeds.
- Match the Japanese-minimalist aesthetic: white ground, straight `1px–1.3px` black lines, generous whitespace, and at most 2–3 whisper-soft pastel fills taken from `css/style.css`.
- Always include `<title>` and `<desc>` with `role="img" aria-labelledby="..."`, plus a crisp `<figcaption>` stating the figure number and takeaway in one sentence.

## 5. Folder structure, `Contents`, and `file://` + server parity

Every blog post obeys the finalized **Seijaku · V2 Book Serif** layout and this exact structure:
```text
docs/blog/
├── index.html              # archive & menu
├── css/style.css           # single shared Seijaku V2 Book Serif stylesheet
├── workflow/index.html     # engineering workflow & T0–T5 tiers
├── milestones/index.html   # visual work progress, timeline, done / now / to-do
├── phases/index.html       # five architectural build phases & gate schedule
├── 01/index.html           # entry 01 — M0.1 tooling & verification
└── 02..05/index.html       # kernel/arch series — GDT, paging, IDT, TSC
```

- **Top navigation menu (constant across all pages):** `Index`, `Workflow`, `Milestones`, `Phases` using explicit relative `index.html` links (`../index.html`, `../workflow/index.html`, `../milestones/index.html`, `../phases/index.html` from any subdirectory).
- **HTML files are named `index.html` only** inside named or zero-padded numbered folders (`01/`, `02/`, …).
- **Explicit relative `index.html` links everywhere** — NEVER root-absolute (`/css/style.css`, `/01/`) and NEVER bare folder hrefs (`../01/`, `./02/`), because bare directories break when opened locally via `file://`.
- **Zero external requests:** no Google Fonts, no CDN CSS/JS, no remote images. Pure standalone HTML + local `css/style.css`.
- **Three-column article canvas (posts and wide pages):** the `.article-grid` reserves a left margin column, the central prose column, and the right margin column. The article text fills the ENTIRE central column — never cap it with a narrower `max-width`. The sticky `.toc-rail` (`Contents`) lives in the right margin column and lists every `<section id="...">` in exact order. The left margin column is used by floated margin components, placed directly after the anchor paragraph, each ≤ 260 characters so stacked notes stay near their anchors:
  - `<aside class="margin-note"><span class="mn-num">M1</span>Text…</aside>` — side notes, spec quotes, cross-references, marks (`.is-plain` drops the top rule);
  - `<aside class="margin-figure">` with a minimal inline SVG + `figcaption` (`Fig. M1 — …`) — small margin diagrams.
- **Archive, pager & progress sync:** when adding entry `NN`, add its row to `docs/blog/index.html`, wire the previous entry `(NN-1)/index.html`'s "Next" pager link to `../NN/index.html`, and update `docs/blog/milestones/index.html` (and the status strip on `index.html`) whenever a milestone work package advances.

## 6. Pre-publish verification checklist

Before finishing a post, verify mechanically (using `python3 -I`, zero shell scripts):
- [ ] Every relative `href` in every `docs/blog/**/index.html` resolves to an existing file on disk.
- [ ] Every internal `#fragment` (`#section`, `#ref-N`, `#cite-N`, `#cn-N`) matches a real `id="..."` on that page.
- [ ] Zero external `http://` / `https://` asset loads (`<link>`, `<script>`, `<img>`) and zero emoji characters.
- [ ] Every `<svg>` has `aria-hidden="true"` (decorative mark) or `role="img"` + `<title>` + `<desc>` (content diagram).
- [ ] No real numbers without baseline + workload + reproduction (I8).
- [ ] `python3 -I tools/scripts/verify.py --tier 2` passes cleanly.
