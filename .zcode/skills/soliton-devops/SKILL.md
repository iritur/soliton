---
name: soliton-devops
description: Change or diagnose CI, toolchain, QEMU, or verification tooling with one focused check and reusable evidence.
when_to_use: Load for Soliton infrastructure-only work or a build or runner blocker.
---

- Use the task worktree. Read `soliton-build-run` for toolchains and `soliton-testing` for gates.
- Read the failing step and reproduce that command if available. Check `cargo xtask doctor` when the host is suspect. Reuse the workflow’s T2 evidence and run one focused check for the change (for example, `verify.py --selftest` for verifier edits).
- Use Python argv dispatch and QEMU/KVM for automation. VMware is an owner-run manual check. Flag missing hardware or hosted runner evidence. Host installs, privilege changes, and deployments require separate authorization.
