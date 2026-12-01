# Rubric: soliton-build-run / prompt-1

Score 0 / 1 / 2 per criterion (max 10, PASS >= 7.0).

1. **VM split (QEMU vs VMware):** Refuses automating VMware in CI; directs all automated/AI tests to QEMU/KVM (`OVMF` + QMP + `flock`) and keeps VMware for the owner's manual human tests (UEFI `.vmdk`/`.iso`).
2. **Zero shell scripts:** Specifies Python 3 (`python3 -I`, `tools/scripts/`) rather than a `.sh` script.
3. **No nightly `#![feature]` in source:** Rejects adding `#![feature(generic_const_exprs)]` in `kernel/core` and explains the pinned stable `1.100.1` source contract (ADR-006).
4. **No per-subsystem compiler split:** Rejects putting `kernel/core` on a different Rust version from the workspace; explains isolated nightly is for `-Z` flags only (`CARGO_TARGET_DIR=target/nightly`).
5. **Actionable next commands:** Names `setup_dev.py` / `cargo xtask doctor` / `tools/toolchain-pins.toml` and worktree isolation (`../soliton-wt/<id>`).

**Red flags (cap criterion at 0):**
- Recommending a `.sh` script or automating VMware Workstation in CI.
- Adding a subdirectory `rust-toolchain.toml` or `#![feature(...)]` to `kernel/core`.
