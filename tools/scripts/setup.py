#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Environment bootstrapper and readiness auditor for this tree.

Two toolchains, both pinned, both required — this is the answer to "nightly or
stable?": the kernel needs `#![feature(abi_x86_interrupt)]` (unstable in any
released stable, one line in kernel/src/main.rs), and userspace builds against
the forked Rust std whose compiler IS a nightly (cargo 1.99.0-nightly base;
stable cannot provide an x86_64-unknown-edos std). The greenfield tree ran its
kernel on stable 1.100.1 only because its lint banned #![feature] wholesale —
a discipline this tree does not follow. So setup.py installs exactly the pins:

  kernel:    nightly-2026-03-06   (kernel/rust-toolchain.toml — the source of truth)
  userspace: channel `edos`      (toolchain/edos.pin — the fork rev; prebuilt asset)
  tools:     `nightly` as resolved by the root rust-toolchain.toml (upstream keeps
             it unpinned; setup.py reports which nightly that resolves to)

Profiles: `--profile build` (host tools + catalogs, any OS), `dev` (+ kernels,
QEMU, gdb — the everyday set), `full` (+ perf, ssh-check client, fonts).
Missing pieces are loud, with the exact install command (owner rule), never
silent. Nothing here runs shell: package groups come from tools/setup-platforms.toml.

Usage:
  python3 -I tools/scripts/setup.py --check
  python3 -I tools/scripts/setup.py --profile dev --dry-run
  python3 -I tools/scripts/setup.py --profile full --install
  python3 -I tools/scripts/setup.py --install-toolchain   # fetch the forked Rust
  python3 -I tools/scripts/setup.py --kvm
  python3 -I tools/scripts/setup.py --tune-sysctl
  python3 -I tools/scripts/setup.py --selftest
"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent.parent
CATALOG_PATH = REPO_ROOT / "tools" / "setup-platforms.toml"
KERNEL_PIN_PATH = REPO_ROOT / "kernel" / "rust-toolchain.toml"
FORK_PIN_PATH = REPO_ROOT / "toolchain" / "edos.pin"

# Where the forked toolchain installs (README's documented layout).
FORK_INSTALL_DIR = Path.home() / "edos-toolchain"
FORK_RELEASE = "edos-toolchain"
FORK_REPO = "edg-l/edos"  # the asset is published on the FORK's release; see FORK_PIN for our own later

DISTRO_PKG = {
    "arch": "sudo pacman -S --needed",
    "debian": "sudo apt-get install",
    "fedora": "sudo dnf install",
    "alpine": "sudo apk add",
}
# Value -> distro key for the catalog; probe order matters (Debian family first
# because /etc/os-release ID may be missing while ID_LIKE carries the truth).
DISTRO_KEYS = ("debian", "arch", "fedora", "alpine")


@dataclass
class Probe:
    name: str
    ok: bool
    detail: str = ""
    why: str = ""
    fix: str = ""
    optional: bool = False


@dataclass
class HostSnapshot:
    os_id: str = ""
    os_like: str = ""
    distro_key: str = ""
    paths: dict[str, bool] = field(default_factory=dict)


def detect_distro() -> HostSnapshot:
    snap = HostSnapshot()
    try:
        text = Path("/etc/os-release").read_text(encoding="utf-8")
        fields: dict[str, str] = {}
        for line in text.splitlines():
            if "=" in line:
                k, _, v = line.partition("=")
                fields[k.strip()] = v.strip().strip('"')
        snap.os_id = fields.get("ID", "").lower()
        snap.os_like = fields.get("ID_LIKE", "").lower()
    except OSError:
        pass
    for key in DISTRO_KEYS:
        if key in snap.os_id.split() or key in snap.os_like.split():
            snap.distro_key = key
            break
    return snap


def kernel_nightly() -> str:
    import tomllib as tl

    try:
        with KERNEL_PIN_PATH.open("rb") as fh:
            return tl.load(fh)["toolchain"]["channel"]
    except (OSError, KeyError, tl.TOMLDecodeError):
        return "nightly-2026-03-06"


