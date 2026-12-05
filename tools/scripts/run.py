#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Boot freshly built Soliton images in QEMU/KVM: interactive, or headless with a boot check.

  python3 -I tools/scripts/run.py                          TUI: pick an image, set up the machine, boot
  python3 -I tools/scripts/run.py --profile minimal        boot the newest image of a profile
  python3 -I tools/scripts/run.py --smoke                  headless: time the boot markers, exit 0/1
  python3 -I tools/scripts/run.py --smoke --json --screenshot shot.png
  python3 -I tools/scripts/run.py --format img --cpus 2 --ram 4096 --iommu --gdb
  python3 -I tools/scripts/run.py --list                   the images under build/
  python3 -I tools/scripts/run.py --vmware                the .vmdk/.iso/.vmx bundle for a VMware machine
  python3 -I tools/scripts/run.py --selftest

QEMU/KVM is the automated target (AGENTS.md). VMware Workstation/Player is the owner's
human-interactive target, on another dev machine: `--vmware` prepares and describes the bundle
and opens it only with an explicit `--launch`; nothing is asserted there.
"""

from __future__ import annotations

import argparse
import json
import os
import select
import shlex
import shutil
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time
import zlib
from collections.abc import Callable, Sequence
from dataclasses import dataclass, field, replace
from functools import partial
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))

import lock as slot_lock
import vm
from tui import (
    A_DIM,
    A_ERR,
    A_KEY,
    A_NORMAL,
    A_OK,
    A_WARN,
    App,
    Choice,
    Field,
    Gap,
    PlainCancelled,
    PlainUI,
    Step,
    c,
    confirm,
    form,
    format_age,
    format_bytes,
    gaps_lines,
    menu,
    print_gaps,
    run_steps_live,
    viewer,
)
from tui.cli import (
    BUILD_DIR,
    REPO_ROOT,
    add_common_flags,
    dump_json,
    py_argv,
    rel,
    unattended,
    wants_tui,
)
from tui.core import KEY_ESCAPE, KEY_PGDN, KEY_PGUP
from tui.host import file_gap, kvm_gap, tool_gap

PROFILES = ("minimal", "desktop", "debug")
FORMATS = ("vvfat", "img", "iso", "vmdk")
ACCELS = ("auto", "kvm", "tcg", "hvf", "whpx", "nvmm", "xen")
DISPLAYS = (
    ("auto (gtk when there is a graphical session, else none)", "auto"),
    ("gtk", "gtk"),
    ("sdl", "sdl"),
    ("curses (text mode in this terminal)", "curses"),
    ("none (serial only)", "none"),
    ("egl-headless", "egl-headless"),
    ("dbus", "dbus"),
)
SERIALS = (
    ("mon:stdio (serial + QEMU monitor on this terminal)", "mon:stdio"),
    ("stdio (serial only)", "stdio"),
    ("null (no serial output)", "null"),
)

# The machine the T3 gate boots each profile on (verify.py `_run_t3_profile_boots`): the same
# defaults here, so a developer's boot check reproduces the gate.
PROFILE_DEFAULTS = {
    "minimal": {"cpus": 1, "ram_mib": 512, "iommu": "off"},
    "desktop": {"cpus": 2, "ram_mib": 2048, "iommu": "on"},
    "debug": {"cpus": 2, "ram_mib": 2048, "iommu": "on"},
}
DEFAULT_MARKERS = ("Soliton x86-64 kernel", "profile: {profile} |", "gop: ", "M0 ok", "M1 abi ok")
DEFAULT_FORBIDDEN = ("gop: unavailable",)
EXIT_GRACE_S = 5.0  # a qemu-exit kernel exits at once; one that halts never does
SUBTITLE = "QEMU/KVM boots the images build.py put under build/ (--help lists every option as a flag)"


@dataclass
class RunOptions:
    profile: str = "minimal"
    format: str | None = None  # None = the first image that exists for the profile
    artifact: str = ""  # explicit --vvfat/--image/--iso path (format then names its kind)
    mode: str = "boot"  # boot (interactive) | smoke (headless boot check)
    accel: str = "auto"  # auto | kvm | tcg | hvf | whpx | …
    cpus: int | None = None  # None = the profile default (PROFILE_DEFAULTS)
    ram_mib: int | None = None
    cpu: str = ""  # QEMU CPU model; empty = the accelerator's default
    machine: str = ""
    display: str = "auto"
    serial: str = "mon:stdio"
    iommu: str = "auto"  # auto | on | off
    gdb: int | None = None  # gdb stub port; 0 = 12340 + slot; None = off
    usb: bool = True
    nic: str = "none"
    disks: tuple[str, ...] = ()
    persistent: bool = False
    reboot: bool = False
    qemu_args: tuple[str, ...] = ()
    qemu: str = "qemu-system-x86_64"
    timeout: int = 60
    hold: float = 0.0  # smoke: keep the VM this long after the last marker (a kernel that halts)
    screenshot: str = ""  # smoke: PNG path; "auto" = build/logs
    expect: tuple[str, ...] = ()  # extra required serial markers
    expect_not: tuple[str, ...] = ()  # extra forbidden serial markers
    expect_markers: tuple[str, ...] | None = None  # replaces the default marker set
    slot_timeout: int = 120


@dataclass
class MarkerHit:
    marker: str
    forbidden: bool = False
    found: bool = False
    at_s: float | None = None


@dataclass
class BootResult:
    ok: bool
    state: str  # exited | halted | timeout | forbidden | cancelled | error
    accel: str
    elapsed_s: float
    exit_code: int | None
    markers: list[MarkerHit]
    serial: list[str] = field(default_factory=list)  # "<seconds>  <line>"
    screenshot: str = ""
    note: str = ""
    argv: list[str] = field(default_factory=list)
    slot: int = 0

    def missing(self) -> list[str]:
        return [h.marker for h in self.markers if not h.forbidden and not h.found]

    def doc(self) -> dict[str, Any]:
        return {
            "tool": "run",
            "mode": "smoke",
            "ok": self.ok,
            "state": self.state,
            "accel": self.accel,
            "elapsed_s": round(self.elapsed_s, 3),
            "exit_code": self.exit_code,
            "markers": [
                {
                    "marker": h.marker,
                    "forbidden": h.forbidden,
                    "found": h.found,
                    "at_s": None if h.at_s is None else round(h.at_s, 3),
                }
                for h in self.markers
            ],
            "screenshot": self.screenshot or None,
            "note": self.note,
            "slot": self.slot,
            "argv": self.argv,
        }


# ---------- QMP and screenshots ----------


class Qmp:
    """A minimal QMP client: one connection, `qmp_capabilities`, then named commands with ids."""

    def __init__(self, sock_path: Path, *, timeout: float = 3.0) -> None:
        self._sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self._sock.settimeout(timeout)
        self._sock.connect(str(sock_path))
        self._buf = b""
        self._id = 0
        self._read()  # greeting
        self.call("qmp_capabilities")

    def _read(self) -> dict[str, Any]:
        while b"\n" not in self._buf:
            chunk = self._sock.recv(65536)
            if not chunk:
                raise ConnectionError("QMP socket closed")
            self._buf += chunk
        line, _, self._buf = self._buf.partition(b"\n")
        return json.loads(line)

    def call(self, execute: str, **arguments: Any) -> dict[str, Any]:
        self._id += 1
        message: dict[str, Any] = {"execute": execute, "id": self._id}
        if arguments:
            message["arguments"] = arguments
        self._sock.sendall(json.dumps(message).encode("utf-8") + b"\n")
        while True:  # events may arrive ahead of the reply; the id tells them apart
            reply = self._read()
            if reply.get("id") == self._id:
                return reply

    def close(self) -> None:
        self._sock.close()


def encode_png(width: int, height: int, rgb: bytes) -> bytes:
    """RGB8 → PNG (no filter rows, zlib level 6): stdlib only, no Pillow on the host."""
    if len(rgb) != width * height * 3:
        raise ValueError(f"RGB buffer is {len(rgb)} bytes, expected {width * height * 3}")

    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    stride = width * 3
    raw = b"".join(b"\x00" + rgb[y * stride : (y + 1) * stride] for y in range(height))
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b"")


def ppm_to_png(data: bytes) -> bytes:
    """QEMU `screendump` writes binary PPM (P6): `P6 <w> <h> <maxval> <one whitespace> <RGB>`."""
    tokens: list[bytes] = []
    pos = 0
    while len(tokens) < 4:
        while pos < len(data) and data[pos : pos + 1].isspace():
            pos += 1
        if data[pos : pos + 1] == b"#":  # a comment runs to the end of its line
            pos = data.index(b"\n", pos) + 1
            continue
        end = pos
        while end < len(data) and not data[end : end + 1].isspace():
            end += 1
        tokens.append(data[pos:end])
        pos = end
    if tokens[0] != b"P6" or tokens[3] not in (b"255",):
        raise ValueError(f"unsupported PPM header: {b' '.join(tokens)!r}")
    pos += 1  # the single whitespace after maxval
    width, height = int(tokens[1]), int(tokens[2])
    return encode_png(width, height, data[pos : pos + width * height * 3])


def take_screenshot(qmp_sock: Path | None, png: Path) -> bool:
    """`screendump` through QMP, converted to PNG. False when the VM is already gone."""
    if qmp_sock is None:
        return False
    qmp: Qmp | None = None
    try:
        qmp = Qmp(qmp_sock)
        ppm = png.with_suffix(".ppm")
        reply = qmp.call("screendump", filename=str(ppm))
        if "error" in reply:
            return False
        png.write_bytes(ppm_to_png(ppm.read_bytes()))
        ppm.unlink(missing_ok=True)
        return True
    except (OSError, ValueError, ConnectionError):
        return False
    finally:
        if qmp is not None:
            qmp.close()


# ---------- the boot engine ----------


def boot(
    argv: Sequence[str],
    opts: RunOptions,
    *,
    markers: Sequence[str],
    forbidden: Sequence[str],
    qmp_sock: Path | None,
    on_line: Callable[[str], None] | None = None,
    on_poll: Callable[[], str | None] | None = None,
    screenshot: Path | None = None,
) -> BootResult:
    """Boot once, headless: serial with timestamps, marker times, a screenshot, a clean stop.

    The guest's serial output is QEMU's stdout. `exited` means the guest ended the VM itself
    (isa-debug-exit on a qemu-exit kernel); `halted` means every marker arrived and the VM was
    still up, i.e. a kernel built without qemu-exit — stopped here, and a pass.
    """
    t0 = time.monotonic()
    hits = [MarkerHit(m) for m in markers] + [MarkerHit(m, forbidden=True) for m in forbidden]
    serial: list[str] = []
    proc = subprocess.Popen(
        list(argv),
        cwd=REPO_ROOT,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        start_new_session=True,
    )
    assert proc.stdout is not None
    fd = proc.stdout.fileno()
    os.set_blocking(fd, False)
    buf = bytearray()
    last_hit = t0
    state = "timeout"
    exit_code: int | None = None
    shot = ""
    deadline = t0 + opts.timeout
    eof = False
    try:
        while True:
            now = time.monotonic()
            if select.select([fd], [], [], 0.05)[0]:
                try:
                    chunk = os.read(fd, 65536)
                except BlockingIOError:
                    chunk = None  # readable a moment ago, empty now: not end-of-file
                if chunk:
                    buf += chunk
                elif chunk == b"":
                    eof = True
            while b"\n" in buf:
                raw, _, rest = buf.partition(b"\n")
                buf = bytearray(rest)
                text = raw.decode("utf-8", errors="replace").rstrip("\r")
                stamp = time.monotonic() - t0
                serial.append(f"{stamp:7.3f}  {text}")
                if on_line is not None:
                    on_line(text)
                for hit in hits:
                    if not hit.found and hit.marker in text:
                        hit.found, hit.at_s = True, stamp
                        if not hit.forbidden:
                            last_hit = time.monotonic()
            now = time.monotonic()
            complete = all(h.found for h in hits if not h.forbidden)
            if any(h.found for h in hits if h.forbidden):
                state = "forbidden"
            elif eof:
                state = "exited"
            elif (
                complete
                and opts.hold > 0
                and now - last_hit >= opts.hold
                or complete
                and opts.hold <= 0
                and now - last_hit >= EXIT_GRACE_S
            ):
                state = "halted"
            elif now >= deadline:
                state = "halted" if complete else "timeout"
            elif on_poll is not None and on_poll() == "cancel":
                state = "cancelled"
            else:
                continue
            break
        if state != "exited" and screenshot is not None and take_screenshot(qmp_sock, screenshot):
            shot = str(screenshot)
        if state != "exited":
            _stop(proc, qmp_sock)
        exit_code = proc.wait(timeout=10)
    finally:
        if proc.poll() is None:
            _stop(proc, None)
    elapsed = time.monotonic() - t0
    bad = [h.marker for h in hits if h.forbidden and h.found]
    missing = [h.marker for h in hits if not h.forbidden and not h.found]
    note = ""
    ok = state == "halted" and not bad
    if state == "exited":
        ok = exit_code in (0, vm.EXIT_DEBUG_SUCCESS) and not bad
        if exit_code == vm.EXIT_DEBUG_FAILURE:
            note = "the guest reported a boot failure through isa-debug-exit (0x11)"
        elif exit_code not in (0, vm.EXIT_DEBUG_SUCCESS):
            note = f"QEMU exited with code {exit_code}"
    elif state == "halted":
        note = "halted after the last marker (a kernel built without --qemu-exit): stopped by run.py"
    elif state == "timeout":
        note = f"timeout after {opts.timeout} s"
        if not serial:
            # Distinguish a wedged host boot from a failing guest: OVMF prints its console
            # init within moments of starting, so silence means the guest never really ran
            # (seen on this host after the 2026-12-04 QEMU/OVMF upgrades: an intermittent
            # early-DXE stall — re-run; if it repeats, check host load and KVM health).
            note += (
                "; QEMU produced no serial output at all — the boot stalled before the guest "
                "started (host/OVMF-level, not a kernel failure): re-run, and if it repeats check host load / KVM"
            )
    elif state == "forbidden":
        note = "a forbidden marker appeared"
    elif state == "cancelled":
        note = "cancelled"
    if bad:
        note = (note + "; " if note else "") + "forbidden marker: " + ", ".join(repr(m) for m in bad)
    if missing and state != "cancelled":
        note = (note + "; " if note else "") + "missing: " + ", ".join(repr(m) for m in missing)
    return BootResult(ok, state, "", elapsed, exit_code, hits, serial, shot, note, list(argv))


def _stop(proc: subprocess.Popen[bytes], qmp_sock: Path | None) -> None:
    """End the VM: QMP `quit` when the socket answers, else SIGTERM, then SIGKILL to the whole group."""
    if proc.poll() is not None:
        return
    if qmp_sock is not None:
        try:
            qmp = Qmp(qmp_sock, timeout=2.0)
            qmp.call("quit")
            qmp.close()
            proc.wait(timeout=5)  # a clean QEMU shutdown flushes its logs
            return
        except (OSError, ValueError, ConnectionError, subprocess.TimeoutExpired):
            pass
    for sig in (signal.SIGTERM, signal.SIGKILL):
        try:
            os.killpg(proc.pid, sig)
        except OSError:
            break
        try:
            proc.wait(timeout=3)
            return
        except subprocess.TimeoutExpired:
            continue


# ---------- artifacts ----------


def artifact_path(profile: str, fmt: str) -> Path:
    return BUILD_DIR / "images" / (f"soliton-{profile}-vvfat" if fmt == "vvfat" else f"soliton-{profile}.{fmt}")


def artifact_kind(path: Path) -> str | None:
    """vvfat | img | iso | vmdk for an explicit path, by what it is."""
    if path.is_dir() and path.name.endswith("-vvfat"):
        return "vvfat"
    return path.suffix.lstrip(".") if path.suffix.lstrip(".") in ("img", "iso", "vmdk") else None


def find_artifact(profile: str, fmt: str | None = None) -> tuple[Path, str] | None:
    """The profile's image: the asked format, else the first one on disk (boot dir, disk, ISO)."""
    order = (fmt,) if fmt else ("vvfat", "img", "iso")
    for kind in order:
        path = artifact_path(profile, kind)
        if path.is_dir() if kind == "vvfat" else path.is_file():
            return path, kind
    return None


