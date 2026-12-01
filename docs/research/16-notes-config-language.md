# Configuration language for Soliton: KDL vs TOML (standards, Rust crates, tooling, published claims)

> **Soliton research dossier — full survey notes behind study [`16`](16-config-language.md).** Prepared 2026-11-30/12-01 by an automated researcher from primary sources; evidence classes are defined in [00-methodology.md](00-methodology.md) §3.3. Not re-checked by a second party. The parse-speed measurement this survey lacked is study 16 §1, made on the Soliton development host with the instrument in [16-bench/](16-bench/).

Status: COMPLETE (2026-12-01; research started 2026-11-30 ~18:25Z, interrupted by usage limit, resumed and finished).
Researcher: config-language.

Scope: everything about configuration languages EXCEPT the parse-speed measurement itself (owned by
the coordinator in /var/tmp/os-research/bench-config, deliberately untouched). Section 7 collects
what third parties have *published* about speed.

Tag legend: [SPEC url] specification text · [CODE path@commit] read in a cloned source tree ·
[DOC url] official documentation/README · [POST url] published claim WITH numbers ·
[CLAIM url] statement without evidence · [INFERRED] my reasoning (premises stated).

---

## 0. Method and snapshots

Tooling on host: git 2.56.1, ripgrep 14.1.1, curl 8.23.0. No builds/tests run; read-only research.
GitHub REST API calls made: 2 (kdl-rs open-issue search; kdl-org/kdl open-issue list). crates.io API
via WebFetch: kdl, toml, toml_edit, ron, serde_yaml, yaml-rust2, json5, serde_dhall, starlark,
hocon, cargo-tomlfmt.

Clones (all `--depth 200`, each in a fresh directory; resolved HEAD recorded):

| Directory | Repo | HEAD commit | commit date |
|---|---|---|---|
| /var/tmp/os-research/repos/cfg-kdl-org-kdl | kdl-org/kdl (spec) | 89c1087d5e7f530de328f18b6a0fad54ca8ea227 | 2026-08-31 "add tools section (#567)" |
| /var/tmp/os-research/repos/cfg-kdl-org-kdl-rs | kdl-org/kdl-rs (crate) | 443af89348ed63c2392f95eb1985211e77983de3 | 2026-10-15 "fix(serde): allow interpreting omitted children as empty sequence (#197)" |
| /var/tmp/os-research/repos/cfg-toml-rs-toml | toml-rs/toml (toml, toml_edit, toml_parser) | 3830c598655c5e2ef0c22ca53e032ac78a4c96b0 | 2026-11-28 |
| /var/tmp/os-research/repos/cfg-toml-lang-toml | toml-lang/toml (spec) | beacf57367482eeb6dcd6e14f6a234b4f1c38bcf | 2026-10-31 |
| /var/tmp/os-research/repos/cfg-toml-lang-toml-test | toml-lang/toml-test | 96fd088448ec0f4d9f061c730ed7854399c46faf | 2026-10-27 |
| /var/tmp/os-research/repos/cfg-tamasfe-taplo | tamasfe/taplo | 08f343be02ce1b20296470396a42f0fa47820449 | 2026-07-28 |
| /var/tmp/os-research/repos/cfg-hougesen-kdlfmt | hougesen/kdlfmt | 0e5193746bcdd28cdf93809580b63036b5536d8c | 2026-08-13 |
| /var/tmp/os-research/repos/cfg-tree-sitter-grammars-tree-sitter-kdl | tree-sitter-grammars/tree-sitter-kdl | e8ff98a113e175b84b92ec2096820517c1e10a66 | 2026-09-09 "build: bump to 2.0.0" |
| /var/tmp/os-research/repos/cfg-ron-rs-ron | ron-rs/ron | 2588a0e3779e8cbe636086043b58af5cb6d847f4 | 2026-11-29 |
| /var/tmp/os-research/repos/cfg-nickel-lang-nickel | nickel-lang/nickel | 219562611995ef3082be5141b6abe3b58ff76830 | 2026-11-26 |
| /var/tmp/os-research/repos/cfg-kdl-org-vscode-kdl | kdl-org/vscode-kdl | 5276060c388d3a43e7221146316e5023339f4811 | 2025-01-16 |

Failed clones (repo does not exist at that path): `toml-rs/cargo-tomlfmt` (real repo is
`tbrand/cargo-tomlfmt`, judged via crates.io metadata only), `kdl-org/kdl-schema` (schema work lives
in the main kdl repo, see §3).

Shorthand used below: `kdlrepo` = cfg-kdl-org-kdl, `kdlrs` = cfg-kdl-org-kdl-rs,
`tomlrs` = cfg-toml-rs-toml, `tomlspec` = cfg-toml-lang-toml, `tomltest` = cfg-toml-lang-toml-test.

---

## 1. KDL, the standard

### 1.1 Authorship and governance
- Author: **Katerina Zoé Marchán Salvá (zkat)**, listed in the spec's RFC-style header as
  `organization: Microsoft`, plus "The KDL Contributors" [CODE kdlrepo/draft-marchan-kdl2.md@89c1087].
- The language is "based on SDLang" per the official README: "The language is based on SDLang … We
  are grateful for their work as an inspiration to ours." FAQ: "Because nothing out there felt quite
  right. The closest one I found was SDLang" [CODE kdlrepo/README.md@89c1087].
