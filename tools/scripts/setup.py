#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Interactive cross-platform build & development environment setup for Soliton OS.

Implements ADR-024, ADR-025, `docs/research/18-dev-environment-and-testing.md`,
and `docs/plan/22-dev-workflow.md`.

Profiles:
  - `build` (cross-platform: Linux, macOS, Windows, FreeBSD, generic):
      Minimal stable-only environment to build Soliton from source (`cargo build --workspace`):
      host C/linker driver, git, rustup, and the pinned stable Rust toolchain + bare-metal
      targets matching `rust-toolchain.toml`. No nightly, Miri, QEMU/KVM, sysctl, or dev tools.
  - `dev` / `m0`, `m1`, `full` (Arch Linux & Ubuntu):
      Full contributor development, verification, benchmarking, VM boot, and host tuning stacks.

Zero third-party dependencies (pure Python 3.12+ stdlib + optional `curses` TUI with
automatic ANSI fallback on Windows and non-TTY terminals). Shares `tools/toolchain-pins.toml`
with `tools/xtask` and loads cross-platform / Ubuntu mappings from `tools/setup-platforms.toml`.

Usage:
  python3 -I tools/scripts/setup.py                          # interactive profile dialog
  python3 -I tools/scripts/setup.py --profile build          # minimal source-build setup (any OS)
  python3 -I tools/scripts/setup.py --profile build --dry-run
  python3 -I tools/scripts/setup.py --profile dev --yes      # Arch/Ubuntu M0 dev setup
  python3 -I tools/scripts/setup.py --profile m1 --yes       # Arch/Ubuntu M1 kernel & verify setup
  python3 -I tools/scripts/setup.py --profile full --dry-run # Arch/Ubuntu full M0-M5 stack
  python3 -I tools/scripts/setup.py --check                  # audit host readiness only
  python3 -I tools/scripts/setup.py --check --profile build  # audit minimal build readiness only
  python3 -I tools/scripts/setup.py --kvm enable|disable     # Linux KVM modules + kvm group
  python3 -I tools/scripts/setup.py --tune-sysctl            # Linux perf/kptr sysctl tuning
  python3 -I tools/scripts/setup.py --plain                  # plain ANSI interactive prompts
  python3 -I tools/scripts/setup.py --selftest               # verify pins, catalogs, & planners
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import tomllib
import urllib.parse
import urllib.request
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

# Guard Unix-only stdlib modules so `setup.py` runs cleanly on Windows and minimal builds.
_curses: Any
try:
    import curses as _curses_mod

    _curses = _curses_mod
except ImportError:
    _curses = None

_grp: Any
_pwd: Any
try:
    import grp as _grp_mod
    import pwd as _pwd_mod

    _grp = _grp_mod
    _pwd = _pwd_mod
except ImportError:
    _grp = None
    _pwd = None

REPO_ROOT = Path(__file__).resolve().parent.parent.parent
PINS_PATH = (REPO_ROOT / "tools" / "toolchain-pins.toml").resolve()
PLATFORMS_PATH = (REPO_ROOT / "tools" / "setup-platforms.toml").resolve()
LINT_NO_SHELL = (REPO_ROOT / "tools" / "scripts" / "lint_no_shell.py").resolve()

SYSCTL_DEST = "/etc/sysctl.d/99-soliton-dev.conf"
KVM_LOAD_CONF = "/etc/modules-load.d/99-soliton-kvm.conf"
KVM_DISABLE_CONF = "/etc/modprobe.d/99-soliton-kvm-disable.conf"
CARGO_SETUP_MARKER = "# --- machine-local linker (added by cargo xtask setup-cargo) ---"

DEV_SUPPORTED_PLATFORMS = frozenset({"arch", "ubuntu"})
LINUX_PLATFORMS = frozenset({"arch", "ubuntu", "debian", "fedora", "opensuse", "alpine"})
VALID_KVM_MODES = ("enable", "disable")
VALID_PERF_LEVELS = (1, 0, -1)
PERF_LEVEL_LABELS: dict[int, str] = {
    1: "1 (rr & samply user+kernel sampling; blocks system-wide CPU tracepoints)",
    0: "0 (recommended: +perf kvm --guest & raw CPU events without root)",
    -1: "-1 (unrestricted: all perf events allowed for single-user dev workstation)",
}

PKG_MANAGER_LABELS: dict[str, str] = {
    "pacman": "Arch pacman",
    "apt": "Ubuntu/Debian apt",
    "dnf": "Fedora/RHEL dnf",
    "zypper": "openSUSE zypper",
    "apk": "Alpine apk",
    "pkg": "FreeBSD pkg",
    "brew": "macOS Homebrew",
    "winget": "Windows winget",
    "none": "System packages",
}

RUSTUP_DIST_BASE = "https://static.rust-lang.org/rustup/dist"
RUSTUP_DOWNLOAD_HOST = "static.rust-lang.org"
# SSRF boundary (CWE-918): rustup-init URLs are pinned scheme+host plus a validated triple
# segment. _fetch_rustup_url re-validates the URL and the final (post-redirect) URL per
# request and refuses any resolved address that is not global unicast, so no interpolated
# component, redirect, or DNS rebinding can point a fetch at intranet, metadata, loopback,
# or link-local services.
RUSTUP_URL_RE = re.compile(
    r"^https://static\.rust-lang\.org/rustup/dist/[A-Za-z0-9_.-]+/(rustup-init|rustup-init\.exe)(\.sha256)?$"
)


def _assert_global_unicast(host: str) -> None:
    """Refuse hosts whose DNS resolution contains any non-global-unicast address."""
    import ipaddress
    import socket

    infos = socket.getaddrinfo(host, 443, proto=socket.IPPROTO_TCP)
    for info in infos:
        addr = ipaddress.ip_address(info[4][0])
        if not addr.is_global or addr.is_loopback or addr.is_link_local or addr.is_multicast:
            raise RuntimeError(
                f"rustup download host resolved to a forbidden address ({addr}); refusing fetch"
            )


def _fetch_rustup_url(url: str, *, timeout: float) -> bytes:
    """Fetch bytes from a rustup dist URL inside the pinned SSRF boundary."""

    class _PinnedRedirectHandler(urllib.request.HTTPRedirectHandler):
        """Re-validate every redirect hop against the pinned scheme/host/URL boundary."""

        def redirect_request(self, req, fp, code, msg, headers, newurl):
            new_parsed = urllib.parse.urlsplit(str(newurl))
            if (
                new_parsed.scheme != "https"
                or new_parsed.hostname != RUSTUP_DOWNLOAD_HOST
                or not RUSTUP_URL_RE.fullmatch(str(newurl))
            ):
                raise RuntimeError(f"rustup download redirected outside pinned boundary: {newurl!r}")
            return super().redirect_request(req, fp, code, msg, headers, newurl)

    if not RUSTUP_URL_RE.fullmatch(url):
        raise RuntimeError(f"rustup download URL failed allow-list validation: {url!r}")
    parsed = urllib.parse.urlsplit(url)
    if parsed.scheme != "https" or parsed.hostname != RUSTUP_DOWNLOAD_HOST:
        raise RuntimeError(f"rustup download host outside pinned allow-list: {url!r}")
    _assert_global_unicast(parsed.hostname)
    opener = urllib.request.build_opener(_PinnedRedirectHandler())
    with opener.open(url, timeout=timeout) as resp:
        final = urllib.parse.urlsplit(resp.geturl())
        if final.scheme != "https" or final.hostname != RUSTUP_DOWNLOAD_HOST:
            raise RuntimeError(f"rustup download final URL outside pinned host: {resp.geturl!r}")
        return resp.read()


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
    category: str  # "build" | "dev"
    packages_by_platform: dict[str, tuple[str, ...]]
    cargo_by_platform: dict[str, tuple[str, ...]]
    actions_by_platform: dict[str, tuple[str, ...]]

    def packages_for(self, plat: str) -> tuple[str, ...]:
        return self.packages_by_platform.get(plat, ())

    def cargo_for(self, plat: str) -> tuple[str, ...]:
        if plat in self.cargo_by_platform:
            return self.cargo_by_platform[plat]
        return self.cargo_by_platform.get("default", ())

    def actions_for(self, plat: str) -> tuple[str, ...]:
        if plat in self.actions_by_platform:
            return self.actions_by_platform[plat]
        return self.actions_by_platform.get("default", ())


@dataclass
class HostSnapshot:
    platform_id: str  # arch|ubuntu|debian|fedora|opensuse|alpine|macos|windows|freebsd|generic
    pkg_manager: str  # pacman|apt|dnf|zypper|apk|pkg|brew|winget|none
    os_name: str
    arch: str
    python_version: str
    installed_pkgs: set[str]
    has_host_cc: bool
    has_git: bool
    has_rust_conflict: bool
    rust_conflict_pkgs: tuple[str, ...]
    has_rustup: bool
    apt_has_rustup: bool
    rustup_toolchains: set[str]
    rustup_targets: dict[str, set[str]]
    rustup_components: dict[str, set[str]]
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

    @property
    def is_linux(self) -> bool:
        return self.platform_id in LINUX_PLATFORMS or (
            self.platform_id == "generic" and sys.platform.startswith("linux")
        )

    @property
    def is_arch(self) -> bool:
        return self.platform_id == "arch"

    @property
    def supports_dev(self) -> bool:
        return self.platform_id in DEV_SUPPORTED_PLATFORMS


@dataclass(frozen=True)
class PlanStep:
    phase: str
    label: str
    needs_sudo: bool
    kind: str
    args: tuple[str, ...]
    preview: str


# ---------------------------------------------------------------------------
# Path discovery & literal executable runners (argv-only, zero shell, ADR-025)
# ---------------------------------------------------------------------------

def _extra_bin_dirs() -> tuple[Path, ...]:
    home = Path.home()
    dirs: list[Path] = [
        home / ".cargo" / "bin",
        home / ".local" / "bin",
        home / ".opam" / "default" / "bin",
    ]
    if sys.platform == "darwin":
        dirs.extend(
            [
                Path("/opt/homebrew/opt/rustup/bin"),
                Path("/usr/local/opt/rustup/bin"),
                Path("/opt/homebrew/bin"),
                Path("/usr/local/bin"),
            ]
        )
    elif sys.platform != "win32":
        dirs.extend([Path("/usr/sbin"), Path("/sbin")])
    return tuple(dirs)


def resolve_bin(name: str) -> str | None:
    found = shutil.which(name)
    if found:
        return found
    candidates = (name, f"{name}.exe") if sys.platform == "win32" and not name.endswith(".exe") else (name,)
    for d in _extra_bin_dirs():
        for cand in candidates:
            p = d / cand
            if p.is_file():
                return str(p)
    return None


def find_bin(name: str) -> bool:
    return resolve_bin(name) is not None


def _require_bin(name: str) -> str:
    resolved = resolve_bin(name)
    if resolved is None:
        raise FileNotFoundError(f"required executable `{name}` was not found on PATH")
    return resolved


def _is_root_user() -> bool:
    geteuid = getattr(os, "geteuid", None)
    return callable(geteuid) and int(geteuid()) == 0


def _sudo_prefix() -> list[str]:
    if _is_root_user():
        return []
    return [_require_bin("sudo")]


def _current_username() -> str:
    if _pwd is not None:
        getuid = getattr(os, "getuid", None)
        if callable(getuid):
            return str(_pwd.getpwuid(int(getuid())).pw_name)
    return os.environ.get("USER") or os.environ.get("USERNAME") or "unknown"


def _run_pacman(args: list[str], *, capture: bool = False, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [_require_bin("pacman"), *args],
        shell=False,
        capture_output=capture,
        text=True,
        check=check,
    )


def _run_sudo_pacman(args: list[str], *, check: bool = True) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run(
        [*_sudo_prefix(), _require_bin("pacman"), *args],
        shell=False,
        check=check,
    )


def _run_sudo_apt(args: list[str], *, check: bool = True) -> subprocess.CompletedProcess[bytes]:
    env = dict(os.environ)
    env.setdefault("DEBIAN_FRONTEND", "noninteractive")
    return subprocess.run(
        [*_sudo_prefix(), _require_bin("apt-get"), *args],
        shell=False,
        env=env,
        check=check,
    )


def _run_sudo_dnf(args: list[str], *, check: bool = True) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run([*_sudo_prefix(), _require_bin("dnf"), *args], shell=False, check=check)


def _run_sudo_zypper(args: list[str], *, check: bool = True) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run([*_sudo_prefix(), _require_bin("zypper"), *args], shell=False, check=check)


def _run_sudo_apk(args: list[str], *, check: bool = True) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run([*_sudo_prefix(), _require_bin("apk"), *args], shell=False, check=check)


