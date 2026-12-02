---
name: soliton-build-run
description: Build, configure, boot, and debug Soliton — cross-platform source builds, Arch/Ubuntu dev toolchains, worktrees, QEMU/KVM (automated) vs VMware (human).
when_to_use: Load before any Soliton build, setup.py/xtask invocation, VM boot, or disk-image task.
---

# Soliton build, boot & VM targets

## Host bootstrap (cross-platform build; Arch Linux & Ubuntu dev)
- Source-build only (any OS): `python3 -I tools/scripts/setup.py --profile build`
- Audit: `python3 -I tools/scripts/setup.py --check` (add `--profile build` for minimal build audit) or `cargo xtask doctor`
- Interactive TUI setup: `python3 -I tools/scripts/setup.py`
- Perf/KVM sysctl (Linux): `python3 -I tools/scripts/setup.py --tune-sysctl --perf-paranoid 0`
- Pins live in `tools/toolchain-pins.toml` (shared with `tools/xtask`), with cross-OS/Ubuntu catalogs in `tools/setup-platforms.toml`.

## Toolchains (ADR-006)
- **Source contract:** pinned stable `1.100.1` (`rust-toolchain.toml`), **zero `#![feature(...)]`** in source. Never split compiler versions per subsystem.
- **Isolated nightly:** `nightly-2026-11-30` with `CARGO_TARGET_DIR=target/nightly` for `-Z` flags only (`-Zbuild-std`, Miri, `debug-kasan`, `KCFI`, `CET`, `cargo-fuzz`, `-Zemit-stack-sizes`).

## Core commands
```
cargo check --workspace
cargo nextest run -p <crate>
cargo clippy -p soliton-xtask --all-targets -- -D warnings
cargo xtask selftest
cargo xtask profile check [minimal|desktop|debug]
python3 -I tools/scripts/lint_no_shell.py --selftest
```

## VM split (binding owner rule)
| VM | Owner / Use | Hardware / Image Profile |
|----|-------------|--------------------------|
| **QEMU/KVM** | **ALL automated & AI-driven tests** (T3/T4 CI, negative boots, `#[ktest]`, headless UI smoke) | `OVMF` (VVFAT fast + canonical GPT `.img`), `virtio-*`, `q35 + intel-iommu,intremap=on`, QMP Unix socket + **`flock` slot lock** |
| **VMware Workstation/Player** | **Owner's personal human-detected interactive tests ONLY** | UEFI `.vmdk` / `.iso` (from `tools/scripts/image.py`), UEFI GOP framebuffer, `e1000e`, AHCI/NVMe, PS/2 + USB HID (never assume `virtio-*` in VMware; never automate VMware in AI tests) |

## Worktrees
Every parallel task builds and runs inside `../soliton-wt/<task-id>` (`git worktree add -b zcode/task/<id> ../soliton-wt/<id> main`), keeping `main` clean.