def artifacts() -> list[dict[str, Any]]:
    """Every bootable image under build/, newest first, with the kernel ELF it was built from."""
    found: list[dict[str, Any]] = []
    for profile in PROFILES:
        elf_newer = 0.0
        for elf in sorted((BUILD_DIR / "kernel").glob(f"soliton-{profile}*.elf")):
            elf_newer = max(elf_newer, elf.stat().st_mtime)
        for fmt in FORMATS:
            hit = find_artifact(profile, fmt)
            if hit is None:
                continue
            path, _kind = hit
            st = path.stat()
            if fmt == "vvfat":
                size = sum(p.stat().st_size for p in path.rglob("*") if p.is_file())
                stamp = max((p.stat().st_mtime for p in path.rglob("*") if p.is_file()), default=st.st_mtime)
            else:
                size, stamp = st.st_size, st.st_mtime
            found.append(
                {
                    "profile": profile,
                    "format": fmt,
                    "path": rel(path),
                    "bytes": size,
                    "size": format_bytes(size),
                    "age": format_age(stamp),
                    "mtime": stamp,
                    "stale": stamp + 1.0 < elf_newer,
                }
            )
    return sorted(found, key=lambda row: -row["mtime"])


def no_image_lines(profile: str) -> list[tuple[str, str]]:
    """What to do when there is nothing to boot (owner rule: a warning comes with the solution)."""
    return [
        (f"  ! No bootable image for profile `{profile}` under {rel(BUILD_DIR / 'images')}.", A_WARN),
        ("", A_NORMAL),
        ("  Build one:", A_NORMAL),
        ("    python3 -I tools/scripts/build.py --preset qemu      kernel + QEMU boot dir", A_KEY),
        ("    python3 -I tools/scripts/build.py --list             presets and what is on disk", A_KEY),
    ]


class PlanError(Exception):
    """The boot cannot be set up; `gaps` say why, with the fix."""


@dataclass
class Plan:
    argv: list[str]
    accel: str
    notes: list[str]
    gdb_port: int | None
    qmp_sock: Path
    artifact: Path
    fmt: str
    temp_dir: Path | None = None  # set when boot_plan created the dir; cleanup() removes it

    def cleanup(self) -> None:
        """Remove the per-boot temp dir (OVMF vars copy, QMP socket) once nothing needs it."""
        if self.temp_dir is not None:
            shutil.rmtree(self.temp_dir, ignore_errors=True)
            self.temp_dir = None


# ---------- plan ----------


def resolve_accel(requested: str) -> tuple[str, Gap | None]:
    """(accelerator, why KVM is not used when it was the point)."""
    if requested != "auto":
        return requested, kvm_gap("KVM boots") if requested == "kvm" else None
    if sys.platform == "darwin":
        return "hvf", None
    if sys.platform == "win32":
        return "whpx", None
    if os.access("/dev/kvm", os.R_OK | os.W_OK):
        return "kvm", None
    return "tcg", kvm_gap("hardware-accelerated QEMU boots") or None


def resolve_display(requested: str) -> tuple[str, str]:
    """(display, note). auto = a window when a graphical session exists, else serial only."""
    if requested != "auto":
        return requested, ""
    if sys.platform == "darwin":
        return "cocoa", ""
    if os.environ.get("DISPLAY") or os.environ.get("WAYLAND_DISPLAY"):
        return "gtk", ""
    return "none", "no graphical session (DISPLAY/WAYLAND_DISPLAY unset): serial only — Ctrl-A X quits QEMU"


def machine_of(opts: RunOptions) -> dict[str, Any]:
    """Effective cpus/ram/iommu: the profile's T3 machine unless the option says otherwise."""
    defaults = PROFILE_DEFAULTS[opts.profile]
    return {
        "cpus": opts.cpus or defaults["cpus"],
        "ram_mib": opts.ram_mib or defaults["ram_mib"],
        "iommu": defaults["iommu"] == "on" if opts.iommu == "auto" else opts.iommu == "on",
    }