def _run_sudo_pkg(args: list[str], *, check: bool = True) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run([*_sudo_prefix(), _require_bin("pkg"), *args], shell=False, check=check)


def _run_brew(args: list[str], *, capture: bool = False, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [_require_bin("brew"), *args],
        shell=False,
        capture_output=capture,
        text=True,
        check=check,
    )


def _run_winget(args: list[str], *, check: bool = True) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run([_require_bin("winget"), *args], shell=False, check=check)


def _run_rustup(args: list[str], *, capture: bool = False, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [_require_bin("rustup"), *args],
        shell=False,
        capture_output=capture,
        text=True,
        check=check,
    )


def _run_cargo(args: list[str], *, capture: bool = False, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [_require_bin("cargo"), *args],
        cwd=REPO_ROOT,
        shell=False,
        capture_output=capture,
        text=True,
        check=check,
    )


def _run_opam(args: list[str], *, check: bool = True) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run([_require_bin("opam"), *args], shell=False, check=check)


def _run_pipx(args: list[str], *, check: bool = True) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run([_require_bin("pipx"), *args], shell=False, check=check)


def _run_uv(args: list[str], *, check: bool = True) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run([_require_bin("uv"), *args], shell=False, check=check)


def _run_python(args: list[str], *, check: bool = True) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run([sys.executable, "-I", *args], cwd=REPO_ROOT, shell=False, check=check)


def _sudo_install_text(content: str, dest: str) -> None:
    if dest not in {SYSCTL_DEST, KVM_LOAD_CONF, KVM_DISABLE_CONF}:
        raise ValueError(f"disallowed root config destination: {dest}")
    with tempfile.NamedTemporaryFile("w", encoding="utf-8", prefix="soliton-conf-", delete=False) as tf:
        tf.write(content)
        tmp_path = tf.name
    try:
        subprocess.run(
            [*_sudo_prefix(), _require_bin("install"), "-m", "0644", tmp_path, dest],
            shell=False,
            check=True,
        )
    finally:
        Path(tmp_path).unlink(missing_ok=True)


def _sudo_remove_conf(dest: str) -> None:
    if dest not in {KVM_LOAD_CONF, KVM_DISABLE_CONF}:
        raise ValueError(f"disallowed root config removal target: {dest}")
    subprocess.run([*_sudo_prefix(), _require_bin("rm"), "-f", dest], shell=False, check=True)


def _install_sysctl_conf(perf_level: int, kptr_restrict: int = 0) -> None:
    _sudo_install_text(render_sysctl_conf(perf_level, kptr_restrict), SYSCTL_DEST)
    subprocess.run(
        [*_sudo_prefix(), _require_bin("sysctl"), "--load", SYSCTL_DEST],
        shell=False,
        check=True,
    )


def _enable_kvm_modules(vendor_mod: str) -> None:
    if vendor_mod not in ("kvm_intel", "kvm_amd"):
        raise ValueError(f"unsupported KVM vendor module: {vendor_mod}")
    if Path(KVM_DISABLE_CONF).is_file():
        _sudo_remove_conf(KVM_DISABLE_CONF)
    _sudo_install_text(render_kvm_load_conf(vendor_mod), KVM_LOAD_CONF)
    modprobe = _require_bin("modprobe")
    subprocess.run([*_sudo_prefix(), modprobe, "kvm"], shell=False, check=True)
    subprocess.run([*_sudo_prefix(), modprobe, vendor_mod], shell=False, check=True)


def _disable_kvm_modules() -> None:
    modprobe = _require_bin("modprobe")
    for mod in ("kvm_intel", "kvm_amd", "kvm"):
        subprocess.run([*_sudo_prefix(), modprobe, "-r", mod], shell=False, check=False)
    if Path(KVM_LOAD_CONF).is_file():
        _sudo_remove_conf(KVM_LOAD_CONF)
    _sudo_install_text(render_kvm_disable_conf(), KVM_DISABLE_CONF)


def _add_user_kvm_group() -> None:
    user = _current_username()
    subprocess.run([*_sudo_prefix(), _require_bin("usermod"), "-aG", "kvm", user], shell=False, check=True)
    print(c(YELLOW, f"  Note: added `{user}` to group `kvm`. Run `newgrp kvm` or re-login to activate in current shell."))


def _remove_user_kvm_group() -> None:
    user = _current_username()
    subprocess.run([*_sudo_prefix(), _require_bin("gpasswd"), "-d", user, "kvm"], shell=False, check=True)
    print(c(YELLOW, f"  Note: removed `{user}` from group `kvm` (takes full effect on next login)."))


def rustup_host_triple(platform_id: str | None = None, machine: str | None = None) -> str | None:
    """Return the official rustup-init dist target triple for this host, or None if unknown."""
    raw_arch = (machine or platform.machine()).lower()
    arch_map = {
        "x86_64": "x86_64",
        "amd64": "x86_64",
        "aarch64": "aarch64",
        "arm64": "aarch64",
    }
    arch = arch_map.get(raw_arch)
    if arch is None:
        return None
    plat = platform_id or (
        "macos"
        if sys.platform == "darwin"
        else ("windows" if sys.platform == "win32" else ("freebsd" if sys.platform.startswith("freebsd") else "linux"))
    )
    if plat == "macos":
        return f"{arch}-apple-darwin"
    if plat == "windows":
        return f"{arch}-pc-windows-msvc"
    if plat == "freebsd":
        return f"{arch}-unknown-freebsd"
    if plat == "alpine":
        return f"{arch}-unknown-linux-musl"
    if plat in LINUX_PLATFORMS or plat == "linux":
        return f"{arch}-unknown-linux-gnu"
    return None


def _install_rustup_verified(triple: str) -> None:
    """Download official rustup-init, verify SHA-256 against static.rust-lang.org, and run it."""
    exe_name = "rustup-init.exe" if "windows" in triple else "rustup-init"
    bin_url = f"{RUSTUP_DIST_BASE}/{triple}/{exe_name}"
    sha_url = f"{bin_url}.sha256"

    with tempfile.TemporaryDirectory(prefix="soliton-rustup-") as td:
        bin_path = Path(td) / exe_name
        sha_text = _fetch_rustup_url(sha_url, timeout=30.0).decode("utf-8").strip()
        expected_sha = sha_text.split()[0].lower()
        if len(expected_sha) != 64 or any(ch not in "0123456789abcdef" for ch in expected_sha):
            raise RuntimeError(f"unexpected SHA-256 format from {sha_url}: {sha_text!r}")

        data = _fetch_rustup_url(bin_url, timeout=120.0)
        actual_sha = hashlib.sha256(data).hexdigest().lower()
        if actual_sha != expected_sha:
            raise RuntimeError(f"rustup-init SHA-256 mismatch: expected {expected_sha}, got {actual_sha}")

        bin_path.write_bytes(data)
        if sys.platform != "win32":
            bin_path.chmod(stat.S_IRUSR | stat.S_IWUSR | stat.S_IXUSR)

        subprocess.run(
            [str(bin_path), "-y", "--no-modify-path", "--default-toolchain", "none"],
            shell=False,
            check=True,
        )


# ---------------------------------------------------------------------------
# Configuration loading & host probing
# ---------------------------------------------------------------------------

def _assert_inside_repo(path: Path) -> None:
    try:
        path.relative_to(REPO_ROOT)
    except ValueError as exc:
        raise RuntimeError(f"config path outside repository: {path}") from exc


def load_catalog() -> tuple[
    dict[str, Any],
    list[GroupSpec],
    dict[str, list[str]],
    dict[str, dict[str, str]],
]:
    """Load unified pin & platform catalog from toolchain-pins.toml + setup-platforms.toml."""
    _assert_inside_repo(PINS_PATH)
    _assert_inside_repo(PLATFORMS_PATH)

    with PINS_PATH.open("rb") as fh:
        pins = tomllib.load(fh)
    with PLATFORMS_PATH.open("rb") as fh:
        plats = tomllib.load(fh)

    groups: list[GroupSpec] = []

    # 1. Cross-platform minimal source-build groups
    for gid, g in plats["build_groups"].items():
        pkg_map = {
            str(k): tuple(str(x) for x in v)
            for k, v in g.get("packages", {}).items()
        }
        acts = tuple(str(x) for x in g.get("actions", []))
        groups.append(
            GroupSpec(
                group_id=gid,
                title=str(g["title"]),
                milestone=str(g["milestone"]),
                tiers=str(g["tiers"]),
                description=str(g["description"]),
                category="build",
                packages_by_platform=pkg_map,
                cargo_by_platform={},
                actions_by_platform={"default": acts},
            )
        )

    # 2. Development groups (Arch Linux pins + Ubuntu overrides)
    ubuntu_groups: dict[str, Any] = plats.get("ubuntu", {}).get("groups", {})
    for gid, g in pins["groups"].items():
        arch_pkgs = tuple(str(x) for x in g.get("pacman", []))
        arch_cargo = tuple(str(x) for x in g.get("cargo", []))
        arch_actions = tuple(str(x) for x in g.get("actions", []))

        ub = ubuntu_groups.get(gid, {})
        ub_pkgs = tuple(str(x) for x in ub.get("apt", []))
        ub_cargo = tuple(str(x) for x in ub.get("cargo", arch_cargo))
        ub_actions = tuple(str(x) for x in ub.get("actions", arch_actions))

        groups.append(
            GroupSpec(
                group_id=gid,
                title=str(g["title"]),
                milestone=str(g["milestone"]),
                tiers=str(g["tiers"]),
                description=str(g["description"]),
                category="dev",
                packages_by_platform={"arch": arch_pkgs, "ubuntu": ub_pkgs},
                cargo_by_platform={"arch": arch_cargo, "ubuntu": ub_cargo, "default": arch_cargo},
                actions_by_platform={"arch": arch_actions, "ubuntu": ub_actions, "default": arch_actions},
            )
        )

    presets: dict[str, list[str]] = {
        "build": [str(x) for x in plats["profiles"]["build"]],
    }
    for k, v in pins["presets"].items():
        presets[str(k)] = [str(x) for x in v]
    presets["dev"] = list(presets["m0"])

    optional_manual: dict[str, dict[str, str]] = {
        "arch": {str(k): str(v) for k, v in pins.get("optional_manual", {}).items()},
        "ubuntu": {str(k): str(v) for k, v in plats.get("ubuntu", {}).get("optional_manual", {}).items()},
    }
    return pins, groups, presets, optional_manual


def cargo_crate_binary(spec: str) -> str:
    crate = spec.split("@", 1)[0]
    mapping = {
        "kani-verifier": "cargo-kani",
        "gungraun-runner": "gungraun-runner",
        "cargo-hakari": "cargo-hakari",
        "cargo-vet": "cargo-vet",
        "cargo-mutants": "cargo-mutants",
        "cargo-llvm-lines": "cargo-llvm-lines",
        "cargo-binutils": "cargo-objdump",
        "flamegraph": "cargo-flamegraph",
        "inferno": "inferno-flamegraph",
        "taplo-cli": "taplo",
    }
    return mapping.get(crate, crate)


def _detect_platform() -> tuple[str, str, str]:
    """Return (platform_id, pretty_os_name, pkg_manager)."""
    arch = platform.machine() or "unknown"
    if sys.platform == "darwin":
        ver = platform.mac_ver()[0] or platform.release()
        pm = "brew" if find_bin("brew") else "none"
        return "macos", f"macOS {ver} ({arch})", pm
    if sys.platform == "win32":
        pm = "winget" if find_bin("winget") else "none"
        return "windows", f"Windows {platform.release()} ({arch})", pm
    if sys.platform.startswith("freebsd"):
        pm = "pkg" if find_bin("pkg") else "none"
        return "freebsd", f"FreeBSD {platform.release()} ({arch})", pm
    if sys.platform.startswith("linux"):
        os_id = ""
        id_like: set[str] = set()
        pretty = "Unknown Linux"
        os_release = Path("/etc/os-release")
        if os_release.is_file():
            for line in os_release.read_text(encoding="utf-8", errors="ignore").splitlines():
                if "=" not in line:
                    continue
                k, v = line.split("=", 1)
                val = v.strip().strip('"').strip("'")
                if k == "ID":
                    os_id = val.lower()
                elif k == "ID_LIKE":
                    id_like = {tok.lower() for tok in val.split() if tok}
                elif k == "PRETTY_NAME":
                    pretty = val

        if Path("/etc/arch-release").exists() or os_id in {"arch", "cachyos", "endeavouros", "manjaro", "garuda", "artix"} or "arch" in id_like:
            return "arch", pretty, "pacman" if find_bin("pacman") else "none"
        if os_id in {"ubuntu", "pop", "linuxmint", "elementary", "zorin", "neon", "kubuntu", "xubuntu", "lubuntu"} or "ubuntu" in id_like:
            return "ubuntu", pretty, "apt" if find_bin("apt-get") else "none"
        if os_id in {"debian", "kali", "raspbian", "mx", "pureos"} or "debian" in id_like:
            return "debian", pretty, "apt" if find_bin("apt-get") else "none"
        if os_id in {"fedora", "rhel", "rocky", "almalinux", "centos", "nobara", "bazzite"} or bool(id_like & {"fedora", "rhel", "centos"}):
            return "fedora", pretty, "dnf" if find_bin("dnf") else "none"
        if os_id in {"opensuse-tumbleweed", "opensuse-leap", "opensuse", "sles"} or bool(id_like & {"suse", "opensuse"}):
            return "opensuse", pretty, "zypper" if find_bin("zypper") else "none"
        if os_id == "alpine":
            return "alpine", pretty, "apk" if find_bin("apk") else "none"

        for pm_bin, (pid, pm_id) in (
            ("pacman", ("arch", "pacman")),
            ("apt-get", ("debian", "apt")),
            ("dnf", ("fedora", "dnf")),
            ("zypper", ("opensuse", "zypper")),
            ("apk", ("alpine", "apk")),
        ):
            if find_bin(pm_bin):
                return pid, pretty, pm_id
        return "generic", pretty, "none"

    return "generic", f"{platform.system()} {platform.release()} ({arch})", "none"


