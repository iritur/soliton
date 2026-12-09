#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""QEMU/KVM automated boot runner for this OS: flock slots, QMP, edos device profile.

Automated/AI VM testing runs STRICTLY in QEMU/KVM here. VMware is reserved for the
owner's personal human-detected interactive tests (never automated, never launched).

The device profile mirrors GNUmakefile's `run_qemu_uefi` so a gate boots the same
machine a developer does: q35, memfd memory (virtio-vga blob=on needs it), dual
pflash OVMF, virtio-vga 1920x1080, xHCI + usb-kbd + usb-mouse (a relative mouse on
purpose — the absolute tablet path hides interrupt-service bugs), e1000e user
networking, Intel HDA, and both the SATA (qcow2 on ide.1) and NVMe (raw) disks
every gate asserts against.

Exit contract (GNUmakefile `sched_test_status`): the suite reports through
`isa-debug-exit`, which the host sees as `(val << 1) | 1` — 1 for a passing run,
3 for a failing one. QEMU's own startup failures also exit 1, so a verdict of 1
is only believed when the serial log carries the suite's own marker; anything
else is a failure with the serial tail printed for diagnosis.

Usage:
  python3 -I tools/scripts/vm.py --selftest
  python3 -I tools/scripts/vm.py --iso edos-x86_64.iso --expect "TESTS PASSED"
  python3 -I tools/scripts/vm.py --iso edos-x86_64.iso --display none --dry-run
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
from collections.abc import Sequence
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lock as slot_lock

REPO_ROOT = Path(__file__).resolve().parent.parent.parent

# The guest's debug-exit contract (GNUmakefile: `(code << 1) | 1`). The guest
# writes 0 on a passing suite and 1 on a failing one; any other exit, including
# QEMU refusing to start, is a failure — and exit 1 alone proves nothing.
QEMU_DEBUG_EXIT_PORT = 0xF4


def isa_debug_exit_code(guest_val: int) -> int:
    """QEMU `isa-debug-exit` maps guest port write `val` to process exit `(val << 1) | 1`."""
    return (guest_val << 1) | 1


EXIT_SUITE_PASS = isa_debug_exit_code(0)  # 1 — pass, but ONLY with the marker in serial
EXIT_SUITE_FAIL = isa_debug_exit_code(1)  # 3 — the suite itself reported failures

# The repo's own firmware, fetched by `make`; the system packages are the fallback.
OVMF_REPO_CODE = Path("ovmf/ovmf-code-x86_64.fd")
OVMF_REPO_VARS = Path("ovmf/ovmf-vars-x86_64.fd")
OVMF_CODE_CANDIDATES = (
    REPO_ROOT / OVMF_REPO_CODE,
    Path("/usr/share/edk2/x64/OVMF_CODE.4m.fd"),
    Path("/usr/share/edk2-ovmf/x64/OVMF_CODE.4m.fd"),
    Path("/usr/share/OVMF/OVMF_CODE_4M.fd"),
    Path("/usr/share/OVMF/OVMF_CODE.fd"),
)
OVMF_VARS_CANDIDATES = (
    REPO_ROOT / OVMF_REPO_VARS,
    Path("/usr/share/edk2/x64/OVMF_VARS.4m.fd"),
    Path("/usr/share/edk2-ovmf/x64/OVMF_VARS.4m.fd"),
    Path("/usr/share/OVMF/OVMF_VARS_4M.fd"),
    Path("/usr/share/OVMF/OVMF_VARS.fd"),
)

# edos pins the CPU model even under KVM: the same feature set on every host is
# what keeps a KVM failure reproducible (x2apic/fsgsbase/invtsc are the bits the
# kernel actually consumes).
CPU_MODEL = "qemu64,+sse4.1,+sse4.2,+x2apic,+fsgsbase,+invtsc"

# QEMU audiodev driver names. `none` means no audio device at all (the
# unattended-gate default — a bare SSH login has no session bus to bind).
AUDIO_BACKENDS = frozenset({"none", "alsa", "coreaudio", "jack", "oss", "pa", "pipewire", "sdl", "sndio", "wav"})


def find_ovmf() -> tuple[Path | None, Path | None]:
    code = next((p for p in OVMF_CODE_CANDIDATES if p.is_file()), None)
    vars_f = next((p for p in OVMF_VARS_CANDIDATES if p.is_file()), None)
    return code, vars_f