- Governance is a single-spec repo (kdl-org/kdl) + GitHub discussions; there is no standards body and
  no IETF submission (the RFC-format document is `docname: draft-marchan-kdl2-latest`,
  `submissionType: independent`, `category: exp` — an Internet-Draft *format*, not an IETF process)
  [CODE kdlrepo/draft-marchan-kdl2.md@89c1087, commit 4263a9d 2025-01-17 "Convert the specification
  into RFC format (#466)"].
- License of the spec text: CC-BY-SA 4.0 (implementations explicitly not bound)
  [CODE kdlrepo/draft-marchan-kdl2.md §note_License, README.md].

### 1.2 Version status: 2.0.0 is final; there is NO 3.0 draft
- **KDL 2.0.0 released 2024-12-21.** Spec comment: "It was released on 2024-12-21. It is the latest
  stable version of the language, and will only be edited for minor copyedits or major errata."
  [CODE kdlrepo/draft-marchan-kdl2.md@89c1087]. README: "The current version of the KDL spec is KDL
  2.0.0. For legacy KDL, please refer to the KDL 1.0.0 spec. All users are encouraged to migrate"
  and "KDL 2.0.0 has been finalized, and no further changes are expected."
  [CODE kdlrepo/README.md@89c1087] [DOC https://kdl.dev].
- Git tags on kdl-org/kdl: 1.0.0, 2.0.0, and 2.0.0-draft.1…draft.8. No tag beyond 2.0.0
  [CODE git ls-remote --tags, checked 2026-11-30].
- **No 3.0 draft exists**: `rg -i 'kdl ?3|3\.0'` over all markdown in kdlrepo finds nothing
  [CODE]. The "living spec" phrasing on kdl.dev refers to errata edits, not a new version [INFERRED
  from 1.2's finality statement + errata-only commit history below].
- Post-release spec commits are all errata/clarifications [CODE git log -- draft-marchan-kdl2.md]:
  - 2025-01-20 "UTF-8 is a hard requirement, actually (#490)"; 2025-01-21 "Exclude hex above max
    Unicode Scalar Value (#456)"; 2025-01-28 "Remove mandatory node-space before slashdash and
    children block (#499)" (fixes issue #495); 2025-04-28 underscore-digit clarification (#517) and
    whitespace-only-lines normative statement (#516); 2025-06-04 "Disallow -inf from being a
    signed-ident"; 2026-03-25 "Fix multi-line-string-body grammar (#552)" — the grammar production
    for multi-line strings was made non-greedy, i.e. the published grammar had a real bug fixed 15
    months after "final" release.

### 1.3 Formal grammar
- The spec contains a full formal grammar in a custom ABNF-with-regex-spice language, declared
  authoritative: "This is the full official grammar for KDL and should be considered authoritative
  if something seems to disagree with the text above" [CODE kdlrepo/draft-marchan-kdl2.md §Full
  Grammar]. It uses non-standard features: greedy `*`/`+`, non-greedy `*?`, a **cut point** `¶`
  ("once matched, the parser is not allowed to backtrack past that point"), set subtraction `-`,
  and negation `^` — so the grammar is executable-by-humans but not directly feedable to standard
  ABNF tools [CODE same §Grammar language]. Open issue #491 "ABNF-based Grammar" (2025-01-20,
  still open) asks for a standard-ABNF formulation [CODE API issues list].
- Open issue #534: "The meaning of { and } within the grammar language is not defined" (2025-06-30,
  open) — i.e. the grammar-metalanguage itself is under-specified [CODE API issues list].

### 1.4 Document model (summary)
[SPEC kdlrepo/draft-marchan-kdl2.md@89c1087 unless noted]
- A **document** is zero or more **nodes**. A node = a name (a string) + zero or more ordered
  **arguments** + string-keyed **properties** (unordered; duplicates allowed, rightmost wins:
  "node a=1 a=2 … the node's `a` value must be `2`") + an optional `{ … }` **children block**.
  Args and props may be freely interleaved ("much like is common with … command line tools").
- **Values**: strings, numbers, booleans (`#true`/`#false`), null (`#null` — 2.0 prefixed all
  keywords with `#`; bare `true`/`false`/`null` are syntax errors [CODE kdlrepo/CHANGELOG.md
  §2.0.0]).
- **Strings**: bare identifier strings, quoted strings with escapes (`\n \t \s \u{…}`, escaped
  whitespace), **raw strings** `#"…"#` with any number of `#` (no escapes), and **multi-line
  strings** `"""` with automatic dedent (the closing line's whitespace prefix is stripped from all
  lines; literal newlines normalized to LF).
- **Numbers**: one abstract type; decimal, hex `0x`, octal `0o`, binary `0b`, `_` separators,
  exponents; keywords `#inf`, `#-inf`, `#nan`. "There is no logical distinction in KDL between real
  numbers, integers, and floating point numbers. It's up to individual implementations to determine
  how to represent KDL numbers" [SPEC §Number]. Cross-implementation number fidelity is therefore
  not guaranteed by the format [INFERRED from that sentence].
- **Type annotations**: `(type)value` on any node name or value, e.g. `(u8)123`,
  `(published)date "1970-01-01"`. Semantics are a "suggestion": "KDL does not specify any
  restrictions on what implementations might do with these annotations". A reserved list exists
  (i8…i128, u8…u128, isize/usize, f32/f64, decimal64/128, date-time, time, date, duration, decimal,
  currency, country-2/3, email, hostname, ipv4/6, url, uuid, regex, base64, base85) [SPEC §Type
  Annotation].
- **Comments**: `//` line, nested `/* */` block, and **slashdash** `/-` which comments out an
  entire node, entry (arg or prop), or children block, structurally.
- Misc: `\` line continuation (may be followed by EOF); nested multi-line comments; UTF-8 only
  ("All KDL documents MUST be encoded in UTF-8"); disallowed literal code points (C0 controls
  except tab/newline set, DEL, surrogates, Unicode bidi controls, BOM except as first char); an
  optional version marker line `/- kdl-version 2`; v1↔v2 documents parse to identical data or fail
  outright, so dual-parsing is safe ("Migration is forward-and-backward-compatible and safe")
  [SPEC §Compatibility].

### 1.5 Known ambiguities / open issues in the specification
Open issues on kdl-org/kdl (30 returned by API at 2026-11-30, incl. PRs) [CODE API list]:
- **#545 "Spec doesn't define that child order is significant"** (2025-10-14, open) — a genuine
  data-model gap: node children are the only ordered mapping tool, yet significance of their order
  is not stated normatively.
- **#491 "ABNF-based Grammar"**, **#534 "meaning of { } within the grammar language is not
  defined"** — grammar-metalanguage gaps (§1.3).
- **#573 "Revert to mandatory spaces before non-child slashdash elements"** (2026-10-07, open) —
  the errata fix of 2025-01-28 (#499) is being contested; slashdash whitespace handling is a live
  ambiguity between spec text, grammar and test suite.
- **#505 "Clarify intended semantics of isize, usize, and regex types"**, **#510/#513 number
  suffixes as annotations** — reserved-annotation semantics fuzzy.
- **#511 "Is the braces_in_bare_id test case correct?"** — spec-vs-test-suite disagreement, open.
- **#561 "Rebooting KDL Schema/KSLv2 work?"** (2026-04-17, open) — the schema language is stalled;
  #504 "New KDL Schema" (2025-02-18, open).
- Test suite self-declared **NOT AUTHORITATIVE**: "This test suite was originally designed for a
  pre-1.0 version of the KDL specification … NOT AUTHORITATIVE. If this test suite disagrees with
  the KDL spec in any way, the most desirable resolution is to send a PR to this repository to fix
  the test itself" [CODE kdlrepo/tests/README.md@89c1087].
- Number representation unspecified (§1.4) — [INFERRED] consequence: `(i64)`-style fidelity and
  cross-language portability of large numbers depends on the implementation, unlike TOML's fixed
  int64/float64 recommendation.
- Property order explicitly unordered while duplicates are allowed — round-tripping implementations
  must make a policy choice [SPEC §Property + INFERRED].

### 1.6 Compliance / test suite
- Location: kdlrepo `tests/test_cases/` — **input: 338 files; 95 of them `*_fail.kdl` (must be
  rejected), 243 have an `expected_kdl` output file** (canonical pretty-printed parse, comments
  stripped, properties alphabetized) [CODE kdlrepo/tests @89c1087, counted with ls].
- The suite tests parse semantics only ("This test suite verifies the ability to **parse**, not
  specific quirks about internal representations") — no format-preservation or encoder round-trip
  contract [CODE kdlrepo/tests/README.md].
- The repo also ships benchmark corpora: `tests/benchmarks/html-standard.kdl` = 21,062,707 bytes and
  `html-standard-compact.kdl` = 16,131,576 bytes, "intended to be used to stress-test your parser
  and help with profiling" [CODE kdlrepo/tests @89c1087]. Useful as corpus input for the
  coordinator's benchmark [INFERRED, suggestion].
- Conformance of implementations to this suite is *not checked* for listing in the README ("The
  implementations above are not guaranteed to pass this test suite in its entirety, but in the
  future, may be required to in order to be included here") [CODE kdlrepo/README.md].

### 1.7 Implementations (independent, by language)
From the official README compatibility table [CODE kdlrepo/README.md@89c1087] — 32 entries, v1/v2
support and notes as stated there (✅ = claimed by the table, not independently verified by me):

| Language | Implementation | v1 | v2 | Notes (from table) |
|---|---|---|---|---|
| C | ckdl | ✅ | ✅ | + Python bindings + C++20 `kdlpp` |
| C#/.NET | Kadlet | ✅ | ✖ | |
| C#/.NET | KdlSharp | ✅ | ✅ | |
| Common Lisp | kdlcl | ✅ | ✖ | |
| Crystal | kdl-cr | ✅ | ✖ | |
| Dart | kdl-dart | ✅ | ✅ | |
| Elixir | kuddle | ✅ | ✅ | |
| Go | gokdl / kdl-go | ✅ | ✖ | |
| Go | gokdl2 | ✅ | ✅ | |
| Go | kdly | ✖ | ✅ | format-preserving |
| Haskell | Hustle | ✅ | ✖ | |
| Haskell | kdl-hs | ✅ | ✅ | format-preserving |
| Java | kdl4j | ✅ | ✅ | under kdl-org; original test-suite source |
| JS | kdljs | ✅ | ✅ | kdl-org |
| JS | @bgotink/kdl | ✅ | ✅ | format-preserving |
| JS | @virtualstate/kdl | ✅ | ✖ | query/JSX |
| Lua | kdlua | ✅ | ✖ | |
| Nim | kdl-nim | ✅ | ✖ | |
| OCaml | ocaml-kdl | ✅ | ✅ | |
| PHP | kdl-php | ✅ | ✖ | kdl-org |
| Python | cuddle | ✅ | ✖ | |
| Python | kdl-py | ✅ | ✅ | by Tab Atkins (spec co-editor) |
| Ruby | kdl-rb | ✅ | ✅ | |
| Rust | **kdl-rs** | ✅ | ✅ | format-preserving (see §2) |
| Rust | knus | ✅ | ✖ | "Serde-*style* derive macros (not actual Serde)" |
| Swift | kdl-swift | ✅ | ✖ | |
| XSLT | xml2kdl | ✅ | ✖ | converter |
| Zig | zig-kdl | ✅ | ✅ | format-preserving |

Maturity assessment: only kdl-rs (spec author's own, with compliance runner + LSP in-repo) is
production-grade with an active release cadence; kdl4j/kdljs/kdl-php are kdl-org-hosted but slow
(e.g. kdl4j "now supports KDL v2" commit is 2025-07-14 [CODE kdlrepo git log]); the rest are
hobby-scale projects [INFERRED from repo activity visible in kdlrepo README/log + absence of CI
conformance claims]. 5 implementations self-claim format/comment preservation (kdly, kdl-hs,
@bgotink/kdl, kdl-rs, zig-kdl) [CODE kdlrepo/README.md table].

---

## 2. KDL in Rust — the `kdl` crate (kdl-org/kdl-rs)

### 2.1 Release and adoption
- Latest: **6.7.1, published 2026-05-31**; `downloads: 3,230,225`, `recent_downloads: 1,438,497`
  (~90d) [DOC https://crates.io/api/v1/crates/kdl, fetched 2026-11-30].
- MSRV **1.95**, edition 2024 [CODE kdlrs/Cargo.toml@443af89]. MSRV 1.82 at 6.5.0, 1.71.1 at
  6.3.x, 1.70 at 6.2.2 [DOC crates.io versions list].
- Release cadence is spiky: 6.3.4 (2025-02-17) → 6.4.0/6.5.0 (2025-09-11) → 6.6.0/6.6.1/6.7.0/6.7.1
  all within 2026-05-29…31 [DOC crates.io versions].

### 2.2 Maintainers / bus factor
- Cargo.toml authors: `["Kat Marchán <kzm@zkat.tech>", "KDL Community"]`; license Apache-2.0
  [CODE kdlrs/Cargo.toml].
- Commit authorship in the 200-commit window (2021-05 → 2026-10): **Kat Marchán 155**; next-largest
  contributors have 2–5 commits each [CODE git shortlog -sn @443af89]. **Bus factor ≈ 1** [INFERRED
  from that distribution].
- The crate is a one-person dependency of everything KDL-in-Rust (niri, Zellij, ferron, system76-
  scheduler, …, §9). [INFERRED]

### 2.3 Dependencies and feature flags
[CODE kdlrs/Cargo.toml@443af89]
- Dependencies: `miette 7.6` (default-features = false; error diagnostics), `num-traits 0.2.19`,
  `winnow 1.0.4` (features `alloc`, `unstable-recover`), `serde` (optional), `kdlv1` = the **kdl
  4.7.0 crate** (optional, for v1 support — pulls the entire previous major version as a
  dependency).
- Features: `default = ["span", "serde"]`; `span` (keep source spans); `v1`; `v1-fallback` (parse
  v2, on failure retry v1). Workspace member `tools/kdl-lsp` (see §3).
- 6.4.0 (2025-09-11) removed `syn` from the dependency tree, "as part of facilitating
  `facet-kdl`, which adds very fast support for a Serde-like system" [CODE kdlrs/CHANGELOG.md
  §6.4.0] — that quote is also the crate's only self-published speed claim, and it is about
  facet-kdl, not the parser [INFERRED from rg 'perf|faster|speed|benchmark|slow' over CHANGELOG.md:
  no other hits].

### 2.4 Serde support
- **Yes, in the main crate**, since **6.6.0 (2026-05-29)** — changelog: "This is the long-awaited
  'SERDE SUPPORT? FINALLY' release. Go try it out and see how it goes! **Consider it experimental.
  We might break it in the future (with a semver-major)**" [CODE kdlrs/CHANGELOG.md §6.6.0, PR #83].
- 6.7.0 added flags/`#rest` support; 6.7.1 fixed flag bools/options; 6.7.0 added diagnostic info to
  serde errors [CODE kdlrs/CHANGELOG.md §6.7.x].
- Open serde gaps: omitted-children-as-empty-sequence fixed on main after our snapshot
  (commit 443af89 itself, 2026-10-15); issues #165 (index-arg ordering for serialization), #160
  (binary data), #159 (rename syntax), #200 (default values error), #201 (asks for knus-style
  derives) all open [CODE API issue search, 2026-11-30].
- Alternative: the separate `knus` crate offers derive-style (non-serde) deserialization, v1 only
  [CODE kdlrepo/README.md].

### 2.5 Format preservation / spans / formatter
- Positioning, from the crate's own docs: "Unlike serde-based implementations, this crate preserves
  formatting when editing … **You can think of this crate as `toml_edit`, but for KDL**" [CODE
  kdlrs/src/lib.rs@443af89, README.md].
- Round-trip: "Documents fully roundtrip: `assert_eq!(doc.to_string(), doc_str);`" (doctest with
  comments and blank lines intact) [CODE kdlrs/src/lib.rs@443af89]. Spans: every `KdlDocument`,
  `KdlNode`, `KdlEntry`, `KdlIdentifier` exposes `span() -> SourceSpan` behind the `span` feature
  [CODE rg 'pub fn span' kdlrs/src]. Formatting: `autoformat()`, `autoformat_no_comments()`,
  `autoformat_config(&FormatConfig)` on documents and nodes [CODE rg 'pub fn autoformat' kdlrs/src].
- Known formatting bugs: programmatic child nodes don't indent / don't format correctly (#190,
  #192, open); `autoformat` deletes a trailing comment (#179, open) [CODE API list].

### 2.6 no_std
- **No.** `rg -i 'no_std|extern crate' kdlrs/src` → zero hits; no `#![no_std]` attribute, no
  alloc-only gate [CODE kdlrs/src@443af89]. The crate is std-only [INFERRED from absence; also
  miette usage].

### 2.7 Performance and correctness issues (44 open issues as of 2026-11-30 [CODE API search])
Significant ones, quoted/numbered:
- **#177 (open, Bug) "Parsing some malformed documents takes exponential time (132 bytes -> 78
  seconds)"**: input `"a /-{\n".repeat(n)`; measured kdl 6.7.1, release build, aarch64 macOS:
  n=4 → 1.7 ms; n=8 → 10.0 ms; n=12 → 91.4 ms; n=16 → 1200.7 ms; n=20 → 19379.4 ms; n=22 → 78610.6
  ms (≈×2 per repetition, ~2^n). Found via cargo-fuzz slow-units; reporter parses untrusted files
  and calls it a DoS risk; zkat: "is in the slashdash parser right now". No fix as of snapshot
  [CODE API issues]. *Relevance to an OS: untrusted system config could hang the parser* [INFERRED].
- **#203 (open) "Stack overflow on valid deeply nested documents"**: 1500-deep `{}`-nesting
  (7,501 bytes) aborts the process on an 8 MB stack; 350-deep (1,751 bytes) aborts on a 2 MB
  thread; recursion cycle `base_node → node_children → nodes → node → base_node` in v2_parser.rs,
  no depth limit; comment thread adds two more overflow paths that grow with *size*: block-comment
  `commented_block` recursion (10 KB of `*` in a comment) and top-level error recovery (`"=".repeat(
  10_000)` or `"a{}b\n".repeat(10_000)` overflow). *Same OS relevance: valid deep config crashes
  the host process* [INFERRED].
- **#146 (open) "Compliance test case failures"**: 3 newer slashdash pass-cases missing from the
  bundled copy; 2 fail-cases (`multiline_raw_string_single_line_err_fail`, `unicode_delete_fail`)
  not actually asserted by the bundled validator; no maintainer response [CODE API + kdlrs/tests].
- **#131 "Large numbers fail to parse"** (open) — i128/f64 representation ceiling (§2.5 quirk:
  "Numbers without a decimal point are interpreted as `i128`… with a decimal point … `f64`")
  [CODE kdlrs/README.md + API].
- Other open: #135 keep numbers as strings (perf/lossless idea), #186 v1↔v2 conversion produces
  non-conforming documents, #195 overly complicated error message, #168 dependency duplication.
- In-repo benchmarks: **none** (no benches/ directory; no benchmark hits in CHANGELOG) [CODE
  kdlrs tree]. Any published third-party benchmark: see §7 — essentially none exists [INFERRED from
  §7 searches].

---

## 3. KDL tooling and ecosystem

- **Language server**: `kdl-lsp`, shipped *inside* kdl-rs (`tools/kdl-lsp`, version-bumped in
  lockstep, 6.7.1; tower-lsp + ropey + tokio; supports v1 via `v1-fallback`) [CODE
  kdlrs/tools/kdl-lsp/Cargo.toml@443af89]. Listed on kdl.dev as "Language Server | kdl-lsp |
  Included in kdl-rs" [CODE kdlrepo/README.md].
- **Formatters**: `kdlfmt` (hougesen; "thin cli wrapper built on-top of the official `kdl` parser
  … any formatting/parsing issues should be reported there"; v1+v2, default tries v2 then v1;
  format/check/config/completions) [CODE cfg-hougesen-kdlfmt/README.md@0e51937]; `kdl-fmt` (dj95,
  v1+v2); `kdlf` (shimeoki, codeberg, v2-only) [CODE kdlrepo/README.md tools table].
- **Editors** [CODE kdlrepo/README.md@89c1087]: VS Code (kdl-org extension; our clone of
  kdl-org/vscode-kdl shows last commit 2025-01-16 — slow-moving [CODE cfg-kdl-org-vscode-kdl git
  log]), Zed (official extension), IntelliJ IDEA, Sublime Text, vim (kdl.vim), Kate, and
  **tree-sitter-kdl** for neovim et al. — grammar repo active, commit 2026-09-09 "build: bump to
  2.0.0" indicates the grammar tracks KDL 2 [CODE cfg-tree-sitter… @e8ff98a].
- **Schema language**: "KDL Schema", "loosely based on JSON Schema", itself written in KDL,
  specified in kdlrepo `SCHEMA-SPEC.md` (347 lines) [CODE]. Status: **stalled** — open issues #561
  "Rebooting KDL Schema/KSLv2 work?" and #504 "New KDL Schema"; no validator tool is listed on
  kdl.dev [CODE API issues + kdlrepo/README.md]. [INFERRED: schema support is the weakest part of
  the KDL toolchain.]
- **Query language**: KQL (CSS-selector-like), separate spec `QUERY-SPEC.md`, explicitly "not
  finalized" as of 2.0.0 ("KQL itself is not finalized and should be considered a separate
  specification") [CODE kdlrepo/CHANGELOG.md §2.0.0 KQL]. kdl-rs implements it but its query tests
  sit in `tests/disabled_tests/` (4 files, disabled since the v2 parser rewrite, 2024-10-05)
  [CODE kdlrs/tests/disabled_tests @443af89].
- **Converters**: official lossless microsyntaxes "JSON in KDL" (JSON-IN-KDL.md) and "XML in KDL"
  (XML-IN-KDL.md) [CODE kdlrepo]; xml2kdl XSLT; browser playground kdl.dev/play [DOC https://kdl.dev].
- **Documentation quality**: good prose spec (1110 lines), FAQ, per-version notes; but the test
  suite is explicitly non-authoritative (§1.5) and the grammar metalanguage is custom [INFERRED
  from §1.3–1.5].
- **Production users** — official "Used By" list [CODE kdlrepo/README.md@89c1087] (self-reported):
  Zellij, **niri** (Wayland compositor), Bikeshed (W3C/WHATWG spec preprocessor), orogene, Onyx
  lang package manifests, **Pop!_OS / System76 scheduler**, ImStyle, fmod-rs, **mise**, Camping
  (Ruby), Iron Vault, **Microsoft TypeScript-DOM-lib-generator**, Ferron (Rust web server).
  Verification of the two most OS-relevant ones in §9.

---

## 4. TOML, the standard

### 4.1 Versions and status
- **1.0.0 released 2021-01-11**; stable, frozen [CODE tomlspec/CHANGELOG.md@beacf57].
- **1.1.0 released 2025-12-18** (tag 1.1.0): newlines + trailing commas allowed in inline tables;
  `\xHH` escapes; `\e` escape; optional seconds in times/datetimes; a set of clarifications
  [CODE tomlspec/CHANGELOG.md §1.1.0]. So the 1.1 draft is now **released**, which the task brief
  asked about.
- Post-1.1 (unreleased section): clarifications only — quoted-key comparison is ordinal (no Unicode
  normalization), tables "typically cannot be nested infinitely", arrays of tables need not be
  grouped, parsers must never *write* a BOM (reading allowed but discouraged), empty-key rationale
  [CODE tomlspec/CHANGELOG.md "unreleased" @beacf57].
- Maintainers: "Tom Preston-Werner, Pradyun Gedam, et al."; recent spec commits are dominated by
  **Martin Tournoij** (carpetsmoker) [CODE tomlspec/README.md + git log @beacf57].

### 4.2 Formal grammar
- Canonical ABNF, `toml.abnf` (247 lines), "Mark the ABNF as canonical, and reference it from the
  text specification" (since 1.0.0-rc.3); text spec `toml.md` 1100 lines [CODE tomlspec @beacf57].

### 4.3 toml-test compliance suite
[CODE tomltest@96fd088 unless noted]
- "language-agnostic test suite to verify the correctness of TOML parsers and writers…
  Compatible with TOML versions v1.0 and v1.1". Decoder contract: reject invalid, accept valid and
  emit an exactly-specified tagged JSON; encoder is the reverse. Current runner release v2.2.0
  (2026-03-30).
- Case counts (from the per-version manifests `tests/files-toml-*`):
  **TOML 1.0: 208 valid + 509 invalid = 717 cases; TOML 1.1: 218 valid + 502 invalid = 720 cases**
  [CODE rg counts on files-toml-1.0.0 / files-toml-1.1.0]. (Working tree holds 266 valid + 519
  invalid inputs; the manifests are the per-version filter.)
- What it enforces: exact data semantics (typed tagged-JSON), rejection lists per syntax corner;
  what it leaves open: integer/float width (recommends int64/float64), number spelling variants,
  >ms datetime precision, **nesting depth limits** ("Having a limit on table nesting is probably a
  good idea… A limit of 128 or 256 should be more than enough"), BOM policy [CODE tomltest/README.md
  "Untested and implementation-defined behaviour"].
- The Rust `toml` crate runs this suite in-tree via `toml-test-harness` + `toml-test-data`
  dev-dependencies (decoder, encoder, pretty-encoder) [CODE tomlrs/crates/toml/Cargo.toml
  @3830c59].

### 4.4 Model limitations (verdict-relevant)
[SPEC tomlspec/README.md + toml.md@beacf57]
- "TOML always has a hash table at the top level of the file… it doesn't permit top-level arrays or
  floats, so it cannot directly serialize some data" and "parsing it is easy, but it is not intended
  for serializing arbitrary data structures" — the spec's own words; no top-level scalars/lists.
- Nesting ergonomics: deep nesting requires repeated `[a.b.c.d]` headers or dotted keys; the spec
  now explicitly notes "tables typically cannot be nested infinitely" and toml-test advises a
  128–256 nesting cap [CODE tomltest/README.md] — recursion-cost concerns are mainstream
  [INFERRED].
- Arrays of tables (`[[x]]`) have definition rules (redefinition forbidden, grouping optional per
  1.1 clarification); a frequent source of user error per community discussions [CLAIM
  https://github.com/toml-lang/toml/issues — many; not individually catalogued].
- Dates are first-class with **four** datetime types (offset datetime, local datetime, local date,
  local time) — richer than most config needs, and a known deserialization pain point in Rust
  (chrono/time coupling) [INFERRED from SPEC types + Rust crate structure (toml_datetime)].
- No null type; heterogeneous arrays are allowed since 1.0 ("Allow heterogenous values in arrays",
  CHANGELOG 1.0.0-rc.1) — but *tables* are homogeneous maps (string keys only).

### 4.5 Adoption
- Cargo (Rust), Python `pyproject.toml` (PEP 518/621), Go `go.mod`, Hugo, many package managers
  [CLAIM https://github.com/toml-lang/toml/wiki — the official catalog; not itemized here].
- Rust-language gravity: `toml` crate ~1.21e9 total downloads, `toml_edit` ~1.09e9 (§5.1) —
  essentially every Rust developer's toolchain parses TOML [DOC crates.io].

---

## 5. TOML in Rust — `toml` and `toml_edit` (toml-rs/toml)

### 5.1 Releases and adoption
[DOC https://crates.io/api/v1/crates/{toml,toml_edit}, fetched 2026-11-30]
- **toml 1.2.3+spec-1.1.0** (2026-11-25) — `downloads: 1,214,297,732`, `recent_downloads:
  348,244,380`; MSRV 1.85. Version strings carry the implemented spec (1.1.0).
- **toml_edit 0.25.21+spec-1.1.0** (2026-11-25) — `downloads: 1,094,579,270`, `recent_downloads:
  315,475,123`.
- Monorepo also holds `toml_parser 1.1.7` (zero-copy parser), `toml_writer 1.2.0`,
  `toml_datetime 1.1.3`, `serde_spanned 1.1.3` [CODE tomlrs/crates @3830c59].
- Maintainership: **Ed Page (epage) 962 of the 1135 commits** in the 2024-01→2026-11 window; next:
  renovate[bot] 133, David Hotham 20 [CODE git shortlog @3830c59]. Bus factor ≈ 1–2 humans, but
  this is the de-facto Rust TOML stack consumed by Cargo itself, and the Cargo team employs/stewards
  epage [INFERRED from commit dominance + the crate's role].

### 5.2 Features
[CODE tomlrs/crates/toml/Cargo.toml, crates/toml_edit/Cargo.toml @3830c59]
- **toml**: `default = ["std", "serde", "parse", "display"]`; `preserve_order` (indexmap),
  `fast_hash` (foldhash), `unbounded` (disables the recursion limit — note the doc comment warns
  about stack overflow on deep input), `debug`. Serde **in-crate**.
- **toml (no_std): YES** — `#![cfg_attr(all(not(feature = "std"), not(test)), no_std)]`
  [CODE tomlrs/crates/toml/src/lib.rs:143]; keyword list includes "no_std" [DOC crates.io keywords].
  `toml_parser` likewise no_std-capable (features `alloc`/`std`/`simd`/`unsafe`).
- **toml_edit**: format-preserving ("parse and modify toml documents, while preserving comments,
  spaces *and relative order* of items"), features `parse`, `display`, `serde`, `debug`,
  `unbounded`. **std-only** (indexmap dep forced to std; no no_std attribute) [CODE]. Stated
  non-preservation limits: "Order of dotted keys (issue #163); Lack of trailing newline (issue
  #1158)" [CODE tomlrs/crates/toml_edit/README.md].
- **toml_parser**: new extraction (1.x, 2026); "Zero-copy parsing of TOML", "no_std support,
  including putting users in charge of allocation choices" [CODE tomlrs/crates/toml_parser/
  README.md + src/lib.rs:7,16 @3830c59]. Its CHANGELOG shows the hardening path expected of a
  parser facing hostile input: "Remove stack overflow with *many* `=` in a row", "…*many* `+`/`-`",
  "Handle a stack overflow on invalid TOML files", "Error, rather than stack overflow in serde, for
  many dotted keys" [CODE tomlrs/crates/toml_parser/CHANGELOG.md @3830c59].

### 5.3 Published performance claims (numbers + date + methodology)
1. **epage, "A Journey in Optimizing toml_edit", 2021-09-30** [POST
   https://epage.github.io/blog/2021/09/optimizing-toml-edit/]. Methodology: criterion
   benchmarks on two files — small: `cargo init` output; large: Cargo's own `Cargo.toml` — plus
   callgrind/kcachegrind instruction profiling. Numbers:
   - Large file: `toml_edit` parse **271 µs → 149 µs**; `toml_edit::easy` (the serde layer)
     **634 µs → 179 µs**; then-current `toml-rs` reference: **121 µs**. Small file: toml_edit
     **8.7 µs → 4.0 µs**; easy **20.7 µs → 5.0 µs**; toml-rs **4.7 µs**.
   - Step contributions: KString "dropped our larger benchmark from 250us to 203us"; dispatch/error
     path "Errors::merge was costing around 12% of our total instruction count" (182→160 µs); serde
     datetime fix "602us to 484us"; untagged-enum fix "484us to 181us" ("toml_edit::easy was 3x
     slower than both toml-rs and toml_edit").
   - Verdict then: format-preserving parse ≈ 1.23× the cost of the plain toml-rs parse on the large
     file (149 vs 121 µs) [INFERRED arithmetic on POST numbers].
2. **toml-rs/toml CHANGELOG "Performance" sections — activity without numbers** [CODE
   tomlrs/crates/toml/CHANGELOG.md @3830c59]: 1.2.0 (2026-11-04): "Pre-allocate serialization
   buffer", "Speed up writing of syntax/strings/keys", "Reuse key allocations"; 1.2.1 (2026-11-06):
   "(de) Report `size_hint`"; 1.1.7 (2026-10-08) "Reduce cloning"; 1.1.6 (2026-09-10) "Reduce
   allocations when parsing"; 0.8.17 (2024-07-30): "Speed up whitespace parsing", "Speed up empty
   array parsing", "…general array/value parsing"; 0.9.0 (2025-07-08): added `fast_hash`.
   toml_parser CHANGELOG: 1.1.3 "Reduce over-allocation with improved tokens/bytes calculation";
   1.1.4 "Revisit the pre-allocation for tokens"; 1.1.5 "Reduce overhead from no-op code"
   [CODE tomlrs/crates/toml_parser/CHANGELOG.md]. **None of these quantifies the gain** [INFERRED
   from reading all quoted entries].
3. **In-repo benchmark harness exists** but publishes no numbers: `crates/benchmarks` with
   `benches/{0-cargo,1-map,2-array,3-keys}.rs` [CODE tomlrs/crates/benchmarks @3830c59].
4. **Third-party, 2026**: "toml-spanner: fully compliant, **10x faster** TOML parsing" (Reddit
   r/rust, claims measured speedups over `toml-span` for the parsing step) [CLAIM
   https://www.reddit.com/r/rust/comments/1rbk4t2/tomlspanner_fully_compliant_10x_faster_toml —
   exists per search result; numbers not independently verified]. Its existence also shows the
   mainstream Rust TOML parsers are perceived as having room to improve [INFERRED].
5. No first-party claim compares toml vs serde_json on any toml-rs channel I inspected [INFERRED
   from full CHANGELOG + README reads above].

### 5.4 Correctness posture
- toml-test harness in-tree for decoder/encoder/pretty-encoder (§4.3); `toml_edit_fuzz` crate in the
  workspace; recursion-limit by default with explicit `unbounded` opt-out [CODE Cargo.tomls +
  workspace listing @3830c59].

---

## 6. TOML tooling and ecosystem

- **Taplo** (tamasfe/taplo, MIT, © 2020 Ferenc Tamás): "a TOML v1.0.0 toolkit" — parser/analyzer/
  formatter library (`taplo` 0.14.0 in-tree, rust-version 1.74, feature `schema` via schemars),
  CLI (`taplo-cli`), **LSP server** (`taplo-lsp`), shared logic (`taplo-common`), and a WASM build
  (`taplo-wasm`) used by the VS Code extension [CODE cfg-tamasfe-taplo/README.md + crates/
  @08f343be]. Honesty note in its README: "The correctness of the TOML parsing and decoding is not
  yet entirely guaranteed (as there is no official 1.0.0 compliance test suite yet)" — a stale
  statement (toml-test has existed since 2021 and Taplo's own schemastore URL fix landed
  2026-07-28) [CODE + INFERRED]. Taplo supports **JSON-Schema validation/generation for TOML**
  (SchemaStore integration) [CODE commit "fix: update schemastore URL" @08f343be; CLAIM
  https://taplo.tamasfe.dev].
- **cargo-tomlfmt** (tbrand): Cargo.toml formatter; **effectively dormant** — v0.1.x 2018,
  v0.2.1 2026-02-07 after a 7-year gap, 95,433 total / 2,563 recent downloads [DOC
  https://crates.io/api/v1/crates/cargo-tomlfmt]. In practice Taplo fmt superseded it [INFERRED].
- **Editor support**: universal for TOML; the toml-lang wiki catalogs editors/validators/converters
  [CLAIM https://github.com/toml-lang/toml/wiki]. VS Code + Taplo is the dominant pairing [CLAIM
  https://taplo.tamasfe.dev].
- **JSON Schemas for common TOML files** exist via SchemaStore (Cargo.toml, pyproject.toml,
  rust-toolchain, etc.), consumed by Taplo [CLAIM https://www.schemastore.org (via Taplo
  integration above)]. This is a **structural advantage for TOML**: a mature schema ecosystem maps
  onto TOML tooling without a bespoke schema language [INFERRED].
- Contrast with KDL: KDL's schema story (§3) is one stalled spec with no shipped validator; TOML's
  is borrowed-but-working JSON Schema [INFERRED from §3 + §6].

---

## 7. Published KDL-vs-TOML speed comparisons

- **No direct, quantitative KDL-vs-TOML parsing benchmark was found** in any language. Searches
  (2026-11-30, query "KDL TOML parsing speed benchmark configuration language comparison") surfaced
  only qualitative comparisons [INFERRED from the search result set]:
  - chshersh, "The Most Elegant Configuration Language" (2025-01-06): compares JSON/YAML/TOML/KDL;
    on KDL: "A configuration language with cosy syntax and none of the tooling"; **contains no
    parsing-speed numbers at all** [POST https://chshersh.com/blog/2025-01-06-the-most-elegant-
    configuration-language.html — verified by fetch].
  - HN thread on "Eno" (2018): general observations that some TOML parsers are surprisingly slow
    relative to syntax simplicity [CLAIM https://news.ycombinator.com/item?id=17765426].
  - The KDL project's own contribution to speed measurement is the 16–21 MB benchmark corpus for
    implementers (§1.6), not a published comparison [CODE kdlrepo/tests/benchmarks].
  - KDL-side published speed claims generally: none found beyond facet-kdl's "very fast" blurb
    quoted in kdl-rs's changelog (§2.3) [INFERRED from §2/§7 searches].
  - TOML-side published numbers exist and are solid (epage 2021, §5.3.1) [POST].
- Conclusion for the coordinator: the decision's speed axis will rest on our own measurement; the
  only third-party anchors are the epage 2021 toml_edit numbers and the toml-spanner 10× claim
  (relative to toml-span, not to `toml`) [INFERRED]. Suggested shared corpus for an apples-to-apples
  run: kdlrepo's `tests/benchmarks/html-standard.kdl` (21 MB) for KDL and a large Cargo.lock-era
  TOML or the toml-rs `crates/benchmarks` fixtures for TOML [INFERRED suggestion].

---

## 8. Other candidates ("fast, flexible, human-friendly, well supported in Rust")

crates.io numbers fetched 2026-11-30 [DOC crates.io/api/v1/crates/...]. "fp" = format-preserving
editing. Speed line: only published claims cited.

| Format / crate | Latest (date) | Downloads total / recent | Licence | Serde | fp editing | Schema/typing | Speed (published) | Notes |
|---|---|---|---|---|---|---|---|---|
| **RON** (`ron`) | 0.12.3 (2026-10-28) | 134,975,415 / 25,186,092 | MIT/Apache (repo) | yes (primary API) | no (comments allowed in syntax, dropped in data model) [CODE ron-rs/ron README@2588a0e] | full serde data model | none found | Rust-native syntax; repo active (HEAD 2026-11-29); `no_std` possible with `alloc` [CODE README §no_std]; used by Bevy ecosystems [CLAIM README "places RON is used"] |
| **Nickel** (`nickel-lang-core`) | repo 1.18.0, HEAD 2026-11-26, MIT, MSRV 1.89 [CODE cfg-nickel-lang-nickel/Cargo.toml] | (not fetched) | MIT | via exports (JSON/YAML/TOML) | no | **programming language** w/ contracts + merge system | none | Heavy (compiler to WASM/VM); wrong weight class for a kernel config [INFERRED] |
| **CUE** | no mature Rust impl; canonical tool is Go [CLAIM https://cuelang.org] | — | — | — | — | constraint language | — | Would mean embedding Go or a from-scratch Rust parser [INFERRED] |
| **Dhall** (`serde_dhall`) | 0.13.0 (2025-09-10) — gap 2023→2025 | 965,799 / 56,424 | BSD-like (dhall-rust) | yes | no | full static type system | none | Slow-moving; spec is huge (normalization semantics) [INFERRED from release history] |
| **HOCON** (`hocon.rs`) | 0.9.0 (2022-04) — stale | 262,846 / 71,624 | Apache-2.0 (repo) | partial | no | light substitutions | none | Unmaintained-ish; spec (Typesafe) frozen [INFERRED from dates] |
| **UCL** | bindings to C libucl; no notable pure-Rust impl found | — | — | — | — | — | — | C dependency = against Soliton's all-Rust bias [INFERRED] |
| **JSON5** (`json5`) | 1.3.8 (2026-11-21) | 95,801,780 / 20,056,131 | MIT (repo) | yes | no | none | none found | JSON + comments/unquoted keys; keywords even tag "jsonc" [DOC crates.io] |
| **JSONC** (`jsonc-parser` et al.) | several small crates | small | varies | partial | some keep spans | JSON Schema compatible | none found | VS Code's settings format; ecosystem thin in Rust [INFERRED] |
| **YAML** — `serde_yaml` | **0.9.34+deprecated (2024-03-25)** — version string itself says deprecated | 490,649,624 / 101,658,568 | MIT/Apache | yes | no | — | none | **Unmaintained by dtolnay** [DOC version string + github dtolnay/serde-yaml archived] |
| **YAML** — `yaml-rust2` | 0.13.2 (2026-11-21) | 80,626,544 / 25,883,508 | MIT/Apache (repo) | via serde_yml? no — pairs with serde_yaml-style wrappers; raw event API | no | none | none found | Maintained fork of yaml-rust; but YAML 1.2 spec itself is the liability (ambiguity/oracle attacks history) [INFERRED] |
| **YAML** — `serde_yml` (fork of serde_yaml, now "libyaml-safer" based) | (not fetched; community fork) | large | MIT/Apache | yes | no | — | none | Fork-lineage trust concerns documented in community threads [CLAIM community discussions; not itemized] |
| **libconfig** (`libconfig` crate) | bindings to C libconfig | small | — | — | — | — | — | C dependency; superseeded by TOML in spirit [INFERRED] |
| **Starlark** (`starlark` by facebook/starlark-rust) | 0.14.3 (2026-11-21) | 7,986,383 / 3,171,065 | Apache-2.0 (Meta) | no (language runtime) | no | full language, deterministic, hermetic | Meta publishes interpreter perf work [CLAIM github/starlark-rust] | A *language*, not a data format — much larger surface than needed for config files [INFERRED] |

Bottom line for §8: if not KDL or TOML, **RON** is the only other format with a mature, active,
serde-native Rust implementation; everything else is either unmaintained (serde_yaml, hocon),
heavy (Nickel, Starlark, CUE, Dhall), or thin (JSON5/JSONC) [INFERRED from the table].

---

## 9. Verdict-relevant facts for an operating system

### 9.1 Who uses KDL, at what scale
- **niri — a Wayland compositor in Rust — ships KDL as its user-facing config language**
  (config.kdl) [CLAIM https://github.com/YaLTeR/niri (listed in kdl README) + ArchWiki
  https://wiki.archlinux.org/title/Niri]. This is the closest existing analogue to Soliton's shell/
  compositor config layer [INFERRED].
- **Zellij** (terminal multiplexer, Rust, large user base) **switched its entire config+layouts+
  themes from YAML to KDL in v0.32.0 (2022-10)**, shipping automatic conversion of existing files
  [POST https://zellij.dev/news/config-command-layouts — announcement; CLAIM r/rust thread
  https://www.reddit.com/r/rust/comments/yd11tl/].
- **Pop!_OS / System76 scheduler** — a systemd-adjacent system service on a shipping Linux distro —
  uses KDL for its scheduling profiles [CLAIM kdlrepo/README.md "Used By" + repo
  https://github.com/pop-os/system76-scheduler].
- Microsoft's TypeScript-DOM-lib-generator consumes KDL input files (a Microsoft-adjacent use)
  [CLAIM kdlrepo/README.md + linked repo].
- Bikeshed (the W3C/WHATWG spec preprocessor) uses KDL data files [CLAIM kdlrepo/README.md].
- **No operating-system kernel or firmware project is known to standardize on KDL.** Nothing in
  the kdl repo's "Used By" list, the spec, or my searches names one [INFERRED from §1.7/§3/§7 +
  searches 2026-11-30].
- Scale reality check: kdl-rs's ~3.2M total downloads (§2.1) vs toml's ~1.21 **billion** (§5.1) —
  KDL is a niche format even in Rust [INFERRED arithmetic on DOC numbers].

### 9.2 TOML↔KDL switches and deliberations
- **niri discussed replacing KDL with TOML (discussion #73, opened 2023-11-02) and declined**:
  OP "The syntax is more easy." (9 👎). Maintainer YaLTeR: "I don't agree that the TOML syntax is
  that much easier. On the contrary, I think that the lack of indentation makes the config more
  difficult to understand"; kchibisov noted TOML's weakness "with key bindings, which dominate
  compositor configs"; knuffel's debug-info/binary-size problem was solved by disabling debuginfo
  for that dependency; KDL 2.0 fixed the complained-about syntax corners. Outcome: niri stays KDL
  [POST https://github.com/YaLTeR/niri/discussions/73 — fetched 2026-11-30].
- **Zellij: YAML → KDL** (v0.32.0, with auto-conversion) [POST zellij.dev/news/config-command-
  layouts].
- **mise** is listed as a KDL user in the official README, though its primary config files are
  TOML elsewhere — the exact KDL surface in mise is not clear from my sources [CLAIM
  kdlrepo/README.md; unverified].
- No project found that switched **from KDL to TOML** [INFERRED from searches §7/§9 — absence of
  evidence; I searched switch-direction discussions and found only the two above].
- Cargo/Rust ecosystem gravity: any Rust-based OS tooling (build system, package metadata) will
  meet TOML regardless of the config-language choice — Cargo.toml, rust-toolchain.toml,
  pyproject.toml [CLAIM toml-lang wiki; INFERRED relevance].

### 9.3 Directly OS-relevant risk summary [INFERRED, premises = §2.7, §4.3, §5.3]
- Parser robustness on hostile input: kdl-rs currently has an open exponential-time bug (132-byte
  input → 78 s) and open stack-overflow bugs on *valid* deep input; toml_parser's changelog shows
  the same class of bug being found and *fixed* (many `=`, many `+`, deep nesting, invalid files).
  Both ecosystems had to learn recursion limits; TOML's tooling is further along that path.
- no_std: toml + toml_parser compile without std today; kdl-rs does not.
- Format-preserving editing (update settings files without destroying user comments): both stacks
  have it as the flagship feature (toml_edit; kdl-rs as "toml_edit but for KDL").
- Schema/validation: TOML can reuse JSON Schema via Taplo/SchemaStore today; KDL's own schema
  language is an unfinished spec with no shipped validator.
- Bus factor: both flagship crates are effectively single-maintainer (zkat; epage), but the TOML
  spec itself has broader stewardship (toml-lang org, multiple maintainers) and a frozen 1.0
  baseline; KDL's spec had grammar errata 15 months after "no further changes are expected".

---

## 10. Sources

Primary code/spec snapshots (paths + commits in §0):
- KDL spec: /var/tmp/os-research/repos/cfg-kdl-org-kdl (draft-marchan-kdl2.md, README.md,
  CHANGELOG.md, SCHEMA-SPEC.md, QUERY-SPEC.md, tests/) @89c1087 — rendered spec also at
  https://kdl.dev/spec
- kdl-rs: /var/tmp/os-research/repos/cfg-kdl-org-kdl-rs @443af89 — https://github.com/kdl-org/kdl-rs
- TOML spec: /var/tmp/os-research/repos/cfg-toml-lang-toml (toml.md, toml.abnf, CHANGELOG.md)
  @beacf57 — rendered at https://toml.io
- toml-test: /var/tmp/os-research/repos/cfg-toml-lang-toml-test @96fd088
- toml-rs: /var/tmp/os-research/repos/cfg-toml-rs-toml @3830c59 — https://github.com/toml-rs/toml
- Taplo: /var/tmp/os-research/repos/cfg-tamasfe-taplo @08f343be — https://github.com/tamasfe/taplo
- kdlfmt: /var/tmp/os-research/repos/cfg-hougesen-kdlfmt @0e51937
- tree-sitter-kdl: /var/tmp/os-research/repos/cfg-tree-sitter-grammars-tree-sitter-kdl @e8ff98a
- ron: /var/tmp/os-research/repos/cfg-ron-rs-ron @2588a0e
- nickel: /var/tmp/os-research/repos/cfg-nickel-lang-nickel @2195626
- vscode-kdl: /var/tmp/os-research/repos/cfg-kdl-org-vscode-kdl @5276060

Web (fetched 2026-11-30 unless noted):
- crates.io API: /api/v1/crates/{kdl,toml,toml_edit,ron,serde_yaml,yaml-rust2,json5,serde_dhall,
  starlark,hocon,cargo-tomlfmt}
- https://api.github.com/search/issues?q=repo:kdl-org/kdl-rs+type:issue+state:open (call 1)
- https://api.github.com/repos/kdl-org/kdl/issues?state=open (call 2)
- https://github.com/kdl-org/kdl-rs/issues/177 (exponential parsing)
- https://github.com/kdl-org/kdl-rs/issues/203 (stack overflow)
- https://github.com/kdl-org/kdl-rs/issues/146 (compliance gaps)
- https://epage.github.io/blog/2021/09/optimizing-toml-edit/ (POST, numbers)
- https://chshersh.com/blog/2025-01-06-the-most-elegant-configuration-language.html (POST, qualitative)
- https://github.com/YaLTeR/niri/discussions/73 (POST, KDL vs TOML decision)
- https://zellij.dev/news/config-command-layouts (POST, YAML→KDL switch)
- https://www.reddit.com/r/rust/comments/1rbk4t2/tomlspanner_fully_compliant_10x_faster_toml (CLAIM)
- https://wiki.archlinux.org/title/Niri (CLAIM, niri uses KDL)
- https://kdl.dev (DOC landing page)

## 11. Could not verify / open questions
1. kdl-rs crash/bugfix state *after* 2026-10-15 (snapshot date) — issues #177/#203 may have moved.
2. Exact KDL surface inside `mise` (README claim) — not verified against mise's repo.
3. Whether every implementation listed in the kdl README actually passes the compliance suite —
   the project itself does not check (§1.6); only kdl-rs's partial failures are documented (#146).
4. toml-spanner's 10× claim (Reddit) — methodology not independently read; treat as marketing until
   reproduced.
5. serde_yml / serde_yaml fork lineage details — I recorded deprecation of serde_yaml from its
   version string but did not audit the forks.
6. Taplo's compliance against toml-test 1.1 cases — not measured (out of scope; no builds allowed).
7. The coordinator's own measurement will supersede everything in §7 for the speed axis.