def _probe_installed_packages(pkg_manager: str) -> set[str]:
    if pkg_manager == "pacman" and find_bin("pacman"):
        res = _run_pacman(["-Qq"], capture=True, check=False)
        if res.returncode == 0:
            return {line.strip() for line in res.stdout.splitlines() if line.strip()}
    elif pkg_manager == "apt" and find_bin("dpkg-query"):
        res = subprocess.run(
            [_require_bin("dpkg-query"), "-W", "-f=${Status}\t${Package}\n"],
            shell=False,
            capture_output=True,
            text=True,
            check=False,
        )
        if res.returncode == 0:
            out: set[str] = set()
            for line in res.stdout.splitlines():
                if "\t" not in line:
                    continue
                st, pkg = line.split("\t", 1)
                if "install ok installed" in st:
                    out.add(pkg.strip())
            return out
    elif pkg_manager in {"dnf", "zypper"} and find_bin("rpm"):
        res = subprocess.run(
            [_require_bin("rpm"), "-qa", "--qf", "%{NAME}\n"],
            shell=False,
            capture_output=True,
            text=True,
            check=False,
        )
        if res.returncode == 0:
            return {line.strip() for line in res.stdout.splitlines() if line.strip()}
    elif pkg_manager == "apk" and find_bin("apk"):
        res = subprocess.run(
            [_require_bin("apk"), "info"],
            shell=False,
            capture_output=True,
            text=True,
            check=False,
        )
        if res.returncode == 0:
            return {line.strip() for line in res.stdout.splitlines() if line.strip()}
    elif pkg_manager == "pkg" and find_bin("pkg"):
        res = subprocess.run(
            [_require_bin("pkg"), "query", "%n"],
            shell=False,
            capture_output=True,
            text=True,
            check=False,
        )
        if res.returncode == 0:
            return {line.strip() for line in res.stdout.splitlines() if line.strip()}
    elif pkg_manager == "brew" and find_bin("brew"):
        res = _run_brew(["list", "--formula", "-1"], capture=True, check=False)
        if res.returncode == 0:
            return {line.strip() for line in res.stdout.splitlines() if line.strip()}
    return set()


def _probe_host_cc(platform_id: str) -> bool:
    if platform_id == "macos":
        if find_bin("xcode-select"):
            res = subprocess.run(
                [_require_bin("xcode-select"), "-p"],
                shell=False,
                capture_output=True,
                text=True,
                check=False,
            )
            if res.returncode == 0 and (find_bin("clang") or find_bin("cc")):
                return True
        return find_bin("clang") or find_bin("cc")
    if platform_id == "windows":
        if any(find_bin(b) for b in ("cl.exe", "clang.exe", "gcc.exe", "lld-link.exe")):
            return True
        vswhere = (
            Path(os.environ.get("ProgramFiles(x86)", r"C:\Program Files (x86)"))
            / "Microsoft Visual Studio"
            / "Installer"
            / "vswhere.exe"
        )
        if vswhere.is_file():
            res = subprocess.run(
                [
                    str(vswhere),
                    "-latest",
                    "-products",
                    "*",
                    "-requires",
                    "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
                    "-property",
                    "installationPath",
                ],
                shell=False,
                capture_output=True,
                text=True,
                check=False,
            )
            return res.returncode == 0 and bool(res.stdout.strip())
        return False
    return any(find_bin(b) for b in ("cc", "gcc", "clang"))


def _probe_rustup_state(has_rustup: bool, pins: dict[str, Any]) -> tuple[set[str], dict[str, set[str]], dict[str, set[str]]]:
    toolchains: set[str] = set()
    targets: dict[str, set[str]] = {}
    components: dict[str, set[str]] = {}
    if not has_rustup or not find_bin("rustup"):
        return toolchains, targets, components

    res = _run_rustup(["toolchain", "list"], capture=True, check=False)
    if res.returncode == 0:
        for line in res.stdout.splitlines():
            tok = line.strip().split()[0] if line.strip() else ""
            if tok:
                toolchains.add(tok)

    rust_cfg = pins["rust"]
    for prefix in (str(rust_cfg["stable"]), str(rust_cfg["nightly"])):
        matched = next((tc for tc in toolchains if tc.startswith(prefix)), None)
        if not matched:
            continue
        tr = _run_rustup(["target", "list", "--installed", "--toolchain", matched], capture=True, check=False)
        if tr.returncode == 0:
            targets[prefix] = {line.strip() for line in tr.stdout.splitlines() if line.strip()}
        cr = _run_rustup(["component", "list", "--installed", "--toolchain", matched], capture=True, check=False)
        if cr.returncode == 0:
            components[prefix] = {line.strip() for line in cr.stdout.splitlines() if line.strip()}

    return toolchains, targets, components


def probe_host(pins: dict[str, Any], *, run_xtask: bool = True) -> HostSnapshot:
    platform_id, os_name, pkg_manager = _detect_platform()
    installed_pkgs = _probe_installed_packages(pkg_manager)

    has_git = find_bin("git")
    has_host_cc = _probe_host_cc(platform_id)
    has_rustup = (
        find_bin("rustup")
        or (pkg_manager == "pacman" and "rustup" in installed_pkgs)
        or (pkg_manager == "brew" and "rustup" in installed_pkgs)
    )

    rust_conflict_pkgs: tuple[str, ...] = ()
    if platform_id == "arch" and "rust" in installed_pkgs:
        rust_conflict_pkgs = ("rust",)
    elif pkg_manager == "apt" and not has_rustup:
        found_conflicts = tuple(p for p in ("rustc", "cargo") if p in installed_pkgs)
        if found_conflicts:
            rust_conflict_pkgs = found_conflicts

    apt_has_rustup = False
    if pkg_manager == "apt" and find_bin("apt-cache"):
        res = subprocess.run(
            [_require_bin("apt-cache"), "show", "rustup"],
            shell=False,
            capture_output=True,
            text=True,
            check=False,
        )
        apt_has_rustup = res.returncode == 0 and bool(res.stdout.strip())

    rustup_toolchains, rustup_targets, rustup_components = _probe_rustup_state(has_rustup, pins)

    # Linux-only host virtualization & sysctl probes
    kvm_rw = False
    in_kvm_group = False
    kvm_session_active = False
    cpu_virt_module: str | None = None
    kvm_module_loaded = False
    kvm_disabled_conf = False
    virt_env = "none"
    perf_paranoid: int | None = None
    kptr_restrict: int | None = None

    if sys.platform.startswith("linux"):
        try:
            with open("/dev/kvm", "r+b", buffering=0):
                kvm_rw = True
        except OSError:
            kvm_rw = False

        if _grp is not None:
            user_name = _current_username()
            getgroups = getattr(os, "getgroups", None)
            try:
                kvm_entry = _grp.getgrnam("kvm")
                kvm_session_active = callable(getgroups) and (kvm_entry.gr_gid in getgroups())
                in_kvm_group = kvm_session_active or (user_name in kvm_entry.gr_mem)
            except KeyError:
                in_kvm_group = False
                kvm_session_active = False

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

        proc_mods = Path("/proc/modules")
        if proc_mods.is_file():
            loaded = {
                line.split()[0]
                for line in proc_mods.read_text(encoding="utf-8", errors="ignore").splitlines()
                if line.strip()
            }
            kvm_module_loaded = bool(loaded & {"kvm", "kvm_intel", "kvm_amd"})

        kvm_disabled_conf = Path(KVM_DISABLE_CONF).is_file()

        sdv = resolve_bin("systemd-detect-virt")
        if sdv:
            vr = subprocess.run([sdv], shell=False, capture_output=True, text=True, check=False)
            if vr.stdout.strip():
                virt_env = vr.stdout.strip()

        pfile = Path("/proc/sys/kernel/perf_event_paranoid")
        if pfile.is_file():
            try:
                perf_paranoid = int(pfile.read_text(encoding="utf-8").strip())
            except ValueError:
                perf_paranoid = None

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
        platform_id=platform_id,
        pkg_manager=pkg_manager,
        os_name=os_name,
        arch=platform.machine() or "unknown",
        python_version=f"{sys.version_info.major}.{sys.version_info.minor}.{sys.version_info.micro}",
        installed_pkgs=installed_pkgs,
        has_host_cc=has_host_cc,
        has_git=has_git,
        has_rust_conflict=bool(rust_conflict_pkgs),
        rust_conflict_pkgs=rust_conflict_pkgs,
        has_rustup=has_rustup,
        apt_has_rustup=apt_has_rustup,
        rustup_toolchains=rustup_toolchains,
        rustup_targets=rustup_targets,
        rustup_components=rustup_components,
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


def _pkg_installed(pkg: str, snap: HostSnapshot) -> bool:
    if snap.pkg_manager == "winget":
        winget_probes = {
            "Git.Git": snap.has_git,
            "Rustlang.Rustup": snap.has_rustup,
        }
        return winget_probes.get(pkg, False)
    if pkg in snap.installed_pkgs:
        return True
    if pkg == "rustup" and snap.has_rustup:
        return True
    if pkg == "rustup-init" and snap.has_rustup:
        return True
    return bool(pkg == "git" and snap.has_git)


def _has_stable_build_ready(snap: HostSnapshot, pins: dict[str, Any]) -> bool:
    rust_cfg = pins["rust"]
    stable = str(rust_cfg["stable"])
    if not any(tc.startswith(stable) for tc in snap.rustup_toolchains):
        return False
    req_targets = {str(t) for t in rust_cfg["stable_targets"]}
    have_targets = snap.rustup_targets.get(stable, set())
    return not (req_targets and not req_targets.issubset(have_targets))


def _cargo_user_linker_configured() -> bool:
    repo_cfg = REPO_ROOT / ".cargo" / "config.toml"
    if not repo_cfg.is_file():
        return False
    user_cfg = Path.home() / ".cargo" / "config.toml"
    if user_cfg.is_file():
        text = user_cfg.read_text(encoding="utf-8", errors="ignore")
        if CARGO_SETUP_MARKER in text:
            return True
    return not (find_bin("clang") and (find_bin("mold") or find_bin("wild")))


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
    for pkg in g.packages_for(snap.platform_id):
        total += 1
        if _pkg_installed(pkg, snap):
            ready += 1
    for cspec in g.cargo_for(snap.platform_id):
        total += 1
        if find_bin(cargo_crate_binary(cspec)):
            ready += 1
    rust_cfg = pins["rust"]
    for act in g.actions_for(snap.platform_id):
        if act == "host_cc_check":
            total += 2
            if snap.has_host_cc:
                ready += 1
            if snap.has_git:
                ready += 1
        elif act == "rustup_ensure":
            total += 1
            if snap.has_rustup:
                ready += 1
        elif act == "rustup_stable_only":
            total += 1
            if _has_stable_build_ready(snap, pins):
                ready += 1
        elif act == "rustup_sync":
            total += 2
            if _has_stable_build_ready(snap, pins):
                ready += 1
            if any(tc.startswith(str(rust_cfg["nightly"])) for tc in snap.rustup_toolchains):
                ready += 1
        elif act == "build_verify_workspace":
            total += 1
            if (snap.doctor is not None and snap.doctor.get("toolchain_pin_sync") is True) or (
                _has_stable_build_ready(snap, pins) and snap.has_host_cc
            ):
                ready += 1
        elif act == "pipx_uv":
            total += 1
            if find_bin("uv"):
                ready += 1
        elif act == "uv_python_tools":
            total += 2
            if find_bin("ruff"):
                ready += 1
            if find_bin("ty"):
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
            if _cargo_user_linker_configured():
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
    if not snap.is_linux:
        return []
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