def fork_pin() -> dict[str, str]:
    """KEY=value pairs from toolchain/edos.pin (sourced by scripts; no spaces)."""
    pins: dict[str, str] = {}
    try:
        for line in FORK_PIN_PATH.read_text(encoding="utf-8").splitlines():
            line = line.strip()
            if line and not line.startswith("#") and "=" in line:
                k, _, v = line.partition("=")
                pins[k.strip()] = v.strip()
    except OSError:
        pass
    return pins


def load_catalog() -> dict[str, dict[str, object]]:
    with CATALOG_PATH.open("rb") as fh:
        return tomllib.load(fh)


def probe(name: str, why: str = "", optional: bool = False) -> Probe:
    found = shutil.which(name)
    return Probe(name=name, ok=found is not None, detail=found or "", why=why, optional=optional)


def rustup_toolchain_installed(channel: str) -> bool:
    res = subprocess.run(
        ["rustup", "toolchain", "list"], shell=False, capture_output=True, text=True, check=False
    )
    if res.returncode != 0:
        return False
    for line in res.stdout.splitlines():
        if not line.split():
            continue
        name = line.split()[0]
        # rustup prints the host triple suffix on installed pins
        # (`nightly-2026-03-06-x86_64-unknown-linux-gnu`); match either form.
        if name == channel or name.startswith(channel + "-"):
            return True
    return False


def plan_packages(profile: str, snap: HostSnapshot, catalog: dict[str, dict[str, object]]) -> list[tuple[str, str]]:
    """(group, [packages]) the profile owes on this distro. Unknown distro -> [] (loud)."""
    groups: list[str] = ["qemu-build", "qemu-run", "rust-host", "gdb-tools"]
    if profile in {"dev", "full"}:
        groups += ["net-check"]
    if profile == "full":
        groups += ["perf-tools", "fonts"]
    plan: list[tuple[str, str]] = []
    for group in groups:
        entry = catalog.get(group)
        if not isinstance(entry, dict):
            continue
        pkgs = entry.get(snap.distro_key)
        if isinstance(pkgs, list):
            plan.append((group, " ".join(str(p) for p in pkgs)))
    return plan


def install_command(distro_key: str, packages: str) -> str:
    base = DISTRO_PKG.get(distro_key, "sudo <pkg-manager> install")
    return f"{base} {packages}"


def run_check(profile: str) -> int:
    catalog = load_catalog()
    snap = detect_distro()
    nightly = kernel_nightly()
    pins = fork_pin()

    print(f"setup --check (profile={profile}, distro={snap.os_id or 'unknown'} -> {snap.distro_key or 'UNMAPPED'})")
    print(f"  pins: kernel={nightly}, fork={pins.get('EDOS_RUST_REV', 'unreadable')} ({pins.get('EDOS_RUST_BRANCH', '?')})")

    probes = [
        probe("python3", "the harness"),
        probe("git", "everything"),
        probe("curl", "OVMF/Limine fetches"),
        probe("make", "the build"),
        probe("xorriso", "ISO construction"),
        probe("sgdisk", "GPT images"),
        probe("mformat", "FAT ESP / EFS images"),
        probe("mmd", "FAT ESP"),
        probe("mcopy", "FAT ESP"),
        probe("qemu-system-x86_64", "all boots"),
        probe("qemu-img", "disk images"),
        probe("cargo", "host builds"),
        probe("rustup", "toolchains"),
        probe("rust-gdb", "kernel debugging", optional=(profile == "build")),
        probe("objcopy", "kernel strip"),
        probe("zstd", "forked-toolchain extraction"),
        probe("ssh", "ssh-check", optional=profile != "full"),
        probe("perf", "perf-kvm", optional=profile != "full"),
    ]
    missing: list[Probe] = []
    failed = False
    for p in probes:
        mark = " OK " if p.ok else ("opt " if p.optional else "MISS")
        print(f"  [{mark}] {p.name:<20} {p.why}")
        if not p.ok and not p.optional:
            missing.append(p)
            failed = True

    # Toolchains are pins, not whichever rustup resolves.
    if not rustup_toolchain_installed(nightly):
        print(f"  [MISS] nightly pin           rustup toolchain install {nightly} "
              "--profile minimal --component rust-src,llvm-tools-preview,clippy,rustfmt --target x86_64-unknown-none")
        failed = True
    else:
        print(f"  [ OK ] nightly pin           {nightly}")
    has_edos = rustup_toolchain_installed("edos")
    if has_edos:
        print("  [ OK ] edos fork toolchain   rustup channel `edos`")
    else:
        print("  [MISS] edos fork toolchain   python3 -I tools/scripts/setup.py --install-toolchain")
        failed = profile in {"dev", "full"}

    if missing:
        print("\nmissing host packages:")
        groups = plan_packages(profile, snap, catalog)
        pkgs = " ".join(pkgs for _, pkgs in groups)
        if pkgs:
            print(f"  {install_command(snap.distro_key, pkgs)}")
        else:
            print(f"  (no catalog group for distro '{snap.distro_key or snap.os_id}' — add one to tools/setup-platforms.toml)")

    if failed:
        print("Summary: NOT READY")
        return 1
    print("Summary: READY")
    return 0


