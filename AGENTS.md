# AGENTS.md — the one page an agent reads before touching anything

If it grows past what fits on a screen, something in it has stopped being a convention and
become a document — move it to `docs/`.

## Status

Research and plan are complete (`docs/`). Code is stubs that state what each crate will own.
Read, in this order: `README.md`, `docs/README.md`, `docs/plan/17-architecture.md`.

## Commands

```
cargo metadata --no-deps     # the workspace parses
cargo check --workspace      # every stub compiles on a host (stub dependencies show as unused)
cargo xtask verify           # M0: lint → test → boot, cheapest first; run before asking for review
cargo xtask profile <name>   # M0: build a kernel profile from kernel/profiles/<name>.toml
```

## Architecture

`kernel/` is the frame — the only code permitted to use `unsafe`. `system/` is the runtime,
the drivers and the services. `ui/` is the framework, the compositor and the shell.
`apps/` are applications. `tools/` build, simulate and measure. `docs/` hold the research,
the plan and the decisions.

## Conventions

- **Unsafe.** Forbidden workspace-wide. Exactly `kernel/arch`, `kernel/core` and `kernel/mem`
  opt in, by *not* inheriting `workspace.lints`. Every `unsafe` block carries a `// SAFETY:`
  comment. Nothing is loaded into the kernel after boot.
- **Layering.** kernel → system → ui → apps; tools apart. Nothing imports upward.
- **Components.** One crate and one manifest. Isolation is declared — `frame`, `fused`,
  `isolated`, `sandboxed` — never inferred. A place survives its occupant; restart is a new
  spawn. A driver declares the devices it binds.
- **Rings.** No lock in shared memory. Copy the entry out, then validate. Indices, never
  pointers. An epoch in the header. Ring the doorbell only when `NEED_WAKEUP` is set.
- **Kernel state is per-CPU.** A word two cores share names its ordering at the access.
- **Determinism.** Kernel and system code observes time, randomness and ordering only through
  `Env`; `(seed, commit)` reproduces a run. The UI layer is exempt where floats affect
  neither ordering, identity nor persisted bytes.
- **Efficiency is measured.** Linux on the same machine, default and feature-matched, is the
  baseline of every budget. Multicore tail latency and data-path throughput gate merges.
- **Numbers need claims.** No number reaches `docs/` without a baseline, a workload and a
  one-command reproduction. A count may gate anywhere; a time only on the named machine.
- **Decisions need a reversal condition** (`docs/plan/18-decisions.md`).
- **Comments say why**, with the reversal condition where one exists — not the mechanics.
- **Config languages** (ADR-022). Machine-facing files — kernel profiles, component
  manifests, package metadata, tool config — are TOML. KDL is for human-edited UI
  configuration (shell, keybindings, window rules) only; JSON is generated interchange;
  no YAML.
- **One purpose per crate.** A directory stays under about twelve entries; the root gains a
  file only when no directory can honestly hold it.

## How work reaches this repository

intent → spec → plan → diff → review → claim (`docs/plan/18-decisions.md`, ADR-020). A
one-line fix does not need the ceremony. An agent may propose a change; it may not approve
or merge one.

## Common mistakes

Added when the same mistake happens twice. Each line is a scar.

- *(none yet)*
