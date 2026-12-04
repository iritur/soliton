---
name: soliton-decisions
description: Compact lookup of Soliton's 28 settled ADRs and memory retrieval rules so settled choices are never re-litigated.
when_to_use: Load before proposing architecture, tooling, config, packaging, diagnostics, or toolchain changes.
---

# Soliton settled decisions (ADR-001..028)

Full records with scores and reversal conditions live in `docs/plan/18-decisions.md`. Do not re-open a settled choice unless its recorded reversal condition is met with new evidence. Also grep `.zcode/memories/INDEX.md` before changing a module.

| ADR | Settled choice |
|-----|----------------|
| 001–002 | Small capability kernel (`kernel/` = frame); declared component isolation (`frame`/`fused`/`isolated`/`sandboxed`); build-time profiles + runtime component manager + versioned interfaces; **no code loaded into kernel after boot**. |
| 003–004 | Generated object-capability ABI (`sol_syscall!`, per-type method rights); lockless SPSC rings with registered buffers on hot paths, messages for control. |
| 005–006 | `x86_64-unknown-soliton` `std` target + `relibc` (incl. dynamic linker); **pinned stable Rust (`1.100.1`), zero `#![feature]` in source, never split compilers per subsystem**, one isolated nightly (`target/nightly`) for `-Z` flags only. |
| 007–009 | Per-CPU EEVDF + refusing RT; CoW memory objects, utilisation-aware huge-page promotion (Ingens), `sol-heap`; drivers declare PCI/ACPI bindings with fail-closed IOMMU. |
| 010–012 | Native Wayland wire (`smithay` state machines) + native shell fast path; CPU rendering first (`vello_cpu` + damage API), Venus in VMs later, no bare-metal 3D in v1; owned retained widget engine on Vello/Parley/Taffy/AccessKit. |
| 013–015 | Vendored RedoxFS + pre-header flush barrier; fused `smoltcp` network domain; capability-sandboxed native Rust apps + ahead-of-time compiled `wasmtime` extensions, powerbox, no superuser. |
| 016–019 | Supervision tree (restart = new spawn); UEFI + Limine + x86-64-v3 + signed boot; efficiency measured against **dual Linux baselines** on same machine, merge-gated. |
| 020–021 | Executable policy lints w/ negative fixtures, mutation builds, claims registry, evals; 6 top-level dirs (`kernel/ system/ ui/ apps/ tools/ docs/`), ≤ ~12 entries/dir, 32 crates; `sol-*` libs vs `soliton-*` binaries (`soliton-driver-*` for drivers), enforced by `xtask lint`. |
| 022 | **TOML** machine-facing, **KDL** human-edited UI config only, **JSON** generated interchange, **no YAML**. |
| 023 | **`.solpkg`/`.solidx`/`.solgen`**, `soliton-pkg` on `resolvo` + `fastcdc` + Seekable-Zstd + **zero-blit `Pager` generations** + `soliton-forge` (TOML recipes, AerynOS `crates/container` host-only). Drops Redox `pkgar` as code. |
| 024 | Strict **T0–T5** verification tiers + diff classifier (`docs/plan/22-dev-workflow.md`) + `gungraun` count gates. |
| 025 | **Python 3 (`python3 -I`)** for 100 % of dev scripting (`tools/scripts/`, `.zcode/hooks/`), thin Rust `xtask` (≤ 3k LOC), **ZERO `.sh` scripts**. |
| 026 | 8-byte `Copy` `SolError` (6 closed domains, `errors.toml` codegen) + `sol-diag` deferred binary per-CPU rings (`.sol_diag` ELF interning, FXT journal in `soliton-logs`, state-tree bridge) + boundary `Report`/`miette`. |
| 027 | Opt-in per-output `render_scale` (`output_scale ≤ render_scale ≤ 3.0`, KDL config) + **exact linear-light area filter on every downscaled Wayland draw** (GPU 4-tap bilinear reduction; CPU damage-clipped separable Q15 AVX2); first-party scenes supersample glyphs into the 1× atlas once instead of allocating a 2× framebuffer. |
| 028 | Capability negative suite = **ten named escapes + one control** (`unowned, forge, stale, rights, type, unmap, flood, quota, beyond, state, control` — F's `cap` taxonomy), **host first, guest boots second** (M1.3 not exited until all eleven run as boots), three assertions per refusal (exact `SolError`, target state unchanged, control succeeds), every escape pinned by a named source mutation run in T3 (`tools/scripts/mutate.py`). |