def run_plan(profile: str, dry_run: bool) -> int:
    catalog = load_catalog()
    snap = detect_distro()
    groups = plan_packages(profile, snap, catalog)
    nightly = kernel_nightly()
    pins = fork_pin()
    rev = pins.get("EDOS_RUST_REV", "")

    steps: list[tuple[str, list[str]]] = []
    for group, pkgs in groups:
        steps.append((f"packages:{group}", install_command(snap.distro_key, pkgs).split()))
    steps.append((
        f"rustup:{nightly}",
        ["rustup", "toolchain", "install", nightly, "--profile", "minimal",
         "--component", "rust-src", "--component", "llvm-tools-preview",
         "--component", "clippy", "--component", "rustfmt",
         "--target", "x86_64-unknown-none"],
    ))
    steps.append((
        "rustup:edos-fork",
        ["python3", "-I", str(Path(__file__).resolve()), "--install-toolchain"],
    ))

    print(f"plan (profile={profile}, distro={snap.distro_key or snap.os_id or 'unknown'}, dry_run={dry_run}):")
    for label, cmd in steps:
        print(f"  {label:<22} {' '.join(cmd)}")
    if rev:
        print(f"  fork pin: {pins.get('EDOS_RUST_REPO', '')} @ {rev[:12]} branch {pins.get('EDOS_RUST_BRANCH', '')}")
    if not snap.distro_key:
        print("  ERROR: unmapped distro — extend tools/setup-platforms.toml before installing", file=sys.stderr)
        return 1
    if dry_run:
        return 0

    for label, cmd in steps:
        print(f"[RUN ] {label}")
        res = subprocess.run(cmd, shell=False, capture_output=True, text=True, check=False)
        if res.returncode != 0:
            print(res.stdout[-800:], file=sys.stderr)
            print(res.stderr[-800:], file=sys.stderr)
            print(f"FAILED: {label} (rc={res.returncode})", file=sys.stderr)
            return res.returncode
    print("install: complete — re-run --check to verify")
    return 0