def _add_pkg_install_steps(
    steps: list[PlanStep],
    want_pkgs: list[str],
    snap: HostSnapshot,
    want_rustup_action: bool,
) -> None:
    pm = snap.pkg_manager
    phase = PKG_MANAGER_LABELS.get(pm, "System packages")

    # 1. Explicit conflicting system Rust removal before installing rustup.
    if pm == "pacman" and ("rustup" in want_pkgs or want_rustup_action) and snap.has_rust_conflict:
        steps.append(
            PlanStep(
                phase=phase,
                label="Remove conflicting Arch `rust` package before installing `rustup`",
                needs_sudo=True,
                kind="pacman_remove",
                args=("rust",),
                preview="sudo pacman -R --noconfirm rust",
            )
        )
    elif pm == "apt" and want_rustup_action and snap.has_rust_conflict and snap.rust_conflict_pkgs:
        steps.append(
            PlanStep(
                phase=phase,
                label=f"Remove conflicting distro Rust packages ({', '.join(snap.rust_conflict_pkgs)}) before installing `rustup`",
                needs_sudo=True,
                kind="apt_remove",
                args=snap.rust_conflict_pkgs,
                preview="sudo apt-get remove -y " + " ".join(snap.rust_conflict_pkgs),
            )
        )

    # On Ubuntu/Debian, include `rustup` in apt batch when apt provides it and rustup is missing.
    if pm == "apt" and want_rustup_action and (not snap.has_rustup) and snap.apt_has_rustup and "rustup" not in want_pkgs:
        want_pkgs.append("rustup")

    if not want_pkgs:
        return

    if pm == "pacman":
        steps.append(
            PlanStep(
                phase=phase,
                label=f"Install {len(want_pkgs)} Arch packages via pacman",
                needs_sudo=True,
                kind="pacman_install",
                args=tuple(want_pkgs),
                preview="sudo pacman -S --needed " + " ".join(want_pkgs),
            )
        )
    elif pm == "apt":
        steps.append(
            PlanStep(
                phase=phase,
                label=f"Update apt cache & install {len(want_pkgs)} packages",
                needs_sudo=True,
                kind="apt_install",
                args=tuple(want_pkgs),
                preview="sudo apt-get update && sudo apt-get install -y " + " ".join(want_pkgs),
            )
        )
    elif pm == "dnf":
        steps.append(
            PlanStep(
                phase=phase,
                label=f"Install {len(want_pkgs)} packages via dnf",
                needs_sudo=True,
                kind="dnf_install",
                args=tuple(want_pkgs),
                preview="sudo dnf install -y " + " ".join(want_pkgs),
            )
        )
    elif pm == "zypper":
        steps.append(
            PlanStep(
                phase=phase,
                label=f"Install {len(want_pkgs)} packages via zypper",
                needs_sudo=True,
                kind="zypper_install",
                args=tuple(want_pkgs),
                preview="sudo zypper install -y " + " ".join(want_pkgs),
            )
        )
    elif pm == "apk":
        steps.append(
            PlanStep(
                phase=phase,
                label=f"Install {len(want_pkgs)} packages via apk",
                needs_sudo=True,
                kind="apk_install",
                args=tuple(want_pkgs),
                preview="sudo apk add " + " ".join(want_pkgs),
            )
        )
    elif pm == "pkg":
        steps.append(
            PlanStep(
                phase=phase,
                label=f"Install {len(want_pkgs)} packages via FreeBSD pkg",
                needs_sudo=True,
                kind="pkg_install",
                args=tuple(want_pkgs),
                preview="sudo pkg install -y " + " ".join(want_pkgs),
            )
        )
    elif pm == "brew":
        steps.append(
            PlanStep(
                phase=phase,
                label=f"Install {len(want_pkgs)} Homebrew formulas",
                needs_sudo=False,
                kind="brew_install",
                args=tuple(want_pkgs),
                preview="brew install " + " ".join(want_pkgs),
            )
        )
    elif pm == "winget":
        for pkg_id in want_pkgs:
            steps.append(
                PlanStep(
                    phase=phase,
                    label=f"Install {pkg_id} via winget",
                    needs_sudo=False,
                    kind="winget_install",
                    args=(pkg_id,),
                    preview=(
                        f"winget install --exact --id {pkg_id} "
                        "--accept-package-agreements --accept-source-agreements"
                    ),
                )
            )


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
    chosen_actions: list[str] = []
    for g in chosen:
        for act in g.actions_for(snap.platform_id):
            if act not in chosen_actions:
                chosen_actions.append(act)

    # 1. OS package manager batch
    want_pkgs: list[str] = []
    for g in chosen:
        for pkg in g.packages_for(snap.platform_id):
            if not _pkg_installed(pkg, snap) and pkg not in want_pkgs:
                want_pkgs.append(pkg)

    want_rustup_action = (
        "rustup_ensure" in chosen_actions
        or "rustup_sync" in chosen_actions
        or "rustup_stable_only" in chosen_actions
    )
    _add_pkg_install_steps(steps, want_pkgs, snap, want_rustup_action)

    # 2. Host C/linker prerequisites on OSes without a single C-compiler package (macOS, Windows, generic)
    if "host_cc_check" in chosen_actions and not snap.has_host_cc:
        if snap.platform_id == "macos":
            steps.append(
                PlanStep(
                    phase="macOS toolchain",
                    label="Install Apple Xcode Command Line Tools (`clang` + linker + `git`)",
                    needs_sudo=False,
                    kind="macos_xcode_clt",
                    args=(),
                    preview="xcode-select --install",
                )
            )
        elif snap.platform_id == "windows":
            if snap.pkg_manager == "winget":
                steps.append(
                    PlanStep(
                        phase="Windows MSVC toolchain",
                        label="Install Visual Studio 2022 C++ Build Tools (required by Rust MSVC linker)",
                        needs_sudo=True,
                        kind="windows_msvc_winget",
                        args=(),
                        preview=(
                            "winget install --exact --id Microsoft.VisualStudio.2022.BuildTools "
                            '--override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"'
                        ),
                    )
                )
            else:
                steps.append(
                    PlanStep(
                        phase="Windows MSVC toolchain",
                        label="Manual prerequisite: install Visual Studio C++ Build Tools (Desktop development with C++)",
                        needs_sudo=False,
                        kind="manual_notice",
                        args=("Install Visual Studio Build Tools with 'Desktop development with C++' from https://visualstudio.microsoft.com/visual-cpp-build-tools/",),
                        preview="# Manual: install Visual Studio C++ Build Tools (link.exe)",
                    )
                )
        elif snap.pkg_manager == "none":
            steps.append(
                PlanStep(
                    phase="Host C/linker",
                    label="Manual prerequisite: install a system C compiler (`cc`/`clang`/`gcc`) and `git`",
                    needs_sudo=False,
                    kind="manual_notice",
                    args=("Install a system C compiler (gcc/clang + linker) and git using your OS package manager.",),
                    preview="# Manual: install C compiler (gcc/clang) and git",
                )
            )

    # 3. Ensure rustup when not installed by the OS package manager step above
    pkg_installs_rustup = any(p in {"rustup", "rustup-init", "Rustlang.Rustup"} for p in want_pkgs)
    if want_rustup_action and (not snap.has_rustup) and ("rustup-init" in want_pkgs):
        steps.append(
            PlanStep(
                phase="Rust bootstrap",
                label="Initialize `rustup` using installed `rustup-init`",
                needs_sudo=False,
                kind="rustup_init_local",
                args=(),
                preview="rustup-init -y --no-modify-path --default-toolchain none",
            )
        )
    elif want_rustup_action and (not snap.has_rustup) and (not pkg_installs_rustup):
        triple = rustup_host_triple(snap.platform_id, snap.arch)
        if triple is not None:
            steps.append(
                PlanStep(
                    phase="Rust bootstrap",
                    label=f"Download SHA-256-verified official `rustup-init` ({triple}) & initialize rustup",
                    needs_sudo=False,
                    kind="rustup_install_verified",
                    args=(triple,),
                    preview=(
                        f"https://static.rust-lang.org/rustup/dist/{triple}/rustup-init "
                        "(SHA-256 verified) -- -y --no-modify-path --default-toolchain none"
                    ),
                )
            )
        else:
            steps.append(
                PlanStep(
                    phase="Rust bootstrap",
                    label="Manual prerequisite: install `rustup` from https://rustup.rs",
                    needs_sudo=False,
                    kind="manual_notice",
                    args=("Install rustup from https://rustup.rs and re-run setup.py.",),
                    preview="# Manual: install rustup from https://rustup.rs",
                )
            )

    # 4. Rustup toolchains: full dev (`rustup_sync`: stable + nightly) OR minimal build (`rustup_stable_only`)
    rust_cfg = pins["rust"]
    stable = str(rust_cfg["stable"])
    st_comps = tuple(str(x) for x in rust_cfg["stable_components"])
    st_targets = tuple(str(x) for x in rust_cfg["stable_targets"])

    if "rustup_sync" in chosen_actions:
        nightly = str(rust_cfg["nightly"])
        ni_comps = tuple(str(x) for x in rust_cfg["nightly_components"])
        ni_targets = tuple(str(x) for x in rust_cfg["nightly_targets"])

        steps.append(
            PlanStep(
                phase="Rust toolchains",
                label=f"Install pinned stable Rust {stable} + components & bare-metal targets",
                needs_sudo=False,
                kind="rustup_toolchain",
                args=(stable, ",".join(st_comps), ",".join(st_targets), "set_default"),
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
    elif "rustup_stable_only" in chosen_actions and not _has_stable_build_ready(snap, pins):
        steps.append(
            PlanStep(
                phase="Rust toolchain (build-only)",
                label=f"Install pinned stable Rust {stable} + bare-metal targets (no nightly, keeps user default)",
                needs_sudo=False,
                kind="rustup_toolchain",
                args=(stable, ",".join(st_comps), ",".join(st_targets), "keep_default"),
                preview=(
                    f"rustup toolchain install {stable} --component {','.join(st_comps)} "
                    f"--target {','.join(st_targets)}"
                ),
            )
        )

    # 5. Cargo tools (always place cargo-binstall first so subsequent tools fetch fast prebuilt binaries)
    want_cargo: list[str] = []
    for g in chosen:
        for cspec in g.cargo_for(snap.platform_id):
            if not find_bin(cargo_crate_binary(cspec)) and cspec not in want_cargo:
                want_cargo.append(cspec)
    want_cargo.sort(key=lambda s: (0 if s.split("@", 1)[0] == "cargo-binstall" else 1))
    for cspec in want_cargo:
        crate, ver = cspec.split("@", 1) if "@" in cspec else (cspec, "")
        ver_preview = f" --version {ver}" if ver else ""
        steps.append(
            PlanStep(
                phase="Cargo tools",
                label=f"Install {cspec} (via cargo-binstall with cargo install --locked fallback)",
                needs_sudo=False,
                kind="cargo_tool",
                args=(crate, ver),
                preview=(
                    f"cargo binstall --no-confirm {cspec}  "
                    f"|| cargo install --locked {crate}{ver_preview}"
                ),
            )
        )

    # 6. Python uv tools (Ubuntu PEP-668-safe path via pipx -> uv -> uv tool install)
    if "pipx_uv" in chosen_actions and not find_bin("uv"):
        steps.append(
            PlanStep(
                phase="Python tools",
                label="Install `uv` into user PATH via `pipx install uv` (PEP-668 safe)",
                needs_sudo=False,
                kind="pipx_uv",
                args=(),
                preview="pipx install uv",
            )
        )
    if "uv_python_tools" in chosen_actions:
        for tool_name in ("ruff", "ty"):
            if not find_bin(tool_name):
                steps.append(
                    PlanStep(
                        phase="Python tools",
                        label=f"Install `{tool_name}` via `uv tool install {tool_name}`",
                        needs_sudo=False,
                        kind="uv_tool",
                        args=(tool_name,),
                        preview=f"uv tool install {tool_name}",
                    )
                )

    # 7. Special verification / HIL / Linux host tuning actions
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
                kind="uv_tool",
                args=("labgrid",),
                preview="uv tool install labgrid",
            )
        )
    if "kvm_toggle" in chosen_actions and snap.is_linux:
        steps.extend(build_kvm_steps(snap, kvm_mode))
    if "sysctl_perf" in chosen_actions and snap.is_linux:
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

    # 8. Workspace configuration & verification
    if "xtask_setup_cargo" in chosen_actions:
        steps.append(
            PlanStep(
                phase="Workspace (xtask)",
                label="Configure machine-local fast linker in `~/.cargo/config.toml` via `cargo xtask setup-cargo`",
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
    elif "build_verify_workspace" in chosen_actions:
        steps.append(
            PlanStep(
                phase="Build verification",
                label="Verify pinned toolchain contract & Cargo workspace (`cargo xtask toolchain && cargo metadata`)",
                needs_sudo=False,
                kind="build_verify_workspace",
                args=(),
                preview="cargo xtask toolchain && cargo metadata --no-deps --format-version 1",
            )
        )

    return steps


def execute_step(step: PlanStep) -> None:
    if step.kind == "pacman_remove":
        _run_sudo_pacman(["-R", "--noconfirm", *step.args])
    elif step.kind == "pacman_install":
        _run_sudo_pacman(["-S", "--needed", *step.args])
    elif step.kind == "apt_remove":
        _run_sudo_apt(["remove", "-y", *step.args])
    elif step.kind == "apt_install":
        _run_sudo_apt(["update"])
        _run_sudo_apt(["install", "-y", *step.args])
    elif step.kind == "dnf_install":
        _run_sudo_dnf(["install", "-y", *step.args])
    elif step.kind == "zypper_install":
        _run_sudo_zypper(["install", "-y", *step.args])
    elif step.kind == "apk_install":
        _run_sudo_apk(["add", *step.args])
    elif step.kind == "pkg_install":
        _run_sudo_pkg(["install", "-y", *step.args])
    elif step.kind == "brew_install":
        _run_brew(["install", *step.args])
    elif step.kind == "winget_install":
        _run_winget(
            [
                "install",
                "--exact",
                "--id",
                step.args[0],
                "--accept-package-agreements",
                "--accept-source-agreements",
            ]
        )
    elif step.kind == "macos_xcode_clt":
        subprocess.run([_require_bin("xcode-select"), "--install"], shell=False, check=True)
    elif step.kind == "windows_msvc_winget":
        _run_winget(
            [
                "install",
                "--exact",
                "--id",
                "Microsoft.VisualStudio.2022.BuildTools",
                "--accept-package-agreements",
                "--accept-source-agreements",
                "--override",
                "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended",
            ]
        )
    elif step.kind == "manual_notice":
        print(c(YELLOW, f"  Manual action required: {step.args[0]}"))
    elif step.kind == "rustup_init_local":
        subprocess.run(
            [_require_bin("rustup-init"), "-y", "--no-modify-path", "--default-toolchain", "none"],
            shell=False,
            check=True,
        )
    elif step.kind == "rustup_install_verified":
        _install_rustup_verified(step.args[0])
    elif step.kind == "rustup_toolchain":
        tc, comps, targets, default_mode = step.args
        argv = ["toolchain", "install", tc]
        for comp in comps.split(","):
            if comp:
                argv.extend(["--component", comp])
        for tgt in targets.split(","):
            if tgt:
                argv.extend(["--target", tgt])
        _run_rustup(argv)
        if default_mode == "set_default":
            _run_rustup(["default", tc])
        else:
            # Polite build-only mode: set default only if the user has none configured yet.
            active = _run_rustup(["default"], capture=True, check=False)
            if active.returncode != 0:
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
        if crate != "cargo-binstall" and find_bin("cargo-binstall"):
            res = _run_cargo(["binstall", "--no-confirm", spec], check=False)
            if res.returncode == 0:
                return
            print(c(YELLOW, f"  cargo-binstall fallback -> compiling {spec} from source via cargo install --locked"))
        argv = ["install", "--locked", crate]
        if ver:
            argv.extend(["--version", ver])
        _run_cargo(argv)
    elif step.kind == "pipx_uv":
        _run_pipx(["install", "uv"])
    elif step.kind == "uv_tool":
        _run_uv(["tool", "install", step.args[0]])
    elif step.kind == "kani_setup":
        _run_cargo(["kani", "setup"])
    elif step.kind == "opam_herd7":
        if not (Path.home() / ".opam").is_dir():
            _run_opam(["init", "--disable-sandboxing", "--bare", "-y"])
            _run_opam(["switch", "create", "default", "ocaml-base-compiler", "-y"])
        _run_opam(["install", "-y", "herdtools7"])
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
    elif step.kind == "build_verify_workspace":
        _run_cargo(["xtask", "toolchain"])
        _run_cargo(["metadata", "--no-deps", "--format-version", "1"], capture=True)
        print(c(GREEN, "  Workspace verified — ready for `cargo build --workspace`."))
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


def _audit_groups_for_mode(groups: list[GroupSpec], snap: HostSnapshot, build_only: bool) -> list[GroupSpec]:
    if build_only or not snap.supports_dev:
        return [g for g in groups if g.category == "build"]
    return groups


def print_audit_table(
    groups: list[GroupSpec],
    snap: HostSnapshot,
    pins: dict[str, Any],
    optional_manual: dict[str, dict[str, str]],
    target_perf: int = 0,
    kvm_mode: str = "enable",
    *,
    build_only: bool = False,
) -> int:
    shown = _audit_groups_for_mode(groups, snap, build_only)
    doc = snap.doctor
    if build_only or not snap.supports_dev:
        title = "Soliton OS — Source-Build Readiness Audit (Cross-Platform)"
        score = f"profile=build · pkg={snap.pkg_manager}"
    else:
        title = f"Soliton OS — {snap.platform_id.title()} Environment Audit (ADR-024 / ADR-025)"
        score = (
            f"{doc['passed']}/{doc['total']} doctor checks ready (M0 missing: {doc['missing_m0']})"
            if doc
            else "xtask doctor unavailable"
        )
    print_banner(
        title,
        f"Host: {snap.os_name} ({snap.arch}, virt={snap.virt_env}) · Python {snap.python_version} · {score}",
    )
    print()

    build_all_ok = True
    for g in shown:
        st, ready, total = group_status(g, snap, pins, target_perf, kvm_mode)
        if g.category == "build" and st != "OK":
            build_all_ok = False
        color = GREEN if st == "OK" else (YELLOW if st == "PARTIAL" else RED)
        badge = c(color + BOLD, f"[{st:<7}]")
        print(f"  {badge} {c(BOLD, g.title):<56} {ready:>2}/{total:<2}  ({g.milestone} · {g.tiers})")
        if st != "OK":
            missing_p = [p for p in g.packages_for(snap.platform_id) if not _pkg_installed(p, snap)]
            missing_c = [cs for cs in g.cargo_for(snap.platform_id) if not find_bin(cargo_crate_binary(cs))]
            if missing_p:
                pm_label = snap.pkg_manager if snap.pkg_manager != "none" else "system"
                print(c(DIM, f"             {pm_label} missing: {', '.join(missing_p)}"))
            if missing_c:
                print(c(DIM, f"             cargo  missing: {', '.join(missing_c)}"))

    print()
    if snap.has_rust_conflict:
        print(
            c(
                YELLOW,
                f"  ! Distro Rust package(s) detected ({', '.join(snap.rust_conflict_pkgs)}) "
                "— setup will replace them with `rustup`.",
            )
        )
    if not snap.supports_dev:
        print(
            c(
                DIM,
                f"  i Detected `{snap.os_name}` — source-build (`--profile build`) is supported here. "
                "Full development profiles target Arch Linux and Ubuntu.",
            )
        )
    elif not build_only:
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
            print(c(DIM, "    Fix now: python3 -I tools/scripts/setup.py --kvm enable"))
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
                    f"    Fix now (persists across reboot): python3 -I tools/scripts/setup.py "
                    f"--tune-sysctl --perf-paranoid {target_perf}",
                )
            )
        manual_for_os = optional_manual.get(snap.platform_id, {})
        if manual_for_os:
            print(c(DIM, "\n  Optional / upstream tools (never auto-installed without explicit choice):"))
            for k, note in manual_for_os.items():
                have = c(GREEN, "installed") if find_bin(k) else c(DIM, "not installed")
                print(f"    • {k:<10} [{have}] — {note}")
    print()

    if build_only or not snap.supports_dev:
        return 0 if build_all_ok else 1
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


