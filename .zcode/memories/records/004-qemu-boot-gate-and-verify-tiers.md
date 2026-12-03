---
summary: vm.py checks exit code before --expect markers (requires --qemu-exit build or times out); verify.py --tier 2 runs host checks only, not kernel-bin compile/size/QEMU boot.
topics: qemu, vm, boot, verify, xtask, kernel, tiers
date: 2026-12-03
---

# QEMU boot gate (`--qemu-exit`) & `verify.py` T2 vs T3

## Facts

- `kernel/arch/src/main.rs:100-111`: `exit_or_halt` writes QEMU's `isa-debug-exit` port only when built with `#[cfg(feature = "qemu-exit")]`; without that feature it enters `halt_forever()` (`cli; loop { hlt }`).
- `tools/scripts/vm.py:317-348`: waits for QEMU to exit (returning exit `124` on timeout) and checks `res.returncode in {0, EXIT_DEBUG_SUCCESS}` (`vm.py:337`) **before** evaluating `--expect` / `--expect-not` serial markers (`vm.py:348`).
- `tools/scripts/verify.py:399-491`: `--tier 2` runs host lints, `xtask selftest`, host workspace tests, `cargo deny`, and `no_skip.txt` only; `_run_t3_profile_boots` (kernel-bin compile, `minimal` size gate at `tools/xtask/src/build.rs:209-210`, `image.py`, and QEMU boots across `minimal`/`desktop`/`debug`) runs only when `tier >= 3` (`verify.py:490`).
- `tools/scripts/verify.py:132-133`: diffs touching `kernel/`, `system/`, or `policy-workspace` set `needs_kvm = True` and `min_tier = 3`.

## Traps

- Running `tools/scripts/vm.py --expect ...` against a kernel built without `--qemu-exit` always times out (exit `124`) instead of passing on serial markers, because the guest halts forever and `vm.py` never reaches marker checks after a timeout or unexpected exit code.
- Treating `python3 -I tools/scripts/verify.py --tier 2` as kernel verification is a blind spot: T2 neither compiles `kernel-bin`, enforces `minimal_kernel_max_bytes`, nor boots QEMU.

## How to apply

- For a manual single-profile boot gate, follow `verify.py:265-321`:
  1. `cargo xtask build --profile <minimal|desktop|debug> --qemu-exit --release --out <elf>` (also enforces the `minimal` ELF size gate).
  2. `python3 -I tools/scripts/image.py --format vvfat --kernel <elf> --profile <prof> --out-dir <dir>`.
  3. `python3 -I tools/scripts/vm.py --vvfat <dir>/soliton-<prof>-vvfat --expect ...`.
- Run `python3 -I tools/scripts/verify.py --tier 3` before landing any `kernel/`, `system/`, or `policy-workspace` diff, and on updated `main` after each wave-1 merge before starting dependent wave-2 tasks.
