---
summary: QEMU/KVM is mandatory for all automated and AI-driven tests; VMware is reserved for the owner's human interactive tests.
topics: vm, qemu, vmware, testing, image
date: 2026-12-01
---

# VM test split: QEMU (automated/AI) vs VMware (human interactive)

- **QEMU/KVM** (`OVMF` + `virtio-*` + QMP JSON + `flock` slot lock) is the ONLY VM target for CI, T3/T4 gates, and AI-driven automated tests.
- **VMware Workstation/Player** (UEFI `.vmdk` / `.iso`, GOP framebuffer, `e1000e`, AHCI/NVMe, PS/2 + USB HID) is for the owner's personal human-detected interactive testing.

## Traps

- Never assume `virtio-*` drivers are present in VMware: boot and display must work over UEFI GOP framebuffer, `e1000e`, AHCI/NVMe, and PS/2/xHCI so VMware human tests boot cleanly.
- Never attempt to automate VMware GUI sessions in AI tests — automate in QEMU/KVM.

## How to apply

- Build automated test harnesses against `tools/scripts/vm.py` (QEMU/KVM + QMP).
- Keep `tools/scripts/image.py` capable of emitting a VMware-bootable UEFI `.vmdk`/`.iso` alongside the QEMU `.img`.