def run_steps_with_progress(steps: list[PlanStep], *, dry_run: bool, profile_label: str = "Soliton environment") -> int:
    print_plan_summary(steps)
    if dry_run or not steps:
        if dry_run:
            print(c(YELLOW, "Dry-run complete: no host packages or files were modified."))
        return 0

    failed: list[tuple[PlanStep, str]] = []
    total = len(steps)
    fatal_pkg_kinds = {
        "pacman_remove",
        "pacman_install",
        "apt_remove",
        "apt_install",
        "dnf_install",
        "zypper_install",
        "apk_install",
        "pkg_install",
    }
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
            if step.kind in fatal_pkg_kinds:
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

    print_banner(f"{profile_label} ready", "All selected steps completed cleanly")
    return 0


# ---------------------------------------------------------------------------
# Full-screen interactive curses TUI with dialogs (POSIX TTYs)
# ---------------------------------------------------------------------------

def _init_colors() -> None:
    if _curses is None or not _curses.has_colors():
        return
    _curses.start_color()
    _curses.use_default_colors()
    _curses.init_pair(1, _curses.COLOR_CYAN, -1)     # borders / headers
    _curses.init_pair(2, _curses.COLOR_GREEN, -1)    # OK
    _curses.init_pair(3, _curses.COLOR_YELLOW, -1)   # PARTIAL / warnings
    _curses.init_pair(4, _curses.COLOR_RED, -1)      # MISS
    _curses.init_pair(5, _curses.COLOR_BLACK, _curses.COLOR_CYAN)  # active highlight
    _curses.init_pair(6, _curses.COLOR_WHITE, _curses.COLOR_BLUE)  # title bar


def _draw_box(win: Any, y: int, x: int, h: int, w: int, title: str = "", attr: int = 0) -> None:
    if _curses is None or h < 3 or w < 4:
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
    except _curses.error:
        pass
    if title and len(title) + 4 < w:
        win.addstr(y, x + 2, f" {title} ", attr | _curses.A_BOLD)


def _safe_addnstr(win: Any, y: int, x: int, text: str, width: int, attr: int = 0) -> None:
    if _curses is None:
        return
    max_y, max_x = win.getmaxyx()
    if y < 0 or y >= max_y or x < 0 or x >= max_x or width <= 0:
        return
    clipped = text[: max(0, min(width, max_x - x - 1))]
    try:
        win.addstr(y, x, clipped, attr)
    except _curses.error:
        pass


