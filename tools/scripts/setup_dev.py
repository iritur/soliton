#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Interactive Arch Linux development environment setup for Soliton OS.

Implements ADR-024, ADR-025, `docs/research/18-dev-environment-and-testing.md`,
and `docs/plan/22-dev-workflow.md`.

Zero third-party dependencies (pure Python 3.12+ stdlib + `curses` TUI).
Shares `tools/toolchain-pins.toml` with `tools/xtask` and delegates workspace
auditing, Cargo linker setup, and kernel-profile validation to `cargo xtask`.

Usage:
  python3 -I tools/scripts/setup_dev.py                     # interactive curses TUI
  python3 -I tools/scripts/setup_dev.py --check             # audit host readiness only
  python3 -I tools/scripts/setup_dev.py --kvm enable        # enable KVM modules + persist + usermod -aG kvm
  python3 -I tools/scripts/setup_dev.py --kvm disable       # unload/blacklist KVM + remove user from kvm group
  python3 -I tools/scripts/setup_dev.py --tune-sysctl       # inspect/lower perf_event_paranoid now
  python3 -I tools/scripts/setup_dev.py --tune-sysctl --perf-paranoid 0 --yes
  python3 -I tools/scripts/setup_dev.py --profile m0 --dry-run
  python3 -I tools/scripts/setup_dev.py --profile m1 --yes  # non-interactive install
  python3 -I tools/scripts/setup_dev.py --plain             # interactive ANSI fallback
  python3 -I tools/scripts/setup_dev.py --selftest          # verify config & planner