def compose(
    opts: RunOptions, artifact: Path, fmt: str, *, slot: int, td: Path, accel: str, display: str, serial: str
) -> Plan:
    """The QEMU command line for one boot, with the notes a human needs before pressing Enter."""
    ovmf_code, ovmf_vars_src = vm.find_ovmf()
    if ovmf_code is None or ovmf_vars_src is None:
        raise PlanError("OVMF firmware not found")
    qmp_sock = td / f"qmp-{slot}.sock"
    ovmf_vars = td / f"OVMF_VARS-{slot}.fd"
    shutil.copy2(ovmf_vars_src, ovmf_vars)
    machine = machine_of(opts)
    gdb_port = (opts.gdb if opts.gdb else 12340 + slot) if opts.gdb is not None else None
    notes: list[str] = []
    if accel not in ("kvm", "hvf", "whpx", "nvmm"):
        notes.append("no hardware acceleration: TCG emulation boots much slower than KVM")
    if opts.cpus is None and opts.ram_mib is None:
        notes.append(
            f"{opts.profile} machine (the T3 configuration): {machine['cpus']} vCPU, {machine['ram_mib']} MiB"
            + (", intel-iommu" if machine["iommu"] else "")
        )
    if gdb_port is not None:
        elf = BUILD_DIR / "kernel" / f"soliton-{opts.profile}.elf"
        notes.append(
            f"gdb stub waits on tcp:127.0.0.1:{gdb_port} (slot {slot}): gdb {rel(elf)} -ex 'target remote :{gdb_port}'"
        )
    extra: list[str] = []
    for disk in opts.disks:
        path = Path(disk).resolve()
        vm.validate_qemu_path("disk", path)
        extra += ["-drive", f"file={path},format=raw,if=virtio,{'' if opts.persistent else 'snapshot=on'}"]
    extra += list(opts.qemu_args)
    args = vm.build_qemu_args(
        image_path=artifact if fmt in ("img", "vmdk") else None,
        vvfat_dir=artifact if fmt == "vvfat" else None,
        iso_path=artifact if fmt == "iso" else None,
        ovmf_code=ovmf_code,
        ovmf_vars=ovmf_vars,
        qmp_sock=qmp_sock,
        cpus=machine["cpus"],
        ram_mib=machine["ram_mib"],
        kvm=accel == "kvm",
        iommu=machine["iommu"],
        gdb_port=gdb_port,
        display=display,
        serial=serial,
        accel=accel,
        cpu_model=opts.cpu or None,
        machine=opts.machine or None,
        disk_format="vmdk" if fmt == "vmdk" else "raw",
        persistent=opts.persistent,
        usb=opts.usb,
        nic=opts.nic,
        reboot=opts.reboot,
        extra=extra,
    )
    return Plan([opts.qemu, *args], accel, notes, gdb_port, qmp_sock, artifact, fmt)


def run_gaps(opts: RunOptions) -> list[Gap]:
    """What the host lacks for this boot; each gap carries its install command and solution."""
    found: list[Gap] = []
    for gap in (tool_gap(opts.qemu, "QEMU boots"), file_gap("ovmf", "UEFI boot")):
        if gap is not None:
            found.append(gap)
    return found


def markers_for(opts: RunOptions) -> tuple[list[str], list[str]]:
    """(required, forbidden) serial markers: the T3 set for the profile unless `--markers` says else."""
    if opts.expect_markers is not None:
        required = list(opts.expect_markers)
    else:
        required = [m.format(profile=opts.profile) for m in DEFAULT_MARKERS]
    forbidden = list(DEFAULT_FORBIDDEN) + list(opts.expect_not)
    return required + [m for m in opts.expect if m not in required], forbidden


def validate(opts: RunOptions) -> list[str]:
    problems: list[str] = []
    if opts.profile not in PROFILES:
        problems.append(f"unknown profile {opts.profile!r}; expected one of: {', '.join(PROFILES)}")
    if opts.accel not in ACCELS:
        problems.append(f"unknown accelerator {opts.accel!r}; expected one of: {', '.join(ACCELS)}")
    if opts.format is not None and opts.format not in FORMATS:
        problems.append(f"unknown format {opts.format!r}; expected one of: {', '.join(FORMATS)}")
    if opts.iommu not in ("auto", "on", "off"):
        problems.append(f"--iommu takes auto, on or off (got {opts.iommu!r})")
    if opts.timeout <= 0 or opts.hold < 0:
        problems.append("--timeout must be positive and --hold must be zero or more")
    for value, name in (
        (opts.cpu, "--cpu"),
        (opts.machine, "--machine"),
        (opts.display, "--display"),
        (opts.serial, "--serial"),
        (opts.nic, "--nic"),
    ):
        if name == "--display" and value == "auto":
            continue
        if value and any(ch.isspace() or ord(ch) < 0x20 or ord(ch) == 0x7F for ch in value):
            problems.append(f"{name} takes one word without whitespace (got {value!r})")
    return problems


def screenshot_path(opts: RunOptions) -> Path | None:
    if not opts.screenshot:
        return None
    if opts.screenshot != "auto":
        return Path(opts.screenshot)
    return BUILD_DIR / "logs" / time.strftime(f"boot-{opts.profile}-%Y%m%d-%H%M%S.png")


# ---------- running ----------


def run_smoke(
    opts: RunOptions,
    *,
    on_line: Callable[[str], None] | None = None,
    on_poll: Callable[[], str | None] | None = None,
    engine: Callable[..., BootResult] | None = None,
) -> BootResult:
    """Headless boot check: acquires a QEMU slot, composes the VM, runs the engine, reports."""
    artifact, fmt = resolve_artifact(opts)
    gaps = run_gaps(opts)
    if gaps:
        raise PlanError("; ".join(gap.short for gap in gaps))
    accel, gap = resolve_accel(opts.accel)
    if gap is not None:
        raise PlanError(gap.short)
    display, _note = resolve_display(opts.display)
    serial = "stdio" if opts.serial.startswith("mon:") else opts.serial
    shot = screenshot_path(opts)
    if shot is not None:
        shot.parent.mkdir(parents=True, exist_ok=True)
    with (
        slot_lock.acquire_first_free("qemu", count=4, timeout_s=opts.slot_timeout) as (slot, _),
        tempfile.TemporaryDirectory(prefix=f"soliton-run-{slot}-") as td,
    ):
        plan = compose(opts, artifact, fmt, slot=slot, td=Path(td), accel=accel, display=display, serial=serial)
        required, forbidden = markers_for(opts)
        result = (engine or boot)(
            plan.argv,
            opts,
            markers=required,
            forbidden=forbidden,
            qmp_sock=plan.qmp_sock,
            on_line=on_line,
            on_poll=on_poll,
            screenshot=shot,
        )
    result.accel = accel
    result.slot = slot
    result.note = "; ".join([*plan.notes, result.note])
    return result


def resolve_artifact(opts: RunOptions) -> tuple[Path, str]:
    """The image to boot: the explicit path, else the profile's image in the asked or any format."""
    if opts.artifact:
        path = Path(opts.artifact).resolve()
        kind = artifact_kind(path)
        if kind is None or not path.exists():
            raise PlanError(f"{opts.artifact} is not a bootable image (a *-vvfat directory, .img, .iso or .vmdk)")
        return path, kind
    hit = find_artifact(opts.profile, opts.format)
    if hit is None:
        raise PlanError(f"no bootable image for profile `{opts.profile}` under {rel(BUILD_DIR / 'images')}")
    return hit


def run_boot(opts: RunOptions, plan: Plan, out: Callable[[str], None] = print) -> int:
    """Hand the terminal to QEMU. curses is closed between dialogs, so QEMU gets it clean."""
    for note in plan.notes:
        out(c(A_DIM, f"  {note}"))
    out(c(A_DIM, "$ " + " ".join(plan.argv)))
    if plan.argv[plan.argv.index("-serial") + 1].startswith("mon:"):
        out(c(A_DIM, "Ctrl-A X quits QEMU · Ctrl-A C switches between the serial console and the QEMU monitor"))
    out("")
    sys.stdout.flush()
    try:
        code = subprocess.run(plan.argv, cwd=REPO_ROOT, check=False).returncode
    finally:
        plan.cleanup()  # QEMU has exited; the vars copy and socket are dead weight
    if code in (0, vm.EXIT_DEBUG_SUCCESS):
        out(c(A_OK, "the guest ended the session itself (isa-debug-exit success)"))
        return 0
    if code == vm.EXIT_DEBUG_FAILURE:
        out(c(A_ERR, "the guest reported a boot failure through isa-debug-exit (0x11)"))
        return 1
    return code


def boot_plan(opts: RunOptions, *, slot: int = 0, td: Path | None = None) -> Plan:
    """Compose the VM for an interactive boot (no slot lock here: the session owns the terminal)."""
    artifact, fmt = resolve_artifact(opts)
    accel, _gap = resolve_accel(opts.accel)
    display, note = resolve_display(opts.display)
    notes = [note] if note else []
    tmp = td or Path(tempfile.mkdtemp(prefix="soliton-run-boot-"))
    plan = compose(opts, artifact, fmt, slot=slot, td=tmp, accel=accel, display=display, serial=opts.serial)
    plan.temp_dir = None if td is not None else tmp  # a caller-supplied dir belongs to the caller
    plan.notes[:0] = notes
    return plan


def interactive_gaps(opts: RunOptions) -> list[Gap]:
    """Hard and soft gaps of an interactive boot: missing tools are hard, missing KVM is a warning."""
    gaps = run_gaps(opts)
    if opts.accel == "kvm":
        gap = resolve_accel("kvm")[1]
        if gap is not None:
            gaps.append(replace(gap, fallback=""))
    return gaps


def soft_gaps(opts: RunOptions) -> list[Gap]:
    if opts.accel != "auto":
        return []
    gap = resolve_accel("auto")[1]
    return [gap] if gap is not None else []


def plan_lines_of(plan: Plan, opts: RunOptions) -> list[tuple[str, str]]:
    machine = machine_of(opts)
    out: list[tuple[str, str]] = [
        (f"  image   : {rel(plan.artifact)}  ({plan.fmt}, profile {opts.profile})", A_NORMAL),
        (
            f"  machine : {machine['cpus']} vCPU · {machine['ram_mib']} MiB · {plan.accel}"
            + (" · intel-iommu" if machine["iommu"] else "")
            + (f" · gdb :{plan.gdb_port}" if plan.gdb_port is not None else ""),
            A_NORMAL,
        ),
        ("", A_NORMAL),
    ]
    for note in plan.notes:
        out.append((f"  note    : {note}", A_DIM))
    out.append(("  $ " + " ".join(plan.argv), A_KEY))
    return out


def result_lines_of(result: BootResult) -> list[tuple[str, str]]:
    verdict = "PASS" if result.ok else "FAIL"
    out: list[tuple[str, str]] = [
        (
            f"  Boot check — {verdict}  ({result.state}, {result.elapsed_s:.2f} s, {result.accel}, slot {result.slot})",
            A_OK if result.ok else A_ERR,
        )
    ]
    for hit in result.markers:
        if hit.forbidden:
            mark, at = "FORBID", "found" if hit.found else "absent"
            attr = A_ERR if hit.found else A_DIM
        else:
            mark, at = ("  ✓  ", f"{hit.at_s:6.3f} s") if hit.found else ("  ✗  ", "missing")
            attr = A_OK if hit.found else A_ERR
        out.append((f"  {mark}  {hit.marker:<40} {at}", attr))
    if result.note:
        out.append((f"  {result.note}", A_WARN))
    if result.screenshot:
        out.append((f"  screenshot: {rel(Path(result.screenshot))}", A_KEY))
    return out


