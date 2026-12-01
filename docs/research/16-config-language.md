# 16 — Configuration language: KDL everywhere, or TOML?

| | |
|---|---|
| Status | v1 (2026-12-01); decision in [`18-decisions.md`](../plan/18-decisions.md) ADR-022 |
| Question | the owner likes KDL and asked whether it can be used everywhere for configuration instead of TOML, JSON, XML and friends — or whether TOML is the better choice. Stated priorities: "I need fast and efficient solution. Parsing speed and standard flexibility are principally important." |
| Method | a standards-and-tooling survey (full notes: [`16-notes-config-language.md`](16-notes-config-language.md)) plus a **measurement made for this study** on the Soliton development host; no published KDL-versus-TOML benchmark exists |
| Instrument | [`16-bench/`](16-bench/) — Cargo project; `cargo run --release -- bench-config 3` reproduces the table below |

---

## 1. The measurement

Host: Intel i7-5500U @ 2.4 GHz (the Soliton development VM), rustc 1.100.0 stable.
Crates, resolved by the instrument: `kdl` 6.7.1, `toml` 1.2.3+spec-1.1.0 (with
`toml_edit` 0.25.21), `serde_json` 1.0.154. Release profile, LTO. The same data — a
package manifest in the shape of the component registry — is generated in the three
formats at three sizes; each operation is timed for ~0.4 s per round, the median taken,
and the best median of three rounds reported. Correctness gates run before timing: all
three typed views must agree on eight sampled facts.

| Document — operation | Bytes | Median µs | MB/s |
|---|---:|---:|---:|
| **1 component** — tree: kdl / toml / toml_edit / json | 317 / 388 / 388 / 596 | 221.7 / 10.9 / 11.9 / 3.1 | 1.4 / 35.7 / 32.5 / 191.6 |
| **1 component** — typed: kdl / toml / json | 317 / 388 / 596 | 243.3 / 8.8 / 1.8 | 1.3 / 43.9 / 340.4 |
| **16 components** — tree: kdl / toml / toml_edit / json | 4,524 / 5,474 / 5,474 / 8,397 | 3,140.8 / 188.8 / 214.1 / 56.8 | 1.4 / 29.0 / 25.6 / 147.9 |
| **16 components** — typed: kdl / toml / json | 4,524 / 5,474 / 8,397 | 3,390.3 / 144.2 / 32.0 | 1.3 / 38.0 / 262.7 |
| **2048 components** — tree: kdl / toml / toml_edit / json | 574,668 / 694,688 / 694,688 / 1,065,403 | 398,287.9 / 27,595.5 / 29,883.3 / 7,968.9 | 1.4 / 25.2 / 23.2 / 133.7 |
| **2048 components** — typed: kdl / toml / json | 574,668 / 694,688 / 1,065,403 | 411,316.1 / 21,429.9 / 3,827.6 | 1.4 / 32.4 / 278.4 |
| **serialise** — toml / json (2048 components) | 694,688 / 1,065,403 | 2,874.0 / 2,123.4 | 241.7 / 501.7 |

**Cross-check.** `kdl-rs`'s own example file (`examples/Cargo.kdl`, 233 B) parses at
154 µs — 1.51 MB/s; the same file repeated 512 times (120 KB) at 1.52 MB/s. The numbers
above are the crate's normal speed, not an artefact of the generated text.

**Result.** On this host, with the current Rust implementations:

* `kdl` parses at **≈ 1.5 MB/s** — **14–20× slower than `toml`** (25–36 MB/s) and
  **90–180× slower than `serde_json`** (134–440 MB/s), tree and typed alike.