def _tui_dev_unsupported_modal(stdscr: Any, snap: HostSnapshot, chosen_label: str) -> str:
    """Warn when a dev profile is chosen on an OS outside Arch Linux / Ubuntu. Returns 'build'|'back'."""
    buttons = [("build", "Switch to Build-Only"), ("back", "Back to Menu")]
    b_idx = 0
    while True:
        stdscr.erase()
        h, w = stdscr.getmaxyx()
        _safe_addnstr(
            stdscr,
            0,
            0,
            " Soliton OS — Development Profile Platform Notice ".ljust(w - 1),
            w,
            _curses.color_pair(6) | _curses.A_BOLD,
        )
        bw = min(w - 4, 82)
        bh = min(h - 4, 13)
        by = max(2, (h - bh) // 2)
        bx = max(2, (w - bw) // 2)
        _draw_box(stdscr, by, bx, bh, bw, "Unsupported Development Host", _curses.color_pair(3))
        _safe_addnstr(stdscr, by + 2, bx + 3, f"Selected: {chosen_label}", bw - 6, _curses.A_BOLD)
        _safe_addnstr(stdscr, by + 4, bx + 3, f"Detected host: {snap.os_name} (pkg={snap.pkg_manager})", bw - 6, _curses.color_pair(3))
        _safe_addnstr(stdscr, by + 6, bx + 3, "Full Soliton development profiles support Arch Linux and Ubuntu only.", bw - 6)
        _safe_addnstr(stdscr, by + 7, bx + 3, "Use `Build from Source Only` to compile Soliton cleanly on this platform.", bw - 6, _curses.color_pair(2))

        cur_x = bx + 3
        for i, (_, label) in enumerate(buttons):
            attr = _curses.color_pair(5) | _curses.A_BOLD if i == b_idx else _curses.A_REVERSE
            txt = f" [ {label} ] "
            _safe_addnstr(stdscr, by + bh - 3, cur_x, txt, bw - (cur_x - bx), attr)
            cur_x += len(txt) + 2

        _safe_addnstr(stdscr, h - 1, 1, " ←/→ Choose · Enter Confirm · Esc Back ", w - 2, _curses.A_REVERSE)
        stdscr.refresh()
        ch = stdscr.getch()
        if ch in (27, ord("q"), ord("Q")):
            return "back"
        if ch in (_curses.KEY_LEFT, _curses.KEY_RIGHT, ord("h"), ord("l"), 9):
            b_idx = (b_idx + 1) % len(buttons)
        elif ch in (_curses.KEY_ENTER, 10, 13):
            return buttons[b_idx][0]


def _tui_welcome_dialog(stdscr: Any, snap: HostSnapshot) -> str:
    """Dialog 1: setup profile chooser. Returns 'build'|'m0'|'m1'|'full'|'custom'|'audit'|'quit'."""
    dev_tag = f"Arch & Ubuntu — {snap.platform_id.title()} ready" if snap.supports_dev else "Arch Linux & Ubuntu only"
    build_tag = "Recommended for this OS" if not snap.supports_dev else "Minimal — no dev/test tools"
    items = [
        ("build", f"1. Build from Source Only  ({build_tag})", "Cross-platform minimal setup: host C/linker, git, pinned stable Rust + bare-metal targets. Zero nightly/QEMU/dev tools."),
        ("m0", f"2. Development — M0 Foundations  ({dev_tag})", "Pinned stable + isolated nightly, mold/sccache, Python tools, QEMU/OVMF, nextest/deny, gungraun & Linux baselines."),
        ("m1", f"3. Development — M1 Kernel & Verification  ({dev_tag})", "Everything in M0 + GDB/LLDB, cargo-llvm-lines, cargo-hack/fuzz/mutants, herd7, Kani, and host KVM/perf sysctl tuning."),
        ("full", f"4. Development — Full M0-M5 Stack  ({dev_tag})", "Everything in M1 + cargo-vet, cargo-llvm-cov, Z3, Labgrid HIL, and full verification apparatus."),
        ("custom", "5. Custom Component Selection", "Open the interactive checkbox dialog to pick individual build or development groups (e.g. opt into nightly or image tools)."),
        ("audit", "6. Run Host Readiness Audit Only", "Inspect current build & development readiness without installing anything."),
        ("quit", "7. Exit", "Leave without making any changes."),
    ]
    idx = 1 if snap.supports_dev else 0
    doc = snap.doctor
    score = (
        f"Doctor: {doc['passed']}/{doc['total']} ready (M0 missing: {doc['missing_m0']})"
        if (doc and snap.supports_dev)
        else (f"pkg={snap.pkg_manager}" + (" · build-only host" if not snap.supports_dev else " · doctor not built"))
    )
    while True:
        stdscr.erase()
        h, w = stdscr.getmaxyx()
        _safe_addnstr(
            stdscr,
            0,
            0,
            " Soliton OS — Environment Setup (Build & Development Profiles) ".ljust(w - 1),
            w,
            _curses.color_pair(6) | _curses.A_BOLD,
        )
        linux_bits = f" · KVM={'rw' if snap.kvm_rw else 'no'} · perf={snap.perf_paranoid}" if snap.is_linux else ""
        info = f"Host: {snap.os_name} ({snap.arch}) · Python {snap.python_version}{linux_bits} · {score}"
        _safe_addnstr(stdscr, 1, 1, info, w - 2, _curses.color_pair(1))

        bw = min(w - 4, 96)
        bh = min(h - 4, 21)
        by = max(3, (h - bh) // 2)
        bx = max(2, (w - bw) // 2)
        _draw_box(stdscr, by, bx, bh, bw, "Choose Setup Profile (ADR-024 / ADR-025)", _curses.color_pair(1))

        step_rows = 2 if bh >= 19 else 1
        for i, (_, label, _) in enumerate(items):
            row = by + 2 + i * step_rows
            if row >= by + bh - 3:
                break
            attr = _curses.color_pair(5) | _curses.A_BOLD if i == idx else _curses.A_NORMAL
            _safe_addnstr(stdscr, row, bx + 3, f" {label:<{bw - 8}} ", bw - 6, attr)

        desc = items[idx][2]
        _safe_addnstr(stdscr, by + bh - 3, bx + 3, f"Detail: {desc}", bw - 6, _curses.color_pair(3))
        _safe_addnstr(stdscr, h - 1, 1, " ↑/↓ Move · Enter Select · 1-7 Quick Pick · q/Esc Quit ", w - 2, _curses.A_REVERSE)
        stdscr.refresh()

        ch = stdscr.getch()
        if ch in (ord("q"), ord("Q"), 27):
            return "quit"
        if ch in (_curses.KEY_UP, ord("k")):
            idx = (idx - 1) % len(items)
        elif ch in (_curses.KEY_DOWN, ord("j")):
            idx = (idx + 1) % len(items)
        elif ch in (_curses.KEY_ENTER, 10, 13):
            return items[idx][0]
        elif ord("1") <= ch <= ord("7"):
            return items[ch - ord("1")][0]


def _tui_checkbox_dialog(
    stdscr: Any,
    groups: list[GroupSpec],
    selected: set[str],
    presets: dict[str, list[str]],
    snap: HostSnapshot,
    pins: dict[str, Any],
    optional_manual: dict[str, dict[str, str]],
    target_perf: int,
    kvm_mode: str,
) -> tuple[str, set[str], int, str]:
    """Dialog 2: split-pane checkbox selector + inspector. Returns ('preview'|'back'|'quit', selected, target_perf, kvm_mode)."""
    visible_groups = groups if snap.supports_dev else [g for g in groups if g.category == "build" or g.group_id in {"rust_toolchains", "vm_boot"}]
    idx = 0
    while True:
        stdscr.erase()
        h, w = stdscr.getmaxyx()
        tuning_str = f" · KVM={kvm_mode} · perf={target_perf}" if snap.is_linux else ""
        _safe_addnstr(
            stdscr,
            0,
            0,
            f" Soliton Setup — Select ({len(selected)}/{len(visible_groups)} · {snap.platform_id}{tuning_str}) ".ljust(w - 1),
            w,
            _curses.color_pair(6) | _curses.A_BOLD,
        )

        left_w = max(36, int(w * 0.56))
        right_w = max(24, w - left_w - 3)
        pane_h = max(10, h - 3)

        _draw_box(stdscr, 1, 1, pane_h, left_w, "Component Groups", _curses.color_pair(1))
        _draw_box(stdscr, 1, left_w + 2, pane_h, right_w, "Inspector", _curses.color_pair(1))

        visible = pane_h - 3
        scroll = max(0, idx - visible + 1)
        for row_i, g in enumerate(visible_groups[scroll : scroll + visible]):
            gi = scroll + row_i
            st, ready, total = group_status(g, snap, pins, target_perf, kvm_mode)
            mark = "x" if g.group_id in selected else " "
            y = 2 + row_i
            line = f"[{mark}] {g.title}"
            badge = f"{st:<4} {ready:>2}/{total:<2}"
            if gi == idx:
                _safe_addnstr(stdscr, y, 3, f"{line:<{left_w - 15}} {badge}", left_w - 4, _curses.color_pair(5) | _curses.A_BOLD)
            else:
                _safe_addnstr(stdscr, y, 3, line, left_w - 16, _curses.A_NORMAL)
                bcol = _curses.color_pair(2) if st == "OK" else (_curses.color_pair(3) if st == "PARTIAL" else _curses.color_pair(4))
                _safe_addnstr(stdscr, y, left_w - 11, badge, 10, bcol | _curses.A_BOLD)

        # Right inspector pane for highlighted group
        cur = visible_groups[idx]
        ry = 2
        rx = left_w + 4
        rw = right_w - 4
        _safe_addnstr(stdscr, ry, rx, cur.title, rw, _curses.A_BOLD | _curses.color_pair(1))
        ry += 1
        _safe_addnstr(stdscr, ry, rx, f"Scope: {cur.milestone}  ·  Tiers: {cur.tiers}", rw, _curses.color_pair(3))
        ry += 2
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

        pkgs = cur.packages_for(snap.platform_id)
        if pkgs and ry < pane_h - 1:
            pm_title = PKG_MANAGER_LABELS.get(snap.pkg_manager, "System packages")
            _safe_addnstr(stdscr, ry, rx, f"{pm_title} ({len(pkgs)}):", rw, _curses.A_BOLD)
            ry += 1
            for pkg in pkgs:
                if ry >= pane_h - 1:
                    break
                have = _pkg_installed(pkg, snap)
                sym = "✓" if have else "✗"
                col = _curses.color_pair(2) if have else _curses.color_pair(4)
                _safe_addnstr(stdscr, ry, rx + 1, f"{sym} {pkg}", rw - 1, col)
                ry += 1
            ry += 1

        crates = cur.cargo_for(snap.platform_id)
        if crates and ry < pane_h - 1:
            _safe_addnstr(stdscr, ry, rx, f"Cargo crates ({len(crates)}):", rw, _curses.A_BOLD)
            ry += 1
            for cspec in crates:
                if ry >= pane_h - 1:
                    break
                have = find_bin(cargo_crate_binary(cspec))
                sym = "✓" if have else "✗"
                col = _curses.color_pair(2) if have else _curses.color_pair(4)
                _safe_addnstr(stdscr, ry, rx + 1, f"{sym} {cspec}", rw - 1, col)
                ry += 1
            ry += 1

        acts = cur.actions_for(snap.platform_id)
        if acts and ry < pane_h - 1:
            _safe_addnstr(stdscr, ry, rx, "Actions:", rw, _curses.A_BOLD)
            ry += 1
            for act in acts:
                if ry >= pane_h - 1:
                    break
                if act == "kvm_toggle" and snap.is_linux:
                    mod_txt = snap.cpu_virt_module or f"no vmx/svm ({snap.virt_env})"
                    kvm_ok = (snap.kvm_rw and snap.in_kvm_group) if kvm_mode == "enable" else ((not snap.kvm_module_loaded) and snap.kvm_disabled_conf and (not snap.in_kvm_group))
                    _safe_addnstr(
                        stdscr,
                        ry,
                        rx + 1,
                        f"{'✓' if kvm_ok else '✗'} KVM ({mod_txt}): /dev/kvm={'rw' if snap.kvm_rw else 'no'} -> {kvm_mode} (press 'v')",
                        rw - 1,
                        _curses.color_pair(2) if kvm_ok else _curses.color_pair(3),
                    )
                    ry += 1
                elif act == "sysctl_perf" and snap.is_linux:
                    ok_p = snap.perf_paranoid is not None and snap.perf_paranoid <= target_perf
                    _safe_addnstr(
                        stdscr,
                        ry,
                        rx + 1,
                        f"{'✓' if ok_p else '✗'} perf_event_paranoid: {snap.perf_paranoid} -> {target_perf} (press 'p')",
                        rw - 1,
                        _curses.color_pair(2) if ok_p else _curses.color_pair(3),
                    )
                    ry += 1
                else:
                    _safe_addnstr(stdscr, ry, rx + 1, f"• {act}", rw - 1, _curses.color_pair(1))
                    ry += 1

        manual_os = optional_manual.get(snap.platform_id, {})
        if manual_os and ry + 2 < pane_h:
            _safe_addnstr(stdscr, pane_h - 2, rx, f"Manual optional: {', '.join(manual_os.keys())}", rw, _curses.A_DIM)

        if snap.supports_dev:
            footer = " ↑/↓ Move · Space Toggle · v:KVM · p:Perf · 1:Build 2:M0 3:M1 4:Full · a/n · Enter:Preview · q:Quit "
        else:
            footer = " ↑/↓ Move · Space Toggle · 1:Build · a/n · Enter:Preview · b:Back · q:Quit "
        _safe_addnstr(stdscr, h - 1, 1, footer, w - 2, _curses.A_REVERSE)
        stdscr.refresh()

        ch = stdscr.getch()
        if ch in (ord("q"), ord("Q")):
            return "quit", selected, target_perf, kvm_mode
        if ch in (ord("b"), ord("B"), 27):
            return "back", selected, target_perf, kvm_mode
        if ch in (_curses.KEY_UP, ord("k")):
            idx = (idx - 1) % len(visible_groups)
        elif ch in (_curses.KEY_DOWN, ord("j")):
            idx = (idx + 1) % len(visible_groups)
        elif ch == ord(" "):
            gid = visible_groups[idx].group_id
            if gid in selected:
                selected.remove(gid)
            else:
                selected.add(gid)
        elif ch in (ord("v"), ord("V")) and snap.is_linux:
            kvm_mode = "disable" if kvm_mode == "enable" else "enable"
        elif ch in (ord("p"), ord("P")) and snap.is_linux:
            cur_i = VALID_PERF_LEVELS.index(target_perf) if target_perf in VALID_PERF_LEVELS else 1
            target_perf = VALID_PERF_LEVELS[(cur_i + 1) % len(VALID_PERF_LEVELS)]
        elif ch == ord("1"):
            selected = set(presets["build"])
        elif ch == ord("2") and snap.supports_dev:
            selected = set(presets["m0"])
        elif ch == ord("3") and snap.supports_dev:
            selected = set(presets["m1"])
        elif ch == ord("4") and snap.supports_dev:
            selected = set(presets["full"])
        elif ch in (ord("a"), ord("A")):
            selected = {g.group_id for g in visible_groups}
        elif ch in (ord("n"), ord("N")):
            selected.clear()
        elif ch in (_curses.KEY_ENTER, 10, 13):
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
            f" Soliton Setup — Confirm Execution Plan ({len(steps)} step(s)) ".ljust(w - 1),
            w,
            _curses.color_pair(6) | _curses.A_BOLD,
        )

        bw = max(50, w - 4)
        bh = max(12, h - 3)
        _draw_box(stdscr, 1, 2, bh, bw, "Commands To Run (zero shell scripts, argv-only)", _curses.color_pair(1))

        lines: list[tuple[str, int]] = []
        if not steps:
            lines.append(("All selected components are already present and up to date!", _curses.color_pair(2) | _curses.A_BOLD))
        else:
            for i, st in enumerate(steps, 1):
                tag = " [sudo]" if st.needs_sudo else ""
                lines.append((f"[{i:02d}] {st.phase}: {st.label}{tag}", _curses.A_BOLD | (_curses.color_pair(3) if st.needs_sudo else _curses.color_pair(1))))
                lines.append((f"     $ {st.preview}", _curses.A_NORMAL))

        view_h = bh - 5
        max_scroll = max(0, len(lines) - view_h)
        scroll = min(scroll, max_scroll)
        for row_i, (text, attr) in enumerate(lines[scroll : scroll + view_h]):
            _safe_addnstr(stdscr, 2 + row_i, 4, text, bw - 4, attr)

        by = bh - 2
        bx = 4
        for i, (_, label) in enumerate(buttons):
            attr = _curses.color_pair(5) | _curses.A_BOLD if i == b_idx else _curses.A_REVERSE
            btn_txt = f" [ {label} ] "
            _safe_addnstr(stdscr, by, bx, btn_txt, bw - bx, attr)
            bx += len(btn_txt) + 2

        _safe_addnstr(stdscr, h - 1, 1, " ↑/↓ Scroll · ←/→ Choose Action · Enter Confirm · Esc Back ", w - 2, _curses.A_REVERSE)
        stdscr.refresh()

        ch = stdscr.getch()
        if ch in (ord("q"), ord("Q")):
            return "quit"
        if ch == 27:
            return "back"
        if ch in (_curses.KEY_UP, ord("k")):
            scroll = max(0, scroll - 1)
        elif ch in (_curses.KEY_DOWN, ord("j")):
            scroll = min(max_scroll, scroll + 1)
        elif ch in (_curses.KEY_LEFT, ord("h")):
            b_idx = (b_idx - 1) % len(buttons)
        elif ch in (_curses.KEY_RIGHT, ord("l"), 9):
            b_idx = (b_idx + 1) % len(buttons)
        elif ch in (_curses.KEY_ENTER, 10, 13):
            return buttons[b_idx][0]


def run_curses_tui(
    groups: list[GroupSpec],
    presets: dict[str, list[str]],
    snap: HostSnapshot,
    pins: dict[str, Any],
    optional_manual: dict[str, dict[str, str]],
    target_perf: int,
    kvm_mode: str,
) -> tuple[str, list[PlanStep], str]:
    """Drives the multi-dialog curses flow and returns ('install'|'dry_run'|'audit'|'quit', steps, label)."""

    def _main(stdscr: Any) -> tuple[str, list[PlanStep], str]:
        _curses.curs_set(0)
        stdscr.keypad(True)
        _init_colors()
        selected: set[str] = set(presets["m0" if snap.supports_dev else "build"])
        perf_level = target_perf
        cur_kvm = kvm_mode
        label = "Soliton environment"

        while True:
            choice = _tui_welcome_dialog(stdscr, snap)
            if choice == "quit":
                return "quit", [], label
            if choice == "audit":
                return "audit", [], label
            if choice in {"m0", "m1", "full"} and not snap.supports_dev:
                resp = _tui_dev_unsupported_modal(stdscr, snap, f"Development ({choice})")
                if resp == "back":
                    continue
                choice = "build"
            if choice in presets:
                selected = set(presets[choice])
                label = "Soliton build environment" if choice == "build" else "Soliton development environment"

            while True:
                act, selected, perf_level, cur_kvm = _tui_checkbox_dialog(
                    stdscr, groups, selected, presets, snap, pins, optional_manual, perf_level, cur_kvm
                )
                if act == "quit":
                    return "quit", [], label
                if act == "back":
                    break
                steps = build_plan(selected, groups, snap, pins, perf_level, cur_kvm)
                confirm = _tui_confirm_dialog(stdscr, steps)
                if confirm == "quit":
                    return "quit", [], label
                if confirm == "back":
                    continue
                return confirm, steps, label

    return _curses.wrapper(_main)


def run_plain_interactive(
    groups: list[GroupSpec],
    presets: dict[str, list[str]],
    snap: HostSnapshot,
    pins: dict[str, Any],
    optional_manual: dict[str, dict[str, str]],
    target_perf: int,
    kvm_mode: str,
) -> tuple[str, list[PlanStep], str]:
    print_audit_table(groups, snap, pins, optional_manual, target_perf, kvm_mode)
    print("Choose setup profile:")
    print("  [1] Build from Source Only (Cross-platform: minimal stable Rust + host C/linker + git)")
    if snap.supports_dev:
        print(f"  [2] Development — M0 Foundations ({snap.platform_id.title()})")
        print("  [3] Development — M1 Kernel & Verification (+ host KVM & perf sysctl)")
        print("  [4] Development — Full M0-M5 Stack")
        print(f"  [5] Tune host sysctl + KVM ({kvm_mode}, perf_event_paranoid -> {target_perf})")
        print("  [6] Enable KVM (modprobe + persist + usermod -aG kvm)")
        print("  [7] Disable KVM (unload + blacklist + remove from kvm group)")
        print("  [8] Dry-run Build-Only plan")
    else:
        print("  [2] Dry-run Build-Only plan")
    print("  [q] Quit")

    default_choice = "2" if snap.supports_dev else "1"
    ans = input(f"\nSelection [{default_choice}]: ").strip().lower() or default_choice
    if ans == "q":
        return "quit", [], "Soliton environment"
    if ans == "1":
        steps = build_plan(set(presets["build"]), groups, snap, pins, target_perf, kvm_mode)
        label = "Soliton build environment"
    elif ((not snap.supports_dev) and ans == "2") or (snap.supports_dev and ans == "8"):
        return "dry_run", build_plan(set(presets["build"]), groups, snap, pins, target_perf, kvm_mode), "Soliton build environment"
    elif snap.supports_dev and ans == "6":
        steps = build_kvm_steps(snap, "enable")
        label = "Host KVM"
    elif snap.supports_dev and ans == "7":
        steps = build_kvm_steps(snap, "disable")
        label = "Host KVM"
    elif snap.supports_dev and ans == "5":
        steps = build_plan({"host_tuning"}, groups, snap, pins, target_perf, kvm_mode)
        label = "Host tuning"
    elif snap.supports_dev and ans in {"2", "3", "4"}:
        key = {"2": "m0", "3": "m1", "4": "full"}[ans]
        steps = build_plan(set(presets[key]), groups, snap, pins, target_perf, kvm_mode)
        label = "Soliton development environment"
    else:
        print(c(YELLOW, f"Unknown selection {ans!r}; defaulting to Build from Source Only."))
        steps = build_plan(set(presets["build"]), groups, snap, pins, target_perf, kvm_mode)
        label = "Soliton build environment"

    print_plan_summary(steps)
    go = input("Proceed with installation? [y/N]: ").strip().lower()
    if go in ("y", "yes"):
        return "install", steps, label
    return "quit", [], label


# ---------------------------------------------------------------------------
# Self-test (non-mutating, cross-platform matrix)
# ---------------------------------------------------------------------------

def _synthetic_snap(
    platform_id: str,
    pkg_manager: str,
    os_name: str,
    *,
    installed_pkgs: set[str] | None = None,
    has_host_cc: bool = False,
    has_git: bool = False,
    has_rust_conflict: bool = False,
    rust_conflict_pkgs: tuple[str, ...] = (),
    has_rustup: bool = False,
    apt_has_rustup: bool = False,
    kvm_rw: bool = False,
    in_kvm_group: bool = False,
    cpu_virt_module: str | None = None,
    kvm_module_loaded: bool = False,
    kvm_disabled_conf: bool = False,
    perf_paranoid: int | None = None,
    kptr_restrict: int | None = None,
) -> HostSnapshot:
    return HostSnapshot(
        platform_id=platform_id,
        pkg_manager=pkg_manager,
        os_name=os_name,
        arch="x86_64",
        python_version="3.14.10",
        installed_pkgs=installed_pkgs or set(),
        has_host_cc=has_host_cc,
        has_git=has_git,
        has_rust_conflict=has_rust_conflict,
        rust_conflict_pkgs=rust_conflict_pkgs,
        has_rustup=has_rustup,
        apt_has_rustup=apt_has_rustup,
        rustup_toolchains=set(),
        rustup_targets={},
        rustup_components={},
        kvm_rw=kvm_rw,
        in_kvm_group=in_kvm_group,
        kvm_session_active=in_kvm_group,
        cpu_virt_module=cpu_virt_module,
        kvm_module_loaded=kvm_module_loaded,
        kvm_disabled_conf=kvm_disabled_conf,
        virt_env="none",
        perf_paranoid=perf_paranoid,
        kptr_restrict=kptr_restrict,
        doctor=None,
    )


def run_selftest() -> int:
    pins, groups, presets, optional_manual = load_catalog()
    group_ids = {g.group_id for g in groups}
    for pname, gids in presets.items():
        missing = [g for g in gids if g not in group_ids]
        if missing:
            raise SystemExit(f"SELFTEST FAILED: preset {pname!r} references unknown groups {missing!r}")

    assert "build" in presets and "dev" in presets and presets["dev"] == presets["m0"]
    assert "host_tuning" in presets["m1"] and "host_tuning" in presets["full"]
    for lvl in VALID_PERF_LEVELS:
        assert f"kernel.perf_event_paranoid = {lvl}" in render_sysctl_conf(lvl, 0)
    assert "kvm_intel" in render_kvm_load_conf("kvm_intel")
    assert "blacklist kvm" in render_kvm_disable_conf()

    # SSRF boundary (CWE-918): the rustup URL allow-list accepts every official dist URL and
    # rejects scheme/host/path/query tricks, including lookalike hosts and traversal.
    for good_url in (
        f"{RUSTUP_DIST_BASE}/x86_64-unknown-linux-gnu/rustup-init",
        f"{RUSTUP_DIST_BASE}/x86_64-pc-windows-msvc/rustup-init.exe",
        f"{RUSTUP_DIST_BASE}/aarch64-apple-darwin/rustup-init.sha256",
    ):
        assert RUSTUP_URL_RE.fullmatch(good_url), good_url
    for bad_url in (
        "http://static.rust-lang.org/rustup/dist/x86_64-unknown-linux-gnu/rustup-init",
        f"{RUSTUP_DIST_BASE}/../../evil/rustup-init",
        "https://169.254.169.254/rustup/dist/x/rustup-init",
        f"{RUSTUP_DIST_BASE}/x/rustup-init?x=1",
        "https://static.rust-lang.org.evil.com/rustup/dist/x/rustup-init",
        f"{RUSTUP_DIST_BASE}/x%2F..%2Frustup-init",
    ):
        assert not RUSTUP_URL_RE.fullmatch(bad_url), bad_url

    # 1. Arch Linux full dev plan (including rust->rustup conflict + KVM + sysctl + xtask)
    arch_snap = _synthetic_snap(
        "arch",
        "pacman",
        "Arch Linux (selftest)",
        installed_pkgs={"rust", "git", "python"},
        has_host_cc=True,
        has_git=True,
        has_rust_conflict=True,
        rust_conflict_pkgs=("rust",),
        has_rustup=False,
        cpu_virt_module="kvm_intel",
        kvm_disabled_conf=True,
        perf_paranoid=2,
        kptr_restrict=1,
    )
    arch_full = build_plan(set(presets["full"]), groups, arch_snap, pins, target_perf=0, kvm_mode="enable")
    arch_kinds = [s.kind for s in arch_full]
    assert "pacman_remove" in arch_kinds, "expected Arch rust->rustup conflict removal step"
    assert "pacman_install" in arch_kinds, "expected pacman batch install step"
    assert "rustup_toolchain" in arch_kinds and "rustup_nightly" in arch_kinds, "expected stable + nightly"
    assert "sysctl_perf" in arch_kinds and "kvm_enable" in arch_kinds and "kvm_group_add" in arch_kinds
    assert "xtask_setup_cargo" in arch_kinds and "xtask_verify_env" in arch_kinds
    assert "rr" in optional_manual["arch"] and "schbench" in optional_manual["arch"]

    # 2. Arch KVM disable plan
    active_kvm_snap = _synthetic_snap(
        "arch",
        "pacman",
        "Arch Linux (selftest-disable)",
        has_rustup=True,
        kvm_rw=True,
        in_kvm_group=True,
        cpu_virt_module="kvm_intel",
        kvm_module_loaded=True,
        kvm_disabled_conf=False,
        perf_paranoid=0,
        kptr_restrict=0,
    )
    assert [s.kind for s in build_kvm_steps(active_kvm_snap, "disable")] == ["kvm_disable", "kvm_group_remove"]

    # 3. Ubuntu full dev plan (apt + rustup verified/apt + cargo-binstall + uv/pipx + KVM/sysctl)
    ubuntu_snap = _synthetic_snap(
        "ubuntu",
        "apt",
        "Ubuntu 24.04 LTS (selftest)",
        installed_pkgs={"rustc"},
        has_rust_conflict=True,
        rust_conflict_pkgs=("rustc",),
        has_rustup=False,
        apt_has_rustup=False,
        cpu_virt_module="kvm_amd",
        kvm_disabled_conf=False,
        perf_paranoid=4,
        kptr_restrict=1,
    )
    ubuntu_full = build_plan(set(presets["full"]), groups, ubuntu_snap, pins, target_perf=0, kvm_mode="enable")
    ub_kinds = [s.kind for s in ubuntu_full]
    assert "apt_remove" in ub_kinds and "apt_install" in ub_kinds
    assert "rustup_install_verified" in ub_kinds
    assert "rustup_toolchain" in ub_kinds and "rustup_nightly" in ub_kinds
    assert "sysctl_perf" in ub_kinds and "kvm_enable" in ub_kinds and "kvm_group_add" in ub_kinds
    assert "xtask_setup_cargo" in ub_kinds and "xtask_verify_env" in ub_kinds
    assert "limine" in optional_manual["ubuntu"]
    ub_cargo_crates = [s.args[0] for s in ubuntu_full if s.kind == "cargo_tool"]
    if "cargo-binstall" in ub_cargo_crates:
        assert ub_cargo_crates[0] == "cargo-binstall", f"cargo-binstall must run first, got {ub_cargo_crates}"

    # 4. Cross-platform minimal stable-only `build` plans (MUST exclude nightly, KVM, sysctl, cargo dev tools)
    forbidden_in_build = {
        "rustup_nightly",
        "cargo_tool",
        "kvm_enable",
        "sysctl_perf",
        "kani_setup",
        "opam_herd7",
        "xtask_verify_env",
    }
    build_matrix = [
        (_synthetic_snap("arch", "pacman", "Arch"), "pacman_install"),
        (_synthetic_snap("ubuntu", "apt", "Ubuntu 24.04", apt_has_rustup=True), "apt_install"),
        (_synthetic_snap("fedora", "dnf", "Fedora 42"), "dnf_install"),
        (_synthetic_snap("opensuse", "zypper", "openSUSE Tumbleweed"), "zypper_install"),
        (_synthetic_snap("alpine", "apk", "Alpine 3.21"), "apk_install"),
        (_synthetic_snap("freebsd", "pkg", "FreeBSD 14"), "pkg_install"),
        (_synthetic_snap("macos", "brew", "macOS 15"), "macos_xcode_clt"),
        (_synthetic_snap("windows", "winget", "Windows 11"), "winget_install"),
        (_synthetic_snap("generic", "none", "Custom OS"), "manual_notice"),
    ]
    for b_snap, expected_kind in build_matrix:
        b_steps = build_plan(set(presets["build"]), groups, b_snap, pins)
        b_kinds = {s.kind for s in b_steps}
        assert expected_kind in b_kinds, f"{b_snap.platform_id} build plan missing {expected_kind}: {b_kinds}"
        assert "rustup_toolchain" in b_kinds, f"{b_snap.platform_id} build plan missing stable rustup_toolchain"
        assert "build_verify_workspace" in b_kinds, f"{b_snap.platform_id} build plan missing build_verify_workspace"
        overlap = b_kinds & forbidden_in_build
        assert not overlap, f"{b_snap.platform_id} build plan leaked dev steps: {overlap}"
        assert b_snap.supports_dev == (b_snap.platform_id in DEV_SUPPORTED_PLATFORMS)

    # Verify FreeBSD initializes rustup-init locally after pkg install
    fb_kinds = {s.kind for s in build_plan(set(presets["build"]), groups, build_matrix[5][0], pins)}
    assert "rustup_init_local" in fb_kinds, f"FreeBSD build plan missing rustup_init_local: {fb_kinds}"

    # Verify non-Arch/Ubuntu dev-profile guardrail
    for b_snap, _ in build_matrix:
        err = validate_profile_for_host("dev", b_snap)
        if b_snap.supports_dev:
            assert err is None, f"{b_snap.platform_id} should allow dev profile, got {err}"
        else:
            assert err is not None and "--profile build" in err, f"{b_snap.platform_id} must reject dev profile"
        assert validate_profile_for_host("build", b_snap) is None, f"{b_snap.platform_id} must allow build profile"

    # Verify build-only stable step keeps user's existing default toolchain
    st_step = next(
        s for s in build_plan(set(presets["build"]), groups, build_matrix[0][0], pins) if s.kind == "rustup_toolchain"
    )
    assert st_step.args[3] == "keep_default", "build profile must not forcibly overwrite user default toolchain"

    # 5. Real non-mutating probe on this host
    real_snap = probe_host(pins, run_xtask=True)
    if real_snap.doctor is None:
        doc_summary = "unavailable"
        print(
            "setup selftest: xtask doctor bridge unavailable in this environment "
            "(no warm cargo cache) — doctor assertions skipped"
        )
    else:
        assert real_snap.doctor["toolchain_pin_sync"] is True, "rust-toolchain.toml drift detected"
        doc_summary = f"{real_snap.doctor['passed']}/{real_snap.doctor['total']}"

    print(
        f"setup selftest: OK ({len(groups)} groups, {len(presets)} presets, "
        f"9 build platforms + Arch/Ubuntu dev verified, doctor={doc_summary})"
    )
    return 0


# ---------------------------------------------------------------------------
# Entry point
# ---------------------------------------------------------------------------

def validate_profile_for_host(profile: str, snap: HostSnapshot) -> str | None:
    """Return an error string if `profile` is unsupported on `snap`, else None."""
    if profile != "build" and not snap.supports_dev:
        return (
            f"development profile `--profile {profile}` targets Arch Linux and Ubuntu "
            f"(detected `{snap.os_name}`). Use `python3 -I tools/scripts/setup.py --profile build` "
            "to build Soliton from source on this OS."
        )
    return None


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Soliton OS — cross-platform build-from-source (`--profile build`) and "
            "Arch Linux / Ubuntu development environment setup (ADR-024 / ADR-025)."
        )
    )
    parser.add_argument("--check", action="store_true", help="Audit host readiness and exit (no changes).")
    parser.add_argument(
        "--profile",
        choices=["build", "dev", "m0", "m1", "full"],
        help="Select setup profile non-interactively (`build` works on any OS; `dev`/`m0`/`m1`/`full` target Arch Linux & Ubuntu).",
    )
    parser.add_argument(
        "--kvm",
        choices=["enable", "disable"],
        default=None,
        help="Linux only: enable KVM (modprobe + /etc/modules-load.d + usermod -aG kvm) or disable KVM.",
    )
    parser.add_argument(
        "--tune-sysctl",
        action="store_true",
        help="Linux only: check and apply host perf/KVM sysctl tuning (/etc/sysctl.d/99-soliton-dev.conf) only.",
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
    parser.add_argument("--selftest", action="store_true", help="Verify pins, cross-platform catalogs, planners, and xtask bridge.")
    args = parser.parse_args(argv)

    if args.selftest:
        return run_selftest()

    pins, groups, presets, optional_manual = load_catalog()
    default_perf = int(pins.get("host_sysctl", {}).get("perf_event_paranoid", 0))
    target_perf = default_perf if args.perf_paranoid is None else args.perf_paranoid
    kvm_mode = args.kvm or "enable"
    snap = probe_host(pins, run_xtask=(args.profile != "build"))

    if args.check:
        build_only = args.profile == "build"
        rc = print_audit_table(groups, snap, pins, optional_manual, target_perf, kvm_mode, build_only=build_only)
        sys.stdout.flush()
        if (not build_only) and snap.supports_dev and find_bin("cargo"):
            _run_cargo(["xtask", "doctor"], check=False)
        return rc

    if args.kvm and not args.profile and not args.tune_sysctl:
        if not snap.is_linux:
            print(c(RED, f"Error: `--kvm` is only supported on Linux (detected `{snap.os_name}`)."))
            return 2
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
            return run_steps_with_progress(steps, dry_run=args.dry_run, profile_label="Host KVM")
        if not args.yes:
            print_plan_summary(steps)
            if not sys.stdin.isatty():
                print(c(RED, "Non-interactive stdin without --yes; aborting."))
                return 2
            ans = input(f"Apply KVM `{args.kvm}` now? [y/N]: ").strip().lower()
            if ans not in ("y", "yes"):
                print("Cancelled.")
                return 0
        return run_steps_with_progress(steps, dry_run=False, profile_label="Host KVM")

    if args.tune_sysctl:
        if not snap.is_linux:
            print(c(RED, f"Error: `--tune-sysctl` is only supported on Linux (detected `{snap.os_name}`)."))
            return 2
        print_banner(
            "Host Sysctl Tuning Check",
            f"Current: perf_event_paranoid={snap.perf_paranoid}, kptr_restrict={snap.kptr_restrict}  ->  Target: {target_perf}, 0",
        )
        print(c(DIM, f"  Level meaning: {PERF_LEVEL_LABELS[target_perf]}\n"))
        steps = build_plan({"host_tuning"}, groups, snap, pins, target_perf, kvm_mode)
        if args.dry_run or not steps:
            return run_steps_with_progress(steps, dry_run=args.dry_run, profile_label="Host sysctl tuning")
        if not args.yes:
            print_plan_summary(steps)
            if not sys.stdin.isatty():
                print(c(RED, "Non-interactive stdin without --yes; aborting."))
                return 2
            ans = input("Apply host sysctl & KVM tuning now? [y/N]: ").strip().lower()
            if ans not in ("y", "yes"):
                print("Cancelled.")
                return 0
        return run_steps_with_progress(steps, dry_run=False, profile_label="Host sysctl tuning")

    if args.profile:
        prof_err = validate_profile_for_host(args.profile, snap)
        if prof_err is not None:
            print(c(RED, f"Error: {prof_err}"))
            return 2
        steps = build_plan(set(presets[args.profile]), groups, snap, pins, target_perf, kvm_mode)
        label = "Soliton build environment" if args.profile == "build" else "Soliton development environment"
        if args.dry_run:
            return run_steps_with_progress(steps, dry_run=True, profile_label=label)
        if not args.yes:
            print_plan_summary(steps)
            if not sys.stdin.isatty():
                print(c(RED, "Non-interactive stdin without --yes; aborting."))
                return 2
            ans = input("Execute these steps now? [y/N]: ").strip().lower()
            if ans not in ("y", "yes"):
                print("Cancelled.")
                return 0
        return run_steps_with_progress(steps, dry_run=False, profile_label=label)

    # Interactive mode: full-screen curses dialogs on a POSIX TTY, plain ANSI fallback on Windows/non-TTY.
    use_curses = (_curses is not None) and (not args.plain) and sys.stdin.isatty() and sys.stdout.isatty()
    if use_curses:
        action, steps, label = run_curses_tui(groups, presets, snap, pins, optional_manual, target_perf, kvm_mode)
    else:
        action, steps, label = run_plain_interactive(groups, presets, snap, pins, optional_manual, target_perf, kvm_mode)

    if action == "quit":
        print("Cancelled — no changes made.")
        return 0
    if action == "audit":
        rc = print_audit_table(groups, snap, pins, optional_manual, target_perf, kvm_mode)
        sys.stdout.flush()
        if snap.supports_dev and find_bin("cargo"):
            _run_cargo(["xtask", "doctor"], check=False)
        return rc
    return run_steps_with_progress(steps, dry_run=(action == "dry_run"), profile_label=label)


if __name__ == "__main__":
    raise SystemExit(main())