def smoke_plain(
    opts: RunOptions, *, out: Callable[[str], None] = print, engine: Callable[..., BootResult] | None = None
) -> int:
    try:
        result = run_smoke(
            opts,
            on_line=lambda line: out(c(A_DIM, f"  | {line}")),
            engine=engine,
        )
    except (PlanError, TimeoutError) as exc:
        out(c(A_ERR, f"run.py: {exc}"))
        return 2
    out("")
    for text, attr in result_lines_of(result):
        out(c(attr, text))
    return 0 if result.ok else 1


def vmware_handoff(opts: RunOptions, *, launch: bool, out: Callable[[str], None] = print) -> int:
    """Describe (and only on request open) the VMware bundle. Never asserts anything there."""
    names = ("vmdk", "iso", "vmx")
    paths = [artifact_path(opts.profile, kind) for kind in names]
    missing = [p for p in paths if not p.is_file()]
    if missing:
        out(
            c(
                A_ERR,
                f"  ✗ VMware bundle for profile `{opts.profile}` is incomplete: missing {', '.join(rel(p) for p in missing)}",
            )
        )
        out(
            c(
                A_KEY,
                "  Build it:  python3 -I tools/scripts/build.py --preset vmware"
                + (f" --profile {opts.profile}" if opts.profile != "minimal" else ""),
            )
        )
        return 2
    out(c(A_KEY + "+bold", f"VMware Workstation/Player bundle — profile {opts.profile}"))
    out("  Copy these three files to the dev machine that has VMware (keep them together):")
    for p in paths:
        out(f"    {rel(p)}  ({format_bytes(p.stat().st_size)})")
    out(
        c(
            A_DIM,
            f"  Open soliton-{opts.profile}.vmx there: UEFI firmware, 4 vCPU, 4096 MiB, e1000e, SATA disk + CD, USB;",
        )
    )
    out(c(A_DIM, "  the serial console is written to serial.log next to the .vmx."))
    out(c(A_DIM, "  VMware is never driven from here — those tests are human-interactive (AGENTS.md)."))
    if not launch:
        return 0
    binary = shutil.which("vmware") or shutil.which("vmplayer")
    if binary is None:
        gap = tool_gap("vmware", "opening the bundle in VMware")
        if gap is not None:
            for text, attr in gaps_lines([gap], heading="Cannot open the bundle"):
                out(c(attr, text) if attr != A_NORMAL else text)
        return 2
    out(f"  opening {rel(paths[2])} in {Path(binary).name} — the test itself is yours to run by hand.")
    return subprocess.run([binary, str(paths[2])], cwd=paths[2].parent, check=False).returncode


def list_output(args: argparse.Namespace) -> int:
    rows = artifacts()
    if args.json:
        dump_json({"tool": "run --list", "artifacts": rows})
        return 0
    from tui import render_table

    if rows:
        print("Bootable images under build/:")
        table_rows = [
            [
                r["profile"],
                r["format"],
                r["size"],
                r["age"],
                "older than its kernel ELF — rebuild" if r["stale"] else "",
            ]
            for r in rows
        ]
        print("\n".join(render_table(["Profile", "Image", "Size", "Age", ""], table_rows, aligns="<<>>", indent=2)))
    else:
        for text, attr in no_image_lines("minimal"):
            print(c(attr, text) if attr != A_NORMAL else text)
    print()
    print("Boot one:  python3 -I tools/scripts/run.py --profile <minimal|desktop|debug> [--format vvfat|img|iso|vmdk]")
    print("          python3 -I tools/scripts/run.py --smoke --profile minimal      headless boot check")
    return 0


# ---------- options form ----------

FORMAT_NAMES = {"vvfat": "QEMU boot dir", "img": "GPT disk image", "vmdk": "VMware disk", "iso": "UEFI ISO"}


def make_fields(opts: RunOptions) -> list[Field]:
    return [
        Field(
            "profile",
            "Profile",
            "choice",
            opts.profile,
            choices=[(p, p) for p in PROFILES],
            help="whose images are listed and booted",
        ),
        Field(
            "mode",
            "Mode",
            "choice",
            opts.mode,
            choices=[("boot (interactive QEMU)", "boot"), ("smoke (headless boot check, exit 0/1)", "smoke")],
            help="boot: QEMU takes the terminal or opens a window.\nsmoke: headless, the boot markers are timed, a clean stop, exit 0/1.",
        ),
        Field(
            "format",
            "Image",
            "choice",
            opts.format or "auto",
            choices=[
                ("auto (first one on disk)", "auto"),
                ("QEMU boot dir (vvfat)", "vvfat"),
                ("GPT disk (.img)", "img"),
                ("UEFI ISO (.iso)", "iso"),
                ("VMware disk (.vmdk)", "vmdk"),
            ],
            help="what build.py put under build/images for the profile",
        ),
        Field(
            "accel",
            "Accelerator",
            "choice",
            opts.accel,
            choices=[
                ("auto (KVM when /dev/kvm is usable)", "auto"),
                ("kvm", "kvm"),
                ("tcg (emulation)", "tcg"),
                ("hvf (macOS)", "hvf"),
                ("whpx (Windows)", "whpx"),
            ],
            help="auto falls back to TCG and prints how to get KVM",
        ),
        Field(
            "cpus",
            "vCPUs",
            "int",
            opts.cpus or 0,
            minimum=0,
            maximum=1024,
            help="0 = the profile's T3 default (minimal 1, desktop/debug 2)",
        ),
        Field(
            "ram_mib",
            "Memory (MiB)",
            "int",
            opts.ram_mib or 0,
            minimum=0,
            maximum=1_048_576,
            step=256,
            help="0 = the profile's T3 default (minimal 512, desktop/debug 2048)",
        ),
        Field(
            "iommu",
            "intel-iommu",
            "choice",
            opts.iommu,
            choices=[("auto (profile default)", "auto"), ("on", "on"), ("off", "off")],
        ),
        Field("display", "Display", "choice", opts.display, choices=list(DISPLAYS)),
        Field("serial", "Serial", "choice", opts.serial, choices=list(SERIALS)),
        Field(
            "gdb",
            "gdb stub",
            "choice",
            "off" if opts.gdb is None else str(opts.gdb),
            choices=[("off", "off"), ("on (waits for gdb on the slot port)", "0")],
            help="freezes the VM at reset until gdb attaches; the plan shows the gdb command",
        ),
        Field("usb", "USB keyboard + tablet", "bool", opts.usb),
        Field(
            "nic",
            "Network (-nic)",
            "text",
            opts.nic,
            placeholder="none",
            help="none, or a QEMU -nic string such as user,model=e1000e",
        ),
        Field(
            "disks",
            "Extra disks",
            "text",
            " ".join(opts.disks),
            placeholder="(none)",
            help="space-separated raw images, attached as virtio disks",
        ),
        Field(
            "persistent",
            "Write to disks",
            "bool",
            opts.persistent,
            help="off: every disk boots as a snapshot, the image files are never changed",
        ),
        Field(
            "qemu_args",
            "Extra QEMU args",
            "text",
            " ".join(opts.qemu_args),
            placeholder="(none)",
            help="appended verbatim, e.g. -d int -D qemu.log",
        ),
        Field("timeout", "Timeout (s)", "int", opts.timeout, minimum=1, maximum=3600),
        Field(
            "hold",
            "Hold after last marker (s)",
            "int",
            int(opts.hold),
            minimum=0,
            maximum=600,
            help="smoke: keep the VM up this long after the last marker, then screenshot and stop.\n"
            "Use it for a kernel built without --qemu-exit (it halts instead of exiting).",
        ),
        Field(
            "screenshot",
            "Screenshot (smoke)",
            "bool",
            bool(opts.screenshot),
            help="save the framebuffer as PNG under build/logs when the VM is stopped",
        ),
    ]


def options_from_fields(fields: Sequence[Field], base: RunOptions) -> RunOptions:
    v = {f.key: f.value for f in fields}

    def text(key: str, fallback: str) -> str:
        value = str(v.get(key, "")).strip()
        return value or fallback

    return replace(
        base,
        profile=str(v["profile"]),
        mode=str(v["mode"]),
        format=None if v["format"] == "auto" else str(v["format"]),
        accel=str(v["accel"]),
        cpus=int(v["cpus"]) or None,
        ram_mib=int(v["ram_mib"]) or None,
        iommu=str(v["iommu"]),
        display=str(v["display"]),
        serial=str(v["serial"]),
        gdb=None if v["gdb"] == "off" else int(v["gdb"] or 0),
        usb=bool(v["usb"]),
        nic=text("nic", "none"),
        disks=tuple(str(v["disks"]).split()),
        persistent=bool(v["persistent"]),
        qemu_args=tuple(shlex.split(str(v["qemu_args"]))),
        timeout=int(v["timeout"]),
        hold=float(v["hold"]),
        screenshot="auto" if v["screenshot"] else "",
    )


def preview(fields: Sequence[Field]) -> str:
    opts = options_from_fields(fields, RunOptions())
    if opts.profile not in PROFILE_DEFAULTS:
        return opts.profile
    hit = find_artifact(opts.profile, opts.format)
    machine = machine_of(opts)
    image = f"{FORMAT_NAMES.get(hit[1], hit[1])} · {rel(hit[0])}" if hit else "no image on disk for this profile"
    machine_line = f"{machine['cpus']} vCPU · {machine['ram_mib']} MiB · {opts.accel}"
    machine_line += (" · intel-iommu" if machine["iommu"] else "") + (" · gdb" if opts.gdb is not None else "")
    last = "boot check: " + ", ".join(markers_for(opts)[0]) if opts.mode == "smoke" else "interactive boot"
    return f"{image}\n{machine_line}\n{last}"


# ---------- TUI ----------


def artifact_choices() -> list[Choice]:
    """The images on disk as menu rows; one older than its kernel ELF says so."""
    choices: list[Choice] = []
    for row in artifacts():
        stale = row["stale"]
        choices.append(
            Choice(
                f"{row['profile']}/{row['format']}",
                f"{row['profile']} · {FORMAT_NAMES[row['format']]}",
                hint=f"{row['size']} · {row['age']}" + (" · stale" if stale else ""),
                badge="warn" if stale else "ok",
                detail=f"{row['path']}\n{row['size']}, built {row['age']}"
                + ("\nolder than a kernel ELF in build/kernel: rebuild the image" if stale else ""),
            )
        )
    return choices