def validate_qemu_path(label: str, path: Path, *, forbid_colon: bool = False) -> str:
    raw = str(path)
    if any(ord(c) < 0x20 or ord(c) == 0x7F for c in raw):
        raise ValueError(f"QEMU {label} path contains control character: {raw!r}")
    if "," in raw:
        raise ValueError(f"QEMU {label} path contains forbidden ',': {raw!r}")
    if forbid_colon and ":" in raw:
        raise ValueError(f"QEMU {label} path contains forbidden ':': {raw!r}")
    return raw


def _validate_qemu_option(label: str, value: str) -> str:
    """A QEMU option value is one argv item: no control characters, no whitespace, nothing empty."""
    if not value or any(ord(c) < 0x20 or ord(c) == 0x7F or c.isspace() for c in value):
        raise ValueError(f"QEMU {label} option is empty or contains whitespace/control characters: {value!r}")
    return value


def build_qemu_args(
    *,
    iso_path: Path,
    ovmf_code: Path,
    ovmf_vars: Path,
    qmp_sock: Path,
    cpus: int = 4,
    ram_mib: int = 2048,
    kvm: bool = True,
    sata_disk: Path | None = None,
    nvme_disk: Path | None = None,
    extra_disks: Sequence[Path] = (),
    usb_disk: Path | None = None,
    display: str = "none",
    serial_log: Path | None = None,
    audio: str = "none",
    pointer: str = "mouse",
    aio: str = "io_uring",
    nic: bool = True,
    gdb_port: int | None = None,
    no_shutdown: bool = False,
    reboot: bool = False,
    timeout_reset_log: bool = True,
    extra: Sequence[str] = (),
) -> list[str]:
    """The QEMU command line for one edos boot.

    Defaults are the unattended-gate profile (`DISPLAY_HEADLESS`, null audio,
    both disks attached). run.py passes the developer's choices on top.
    """
    iso_s = validate_qemu_path("iso_path", iso_path)
    ovmf_code_s = validate_qemu_path("ovmf_code", ovmf_code)
    ovmf_vars_s = validate_qemu_path("ovmf_vars", ovmf_vars)
    qmp_sock_s = validate_qemu_path("qmp_sock", qmp_sock)
    sata_s = validate_qemu_path("sata_disk", sata_disk) if sata_disk is not None else None
    nvme_s = validate_qemu_path("nvme_disk", nvme_disk) if nvme_disk is not None else None
    usb_s = validate_qemu_path("usb_disk", usb_disk) if usb_disk is not None else None
    extra_s = [validate_qemu_path("extra_disk", d) for d in extra_disks]
    display_s = _validate_qemu_option("display", display)
    pointer_s = _validate_qemu_option("pointer", pointer)
    aio_s = _validate_qemu_option("aio", aio)
    audio_s = _validate_qemu_option("audio", audio)
    if audio_s not in AUDIO_BACKENDS:
        raise ValueError(f"audio must be a QEMU audiodev driver or none: {audio_s!r}")
    for arg in extra:
        if any(ord(c) < 0x20 or ord(c) == 0x7F for c in arg):
            raise ValueError(f"QEMU extra argument contains a control character: {arg!r}")
    if pointer_s not in {"mouse", "tablet"}:
        raise ValueError(f"pointer must be mouse or tablet: {pointer_s!r}")
    if aio_s not in {"io_uring", "threads"}:
        raise ValueError(f"aio must be io_uring or threads: {aio_s!r}")

    ram_s = str(ram_mib)
    args = [
        "-M",
        "q35",
        "-cpu",
        CPU_MODEL,
        # memfd backend: virtio-vga blob=on (the SDL/GTK display modes) maps
        # guest framebuffer pages zero-copy; the headless profile keeps the
        # same machine so a display change never changes the guest's memory.
        "-object",
        f"memory-backend-memfd,id=mem1,size={ram_s}M",
        "-machine",
        "memory-backend=mem1",
        "-m",
        ram_s,
        "-drive",
        f"if=pflash,unit=0,format=raw,file={ovmf_code_s},readonly=on",
        "-drive",
        f"if=pflash,unit=1,format=raw,file={ovmf_vars_s}",
        "-cdrom",
        iso_s,
        "-device",
        f"isa-debug-exit,iobase=0x{QEMU_DEBUG_EXIT_PORT:x},iosize=0x04",
    ]
    if serial_log is not None:
        log_s = validate_qemu_path("serial_log", serial_log)
        args += ["-chardev", f"stdio,id=ser0,signal=off,logfile={log_s}", "-serial", "chardev:ser0"]
    else:
        args += ["-chardev", "stdio,id=ser0,signal=off", "-serial", "chardev:ser0"]
    if not reboot:
        args += ["-no-reboot"]
    if timeout_reset_log:
        args += ["-d", "cpu_reset", "-D", "/tmp/qemu_reset.log"]
    if no_shutdown:
        args += ["-no-shutdown"]
    if sata_s is not None:
        args += [
            "-drive",
            f"id=sata0,if=none,format=qcow2,file={sata_s},aio={aio_s},discard=unmap",
            "-device",
            "ide-hd,drive=sata0,bus=ide.1",
        ]
    if nvme_s is not None:
        args += [
            "-drive",
            f"id=nvme0,if=none,format=raw,file={nvme_s}",
            "-device",
            "nvme,drive=nvme0,serial=EDOSNVME0",
        ]
    for i, disk_s in enumerate(extra_s):
        # Spare SATA ports for scratch disks (journal-test.img et al). The
        # bus number keeps them off ide.1, which the root SATA disk owns.
        args += [
            "-drive",
            f"id=extra{i},if=none,format=raw,file={disk_s}",
            "-device",
            f"ide-hd,drive=extra{i},bus=ide.{2 + i}",
        ]
    if display_s == "none":
        args += ["-vga", "none", "-device", "virtio-vga,xres=1920,yres=1080", "-display", "none"]
    elif display_s in {"sdl", "gtk"}:
        args += [
            "-vga",
            "none",
            "-device",
            f"virtio-vga,xres=1920,yres=1080,blob=on",
            "-display",
            f"{display_s},zoom-to-fit=off" if display_s == "gtk" else display_s,
        ]
    elif display_s == "stdvga":
        args += ["-device", "VGA,vgamem_mb=32", "-display", "sdl"]
    else:
        raise ValueError(f"display must be none, sdl, gtk or stdvga: {display_s!r}")
    args += ["-device", "qemu-xhci", "-device", "usb-kbd", "-device", f"usb-{pointer_s}"]
    if usb_s is not None:
        args += [
            "-drive",
            f"id=usbdisk0,if=none,format=raw,file={usb_s}",
            "-device",
            "usb-storage,drive=usbdisk0",
        ]
    if nic:
        args += ["-netdev", "user,id=net0", "-device", "e1000e,netdev=net0"]
    else:
        args += ["-net", "none"]
    if audio_s != "none":
        args += ["-audiodev", f"{audio_s},id=snd0", "-device", "intel-hda", "-device", "hda-output,audiodev=snd0"]
    args += ["-accel", "kvm" if kvm else "tcg", "-smp", str(cpus)]
    if gdb_port is not None:
        args += ["-gdb", f"tcp:127.0.0.1:{gdb_port}", "-S"]
    args += ["-qmp", f"unix:{qmp_sock_s},server=on,wait=off"]
    return [*args, *extra]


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


