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
| `vm.py` | QEMU/KVM + OVMF VVFAT/GPT runner with `flock` slot locking and QMP JSON control (never VMware) | M0 (live) |
| `image.py` | UEFI ESP / GPT / Limine image builder emitting QEMU `.img` (automated) and VMware `.vmdk`/`.iso` (human interactive) | M0 (live) |
| `wedge_probe.py` | non-destructive QMP deadlock-vs-livelock counter double-sampler | M1 |
| `gdb/soliton_gdb.py` | GDB Python pretty-printers (`sol-pt`, `sol-handles`, `sol-ring`, `sol-eevdf`, `sol-diag-dump`) | M1 |
| `bench.py` | benchmark orchestration, Linux dual-baseline capture, quantiles and claim tables | M0 |
| `hil.py` | `Labgrid` + iPXE + PDU + USB-UART bare-metal runner (Ref A & B) | M2 |

## Rules (checked in CI)

1. Run synchronous CLI scripts and agent hooks with `python3 -I` and **no `asyncio` import**
   (measured +78 ms startup tax in Study 19).
2. `subprocess.run(..., shell=True)` and `os.system(...)` are forbidden (`ruff` `S602`/`S605`
   and `lint_no_shell.py`).
3. Every script carries PEP 484 type annotations (`ty`/`mypy`), `ruff` formatting, and a
   `unittest` / `--selftest` fixture.