def live_window(
    cv: Any,
    *,
    lines: list[str],
    seen: set[str],
    required: Sequence[str],
    done: threading.Event,
    cancel: threading.Event,
    title: str,
) -> None:
    """Serial tail on the left, the marker checklist on the right, until the engine is done."""
    from tui import A_TITLE

    scroll = 0
    cv.set_timeout(100)
    while True:
        cv.clear()
        cv.fill(0, " " + title, A_TITLE)
        left_w = max(30, (cv.width - 4) * 5 // 9)
        right_x = left_w + 2
        right_w = cv.width - right_x - 1
        rows = cv.height - 4
        cv.box(1, 1, rows, left_w, "serial")
        cv.box(1, right_x, rows, right_w, "boot markers")
        capacity = rows - 2
        start = max(0, min(len(lines) - capacity - scroll, len(lines) - 1))
        for row_i, line in enumerate(lines[start : start + capacity]):
            cv.put(2 + row_i, 3, line, left_w - 5)
        for i, marker in enumerate(required):
            hit = marker in seen
            cv.put(2 + i, right_x + 2, ("✓ " if hit else "· ") + marker, right_w - 4, A_OK if hit else A_DIM)
        state = "done" if done.is_set() else "running"
        more = f" · {start} lines above" if start > 0 else ""
        cv.fill(cv.height - 1, f" {state} · {len(lines)} lines{more} · q cancels · PgUp/PgDn scroll", A_DIM)
        cv.refresh()
        if done.is_set():
            cv.set_timeout(400)  # let the last lines be seen before the result dialog takes the screen
            cv.getch()
            return
        key = cv.getch()
        if key in (ord("q"), ord("Q"), 3, KEY_ESCAPE):
            cancel.set()
            done.wait(20.0)
            return
        if key == KEY_PGUP:
            scroll += capacity
        elif key == KEY_PGDN:
            scroll = max(0, scroll - capacity)


BOOT_RESULT_BUTTONS: tuple[tuple[str, str], ...] = (
    ("log", "Serial log"),
    ("again", "Again"),
    ("options", "Options"),
    ("images", "Images"),
    ("quit", "Quit"),
)


def _smoke_once(app: Any, opts: RunOptions, engine: Callable[..., BootResult]) -> BootResult | str:
    """One boot check in a worker thread behind the live window. A str is the dialog's way out."""
    lines: list[str] = []
    seen: set[str] = set()
    done = threading.Event()
    cancel = threading.Event()
    box: dict[str, Any] = {}
    required, _forbidden = markers_for(opts)

    def note(line: str) -> None:
        lines.append(line)
        seen.update(m for m in required if m in line)

    def worker() -> None:
        try:
            box["result"] = run_smoke(
                opts,
                on_line=note,
                on_poll=lambda: "cancel" if cancel.is_set() else None,
                engine=engine,
            )
        except (PlanError, TimeoutError, OSError) as exc:
            box["error"] = str(exc)
        finally:
            done.set()

    thread = threading.Thread(target=worker, daemon=True)
    thread.start()
    app.run(
        partial(
            live_window,
            lines=lines,
            seen=seen,
            required=required,
            done=done,
            cancel=cancel,
            title=f"Boot check — {opts.profile} · {opts.format or 'auto'} · {opts.accel}",
        )
    )
    thread.join(timeout=20.0)
    if "error" in box:
        return app.run(
            partial(
                confirm,
                title="Boot check — cannot run",
                lines=[(f"  ✗ {box['error']}", A_ERR)],
                buttons=(("options", "Options"), ("quit", "Quit")),
            )
        )
    result: BootResult = box["result"]
    return result


def smoke_session(app: Any, opts: RunOptions, *, engine: Callable[..., BootResult]) -> tuple[str, int]:
    """Boot check → result dialog, repeating only while asked. Returns ("options" | "images" | "quit", exit code)."""
    result = _smoke_once(app, opts, engine)
    while not isinstance(result, str):
        act = app.run(
            partial(
                confirm,
                title=f"Boot check — {'PASS' if result.ok else 'FAIL'}",
                lines=[*result_lines_of(result), ("", A_NORMAL), (f"  {len(result.serial)} serial lines", A_DIM)],
                buttons=BOOT_RESULT_BUTTONS,
                danger=not result.ok,
            )
        )
        if act == "log":
            app.run(partial(viewer, title="Serial log", lines=result.serial, colored=True))
        elif act == "again":
            result = _smoke_once(app, opts, engine)
        else:
            return act, 0 if result.ok else 1
    return result, 2


def boot_dir_steps(profile: str) -> list[Step]:
    """build.py's own plan for a missing boot dir: one step, run here so the log window shows it."""
    return [
        Step(
            f"QEMU boot dir — {profile}",
            py_argv("build.py", "--preset", "qemu", "--profile", profile, "--yes"),
            tools=("cargo",),
            files=("limine",),
        )
    ]


def run_tui(
    opts: RunOptions,
    args: argparse.Namespace,
    *,
    app: Any = None,
    engine: Callable[..., BootResult] | None = None,
    boot_fn: Callable[[RunOptions, Plan], int] | None = None,
) -> int:
    """Images → options → plan → (boot | boot check), until the user quits."""
    app = app or App()
    boot_fn = boot_fn or (lambda o, plan: run_boot(o, plan))
    at_pick = not opts.artifact and opts.format is None
    while True:
        if at_pick:
            if not artifacts():
                choice = app.run(
                    partial(
                        confirm,
                        title="Nothing to boot",
                        lines=no_image_lines(opts.profile),
                        buttons=(("build", "Build it"), ("quit", "Quit")),
                    )
                )
                if choice == "quit":
                    return 0
                steps = boot_dir_steps(opts.profile)
                app.run(partial(run_steps_live, steps=steps, title="Building — QEMU boot dir", cwd=REPO_ROOT))
                continue
            first = find_artifact(opts.profile, opts.format)
            start = f"{opts.profile}/{first[1]}" if first else None
            key = app.run(
                partial(menu, title="Soliton run", choices=artifact_choices(), subtitle=SUBTITLE, start=start)
            )
            if key is None:
                return 0
            profile, fmt = key.split("/", 1)
            opts = replace(opts, profile=profile, format=fmt)
        at_pick = True
        fields = make_fields(opts)
        action = app.run(
            partial(form, title="Boot options", fields=fields, subtitle=SUBTITLE, primary="Plan", preview=preview)
        )
        if action == "quit":
            return 0
        if action == "back":
            continue
        opts = options_from_fields(fields, opts)
        plan: Plan | None
        try:
            plan = boot_plan(opts)
            problems = validate(opts)
        except PlanError as exc:
            plan, problems = None, [str(exc)]
        hard = interactive_gaps(opts)
        lines = [
            *((f"  ✗ {problem}", A_ERR) for problem in problems),
            *gaps_lines([*hard, *soft_gaps(opts)]),
            ("", A_NORMAL),
            *(plan_lines_of(plan, opts) if plan is not None else []),
        ]
        label = "Run check" if opts.mode == "smoke" else "Boot"
        buttons = (("ok", label), ("back", "Options"), ("menu", "Images"), ("quit", "Quit"))
        choice = app.run(
            partial(confirm, title="Boot plan", lines=lines, buttons=buttons, danger=bool(problems) or bool(hard))
        )
        if choice == "quit":
            return 0
        if choice != "ok" or problems or hard:
            at_pick = choice == "menu"  # Options → the form; anything that cannot run → the form too
            continue
        if opts.mode == "boot":
            assert plan is not None  # a plan with problems or hard gaps went back to the form above
            return boot_fn(opts, plan)
        act, code = smoke_session(app, opts, engine=engine or boot)
        if act == "quit":
            return code
        at_pick = act == "images"


# ---------- plain ----------


def run_plain(
    opts: RunOptions,
    args: argparse.Namespace,
    *,
    engine: Callable[..., BootResult] | None = None,
    boot_fn: Callable[[RunOptions, Plan], int] | None = None,
    ui: PlainUI | None = None,
    out: Callable[[str], None] = print,
) -> int:
    """Numbered prompts when somebody can answer; otherwise the plan and the boot."""
    boot_fn = boot_fn or (lambda o, plan: run_boot(o, plan, out=out))
    ui = ui or (None if unattended(args) else PlainUI())
    plan: Plan | None = None
    problems: list[str] = []
    if ui is not None:
        try:
            while True:
                if not artifacts():
                    ui.show("Nothing to boot", [text for text, _attr in no_image_lines(opts.profile)])
                    return 2
                if not opts.artifact and opts.format is None:
                    first = find_artifact(opts.profile, None)
                    key = ui.menu(
                        "Soliton run",
                        artifact_choices(),
                        subtitle=SUBTITLE,
                        default=f"{opts.profile}/{first[1]}" if first else None,
                    )
                    if key is None:
                        return 0
                    profile, fmt = key.split("/", 1)
                    opts = replace(opts, profile=profile, format=fmt)
                fields = make_fields(opts)
                action = ui.form("Boot options", fields, subtitle=SUBTITLE, primary="Plan", preview=preview)
                if action == "quit":
                    return 0
                if action == "back":
                    opts = replace(opts, format=None)
                    continue
                opts = options_from_fields(fields, opts)
                try:
                    plan = boot_plan(opts)
                    problems = validate(opts)
                except PlanError as exc:
                    plan, problems = None, [str(exc)]
                entries: list[tuple[str, str]] = [
                    *((f"✗ {problem}", A_ERR) for problem in problems),
                    *gaps_lines(interactive_gaps(opts)),
                    *gaps_lines(soft_gaps(opts)),
                ]
                if plan is not None:
                    entries += plan_lines_of(plan, opts)
                choice = ui.confirm(
                    "Boot plan",
                    [entry[0] for entry in entries],
                    buttons=(
                        ("ok", "Run check" if opts.mode == "smoke" else "Boot"),
                        ("back", "Options"),
                        ("quit", "Quit"),
                    ),
                )
                if choice == "quit":
                    return 0
                if choice == "back":
                    if plan is not None:
                        plan.cleanup()
                        plan = None
                    continue
                break
        except PlainCancelled:
            return 0
    else:
        try:
            plan = boot_plan(opts)
            problems = validate(opts)
        except PlanError as exc:
            problems = [str(exc)]
    if plan is not None:
        for text, attr in plan_lines_of(plan, opts):
            out(c(attr, text) if attr in (A_KEY, A_DIM) else text)
    hard = interactive_gaps(opts)
    if hard:
        print_gaps(hard, heading="Cannot boot")
        return 2
    if soft_gaps(opts):
        print_gaps(soft_gaps(opts))
    if problems:
        for problem in problems:
            out(c(A_ERR, f"  ✗ {problem}"))
        return 2
    assert plan is not None
    if opts.mode == "smoke":
        return smoke_plain(opts, out=out, engine=engine)
    return boot_fn(opts, plan)


# ---------- self-test ----------

FAKE_QEMU = """import os, sys, time
for line in sys.argv[1:]:
    print(line, flush=True)
    time.sleep(float(os.environ.get("FAKE_PAUSE", "0")))
time.sleep(float(os.environ.get("FAKE_TAIL", "0")))
raise SystemExit(int(os.environ.get("FAKE_EXIT", "33")))
"""
MINIMAL_LINES = [
    "Soliton x86-64 kernel (M0.4)",
    "profile: minimal | features: frames-buddy-percpu, rings, sched-eevdf",
    "gop: 1024x768 @ 32bpp",
    "M0 ok",
    "M1 abi ok",
]


def run_selftest() -> int:
    import contextlib
    import io
    import re
    import socket as socket_mod
    import struct as struct_mod
    import zlib as zlib_mod

    from tui import (
        KEY_DOWN,
        KEY_ENTER,
        KEY_RIGHT,
        KEY_TAB,
        MemoryCanvas,
        ScriptedInputExhausted,
    )

    saved = {name: globals()[name] for name in ("BUILD_DIR", "EXIT_GRACE_S", "boot", "resolve_accel")}
    saved_env = {k: os.environ.get(k) for k in ("FAKE_EXIT", "FAKE_TAIL", "FAKE_PAUSE", "DISPLAY", "WAYLAND_DISPLAY")}

    def fake(argv: Sequence[str], opts: RunOptions, **kw: Any) -> BootResult:
        on_line = kw.get("on_line")
        hits = [MarkerHit(m, found=True, at_s=0.1 * (i + 1)) for i, m in enumerate(kw["markers"])]
        hits += [MarkerHit(m, forbidden=True) for m in kw["forbidden"]]
        for hit in hits:
            if not hit.forbidden and on_line is not None:
                on_line(hit.marker)
        return BootResult(
            True,
            "exited",
            "kvm",
            0.5,
            33,
            hits,
            ["  0.100  " + h.marker for h in hits if h.found],
            "",
            "",
            list(argv),
            0,
        )

    try:
        # ---- PNG and PPM
        w, h = 4, 3
        rgb = bytes(range(w * h * 3))
        ppm = b"P6\n# a comment\n4 3\n255\n" + rgb
        png = ppm_to_png(ppm)
        assert png[:8] == b"\x89PNG\r\n\x1a\n" and struct_mod.unpack(">II", png[16:24]) == (w, h), (
            "IHDR carries the size"
        )
        idat = png.index(b"IDAT") + 4
        raw = zlib_mod.decompress(png[idat : png.index(b"IEND") - 8])  # IDAT data, before its CRC
        assert raw == b"".join(b"\x00" + rgb[y * w * 3 : (y + 1) * w * 3] for y in range(h)), (
            "filter 0 scanlines, top to bottom"
        )
        try:
            encode_png(2, 2, b"\0" * 5)
            raise AssertionError("encode_png accepted a short buffer")
        except ValueError:
            pass
        try:
            ppm_to_png(b"P3 1 1 255 0")
            raise AssertionError("ppm_to_png accepted ASCII PPM")
        except ValueError:
            pass

        with tempfile.TemporaryDirectory(prefix="soliton-run-self-") as td:
            root = Path(td)
            # ---- QMP: an event may arrive ahead of the reply; the id tells them apart
            sock_path = root / "qmp.sock"
            listening = threading.Event()

            def qmp_server() -> None:
                """Answers like QEMU's QMP: every reply carries the request id, events carry none."""
                srv = socket_mod.socket(socket_mod.AF_UNIX, socket_mod.SOCK_STREAM)
                srv.bind(str(sock_path))
                srv.listen(2)
                listening.set()
                for _conn in range(2):
                    conn, _peer = srv.accept()
                    conn.sendall(b'{"QMP": {"version": {"qemu": {"micro": 0, "minor": 0, "major": 11}}}}\n')
                    for raw_line in conn.makefile("rb"):
                        message = json.loads(raw_line)
                        reply: dict[str, Any] = {"id": message.get("id")}
                        if message.get("execute") == "screendump":
                            Path(message["arguments"]["filename"]).write_bytes(ppm)
                            conn.sendall(b'{"event": "RESET", "timestamp": {}}\n')  # an event before the reply
                        elif message.get("execute") not in ("qmp_capabilities", "quit"):
                            reply["error"] = {"class": "CommandNotFound", "desc": "unknown command"}
                        if "error" not in reply:
                            reply["return"] = {}
                        conn.sendall(json.dumps(reply).encode("utf-8") + b"\n")
                        if message.get("execute") == "quit":
                            break
                    conn.close()
                srv.close()

            threading.Thread(target=qmp_server, daemon=True).start()
            assert listening.wait(5.0), "the fake QMP server never listened"
            qmp = Qmp(sock_path)
            assert qmp.call("screendump", filename=str(root / "shot.ppm")) == {"id": 2, "return": {}}
            assert "error" in qmp.call("no-such-command"), "an error reply comes back as data, not an exception"
            qmp.call("quit")
            qmp.close()
            assert (
                take_screenshot(sock_path, root / "shot.png")
                and (root / "shot.png").read_bytes()[:8] == b"\x89PNG\r\n\x1a\n"
            )
            assert not (root / "shot.ppm").exists(), "the intermediate PPM is removed"
            assert not take_screenshot(root / "gone.sock", root / "none.png"), "a vanished VM is not an error"

            # ---- the engine, against a scripted QEMU
            def qemu(*lines: str) -> list[str]:
                return [sys.executable, "-I", "-u", "-c", FAKE_QEMU, *lines]

            def run(argv: list[str], **opts: Any) -> BootResult:
                options = replace(RunOptions(), **opts)
                required, forbidden = markers_for(options)
                return boot(argv, options, markers=required, forbidden=forbidden, qmp_sock=None)

            os.environ.pop("FAKE_TAIL", None)
            result = run(qemu(*MINIMAL_LINES))
            assert result.ok and result.state == "exited" and result.exit_code == 33 and result.accel == ""
            times = [hit.at_s for hit in result.markers if hit.found and hit.at_s is not None]
            assert len(times) == 5 and times == sorted(times) and all(0 <= t < 5 for t in times), times
            assert re.match(r"^\s*\d+\.\d{3}  Soliton x86-64 kernel", result.serial[0]), result.serial[0]
            assert result.missing() == [] and result.note == ""
            doc = result.doc()
            assert doc["markers"][1] == {
                "marker": "profile: minimal |",
                "forbidden": False,
                "found": True,
                "at_s": doc["markers"][1]["at_s"],
            }

            os.environ["FAKE_EXIT"] = "35"
            result = run(qemu(*MINIMAL_LINES))
            assert not result.ok and "boot failure" in result.note and result.state == "exited"
            os.environ["FAKE_EXIT"] = "1"
            result = run(qemu("Soliton x86-64 kernel"))
            assert not result.ok and "QEMU exited with code 1" in result.note and len(result.missing()) == 4
            del os.environ["FAKE_EXIT"]

            os.environ["FAKE_TAIL"] = "30"
            started = time.monotonic()
            result = run(qemu(*MINIMAL_LINES), hold=0.3, timeout=20)
            took = time.monotonic() - started
            assert result.ok and result.state == "halted" and took < 6, (result.state, took)
            assert "--qemu-exit" in result.note, "a halted kernel is told why it was stopped"

            globals()["EXIT_GRACE_S"] = 0.3
            result = run(qemu(*MINIMAL_LINES), timeout=20)
            assert result.ok and result.state == "halted" and time.monotonic() - started < 12, result.state
            globals()["EXIT_GRACE_S"] = saved["EXIT_GRACE_S"]

            result = run(qemu(*MINIMAL_LINES[:2]), timeout=1)
            assert not result.ok and result.state == "timeout" and "timeout after 1 s" in result.note
            assert result.missing() == ["gop: ", "M0 ok", "M1 abi ok"], result.missing()
            assert "no serial output" not in result.note, "serial flowed, so the guest started"
            os.environ["FAKE_TAIL"] = "5"  # keep the process alive past the timeout with no output
            silent = boot(qemu(), RunOptions(timeout=1), markers=("never-appears",), forbidden=[], qmp_sock=None)
            del os.environ["FAKE_TAIL"]
            assert not silent.ok and silent.state == "timeout" and "no serial output at all" in silent.note, silent.note

            result = run(qemu(*MINIMAL_LINES, "gop: unavailable"))
            assert (
                not result.ok and result.state == "forbidden" and "forbidden marker: 'gop: unavailable'" in result.note
            )

            polls = iter([None, None, "cancel"])

            def cancel_soon() -> str | None:
                return next(polls, "cancel")

            # keep the fake alive with its own tail: earlier fixtures must not be able to
            # starve this one of its hold (the marker-free plan completes instantly)
            os.environ["FAKE_TAIL"] = "30"
            result = boot(
                qemu(*MINIMAL_LINES),
                RunOptions(timeout=20),
                markers=[],
                forbidden=[],
                qmp_sock=None,
                on_poll=cancel_soon,
            )
            del os.environ["FAKE_TAIL"]
            assert not result.ok and result.state == "cancelled" and "cancelled" in result.note

            seen: list[str] = []
            result = boot(
                qemu("one", "two"), RunOptions(), markers=[], forbidden=[], qmp_sock=None, on_line=seen.append
            )
            assert result.ok and seen == ["one", "two"] and len(result.serial) == 2

            # ---- markers, validation, accelerator and display resolution
            required, forbidden = markers_for(RunOptions(expect=("extra",), expect_not=("boom",)))
            assert (
                required[1] == "profile: minimal |"
                and required[-1] == "extra"
                and forbidden == ["gop: unavailable", "boom"]
            )
            assert markers_for(RunOptions(profile="desktop"))[0][1] == "profile: desktop |"
            assert markers_for(RunOptions(expect_markers=()))[0] == []
            assert validate(RunOptions()) == [] and validate(RunOptions(display="auto")) == []
            assert (
                validate(RunOptions(display="gtk none"))
                and validate(RunOptions(accel="fast"))
                and validate(RunOptions(format="zip"))
            )
            assert validate(RunOptions(iommu="maybe")) and validate(RunOptions(timeout=0))
            accel, gap = resolve_accel("tcg")
            assert accel == "tcg" and gap is None
            accel, gap = resolve_accel("kvm")
            assert (
                accel == "kvm" and (gap is None) == os.access("/dev/kvm", os.R_OK | os.W_OK)
                if sys.platform.startswith("linux")
                else True
            )
            for name in ("DISPLAY", "WAYLAND_DISPLAY"):
                os.environ.pop(name, None)
            assert resolve_display("auto")[0] in ("none", "cocoa") and resolve_display("sdl") == ("sdl", "")
            os.environ["DISPLAY"] = ":0"
            assert resolve_display("auto") == ("gtk", "") if sys.platform != "darwin" else True
            os.environ.pop("DISPLAY", None)

            # ---- artifacts under a temporary build/
            globals()["BUILD_DIR"] = root / "build"
            assert find_artifact("minimal") is None and artifacts() == []
            vv = artifact_path("minimal", "vvfat")
            (vv / "boot").mkdir(parents=True)
            (vv / "boot" / "kernel.elf").write_bytes(b"\x7fELF")
            img = artifact_path("desktop", "img")
            img.parent.mkdir(parents=True, exist_ok=True)
            img.write_bytes(b"\0" * 4096)
            elf = root / "build" / "kernel" / "soliton-minimal.elf"
            elf.parent.mkdir(parents=True)
            elf.write_bytes(b"\0")
            os.utime(vv / "boot" / "kernel.elf", (1_000, 1_000))
            os.utime(img, (3_000, 3_000))
            os.utime(elf, (2_000, 2_000))
            assert find_artifact("minimal") == (vv, "vvfat") and find_artifact("minimal", "iso") is None
            assert find_artifact("desktop") == (img, "img")
            rows = artifacts()
            assert [(r["profile"], r["format"], r["stale"]) for r in rows] == [
                ("desktop", "img", False),
                ("minimal", "vvfat", True),
            ], rows
            assert (
                rows[0]["size"].endswith("KiB")
                and rows[1]["age"]
                and artifact_kind(img) == "img"
                and artifact_kind(vv) == "vvfat"
            )
            assert artifact_kind(root / "x.txt") is None
            assert [row for row, _attr in no_image_lines("minimal") if "build.py --preset qemu" in row]
            opts = RunOptions(artifact=str(root / "x.txt"))
            try:
                resolve_artifact(opts)
                raise AssertionError("a text file is not bootable")
            except PlanError as exc:
                assert "not a bootable image" in str(exc)
            assert resolve_artifact(RunOptions(artifact=str(img))) == (img, "img")
            try:
                resolve_artifact(RunOptions(profile="debug"))
                raise AssertionError("no image, no plan")
            except PlanError as exc:
                assert "no bootable image for profile `debug`" in str(exc) and "build" in str(exc)

            # ---- options form round trip
            for o in (
                RunOptions(),
                RunOptions(
                    profile="debug",
                    format="img",
                    mode="smoke",
                    accel="tcg",
                    cpus=3,
                    ram_mib=1024,
                    iommu="on",
                    display="curses",
                    serial="null",
                    gdb=0,
                    usb=False,
                    nic="user",
                    disks=("a.img", "b.img"),
                    persistent=True,
                    qemu_args=("-d", "int"),
                    timeout=5,
                    hold=2,  # whole seconds, as in the form
                    screenshot="auto",
                ),
            ):
                assert options_from_fields(make_fields(o), o) == o, o
            text = preview(make_fields(RunOptions(profile="desktop", gdb=0)))
            assert (
                text.splitlines()[0] == "GPT disk image · " + rel(img)
                and "2 vCPU · 2048 MiB · auto · intel-iommu · gdb" in text
            ), text
            parse = build_parser().parse_args
            o = options_from_args(
                parse(
                    [
                        "--profile",
                        "debug",
                        "--smoke",
                        "--format",
                        "img",
                        "--no-usb",
                        "--no-iommu",
                        "--gdb",
                        "--disk",
                        "a",
                        "--disk",
                        "b",
                        "--qemu-arg=-d",
                        "--qemu-arg=int",
                        "--hold",
                        "2.5",
                        "--screenshot",
                        "--markers",
                        "x, y",
                        "--expect-not",
                        "z",
                        "--",
                        "-D",
                        "qemu.log",
                    ]
                )
            )
            assert o.mode == "smoke" and o.format == "img" and not o.usb and o.iommu == "off" and o.gdb == 0
            assert (
                o.disks == ("a", "b")
                and o.qemu_args == ("-d", "int", "-D", "qemu.log")
                and o.hold == 2.5
                and o.screenshot == "auto"
            )
            assert o.expect_markers == ("x", "y") and o.expect_not == ("z",)
            assert options_from_args(parse(["--gdb", "1234"])).gdb == 1234 and options_from_args(parse([])).gdb is None
            assert options_from_args(parse(["--vvfat", "d", "--profile", "desktop"])).artifact == "d"
            assert options_from_args(parse(["--markers", ""])).expect_markers == ()

            if vm.find_ovmf()[0] is None:
                print("(compose and flows skipped: no OVMF firmware on this host)")
            else:
                # ---- compose
                disk = root / "extra.img"
                disk.write_bytes(b"\0")
                plan = compose(
                    replace(
                        RunOptions(
                            profile="desktop",
                            gdb=0,
                            disks=(str(disk),),
                            qemu_args=("-d", "int"),
                            nic="user,model=e1000e",
                        )
                    ),
                    vv,
                    "vvfat",
                    slot=2,
                    td=root,
                    accel="tcg",
                    display="none",
                    serial="stdio",
                )
                argv = plan.argv
                assert (
                    argv[0] == "qemu-system-x86_64"
                    and argv[argv.index("-smp") + 1] == "2"
                    and argv[argv.index("-m") + 1] == "2048"
                )
                assert "intel-iommu,intremap=on" in argv and "tcp:127.0.0.1:12342" in argv and "-S" in argv
                assert f"file={disk},format=raw,if=virtio,snapshot=on" in argv and argv[-2:] == ["-d", "int"]
                assert any(f"file=fat:ro:{vv}" in a for a in argv) and plan.qmp_sock.name == "qmp-2.sock"
                assert any("TCG emulation" in note for note in plan.notes) and any(
                    "gdb" in note and ":12342" in note for note in plan.notes
                )
                small = compose(
                    RunOptions(), vv, "vvfat", slot=0, td=root, accel="kvm", display="gtk", serial="mon:stdio"
                )
                assert small.argv[small.argv.index("-smp") + 1] == "1" and "intel-iommu" not in small.argv
                assert "usb-kbd" in small.argv and "snapshot" not in " ".join(small.argv)
                vmdk_plan = compose(
                    RunOptions(persistent=True),
                    img,
                    "vmdk",
                    slot=0,
                    td=root,
                    accel="kvm",
                    display="none",
                    serial="stdio",
                )
                assert f"format=vmdk,file={img}" in vmdk_plan.argv

                # ---- flows on a scripted canvas
                class _FakeApp:
                    def __init__(self, cv: MemoryCanvas) -> None:
                        self.cv = cv

                    def run(self, dialog: partial[Any]) -> Any:
                        if getattr(dialog.func, "__name__", "") == "live_window":
                            dialog.keywords["done"].wait(20.0)
                        return dialog(self.cv)

                def session(
                    keys: list[int], opts: RunOptions, argv: list[str], *, engine: Any = None, boot: Any = None
                ) -> tuple[int, Any]:
                    cv = MemoryCanvas(120, 34, keys)
                    cv.set_timeout(1)
                    try:
                        code = run_tui(opts, parse(argv), app=_FakeApp(cv), engine=engine, boot_fn=boot)
                    except ScriptedInputExhausted as exc:
                        # Name the divergence: the screen shows which dialog spun.
                        screen = "\n".join(cv.text())
                        raise ScriptedInputExhausted(f"{exc}\n--- canvas at the spin ---\n{screen}") from None
                    return code, cv

                booted: list[str] = []

                def fake_boot(o: RunOptions, plan: Plan) -> int:
                    booted.append(o.profile)
                    return 7

                # The sessions test the dialog flow, not the accelerator probe:
                # with "auto" resolving to a gap on KVM-less hosts (CI runners),
                # run_smoke takes the "cannot run" dialog instead of PASS and the
                # key script diverges — the 2026-12-05 CI hang. Only "auto" is
                # faked; the explicit-accelerator asserts above ran on the real
                # probe, and it is restored with the rest of the globals below.
                globals()["resolve_accel"] = lambda accel: (
                    ("kvm", None) if accel == "auto" else saved["resolve_accel"](accel)
                )

                code, cv = session([KEY_ENTER, KEY_TAB, KEY_ENTER, KEY_ENTER], RunOptions(), [], boot=fake_boot)
                assert code == 7 and booted == ["minimal"], (
                    code,
                    booted,
                )  # the picker starts on the profile's own image
                code, cv = session(
                    [KEY_TAB, KEY_ENTER, KEY_ENTER],  # an explicit image means no picker
                    RunOptions(profile="minimal", format="vvfat"),
                    [],
                    boot=fake_boot,
                )
                assert code == 7 and booted == ["minimal", "minimal"], "an explicit image skips the picker"
                code, cv = session(
                    [KEY_ENTER, KEY_TAB, KEY_ENTER, KEY_ESCAPE, KEY_ESCAPE, KEY_ESCAPE],
                    RunOptions(),
                    [],
                    boot=fake_boot,
                )
                assert code == 0 and booted == ["minimal", "minimal"], "Esc at the plan → options; Esc there → quit"

                # smoke: pick → options (mode → smoke) → plan → live window → result → serial log → Images → quit
                keys = [
                    KEY_ENTER,
                    KEY_DOWN,
                    KEY_RIGHT,
                    KEY_TAB,
                    KEY_ENTER,
                    KEY_ENTER,
                    ord("x"),
                    KEY_ENTER,
                    27,
                    KEY_RIGHT,
                    KEY_RIGHT,
                    KEY_RIGHT,
                    KEY_ENTER,
                    27,
                ]
                code, cv = session(keys, RunOptions(), [], engine=fake)
                assert code == 0 and cv.contains("Soliton run"), "Images returns to the picker"
                globals()["boot"] = fake
                printed: list[str] = []
                code = run_plain(RunOptions(mode="smoke"), parse(["--yes", "--smoke"]), out=printed.append)
                text = "\n".join(printed)
                assert code == 0 and "Boot check — PASS" in text and "gop: " in text, text
                printed = []
                code = run_plain(RunOptions(), parse(["--yes"]), boot_fn=fake_boot, out=printed.append)
                assert code == 7 and "$ qemu-system-x86_64" in "\n".join(printed)
                printed = []
                assert run_plain(RunOptions(profile="debug"), parse(["--yes"]), out=printed.append) == 2
                assert "no bootable image for profile `debug`" in "\n".join(printed)

                asked: list[str] = []

                def reader(prompt: str) -> str:
                    asked.append(prompt)
                    return ""

                with contextlib.redirect_stdout(io.StringIO()):
                    printed = []
                    code = run_plain(RunOptions(), parse([]), boot_fn=fake_boot, ui=PlainUI(reader), out=printed.append)
                assert code == 7 and asked[0].startswith("Select [1-") and asked[-1].startswith("Boot plan")
                assert len(asked) == 1 + len(make_fields(RunOptions())) + 2, len(asked)

                def run_main(*argv: str) -> tuple[int, str]:
                    sink = io.StringIO()
                    with contextlib.redirect_stdout(sink):
                        code = main(list(argv))
                    return code, sink.getvalue()

                code, out = run_main("--profile", "desktop", "--dry-run")
                assert code == 0 and "$ qemu-system-x86_64" in out and "2 vCPU · 2048 MiB" in out, out
                code, out = run_main("--profile", "debug", "--dry-run")
                assert code == 2 and "no bootable image" in out
                code, out = run_main("--profile", "minimal", "--dry-run", "--json")
                doc = json.loads(out)
                assert (
                    code == 0 and doc["argv"][0] == "qemu-system-x86_64" and doc["markers"][1] == "profile: minimal |"
                )
                code, out = run_main("--profile", "minimal", "--smoke", "--json")
                doc = json.loads(out)
                assert code == 0 and doc["ok"] and doc["mode"] == "smoke" and doc["markers"][4]["found"]
                code, out = run_main("--profile", "debug", "--smoke", "--json")
                failed = json.loads(out)
                assert code == 2 and failed["ok"] is False
                assert "no bootable image for profile `debug`" in failed["problems"][0]
                code, out = run_main("--list")
                assert (
                    code == 0
                    and "desktop" in out
                    and "img" in out
                    and "stale" not in out
                    and "older than its kernel ELF" in out
                ), out
                code, out = run_main("--list", "--json")
                assert [r["format"] for r in json.loads(out)["artifacts"]] == ["img", "vvfat"]
                code, out = run_main("--vmware")
                assert code == 2 and "build.py --preset vmware" in out, out
                for kind in ("vmdk", "iso", "vmx"):
                    artifact_path("minimal", kind).write_bytes(b"\0" * 8)
                code, out = run_main("--vmware")
                assert code == 0 and "soliton-minimal.vmx" in out and "never driven from here" in out, out
                code, out = run_main("--vmware", "--launch")
                assert code == 2 and "vmware" in out.lower(), "no VMware here: say so instead of failing silently"
                globals()["boot"] = saved["boot"]
    finally:
        globals().update(saved)
        for key, value in saved_env.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value

    print(
        "run selftest: OK (PNG/QMP, boot engine on a scripted QEMU, artifacts, compose, TUI + plain flows, --dry-run/--json/--list/--vmware)"
    )
    return 0


# ---------- entry point ----------


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Boot freshly built Soliton images in QEMU/KVM: interactive, or headless with a boot check."
    )
    parser.add_argument(
        "-p", "--profile", choices=PROFILES, default="minimal", help="whose images to boot (default minimal)."
    )
    parser.add_argument("--format", choices=FORMATS, help="vvfat, img, iso or vmdk (default: the first one on disk).")
    parser.add_argument("--vvfat", metavar="DIR", help="Boot this UEFI VVFAT directory.")
    parser.add_argument("--image", metavar="FILE", help="Boot this raw GPT .img or .vmdk disk.")
    parser.add_argument("--iso", metavar="FILE", help="Boot this UEFI .iso.")
    parser.add_argument("--smoke", action="store_true", help="Headless: time the boot markers, stop the VM, exit 0/1.")
    parser.add_argument("--accel", choices=ACCELS, help="auto (KVM when usable, else TCG), kvm, tcg, hvf, whpx.")
    parser.add_argument("--cpus", type=int, help="vCPUs (default: the profile's T3 machine).")
    parser.add_argument("--ram", metavar="MIB", type=int, help="Memory in MiB (default: the profile's T3 machine).")
    parser.add_argument("--cpu", help="QEMU CPU model (default: host with KVM).")
    parser.add_argument("--machine", help="QEMU machine (default q35).")
    parser.add_argument("--display", help="gtk, sdl, curses, none, … (default auto).")
    parser.add_argument("--serial", help="mon:stdio (default), stdio, null, …")
    parser.add_argument("--iommu", action="store_true", default=None, help="Attach intel-iommu,intremap=on.")
    parser.add_argument("--no-iommu", dest="iommu", action="store_false", help="Never attach intel-iommu.")
    parser.add_argument(
        "--gdb",
        nargs="?",
        const=0,
        type=int,
        metavar="PORT",
        help="Freeze at reset and wait for gdb (port 12340+slot when omitted).",
    )
    parser.add_argument("--no-usb", dest="usb", action="store_false", help="No USB keyboard/tablet devices.")
    parser.add_argument("--nic", help="A QEMU -nic string (default none), e.g. user,model=e1000e.")
    parser.add_argument("--disk", action="append", metavar="FILE", help="Extra raw disk as virtio (repeatable).")
    parser.add_argument(
        "--persistent", action="store_true", help="Boot without snapshot=on: disks keep what the guest writes."
    )
    parser.add_argument("--reboot", action="store_true", help="Let the guest reboot instead of exiting QEMU.")
    parser.add_argument(
        "--qemu-arg",
        action="append",
        metavar="ARG",
        help="Passed to QEMU verbatim, last (repeatable; write --qemu-arg=-d for a value that starts with a dash).",
    )
    parser.add_argument(
        "qemu_extra",
        nargs=argparse.REMAINDER,
        metavar="-- <QEMU args>",
        help="Everything after a bare -- goes to QEMU verbatim: run.py --profile minimal -- -d int -D qemu.log",
    )
    parser.add_argument("--qemu", default="qemu-system-x86_64", help="QEMU binary (default qemu-system-x86_64).")
    parser.add_argument("--timeout", type=int, help="Smoke: hard boot timeout in seconds (default 60).")
    parser.add_argument(
        "--hold", type=float, metavar="SECONDS", help="Smoke: keep the VM up after the last marker, then stop it."
    )
    parser.add_argument(
        "--screenshot",
        nargs="?",
        const="auto",
        metavar="PNG",
        help="Smoke: save the framebuffer as PNG (default build/logs).",
    )
    parser.add_argument(
        "--expect", action="append", metavar="MARKER", help="Smoke: extra required serial marker (repeatable)."
    )
    parser.add_argument(
        "--expect-not", action="append", metavar="MARKER", help="Smoke: extra forbidden serial marker (repeatable)."
    )
    parser.add_argument(
        "--markers", metavar="LIST", help="Smoke: replace the default required markers (comma-separated; '' = none)."
    )
    parser.add_argument(
        "--vmware", action="store_true", help="Describe the VMware bundle for this profile instead of booting QEMU."
    )
    parser.add_argument(
        "--launch",
        action="store_true",
        help="With --vmware: open the .vmx in VMware Workstation/Player (the test is yours).",
    )
    parser.add_argument("--list", action="store_true", help="List the bootable images under build/ and exit.")
    parser.add_argument("--selftest", action="store_true", help="Run the headless self-test.")
    add_common_flags(parser)
    return parser