def _serial_tail(serial: str, lines: int = 25) -> str:
    """The last `lines` lines of the guest's serial output (failure evidence:
    a boot failure without the guest's own last words is undiagnosable)."""
    stripped = serial.strip()
    if not stripped:
        return "(serial empty)"
    tail = stripped.splitlines()[-lines:]
    return "\n".join(tail)


def run_selftest() -> int:
    assert EXIT_SUITE_PASS == 1 and EXIT_SUITE_FAIL == 3
    base: dict[str, Any] = {
        "iso_path": Path("/tmp/fake.iso"),
        "ovmf_code": Path("/tmp/ovmf-code.fd"),
        "ovmf_vars": Path("/tmp/vars.fd"),
        "qmp_sock": Path("/tmp/qmp.sock"),
    }
    gate = build_qemu_args(**base, sata_disk=Path("/tmp/sata.img"), nvme_disk=Path("/tmp/nvme.img"))
    assert "memory-backend-memfd,id=mem1,size=2048M" in gate and "memory-backend=mem1" in gate
    assert "virtio-vga,xres=1920,yres=1080" in gate and "blob=on" not in gate, "headless has no blob"
    assert "id=sata0,if=none,format=qcow2,file=/tmp/sata.img,aio=io_uring,discard=unmap" in gate
    assert "ide-hd,drive=sata0,bus=ide.1" in gate
    assert "nvme,drive=nvme0,serial=EDOSNVME0" in gate
    assert "usb-mouse" in gate and "usb-tablet" not in gate, "the relative mouse is the default"
    assert "user,id=net0" in gate and "e1000e,netdev=net0" in gate
    assert "-audiodev" not in gate, "null audio for unattended gates"
    assert "isa-debug-exit,iobase=0xf4,iosize=0x04" in gate
    assert "-no-reboot" in gate and "-no-shutdown" not in gate
    assert "-qmp" in gate and "unix:/tmp/qmp.sock,server=on,wait=off" in gate
    assert "cpu_reset" in gate

    dev = build_qemu_args(
        **base,
        display="gtk",
        serial_log=Path("/tmp/serial.log"),
        audio="pipewire",
        pointer="tablet",
        aio="threads",
        sata_disk=Path("/tmp/sata.img"),
        usb_disk=Path("/tmp/usb.img"),
        extra_disks=(Path("/tmp/journal.img"),),
        gdb_port=12341,
        no_shutdown=True,
        reboot=True,
        extra=("-d", "int"),
    )
    assert "virtio-vga,xres=1920,yres=1080,blob=on" in dev
    assert dev[dev.index("-display") + 1] == "gtk,zoom-to-fit=off"
    assert "stdio,id=ser0,signal=off,logfile=/tmp/serial.log" in dev
    assert "pipewire,id=snd0" in dev and "hda-output,audiodev=snd0" in dev
    assert "usb-tablet" in dev and "usb-mouse" not in dev
    assert any("aio=threads" in a for a in dev) and "usb-storage,drive=usbdisk0" in dev
    assert "ide-hd,drive=extra0,bus=ide.2" in dev
    assert "-no-shutdown" in dev and "-no-reboot" not in dev
    assert "tcp:127.0.0.1:12341" in dev and "-S" in dev
    assert dev[-2:] == ["-d", "int"]

    tcg = build_qemu_args(**base, kvm=False)
    assert tcg[tcg.index("-accel") + 1] == "tcg" and tcg[tcg.index("-smp") + 1] == "4" and CPU_MODEL in tcg, (
        "the pinned CPU survives TCG"
    )

    bad_cases: list[dict[str, Any]] = [
        {"iso_path": Path("/tmp/evil,snapshot=off.iso")},
        {"sata_disk": Path("/tmp/evil\n.img")},
        {"serial_log": Path("/tmp/evil,id=ser9.log")},
        {"display": "none -display gtk"},
        {"pointer": "trackball"},
        {"aio": "native -x"},
        {"audio": "pipewire,id=evil"},
        {"extra": ("a\x1b",)},
    ]
    for bad in bad_cases:
        try:
            build_qemu_args(**{**base, "kvm": False, **bad})
            raise AssertionError(f"build_qemu_args accepted unsafe option: {bad}")
        except ValueError:
            pass

    with slot_lock.acquire_first_free("selftest-qemu", count=2, timeout_s=2.0) as (idx, _):
        assert idx == 0
    print("vm selftest: OK (edos profile: memfd + virtio-vga + ide.1/NVMe disks + usb-mouse + e1000e + exit-1/3 contract + flock)")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="QEMU/KVM automated boot runner (flock + QMP, edos profile).")
    parser.add_argument("--iso", help="Boot ISO path (e.g. edos-x86_64.iso).")
    parser.add_argument("--sata", help="sata-disk.img (qcow2) to attach on ide.1.")
    parser.add_argument("--nvme", help="nvme-disk.img (raw) to attach as the NVMe device.")
    parser.add_argument("--extra-disk", action="append", default=[], help="Raw scratch disk on a spare IDE port (repeatable).")
    parser.add_argument("--usb-disk", help="Raw disk to attach as usb-storage.")
    parser.add_argument("--cpus", type=int, default=4)
    parser.add_argument("--ram-mib", type=int, default=2048)
    parser.add_argument("--tcg", action="store_true", help="Force TCG fallback when /dev/kvm is unavailable.")
    parser.add_argument("--gdb", action="store_true", help="Pause for GDB on slot-derived localhost port.")
    parser.add_argument("--timeout", type=int, default=300, help="Hard boot timeout in seconds (gates self-exit sooner).")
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
    parser.add_argument("--display", default="none", choices=["none", "sdl", "gtk", "stdvga"])
    parser.add_argument("--serial-log", help="Mirror serial output into this file (run_log.txt convention).")
    parser.add_argument("--audio", default="none", help="Host audio backend (none for unattended gates).")
    parser.add_argument("--pointer", default="mouse", choices=["mouse", "tablet"])
    parser.add_argument("--aio", default="io_uring", choices=["io_uring", "threads"])
    parser.add_argument("--no-nic", action="store_true", help="Boot with -net none.")
    parser.add_argument("--no-shutdown", action="store_true", help="Pause instead of exiting when the guest powers off.")
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--selftest", action="store_true")
    args = parser.parse_args()

    if args.selftest:
        return run_selftest()
    if not args.iso:
        parser.error("--iso is required unless --selftest")

    ovmf_code, ovmf_vars_src = find_ovmf()
    qemu_bin = shutil.which("qemu-system-x86_64")
    if not args.dry_run and (ovmf_code is None or ovmf_vars_src is None):
        raise SystemExit(
            "OVMF firmware not found — run `make ovmf/ovmf-code-x86_64.fd` (fetches into ovmf/), "
            "or install edk2-ovmf; see tools/scripts/setup.py"
        )
    if not args.dry_run and qemu_bin is None:
        raise SystemExit("qemu-system-x86_64 not found — install via tools/scripts/setup.py")

    if not args.dry_run:
        if not Path(args.iso).is_file():
            raise SystemExit(f"ISO not found: {args.iso}")
        for label, p in (("sata", args.sata), ("nvme", args.nvme), ("usb", args.usb_disk)):
            if p is not None and not Path(p).is_file():
                raise SystemExit(f"disk image not found ({label}): {p}")
        for p in args.extra_disk:
            if not Path(p).is_file():
                raise SystemExit(f"disk image not found (extra): {p}")
        if args.serial_log is not None and not Path(args.serial_log).parent.is_dir():
            raise SystemExit(f"serial-log parent directory not found: {Path(args.serial_log).parent}")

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
            iso_path=Path(args.iso).resolve(),
            ovmf_code=ovmf_code or Path("/tmp/unused-ovmf.fd"),
            ovmf_vars=ovmf_vars,
            qmp_sock=qmp_sock,
            cpus=args.cpus,
            ram_mib=args.ram_mib,
            kvm=use_kvm,
            sata_disk=Path(args.sata).resolve() if args.sata else None,
            nvme_disk=Path(args.nvme).resolve() if args.nvme else None,
            extra_disks=[Path(p).resolve() for p in args.extra_disk],
            usb_disk=Path(args.usb_disk).resolve() if args.usb_disk else None,
            display=args.display,
            serial_log=Path(args.serial_log).resolve() if args.serial_log else None,
            audio=args.audio,
            pointer=args.pointer,
            aio=args.aio,
            nic=not args.no_nic,
            gdb_port=gdb_port,
            no_shutdown=args.no_shutdown,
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
            if out_tail:
                print(f"vm.py: serial tail:\n{_serial_tail(out_tail)}", file=sys.stderr)
            return 124

        elapsed = time.monotonic() - t0
        print(res.stdout)
        rc = res.returncode
        verdict = (
            "suite reported failures"
            if rc == EXIT_SUITE_FAIL
            else f"unexpected QEMU exit code {rc}"
        )
        if rc not in {0, EXIT_SUITE_PASS}:
            print(f"vm.py: {verdict} ({elapsed:.2f}s, kvm={use_kvm})", file=sys.stderr)
            print(f"vm.py: serial tail:\n{_serial_tail(res.stdout)}", file=sys.stderr)
            if res.stderr:
                print(res.stderr.strip(), file=sys.stderr)
            return rc or 1
        # QEMU's own startup failures also exit 1, so exit 1 is only believed
        # when the suite's own marker (or an explicitly requested one) shows in
        # the serial log (GNUmakefile `sched_test_status` lesson).
        if rc == EXIT_SUITE_PASS and not any(m in res.stdout for m in ("TESTS PASSED", *args.expect)):
            print(
                f"vm.py: qemu exited before the suite reported a verdict ({elapsed:.2f}s, kvm={use_kvm})",
                file=sys.stderr,
            )
            print(f"vm.py: serial tail:\n{_serial_tail(res.stdout)}", file=sys.stderr)
            return rc

        for marker in args.expect:
            if marker and marker not in res.stdout:
                print(
                    f"vm.py: expected marker {marker!r} not found ({elapsed:.2f}s, kvm={use_kvm})",
                    file=sys.stderr,
                )
                print(f"vm.py: serial tail:\n{_serial_tail(res.stdout)}", file=sys.stderr)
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