"""

from __future__ import annotations

import argparse
import curses
import grp
import json
import os
import pwd
import shutil
import subprocess
import sys
import tempfile
import tomllib
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parent.parent.parent
PINS_PATH = (REPO_ROOT / "tools" / "toolchain-pins.toml").resolve()
LINT_NO_SHELL = (REPO_ROOT / "tools" / "scripts" / "lint_no_shell.py").resolve()
SYSCTL_DEST = "/etc/sysctl.d/99-soliton-dev.conf"
KVM_LOAD_CONF = "/etc/modules-load.d/99-soliton-kvm.conf"
KVM_DISABLE_CONF = "/etc/modprobe.d/99-soliton-kvm-disable.conf"
VALID_KVM_MODES = ("enable", "disable")
VALID_PERF_LEVELS = (1, 0, -1)
PERF_LEVEL_LABELS: dict[int, str] = {
    1: "1 (rr & samply user+kernel sampling; blocks system-wide CPU tracepoints)",
    0: "0 (recommended: +perf kvm --guest & raw CPU events without root)",
    -1: "-1 (unrestricted: all perf events allowed for single-user dev workstation)",
}


def render_kvm_load_conf(vendor_mod: str) -> str:
    if vendor_mod not in ("kvm_intel", "kvm_amd"):
        raise ValueError(f"unsupported KVM vendor module: {vendor_mod}")
    return (
        "# Soliton OS — auto-load KVM modules at boot (ADR-024)\n"
        "kvm\n"
        f"{vendor_mod}\n"
    )


def render_kvm_disable_conf() -> str:
    return (
        "# Soliton OS — disable KVM kernel modules at boot\n"
        "blacklist kvm\n"
        "blacklist kvm_intel\n"
        "blacklist kvm_amd\n"
        "install kvm /usr/bin/false\n"
    )


def render_sysctl_conf(perf_level: int, kptr_restrict: int = 0) -> str:
    if perf_level not in VALID_PERF_LEVELS:
        raise ValueError(f"unsupported perf_event_paranoid level: {perf_level}")
    return (
        "# Soliton OS development host tuning (ADR-024, docs/plan/22-dev-workflow.md)\n"
        "# Allows perf, perf kvm --guest, samply, and rr without running builds as root.\n"
        f"kernel.perf_event_paranoid = {perf_level}\n"
        f"kernel.kptr_restrict = {kptr_restrict}\n"
    )

# ANSI escape helpers for plain / execution views
RESET = "\033[0m"
BOLD = "\033[1m"
DIM = "\033[2m"
CYAN = "\033[36m"
GREEN = "\033[32m"
YELLOW = "\033[33m"
RED = "\033[31m"
BLUE = "\033[34m"


def use_color() -> bool:
    return sys.stdout.isatty() and os.environ.get("NO_COLOR") is None


def c(code: str, text: str) -> str:
    return f"{code}{text}{RESET}" if use_color() else text


@dataclass(frozen=True)
class GroupSpec:
    group_id: str
    title: str
    milestone: str
    tiers: str
    description: str
    pacman: tuple[str, ...]
    cargo: tuple[str, ...]
    actions: tuple[str, ...]


@dataclass
class HostSnapshot:
    is_arch: bool
    os_name: str
    python_version: str
    installed_pacman: set[str]
    has_rust_conflict: bool
    has_rustup: bool
    rustup_toolchains: set[str]
    kvm_rw: bool
    in_kvm_group: bool
    kvm_session_active: bool
    cpu_virt_module: str | None
    kvm_module_loaded: bool
    kvm_disabled_conf: bool
    virt_env: str
    perf_paranoid: int | None
    kptr_restrict: int | None
    doctor: dict[str, Any] | None
    path_bins: set[str] = field(default_factory=set)


@dataclass(frozen=True)
class PlanStep:
    phase: str
    label: str
    needs_sudo: bool
    kind: str
    args: tuple[str, ...]
    preview: str


# ---------------------------------------------------------------------------
# Hardcoded literal executable runners (zero shell=True, zero dynamic argv[0])
# ---------------------------------------------------------------------------

def _run_pacman(args: list[str], *, capture: bool = False, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["/usr/bin/pacman", *args],
        shell=False,
        capture_output=capture,
        text=True,
        check=check,
    )


def _run_sudo_pacman(args: list[str], *, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["/usr/bin/sudo", "/usr/bin/pacman", *args],
        shell=False,
        check=check,
    )


def _run_rustup(args: list[str], *, capture: bool = False, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["rustup", *args],
        shell=False,
        capture_output=capture,
        text=True,
        check=check,
    )


def _run_cargo(args: list[str], *, capture: bool = False, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["cargo", *args],
        cwd=REPO_ROOT,
        shell=False,
        capture_output=capture,
        text=True,
        check=check,
    )


def _run_opam(args: list[str], *, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(["/usr/bin/opam", *args], shell=False, check=check)


def _run_uv(args: list[str], *, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(["/usr/bin/uv", *args], shell=False, check=check)


def _run_python(args: list[str], *, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(["/usr/bin/python3", "-I", *args], cwd=REPO_ROOT, shell=False, check=check)


def _sudo_install_text(content: str, dest: str) -> None:
    if dest not in {SYSCTL_DEST, KVM_LOAD_CONF, KVM_DISABLE_CONF}:
        raise ValueError(f"disallowed root config destination: {dest}")
    with tempfile.NamedTemporaryFile("w", encoding="utf-8", prefix="soliton-conf-", delete=False) as tf:
        tf.write(content)
        tmp_path = tf.name
    try:
        subprocess.run(
            ["/usr/bin/sudo", "/usr/bin/install", "-m", "0644", tmp_path, dest],
            shell=False,
            check=True,
        )
    finally:
        Path(tmp_path).unlink(missing_ok=True)


def _sudo_remove_conf(dest: str) -> None:
    if dest not in {KVM_LOAD_CONF, KVM_DISABLE_CONF}:
        raise ValueError(f"disallowed root config removal target: {dest}")
    subprocess.run(["/usr/bin/sudo", "/usr/bin/rm", "-f", dest], shell=False, check=True)


def _install_sysctl_conf(perf_level: int, kptr_restrict: int = 0) -> None:
    _sudo_install_text(render_sysctl_conf(perf_level, kptr_restrict), SYSCTL_DEST)
    subprocess.run(
        ["/usr/bin/sudo", "/usr/bin/sysctl", "--load", SYSCTL_DEST],
        shell=False,
        check=True,
    )


def _enable_kvm_modules(vendor_mod: str) -> None:
    if vendor_mod not in ("kvm_intel", "kvm_amd"):
        raise ValueError(f"unsupported KVM vendor module: {vendor_mod}")
    if Path(KVM_DISABLE_CONF).is_file():
        _sudo_remove_conf(KVM_DISABLE_CONF)
    _sudo_install_text(render_kvm_load_conf(vendor_mod), KVM_LOAD_CONF)
    subprocess.run(["/usr/bin/sudo", "/usr/bin/modprobe", "kvm"], shell=False, check=True)
    subprocess.run(["/usr/bin/sudo", "/usr/bin/modprobe", vendor_mod], shell=False, check=True)


def _disable_kvm_modules() -> None:
    for mod in ("kvm_intel", "kvm_amd", "kvm"):
        subprocess.run(["/usr/bin/sudo", "/usr/bin/modprobe", "-r", mod], shell=False, check=False)
    if Path(KVM_LOAD_CONF).is_file():
        _sudo_remove_conf(KVM_LOAD_CONF)
    _sudo_install_text(render_kvm_disable_conf(), KVM_DISABLE_CONF)


def _add_user_kvm_group() -> None:
    user = pwd.getpwuid(os.getuid()).pw_name
    subprocess.run(["/usr/bin/sudo", "/usr/bin/usermod", "-aG", "kvm", user], shell=False, check=True)
    print(c(YELLOW, f"  Note: added `{user}` to group `kvm`. Run `newgrp kvm` or re-login to activate in current shell."))


def _remove_user_kvm_group() -> None:
    user = pwd.getpwuid(os.getuid()).pw_name
    subprocess.run(["/usr/bin/sudo", "/usr/bin/gpasswd", "-d", user, "kvm"], shell=False, check=True)
    print(c(YELLOW, f"  Note: removed `{user}` from group `kvm` (takes full effect on next login)."))


# ---------------------------------------------------------------------------
# Configuration loading & host probing
# ---------------------------------------------------------------------------

def load_pins() -> tuple[dict[str, Any], list[GroupSpec], dict[str, list[str]], dict[str, str]]:
    try:
        PINS_PATH.relative_to(REPO_ROOT)
    except ValueError as exc:
        raise RuntimeError(f"pins path outside repository: {PINS_PATH}") from exc

    with PINS_PATH.open("rb") as fh:
        raw = tomllib.load(fh)

    groups_raw: dict[str, Any] = raw["groups"]
    groups: list[GroupSpec] = []
    for gid, g in groups_raw.items():
        groups.append(
            GroupSpec(
                group_id=gid,
                title=str(g["title"]),
                milestone=str(g["milestone"]),
                tiers=str(g["tiers"]),
                description=str(g["description"]),
                pacman=tuple(str(x) for x in g.get("pacman", [])),
                cargo=tuple(str(x) for x in g.get("cargo", [])),
                actions=tuple(str(x) for x in g.get("actions", [])),
            )
        )
    presets: dict[str, list[str]] = {
        k: [str(x) for x in v] for k, v in raw["presets"].items()
    }
    optional_manual: dict[str, str] = {
        k: str(v) for k, v in raw.get("optional_manual", {}).items()
    }
    return raw, groups, presets, optional_manual


def cargo_crate_binary(spec: str) -> str:
    crate = spec.split("@", 1)[0]
    mapping = {
        "kani-verifier": "cargo-kani",
        "gungraun-runner": "gungraun-runner",
        "cargo-hakari": "cargo-hakari",
        "cargo-vet": "cargo-vet",
        "cargo-mutants": "cargo-mutants",
        "cargo-llvm-lines": "cargo-llvm-lines",
    }
    return mapping.get(crate, crate)


def find_bin(name: str) -> bool:
    if shutil.which(name):
        return True
    home = Path.home()
    for d in (home / ".cargo" / "bin", home / ".local" / "bin", home / ".opam" / "default" / "bin"):
        if (d / name).is_file():
            return True
    return False


def probe_host(pins: dict[str, Any], *, run_xtask: bool = True) -> HostSnapshot:
    os_name = "Unknown Linux"
    is_arch = Path("/etc/arch-release").exists()
    os_release = Path("/etc/os-release")
    if os_release.is_file():
        for line in os_release.read_text(encoding="utf-8", errors="ignore").splitlines():
            if line.startswith("PRETTY_NAME="):
                os_name = line.split("=", 1)[1].strip().strip('"')
                if "Arch" in os_name:
                    is_arch = True
                break

    installed_pacman: set[str] = set()
    if Path("/usr/bin/pacman").is_file():
        res = _run_pacman(["-Qq"], capture=True, check=False)
        if res.returncode == 0:
            installed_pacman = {line.strip() for line in res.stdout.splitlines() if line.strip()}

    has_rust_conflict = "rust" in installed_pacman
    has_rustup = "rustup" in installed_pacman or find_bin("rustup")

    rustup_toolchains: set[str] = set()
    if has_rustup:
        res = _run_rustup(["toolchain", "list"], capture=True, check=False)
        if res.returncode == 0:
            for line in res.stdout.splitlines():
                tok = line.strip().split()[0] if line.strip() else ""
                if tok:
                    rustup_toolchains.add(tok)

    kvm_rw = False
    try:
        with open("/dev/kvm", "r+b", buffering=0):
            kvm_rw = True
    except OSError:
        kvm_rw = False

    user_name = pwd.getpwuid(os.getuid()).pw_name
    in_kvm_group = False
    kvm_session_active = False
    try:
        kvm_entry = grp.getgrnam("kvm")
        kvm_session_active = kvm_entry.gr_gid in os.getgroups()
        in_kvm_group = kvm_session_active or (user_name in kvm_entry.gr_mem)
    except KeyError:
        in_kvm_group = False
        kvm_session_active = False

    cpu_virt_module: str | None = None
    cpuinfo = Path("/proc/cpuinfo")
    if cpuinfo.is_file():
        for line in cpuinfo.read_text(encoding="utf-8", errors="ignore").splitlines():
            if line.startswith("flags"):
                tokens = set(line.split(":", 1)[1].split())
                if "vmx" in tokens:
                    cpu_virt_module = "kvm_intel"
                elif "svm" in tokens:
                    cpu_virt_module = "kvm_amd"
                break

    kvm_module_loaded = False
    proc_mods = Path("/proc/modules")
    if proc_mods.is_file():
        loaded = {
            line.split()[0]
            for line in proc_mods.read_text(encoding="utf-8", errors="ignore").splitlines()
            if line.strip()
        }
        kvm_module_loaded = bool(loaded & {"kvm", "kvm_intel", "kvm_amd"})

    kvm_disabled_conf = Path(KVM_DISABLE_CONF).is_file()

    virt_env = "none"
    if Path("/usr/bin/systemd-detect-virt").is_file():
        vr = subprocess.run(
            ["/usr/bin/systemd-detect-virt"],
            shell=False,
            capture_output=True,
            text=True,
            check=False,
        )
        if vr.stdout.strip():
            virt_env = vr.stdout.strip()

    perf_paranoid: int | None = None
    pfile = Path("/proc/sys/kernel/perf_event_paranoid")
    if pfile.is_file():
        try:
            perf_paranoid = int(pfile.read_text(encoding="utf-8").strip())
        except ValueError:
            perf_paranoid = None

    kptr_restrict: int | None = None
    kfile = Path("/proc/sys/kernel/kptr_restrict")
    if kfile.is_file():
        try:
            kptr_restrict = int(kfile.read_text(encoding="utf-8").strip())
        except ValueError:
            kptr_restrict = None

    doctor_data: dict[str, Any] | None = None
    if run_xtask and find_bin("cargo"):
        res = _run_cargo(
            ["run", "--quiet", "--package", "soliton-xtask", "--bin", "soliton-xtask", "--", "doctor", "--json"],
            capture=True,
            check=False,
        )
        if res.returncode == 0 and res.stdout.strip().startswith("{"):
            try:
                doctor_data = json.loads(res.stdout)
            except json.JSONDecodeError:
                doctor_data = None

    return HostSnapshot(
        is_arch=is_arch,
        os_name=os_name,
        python_version=f"{sys.version_info.major}.{sys.version_info.minor}.{sys.version_info.micro}",
        installed_pacman=installed_pacman,
        has_rust_conflict=has_rust_conflict,
        has_rustup=has_rustup,
        rustup_toolchains=rustup_toolchains,
        kvm_rw=kvm_rw,
        in_kvm_group=in_kvm_group,
        kvm_session_active=kvm_session_active,
        cpu_virt_module=cpu_virt_module,
        kvm_module_loaded=kvm_module_loaded,
        kvm_disabled_conf=kvm_disabled_conf,
        virt_env=virt_env,
        perf_paranoid=perf_paranoid,
        kptr_restrict=kptr_restrict,
        doctor=doctor_data,
    )


def group_status(
    g: GroupSpec,
    snap: HostSnapshot,
    pins: dict[str, Any],
    target_perf: int = 0,
    kvm_mode: str = "enable",
) -> tuple[str, int, int]:
    """Returns ('OK'|'PARTIAL'|'MISS', ready_count, total_count)."""
    total = 0
    ready = 0
    for pkg in g.pacman:
        total += 1
        if pkg in snap.installed_pacman:
            ready += 1
    for cspec in g.cargo:
        total += 1
        if find_bin(cargo_crate_binary(cspec)):
            ready += 1
    rust_cfg = pins["rust"]
    for act in g.actions:
        if act == "rustup_sync":
            total += 2
            if any(tc.startswith(rust_cfg["stable"]) for tc in snap.rustup_toolchains):
                ready += 1
            if any(tc.startswith(rust_cfg["nightly"]) for tc in snap.rustup_toolchains):
                ready += 1
        elif act == "opam_herd7":
            total += 1
            if find_bin("herd7"):
                ready += 1
        elif act == "uv_labgrid":
            total += 1
            if find_bin("labgrid-client"):
                ready += 1
        elif act == "sysctl_perf":
            total += 2
            if snap.perf_paranoid is not None and snap.perf_paranoid <= target_perf:
                ready += 1
            if snap.kptr_restrict is not None and snap.kptr_restrict <= 0:
                ready += 1
        elif act == "kvm_toggle":
            total += 2
            if kvm_mode == "enable":
                if snap.kvm_rw and snap.kvm_module_loaded and not snap.kvm_disabled_conf:
                    ready += 1
                if snap.in_kvm_group:
                    ready += 1
            else:
                if (not snap.kvm_module_loaded) and snap.kvm_disabled_conf:
                    ready += 1
                if not snap.in_kvm_group:
                    ready += 1
        elif act == "xtask_setup_cargo":
            total += 1
            cfg = (REPO_ROOT / ".cargo" / "config.toml")
            if cfg.is_file() and ("fuse-ld=mold" in cfg.read_text(encoding="utf-8") or not find_bin("mold")):
                ready += 1
        elif act == "xtask_verify_env":
            total += 1
            if snap.doctor is not None and snap.doctor.get("missing_m0", 1) == 0:
                ready += 1
        elif act == "kani_setup":
            total += 1
            if find_bin("cargo-kani") and (Path.home() / ".kani").is_dir():
                ready += 1

    if total == 0 or ready == total:
        return "OK", ready, total
    if ready == 0:
        return "MISS", ready, total
    return "PARTIAL", ready, total


# ---------------------------------------------------------------------------
# Execution plan builder
# ---------------------------------------------------------------------------

def build_kvm_steps(snap: HostSnapshot, kvm_mode: str) -> list[PlanStep]:
    if kvm_mode not in VALID_KVM_MODES:
        raise ValueError(f"unsupported kvm mode: {kvm_mode}")
    steps: list[PlanStep] = []
    if kvm_mode == "enable":
        if snap.cpu_virt_module is not None:
            need_mod = (
                (not snap.kvm_module_loaded)
                or (not snap.kvm_rw)
                or snap.kvm_disabled_conf
                or (not Path(KVM_LOAD_CONF).is_file())
            )
            if need_mod:
                steps.append(
                    PlanStep(
                        phase="Host KVM",
                        label=f"Enable & persist KVM modules (`kvm`, `{snap.cpu_virt_module}` -> {KVM_LOAD_CONF})",
                        needs_sudo=True,
                        kind="kvm_enable",
                        args=(snap.cpu_virt_module,),
                        preview=(
                            f"sudo rm -f {KVM_DISABLE_CONF} && sudo install -m 0644 <conf> {KVM_LOAD_CONF} "
                            f"&& sudo modprobe kvm && sudo modprobe {snap.cpu_virt_module}"
                        ),
                    )
                )
        if not snap.in_kvm_group:
            steps.append(
                PlanStep(
                    phase="Host KVM",
                    label="Add current user to `kvm` group (`usermod -aG kvm`)",
                    needs_sudo=True,
                    kind="kvm_group_add",
                    args=(),
                    preview="sudo usermod -aG kvm $USER",
                )
            )
    else:
        if snap.kvm_module_loaded or (not snap.kvm_disabled_conf) or Path(KVM_LOAD_CONF).is_file():
            steps.append(
                PlanStep(
                    phase="Host KVM",
                    label=f"Unload KVM modules & persist blacklist ({KVM_DISABLE_CONF})",
                    needs_sudo=True,
                    kind="kvm_disable",
                    args=(),
                    preview=(
                        f"sudo modprobe -r kvm_intel kvm_amd kvm; sudo rm -f {KVM_LOAD_CONF} "
                        f"&& sudo install -m 0644 <blacklist> {KVM_DISABLE_CONF}"
                    ),
                )
            )
        if snap.in_kvm_group:
            steps.append(
                PlanStep(
                    phase="Host KVM",
                    label="Remove current user from `kvm` group (`gpasswd -d $USER kvm`)",
                    needs_sudo=True,
                    kind="kvm_group_remove",
                    args=(),
                    preview="sudo gpasswd -d $USER kvm",
                )
            )
    return steps


def build_plan(
    selected_ids: set[str],
    groups: list[GroupSpec],
    snap: HostSnapshot,
    pins: dict[str, Any],
    target_perf: int = 0,
    kvm_mode: str = "enable",
) -> list[PlanStep]:
    steps: list[PlanStep] = []
    chosen = [g for g in groups if g.group_id in selected_ids]

    # 1. Handle Arch `rust` -> `rustup` conflict explicitly before pacman batch.
    want_pacman: list[str] = []
    for g in chosen:
        for pkg in g.pacman:
            if pkg not in snap.installed_pacman and pkg not in want_pacman:
                want_pacman.append(pkg)

    if "rustup" in want_pacman and snap.has_rust_conflict:
        steps.append(
            PlanStep(
                phase="Arch pacman",
                label="Remove conflicting Arch `rust` package before installing `rustup`",
                needs_sudo=True,
                kind="pacman_remove",
                args=("rust",),
                preview="sudo pacman -R --noconfirm rust",
            )
        )

    if want_pacman:
        steps.append(
            PlanStep(
                phase="Arch pacman",
                label=f"Install {len(want_pacman)} Arch packages via pacman",
                needs_sudo=True,
                kind="pacman_install",
                args=tuple(want_pacman),
                preview="sudo pacman -S --needed " + " ".join(want_pacman),
            )
        )

    # 2. Rustup pinned stable + isolated nightly toolchains (ADR-006).
    chosen_actions = [act for g in chosen for act in g.actions]
    rust_cfg = pins["rust"]
    if "rustup_sync" in chosen_actions:
        stable = str(rust_cfg["stable"])
        nightly = str(rust_cfg["nightly"])
        st_comps = tuple(str(x) for x in rust_cfg["stable_components"])
        st_targets = tuple(str(x) for x in rust_cfg["stable_targets"])
        ni_comps = tuple(str(x) for x in rust_cfg["nightly_components"])
        ni_targets = tuple(str(x) for x in rust_cfg["nightly_targets"])

        steps.append(
            PlanStep(
                phase="Rust toolchains",
                label=f"Install pinned stable Rust {stable} + components & bare-metal targets",
                needs_sudo=False,
                kind="rustup_toolchain",
                args=(stable, ",".join(st_comps), ",".join(st_targets)),
                preview=(
                    f"rustup toolchain install {stable} --component {','.join(st_comps)} "
                    f"--target {','.join(st_targets)} && rustup default {stable}"
                ),
            )
        )
        steps.append(
            PlanStep(
                phase="Rust toolchains",
                label=f"Install isolated pinned nightly {nightly} (`-Zbuild-std`, Miri, sanitizers)",
                needs_sudo=False,
                kind="rustup_nightly",
                args=(nightly, ",".join(ni_comps), ",".join(ni_targets)),
                preview=(
                    f"rustup toolchain install {nightly} --profile minimal "
                    f"--component {','.join(ni_comps)} --target {','.join(ni_targets)}"
                ),
            )
        )

    # 3. Cargo-only crates not shipped in Arch [extra].
    want_cargo: list[str] = []
    for g in chosen:
        for cspec in g.cargo:
            if not find_bin(cargo_crate_binary(cspec)) and cspec not in want_cargo:
                want_cargo.append(cspec)
    for cspec in want_cargo:
        crate, ver = cspec.split("@", 1) if "@" in cspec else (cspec, "")
        steps.append(
            PlanStep(
                phase="Cargo tools",
                label=f"Install {cspec} (via cargo-binstall with cargo install --locked fallback)",
                needs_sudo=False,
                kind="cargo_tool",
                args=(crate, ver),
                preview=(
                    f"cargo binstall --no-confirm {cspec}  "
                    f"|| cargo install --locked {crate} --version {ver}"
                ),
            )
        )

    # 4. Special verification / HIL / sysctl actions.
    if "kani_setup" in chosen_actions and not (Path.home() / ".kani").is_dir():
        steps.append(
            PlanStep(
                phase="Formal & verification",
                label="Bootstrap Kani toolchain & CBMC backend (`cargo kani setup`)",
                needs_sudo=False,
                kind="kani_setup",
                args=(),
                preview="cargo kani setup",
            )
        )
    if "opam_herd7" in chosen_actions and not find_bin("herd7"):
        steps.append(
            PlanStep(
                phase="Formal & verification",
                label="Initialize opam (if needed) and install `herdtools7` (`herd7` <2 s ring litmus)",
                needs_sudo=False,
                kind="opam_herd7",
                args=(),
                preview="opam init --disable-sandboxing -y && opam install -y herdtools7",
            )
        )
    if "uv_labgrid" in chosen_actions and not find_bin("labgrid-client"):
        steps.append(
            PlanStep(
                phase="HIL & host tuning",
                label="Install Labgrid bare-metal HIL controller via `uv tool install`",
                needs_sudo=False,
                kind="uv_labgrid",
                args=(),
                preview="uv tool install labgrid",
            )
        )
    if "kvm_toggle" in chosen_actions:
        steps.extend(build_kvm_steps(snap, kvm_mode))
    if "sysctl_perf" in chosen_actions:
        need_perf = snap.perf_paranoid is None or snap.perf_paranoid > target_perf
        need_kptr = snap.kptr_restrict is None or snap.kptr_restrict > 0
        if need_perf or need_kptr or not Path(SYSCTL_DEST).is_file():
            steps.append(
                PlanStep(
                    phase="Host sysctl tuning",
                    label=(
                        f"Persist {SYSCTL_DEST} "
                        f"(perf_event_paranoid={target_perf}, kptr_restrict=0) & apply live"
                    ),
                    needs_sudo=True,
                    kind="sysctl_perf",
                    args=(str(target_perf), "0"),
                    preview=(
                        f"sudo install -m 0644 <conf: perf_event_paranoid={target_perf}, kptr_restrict=0> "
                        f"{SYSCTL_DEST} && sudo sysctl --load {SYSCTL_DEST}"
                    ),
                )
            )

    # 5. Workspace configuration & xtask verification.
    if "xtask_setup_cargo" in chosen_actions:
        steps.append(
            PlanStep(
                phase="Workspace (xtask)",
                label="Configure fast host linker in `.cargo/config.toml` via `cargo xtask setup-cargo`",
                needs_sudo=False,
                kind="xtask_setup_cargo",
                args=(),
                preview="cargo xtask setup-cargo",
            )
        )
    if "xtask_verify_env" in chosen_actions:
        steps.append(
            PlanStep(
                phase="Workspace (xtask)",
                label="Run `lint_no_shell.py --selftest`, `cargo xtask selftest`, and `cargo xtask doctor`",
                needs_sudo=False,
                kind="xtask_verify_env",
                args=(),
                preview="python3 -I tools/scripts/lint_no_shell.py --selftest && cargo xtask selftest && cargo xtask doctor",
            )
        )

    return steps


def execute_step(step: PlanStep) -> None:
    if step.kind == "pacman_remove":
        _run_sudo_pacman(["-R", "--noconfirm", *step.args])
    elif step.kind == "pacman_install":
        _run_sudo_pacman(["-S", "--needed", *step.args])
    elif step.kind == "rustup_toolchain":
        tc, comps, targets = step.args
        argv = ["toolchain", "install", tc]
        for comp in comps.split(","):
            if comp:
                argv.extend(["--component", comp])
        for tgt in targets.split(","):
            if tgt:
                argv.extend(["--target", tgt])
        _run_rustup(argv)
        _run_rustup(["default", tc])
    elif step.kind == "rustup_nightly":
        tc, comps, targets = step.args
        argv = ["toolchain", "install", tc, "--profile", "minimal"]
        for comp in comps.split(","):
            if comp:
                argv.extend(["--component", comp])
        for tgt in targets.split(","):
            if tgt:
                argv.extend(["--target", tgt])
        _run_rustup(argv)
    elif step.kind == "cargo_tool":
        crate, ver = step.args
        spec = f"{crate}@{ver}" if ver else crate
        if find_bin("cargo-binstall"):
            res = _run_cargo(["binstall", "--no-confirm", spec], check=False)
            if res.returncode == 0:
                return
            print(c(YELLOW, f"  cargo-binstall fallback -> compiling {spec} from source via cargo install --locked"))
        argv = ["install", "--locked", crate]
        if ver:
            argv.extend(["--version", ver])
        _run_cargo(argv)
    elif step.kind == "kani_setup":
        _run_cargo(["kani", "setup"])
    elif step.kind == "opam_herd7":
        if not (Path.home() / ".opam").is_dir():
            _run_opam(["init", "--disable-sandboxing", "--bare", "-y"])
            _run_opam(["switch", "create", "default", "ocaml-base-compiler", "-y"])
        _run_opam(["install", "-y", "herdtools7"])
    elif step.kind == "uv_labgrid":
        _run_uv(["tool", "install", "labgrid"])
    elif step.kind == "kvm_enable":
        _enable_kvm_modules(step.args[0])
    elif step.kind == "kvm_disable":
        _disable_kvm_modules()
    elif step.kind == "kvm_group_add":
        _add_user_kvm_group()
    elif step.kind == "kvm_group_remove":
        _remove_user_kvm_group()
    elif step.kind == "sysctl_perf":
        perf_level = int(step.args[0]) if step.args else 0
        kptr_val = int(step.args[1]) if len(step.args) > 1 else 0
        _install_sysctl_conf(perf_level, kptr_val)
    elif step.kind == "xtask_setup_cargo":
        _run_cargo(["xtask", "setup-cargo"])
    elif step.kind == "xtask_verify_env":
        _run_python([str(LINT_NO_SHELL), "--selftest"])
        _run_cargo(["xtask", "selftest"])
        _run_cargo(["xtask", "doctor"], check=False)
    else:
        raise ValueError(f"unknown step kind: {step.kind}")


# ---------------------------------------------------------------------------
# Pretty ANSI box output (check mode, dry-run, execution stream, plain TUI)
# ---------------------------------------------------------------------------

def print_banner(title: str, subtitle: str) -> None:
    width = max(78, len(title) + 4, len(subtitle) + 4)
    print(c(CYAN, "╭" + "─" * (width - 2) + "╮"))
    print(c(CYAN, "│ ") + c(BOLD, f"{title:<{width - 4}}") + c(CYAN, " │"))
    print(c(CYAN, "│ ") + c(DIM, f"{subtitle:<{width - 4}}") + c(CYAN, " │"))
    print(c(CYAN, "╰" + "─" * (width - 2) + "╯"))


def print_audit_table(
    groups: list[GroupSpec],
    snap: HostSnapshot,
    pins: dict[str, Any],
    optional_manual: dict[str, str],
    target_perf: int = 0,
    kvm_mode: str = "enable",
) -> int:
    doc = snap.doctor
    score = (
        f"{doc['passed']}/{doc['total']} doctor checks ready (M0 missing: {doc['missing_m0']})"
        if doc
        else "xtask doctor unavailable"
    )
    print_banner(
        "Soliton OS — Arch Linux Development Environment Audit (ADR-024 / ADR-025)",
        f"Host: {snap.os_name} (virt={snap.virt_env}) · Python {snap.python_version} · {score}",
    )
    print()
    for g in groups:
        st, ready, total = group_status(g, snap, pins, target_perf, kvm_mode)
        color = GREEN if st == "OK" else (YELLOW if st == "PARTIAL" else RED)
        badge = c(color + BOLD, f"[{st:<7}]")
        print(f"  {badge} {c(BOLD, g.title):<56} {ready:>2}/{total:<2}  ({g.milestone} · {g.tiers})")
        if st != "OK":
            missing_p = [p for p in g.pacman if p not in snap.installed_pacman]
            missing_c = [cs for cs in g.cargo if not find_bin(cargo_crate_binary(cs))]
            if missing_p:
                print(c(DIM, f"             pacman missing: {', '.join(missing_p)}"))
            if missing_c:
                print(c(DIM, f"             cargo  missing: {', '.join(missing_c)}"))

    print()
    if snap.has_rust_conflict:
        print(c(YELLOW, "  ! Arch `rust` package detected — setup will swap `rust` -> `rustup`."))
    if snap.cpu_virt_module is None:
        hint = (
            "In VMware: shut down VM -> Processors -> check `Virtualize Intel VT-x/EPT or AMD-V/RVI` (`vhv.enable = TRUE`)."
            if snap.virt_env == "vmware"
            else "Enable Intel VT-x (+ VT-d) or AMD-V/SVM (+ IOMMU) in UEFI/BIOS."
        )
        print(c(YELLOW, f"  ! CPU exposes neither `vmx` nor `svm` (virt={snap.virt_env}) — /dev/kvm cannot load yet."))
        print(c(DIM, f"    {hint}"))
    elif (not snap.kvm_rw) or (not snap.in_kvm_group):
        print(
            c(
                YELLOW,
                f"  ! KVM ({snap.cpu_virt_module}): /dev/kvm={'rw' if snap.kvm_rw else 'missing'}, "
                f"kvm-group={'yes' if snap.in_kvm_group else 'no'}.",
            )
        )
        print(c(DIM, "    Fix now: python3 -I tools/scripts/setup_dev.py --kvm enable"))
    if snap.perf_paranoid is not None and snap.perf_paranoid > target_perf:
        print(
            c(
                YELLOW,
                f"  ! kernel.perf_event_paranoid = {snap.perf_paranoid} (target <= {target_perf}; "
                f"kptr_restrict = {snap.kptr_restrict}).",
            )
        )
        print(
            c(
                DIM,
                f"    Fix now (persists across reboot): python3 -I tools/scripts/setup_dev.py "
                f"--tune-sysctl --perf-paranoid {target_perf}",
            )
        )
    print(c(DIM, "\n  Optional AUR / upstream tools (never auto-installed without explicit choice):"))
    for k, note in optional_manual.items():
        have = c(GREEN, "installed") if find_bin(k) else c(DIM, "not installed")
        print(f"    • {k:<10} [{have}] — {note}")
    print()

    if doc is not None:
        return 0 if doc.get("missing_m0", 1) == 0 else 1
    return 1


def print_plan_summary(steps: list[PlanStep]) -> None:
    print_banner(
        f"Execution Plan — {len(steps)} step(s)",
        "Review every command carefully before executing (zero shell scripts, argv-only)",
    )
    if not steps:
        print(c(GREEN, "\n  Everything selected is already installed and verified.\n"))
        return
    print()
    for i, st in enumerate(steps, 1):
        sudo_tag = c(YELLOW, " [sudo]") if st.needs_sudo else ""
        print(f"  {c(BOLD, f'[{i:02d}]')} {c(CYAN, st.phase)} — {st.label}{sudo_tag}")
        print(c(DIM, f"       $ {st.preview}"))
    print()


def run_steps_with_progress(steps: list[PlanStep], *, dry_run: bool) -> int:
    print_plan_summary(steps)
    if dry_run or not steps:
        if dry_run:
            print(c(YELLOW, "Dry-run complete: no host packages or files were modified."))
        return 0

    failed: list[tuple[PlanStep, str]] = []
    total = len(steps)
    for idx, step in enumerate(steps, 1):
        print(c(BLUE + BOLD, f"\n━━━ [{idx}/{total}] {step.phase}: {step.label} ━━━"))
        print(c(DIM, f"$ {step.preview}\n"))
        try:
            execute_step(step)
            print(c(GREEN, f"✓ Step {idx}/{total} completed."))
        except subprocess.CalledProcessError as exc:
            msg = f"exit code {exc.returncode}"
            print(c(RED, f"✗ Step {idx}/{total} failed ({msg})."))
            failed.append((step, msg))
            if step.kind in {"pacman_remove", "pacman_install"}:
                print(c(RED, "Aborting remaining steps because package installation failed."))
                break
        except Exception as exc:  # noqa: BLE001 — a step's arbitrary failure must not abort the run summary
            print(c(RED, f"✗ Step {idx}/{total} error: {exc}"))
            failed.append((step, str(exc)))

    print()
    if failed:
        print_banner("Setup finished with errors", f"{len(failed)} of {total} steps failed")
        for st, msg in failed:
            print(c(RED, f"  ✗ {st.label}: {msg}"))
        return 1

    print_banner("Soliton development environment ready", "All selected steps completed cleanly")
    return 0


# ---------------------------------------------------------------------------
# Full-screen interactive curses TUI with dialogs
# ---------------------------------------------------------------------------

def _init_colors() -> None:
    if not curses.has_colors():
        return
    curses.start_color()
    curses.use_default_colors()
    curses.init_pair(1, curses.COLOR_CYAN, -1)     # borders / headers
    curses.init_pair(2, curses.COLOR_GREEN, -1)    # OK
    curses.init_pair(3, curses.COLOR_YELLOW, -1)   # PARTIAL / warnings
    curses.init_pair(4, curses.COLOR_RED, -1)      # MISS
    curses.init_pair(5, curses.COLOR_BLACK, curses.COLOR_CYAN)  # active highlight
    curses.init_pair(6, curses.COLOR_WHITE, curses.COLOR_BLUE)  # title bar


def _draw_box(win: Any, y: int, x: int, h: int, w: int, title: str = "", attr: int = 0) -> None:
    if h < 3 or w < 4:
        return
    max_y, max_x = win.getmaxyx()
    h = min(h, max_y - y)
    w = min(w, max_x - x)
    if h < 3 or w < 4:
        return
    win.addstr(y, x, "╭" + "─" * (w - 2) + "╮", attr)
    for row in range(y + 1, y + h - 1):
        win.addstr(row, x, "│", attr)
        win.addstr(row, x + w - 1, "│", attr)
    try:
        win.addstr(y + h - 1, x, "╰" + "─" * (w - 2) + "╯", attr)
    except curses.error:
        pass
    if title and len(title) + 4 < w:
        win.addstr(y, x + 2, f" {title} ", attr | curses.A_BOLD)


def _safe_addnstr(win: Any, y: int, x: int, text: str, width: int, attr: int = 0) -> None:
    max_y, max_x = win.getmaxyx()
    if y < 0 or y >= max_y or x < 0 or x >= max_x or width <= 0:
        return
    clipped = text[: max(0, min(width, max_x - x - 1))]
    try:
        win.addstr(y, x, clipped, attr)
    except curses.error:
        pass


def _tui_welcome_dialog(stdscr: Any, snap: HostSnapshot) -> str:
    """Dialog 1: preset & action chooser. Returns 'm0'|'m1'|'full'|'custom'|'audit'|'quit'."""
    items = [
        ("m0", "1. M0 Foundations  (Recommended first setup)", "Rust 1.100.1 + isolated nightly, mold/sccache, Python tools, KVM/OVMF/Limine, nextest/deny, gungraun/Linux baselines"),
        ("m1", "2. M1 Kernel & Verification Stack", "Everything in M0 + GDB/LLDB, cargo-llvm-lines, cargo-hack, cargo-fuzz, cargo-mutants, opam/herd7, Kani"),
        ("full", "3. Full M0–M5 Stack  (Complete environment)", "Everything in M1 + cargo-vet, cargo-llvm-cov, Z3, Labgrid HIL, and host perf/KVM sysctl tuning"),
        ("custom", "4. Custom Component Selection", "Open the interactive checkbox dialog to pick individual Arch/Cargo/xtask groups"),
        ("audit", "5. Run Host Doctor Audit Only", "Inspect current readiness via `cargo xtask doctor` without installing anything"),
        ("quit", "6. Exit", "Leave without making any changes"),
    ]
    idx = 0
    doc = snap.doctor
    score = (
        f"Doctor: {doc['passed']}/{doc['total']} ready (M0 missing: {doc['missing_m0']})"
        if doc
        else "Doctor: not yet built"
    )
    while True:
        stdscr.erase()
        h, w = stdscr.getmaxyx()
        _safe_addnstr(stdscr, 0, 0, " Soliton OS — Arch Linux Dev Environment Setup ".ljust(w - 1), w, curses.color_pair(6) | curses.A_BOLD)
        info = f"Host: {snap.os_name} · Python {snap.python_version} · KVM={'rw' if snap.kvm_rw else 'no'} · perf_paranoid={snap.perf_paranoid} · {score}"
        _safe_addnstr(stdscr, 1, 1, info, w - 2, curses.color_pair(1))

        bw = min(w - 4, 92)
        bh = min(h - 5, 19)
        by = max(3, (h - bh) // 2)
        bx = max(2, (w - bw) // 2)
        _draw_box(stdscr, by, bx, bh, bw, "Choose Setup Profile (ADR-024 / ADR-025)", curses.color_pair(1))

        for i, (_, label, _) in enumerate(items):
            row = by + 2 + i * 2
            if row >= by + bh - 4:
                break
            attr = curses.color_pair(5) | curses.A_BOLD if i == idx else curses.A_NORMAL
            _safe_addnstr(stdscr, row, bx + 3, f" {label:<{bw - 8}} ", bw - 6, attr)

        desc = items[idx][2]
        _safe_addnstr(stdscr, by + bh - 3, bx + 3, f"Detail: {desc}", bw - 6, curses.color_pair(3))
        _safe_addnstr(stdscr, h - 1, 1, " ↑/↓ Move · Enter Select · 1-5 Quick Pick · q/Esc Quit ", w - 2, curses.A_REVERSE)
        stdscr.refresh()

        ch = stdscr.getch()
        if ch in (ord("q"), ord("Q"), 27):
            return "quit"
        if ch in (curses.KEY_UP, ord("k")):
            idx = (idx - 1) % len(items)
        elif ch in (curses.KEY_DOWN, ord("j")):
            idx = (idx + 1) % len(items)
        elif ch in (curses.KEY_ENTER, 10, 13):
            return items[idx][0]
        elif ch in (ord("1"), ord("2"), ord("3"), ord("4"), ord("5"), ord("6")):
            return items[ch - ord("1")][0]


def _tui_checkbox_dialog(
    stdscr: Any,
    groups: list[GroupSpec],
    selected: set[str],
    presets: dict[str, list[str]],
    snap: HostSnapshot,
    pins: dict[str, Any],
    optional_manual: dict[str, str],
    target_perf: int,
    kvm_mode: str,
) -> tuple[str, set[str], int, str]:
    """Dialog 2: split-pane checkbox selector + inspector. Returns ('preview'|'back'|'quit', selected, target_perf, kvm_mode)."""
    idx = 0
    while True:
        stdscr.erase()
        h, w = stdscr.getmaxyx()
        _safe_addnstr(
            stdscr,
            0,
            0,
            f" Soliton Dev Setup — Select ({len(selected)}/{len(groups)} · KVM={kvm_mode} · perf={target_perf}) ".ljust(w - 1),
            w,
            curses.color_pair(6) | curses.A_BOLD,
        )

        left_w = max(36, int(w * 0.56))
        right_w = max(24, w - left_w - 3)
        pane_h = max(10, h - 3)

        _draw_box(stdscr, 1, 1, pane_h, left_w, "Component Groups", curses.color_pair(1))
        _draw_box(stdscr, 1, left_w + 2, pane_h, right_w, "Inspector", curses.color_pair(1))

        visible = pane_h - 3
        scroll = max(0, idx - visible + 1)
        for row_i, g in enumerate(groups[scroll : scroll + visible]):
            gi = scroll + row_i
            st, ready, total = group_status(g, snap, pins, target_perf, kvm_mode)
            mark = "x" if g.group_id in selected else " "
            y = 2 + row_i
            line = f"[{mark}] {g.title}"
            badge = f"{st:<4} {ready:>2}/{total:<2}"
            if gi == idx:
                _safe_addnstr(stdscr, y, 3, f"{line:<{left_w - 15}} {badge}", left_w - 4, curses.color_pair(5) | curses.A_BOLD)
            else:
                _safe_addnstr(stdscr, y, 3, line, left_w - 16, curses.A_NORMAL)
                bcol = curses.color_pair(2) if st == "OK" else (curses.color_pair(3) if st == "PARTIAL" else curses.color_pair(4))
                _safe_addnstr(stdscr, y, left_w - 11, badge, 10, bcol | curses.A_BOLD)

        # Right inspector pane for highlighted group
        cur = groups[idx]
        ry = 2
        rx = left_w + 4
        rw = right_w - 4
        _safe_addnstr(stdscr, ry, rx, cur.title, rw, curses.A_BOLD | curses.color_pair(1))
        ry += 1
        _safe_addnstr(stdscr, ry, rx, f"Milestone: {cur.milestone}  ·  Tiers: {cur.tiers}", rw, curses.color_pair(3))
        ry += 2
        # Word-wrap description
        words = cur.description.split()
        buf = ""
        for word in words:
            if len(buf) + len(word) + 1 > rw:
                _safe_addnstr(stdscr, ry, rx, buf, rw)
                ry += 1
                buf = word
            else:
                buf = f"{buf} {word}".strip()
        if buf:
            _safe_addnstr(stdscr, ry, rx, buf, rw)
            ry += 2

        if cur.pacman and ry < pane_h - 1:
            _safe_addnstr(stdscr, ry, rx, f"Arch pacman ({len(cur.pacman)}):", rw, curses.A_BOLD)
            ry += 1
            for pkg in cur.pacman:
                if ry >= pane_h - 1:
                    break
                have = pkg in snap.installed_pacman
                sym = "✓" if have else "✗"
                col = curses.color_pair(2) if have else curses.color_pair(4)
                _safe_addnstr(stdscr, ry, rx + 1, f"{sym} {pkg}", rw - 1, col)
                ry += 1
            ry += 1

        if cur.cargo and ry < pane_h - 1:
            _safe_addnstr(stdscr, ry, rx, f"Cargo crates ({len(cur.cargo)}):", rw, curses.A_BOLD)
            ry += 1
            for cspec in cur.cargo:
                if ry >= pane_h - 1:
                    break
                have = find_bin(cargo_crate_binary(cspec))
                sym = "✓" if have else "✗"
                col = curses.color_pair(2) if have else curses.color_pair(4)
                _safe_addnstr(stdscr, ry, rx + 1, f"{sym} {cspec}", rw - 1, col)
                ry += 1
            ry += 1

        if cur.actions and ry < pane_h - 1:
            _safe_addnstr(stdscr, ry, rx, "Actions:", rw, curses.A_BOLD)
            ry += 1
            for act in cur.actions:
                if ry >= pane_h - 1:
                    break
                if act == "kvm_toggle":
                    mod_txt = snap.cpu_virt_module or f"no vmx/svm ({snap.virt_env})"
                    kvm_ok = (snap.kvm_rw and snap.in_kvm_group) if kvm_mode == "enable" else ((not snap.kvm_module_loaded) and snap.kvm_disabled_conf and (not snap.in_kvm_group))
                    _safe_addnstr(
                        stdscr,
                        ry,
                        rx + 1,
                        f"{'✓' if kvm_ok else '✗'} KVM ({mod_txt}): /dev/kvm={'rw' if snap.kvm_rw else 'no'} -> {kvm_mode} (press 'v')",
                        rw - 1,
                        curses.color_pair(2) if kvm_ok else curses.color_pair(3),
                    )
                    ry += 1
                    if ry < pane_h - 1:
                        grp_ok = snap.in_kvm_group if kvm_mode == "enable" else (not snap.in_kvm_group)
                        _safe_addnstr(
                            stdscr,
                            ry,
                            rx + 1,
                            f"{'✓' if grp_ok else '✗'} kvm group (usermod): {'member' if snap.in_kvm_group else 'not member'}",
                            rw - 1,
                            curses.color_pair(2) if grp_ok else curses.color_pair(3),
                        )
                        ry += 1
                elif act == "sysctl_perf":
                    ok_p = snap.perf_paranoid is not None and snap.perf_paranoid <= target_perf
                    sym = "✓" if ok_p else "✗"
                    col = curses.color_pair(2) if ok_p else curses.color_pair(3)
                    _safe_addnstr(
                        stdscr,
                        ry,
                        rx + 1,
                        f"{sym} perf_event_paranoid: {snap.perf_paranoid} -> {target_perf} (press 'p' to cycle)",
                        rw - 1,
                        col,
                    )
                    ry += 1
                    if ry < pane_h - 1:
                        ok_k = snap.kptr_restrict is not None and snap.kptr_restrict <= 0
                        _safe_addnstr(
                            stdscr,
                            ry,
                            rx + 1,
                            f"{'✓' if ok_k else '✗'} kptr_restrict: {snap.kptr_restrict} -> 0",
                            rw - 1,
                            curses.color_pair(2) if ok_k else curses.color_pair(3),
                        )
                        ry += 1
                else:
                    _safe_addnstr(stdscr, ry, rx + 1, f"• {act}", rw - 1, curses.color_pair(1))
                    ry += 1

        if ry + 2 < pane_h:
            _safe_addnstr(stdscr, pane_h - 2, rx, f"Manual AUR: {', '.join(optional_manual.keys())}", rw, curses.A_DIM)

        footer = " ↑/↓ Move · Space Toggle · v:KVM(en/dis) · p:Perf(1/0/-1) · 1:M0 2:M1 3:Full · a/n · Enter:Preview · q:Quit "
        _safe_addnstr(stdscr, h - 1, 1, footer, w - 2, curses.A_REVERSE)
        stdscr.refresh()

        ch = stdscr.getch()
        if ch in (ord("q"), ord("Q")):
            return "quit", selected, target_perf, kvm_mode
        if ch in (ord("b"), ord("B"), 27):
            return "back", selected, target_perf, kvm_mode
        if ch in (curses.KEY_UP, ord("k")):
            idx = (idx - 1) % len(groups)
        elif ch in (curses.KEY_DOWN, ord("j")):
            idx = (idx + 1) % len(groups)
        elif ch == ord(" "):
            gid = groups[idx].group_id
            if gid in selected:
                selected.remove(gid)
            else:
                selected.add(gid)
        elif ch in (ord("v"), ord("V")):
            kvm_mode = "disable" if kvm_mode == "enable" else "enable"
        elif ch in (ord("p"), ord("P")):
            cur_i = VALID_PERF_LEVELS.index(target_perf) if target_perf in VALID_PERF_LEVELS else 1
            target_perf = VALID_PERF_LEVELS[(cur_i + 1) % len(VALID_PERF_LEVELS)]
        elif ch == ord("1"):
            selected = set(presets["m0"])
        elif ch == ord("2"):
            selected = set(presets["m1"])
        elif ch == ord("3"):
            selected = set(presets["full"])
        elif ch in (ord("a"), ord("A")):
            selected = {g.group_id for g in groups}
        elif ch in (ord("n"), ord("N")):
            selected.clear()
        elif ch in (curses.KEY_ENTER, 10, 13):
            return "preview", selected, target_perf, kvm_mode


def _tui_confirm_dialog(stdscr: Any, steps: list[PlanStep]) -> str:
    """Dialog 3: scrollable plan preview & confirmation modal. Returns 'install'|'dry_run'|'back'|'quit'."""
    buttons = [("install", "Install Now"), ("dry_run", "Dry-Run Print"), ("back", "Back"), ("quit", "Cancel")]
    b_idx = 0
    scroll = 0
    while True:
        stdscr.erase()
        h, w = stdscr.getmaxyx()
        _safe_addnstr(
            stdscr,
            0,
            0,
            f" Soliton Dev Setup — Confirm Execution Plan ({len(steps)} step(s)) ".ljust(w - 1),
            w,
            curses.color_pair(6) | curses.A_BOLD,
        )

        bw = max(50, w - 4)
        bh = max(12, h - 3)
        _draw_box(stdscr, 1, 2, bh, bw, "Commands To Run (zero shell scripts, argv-only)", curses.color_pair(1))

        lines: list[tuple[str, int]] = []
        if not steps:
            lines.append(("All selected components are already present and up to date!", curses.color_pair(2) | curses.A_BOLD))
        else:
            for i, st in enumerate(steps, 1):
                tag = " [sudo]" if st.needs_sudo else ""
                lines.append((f"[{i:02d}] {st.phase}: {st.label}{tag}", curses.A_BOLD | (curses.color_pair(3) if st.needs_sudo else curses.color_pair(1))))
                lines.append((f"     $ {st.preview}", curses.A_NORMAL))

        view_h = bh - 5
        max_scroll = max(0, len(lines) - view_h)
        scroll = min(scroll, max_scroll)
        for row_i, (text, attr) in enumerate(lines[scroll : scroll + view_h]):
            _safe_addnstr(stdscr, 2 + row_i, 4, text, bw - 4, attr)

        # Button bar
        by = bh - 2
        bx = 4
        for i, (_, label) in enumerate(buttons):
            attr = curses.color_pair(5) | curses.A_BOLD if i == b_idx else curses.A_REVERSE
            btn_txt = f" [ {label} ] "
            _safe_addnstr(stdscr, by, bx, btn_txt, bw - bx, attr)
            bx += len(btn_txt) + 2

        _safe_addnstr(stdscr, h - 1, 1, " ↑/↓ Scroll · ←/→ Choose Action · Enter Confirm · Esc Back ", w - 2, curses.A_REVERSE)
        stdscr.refresh()

        ch = stdscr.getch()
        if ch in (ord("q"), ord("Q")):
            return "quit"
        if ch == 27:
            return "back"
        if ch in (curses.KEY_UP, ord("k")):
            scroll = max(0, scroll - 1)
        elif ch in (curses.KEY_DOWN, ord("j")):
            scroll = min(max_scroll, scroll + 1)
        elif ch in (curses.KEY_LEFT, ord("h")):
            b_idx = (b_idx - 1) % len(buttons)
        elif ch in (curses.KEY_RIGHT, ord("l"), 9):
            b_idx = (b_idx + 1) % len(buttons)
        elif ch in (curses.KEY_ENTER, 10, 13):
            return buttons[b_idx][0]


def run_curses_tui(
    groups: list[GroupSpec],
    presets: dict[str, list[str]],
    snap: HostSnapshot,
    pins: dict[str, Any],
    optional_manual: dict[str, str],
    target_perf: int,
    kvm_mode: str,
) -> tuple[str, list[PlanStep]]:
    """Drives the multi-dialog curses flow and returns ('install'|'dry_run'|'audit'|'quit', steps)."""

    def _main(stdscr: Any) -> tuple[str, list[PlanStep]]:
        curses.curs_set(0)
        stdscr.keypad(True)
        _init_colors()
        selected: set[str] = set(presets["m0"])
        perf_level = target_perf
        cur_kvm = kvm_mode

        while True:
            choice = _tui_welcome_dialog(stdscr, snap)
            if choice == "quit":
                return "quit", []
            if choice == "audit":
                return "audit", []
            if choice in presets:
                selected = set(presets[choice])

            while True:
                act, selected, perf_level, cur_kvm = _tui_checkbox_dialog(
                    stdscr, groups, selected, presets, snap, pins, optional_manual, perf_level, cur_kvm
                )
                if act == "quit":
                    return "quit", []
                if act == "back":
                    break
                steps = build_plan(selected, groups, snap, pins, perf_level, cur_kvm)
                confirm = _tui_confirm_dialog(stdscr, steps)
                if confirm == "quit":
                    return "quit", []
                if confirm == "back":
                    continue
                return confirm, steps

    return curses.wrapper(_main)


def run_plain_interactive(
    groups: list[GroupSpec],
    presets: dict[str, list[str]],
    snap: HostSnapshot,
    pins: dict[str, Any],
    optional_manual: dict[str, str],
    target_perf: int,
    kvm_mode: str,
) -> tuple[str, list[PlanStep]]:
    print_audit_table(groups, snap, pins, optional_manual, target_perf, kvm_mode)
    print("Choose setup preset:")
    print("  [1] M0 Foundations (Recommended)")
    print("  [2] M1 Kernel & Verification (+ host KVM & perf sysctl tuning)")
    print("  [3] Full M0-M5 Stack")
    print(f"  [4] Tune host sysctl + KVM ({kvm_mode}, perf_event_paranoid -> {target_perf})")
    print("  [5] Enable KVM (modprobe + persist + usermod -aG kvm)")
    print("  [6] Disable KVM (unload + blacklist + remove from kvm group)")
    print("  [7] Dry-run M0 plan")
    print("  [q] Quit")
    ans = input("\nSelection [1]: ").strip().lower() or "1"
    if ans == "q":
        return "quit", []
    if ans == "7":
        return "dry_run", build_plan(set(presets["m0"]), groups, snap, pins, target_perf, kvm_mode)
    if ans == "5":
        steps = build_kvm_steps(snap, "enable")
    elif ans == "6":
        steps = build_kvm_steps(snap, "disable")
    elif ans == "4":
        steps = build_plan({"host_tuning"}, groups, snap, pins, target_perf, kvm_mode)
    else:
        key = {"1": "m0", "2": "m1", "3": "full"}.get(ans, "m0")
        steps = build_plan(set(presets[key]), groups, snap, pins, target_perf, kvm_mode)
    print_plan_summary(steps)
    go = input("Proceed with installation? [y/N]: ").strip().lower()
    if go in ("y", "yes"):
        return "install", steps
    return "quit", []


# ---------------------------------------------------------------------------
# Self-test (non-mutating)
# ---------------------------------------------------------------------------

def run_selftest() -> int:
    pins, groups, presets, optional_manual = load_pins()
    group_ids = {g.group_id for g in groups}
    for pname, gids in presets.items():
        missing = [g for g in gids if g not in group_ids]
        if missing:
            raise SystemExit(f"SELFTEST FAILED: preset {pname!r} references unknown groups {missing!r}")

    # Synthetic clean-room host snapshot verifying conflict handling & plan generation.
    fake_snap = HostSnapshot(
        is_arch=True,
        os_name="Arch Linux (selftest)",
        python_version="3.14.10",
        installed_pacman={"rust", "git", "python"},
        has_rust_conflict=True,
        has_rustup=False,
        rustup_toolchains=set(),
        kvm_rw=False,
        in_kvm_group=False,
        kvm_session_active=False,
        cpu_virt_module="kvm_intel",
        kvm_module_loaded=False,
        kvm_disabled_conf=True,
        virt_env="none",
        perf_paranoid=2,
        kptr_restrict=1,
        doctor=None,
    )
    for lvl in VALID_PERF_LEVELS:
        rendered = render_sysctl_conf(lvl, 0)
        assert f"kernel.perf_event_paranoid = {lvl}" in rendered
    assert "kvm_intel" in render_kvm_load_conf("kvm_intel")
    assert "blacklist kvm" in render_kvm_disable_conf()
    assert "host_tuning" in presets["m1"] and "host_tuning" in presets["full"]
    steps_full = build_plan(set(presets["full"]), groups, fake_snap, pins, target_perf=0, kvm_mode="enable")
    kinds = [s.kind for s in steps_full]
    assert "pacman_remove" in kinds, "expected rust->rustup conflict removal step"
    assert "pacman_install" in kinds, "expected pacman batch install step"
    assert "rustup_toolchain" in kinds and "rustup_nightly" in kinds, "expected both rustup toolchains"
    assert "sysctl_perf" in kinds and "kvm_enable" in kinds and "kvm_group_add" in kinds, "expected sysctl + KVM enable + usermod steps"
    assert "xtask_setup_cargo" in kinds and "xtask_verify_env" in kinds, "expected xtask handoff steps"
    assert "rr" in optional_manual and "schbench" in optional_manual, "expected AUR guidance entries"

    active_kvm_snap = HostSnapshot(
        is_arch=True,
        os_name="Arch Linux (selftest-disable)",
        python_version="3.14.10",
        installed_pacman=set(),
        has_rust_conflict=False,
        has_rustup=True,
        rustup_toolchains=set(),
        kvm_rw=True,
        in_kvm_group=True,
        kvm_session_active=True,
        cpu_virt_module="kvm_intel",
        kvm_module_loaded=True,
        kvm_disabled_conf=False,
        virt_env="none",
        perf_paranoid=0,
        kptr_restrict=0,
        doctor=None,
    )
    dis_kinds = [s.kind for s in build_kvm_steps(active_kvm_snap, "disable")]
    assert dis_kinds == ["kvm_disable", "kvm_group_remove"], f"unexpected disable steps: {dis_kinds}"

    # Real non-mutating probe on this host (exercises `cargo xtask doctor --json`).
    # The bridge compiles tools/xtask on first use, so an environment without a warm
    # cargo cache (fresh CI runner) may not produce doctor JSON — tolerate that here
    # and assert only when the bridge is available. `verify.py --tier 2` still gates
    # the doctor output itself via `xtask selftest` + `cargo test --workspace`.
    real_snap = probe_host(pins, run_xtask=True)
    if real_snap.doctor is None:
        print(
            "setup_dev selftest: xtask doctor bridge unavailable in this environment "
            "(no warm cargo cache) — doctor assertions skipped"
        )
    else:
        assert real_snap.doctor["toolchain_pin_sync"] is True, "rust-toolchain.toml drift detected"

    print(
        f"setup_dev selftest: OK ({len(groups)} groups, {len(presets)} presets, "
        f"full-plan={len(steps_full)} steps, doctor={real_snap.doctor['passed']}/{real_snap.doctor['total']})"
    )
    return 0


# ---------------------------------------------------------------------------
# Entry point
# ---------------------------------------------------------------------------

def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Soliton OS — Arch Linux development & testing environment setup (ADR-024 / ADR-025)."
    )
    parser.add_argument("--check", action="store_true", help="Audit host readiness and exit (no changes).")
    parser.add_argument("--profile", choices=["m0", "m1", "full"], help="Select preset non-interactively.")
    parser.add_argument(
        "--kvm",
        choices=["enable", "disable"],
        default=None,
        help="Enable KVM (modprobe + /etc/modules-load.d + usermod -aG kvm) or disable KVM (unload + blacklist + gpasswd -d).",
    )
    parser.add_argument(
        "--tune-sysctl",
        action="store_true",
        help="Check and apply host perf/KVM sysctl tuning (/etc/sysctl.d/99-soliton-dev.conf) only.",
    )
    parser.add_argument(
        "--perf-paranoid",
        type=int,
        choices=[1, 0, -1],
        default=None,
        help="Target kernel.perf_event_paranoid value: 1 (rr/samply), 0 (+perf kvm, default), -1 (unrestricted).",
    )
    parser.add_argument("--dry-run", action="store_true", help="Show the exact commands without executing.")
    parser.add_argument("--yes", action="store_true", help="Run non-interactively without confirmation.")
    parser.add_argument("--plain", action="store_true", help="Use plain ANSI interactive prompts instead of curses.")
    parser.add_argument("--selftest", action="store_true", help="Verify pins, planner, and xtask JSON bridge.")
    args = parser.parse_args(argv)

    if args.selftest:
        return run_selftest()

    pins, groups, presets, optional_manual = load_pins()
    default_perf = int(pins.get("host_sysctl", {}).get("perf_event_paranoid", 0))
    target_perf = default_perf if args.perf_paranoid is None else args.perf_paranoid
    kvm_mode = args.kvm or "enable"
    snap = probe_host(pins, run_xtask=True)

    if args.check:
        rc = print_audit_table(groups, snap, pins, optional_manual, target_perf, kvm_mode)
        sys.stdout.flush()
        if find_bin("cargo"):
            _run_cargo(["xtask", "doctor"], check=False)
        return rc

    if not snap.is_arch:
        print(c(YELLOW, f"Warning: detected `{snap.os_name}` — this setup targets Arch Linux (`pacman`)."))

    if args.kvm and not args.profile and not args.tune_sysctl:
        print_banner(
            f"Host KVM Control — {args.kvm.upper()}",
            f"CPU virt={snap.cpu_virt_module or 'none'} (env={snap.virt_env}) · /dev/kvm={'rw' if snap.kvm_rw else 'missing'} · kvm-group={'yes' if snap.in_kvm_group else 'no'}",
        )
        if args.kvm == "enable" and snap.cpu_virt_module is None:
            print(
                c(
                    YELLOW,
                    "\n  ! Warning: CPU exposes neither `vmx` nor `svm` — kernel KVM modules cannot load until virtualization is exposed.",
                )
            )
            if snap.virt_env == "vmware":
                print(c(DIM, "    VMware fix: shut down VM -> Processors -> check `Virtualize Intel VT-x/EPT or AMD-V/RVI` (`vhv.enable = TRUE`)."))
            else:
                print(c(DIM, "    BIOS/UEFI fix: enable Intel VT-x (+ VT-d) or AMD-V/SVM (+ IOMMU)."))
            print(c(DIM, "    Still ensuring `usermod -aG kvm $USER` so permissions are ready once enabled.\n"))
        steps = build_kvm_steps(snap, args.kvm)
        if args.dry_run or not steps:
            return run_steps_with_progress(steps, dry_run=args.dry_run)
        if not args.yes:
            print_plan_summary(steps)
            if not sys.stdin.isatty():
                print(c(RED, "Non-interactive stdin without --yes; aborting."))
                return 2
            ans = input(f"Apply KVM `{args.kvm}` now? [y/N]: ").strip().lower()
            if ans not in ("y", "yes"):
                print("Cancelled.")
                return 0
        return run_steps_with_progress(steps, dry_run=False)

    if args.tune_sysctl:
        print_banner(
            "Host Sysctl Tuning Check",
            f"Current: perf_event_paranoid={snap.perf_paranoid}, kptr_restrict={snap.kptr_restrict}  ->  Target: {target_perf}, 0",
        )
        print(c(DIM, f"  Level meaning: {PERF_LEVEL_LABELS[target_perf]}\n"))
        steps = build_plan({"host_tuning"}, groups, snap, pins, target_perf, kvm_mode)
        if args.dry_run or not steps:
            return run_steps_with_progress(steps, dry_run=args.dry_run)
        if not args.yes:
            print_plan_summary(steps)
            if not sys.stdin.isatty():
                print(c(RED, "Non-interactive stdin without --yes; aborting."))
                return 2
            ans = input("Apply host sysctl & KVM tuning now? [y/N]: ").strip().lower()
            if ans not in ("y", "yes"):
                print("Cancelled.")
                return 0
        return run_steps_with_progress(steps, dry_run=False)

    if args.profile:
        steps = build_plan(set(presets[args.profile]), groups, snap, pins, target_perf, kvm_mode)
        if args.dry_run:
            return run_steps_with_progress(steps, dry_run=True)
        if not args.yes:
            print_plan_summary(steps)
            if not sys.stdin.isatty():
                print(c(RED, "Non-interactive stdin without --yes; aborting."))
                return 2
            ans = input("Execute these steps now? [y/N]: ").strip().lower()
            if ans not in ("y", "yes"):
                print("Cancelled.")
                return 0
        return run_steps_with_progress(steps, dry_run=False)

    # Interactive mode: full-screen curses dialogs on a real TTY, ANSI fallback otherwise.
    use_curses = (not args.plain) and sys.stdin.isatty() and sys.stdout.isatty()
    if use_curses:
        action, steps = run_curses_tui(groups, presets, snap, pins, optional_manual, target_perf, kvm_mode)
    else:
        action, steps = run_plain_interactive(groups, presets, snap, pins, optional_manual, target_perf, kvm_mode)

    if action == "quit":
        print("Cancelled — no changes made.")
        return 0
    if action == "audit":
        rc = print_audit_table(groups, snap, pins, optional_manual, target_perf, kvm_mode)
        sys.stdout.flush()
        if find_bin("cargo"):
            _run_cargo(["xtask", "doctor"], check=False)
        return rc
    return run_steps_with_progress(steps, dry_run=(action == "dry_run"))


if __name__ == "__main__":
    raise SystemExit(main())
