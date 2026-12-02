#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""QEMU/KVM automated test runner with flock slot locking and Unix-socket QMP (ADR-024, ADR-025).

Automated/AI VM testing runs STRICTLY in QEMU/KVM here. VMware Workstation/Player is
reserved for the owner's personal human-detected interactive tests (never automated).

Usage:
  python3 -I tools/scripts/vm.py --selftest
  python3 -I tools/scripts/vm.py --image build/images/soliton-minimal.img --dry-run
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lock as slot_lock

REPO_ROOT = Path(__file__).resolve().parent.parent.parent
OVMF_CODE_CANDIDATES = (
    Path("/usr/share/edk2/x64/OVMF_CODE.4m.fd"),
    Path("/usr/share/edk2-ovmf/x64/OVMF_CODE.4m.fd"),
    Path("/usr/share/OVMF/OVMF_CODE_4M.fd"),
    Path("/usr/share/OVMF/OVMF_CODE.fd"),
    Path("/usr/share/ovmf/x64/OVMF_CODE.fd"),
    Path("/usr/share/edk2-ovmf/x64/OVMF_CODE.fd"),
)
OVMF_VARS_CANDIDATES = (
    Path("/usr/share/edk2/x64/OVMF_VARS.4m.fd"),
    Path("/usr/share/edk2-ovmf/x64/OVMF_VARS.4m.fd"),
    Path("/usr/share/OVMF/OVMF_VARS_4M.fd"),
    Path("/usr/share/OVMF/OVMF_VARS.fd"),
    Path("/usr/share/ovmf/x64/OVMF_VARS.fd"),
    Path("/usr/share/edk2-ovmf/x64/OVMF_VARS.fd"),
)


def find_ovmf() -> tuple[Path | None, Path | None]:
    code = next((p for p in OVMF_CODE_CANDIDATES if p.is_file()), None)
    vars_f = next((p for p in OVMF_VARS_CANDIDATES if p.is_file()), None)
    return code, vars_f


def build_qemu_args(
    *,
    image_path: Path | None,
    vvfat_dir: Path | None,
    ovmf_code: Path,
    ovmf_vars: Path,
    qmp_sock: Path,
    cpus: int,
    ram_mib: int,
    kvm: bool,
    iommu: bool,
    gdb_port: int | None,
) -> list[str]:
    machine = "q35,kernel-irqchip=split" if iommu else "q35"
    args = [
        "-machine",
        machine,
        "-m",
        str(ram_mib),
        "-smp",
        str(cpus),
        "-display",
        "none",
        "-serial",
        "stdio",
        "-no-reboot",
        "-no-shutdown",
        "-net",
        "none",
        "-drive",
        f"if=pflash,format=raw,readonly=on,file={ovmf_code}",
        "-drive",
        f"if=pflash,format=raw,file={ovmf_vars}",
        "-qmp",
        f"unix:{qmp_sock},server=on,wait=off",
        "-device",
        "isa-debug-exit,iobase=0xf4,iosize=0x04",
    ]
    if kvm:
        args.extend(["-accel", "kvm", "-cpu", "host"])
    else:
        args.extend(["-accel", "tcg", "-cpu", "qemu64,+avx2,+bmi1,+bmi2,+fma"])
    if iommu:
        args.extend(["-device", "intel-iommu,intremap=on"])
    if vvfat_dir is not None:
        args.extend(["-drive", f"format=raw,file=fat:ro:{vvfat_dir}"])
    elif image_path is not None:
        args.extend(["-drive", f"format=raw,file={image_path}"])
    if gdb_port is not None:
        args.extend(["-gdb", f"tcp:127.0.0.1:{gdb_port}", "-S"])
    return args


def qmp_command(sock_path: Path, execute: str) -> dict[str, object]:
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(3.0)
        s.connect(str(sock_path))
        _ = s.recv(4096)
        s.sendall(b'{"execute":"qmp_capabilities"}\n')
        _ = s.recv(4096)
        payload = json.dumps({"execute": execute}).encode("utf-8") + b"\n"
        s.sendall(payload)
        reply = s.recv(4096).decode("utf-8", errors="replace").strip()
        return json.loads(reply) if reply.startswith("{") else {"raw": reply}