def options_from_args(args: argparse.Namespace) -> RunOptions:
    opts = RunOptions(profile=args.profile)
    if args.format:
        opts.format = args.format
    for value in (args.vvfat, args.image, args.iso):
        if value:
            opts.artifact = value
    opts.mode = "smoke" if args.smoke else "boot"
    if args.accel:
        opts.accel = args.accel
    if args.cpus is not None:
        opts.cpus = args.cpus
    if args.ram is not None:
        opts.ram_mib = args.ram
    opts.cpu = args.cpu or ""
    opts.machine = args.machine or ""
    opts.display = args.display or "auto"
    opts.serial = args.serial or "mon:stdio"
    if args.iommu is not None:
        opts.iommu = "on" if args.iommu else "off"
    if args.gdb is not None:
        opts.gdb = args.gdb
    opts.usb = args.usb
    if args.nic:
        opts.nic = args.nic
    opts.disks = tuple(args.disk or ())
    opts.persistent = args.persistent
    opts.reboot = args.reboot
    rest = list(args.qemu_extra or ())
    if rest[:1] == ["--"]:  # REMAINDER keeps the separator itself
        rest = rest[1:]
    opts.qemu_args = (*opts.qemu_args, *(args.qemu_arg or ()), *rest)
    if args.qemu:
        opts.qemu = args.qemu
    if args.timeout is not None:
        opts.timeout = args.timeout
    if args.hold is not None:
        opts.hold = args.hold
    if args.screenshot is not None:
        opts.screenshot = args.screenshot or "auto"
    opts.expect = tuple(args.expect or ())
    opts.expect_not = tuple(args.expect_not or ())
    if args.markers is not None:
        opts.expect_markers = tuple(m.strip() for m in args.markers.split(",") if m.strip())
    return opts


