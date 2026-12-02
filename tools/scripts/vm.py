#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""QEMU/KVM automated test runner with flock slot locking and Unix-socket QMP (ADR-024, ADR-025).

Automated/AI VM testing runs STRICTLY in QEMU/KVM here. VMware Workstation/Player is
reserved for the owner's personal human-detected interactive tests (never automated).

Usage:
  python3 -I tools/scripts/vm.py --selftest
  python3 -I tools/scripts/vm.py --vvfat build/images/soliton-minimal-vvfat --expect "M0 ok"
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

# Must match `kernel/arch/src/lib.rs` (`QEMU_DEBUG_EXIT_*`).
QEMU_DEBUG_EXIT_PORT = 0xF4
QEMU_DEBUG_EXIT_SUCCESS = 0x10
QEMU_DEBUG_EXIT_FAILURE = 0x11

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


def isa_debug_exit_code(guest_val: int) -> int:
    """QEMU `isa-debug-exit` maps guest port write `val` to process exit `(val << 1) | 1`."""
    return (guest_val << 1) | 1


EXIT_DEBUG_SUCCESS = isa_debug_exit_code(QEMU_DEBUG_EXIT_SUCCESS)  # 33
EXIT_DEBUG_FAILURE = isa_debug_exit_code(QEMU_DEBUG_EXIT_FAILURE)  # 35


def find_ovmf() -> tuple[Path | None, Path | None]:
    code = next((p for p in OVMF_CODE_CANDIDATES if p.is_file()), None)
    vars_f = next((p for p in OVMF_VARS_CANDIDATES if p.is_file()), None)
    return code, vars_f


def _validate_qemu_path(label: str, path: Path, *, forbid_colon: bool = False) -> str:
    raw = str(path)
    if any(ord(c) < 0x20 or ord(c) == 0x7F for c in raw):
        raise ValueError(f"QEMU {label} path contains control character: {raw!r}")
    if "," in raw:
        raise ValueError(f"QEMU {label} path contains forbidden ',': {raw!r}")
    if forbid_colon and ":" in raw:
        raise ValueError(f"QEMU {label} path contains forbidden ':': {raw!r}")
    return raw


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
    iso_path: Path | None = None,
) -> list[str]:
    ovmf_code_s = _validate_qemu_path("ovmf_code", ovmf_code)
    ovmf_vars_s = _validate_qemu_path("ovmf_vars", ovmf_vars)
    qmp_sock_s = _validate_qemu_path("qmp_sock", qmp_sock)
    vvfat_s = _validate_qemu_path("vvfat_dir", vvfat_dir, forbid_colon=True) if vvfat_dir is not None else None
    image_s = _validate_qemu_path("image_path", image_path) if image_path is not None else None
    iso_s = _validate_qemu_path("iso_path", iso_path) if iso_path is not None else None

    machine = "q35,kernel-irqchip=split" if iommu else "q35"
    # Note: omit `-no-shutdown` so `isa-debug-exit` exits QEMU cleanly with code 33
    # instead of pausing the VM until timeout; `-display none` keeps OVMF's default
    # standard VGA/GOP framebuffer active so Limine hands the kernel a real GOP FB.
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
        "-net",
        "none",
        "-drive",
        f"if=pflash,format=raw,readonly=on,file={ovmf_code_s}",
        "-drive",
        f"if=pflash,format=raw,file={ovmf_vars_s}",
        "-qmp",
        f"unix:{qmp_sock_s},server=on,wait=off",
        "-device",
        f"isa-debug-exit,iobase=0x{QEMU_DEBUG_EXIT_PORT:x},iosize=0x04",
    ]
    if kvm:
        args.extend(["-accel", "kvm", "-cpu", "host"])
    else:
        args.extend(["-accel", "tcg", "-cpu", "qemu64,+avx2,+bmi1,+bmi2,+fma"])
    if iommu:
        args.extend(["-device", "intel-iommu,intremap=on"])
    if vvfat_s is not None:
        # Use virtio-blk with readonly=on because q35 AHCI rejects read-only `fat:ro:` nodes.
        args.extend(["-drive", f"if=virtio,format=raw,readonly=on,file=fat:ro:{vvfat_s}"])
    elif image_s is not None:
        args.extend(["-drive", f"format=raw,snapshot=on,file={image_s}"])
    elif iso_s is not None:
        args.extend(["-drive", f"media=cdrom,readonly=on,file={iso_s}"])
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


def _decode_stream(data: str | bytes | None) -> str:
    if data is None:
        return ""
    if isinstance(data, bytes):
        return data.decode("utf-8", errors="replace")
    return data


