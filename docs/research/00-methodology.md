# 00 — Methodology

| | |
|---|---|
| Status | final structure (2026-11-30); §7 is completed as each remaining study lands |
| Applies to | every study in `docs/research/` and every decision in `docs/plan/` |
| Evidence snapshot | 2026-11-30 (see §7) |

This document states what was asked, how the evidence was gathered and graded, how the
projects are compared, and which weaknesses a reader must keep in mind when using the results.

---

## 1. Research questions

| ID | Question | Answered in |
|----|----------|-------------|
| RQ1 | What are the architecture, mechanisms and measured properties of the operating systems under study — the four experimental Rust OSes named by the owner (Asterinas, Fomos, edos, Theseus), DragonOS, and the owner's own research OS F — and what are the strengths and weaknesses of each? | `01`–`06`, `15` |
| RQ2 | Which concrete components, designs and lessons of those projects can a new operating system reuse, at what integration cost and under which licence? | §5 of `01`–`06`, `20` |
| RQ3 | What is the state (November 2026) of the wider reusable ecosystem — other Rust OSes, Rust crates and toolchain, the Rust GUI stack, driver and GPU strategies, mature reference kernels — and where are the gaps? | `07`–`11` |
| RQ4 | Which techniques are known to give the best I/O speed, memory speed and memory footprint, what measured evidence exists for them, which realizations exist in Rust, and where is a known solution without a good realization? | `12`–`14` |
| RQ5 | Given a greenfield project run by one engineer with AI coding agents, targeting x86_64 UEFI bare metal and VMs, which architecture and roadmap give the best chance of a full-featured, modular, as-efficient-as-possible OS with a fast, modern UI stack? | `16`–`21` |

"Best" is defined operationally in §5: every architectural choice is scored against the same
weighted criteria, and every score must cite evidence from this dossier.

---

## 2. Scope fixed by the project owner (2026-11-30)

Four scoping rounds, recorded verbatim in substance.

| Dimension | Decision |
|-----------|----------|
| Nature of the project | Greenfield operating system. "Take only the best from current technologies and architecture achievements. Reuse something if possible, if not — develop." |
| Binary compatibility | No requirement to run unmodified Linux binaries; the compatibility strategy is an output of the research (ADR-005 in `18`). |
| Name | **Soliton**, chosen by the owner from a collision-checked shortlist. |
| Targets | x86_64 bare metal through UEFI, and x86_64 virtual machines (QEMU/KVM/cloud). |
| Resources | One engineer orchestrating AI coding agents. |
| Licence | `MIT OR Apache-2.0`. GPL-derived code only in a separately distributed, process-isolated component. |
| Required property | A full-featured OS whose UI library has a fast, modern backend. |
| Language | Rust for the kernel, system services and native userland, unless the research shows a reason to deviate. |
| Applications that define "full-featured" | Core desktop apps, media playback, developer tools running on the OS itself. A web browser is explicitly deferred. |
| Wireless | Ethernet first; Wi-Fi/Bluetooth later. |
| Application ABI | Native Rust applications in capability sandboxes; WebAssembly components for extensions. |
| Display, day one | ≥ 120 Hz frame pacing, per-monitor fractional scaling, multi-monitor, HDR and wide gamut. Touch deferred. |
| Kernel modularity | "Highly modular and extendable, with a simple possibility to switch on/off and add different parts or features." First priority: drivers/devices, then UI/shell modules. Whether code may be loaded into the running kernel: decided from the research (ADR-002). |
| Additional inputs | DragonOS (`DragonOS-Community/DragonOS`) and the owner's own research OS F (`iritur/f`), whose best architectural decisions are to be taken into account. |
| Companion repositories | Sixteen repositories named by the owner (six from DragonOS, three from Asterinas, seven from Theseus): "Are they useful for Soliton?" — answered in `15b`. |
| Configuration language | "I very like KDL … use it everywhere for config files … or toml is a better choice. I need fast and efficient solution. Parsing speed and standard flexibility is principally important." — answered in `16` and ADR-022. |
| Package management | "Analyze package management system like `pkgar` from Redox or `moss and boulder` from Aeryn OS. Take the best solutions and make the best-in-class." (2026-12-01) — answered in `17` and ADR-023. |
| Development environment & testing tiers | Complete modern Rust OS dev toolchain and strict testing levels by change risk and milestone so full verification does not slow daily iteration (2026-12-01) — answered in `18`, ADR-024 and `plan/22-dev-workflow.md`. |
| Development scripting | "Use python for every development process scripting. I do not like shell scripts. Concider lua usage if it's faster and more applicable … May be you know some other scripting language that is faster." (2026-12-01) — answered with host benchmarks in `19` (`19-bench/`) and ADR-025. |
| Diagnostics & error handling | Analyze error/warning/info subsystems across projects; design or adopt the best fast, flexible, short-at-call-site yet descriptive subsystem for Soliton (2026-12-01) — answered in `20` and ADR-026. |
| Efficiency | "We need not simply something different than Linux — we need best solutions to get speed in I/O, memory, less memory usage footprint … Soliton must be as efficient as possible. Find the best solution, or develop it ourselves where a solution exists but no realization was found." |
| Repository | A new git repository `~/soliton`; one commit on `main` for the dossier; a project structure that is "highly logically transparent, short, maintainable and professional, with file stubs where they emphasise structure" — "I like short folder and root files list and I hate mess." |