def run_selftest() -> int:
    qargs = build_qemu_args(
        image_path=Path("/tmp/fake.img"),
        vvfat_dir=None,
        ovmf_code=Path("/usr/share/edk2/x64/OVMF_CODE.4m.fd"),
        ovmf_vars=Path("/tmp/vars.fd"),
        qmp_sock=Path("/tmp/qmp.sock"),
        cpus=4,
        ram_mib=2048,
        kvm=True,
        iommu=True,
        gdb_port=None,
    )
    assert "-accel" in qargs and "kvm" in qargs
    assert "intel-iommu,intremap=on" in qargs
    assert "-net" in qargs and "none" in qargs
    assert any(a.startswith("unix:/tmp/qmp.sock") for a in qargs)
    with slot_lock.acquire_first_free("selftest-qemu", count=2, timeout_s=2.0) as (idx, _):
        assert idx == 0
    print("vm selftest: OK (QEMU/KVM + OVMF + QMP + intel-iommu + flock slot)")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Soliton QEMU/KVM automated boot runner (flock + QMP).")
    parser.add_argument("--image", help="Raw UEFI .img disk path.")
    parser.add_argument("--vvfat", help="Fast UEFI VVFAT directory path.")
    parser.add_argument("--cpus", type=int, default=4)
    parser.add_argument("--ram-mib", type=int, default=2048)
    parser.add_argument("--iommu", action="store_true", help="Attach intel-iommu,intremap=on.")
    parser.add_argument("--tcg", action="store_true", help="Force TCG fallback when /dev/kvm is unavailable.")
    parser.add_argument("--gdb", action="store_true", help="Pause for GDB on slot-derived localhost port.")
    parser.add_argument("--timeout", type=int, default=60, help="Hard boot timeout in seconds.")
    parser.add_argument("--expect", default="", help="Substring required in serial output for exit 0.")
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--selftest", action="store_true")
    args = parser.parse_args()

    if args.selftest:
        return run_selftest()
    if not (args.image or args.vvfat):
        parser.error("pass --image <path> or --vvfat <dir> (or --selftest)")

    ovmf_code, ovmf_vars_src = find_ovmf()
    if not args.dry_run and (ovmf_code is None or ovmf_vars_src is None):
        raise SystemExit("OVMF firmware not found — install `edk2-ovmf`/`ovmf` via tools/scripts/setup.py")
    if not args.dry_run and not shutil.which("qemu-system-x86_64"):
        raise SystemExit("qemu-system-x86_64 not found — install `qemu-system-x86` via tools/scripts/setup.py")

    use_kvm = (not args.tcg) and os.access("/dev/kvm", os.R_OK | os.W_OK)
    with (
        slot_lock.acquire_first_free("qemu", count=4, timeout_s=120.0) as (slot_idx, _),
        tempfile.TemporaryDirectory(prefix=f"soliton-vm-{slot_idx}-") as td,
    ):
        td_p = Path(td)
        qmp_sock = td_p / "qmp.sock"
        ovmf_vars = td_p / "OVMF_VARS.fd"
        if ovmf_vars_src is not None and ovmf_vars_src.is_file():
            shutil.copy2(ovmf_vars_src, ovmf_vars)
        gdb_port = (12340 + slot_idx) if args.gdb else None
        qargs = build_qemu_args(
            image_path=Path(args.image).resolve() if args.image else None,
            vvfat_dir=Path(args.vvfat).resolve() if args.vvfat else None,
            ovmf_code=ovmf_code or Path("/usr/share/edk2/x64/OVMF_CODE.4m.fd"),
            ovmf_vars=ovmf_vars,
            qmp_sock=qmp_sock,
            cpus=args.cpus,
            ram_mib=args.ram_mib,
            kvm=use_kvm,
            iommu=args.iommu,
            gdb_port=gdb_port,
        )
        if args.dry_run:
            print(f"vm.py (dry-run, slot={slot_idx}, kvm={use_kvm}): /usr/bin/qemu-system-x86_64 {' '.join(qargs)}")
            return 0

        t0 = time.monotonic()
        try:
            res = subprocess.run(
                ["/usr/bin/qemu-system-x86_64", *qargs],
                shell=False,
                capture_output=True,
                text=True,
                timeout=args.timeout,
                check=False,
            )
        except subprocess.TimeoutExpired as exc:
            print(f"vm.py: timeout after {args.timeout}s (slot={slot_idx})", file=sys.stderr)
            if exc.stdout:
                print(exc.stdout, file=sys.stderr)
            return 124

        elapsed = time.monotonic() - t0
        print(res.stdout)
        if args.expect and args.expect not in res.stdout:
            print(f"vm.py: expected marker {args.expect!r} not found ({elapsed:.2f}s)", file=sys.stderr)
            return 1
        return 0 if res.returncode in {0, 33} else res.returncode


if __name__ == "__main__":
    raise SystemExit(main())