def run_selftest() -> int:
    assert EXIT_DEBUG_SUCCESS == 33
    assert EXIT_DEBUG_FAILURE == 35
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
    assert "-no-reboot" in qargs and "-no-shutdown" not in qargs
    assert "format=raw,snapshot=on,file=/tmp/fake.img" in qargs
    assert any(a.startswith("unix:/tmp/qmp.sock") for a in qargs)

    vv_args = build_qemu_args(
        image_path=None,
        vvfat_dir=Path("/tmp/fake-vvfat"),
        ovmf_code=Path("/usr/share/edk2/x64/OVMF_CODE.4m.fd"),
        ovmf_vars=Path("/tmp/vars.fd"),
        qmp_sock=Path("/tmp/qmp.sock"),
        cpus=1,
        ram_mib=512,
        kvm=False,
        iommu=False,
        gdb_port=None,
    )
    assert "if=virtio,format=raw,readonly=on,file=fat:ro:/tmp/fake-vvfat" in vv_args
    assert "tcg" in vv_args

    bad_cases: list[tuple[Path | None, Path | None]] = [
        (Path("/tmp/evil,snapshot=off.img"), None),
        (None, Path("/tmp/evil,readonly=off")),
        (None, Path("/tmp/evil:rw")),
        (Path("/tmp/evil\n.img"), None),
    ]
    for bad_img, bad_vv in bad_cases:
        try:
            build_qemu_args(
                image_path=bad_img,
                vvfat_dir=bad_vv,
                ovmf_code=Path("/usr/share/edk2/x64/OVMF_CODE.4m.fd"),
                ovmf_vars=Path("/tmp/vars.fd"),
                qmp_sock=Path("/tmp/qmp.sock"),
                cpus=1,
                ram_mib=512,
                kvm=False,
                iommu=False,
                gdb_port=None,
            )
            raise AssertionError(f"build_qemu_args accepted unsafe path: {(bad_img, bad_vv)}")
        except ValueError:
            pass

    with slot_lock.acquire_first_free("selftest-qemu", count=2, timeout_s=2.0) as (idx, _):
        assert idx == 0
    print("vm selftest: OK (QEMU/KVM + OVMF + VVFAT/GPT + QMP + intel-iommu + exit-33 + flock)")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Soliton QEMU/KVM automated boot runner (flock + QMP).")
    parser.add_argument("--image", help="Canonical raw UEFI GPT .img disk path.")
    parser.add_argument("--vvfat", help="Fast UEFI VVFAT directory path.")
    parser.add_argument("--iso", help="UEFI El Torito .iso path.")
    parser.add_argument("--cpus", type=int, default=4)
    parser.add_argument("--ram-mib", type=int, default=2048)
    parser.add_argument("--iommu", action="store_true", help="Attach intel-iommu,intremap=on.")
    parser.add_argument("--tcg", action="store_true", help="Force TCG fallback when /dev/kvm is unavailable.")
    parser.add_argument("--gdb", action="store_true", help="Pause for GDB on slot-derived localhost port.")
    parser.add_argument("--timeout", type=int, default=60, help="Hard boot timeout in seconds.")
    parser.add_argument(
        "--expect",
        action="append",
        default=[],
        help="Substring required in serial output for exit 0 (repeatable).",
    )
    parser.add_argument(
        "--expect-not",
        action="append",
        default=[],
        help="Substring forbidden in serial output (repeatable).",
    )
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--selftest", action="store_true")
    args = parser.parse_args()

    if args.selftest:
        return run_selftest()
    sources = [bool(args.image), bool(args.vvfat), bool(args.iso)]
    if sum(sources) != 1:
        parser.error("pass exactly one of --image <path>, --vvfat <dir>, or --iso <path> (or --selftest)")

    ovmf_code, ovmf_vars_src = find_ovmf()
    qemu_bin = shutil.which("qemu-system-x86_64")
    if not args.dry_run and (ovmf_code is None or ovmf_vars_src is None):
        raise SystemExit("OVMF firmware not found — install `edk2-ovmf`/`ovmf` via tools/scripts/setup.py")
    if not args.dry_run and qemu_bin is None:
        raise SystemExit("qemu-system-x86_64 not found — install `qemu-system-x86` via tools/scripts/setup.py")

    if not args.dry_run:
        if args.vvfat and not Path(args.vvfat).is_dir():
            raise SystemExit(f"VVFAT directory not found: {args.vvfat}")
        if args.image and not Path(args.image).is_file():
            raise SystemExit(f"disk image not found: {args.image}")
        if args.iso and not Path(args.iso).is_file():
            raise SystemExit(f"ISO image not found: {args.iso}")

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
            iso_path=Path(args.iso).resolve() if args.iso else None,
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
            print(
                f"vm.py (dry-run, slot={slot_idx}, kvm={use_kvm}): "
                f"{qemu_bin or '/usr/bin/qemu-system-x86_64'} {' '.join(qargs)}"
            )
            return 0

        assert qemu_bin is not None
        t0 = time.monotonic()
        try:
            res = subprocess.run(
                [qemu_bin, *qargs],
                shell=False,
                capture_output=True,
                text=True,
                timeout=args.timeout,
                check=False,
            )
        except subprocess.TimeoutExpired as exc:
            print(f"vm.py: timeout after {args.timeout}s (slot={slot_idx}, kvm={use_kvm})", file=sys.stderr)
            out_tail = _decode_stream(exc.stdout)
            err_tail = _decode_stream(exc.stderr)
            if out_tail:
                print(out_tail, file=sys.stderr)
            if err_tail:
                print(err_tail, file=sys.stderr)
            return 124

        elapsed = time.monotonic() - t0
        print(res.stdout)
        if res.returncode not in {0, EXIT_DEBUG_SUCCESS}:
            reason = (
                "guest reported boot failure/panic via isa-debug-exit (0x11)"
                if res.returncode == EXIT_DEBUG_FAILURE
                else f"unexpected QEMU exit code {res.returncode}"
            )
            print(f"vm.py: {reason} ({elapsed:.2f}s, kvm={use_kvm})", file=sys.stderr)
            if res.stderr:
                print(res.stderr.strip(), file=sys.stderr)
            return res.returncode or 1

        for marker in args.expect:
            if marker and marker not in res.stdout:
                print(
                    f"vm.py: expected marker {marker!r} not found ({elapsed:.2f}s, kvm={use_kvm})",
                    file=sys.stderr,
                )
                return 1
        for forbidden in args.expect_not:
            if forbidden and forbidden in res.stdout:
                print(
                    f"vm.py: forbidden marker {forbidden!r} appeared in serial output ({elapsed:.2f}s, kvm={use_kvm})",
                    file=sys.stderr,
                )
                return 1
        return 0


if __name__ == "__main__":
    raise SystemExit(main())
