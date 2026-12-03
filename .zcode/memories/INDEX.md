# Soliton Memory Index (generated — do not hand-edit)

Regenerate with `python3 -I .zcode/memories/gen_index.py`.

| Record | Topics | Date | Summary |
|--------|--------|------|---------|
| [`001-vm-split-qemu-vs-vmware.md`](records/001-vm-split-qemu-vs-vmware.md) | vm, qemu, vmware, testing, image | 2026-12-01 | QEMU/KVM is mandatory for all automated and AI-driven tests; VMware is reserved for the owner's human interactive tests. |
| [`002-worktrees-commits-and-hooks.md`](records/002-worktrees-commits-and-hooks.md) | git, worktree, commits, workflow, parallel, cargo-lock, hooks | 2026-12-03 | Worktree isolation, logical commits, Cargo.lock writeScope/routing traps, and guard_edits.py protected files. |
| [`003-toolchain-scripting-and-config-traps.md`](records/003-toolchain-scripting-and-config-traps.md) | cargo, lints, python, toolchain, arch, kdl, toml | 2026-12-01 | Binding repo traps — Cargo workspace.lints override rule, zero .sh scripts, zero #![feature] in source, Arch rust vs rustup conflict. |
| [`004-qemu-boot-gate-and-verify-tiers.md`](records/004-qemu-boot-gate-and-verify-tiers.md) | qemu, vm, boot, verify, xtask, kernel, tiers | 2026-12-03 | vm.py checks exit code before --expect markers (requires --qemu-exit build or times out); verify.py --tier 2 runs host checks only, not kernel-bin compile/size/QEMU boot. |