---

## 3. Method

### 3.1 Decomposition into workstreams

Fourteen parallel workstreams, each with a single owner (an automated researcher) and a notes
file. The plan in `docs/plan/` is written against those notes, not against memory.

| File | Workstream | Primary sources |
|------|------------|-----------------|
| `01-asterinas.md` | Deep study: Asterinas | source tree, docs, papers, daily benchmark site |
| `02-fomos.md` | Deep study: Fomos | source tree, README, issue tracker |
| `03-edos.md` | Deep study: edos | source tree, docs, author's related repositories |
| `04-theseus.md` | Deep study: Theseus | source tree, the Theseus book, peer-reviewed papers |
| `05-dragonos.md` | Deep study: DragonOS (owner's request) | source tree, docs site, community repositories |
| `06-f-decisions.md` | Decision inventory of F (owner's request) | source tree, design documents, RFCs, claims, post-mortems |
| `07-landscape-os.md` | Other Rust operating systems (Redox in depth) | source trees, docs, papers |
| `08-building-blocks.md` | Rust crates and toolchain status | crates.io, docs.rs, the Rust source tree |
| `09-gui-stack.md` | The Rust GUI and graphics stack | repository sources, docs |
| `10-driver-gpu-strategy.md` | Hardware support and GPU acceleration strategies | Linux, Mesa, SerenityOS, Fuchsia sources; papers |
| `11-reference-kernels.md` | Mature reference kernels and the native ABI | Zircon, seL4, NOVA sources; documentation; papers |
| `12-efficiency-io.md` | I/O and IPC efficiency (owner's directive) | literature, documentation, source |
| `13-efficiency-memory.md` | Memory speed and footprint efficiency | literature, documentation, source |
| `14-efficiency-rendering.md` | Rendering and UI execution efficiency | repository benchmarks, literature |
| `15-comparison.md` | Synthesis of `01`–`07` | this dossier |
| `15b-companion-repositories.md` | Sixteen companion repositories named by the owner: fork or original, divergence from upstream, verdict (owner's request, later the same day) | clones of each repository and of each upstream; full notes in `15b-notes-*.md` |
| `16-config-language.md` | KDL everywhere versus TOML (owner's request, 2026-11-30): standards, crates, tooling, and a parse-speed benchmark made for the study | kdl.dev, the KDL and TOML specifications, toml-test, the `kdl`/`toml`/`toml_edit` trees, and a measurement on the development host (`16-bench/`); survey notes in `16-notes-config-language.md` |
| `17-package-management.md` | Package management & builds (owner's request, 2026-12-01): Redox `pkgar`/`pkgutils`/`cookbook` vs AerynOS `stone`/`moss`/`boulder`, `apk` v3, `composefs`, Nix, `resolvo`, `pubgrub`, F generations, RedoxFS | shallow clones of each repository (2026-12-01); full notes in `17-notes-package-management.md` |
| `18-dev-environment-and-testing.md` | Complete 2026 Rust OS dev environment, instruments and T0–T5 tiered verification workflow (owner's request, 2026-12-01) | `rust-lang/rust` (`75a3786a`), nine OS repos, live crates.io metadata (2026-12-01), 2025–2026 papers; full notes in `18-notes-dev-environment-and-testing.md` |
| `19-dev-scripting.md` | Development process scripting: Python 3 vs Lua 5.5 / LuaJIT / Lune / Bun / Nushell / Rust (owner's request, 2026-12-01) | host measurements (`19-bench/` + survey probe), GDB/Lua `_G` audits, 2026 ecosystem docs; full notes in `19-notes-dev-scripting.md` |
| `20-diagnostics-and-errors.md` | Error, warning, info and diagnostic/logging subsystems (owner's request, 2026-12-01) | source audit of eleven OS trees, official FXT & `defmt` specs, 2026 crates.io error/logging metadata; full notes in `20-notes-diagnostics-and-errors.md` |

### 3.2 Uniform rubric

The six deep studies follow one structure so that they are comparable section by section:
summary card → reproducible metrics → architecture (privilege structure, boot, execution,
memory, IPC/ABI, driver model, storage, networking, userland, graphics/UI, reliability,
tooling) → performance evidence → published evaluations → reusability inventory → critical
assessment → open questions → sources. The study of F adds a decision inventory with a
maturity grade (designed / implemented / tested / measured) and a transfer recommendation per
decision, because its design documents are deliberately ahead of its code. The three
efficiency surveys share one structure: technique catalogue (problem, mechanism, measured
evidence, realizations, contested aspects) → baseline numbers → applicability to Soliton →
realization gaps.

### 3.3 Evidence classes

| Tag | Meaning | Default confidence |
|-----|---------|--------------------|
| `[CODE path:symbol]` | read in the project's source at the recorded commit | high |
| `[DOC url]` | the project's own documentation, README or book | medium-high — describes intent; may lag the code |
| `[PAPER url]` | peer-reviewed paper or preprint | high for what was measured; scope-limited |
| `[CLAIM url]` | an author's or community statement without independent evidence | low-medium |
| `[INFERRED]` | the researcher's reasoning from the above | medium — must name its premises |

A `CLAIM` is never promoted to a measured fact anywhere in the dossier. Where the plan
depends on a low-confidence claim, the dependence is stated in the decision record.

### 3.4 Reproducibility

* Each study records the commit it examined (full hash, commit date, branch, clone time) — §7.
* Every number measured during a study is published with the exact command that produced it.
* Numbers taken from the literature keep their hardware and methodology; numbers from
  different machines or methodologies are never placed on one axis without a note.

### 3.5 What was deliberately not done

The studies are **static**: source reading, documentation and literature. No project was
built, booted or benchmarked. Consequences:

* No performance figure in the research part was reproduced here. Figures are quoted with
  their origin; the roadmap's M0 schedules the measurements before any performance-sensitive
  decision is frozen.
* Absence of a feature in documentation is treated as "not found", not as "absent", unless the
  source tree confirms the absence.

### 3.6 Verification pass

The claims on which a plan decision rests were re-checked against the sources by a second,
independent party that did not read the study: *confirmed*, *refuted*, *corrected* or
*unverifiable*, with the evidence. The reports are in `verify/`, one per study. A corrected or
refuted claim is recorded in an addendum at the end of the study, and the verification report
wins.

### 3.7 Synthesis procedure

1. Build the comparison (`15`) from the uniform sections of `01`–`07`.
2. List every architectural decision (`18`), with its credible options.
3. Score each option 1–5 on the weighted criteria of §5, citing evidence for each score.
4. Choose; record rejected options and the condition that would reverse the choice.
5. Derive the architecture (`17`), the UI design (`19`), the reuse map (`20`) and the work
   packages, milestones and gates (`21`) from the chosen options.

---

## 4. Comparison dimensions

| # | Dimension | Question asked |
|---|-----------|----------------|
| D1 | Kernel model and trusted base | What is the trusted base? Which mechanism isolates components? |
| D2 | Execution | threads, tasks, processes; scheduler structure; preemption; SMP; async |
| D3 | Memory | frame allocation, paging, heap, copy-on-write, TLB strategy |
| D4 | IPC and ABI | interface style, compatibility, capability model, synchronization |
| D5 | Drivers and hardware coverage | driver model, isolation, devices supported, how drivers are added |
| D6 | Storage | VFS design, file systems, on-disk compatibility, durability |
| D7 | Networking | stack provenance, socket API, performance evidence |
| D8 | Userland and app model | libc/std, linking, tools, sandboxing, packaging |
| D9 | Graphics and UI | display path, windowing model, toolkit, renderer, text |
| D10 | Reliability and evolution | fault handling, recovery, live update, crash containment |
| D11 | Tooling and verification | build system, tests, CI, debugging, documentation |
| D12 | Performance evidence | published numbers and their quality |
| D13 | Maturity and maintenance | subsystem maturity, activity, bus factor, licence |
| D14 | Modularity | how parts are switched on/off, added, replaced; stability of interfaces |

---

## 5. Decision criteria and weights

Used unchanged for every option in `18-decisions.md`.

| Criterion | Weight | Definition |
|-----------|--------|------------|
| C1 Correctness and safety | 0.20 | probability that the option yields a system that is secure and correct by construction; fit with memory-safe Rust; verifiability of the core |
| C2 Delivery velocity (one engineer + AI agents) | 0.15 | time to a working vertical slice; how much of the work is ordinary, host-testable Rust with short feedback loops |
| C3 Reuse leverage and licence fit | 0.10 | how much proven code or design can be taken as-is under `MIT OR Apache-2.0` compatibility |
| C4 Performance | **0.25** | end-to-end I/O latency and throughput, memory speed, footprint — each measurable |
| C5 Future-proofness | 0.15 | survives hardware change, security expectations and ten years of evolution without re-litigation |
| C6 Delivery risk | 0.10 | exposure to unsolved problems (device support, GPU drivers), external churn, single-project dependencies |
| C7 Operability | 0.05 | debuggability, testability, observability |

C4 was raised from 0.15 to 0.25, and C2 and C3 lowered accordingly, when the owner made
efficiency a primary objective (fourth scoping round). Scores are 1 (poor) to 5 (excellent).
An option may not win on the weighted sum if it scores 1 on C1 or C6 — those are constraints,
not trade-offs.

---

## 6. Threats to validity

| # | Threat | Effect | Mitigation |
|---|--------|--------|------------|
| T1 | No independent reproduction of performance figures | published numbers may overstate | every figure keeps its origin; M0 measures before freezing decisions |
| T2 | Researcher error over large code bases | wrong facts enter the comparison | evidence tags; the verification pass (§3.6); untagged claims are tentative |
| T3 | Rate-limited or changing web sources | gaps in recent history | primary sources (clones) preferred; gaps listed under "not verified" |
| T4 | Snapshot bias | a project described at one instant | commit hashes recorded; conclusions about *velocity* are time-bound |
| T5 | Activity metrics are noisy proxies for health | misjudged maintenance risk | metrics are reported, never used alone |
| T6 | Selection bias: projects chosen by the owner, landscape by the researchers | unknown unknowns | `07`–`11` look beyond the named projects |
| T7 | Effort estimates are extrapolations | roadmap durations off by 1.5× either way | ranges and stated assumptions; re-baselined at M1 |
| T8 | The productivity of AI coding agents at this scale is unmeasured | calendar may be optimistic or pessimistic | milestones with exit criteria rather than dates |
| T9 | One studied project (F) is the owner's own, and its documents run ahead of its code | design intent mistaken for demonstrated fact | every F decision is graded designed / implemented / tested / measured |
| T10 | The efficiency surveys draw numbers from many machines and methodologies | cross-study comparisons mislead | each technique's evidence keeps its conditions; comparisons only within a row |

---

## 7. Snapshots

Times are UTC.

| Subject | Repository | Commit | Commit date | Branch | Cloned |
|---------|-----------|--------|-------------|--------|--------|
| Asterinas | `asterinas/asterinas` | `8c3943b217c97c05123b1af301f660cfa380e557` | 2026-11-30 | `main` | 2026-11-30 14:01 |
| Fomos | `Ruddle/Fomos` | `336be2d5bb2733f27e593dec70034a4f59650efd` | 2023-09-03 | `main` | 2026-11-30 14:01 |
| edos | `edg-l/edos` | `3580f7d406488b3c9f3e6ca41f79c407aec0fba3` | 2026-09-25 | `trunk` | 2026-11-30 14:01 |
| Theseus | `theseus-os/Theseus` | `1fbfe567075a65ed749b6680db1aeb538819c70c` | 2024-09-22 | `theseus_main` | 2026-11-30 14:01 |
| DragonOS | `DragonOS-Community/DragonOS` | `cf2dd5dbf9bc3a0c6dc25a08f7b69aa6657750e4` | 2026-11-30 | `master` | 2026-11-30 14:55 |
| F | `iritur/f` | `773b4f4ef1aa4e349178d0c1bcac3c7409bd40b4` | 2026-10-04 | `main` | 2026-11-30 |

Reference trees read by the surveys (all cloned 2026-11-30): Linux `7.4-rc5`, Mesa
`2a1934e29b57`, SerenityOS `aff4fd4ed849`, Fuchsia `c44e055224d7`, seL4 `13eeb772e81a`, NOVA
`ec4a8794da5e`, rust-lang/rust `75a3786afbc9`; the Redox kernel, `relibc` and `redoxfs`; Hermit;
Hubris; Starry; winit, wgpu, Xilem, Iced, Slint, smithay, AccessKit, Zed. Full hashes are in
each study's sources section.

---

## 8. How to read the dossier

* `docs/README.md` holds the conclusions on one page.
* `15-comparison.md` answers "which project is strong at what".
* `16-principles-and-requirements.md` fixes what "full-featured", "modular" and "efficient"
  mean, in measurable terms.
* `17-architecture.md` describes the system that satisfies them.
* `18-decisions.md` is the record of the choices that are expensive to reverse.
* `19-ui-library.md` and `20-reuse-map.md` answer the two practical questions: how the UI
  backend is built, and what is taken from where.
* `21-roadmap.md` is the execution plan.
