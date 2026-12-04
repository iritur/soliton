# Soliton documentation

**Start here.** This directory holds two things: the *research* that a new operating system
was designed from, and the *plan* that came out of it. Code in this repository is, today,
stubs that state what each crate will own.

## The conclusions, on one page

1. **Own the core, reuse the substrate.** No project studied has a desktop worth taking
   whole. What is worth taking is large and specific: the Rust `std` route and `relibc` from
   Redox, drivers from edos, the ring, the determinism substrate and the whole process
   apparatus from the owner's own research OS F, and the GUI foundations the Rust ecosystem
   converged on.
2. **A small capability kernel whose components' isolation is a declared profile.** The
   kernel does scheduling, address spaces, capabilities, IPC, interrupts and DMA, nothing
   else. The same component can run fused into a trusted domain or alone in its own address
   space; which one is a measured choice, not a doctrine. No code is loaded into the kernel
   after boot — modularity comes from build-time kernel profiles, a runtime component
   manager, and versioned interfaces. (`18` ADR-001, ADR-002, ADR-003)
3. **Rings for the hot path, messages for control, capabilities for authority.** A frame, a
   packet and a block request in flight cross no boundary and copy no data. (`17` §3.4)
4. **Scenes, not pixels.** First-party applications submit retained scenes; the compositor
   rasterises once per frame for the whole desktop. Applications never need the GPU, there is
   one glyph cache, and GPU acceleration is one renderer away. (`19` §2)
5. **Efficiency is measured against Linux on the same machine, and it gates merges.** Being
   different from Linux earns nothing; being faster must be demonstrated, with distributions.
   (`16` P14, `18` ADR-019)
6. **The apparatus is not optional.** Lints as policy with fixtures, mutation builds,
   negative boots, a claims registry, decision records that state what would reverse them —
   in light form from the first commit, because both poles observed among the projects
   failed in their own way: edos was fast and untested where it hurt, F was rigorous and
   never measured. (`18` ADR-020)

## Reading order