def assess(opts: RunOptions) -> tuple[Plan | None, list[str], list[Gap]]:
    """The interactive plan plus everything wrong with it: problems, hard gaps, soft gaps."""
    try:
        plan: Plan | None = boot_plan(opts)
        problems = validate(opts)
    except PlanError as exc:
        return None, [str(exc)], []
    return plan, problems, [*interactive_gaps(opts), *soft_gaps(opts)]


def main(argv: Sequence[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.selftest:
        return run_selftest()
    if args.list:
        return list_output(args)
    opts = options_from_args(args)
    if args.vmware:
        return vmware_handoff(opts, launch=args.launch)
    if args.json and not (args.smoke or args.dry_run):
        parser.error("--json goes with --smoke (a result) or --dry-run (the plan)")
    problems = validate(opts)
    if args.dry_run:
        plan, plan_problems, gaps = assess(opts)
        problems = [*problems, *plan_problems]
        if args.json:
            doc: dict[str, Any] = {
                "tool": "run",
                "mode": opts.mode,
                "profile": opts.profile,
                "problems": problems,
                "gaps": [
                    {"subject": g.subject, "affects": g.affects, "install": g.install, "solution": g.solution}
                    for g in gaps
                ],
            }
            if plan is not None:
                doc["argv"] = plan.argv
                doc["accel"] = plan.accel
                doc["markers"] = markers_for(opts)[0]
            dump_json(doc)
            return 0 if not problems else 2
        if plan is not None:
            for text, attr in plan_lines_of(plan, opts):
                print(c(attr, text) if attr in (A_KEY, A_DIM) else text)
            plan.cleanup()
        if gaps:
            print_gaps(gaps)
        for problem in problems:
            print(c(A_ERR, f"  ✗ {problem}"))
        return 0 if not problems else 2
    if args.smoke and args.json:
        result: BootResult | None
        try:
            result = None if problems else run_smoke(opts)
        except (PlanError, TimeoutError) as exc:
            problems.append(str(exc))
            result = None
        if result is None:
            dump_json({"tool": "run", "mode": "smoke", "ok": False, "problems": problems})
            return 2
        dump_json(result.doc())
        return 0 if result.ok else 1
    if problems:
        for problem in problems:
            print(c(A_ERR, f"  ✗ {problem}"))
        return 2
    if wants_tui(args):
        return run_tui(opts, args)
    return run_plain(opts, args)


if __name__ == "__main__":
    raise SystemExit(main())
