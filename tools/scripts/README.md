# tools/scripts — Python 3 development process scripts (ADR-025)

All development-process scripting in Soliton is **Python 3.12+** (`python3 -I`, stdlib-first;
PEP 723 `# /// script` + `uv run` only when third-party libraries are needed). **Zero shell
scripts (`*.sh`, `*.bash`, `*.zsh`)** are permitted anywhere in this repository.

| Script | Owns | Milestone |
|--------|------|-----------|
| `setup.py` | Cross-platform source-build (`--profile build`) & Arch Linux / Ubuntu dev environment bootstrapper with interactive `curses`/ANSI dialogs (`build`/`dev`/`m0`/`m1`/`full`/custom, plan preview, `--check`/`--dry-run`/`--kvm`/`--tune-sysctl`/`--selftest`), sharing `tools/toolchain-pins.toml` and `tools/setup-platforms.toml` | M0 (live) |
| `lint_no_shell.py` | enforces ADR-025: forbids `*.sh`/shell shebangs repo-wide and `shell=True`/`os.system` in Python scripts, with `--selftest` negative fixtures | M0 (live) |
| `verify.py` | T0–T3 verification driver with diff blast-radius classifier & `tools/no_skip.txt` enforcement (`docs/plan/22-dev-workflow.md`) | M0 (live) |
| `lock.py` | POSIX `flock` concurrency lock manager for QEMU slots, merges, and memory commits | M0 (live) |
| `vm.py` | QEMU/KVM + OVMF VVFAT/GPT runner with `flock` slot locking and QMP JSON control (never launched VMware); writes VMware `.vmx` definitions for images built elsewhere | M0 (live) |
| `image.py` | UEFI ESP / GPT / Limine image builder emitting QEMU `.img` (automated) and VMware `.vmdk`/`.iso` (human interactive) | M0 (live) |
| `wedge_probe.py` | non-destructive QMP deadlock-vs-livelock counter double-sampler | M1 |
| `gdb/soliton_gdb.py` | GDB Python pretty-printers (`sol-pt`, `sol-handles`, `sol-ring`, `sol-eevdf`, `sol-diag-dump`) | M1 |
| `build.py` | developer build front-end: presets → options form → plan → live progress; kernel ELFs with `.elf.toml` provenance manifests, QEMU/VMware images via `image.py`, boot checks via `run.py`, host/workspace/tools targets; interactive TUI or flags (`--preset ci --yes`) | M0 |
| `run.py` | boot built images in QEMU/KVM: interactive sessions (display/serial/gdb/USB choices) or headless `--smoke` boot checks with timed markers, screenshots (QMP screendump → PNG) and `--json` evidence; `--vmware` prepares the `.vmdk/.iso/.vmx` bundle for the owner's human tests — never driven | M0 |
| `test.py` | run what a change touches: `verify.py --classify` blast radius → crate picker → nextest/cargo-test suites with per-test parsing → results table, failure details and exact re-run filters; optional tier gate, lints, selftests, count gate, boot check | M0 |
| `bench.py` | benchmark orchestration, Linux dual-baseline capture, quantiles and claim tables; `--suite micro/count/boot/footprint/render` with a local results DB (`build/bench/results/`), same-machine/nearest baseline picking and the ADR-019 regression report | M0 |
| `tui/` | shared terminal toolkit for the CLIs above: curses dialogs (menu/multiselect/form/confirm/table/viewer), plain numbered prompts, argv-only step runner with live log window, host-prerequisite gaps (install command + setup.py solution), headless selftest incl. a real pty session | M0 |
| `hil.py` | `Labgrid` + iPXE + PDU + USB-UART bare-metal runner (Ref A & B) | M2 |

## Rules (checked in CI)

1. Run synchronous CLI scripts and agent hooks with `python3 -I` and **no `asyncio` import**
   (measured +78 ms startup tax in Study 19).
2. `subprocess.run(..., shell=True)` and `os.system(...)` are forbidden (`ruff` `S602`/`S605`
   and `lint_no_shell.py`).
3. Every script carries PEP 484 type annotations (`ty`/`mypy`), `ruff` formatting, and a
   `unittest` / `--selftest` fixture.