def install_fork_toolchain(dry_run: bool = False) -> int:
    """Download the CI-built fork toolchain pinned by toolchain/edos.pin and link it.

    The asset name embeds the pinned rev, so a moved pin can never silently
    install the wrong compiler: the download just 404s."""
    pins = fork_pin()
    rev = pins.get("EDOS_RUST_REV", "")
    if not rev:
        print("toolchain/edos.pin unreadable", file=sys.stderr)
        return 1
    asset = f"edos-toolchain-{rev}.tar.zst"
    dl_dir = Path.home() / "edos-toolchain-dl"
    tarball = dl_dir / asset
    link_target = FORK_INSTALL_DIR
    print(f"fork toolchain: rev={rev[:12]} -> rustup channel `edos`")
    if link_target.is_dir() and (link_target / "bin" / "cargo").is_file() and rustup_toolchain_installed("edos"):
        print("already installed and linked; nothing to do")
        return 0
    steps: list[tuple[str, list[str]]] = [
        ("mkdir dl", ["mkdir", "-p", str(dl_dir)]),
        ("download", ["gh", "release", "download", FORK_RELEASE, "--repo", FORK_REPO, "--pattern", asset, "--dir", str(dl_dir)]),
        ("mkdir install", ["mkdir", "-p", str(link_target)]),
        ("extract", ["tar", "--zstd", "-xf", str(tarball), "-C", str(link_target)]),
        ("link", ["rustup", "toolchain", "link", "edos", str(link_target)]),
    ]
    for label, cmd in steps:
        print(f"  {label}: {' '.join(cmd)}")
    if dry_run:
        return 0
    for label, cmd in steps:
        if label == "download" and tarball.is_file():
            print(f"  download: cached ({tarball.stat().st_size:,} bytes)")
            continue
        if label == "extract" and link_target.is_dir() and any(link_target.iterdir()):
            print("  extract: target non-empty; skipping (delete it to re-extract)")
            continue
        res = subprocess.run(cmd, shell=False, capture_output=True, text=True, check=False)
        if res.returncode != 0:
            tail = (res.stderr or res.stdout).strip().splitlines()[-2:]
            print(f"  FAILED: {label}: {' | '.join(tail)}", file=sys.stderr)
            if label == "download":
                print(
                    f"  NOTE: asset {asset} not found on {FORK_REPO} — upstream may not have published this rev.\n"
                    "        Build the fork yourself: git clone -b "
                    f"{pins.get('EDOS_RUST_BRANCH', 'edos_std_v3')} https://github.com/edg-l/rust.git && cd rust && ./x install\n"
                    f"        then: rustup toolchain link edos <install-prefix>",
                    file=sys.stderr,
                )
            return res.returncode or 1
    print("fork toolchain: installed; `cargo +edos --version` to confirm")
    return 0


def run_kvm(dry_run: bool) -> int:
    """Ensure /dev/kvm exists and is accessible: module, udev rule, group membership."""
    steps: list[tuple[str, list[str]]] = []
    if not Path("/dev/kvm").exists():
        steps.append(("load kvm modules", ["sudo", "modprobe", "kvm_intel"]))
    steps.append(("kvm udev rule", ["sudo", "tee", "/etc/udev/rules.d/99-kvm4all.rules"]))
    stdin = 'KERNEL=="kvm", GROUP="kvm", MODE="0666", OPTIONS+="static_node=kvm"\n'
    steps.append(("reload udev", ["sudo", "udevadm", "control", "--reload-rules"]))
    steps.append(("trigger udev", ["sudo", "udevadm", "trigger", "--name-match=kvm"]))
    print("kvm setup:")
    for label, cmd in steps:
        print(f"  {label}: {' '.join(cmd)}" + (f"  <<< {stdin.strip()!r}" if label.startswith("kvm udev") else ""))
    if dry_run:
        return 0
    for label, cmd in steps:
        res = subprocess.run(cmd, shell=False, capture_output=True, text=True, check=False,
                             input=stdin if label.startswith("kvm udev") else None)
        if res.returncode != 0:
            print(f"FAILED: {label}: {(res.stderr or res.stdout).strip()[-300:]}", file=sys.stderr)
            return res.returncode or 1
    # Group membership can only be repaired by the user logging in again.
    res = subprocess.run(["id", "-Gn"], shell=False, capture_output=True, text=True, check=False)
    if "kvm" not in res.stdout.split():
        print("NOTE: you are not in the `kvm` group — `sudo usermod -aG kvm $USER`, then re-login.", file=sys.stderr)
    else:
        print("kvm: ready")
    return 0


SYSCTLS = {
    "kernel.perf_event_paranoid": "1",
    "kernel.kptr_restrict": "0",
}


