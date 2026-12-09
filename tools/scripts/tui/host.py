# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Host prerequisites for the developer CLIs: tools, firmware files, device access.

Every failed check becomes a `Gap` that answers three questions at once — what is
missing, what it is needed for, and how to get it — so a script warns with install
instructions and the repo-side solution instead of failing later with a bare
`FileNotFoundError` (owner rule, 2026-12-04: "if I need to install or set up something,
show warning and instructions, or solution").

Package names mirror the setup catalogs: Arch from `tools/toolchain-pins.toml`
(`[groups.<id>] pacman`), Ubuntu/Debian from `tools/setup-platforms.toml`
(`[ubuntu.groups.<id>] apt`). `solution` names the `setup.py` call that fixes it.
"""

from __future__ import annotations

import os
import platform
import shutil
import sys
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path

from .core import A_DIM, A_ERR, A_KEY, A_NORMAL, A_WARN, c

SETUP_BUILD = "python3 -I tools/scripts/setup.py --profile build"
SETUP_M0 = "python3 -I tools/scripts/setup.py --profile m0"
SETUP_M1 = "python3 -I tools/scripts/setup.py --profile m1"
SETUP_KVM = "python3 -I tools/scripts/setup.py --kvm enable"
SETUP_SYSCTL = "python3 -I tools/scripts/setup.py --tune-sysctl --perf-paranoid 0"

PACMAN = {"arch"}
APT = {"ubuntu", "debian"}


def platform_id() -> str:
    """`arch`, `ubuntu`, `debian`, `fedora`, `opensuse`, `alpine`, `macos`, `windows`, `freebsd` or `generic`."""
    system = platform.system()
    if system == "Darwin":
        return "macos"
    if system == "Windows":
        return "windows"
    if system == "FreeBSD":
        return "freebsd"
    if system == "Linux":
        try:
            for line in Path("/etc/os-release").read_text(encoding="utf-8").splitlines():
                if line.startswith("ID="):
                    distro = line[3:].strip().strip('"').lower()
                    return "opensuse" if distro.startswith("opensuse") else distro
                if line.startswith("ID_LIKE="):
                    likes = line[8:].strip().strip('"').lower().split()
                    if "arch" in likes:
                        return "arch"
                    if "debian" in likes and "ubuntu" not in likes:
                        return "debian"
        except OSError:
            pass
    return "generic"


def install_command(pkg: str, distro: str | None = None) -> str:
    d = platform_id() if distro is None else distro
    if d in PACMAN:
        return f"sudo pacman -S {pkg}"
    if d in APT:
        return f"sudo apt install {pkg}"
    if d == "fedora":
        return f"sudo dnf install {pkg}"
    if d == "opensuse":
        return f"sudo zypper install {pkg}"
    if d == "alpine":
        return f"sudo apk add {pkg}"
    if d == "macos":
        return f"brew install {pkg}"
    return f"install `{pkg}` with your package manager"


@dataclass(frozen=True)
class Tool:
    """An external binary: what it is for and which package provides it, per platform."""

    purpose: str
    packages: dict[str, str]
    group: str  # the setup.py group that installs it
    solution: str = SETUP_M0
    manual: str = ""  # what to do where no distro package exists

    def package(self, distro: str) -> str | None:
        if distro in self.packages:
            return self.packages[distro]
        if distro in APT and "ubuntu" in self.packages:
            return self.packages["ubuntu"]
        return self.packages.get("linux")


_LINUX_PKGS = {
    "arch": "qemu-system-x86",
    "ubuntu": "qemu-system-x86",
    "fedora": "qemu-system-x86",
    "opensuse": "qemu-x86",
    "alpine": "qemu-system-x86_64",
}

TOOLS: dict[str, Tool] = {
    "qemu-system-x86_64": Tool(
        "run Soliton under QEMU/KVM", {**_LINUX_PKGS, "macos": "qemu", "windows": "qemu"}, "vm_boot"
    ),
    "qemu-img": Tool(
        "convert the raw GPT image into a VMware .vmdk disk",
        {
            "arch": "qemu-img",
            "ubuntu": "qemu-utils",
            "fedora": "qemu-img",
            "opensuse": "qemu-tools",
            "alpine": "qemu-img",
            "macos": "qemu",
        },
        "vm_boot",
    ),
    "xorriso": Tool(
        "assemble UEFI El Torito .iso images",
        {
            "arch": "libisoburn",
            "ubuntu": "xorriso",
            "fedora": "xorriso",
            "opensuse": "xorriso",
            "alpine": "xorriso",
            "macos": "xorriso",
        },
        "vm_boot",
    ),
    "sgdisk": Tool(
        "partition GPT disk images",
        {
            "arch": "gptfdisk",
            "ubuntu": "gdisk",
            "fedora": "gdisk",
            "opensuse": "gdisk",
            "alpine": "gdisk",
            "macos": "gptfdisk",
        },
        "vm_boot",
    ),
    "mformat": Tool(
        "format the FAT32 EFI system partition (mtools)", {"linux": "mtools", "macos": "mtools"}, "vm_boot"
    ),
    "mmd": Tool(
        "create directories on the EFI system partition (mtools)", {"linux": "mtools", "macos": "mtools"}, "vm_boot"
    ),
    "mcopy": Tool(
        "copy the kernel and Limine onto the EFI system partition (mtools)",
        {"linux": "mtools", "macos": "mtools"},
        "vm_boot",
    ),
    "cargo": Tool(
        "compile the workspace and run `cargo xtask`",
        {
            "arch": "rustup",
            "fedora": "rustup",
            "opensuse": "rustup",
            "alpine": "rustup",
            "macos": "rustup",
            "windows": "rustup",
        },
        "rust_toolchains",
        SETUP_BUILD,
    ),
    "cargo-nextest": Tool(
        "run the workspace test suite",
        {
            "arch": "cargo-nextest",
            "ubuntu": "cargo-nextest",
            "fedora": "cargo-nextest",
            "opensuse": "cargo-nextest",
            "alpine": "cargo-nextest",
            "macos": "cargo-nextest",
        },
        "cargo_core",
        SETUP_M0,
        "`cargo install cargo-nextest --locked` (or `cargo binstall cargo-nextest`)",
    ),
    "cargo-deny": Tool("supply-chain checks (bans, licenses, sources)", {"linux": "cargo-deny"}, "cargo_core"),
    "valgrind": Tool(
        "deterministic instruction and heap-allocation counts",
        {
            "arch": "valgrind",
            "ubuntu": "valgrind",
            "fedora": "valgrind",
            "opensuse": "valgrind",
            "alpine": "valgrind",
            "macos": "valgrind",
        },
        "bench_linux",
    ),
    "hyperfine": Tool(
        "process-launch timing",
        {
            "arch": "hyperfine",
            "ubuntu": "hyperfine",
            "fedora": "hyperfine",
            "opensuse": "hyperfine",
            "alpine": "hyperfine",
            "macos": "hyperfine",
        },
        "cargo_core",
    ),
    "fio": Tool("block I/O latency baselines", {"linux": "fio", "macos": "fio"}, "bench_linux"),
    "iperf3": Tool("loopback TCP throughput baselines", {"linux": "iperf3", "macos": "iperf3"}, "bench_linux"),
    "ruff": Tool(
        "lint the Python tooling",
        {"arch": "ruff", "fedora": "ruff", "alpine": "ruff", "macos": "ruff"},
        "python_dev",
        SETUP_M0,
    ),
    "ty": Tool("type-check the Python tooling", {"arch": "ty", "macos": "ty"}, "python_dev", SETUP_M0),
    "mypy": Tool(
        "type-check the Python tooling",
        {"arch": "mypy", "ubuntu": "mypy", "fedora": "mypy", "alpine": "mypy", "macos": "mypy"},
        "python_dev",
        SETUP_M0,
    ),
    "gdb": Tool(
        "debug the kernel through QEMU's gdb stub",
        {"arch": "gdb", "ubuntu": "gdb", "fedora": "gdb", "opensuse": "gdb", "alpine": "gdb", "macos": "gdb"},
        "debug_diag",
        SETUP_M1,
    ),
    "vmware": Tool(
        "boot .vmdk/.iso images in VMware Workstation (the owner's human interactive tests)",
        {},
        "vmware",
        "",
        "not in the official repos: install it from Broadcom or the AUR (`yay -S vmware-workstation`), "
        "or copy the prepared .vmx/.vmdk/.iso to a dev machine that has VMware",
    ),
    "vmplayer": Tool(
        "boot .vmdk/.iso images in VMware Workstation Player (the owner's human interactive tests)",
        {},
        "vmware",
        "",
        "not in the official repos: install it from Broadcom or the AUR (`yay -S vmware-workstation-player`), "
        "or copy the prepared .vmx/.vmdk/.iso to a dev machine that has VMware",
    ),
}

# Named firmware files. `candidates` mirror `tools/scripts/vm.py` and `tools/scripts/image.py`.
FILES: dict[str, Tool] = {
    "ovmf": Tool(
        "OVMF UEFI firmware (QEMU boots Soliton through it)",
        {"arch": "edk2-ovmf", "ubuntu": "ovmf", "fedora": "edk2-ovmf", "opensuse": "qemu-ovmf", "alpine": "ovmf"},
        "vm_boot",
    ),
    "limine": Tool(
        "Limine bootloader BOOTX64.EFI (starts the kernel)",
        {"arch": "limine", "alpine": "limine", "macos": "limine"},
        "vm_boot",
        SETUP_M0,
        "Ubuntu/Debian ship no Limine package: put the upstream binary release's BOOTX64.EFI under /usr/share/limine/",
    ),
    "limine-cd": Tool(
        "Limine El Torito boot image limine-uefi-cd.bin (UEFI .iso images)",
        {"arch": "limine", "alpine": "limine", "macos": "limine"},
        "vm_boot",
        SETUP_M0,
        "Ubuntu/Debian ship no Limine package: put limine-uefi-cd.bin from the upstream binary release under /usr/share/limine/",
    ),
}

FILE_CANDIDATES: dict[str, tuple[Path, ...]] = {
    "ovmf": (
        Path("/usr/share/edk2/x64/OVMF_CODE.4m.fd"),
        Path("/usr/share/edk2-ovmf/x64/OVMF_CODE.4m.fd"),
        Path("/usr/share/OVMF/OVMF_CODE_4M.fd"),
        Path("/usr/share/OVMF/OVMF_CODE.fd"),
        Path("/usr/share/ovmf/x64/OVMF_CODE.fd"),
        Path("/usr/share/edk2-ovmf/x64/OVMF_CODE.fd"),
        Path("/usr/share/edk2/ovmf/OVMF_CODE.fd"),
        Path("/usr/share/qemu/edk2-x86_64-code.fd"),
    ),
    "limine": (Path("/usr/share/limine/BOOTX64.EFI"), Path("/usr/local/share/limine/BOOTX64.EFI")),
    "limine-cd": (Path("/usr/share/limine/limine-uefi-cd.bin"), Path("/usr/local/share/limine/limine-uefi-cd.bin")),
}

FILE_LABEL = {
    "ovmf": "OVMF firmware (OVMF_CODE.4m.fd)",
    "limine": "Limine BOOTX64.EFI",
    "limine-cd": "Limine limine-uefi-cd.bin",
}


@dataclass(frozen=True)
class Gap:
    """Something the host lacks for a step to run, with the way to fix it."""

    subject: str
    purpose: str
    affects: str
    install: str = ""  # the command for this platform
    solution: str = ""  # the repo-side one-liner
    note: str = ""  # extra instructions
    fallback: str = ""  # what happens anyway when the step is skipped
    optional: bool = False

    @property
    def short(self) -> str:
        """One line for a skipped step's note."""
        fix = self.install or self.solution or self.note
        return f"missing {self.subject} — needed for {self.affects}" + (f"; fix: {fix}" if fix else "")

    def lines(self) -> list[tuple[str, str]]:
        head = f"  ! Missing {self.subject} — {self.purpose}."
        out = [(head, A_WARN)]
        out.append((f"      needed for : {self.affects}", A_NORMAL))
        if self.install:
            out.append((f"      install    : {self.install}", A_KEY))
        if self.note:
            out.append((f"      note       : {self.note}", A_DIM))
        if self.solution and self.solution != self.install:
            out.append((f"      or run     : {self.solution}", A_KEY))
        if self.fallback:
            out.append((f"      meanwhile  : {self.fallback}", A_DIM))
        return out

    def console(self) -> str:
        """The same warning as coloured plain text (no colour when stdout is not a terminal)."""
        rows = []
        for text, attr in self.lines():
            color = A_KEY if attr == A_KEY else (A_DIM if attr == A_DIM else A_WARN)
            rows.append(c(color, text))
        return "\n".join(rows)


def describe_tool(name: str, affects: str, distro: str) -> Gap:
    """The gap for an absent binary on `distro`, whether or not this host has it."""
    tool = TOOLS.get(name)
    if tool is None:  # not in the catalog: still say what it blocks
        return Gap(
            f"`{name}`",
            "a command this step runs",
            affects,
            solution=SETUP_M0,
            note="not in the tool catalog — add it to tools/scripts/tui/host.py",
        )
    pkg = tool.package(distro)
    install = install_command(pkg, distro) if pkg else ""
    return Gap(
        f"`{name}`", tool.purpose, affects, install=install, solution=tool.solution, note=tool.manual if not pkg else ""
    )


def tool_gap(name: str, affects: str, *, distro: str | None = None) -> Gap | None:
    """The gap for an absent binary, or None when it is installed (on this host's PATH)."""
    if shutil.which(name) is not None:
        return None
    return describe_tool(name, affects, platform_id() if distro is None else distro)


def describe_file(key: str, affects: str, distro: str) -> Gap:
    """The gap for an absent firmware/bootloader file on `distro`, whatever this host has."""
    spec = FILES.get(key)
    if spec is None:  # unknown key: still say what it blocks instead of raising out of a warning path
        return Gap(
            key,
            "a firmware or bootloader file this step needs",
            affects,
            note="unknown file key — add it to FILES and FILE_CANDIDATES in tools/scripts/tui/host.py",
        )
    pkg = spec.package(distro)
    install = install_command(pkg, distro) if pkg else ""
    where = ", ".join(str(p) for p in FILE_CANDIDATES[key][:2])
    note = " ".join(filter(None, (spec.manual if not pkg else "", f"expected at {where}" if where else "")))
    return Gap(
        FILE_LABEL.get(key, key),
        spec.purpose,
        affects,
        install=install,
        solution=spec.solution,
        note=note,
    )


def file_gap(key: str, affects: str, *, distro: str | None = None) -> Gap | None:
    """The gap for an absent firmware/bootloader file, or None when a candidate exists."""
    if any(p.is_file() for p in FILE_CANDIDATES.get(key, ())):
        return None
    return describe_file(key, affects, platform_id() if distro is None else distro)


def kvm_gap(affects: str, *, fallback: str = "falls back to TCG emulation (much slower boots)") -> Gap | None:
    """Why /dev/kvm cannot be used, with the fix. None when KVM is usable or not applicable."""
    if not sys.platform.startswith("linux"):
        return None
    if os.access("/dev/kvm", os.R_OK | os.W_OK):
        return None
    if not Path("/dev/kvm").exists():
        return Gap(
            "KVM (`/dev/kvm`)",
            "hardware-accelerated QEMU boots",
            affects,
            install="sudo modprobe kvm_intel  (or kvm_amd on AMD)",
            solution=SETUP_KVM,
            note="enable Intel VT-x/EPT or AMD-V/SVM in UEFI; inside VMware tick 'Virtualize Intel VT-x/EPT or AMD-V/RVI'",
            fallback=fallback,
        )
    return Gap(
        "access to /dev/kvm",
        "hardware-accelerated QEMU boots",
        affects,
        install="sudo usermod -aG kvm $USER",
        solution=SETUP_KVM,
        note="log out and back in for the new group to apply",
        fallback=fallback,
    )


def perf_gap(affects: str) -> Gap | None:
    """perf_event_paranoid above the repo target (0): profiling and `perf kvm` are blocked."""
    if not sys.platform.startswith("linux"):
        return None
    try:
        level = int(Path("/proc/sys/kernel/perf_event_paranoid").read_text(encoding="utf-8").strip())
    except (OSError, ValueError):
        return None
    if level <= 0:
        return None
    return Gap(
        f"kernel.perf_event_paranoid = {level} (target 0)",
        "perf, perf kvm --guest, samply and rr without root",
        affects,
        install="sudo sysctl kernel.perf_event_paranoid=0",
        solution=SETUP_SYSCTL,
        note="the sysctl command lasts until reboot; the setup.py call persists it",
        fallback="wall-clock suites still run; profiling does not",
        optional=True,
    )


def step_gaps(tools: tuple[str, ...], files: tuple[str, ...], affects: str) -> list[Gap]:
    """Every gap that keeps one step from running: absent binaries, then absent files."""
    gaps = [gap for gap in (tool_gap(name, affects) for name in tools) if gap is not None]
    gaps += [gap for gap in (file_gap(key, affects) for key in files) if gap is not None]
    return gaps


def gaps_lines(gaps: Sequence[Gap], *, heading: str = "Missing prerequisites") -> list[tuple[str, str]]:
    """Warning block for a plan or result dialog."""
    if not gaps:
        return []
    out: list[tuple[str, str]] = [(f"  ! {heading} — {len(gaps)} step(s) will be skipped:", A_ERR), ("", A_NORMAL)]
    for gap in gaps:
        out.extend(gap.lines())
        out.append(("", A_NORMAL))
    return out[:-1]


def print_gaps(gaps: Sequence[Gap], *, heading: str = "Missing prerequisites") -> None:
    for text, attr in gaps_lines(gaps, heading=heading):
        print(c(attr, text) if attr in (A_ERR, A_WARN, A_KEY, A_DIM) else text)