| If you want … | Read |
|---------------|------|
| the answers in one page | this file, then [`research/15-comparison.md`](research/15-comparison.md) |
| how the research was done and what it cannot tell you | [`research/00-methodology.md`](research/00-methodology.md) |
| one studied project in depth | `research/01`–`06` |
| what the wider ecosystem offers | `research/07`–`11` |
| what is known about I/O, memory and rendering efficiency | `research/12`–`14` |
| what Soliton must be | [`plan/16-principles-and-requirements.md`](plan/16-principles-and-requirements.md) |
| how Soliton is built | [`plan/17-architecture.md`](plan/17-architecture.md) |
| why, and what would change it | [`plan/18-decisions.md`](plan/18-decisions.md) |
| the UI library and its backend | [`plan/19-ui-library.md`](plan/19-ui-library.md) |
| what is taken from where | [`plan/20-reuse-map.md`](plan/20-reuse-map.md) |
| whether one specific repository is worth taking | [`research/15b-companion-repositories.md`](research/15b-companion-repositories.md) — sixteen companion repositories, each with a verdict |
| which format configuration files use, and why | [`research/16-config-language.md`](research/16-config-language.md) and ADR-022: TOML where the machine reads, KDL where a person edits structure |
| how packages, generations and builds work | [`research/17-package-management.md`](research/17-package-management.md) and ADR-023: `.solpkg`/`.solidx`/`.solgen`, `resolvo`, zero-blit `Pager` generations, `soliton-forge` |
| the dev environment, tools and T0–T5 testing tiers | [`plan/22-dev-workflow.md`](plan/22-dev-workflow.md), [`research/18-dev-environment-and-testing.md`](research/18-dev-environment-and-testing.md) and ADR-024 |
| which scripting language drives dev processes | [`research/19-dev-scripting.md`](research/19-dev-scripting.md) and ADR-025: Python 3 for all dev scripts, thin Rust `xtask`, zero `.sh` |
| how errors, warnings, info and logs work | [`research/20-diagnostics-and-errors.md`](research/20-diagnostics-and-errors.md) and ADR-026: 8-byte `SolError` + `sol-diag` deferred binary per-CPU rings + FXT journal |
| what the capability negative suite proves | ADR-028: ten named escapes + one control (F's `cap` taxonomy), host first and guest boots second, each escape pinned by a source mutation |
| what to do next | [`plan/21-roadmap.md`](plan/21-roadmap.md), §8 |

## Index

### Research — evidence, with its class on every claim

| File | Subject |
|------|---------|
| `00-methodology.md` | questions, owner decisions, method, evidence classes, comparison dimensions, decision criteria, threats to validity, snapshots |
| `01-asterinas.md` | a Linux-ABI kernel in Rust with an explicit trusted base — and what its own benchmark data says |
| `02-fomos.md` | a 13-day experiment whose one good idea is a capability `Context` |
| `03-edos.md` | one engineer, 162k lines in 13 months through an AI-agent harness — the best calibration point |
| `04-theseus.md` | the reference for intralingual design; why in-place crate swapping is not the modality to copy |
| `05-dragonos.md` | DragonOS — added at the owner's request |
| `06-f-decisions.md` | the owner's research OS F: 92 decisions graded for maturity, with adopt / adapt / reject for Soliton |
| `07-landscape-os.md` | Redox in depth (relibc, RedoxFS, drivers), Hubris, Hermit, Starry, ArceOS/RuxOS |
| `08-building-blocks.md` | Rust crates, toolchain status, `std` porting costs, verification tools, gaps |
| `09-gui-stack.md` | every Rust GUI framework and what each needs from an operating system |
| `10-driver-gpu-strategy.md` | how a new OS gets hardware support; the true price of GPU drivers |
| `11-reference-kernels.md` | Zircon, seL4, NOVA/Genode, QNX, io_uring, IOCP, MINIX 3 — and a sketch of a native ABI |
| `12-efficiency-io.md` | I/O and IPC efficiency: techniques, measured evidence, realization gaps |
| `13-efficiency-memory.md` | memory speed and footprint: techniques, measured evidence, realization gaps |
| `14-efficiency-rendering.md` | rendering and UI execution efficiency: techniques, budgets, realization gaps |
| `15-comparison.md` | all studied projects side by side: pros, cons, lessons, convergence |
| `15b-companion-repositories.md` | sixteen companion repositories of DragonOS, Asterinas and Theseus: fork or original, divergence, what each adds, verdict; full notes in `15b-notes-*.md` |
| `16-config-language.md` | KDL everywhere versus TOML: a benchmark made for the question (KDL parses 14–20× slower), the serde mapping's sharp edges, standards and tooling — answered by ADR-022: TOML machine-facing, KDL human-facing; instrument in `16-bench/`, survey in `16-notes-config-language.md` |
| `17-package-management.md` | Redox `pkgar` versus AerynOS `moss`/`boulder`/`stone`, Alpine `apk` v3, `composefs`, Nix, `resolvo`, `pubgrub`, F generations and RedoxFS — answered by ADR-023: `.solpkg`/`.solidx`/`.solgen`, zero-blit `Pager` generations, `soliton-forge`; notes in `17-notes-package-management.md` |
| `18-dev-environment-and-testing.md` | Complete 2026 Rust OS dev toolchain (`rustc` sanitizer source audit, crates.io versions, cross-OS transfers) and strict T0–T5 verification tiers by risk and milestone — answered by ADR-024 and `plan/22-dev-workflow.md`; notes in `18-notes-dev-environment-and-testing.md` |
| `19-dev-scripting.md` | Python 3.14 versus Lua 5.5, LuaJIT, Lune, Bun, Nushell and pure Rust: host benchmark (`19-bench/`) + stdlib/GDB audit — answered by ADR-025: Python for 100 % of dev scripting, thin Rust `xtask`, zero `.sh`; notes in `19-notes-dev-scripting.md` |
| `20-diagnostics-and-errors.md` | Error, warning, info and tracing subsystems across eleven OSes and 2026 Rust crates — answered by ADR-026: 8-byte `SolError` + `sol-diag` deferred binary per-CPU rings + FXT journal + boundary `Report`/`miette`; notes in `20-notes-diagnostics-and-errors.md` |
| `verify/` | independent verification reports: each study's decision-relevant claims re-checked against the sources |

### Plan — what Soliton is and how it is built

| File | Subject |
|------|---------|
| `16-principles-and-requirements.md` | 14 principles; "full-featured", "modular", "efficient" and diagnostic/packaging rules as measurable requirements; non-goals; budgets; quality gates |
| `17-architecture.md` | invariants, the kernel, components, diagnostics, platform, drivers, storage/packages, network, graphics, security, reliability, efficiency, dev architecture |
| `18-decisions.md` | 27 decision records with options, scores, consequences and reversal conditions |
| `19-ui-library.md` | the UI framework and its backend |
| `20-reuse-map.md` | code to take, designs to take, defects to fix on the way in, gaps to build |
| `21-roadmap.md` | six milestones, work packages with exit criteria, efficiency gates, T0–T5 verification, risks, decision points, the first thirty days |
| `22-dev-workflow.md` | operational development environment manual: Python + thin Rust split, 2026 toolset, T0–T5 tiers, diff blast-radius classifier, M0–M5 activation schedule, agent loop rules |

## What this documentation is honest about

* **Nothing was built or run.** The research is static: source reading, documentation and
  literature. No performance figure was reproduced here; each keeps its origin.
* **The figures in the plan are estimates.** The roadmap's effort ranges can be wrong by
  1.5× either way and are re-baselined at M1.
* **Every study was checked by a second party.** Each of the fifteen studies had its
  decision-relevant claims re-checked against the sources by an independent verifier that did
  not read the study; the reports are in `research/verify/` and every study carries an
  addendum listing what was corrected. Where a report contradicts a study, the report wins.
  Counts are as each verifier reported them (rows are grouped slightly differently from one
  report to the next; the other-OSes count is approximate):

  | Study | Rows | Confirmed | Corrected | Refuted | Unverifiable |
  |-------|------|-----------|-----------|---------|--------------|
  | `01` Asterinas | 14 | 7 | 7 | 0 | 0 |
  | `02` Fomos | 13 | 9 | 4 | 0 | 0 |
  | `03` edos | 14 | 12 | 2 | 0 | 0 |
  | `04` Theseus | 15 | 11 | 4 | 0 | 0 |
  | `05` DragonOS | 17 | 13 | 4 | 0 | 0 |
  | `06` F | 55 | 45 | 6 | 2 | 2 |
  | `07` other OSes | ≈50 | ≈36 | 11 | 3 | 0 |
  | `08` building blocks | 25 | 18 | 5 | 2 | 0 |
  | `09` GUI stack | 17 | 11 | 5 | 1 | 0 |
  | `10` driver and GPU | 40 | 34 | 4 | 2 | 0 |
  | `11` reference kernels | 14 | 5 | 5 | 0 | 4 |
  | `12` I/O efficiency | 27 | 19 | 6 | 2 | 0 |
  | `13` memory efficiency | 44 | 35 | 5 | 2 | 2 |
  | `14` rendering efficiency | 40 | 29 | 9 | 2 | 0 |
  | **Total** | **≈385** | **≈284 (74 %)** | **77 (20 %)** | **16 (4 %)** | **8 (2 %)** |

  No refutation overturned a design decision of the plan; each one corrected an input to it.
  The corrections with the most weight: Linux's baseline in Asterinas's benchmarks is
  handicapped (`01`); `relibc` has a dynamic linker and GCC builds natively on Redox, which
  made ADR-005 firm (`07`); there is no C-free keyboard path in any Rust toolkit (`09`); the
  Asahi driver is C (`10`); the batching gain is 1.9×, not 5–6× (`12`); pure-Rust allocators of
  the mimalloc class do exist (`13`); a full redraw is copy-bandwidth bound, and an SVG-to-Vello
  converter exists (`14`).
* **The companion study (`15b`) and follow-up studies (`16`–`20`) were not verified by a
  second party** — `16` and `19` carry reproducible host benchmarks (`16-bench/`, `19-bench/`)
  whose outputs are correctness-gated; `17`, `18` and `20` are single-pass primary-source
  code audits with explicit "Not verified" sections.
* **Some things are simply unknown** — listed at the end of every study under "not
  verified". The largest: how fast the CPU rendering path really is, and whether a
  user-space data path can match Linux on bare metal.