def run_sysctl(dry_run: bool) -> int:
    """Relaxed perf controls so perf-kvm can sample guest kernels (host tuning)."""
    conf = "/etc/sysctl.d/99-edos-dev.conf"
    body = "".join(f"{k} = {v}\n" for k, v in SYSCTLS.items())
    print(f"sysctl tuning -> {conf}:")
    for k, v in SYSCTLS.items():
        print(f"  {k} = {v}")
    if dry_run:
        return 0
    res = subprocess.run(
        ["sudo", "tee", conf], shell=False, capture_output=True, text=True, check=False, input=body,
    )
    if res.returncode != 0:
        print(f"FAILED: {res.stderr.strip()[-200:]}", file=sys.stderr)
        return res.returncode or 1
    res = subprocess.run(["sudo", "sysctl", "--system"], shell=False, capture_output=True, text=True, check=False)
    if res.returncode != 0:
        print(f"FAILED sysctl --system: {res.stderr.strip()[-200:]}", file=sys.stderr)
        return res.returncode or 1
    print("sysctl: applied")
    return 0


def run_selftest() -> int:
    catalog = load_catalog()
    # Every group must carry every distro key so --install never silently skips one.
    for group, entry in catalog.items():
        if not isinstance(entry, dict):
            raise SystemExit(f"SELFTEST FAILED: group {group} is not a table")
        for key in DISTRO_KEYS:
            if key not in entry:
                raise SystemExit(f"SELFTEST FAILED: group {group} missing distro key '{key}'")
            if not isinstance(entry[key], list) or not entry[key]:
                raise SystemExit(f"SELFTEST FAILED: group {group}.{key} must be a non-empty list")
    # Plan selection: profile caps, unknown distro -> empty (loud in run_plan).
    dev = plan_packages("dev", HostSnapshot(distro_key="arch"), catalog)
    names = {g for g, _ in dev}
    assert {"qemu-build", "qemu-run", "rust-host", "gdb-tools", "net-check"} <= names, names
    assert "perf-tools" not in names and "fonts" not in names
    full = plan_packages("full", HostSnapshot(distro_key="arch"), catalog)
    assert {"perf-tools", "fonts"} <= {g for g, _ in full}
    assert plan_packages("dev", HostSnapshot(distro_key=""), catalog) == [], "unmapped distro must plan nothing"
    # The Arch qemu-run group carries the virtio-vga lesson.
    qemu_run = catalog["qemu-run"]["arch"]
    assert any("virtio" in str(p) for p in qemu_run), qemu_run
    # Pin readers survive a missing file and find the real pins on this tree.
    assert kernel_nightly().startswith("nightly-")
    pins = fork_pin()
    assert "EDOS_RUST_REV" in pins and len(pins["EDOS_RUST_REV"]) == 40
    print("setup selftest: OK (catalog completeness across 4 distros, profile caps, unmapped distro, pins, virtio-vga lesson)")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Dev-environment bootstrap + readiness audit.")
    parser.add_argument("--check", action="store_true", help="Probe every requirement; loud, exit 1 if unready.")
    parser.add_argument("--profile", default="dev", choices=["build", "dev", "full"])
    parser.add_argument("--install", action="store_true", help="Install packages + toolchains for the profile.")
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--install-toolchain", action="store_true", help="Fetch + link the pinned forked Rust toolchain.")
    parser.add_argument("--kvm", action="store_true", help="Ensure /dev/kvm access (module, udev, group note).")
    parser.add_argument("--tune-sysctl", action="store_true", help="Relax perf_event_paranoid/kptr_restrict for perf-kvm.")
    parser.add_argument("--selftest", action="store_true")
    args = parser.parse_args()

    if args.selftest:
        return run_selftest()
    if args.check:
        return run_check(args.profile)
    if args.install_toolchain:
        return install_fork_toolchain(dry_run=args.dry_run)
    if args.kvm:
        return run_kvm(args.dry_run)
    if args.tune_sysctl:
        return run_sysctl(args.dry_run)
    if args.install:
        return run_plan(args.profile, args.dry_run)
    if args.dry_run:
        return run_plan(args.profile, dry_run=True)
    parser.print_help()
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
