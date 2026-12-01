---
summary: Binding repo traps — Cargo workspace.lints override rule, zero .sh scripts, zero #![feature] in source, Arch rust vs rustup conflict.
topics: cargo, lints, python, toolchain, arch, kdl, toml
date: 2026-12-01
---

# Toolchain, scripting & config traps

- **Cargo lints:** Cargo forbids inheriting `workspace.lints` and overriding one key. Only `kernel/{arch,core,mem}` opt into `unsafe` by *not* inheriting `workspace.lints` (that non-inheritance IS the allow-list).
- **Zero `.sh` scripts (ADR-025):** All dev scripts and `.zcode/hooks/` are `python3 -I` (zero `shell=True`, zero `os.system`, no `asyncio` in sync hooks [+78 ms measured]).
- **Zero `#![feature(...)]` in source (ADR-006):** Stable `1.100.1` is the universal source contract; isolated pinned nightly (`CARGO_TARGET_DIR=target/nightly`) is for `-Z` flags only. Never split compiler versions per subsystem.
- **Arch Linux:** `rust` conflicts with `rustup`; `libisoburn` provides `xorriso`; `kernel.perf_event_paranoid` defaults to `2` (use `setup_dev.py --tune-sysctl --perf-paranoid 0`).
- **Config formats (ADR-022):** TOML machine-facing, KDL human UI config only (`kdl` 6.7 parses 14–20× slower than `toml`), JSON generated interchange, no YAML.

## How to apply

- Run `python3 -I tools/scripts/lint_no_shell.py --selftest` and `cargo xtask selftest` before any commit touching tooling or policy.