* TOML serialises at ~250 MB/s; **`kdl`'s serde serializer cannot express this manifest
  at all** (a field holding a `Vec` of structs is refused: "structs cannot be represented
  as a single KDL value"), so no serialiser row exists for it.

Absolute numbers are those of a 2015 CPU in a virtual machine; the ratios are the point,
and the reversal condition (§4) covers the case where `kdl-rs` improves.

---

## 2. The serde mapping, established empirically (kdl-rs 6.7.1)

The `kdl` crate's serde support (in-crate since 6.6.0, marked experimental) has sharp
edges that Soliton would build on. Five probes in [`16-bench/src/bin/`](16-bench/)
establish:

| Rule | Evidence |
|------|----------|
| Bare `true` / `false` are **rejected** by the parser ("Expected identifier string") — KDL 2.0 has no boolean keywords; a document's booleans must be quoted strings or flag child nodes | `probe-spellings` |
| A document deserializes as a map keyed by top-level node names | `probe-witness` |
| A node's properties and children merge into one map under **plain** names; the `#@prop` spelling applies only when a node mixes positional arguments with properties — the documented `#[kdl(property)]`-style conventions do not exist as attributes in 6.7 | `probe-witness`, `probe-spellings` |
| A **single** node with a repeated name yields its plain value; a sequence appears only from the second occurrence — a `Vec` field needs a custom `one_or_many` deserializer | the instrument's `one_or_many` module |
| A field holding a `Vec` of structs cannot be **serialised** | the instrument, `kdl::se` |

None of these is fatal alone; together they mean typed KDL configuration requires
per-structure customisation and workarounds where typed TOML is `#[derive(Deserialize)]`
and nothing else.

---

## 3. The standards and the crates (from the survey)

| | KDL 2.0.0 | TOML 1.0.0 / 1.1.0 |
|---|---|---|
| Spec status | final 2024-12-21 ("no further changes expected"), then **grammar errata** (a real one fixed 2026-03-25); formal grammar in a custom ABNF dialect with open issues; compliance suite 338 cases, self-declared "NOT AUTHORITATIVE" | 1.0.0 frozen 2021; **1.1.0 released 2025-12-18** (multi-line inline tables, trailing commas, `\xHH`, optional seconds); canonical ABNF; **toml-test: 720 cases**, exact typed semantics |
| Rust crate | `kdl` 6.7.1: 3.23 M downloads, bus factor ≈ 1, MSRV 1.95, serde in-crate and **experimental**, format-preserving, **not `no_std`** | `toml` 1.2.3: **1.21 B downloads**; `toml_edit` 0.25.21 format-preserving; maintained by the Cargo-adjacent team; **`toml` and `toml_parser` are `no_std`**; toml-test harness in-tree |
| Known parser defects | **open DoS-class bugs**: #177 (exponential parse time on malformed input), #203 (stack overflow on deep nesting) | the stack-overflow class already fixed |
| Tooling | LSP ships in-crate; three formatters; editors via tree-sitter; schema language **stalled, no shipped validator** | Taplo (LSP, formatter, JSON-Schema validation) mature; SchemaStore coverage |
| Users | niri (declined a TOML switch: TOML's flatness hurts keybinding tables), Zellij (YAML→KDL), Pop!_OS scheduler | Cargo and nearly the whole Rust ecosystem |
| Published speed claims | none for kdl-rs | epage 2021 (criterion + callgrind): toml_edit parse 271→149 µs; the serde layer 634→179 µs |

**No published KDL-versus-TOML benchmark existed** before this study — §1 fills that gap.

---

## 4. The decision

**ADR-022** (full record in [`../plan/18-decisions.md`](../plan/18-decisions.md)): the
owner's two principal criteria are answered by *different* formats, so Soliton splits by
who reads the file:

* **TOML wherever the machine reads**: kernel profiles, component manifests, package
  metadata, tool configuration — everything parsed at boot or at component spawn,
  everything a tool writes, everything a package ships. The criteria that decide it:
  14–20× faster parsing (`16` §1), a frozen spec with a 720-case conformance suite,
  a `no_std` parser (the kernel's own profile parser can share it), no open DoS-class
  defects, and Taplo for schema validation.
* **KDL where a human edits structure**: user-facing shell and UI configuration —
  window rules, keybindings, panel layouts, per-application settings. The criteria that
  decide it: arbitrary nesting fits exactly the structures where TOML is weakest (the
  niri precedent), documents are small so 1.5 MB/s is irrelevant, format-preserving
  editing, and the owner's preference — recorded here as a first-class requirement.
  KDL config is parsed by UI components in their own sandboxed processes, so the
  kdl-rs parser defects are containment problems for the supervisor, not kernel
  problems.
* JSON only as a generated interchange format (wire dumps, tool output), never
  hand-written. No YAML, RON, CUE, Dhall or HOCON (surveyed in `16-notes`; RON is the
  runner-up if KDL is ever reversed).

**What would reverse this** (the binding part of ADR-022): `kdl-rs` fixes #177 and #203,
ships `no_std`, and reaches within 2× of `toml` on this benchmark — then KDL may become
the default everywhere; the benchmark in `16-bench/` is the standing instrument.

---

## 5. Not verified

* The survey could not confirm mise's actual KDL usage, post-2026-10-15 kdl-rs issue
  states, or the methodology of the "toml-spanner" claim.
* The measurement is one machine, one shape of document. Manifests with deeply nested
  tables favour TOML more; documents dominated by long string lists would narrow the
  gap; the instrument is kept so any of these can be measured before it is argued.
* `kdl-rs`'s own repository carried no benchmarks at the studied commit — the crate's
  speed has apparently never been its authors' priority; that is itself a signal.

## 6. Sources

* Instrument and probes: [`16-bench/`](16-bench/) (runs on any host with stable Rust).
* Survey with full citations: [`16-notes-config-language.md`](16-notes-config-language.md)
  — kdl.dev, the KDL 2.0 spec and RFC, toml.io, toml-test, the `kdl`/`toml`/`toml_edit`
  repositories and crates.io records, epage's optimisation post, the niri and Zellij
  decision records, kdl-rs issues #177, #203, #534, #545, #573, #146.
* Cross-check run recorded in §1; probes recorded in §2.
