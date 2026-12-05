#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Build the Soliton kernel, boot images and host tools: presets → options → plan → live progress.

Flags preselect the dialogs and presets preselect the flags:

  python3 -I tools/scripts/build.py                    TUI: presets → options → plan → progress → result
  python3 -I tools/scripts/build.py --preset vmware    straight to the options form
  python3 -I tools/scripts/build.py --preset ci --yes  no dialogs: every profile, release, qemu-exit, boot dirs
  python3 -I tools/scripts/build.py --profile minimal --images vvfat --yes
  python3 -I tools/scripts/build.py --list             presets and the artifacts on disk
  python3 -I tools/scripts/build.py --dry-run --json   the plan as one JSON document
  python3 -I tools/scripts/build.py --selftest

Artifacts: `build/kernel/soliton-<profile>[-release][-qemu-exit].elf` with a `.toml` provenance
manifest, and `build/images/soliton-<profile>{-vvfat,.img,.vmdk,.iso,.vmx}`.
"""

from __future__ import annotations

import argparse
import dataclasses
import datetime
import json
import struct
import subprocess
import sys
import tempfile
import time
from collections.abc import Callable, Sequence
from dataclasses import dataclass, replace
from functools import partial
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))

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
    StepResult,
    all_ok,
    c,
    confirm,
    form,
    format_age,
    format_bytes,
    gaps_lines,
    menu,
    plan_lines,
    prerequisite_gaps,
    render_table,
    result_lines,
    run_steps,
    run_steps_live,
    run_steps_plain,
    viewer,
)
from tui.cli import (
    BUILD_DIR,
    REPO_ROOT,
    add_common_flags,
    dump_json,
    list_arg,
    py_argv,
    rel,
    unattended,
    wants_tui,
)

SUBTITLE = "Presets preselect the options; every option is also a flag (--help)"

PROFILES = ("minimal", "desktop", "debug")
IMAGE_CHOICES = ("none", "vvfat", "img", "vmdk", "iso", "all", "vmware")
TARGETS = ("kernel", "images", "workspace", "tools", "errors", "all")

# What image.py runs per format and the firmware it needs: a missing tool is reported with its
# install instruction before the build starts, not in the middle of it.
FORMAT_NEEDS = {
    "vvfat": ((), ("limine",)),
    "img": (("sgdisk", "mformat", "mmd", "mcopy"), ("limine",)),
    "vmdk": (("sgdisk", "mformat", "mmd", "mcopy", "qemu-img"), ("limine",)),
    "iso": (("xorriso",), ("limine", "limine-cd")),
}
FORMAT_LABEL = {"vvfat": "QEMU boot dir", "img": "GPT disk image", "vmdk": "VMware disk", "iso": "UEFI ISO"}
FORMAT_STEPS = {
    "none": (),
    "vvfat": ("vvfat",),
    "img": ("img",),
    "vmdk": ("vmdk",),
    "iso": ("iso",),
    "all": ("vvfat", "vmdk", "iso"),
    "vmware": ("vmdk", "iso"),
}
# The artifact run.py boots for an image choice: the boot dir when there is one, else the disk or ISO.
BOOT_FORMAT = {"vvfat": "vvfat", "img": "img", "vmdk": "img", "iso": "iso", "all": "vvfat", "vmware": "img"}
IMAGE_KINDS = ("vvfat", "img", "vmdk", "iso", "vmx")

CLEAN_SRC = """import shutil, sys
from pathlib import Path
for name in sys.argv[1:]:
    path = Path(name)
    if path.is_dir():
        shutil.rmtree(path)
        print('removed', name)
"""

PlanFn = Callable[["BuildOptions"], list[Step]]


@dataclass
class Preset:
    key: str
    label: str
    detail: str
    options: dict[str, Any]


def _preset(key: str, label: str, detail: str, **options: Any) -> Preset:
    base: dict[str, Any] = {
        "profiles": ("minimal",),
        "release": False,
        "qemu_exit": False,
        "images": "vvfat",
        "smoke": False,
    }
    return Preset(key, label, detail, {**base, **options})


PRESETS: tuple[Preset, ...] = (
    _preset(
        "qemu",
        "QEMU boot dir",
        "Kernel ELF + the UEFI VVFAT boot directory: the fast path run.py, vm.py and the T3 gate boot in QEMU/KVM.",
    ),
    _preset(
        "kernel",
        "Kernel ELF only",
        "Compile soliton-kernel for the chosen profiles. No images, nothing is booted.",
        images="none",
    ),
    _preset(
        "disk",
        "QEMU disk image",
        "Kernel ELF + a GPT disk with a FAT32 EFI system partition (.img): what a real UEFI boot does.",
        images="img",
    ),
    _preset(
        "iso",
        "UEFI ISO image",
        "Kernel ELF + an El Torito UEFI .iso for CD boot and bare metal.",
        images="iso",
    ),
    _preset(
        "vmware",
        "VMware bundle",
        "Kernel ELF + .vmdk + .iso + .vmx, ready to copy to the dev machine that has VMware "
        "Workstation/Player. Nothing here launches VMware: those tests are human-interactive.",
        images="vmware",
    ),
    _preset(
        "smoke",
        "Boot check",
        "qemu-exit kernel + boot dir, then boot it in QEMU/KVM and verify the boot markers "
        "(what the T3 gate does per profile).",
        qemu_exit=True,
        smoke=True,
    ),
    _preset(
        "release",
        "Release build",
        "Optimised kernel ELF + the QEMU boot dir.",
        release=True,
    ),
    _preset(
        "ci",
        "CI set",
        "All three profiles, release, qemu-exit, boot dirs: the set the T3 gate builds.",
        profiles=PROFILES,
        release=True,
        qemu_exit=True,
    ),
    Preset("custom", "Custom", "Keep the options as they are and edit them by hand.", {}),
)
PRESET_BY_KEY = {p.key: p for p in PRESETS}


@dataclass
class BuildOptions:
    """Everything a build depends on. The flags, the presets and the options form all set these."""

    preset: str = ""  # "" = not chosen yet: the TUI starts at the presets menu
    profiles: tuple[str, ...] = ("minimal",)
    release: bool = False
    qemu_exit: bool = False
    kernel: bool = True  # False: reuse the ELF in kernel_dir and rebuild only the images
    images: str = "vvfat"
    size_mib: int = 64
    jobs: int = 0  # 0 = cargo's default
    out_dir: str = "build/images"
    kernel_dir: str = "build/kernel"
    workspace: bool = False
    tools: bool = False
    errors: bool = False
    clean: bool = False
    run: bool = False
    smoke: bool = False


def apply_preset(key: str, base: BuildOptions) -> BuildOptions:
    preset = PRESET_BY_KEY.get(key)
    if preset is None:
        raise SystemExit(f"unknown preset {key!r}; expected one of: {', '.join(p.key for p in PRESETS)}")
    return replace(base, preset=key, **preset.options)


def variant(opts: BuildOptions) -> str:
    return ("release" if opts.release else "debug") + ("+qemu-exit" if opts.qemu_exit else "")


def elf_path(opts: BuildOptions, profile: str) -> Path:
    suffix = ("-release" if opts.release else "") + ("-qemu-exit" if opts.qemu_exit else "")
    return Path(opts.kernel_dir) / f"soliton-{profile}{suffix}.elf"


def artifact(opts: BuildOptions, profile: str, kind: str) -> Path:
    """`soliton-<profile>-vvfat` (a directory) or `soliton-<profile>.<kind>` under the images dir."""
    if kind == "vvfat":
        return Path(opts.out_dir) / f"soliton-{profile}-vvfat"
    return Path(opts.out_dir) / f"soliton-{profile}.{kind}"


def produced(opts: BuildOptions, profile: str) -> list[Path]:
    """Everything this build writes for one profile, in plan order."""
    out = [elf_path(opts, profile)] if opts.kernel else []
    for fmt in FORMAT_STEPS[opts.images]:
        out.append(artifact(opts, profile, fmt))
    if opts.images == "vmware":
        out.append(artifact(opts, profile, "vmx"))
    return out


def boot_format(opts: BuildOptions) -> str | None:
    return None if opts.images == "none" else BOOT_FORMAT[opts.images]


def summary(opts: BuildOptions) -> str:
    who = "all profiles" if opts.profiles == PROFILES else " + ".join(opts.profiles)
    image = "no images" if opts.images == "none" else opts.images
    return f"{who} · {variant(opts)} · {image}"


def validate(opts: BuildOptions) -> list[str]:
    """Why this build cannot run as asked (shown before anything starts)."""
    problems: list[str] = []
    if opts.images not in IMAGE_CHOICES:
        problems.append(f"unknown image choice {opts.images!r}; expected one of: {', '.join(IMAGE_CHOICES)}")
    if opts.images in {"img", "vmdk", "all", "vmware"} and not 36 <= opts.size_mib <= 65536:
        problems.append(f"disk size {opts.size_mib} MiB is outside 36 … 65536 (UEFI GPT + FAT32 ESP needs 36)")
    if not opts.kernel:
        missing = [str(elf_path(opts, p)) for p in opts.profiles if not elf_path(opts, p).is_file()]
        if missing:
            problems.append(
                "kernel ELF not found with “Rebuild kernel” off: " + ", ".join(missing) + " — turn it on first"
            )
    if opts.smoke and boot_format(opts) is None:
        problems.append("a boot check needs a bootable image: choose an image format other than “none”")
    if opts.run and boot_format(opts) is None:
        problems.append("“Boot in QEMU after” needs a bootable image: choose an image format other than “none”")
    return problems


def smoke_steps(opts: BuildOptions) -> list[Step]:
    """The boot check as steps, whenever a bootable format is selected — the result
    dialog's "Boot check" button runs this too, so `opts.smoke` must not gate it here
    (that flag only decides whether the plan includes the check on its own)."""
    fmt = boot_format(opts)
    if fmt is None:
        return []
    return [
        Step(
            f"Boot check — {profile}",
            py_argv("run.py", "--smoke", "--profile", profile, "--format", fmt),
            tools=("qemu-system-x86_64",),
            files=("ovmf", "limine"),
        )
        for profile in opts.profiles
    ]


def plan_build(opts: BuildOptions) -> list[Step]:
    """The whole build as ordered steps: a pure function of the options, so it is testable and previewable."""
    steps: list[Step] = []
    if opts.clean:
        steps.append(
            Step("Clean build outputs", [sys.executable, "-I", "-c", CLEAN_SRC, opts.kernel_dir, opts.out_dir])
        )
    jobs = {"CARGO_BUILD_JOBS": str(opts.jobs)} if opts.jobs > 0 else {}
    if opts.errors:
        steps.append(Step("Generate SolError tables", ["cargo", "xtask", "gen-errors"], tools=("cargo",)))
    for profile in opts.profiles:
        elf = elf_path(opts, profile)
        if opts.kernel:
            argv = ["cargo", "xtask", "build", "--profile", profile]
            if opts.qemu_exit:
                argv.append("--qemu-exit")
            if opts.release:
                argv.append("--release")
            steps.append(
                Step(f"Kernel {profile} ({variant(opts)})", [*argv, "--out", str(elf)], tools=("cargo",), env=jobs)
            )
        for fmt in FORMAT_STEPS[opts.images]:
            tools, files = FORMAT_NEEDS[fmt]
            steps.append(
                Step(
                    f"{FORMAT_LABEL[fmt]} — {profile}",
                    py_argv(
                        "image.py",
                        "--format",
                        fmt,
                        "--kernel",
                        str(elf),
                        "--profile",
                        profile,
                        "--out-dir",
                        opts.out_dir,
                        "--size-mib",
                        str(opts.size_mib),
                    ),
                    tools=tools,
                    files=files,
                )
            )
        if opts.images == "vmware":
            steps.append(
                Step(
                    f"VMware .vmx — {profile}",
                    py_argv(
                        "vm.py",
                        "--write-vmx",
                        str(artifact(opts, profile, "vmx")),
                        "--vmdk",
                        str(artifact(opts, profile, "vmdk")),
                        "--iso",
                        str(artifact(opts, profile, "iso")),
                        "--profile-vmx",
                        profile,
                    ),
                )
            )
    if opts.workspace:
        steps.append(
            Step(
                f"Host workspace ({variant(opts).split('+')[0]})",
                ["cargo", "build", "--workspace", *(["--release"] if opts.release else [])],
                tools=("cargo",),
                env=jobs,
            )
        )
    if opts.tools:
        steps.append(
            Step(
                "Host tools (release)",
                ["cargo", "build", "--release", "-p", "soliton-xtask", "-p", "soliton-bench", "-p", "soliton-sim"],
                tools=("cargo",),
                env=jobs,
            )
        )
    if opts.smoke:
        steps.extend(smoke_steps(opts))
    return steps


def run_argv(opts: BuildOptions, profile: str) -> list[str]:
    """run.py for one profile's bootable artifact (the interactive hand-off after a build)."""
    fmt = boot_format(opts)
    return py_argv("run.py", "--profile", profile, *(("--format", fmt) if fmt else ()))


# ---------- options form ----------


def make_fields(opts: BuildOptions) -> list[Field]:
    all_profiles = set(opts.profiles) == set(PROFILES)
    return [
        Field(
            "profile",
            "Profiles",
            "choice",
            "all" if all_profiles else opts.profiles[0],
            choices=[("minimal", "minimal"), ("desktop", "desktop"), ("debug", "debug"), ("all three", "all")],
            help="minimal: 1 CPU, IOMMU optional — the profile with the ≤ 2 MiB footprint budget\n"
            "desktop: 256 CPUs, IOMMU, pager\ndebug: desktop + tracing and fault injection",
        ),
        Field(
            "mode",
            "Mode",
            "choice",
            "release" if opts.release else "debug",
            choices=[("debug (fast build)", "debug"), ("release (optimised)", "release")],
            help="cargo dev or release profile for the kernel crates",
        ),
        Field(
            "qemu_exit",
            "qemu-exit",
            "bool",
            opts.qemu_exit,
            help="End the boot through isa-debug-exit (success 33 / failure 35) instead of halting.\n"
            "Automated boot checks need it; an interactive session does not.",
        ),
        Field(
            "kernel",
            "Rebuild kernel",
            "bool",
            opts.kernel,
            help="off: reuse the kernel ELF already in the kernel dir and rebuild only the images",
        ),
        Field(
            "images",
            "Images",
            "choice",
            opts.images,
            choices=[
                ("none", "none"),
                ("QEMU boot dir (vvfat)", "vvfat"),
                ("GPT disk image (.img)", "img"),
                ("VMware disk (.vmdk)", "vmdk"),
                ("UEFI ISO (.iso)", "iso"),
                ("everything", "all"),
                ("VMware bundle (.vmdk + .iso + .vmx)", "vmware"),
            ],
            help="What image.py builds from each kernel ELF into the images dir.\n"
            "vmware writes a .vmx to copy with the disk and ISO to the machine that has VMware.",
        ),
        Field("size_mib", "Disk size (MiB)", "int", opts.size_mib, minimum=36, maximum=65536, step=4),
        Field(
            "jobs",
            "Parallel jobs",
            "int",
            opts.jobs,
            minimum=0,
            maximum=256,
            help="cargo's -j for kernel, workspace and tools; 0 = cargo's default",
        ),
        Field("workspace", "Host workspace", "bool", opts.workspace, help="cargo build --workspace"),
        Field(
            "tools",
            "Host tools (release)",
            "bool",
            opts.tools,
            help="soliton-xtask, soliton-bench and soliton-sim in release mode",
        ),
        Field(
            "errors",
            "Regenerate SolError tables",
            "bool",
            opts.errors,
            help="cargo xtask gen-errors: kernel/abi/src/error_gen.rs from kernel/abi/errors.toml",
        ),
        Field(
            "clean",
            "Clean first",
            "bool",
            opts.clean,
            help="Delete the kernel and images dirs before building (target/ is never touched)",
        ),
        Field(
            "smoke",
            "Boot check",
            "bool",
            opts.smoke,
            help="After the build: boot in QEMU/KVM and verify the boot markers",
        ),
        Field(
            "run",
            "Boot in QEMU after",
            "bool",
            opts.run,
            help="Open an interactive QEMU session (run.py) once the build is done",
        ),
        Field("out_dir", "Images dir", "text", opts.out_dir, placeholder="build/images"),
        Field("kernel_dir", "Kernel dir", "text", opts.kernel_dir, placeholder="build/kernel"),
    ]


def options_from_fields(fields: Sequence[Field], base: BuildOptions) -> BuildOptions:
    values = {f.key: f.value for f in fields}

    def text(key: str, fallback: str) -> str:
        value = str(values.get(key, "")).strip()
        return value or fallback

    profile = str(values["profile"])
    out = replace(
        base,
        profiles=PROFILES if profile == "all" else (profile,),
        release=values["mode"] == "release",
        qemu_exit=bool(values["qemu_exit"]),
        kernel=bool(values["kernel"]),
        images=str(values["images"]),
        size_mib=int(values["size_mib"]),
        jobs=int(values["jobs"]),
        out_dir=text("out_dir", base.out_dir),
        kernel_dir=text("kernel_dir", base.kernel_dir),
        workspace=bool(values["workspace"]),
        tools=bool(values["tools"]),
        errors=bool(values["errors"]),
        clean=bool(values["clean"]),
        smoke=bool(values["smoke"]),
        run=bool(values["run"]),
    )
    # The form does not carry the preset name: once an option differs from what the preset sets, it is custom.
    if base.preset and base.preset != "custom" and apply_preset(base.preset, out) != out:
        out = replace(out, preset="custom")
    return out


def preview(fields: Sequence[Field]) -> str:
    opts = options_from_fields(fields, BuildOptions())
    lines = [summary(opts)]
    for profile in opts.profiles:
        for path in produced(opts, profile):
            lines.append(f"{profile:>8}  {path}")
    return "\n".join(lines[:9]) + ("\n…" if len(lines) > 9 else "")


# ---------- provenance manifest ----------


def _q(value: str) -> str:
    if '"' in value or chr(92) in value:
        raise ValueError(f"cannot write {value!r} into a TOML basic string")
    return f'"{value}"'


def git_state() -> tuple[str, bool]:
    """(short commit, dirty) of this checkout — what a boot image on disk should be able to answer."""

    def git(*args: str) -> str:
        try:
            return subprocess.run(
                ["git", *args], cwd=REPO_ROOT, capture_output=True, text=True, check=False
            ).stdout.strip()
        except OSError:
            return ""

    commit = git("rev-parse", "--short=9", "HEAD")
    return (commit or "unknown"), bool(git("status", "--porcelain"))


def path_bytes(path: Path) -> int:
    if path.is_file():
        return path.stat().st_size
    if path.is_dir():
        return sum(p.stat().st_size for p in path.rglob("*") if p.is_file())
    return 0


def manifest_text(opts: BuildOptions, profile: str, elf: Path, images: Sequence[Path], duration_s: float) -> str:
    commit, dirty = git_state()
    lines = [
        "# Generated by tools/scripts/build.py — the provenance of the kernel ELF next to this file.",
        "[elf]",
        f"name = {_q(elf.name)}",
        f"bytes = {path_bytes(elf)}",
        f"profile = {_q(profile)}",
        f"release = {str(opts.release).lower()}",
        f"qemu_exit = {str(opts.qemu_exit).lower()}",
        "",
        "[source]",
        f"commit = {_q(commit)}",
        f"dirty = {str(dirty).lower()}",
        "",
        "[build]",
        f"finished = {_q(datetime.datetime.now().astimezone().isoformat(timespec='seconds'))}",
        f"duration_s = {duration_s:.2f}",
        # Always an array, so a reader never has to handle a missing key.
        "images = [" + ", ".join(f"{{ path = {_q(rel(path))}, bytes = {path_bytes(path)} }}" for path in images) + "]",
        "",
    ]
    return "\n".join(lines)


def write_manifests(opts: BuildOptions, results: Sequence[StepResult]) -> list[Path]:
    """One `.elf.toml` per profile whose kernel step succeeded (or whose ELF was reused)."""
    written: list[Path] = []
    failed = {r.label for r in results if not r.ok}
    duration_s = sum(r.elapsed_s for r in results if r.ok)
    for profile in opts.profiles:
        if f"Kernel {profile} ({variant(opts)})" in failed:
            continue
        elf = elf_path(opts, profile)
        if not elf.is_file():
            continue
        images = [
            path
            for fmt in FORMAT_STEPS[opts.images]
            if f"{FORMAT_LABEL[fmt]} — {profile}" not in failed
            for path in [artifact(opts, profile, fmt)]
            if path.exists()
        ]
        manifest = elf.with_suffix(".elf.toml")
        manifest.write_text(manifest_text(opts, profile, elf, images, duration_s), encoding="utf-8")
        written.append(manifest)
    return written


# ---------- reports ----------


def _stat(path: Path) -> tuple[int, float] | None:
    """(bytes, mtime) of a file or a directory tree; None when absent."""
    try:
        mtime = path.stat().st_mtime
    except OSError:
        return None
    return path_bytes(path), mtime


def artifact_lines(opts: BuildOptions, *, existing_only: bool, now: float | None = None) -> list[tuple[str, str]]:
    """The build's artifacts with size and age; an image older than its kernel ELF is flagged stale."""
    out: list[tuple[str, str]] = []
    for profile in opts.profiles:
        elf_newer = (_stat(elf_path(opts, profile)) or (0, 0.0))[1]
        for path in produced(opts, profile):
            info = _stat(path)
            if info is None:
                if not existing_only:
                    out.append((f"  {rel(path)}  — not built", A_DIM))
                continue
            size, mtime = info
            stale = path != elf_path(opts, profile) and mtime + 1.0 < elf_newer
            note = "  — older than the kernel ELF: rebuild" if stale else ""
            out.append(
                (
                    f"  {rel(path)}  {format_bytes(size)}  ({format_age(mtime, now=now)}){note}",
                    A_WARN if stale else A_OK,
                )
            )
    return out


def size_lines(results: Sequence[StepResult]) -> list[tuple[str, str]]:
    """xtask's footprint lines (`size … PT_LOAD=…`), passed through from the kernel build output."""
    return [(line.strip(), A_DIM) for r in results for line in r.output.splitlines() if line.startswith("size ")]


# The Limine marker magics (kernel/arch/src/limine.rs). A kernel whose PT_LOAD segments carry a
# stray copy of the end-marker magic boots into "base revision 3 unsupported": the bootloader
# takes the stray for the *first* end marker, finds it ahead of the start marker and leaves the
# protocol unprocessed. Release builds used to dodge this by optimiser luck (383efaa); this
# scan is the tripwire for the whole class, in every build mode.
LIMINE_START = (0xF6B8F4B39DE7D1AE, 0xFAB91A6940FCB9CF, 0x785C6ED015D3E316, 0x181E920A7852B9D9)
LIMINE_END = (0xADC0E0531BB10D03, 0x9572709F31764C62)
LIMINE_TAG = (0xF9562B2D5C95A6C8, 0x6A7B384944536BDC)


def scan_limine_markers(data: bytes) -> dict[str, list[int]]:
    """8-aligned file offsets of each full marker magic inside a PT_LOAD segment; {} when not an ELF64 image."""
    if len(data) < 0x40 or data[:4] != b"\x7fELF" or data[4] != 2 or data[5] != 1:
        return {}
    ph_size, ph_count = struct.unpack_from("<HH", data, 0x36)
    ph_off = struct.unpack_from("<Q", data, 0x20)[0]
    spans = []
    for i in range(ph_count):
        p_type, _flags, p_offset, _vaddr, _paddr, p_filesz, _memsz, _align = struct.unpack_from(
            "<IIQQQQQQ", data, ph_off + i * ph_size
        )
        if p_type == 1:
            spans.append((p_offset, p_offset + p_filesz))
    out: dict[str, list[int]] = {}
    for name, magic in (("start", LIMINE_START), ("end", LIMINE_END), ("tag", LIMINE_TAG)):
        needle = b"".join(struct.pack("<Q", word) for word in magic)
        hits, pos = [], 0
        while True:
            pos = data.find(needle, pos)
            if pos < 0:
                break
            if pos % 8 == 0 and any(begin <= pos and pos + len(needle) <= end for begin, end in spans):
                hits.append(pos)
            pos += 1
        out[name] = hits
    return out


def marker_lines(opts: BuildOptions) -> list[tuple[str, str]]:
    """Post-build tripwire: a kernel whose Limine markers are ambiguous cannot boot."""
    out: list[tuple[str, str]] = []
    for profile in opts.profiles:
        elf = elf_path(opts, profile)
        if not elf.is_file():
            continue
        scan = scan_limine_markers(elf.read_bytes())
        if not scan:
            continue  # not an ELF64 image: nothing to judge here
        starts, ends, tags = scan["start"], scan["end"], scan["tag"]
        if starts and ends and len(tags) == 1 and max(starts) < min(ends):
            continue
        message = (
            f"  ! {rel(elf)}: Limine markers ambiguous ({len(starts)} start / {len(ends)} end / {len(tags)} base-revision tag in PT_LOAD)"
            " — booting will fail with “base revision 3 unsupported”. A stray copy of a marker constant"
            " in .rodata does this; see markers_intact() in kernel/arch/src/limine.rs."
        )
        out.append((message, A_ERR))
    return out


def boot_notes(opts: BuildOptions) -> list[tuple[str, str]]:
    fmt = boot_format(opts)
    if fmt is None:
        return []
    out = [
        (
            f"Boot it:  python3 -I tools/scripts/run.py --profile {opts.profiles[0]} --format {fmt}",
            A_KEY,
        )
    ]
    if opts.images == "vmware":
        names = ", ".join(f"soliton-{opts.profiles[0]}.{ext}" for ext in ("vmdk", "iso", "vmx"))
        out.append(
            (
                (
                    f"VMware:   copy {names} to the machine that has VMware Workstation/Player and open the .vmx; "
                    "the serial log lands in serial.log next to it"
                ),
                A_KEY,
            )
        )
    return out


def _gap_doc(gap: Gap) -> dict[str, str]:
    return {
        "subject": gap.subject,
        "purpose": gap.purpose,
        "affects": gap.affects,
        "install": gap.install,
        "solution": gap.solution,
        "note": gap.note,
        "fallback": gap.fallback,
    }


def json_doc(
    opts: BuildOptions,
    steps: Sequence[Step],
    gaps: Sequence[Gap],
    *,
    problems: Sequence[str] = (),
    results: Sequence[StepResult] | None = None,
) -> dict[str, Any]:
    doc: dict[str, Any] = {
        "tool": "build",
        "preset": opts.preset or None,
        "summary": summary(opts),
        "options": dataclasses.asdict(opts),
        "problems": list(problems),
        "steps": [{"index": i, "label": s.label, "command": s.preview()} for i, s in enumerate(steps, 1)],
        "gaps": [_gap_doc(g) for g in gaps],
        "artifacts": [
            {"path": rel(path), "kind": path.suffix.lstrip(".") or "elf", "exists": path.exists()}
            for profile in opts.profiles
            for path in produced(opts, profile)
        ],
    }
    if results is not None:
        doc["results"] = [
            {
                "index": r.index,
                "label": r.label,
                "ok": r.ok,
                "skipped": r.skipped,
                "cancelled": r.cancelled,
                "returncode": r.returncode,
                "elapsed_s": round(r.elapsed_s, 3),
                "note": r.note,
            }
            for r in results
        ]
        doc["ok"] = all_ok(results)
        doc["marker_warnings"] = [text.strip() for text, _attr in marker_lines(opts)]
    return doc


def scan_artifacts() -> list[dict[str, Any]]:
    """Every kernel ELF and image under build/, newest first."""
    found: list[dict[str, Any]] = []
    kernels = sorted((BUILD_DIR / "kernel").glob("*.elf"))
    images = [p for p in (BUILD_DIR / "images").glob("soliton-*") if p.suffix != ".toml"]
    for path in [*kernels, *images]:
        info = _stat(path)
        if info is None:
            continue
        size, mtime = info
        kind = "vvfat" if path.name.endswith("-vvfat") else path.suffix.lstrip(".") or "dir"
        found.append(
            {
                "path": rel(path),
                "kind": kind,
                "bytes": size,
                "size": format_bytes(size),
                "age": format_age(mtime),
                "mtime": mtime,
            }
        )
    return sorted(found, key=lambda row: -row["mtime"])


def list_output(args: argparse.Namespace) -> int:
    presets = [{"key": p.key, "label": p.label, "detail": p.detail} for p in PRESETS]
    artifacts = scan_artifacts()
    if args.json:
        dump_json({"tool": "build --list", "presets": presets, "artifacts": artifacts})
        return 0
    print("Presets:")
    print("\n".join(render_table(["Preset", "What it builds"], [[p.label, p.detail] for p in PRESETS], indent=2)))
    print()
    print("Artifacts under build/:")
    rows = [[a["path"], a["kind"], a["size"], a["age"]] for a in artifacts] or [["(nothing built yet)", "", "", ""]]
    print("\n".join(render_table(["Artifact", "Kind", "Size", "Age"], rows, aligns="<<>>", indent=2)))
    print()
    print("Boot one:  python3 -I tools/scripts/run.py --profile <minimal|desktop|debug> --format <vvfat|img|iso>")
    return 0


def show_plan(
    out: Callable[[str], None],
    opts: BuildOptions,
    steps: Sequence[Step],
    problems: Sequence[str],
    gaps: Sequence[Gap],
) -> None:
    out(c(A_KEY + "+bold", f"Soliton build — {summary(opts)}"))
    for problem in problems:
        out(c(A_ERR, f"  ✗ {problem}"))
    for text, attr in gaps_lines(gaps):
        out(c(attr, text) if attr != A_NORMAL else text)
    for text, attr in plan_lines(steps):
        out(c(attr, text))


def show_result(
    out: Callable[[str], None],
    opts: BuildOptions,
    results: Sequence[StepResult],
    *,
    problems: Sequence[str] = (),
    gaps: Sequence[Gap] = (),
) -> None:
    out("")
    for text, attr in result_lines(results):
        out(c(attr, text))
    out("")
    for text, _attr in [
        *artifact_lines(opts, existing_only=True),
        *size_lines(results),
        *marker_lines(opts),
        *boot_notes(opts),
    ]:
        out(text)
    for text, attr in gaps_lines(gaps, heading="Skipped for missing prerequisites"):
        out(c(attr, text) if attr != A_NORMAL else text)
    for problem in problems:
        out(c(A_ERR, f"  ✗ {problem}"))


# ---------- running ----------


def boot_interactive(opts: BuildOptions, profile: str) -> int:
    """Hand the terminal to run.py (curses is closed between dialogs, so QEMU gets a clean terminal)."""
    argv = run_argv(opts, profile)
    print(c(A_DIM, f"$ {' '.join(argv)}"), flush=True)
    try:
        return subprocess.run(argv, cwd=REPO_ROOT, check=False).returncode
    except OSError as exc:
        print(c(A_ERR, f"cannot start run.py: {exc}"))
        return 1


def preset_choices(opts: BuildOptions) -> list[Choice]:
    """The presets as menu rows; a preset whose tools are missing says which one."""
    choices: list[Choice] = []
    for preset in PRESETS:
        hint, badge = "", ""
        if preset.key != "custom":
            gaps = prerequisite_gaps(plan_build(apply_preset(preset.key, opts)))
            if gaps:
                hint = f"needs {gaps[0].subject}" + (f" +{len(gaps) - 1}" if len(gaps) > 1 else "")
                badge = "warn"
            else:
                hint, badge = "ready", "ok"
        choices.append(Choice(preset.key, preset.label, hint=hint, badge=badge, detail=preset.detail))
    return choices


def _assess(opts: BuildOptions, plan: PlanFn) -> tuple[list[Step], list[str], list[Gap]]:
    steps = plan(opts)
    return steps, validate(opts), prerequisite_gaps(steps)


def _build_and_result(
    app: Any,
    opts: BuildOptions,
    steps: Sequence[Step],
    *,
    plan: PlanFn,
    handoff: Callable[[BuildOptions, str], int] | None,
    log_dir: Path = BUILD_DIR / "logs",
) -> tuple[str, int]:
    """Run the plan, then loop on the result dialog. Returns ("again" | "menu" | "quit", exit code)."""
    log_path = log_dir / time.strftime("build-%Y%m%d-%H%M%S.log")
    results = list(
        app.run(
            partial(run_steps_live, steps=steps, title=f"Building — {summary(opts)}", cwd=REPO_ROOT, log_path=log_path)
        )
    )
    write_manifests(opts, results)
    fmt = boot_format(opts)
    while True:
        ok = all_ok(results)
        bootable = fmt is not None and any(artifact(opts, profile, fmt).exists() for profile in opts.profiles)
        lines = [
            *result_lines(results),
            ("", A_NORMAL),
            *artifact_lines(opts, existing_only=True),
            *size_lines(results),
            *marker_lines(opts),
            *boot_notes(opts),
            (f"Log: {rel(log_path)}", A_DIM),
        ]
        buttons: list[tuple[str, str]] = []
        if bootable:
            buttons.append(("run", "Boot in QEMU"))
            if not any(r.label.startswith("Boot check —") for r in results):
                buttons.append(("smoke", "Boot check"))
        buttons += [("log", "Log"), ("again", "Again…"), ("quit", "Quit")]
        act = app.run(
            partial(
                confirm,
                title=f"Build result — {'PASS' if ok else 'FAILED'}",
                lines=lines,
                buttons=buttons,
                subtitle=summary(opts),
                danger=not ok,
            )
        )
        if act == "log":
            text = (
                log_path.read_text(encoding="utf-8", errors="replace") if log_path.is_file() else "(no log was written)"
            )
            app.run(partial(viewer, title="Build log", lines=text.splitlines(), colored=True))
        elif act == "smoke":
            smoke_log = log_path.with_name(log_path.name.replace("build-", "smoke-", 1))
            more = app.run(
                partial(run_steps_live, steps=smoke_steps(opts), title="Boot check", cwd=REPO_ROOT, log_path=smoke_log)
            )
            results += list(more)
        elif act == "run":
            code = (handoff or boot_interactive)(opts, opts.profiles[0])
            if code and sys.stdin.isatty():
                print(c(A_WARN, f"run.py exited with {code} — press Enter"), end="", flush=True)
                sys.stdin.readline()
        elif act == "again":
            return "again", 0
        elif act == "quit":
            return "quit", 0 if ok else 1
        else:
            return "menu", 0


def run_tui(
    opts: BuildOptions,
    args: argparse.Namespace,
    *,
    plan: PlanFn = plan_build,
    handoff: Callable[[BuildOptions, str], int] | None = None,
    app: Any = None,
    log_dir: Path = BUILD_DIR / "logs",
) -> int:
    """Presets → options → plan → live progress → result, until the user quits."""
    app = app or App()
    at_menu = not opts.preset
    while True:
        if at_menu:
            key = app.run(
                partial(menu, title="Soliton build", choices=preset_choices(opts), subtitle=SUBTITLE, start=opts.preset)
            )
            if key is None:
                return 0
            opts = apply_preset(key, opts)
        at_menu = True
        fields = make_fields(opts)
        action = app.run(
            partial(form, title="Build options", fields=fields, subtitle=SUBTITLE, primary="Plan", preview=preview)
        )
        if action == "quit":
            return 0
        if action == "back":
            at_menu = True
            continue
        opts = options_from_fields(fields, opts)
        while True:
            steps, problems, gaps = _assess(opts, plan)
            lines = [
                *((f"  ✗ {problem}", A_ERR) for problem in problems),
                *gaps_lines(gaps),
                ("", A_NORMAL),
                *plan_lines(steps),
            ]
            buttons = (("ok", "Build"), ("back", "Options"), ("menu", "Presets"), ("quit", "Quit"))
            choice = app.run(
                partial(
                    confirm,
                    title="Build plan",
                    lines=lines,
                    buttons=buttons,
                    subtitle=summary(opts),
                    danger=bool(problems) or bool(gaps),
                )
            )
            if choice == "quit":
                return 0
            if choice == "menu":
                break
            if choice == "back" or problems:
                at_menu = False
                break
            act, code = _build_and_result(app, opts, steps, plan=plan, handoff=handoff, log_dir=log_dir)
            if act == "quit":
                return code
            at_menu = act == "menu"
            break


def run_plain(
    opts: BuildOptions,
    args: argparse.Namespace,
    *,
    plan: PlanFn = plan_build,
    handoff: Callable[[BuildOptions, str], int] | None = None,
    ui: PlainUI | None = None,
    out: Callable[[str], None] = print,
) -> int:
    """Numbered prompts when somebody can answer, otherwise straight to the plan and the build."""
    ui = ui or (None if unattended(args) else PlainUI())
    steps, problems, gaps = _assess(opts, plan)
    if ui is not None:
        try:
            while True:
                if not opts.preset:
                    key = ui.menu("Soliton build", preset_choices(opts), subtitle=SUBTITLE, default="qemu")
                    if key is None:
                        return 0
                    opts = apply_preset(key, opts)
                fields = make_fields(opts)
                action = ui.form("Build options", fields, subtitle=SUBTITLE, primary="Plan", preview=preview)
                if action == "quit":
                    return 0
                if action == "back":
                    opts.preset = ""
                    continue
                opts = options_from_fields(fields, opts)
                steps, problems, gaps = _assess(opts, plan)
                shown = [
                    entry if isinstance(entry, str) else entry[0]
                    for entry in [
                        *((f"✗ {problem}", A_ERR) for problem in problems),
                        *gaps_lines(gaps),
                        *plan_lines(steps),
                    ]
                ]
                choice = ui.confirm(
                    "Build plan", shown, buttons=(("ok", "Build"), ("back", "Options"), ("quit", "Quit"))
                )
                if choice == "quit":
                    return 0
                if choice == "back":
                    continue
                break
        except PlainCancelled:
            return 0
    show_plan(out, opts, steps, problems, gaps)
    if problems:
        return 2
    results = run_steps_plain(steps, cwd=REPO_ROOT, out=out)
    write_manifests(opts, results)
    show_result(out, opts, results, problems=problems, gaps=gaps)
    if not all_ok(results):
        return 1
    if opts.run:
        return (handoff or boot_interactive)(opts, opts.profiles[0])
    return 0


# ---------- self-test ----------


def run_selftest() -> int:
    import contextlib
    import io
    import os
    import tomllib

    def mini_elf(payload: bytes) -> bytes:
        """A minimal ELF64 with one PT_LOAD covering `payload` at file offset 0x80."""
        ident = b"\x7fELF" + bytes([2, 1, 1, 0]) + b"\0" * 8
        header = struct.pack("<HHIQQQIHHHHHH", 2, 0x3E, 1, 0, 0x40, 0, 0, 64, 56, 1, 0, 0, 0)
        phdr = struct.pack(
            "<IIQQQQQQ", 1, 5, 0x80, 0xFFFFFFFF80000000, 0xFFFFFFFF80000000, len(payload), len(payload), 0x1000
        )
        return ident + header + phdr + b"\0" * 8 + payload  # payload sits at the declared p_offset 0x80

    def words(*values: int) -> bytes:
        return b"".join(struct.pack("<Q", value) for value in values)

    start, end, tag = LIMINE_START, LIMINE_END, LIMINE_TAG
    good = mini_elf(words(*start, *tag, *end) + b"\0" * 8)
    scan = scan_limine_markers(good)
    assert (
        [hex(x) for x in scan["start"]] == ["0x80"]
        and [hex(x) for x in scan["tag"]] == ["0xa0"]
        and [hex(x) for x in scan["end"]] == ["0xb0"]
    ), scan
    # a stray end marker ahead of the start marker: the 383efaa bug, seen from the outside
    broken = mini_elf(words(*end, *start, *tag, *end) + b"\0" * 8)
    scan = scan_limine_markers(broken)
    assert len(scan["end"]) == 2 and scan["end"][0] < scan["start"][0], scan
    assert scan_limine_markers(b"\x7fELFshort") == {} and scan_limine_markers(b"\x7fELF" + b"\3" + b"\0" * 200) == {}

    from tui import (
        KEY_DOWN,
        KEY_ENTER,
        KEY_ESCAPE,
        KEY_RIGHT,
        KEY_TAB,
        MemoryCanvas,
        run_step,
        run_steps,
    )

    assert [p.key for p in PRESETS] == list(PRESET_BY_KEY), "preset keys are unique"
    # A preset sets what it defines and keeps the rest.
    base = BuildOptions()
    ci = apply_preset("ci", base)
    assert ci.preset == "ci" and ci.profiles == PROFILES and ci.release and ci.qemu_exit and ci.images == "vvfat"
    smoke = apply_preset("smoke", dataclasses.replace(ci, clean=True))
    assert smoke.profiles == ("minimal",) and smoke.qemu_exit and smoke.smoke and not smoke.release and smoke.clean, (
        "a preset resets what it defines and keeps the rest"
    )
    assert apply_preset("custom", ci) == dataclasses.replace(ci, preset="custom")
    try:
        apply_preset("nope", base)
        raise AssertionError("unknown preset accepted")
    except SystemExit:
        pass

    # Artifact names: the ELF carries the mode and qemu-exit, so a debug build never overwrites a release one.
    o = dataclasses.replace(base, release=True, qemu_exit=True)
    assert str(elf_path(o, "minimal")) == "build/kernel/soliton-minimal-release-qemu-exit.elf"
    assert str(elf_path(base, "desktop")) == "build/kernel/soliton-desktop.elf"
    vmware = apply_preset("vmware", base)
    assert [str(p) for p in produced(vmware, "minimal")] == [
        "build/kernel/soliton-minimal.elf",
        "build/images/soliton-minimal.vmdk",
        "build/images/soliton-minimal.iso",
        "build/images/soliton-minimal.vmx",
    ]
    assert str(artifact(base, "minimal", "vvfat")) == "build/images/soliton-minimal-vvfat"

    # Plans
    steps = plan_build(ci)
    assert [s.label for s in steps] == [
        "Kernel minimal (release+qemu-exit)",
        "QEMU boot dir — minimal",
        "Kernel desktop (release+qemu-exit)",
        "QEMU boot dir — desktop",
        "Kernel debug (release+qemu-exit)",
        "QEMU boot dir — debug",
    ]
    assert steps[0].command() == [
        "cargo",
        "xtask",
        "build",
        "--profile",
        "minimal",
        "--qemu-exit",
        "--release",
        "--out",
        "build/kernel/soliton-minimal-release-qemu-exit.elf",
    ]
    assert steps[0].tools == ("cargo",) and steps[0].env == {}
    image_cmd = steps[1].command()
    assert image_cmd[:3] == [sys.executable, "-I", "-u"] and image_cmd[3].endswith("tools/scripts/image.py")
    assert image_cmd[4:] == [
        "--format",
        "vvfat",
        "--kernel",
        "build/kernel/soliton-minimal-release-qemu-exit.elf",
        "--profile",
        "minimal",
        "--out-dir",
        "build/images",
        "--size-mib",
        "64",
    ]
    assert steps[1].files == ("limine",) and steps[1].tools == ()

    steps = plan_build(vmware)
    assert [s.label for s in steps] == [
        "Kernel minimal (debug)",
        "VMware disk — minimal",
        "UEFI ISO — minimal",
        "VMware .vmx — minimal",
    ]
    assert steps[1].tools == ("sgdisk", "mformat", "mmd", "mcopy", "qemu-img")
    assert steps[2].files == ("limine", "limine-cd")
    assert steps[3].command()[3].endswith("tools/scripts/vm.py")
    assert steps[3].command()[4:] == [
        "--write-vmx",
        "build/images/soliton-minimal.vmx",
        "--vmdk",
        "build/images/soliton-minimal.vmdk",
        "--iso",
        "build/images/soliton-minimal.iso",
        "--profile-vmx",
        "minimal",
    ]

    everything = dataclasses.replace(
        base, images="all", jobs=8, clean=True, errors=True, workspace=True, tools=True, smoke=True, size_mib=128
    )
    steps = plan_build(everything)
    assert [s.label for s in steps] == [
        "Clean build outputs",
        "Generate SolError tables",
        "Kernel minimal (debug)",
        "QEMU boot dir — minimal",
        "VMware disk — minimal",
        "UEFI ISO — minimal",
        "Host workspace (debug)",
        "Host tools (release)",
        "Boot check — minimal",
    ]
    assert steps[0].command()[:4] == [sys.executable, "-I", "-c", CLEAN_SRC]
    assert steps[0].command()[4:] == ["build/kernel", "build/images"]
    assert steps[2].env == {"CARGO_BUILD_JOBS": "8"} and steps[3].env == {}, "jobs reach cargo, not image.py"
    assert steps[6].command() == ["cargo", "build", "--workspace"]
    assert steps[7].command()[:4] == ["cargo", "build", "--release", "-p"]
    boot = steps[8].command()
    assert boot[3].endswith("tools/scripts/run.py") and boot[4:] == [
        "--smoke",
        "--profile",
        "minimal",
        "--format",
        "vvfat",
    ]
    assert steps[8].tools == ("qemu-system-x86_64",) and steps[8].files == ("ovmf", "limine")
    bundle_boot = [
        s for s in plan_build(dataclasses.replace(everything, images="vmware")) if s.label.startswith("Boot check")
    ]
    assert [s.command()[-2:] for s in bundle_boot] == [["--format", "img"]], "the VMware bundle boots its .img in QEMU"
    reused = plan_build(dataclasses.replace(base, kernel=False, smoke=True))
    assert [s.label for s in reused] == ["QEMU boot dir — minimal", "Boot check — minimal"]
    assert plan_build(dataclasses.replace(base, kernel=False, smoke=False))[-1].label == "QEMU boot dir — minimal", (
        "the plan carries a boot check only when --smoke asks for it"
    )
    # smoke_steps serves the result dialog's Boot check button: it must not depend on opts.smoke
    assert [s.label for s in smoke_steps(dataclasses.replace(base, kernel=False, smoke=False))] == [
        "Boot check — minimal"
    ]
    assert smoke_steps(dataclasses.replace(base, images="none")) == [], "no bootable format, no boot check"
    release_only = plan_build(dataclasses.replace(base, images="none", workspace=True, release=True))
    assert [s.command() for s in release_only] == [
        [
            "cargo",
            "xtask",
            "build",
            "--profile",
            "minimal",
            "--release",
            "--out",
            "build/kernel/soliton-minimal-release.elf",
        ],
        ["cargo", "build", "--workspace", "--release"],
    ]

    # Validation, hand-off and gaps
    assert validate(base) == [] and validate(ci) == []
    assert validate(dataclasses.replace(base, images="none", smoke=True)), "a boot check needs an image"
    assert validate(dataclasses.replace(base, images="none", run=True)), "booting needs an image"
    assert validate(dataclasses.replace(base, images="img", size_mib=8)), "8 MiB cannot hold a GPT + ESP"
    assert validate(dataclasses.replace(base, images="bogus"))
    assert run_argv(base, "minimal")[4:] == ["--profile", "minimal", "--format", "vvfat"]
    assert run_argv(dataclasses.replace(base, images="vmware"), "desktop")[4:] == [
        "--profile",
        "desktop",
        "--format",
        "img",
    ]
    assert run_argv(dataclasses.replace(base, images="none"), "minimal")[4:] == ["--profile", "minimal"]
    ghost_steps = [Step("needs a ghost", ["true"], tools=("soliton-no-such-tool-xyz",)), *plan_build(ci)]
    assert [g.affects for g in prerequisite_gaps(ghost_steps)] == ["needs a ghost"], "gaps name the step"

    # Flags → options, presets → flags
    parse = build_parser().parse_args
    opts = options_from_args(
        parse(["--preset", "ci", "--no-qemu-exit", "-p", "desktop", "--images", "iso", "--smoke", "-t", "workspace"])
    )
    assert (
        opts.profiles == ("desktop",)
        and not opts.qemu_exit
        and opts.release
        and opts.images == "iso"
        and opts.workspace
        and opts.smoke
        and opts.kernel
        and opts.preset == "ci"
    ), opts
    opts = options_from_args(parse(["-t", "all", "--jobs", "4", "--profile", "minimal,debug,all"]))
    assert opts.images == "all" and opts.workspace and opts.tools and opts.errors and opts.jobs == 4
    assert opts.profiles == PROFILES
    opts = options_from_args(parse(["-t", "kernel,tools", "--debug"]))
    assert opts.images == "none" and opts.kernel and opts.tools and not opts.workspace and not opts.release
    assert options_from_args(parse([])) == BuildOptions()
    assert options_from_args(parse(["--preset", "smoke"])) == apply_preset("smoke", BuildOptions())

    # The options form and the options are the same data
    for opts in (base, ci, smoke, vmware, everything, dataclasses.replace(everything, profiles=PROFILES)):
        assert options_from_fields(make_fields(opts), opts) == opts, opts
    fields = make_fields(ci)
    fields[2].value = False
    edited = options_from_fields(fields, ci)
    assert edited.preset == "custom" and not edited.qemu_exit, "an edited preset is no longer that preset"
    text = preview(make_fields(vmware))
    assert text.splitlines()[0] == "minimal · debug · vmware" and "build/images/soliton-minimal.vmx" in text
    assert preview(make_fields(dataclasses.replace(everything, profiles=PROFILES))).endswith("…"), (
        "the preview stays short"
    )

    doc = json_doc(ci, plan_build(ci), [], problems=["x"])
    assert doc["summary"] == "all profiles · release+qemu-exit · vvfat"
    assert doc["options"]["profiles"] == list(PROFILES) or doc["options"]["profiles"] == PROFILES
    assert len(doc["steps"]) == 6 and doc["artifacts"][0]["exists"] in (True, False)

    with tempfile.TemporaryDirectory(prefix="soliton-build-self-") as td:
        root = Path(td)
        # Clean removes the two build dirs it is given and nothing else.
        for name in ("kernel", "images", "keep"):
            (root / name).mkdir()
            (root / name / "f").write_text("x", encoding="utf-8")
        clean = plan_build(
            dataclasses.replace(base, clean=True, kernel_dir=str(root / "kernel"), out_dir=str(root / "images"))
        )[0]
        result = run_step(clean, 0, cwd=root)
        assert (
            result.ok and not (root / "kernel").exists() and not (root / "images").exists() and (root / "keep").is_dir()
        )

        # Manifest: provenance of the ELF, the images it went into, nothing for a failed kernel.
        opts = dataclasses.replace(base, kernel_dir=str(root / "k"), out_dir=str(root / "i"))
        elf = elf_path(opts, "minimal")
        elf.parent.mkdir(parents=True)
        elf.write_bytes(b"\x7fELF" + b"\0" * 123)
        vv = artifact(opts, "minimal", "vvfat")
        vv.mkdir(parents=True)
        (vv / "kernel").write_bytes(b"x" * 10)
        results = [
            StepResult(index=0, label="Kernel minimal (debug)", ok=True, elapsed_s=1.5),
            StepResult(index=1, label="QEMU boot dir — minimal", ok=True, elapsed_s=0.5),
        ]
        written = write_manifests(opts, results)
        assert [w.name for w in written] == ["soliton-minimal.elf.toml"]
        doc = tomllib.loads(written[0].read_text(encoding="utf-8"))
        assert doc["elf"] == {
            "name": "soliton-minimal.elf",
            "bytes": 127,
            "profile": "minimal",
            "release": False,
            "qemu_exit": False,
        }
        assert doc["build"]["images"] == [{"path": str(vv), "bytes": 10}] and doc["build"]["duration_s"] == 2.0
        assert doc["source"]["commit"] == git_state()[0] and doc["source"]["commit"] not in ("", "unknown")
        failed = [StepResult(index=0, label="Kernel minimal (debug)", returncode=101), results[1]]
        assert write_manifests(opts, failed) == [], "a failed kernel leaves no manifest"
        half = [results[0], StepResult(index=1, label="QEMU boot dir — minimal", returncode=1)]
        doc = tomllib.loads(write_manifests(opts, half)[0].read_text(encoding="utf-8"))
        assert doc["build"]["images"] == [], "only images whose step succeeded are recorded"
        try:
            _q('a"b')
            raise AssertionError("_q accepted a quote")
        except ValueError:
            pass
        # The marker tripwire: silent on a good image and on a non-ELF file, an error line on 383efaa-style ambiguity.
        elf.write_bytes(b"\x7fELF" + b"\0" * 123)
        assert marker_lines(opts) == []
        elf.write_bytes(good)
        assert marker_lines(opts) == []
        elf.write_bytes(broken)
        lines = marker_lines(opts)
        assert len(lines) == 1 and lines[0][1] == A_ERR, lines
        assert "Limine markers ambiguous (1 start / 2 end / 1 base-revision tag" in lines[0][0], lines[0][0]
        assert "markers_intact()" in lines[0][0]
        warn = json_doc(opts, [], [], results=[])["marker_warnings"]
        assert warn and "ambiguous" in warn[0]

        # A report line flags an image older than its kernel ELF.
        os.utime(vv, (1_000, 1_000))
        os.utime(elf, (2_000, 2_000))
        stale = [line for line, _attr in artifact_lines(opts, existing_only=True, now=3_000)]
        assert stale[0].endswith("(16 min ago)") and stale[1].endswith("older than the kernel ELF: rebuild"), stale

        # The image steps really run image.py and vm.py: the VMware bundle end to end where the host has the tools.
        bundle = dataclasses.replace(vmware, kernel=False, kernel_dir=str(root / "k"), out_dir=str(root / "i"))
        steps = plan_build(bundle)
        gaps = prerequisite_gaps(steps)
        if gaps:
            print(f"(real image build skipped: {gaps[0].short})")
        else:
            results = run_steps(steps, cwd=REPO_ROOT)
            assert all_ok(results), [(r.label, r.note, r.output[-400:]) for r in results]
            for kind in ("img", "vmdk", "iso", "vmx"):
                assert artifact(bundle, "minimal", kind).is_file(), kind
            vmx = artifact(bundle, "minimal", "vmx").read_text(encoding="utf-8")
            assert 'sata0:0.fileName = "soliton-minimal.vmdk"' in vmx and 'firmware = "efi"' in vmx
            manifests = write_manifests(bundle, results)
            doc = tomllib.loads(manifests[0].read_text(encoding="utf-8"))
            assert [image["path"].rsplit(".", 1)[1] for image in doc["build"]["images"]] == ["vmdk", "iso"]
            note = [line for line, _attr in boot_notes(bundle) if line.startswith("VMware:")]
            assert note and "soliton-minimal.vmdk, soliton-minimal.iso, soliton-minimal.vmx" in note[0]

        # TUI flow on a scripted canvas. Keys stay gated while the live progress runner owns the screen
        # (it reads keys for scroll/cancel); they are released from the result dialog on.
        class _Gated(MemoryCanvas):
            hold = False

            def getch(self) -> int:
                return -1 if self.hold else super().getch()

        class _FakeApp:
            """Runs each dialog on the canvas; the `live_is`-th one is the live runner and gets no keys."""

            def __init__(self, cv: _Gated, live_is: int) -> None:
                self.cv = cv
                self.live_is = live_is
                self.seen = 0

            def run(self, dialog: Callable[[Any], Any]) -> Any:
                self.seen += 1
                self.cv.hold = self.seen == self.live_is
                code = dialog(self.cv)
                self.cv.hold = False
                return code

        def session(
            keys: list[int], opts: BuildOptions, plan: PlanFn, *, live_is: int, boot: Any = None
        ) -> tuple[int, Any]:
            cv = _Gated(120, 34, keys)
            cv.set_timeout(1)
            app = _FakeApp(cv, live_is)
            code = run_tui(opts, args, plan=plan, handoff=boot, app=app, log_dir=root / "logs")
            assert app.seen > live_is, "the scripted flow never got past the live runner"
            return code, cv

        def fake_plan(_opts: BuildOptions) -> list[Step]:
            return [Step("noop", [sys.executable, "-I", "-c", "print('built')"])]

        def failing_plan(_opts: BuildOptions) -> list[Step]:
            return [Step("boom", [sys.executable, "-I", "-c", "raise SystemExit(3)"]), Step("never", ["false"])]

        booted: list[str] = []

        def fake_boot(_opts: BuildOptions, profile: str) -> int:
            booted.append(profile)
            return 0

        args = parse([])
        # preset → options (Tab reaches the buttons) → plan → progress → Boot in QEMU → Log → Again… → Back → quit
        keys = [
            KEY_ENTER,
            KEY_TAB,
            KEY_ENTER,
            KEY_ENTER,
            KEY_ENTER,
            KEY_RIGHT,
            KEY_RIGHT,
            KEY_ENTER,
            KEY_ESCAPE,
            KEY_RIGHT,
            KEY_RIGHT,
            KEY_RIGHT,
            KEY_ENTER,
            KEY_ESCAPE,
            KEY_ESCAPE,
        ]
        code, cv = session(keys, BuildOptions(out_dir=str(root / "i")), fake_plan, live_is=4, boot=fake_boot)
        assert code == 0 and booted == ["minimal"], (code, booted)
        assert cv.contains("QEMU boot dir") and cv.contains("ready"), "Back from the form returns to the presets"
        assert len(list((root / "logs").iterdir())) == 1, "one log per run"

        keys = [KEY_TAB, KEY_ENTER, KEY_ENTER, KEY_ENTER, KEY_ESCAPE, KEY_ESCAPE]
        code, cv = session(keys, apply_preset("kernel", BuildOptions()), fake_plan, live_is=3)
        assert code == 0 and booted == ["minimal"] and cv.contains("Build result — PASS"), code
        assert not cv.contains("Boot in QEMU"), "no image, no boot button"

        code, cv = session(keys, apply_preset("kernel", BuildOptions()), failing_plan, live_is=3)
        assert code == 1 and cv.contains("Build result — FAILED") and cv.contains("[FAIL] boom"), code

        booted.clear()
        code, cv = session([KEY_DOWN, KEY_ENTER, KEY_ESCAPE, KEY_ESCAPE], BuildOptions(), fake_plan, live_is=0)
        assert code == 0 and booted == [], "Esc at the form returns to the presets; Esc there quits"

        with contextlib.redirect_stdout(io.StringIO()):  # the prompts go to the scripted reader's terminal
            # Plain: numbered prompts when somebody can answer, straight to the plan when not.
            def quiet_plan(_opts: BuildOptions) -> list[Step]:
                return [
                    Step("noop", [sys.executable, "-I", "-c", "pass"])
                ]  # echoed children write to the real terminal

            asked: list[str] = []

            def reader(prompt: str) -> str:
                asked.append(prompt)
                return ""

            printed: list[str] = []
            code = run_plain(
                BuildOptions(), args, plan=quiet_plan, handoff=fake_boot, ui=PlainUI(reader), out=printed.append
            )
            text = "\n".join(printed)
            assert code == 0 and asked[0].startswith("Select [1-") and asked[-1].startswith("Build plan"), asked[-1]
            assert len(asked) == 1 + len(make_fields(BuildOptions())) + 2, len(asked)
            assert "Soliton build — minimal · debug · vvfat" in text and "[ OK ] noop" in text, text
            printed = []
            code = run_plain(BuildOptions(), parse(["--yes"]), plan=quiet_plan, handoff=fake_boot, out=printed.append)
            text = "\n".join(printed)
            assert code == 0 and text.count("[ OK ] noop") == 1 and booted == [], (
                "unattended: no prompts, no boot, the plan runs"
            )
            assert "Soliton build — minimal · debug · vvfat" in text and "Select [1-" not in text, text
            printed = []
            code = run_plain(
                BuildOptions(run=True), parse(["--yes"]), plan=quiet_plan, handoff=fake_boot, out=printed.append
            )
            assert code == 0 and booted == ["minimal"], "--run hands over to run.py"
            printed = []
            assert (
                run_plain(
                    dataclasses.replace(base, images="none", smoke=True),
                    parse(["--yes"]),
                    plan=quiet_plan,
                    out=printed.append,
                )
                == 2
            )
            assert "boot check needs a bootable image" in "\n".join(printed)

        # main(): --dry-run, --json and --list need no terminal and build nothing.
        def run_main(*argv: str) -> tuple[int, str]:
            sink = io.StringIO()
            with contextlib.redirect_stdout(sink):
                code = main(list(argv))
            return code, sink.getvalue()

        code, out = run_main("--preset", "vmware", "--dry-run")
        assert code == 0 and out.count("$ ") == 4, out
        assert "--write-vmx build/images/soliton-minimal.vmx" in out and "VMware:   copy" not in out
        code, out = run_main("--profile", "all", "--images", "none", "--smoke", "--dry-run")
        assert code == 2 and "✗ a boot check needs a bootable image" in out, out
        code, out = run_main("--preset", "ci", "--dry-run", "--json")
        doc = json.loads(out)
        assert code == 0 and doc["preset"] == "ci" and len(doc["steps"]) == 6 and doc["gaps"] == [], out
        code, out = run_main("-t", "kernel", "--dry-run")
        assert code == 0 and out.count("$ cargo xtask build") == 1 and "image.py" not in out, out
        code, out = run_main("--list")
        assert code == 0 and "VMware bundle" in out and "Artifacts under build/:" in out, out
        assert "│" in out and "['" not in out and out.count("│") >= 12, (
            "tables are rendered as text, not printed as lists"
        )
        code, out = run_main("--list", "--json")
        listed = json.loads(out)
        assert code == 0 and [p["key"] for p in listed["presets"]] == list(PRESET_BY_KEY)
        assert all(set(row) >= {"path", "kind", "size", "age"} for row in listed["artifacts"])

    print(
        "build selftest: OK (presets → flags → options form, plans, gaps, manifest, Limine marker tripwire, "
        "real image steps, TUI + plain flows, --dry-run/--json/--list)"
    )
    return 0


# ---------- entry point ----------

EPILOG = """targets:  -t kernel,images,workspace,tools,errors,all
images:   --images none|vvfat|img|vmdk|iso|all|vmware   (default vvfat)
after:    --run boots interactively in QEMU, --smoke boot-checks each profile

A missing tool is reported with its install command and the setup.py call that fixes it;
the steps that need it are skipped, the rest still run.
"""


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Build the Soliton kernel, boot images and host tools.",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog=EPILOG,
    )
    parser.add_argument(
        "--preset", choices=list(PRESET_BY_KEY), help="Start from a preset (with --yes: no dialogs at all)."
    )
    parser.add_argument(
        "-p",
        "--profile",
        action="append",
        help="minimal, desktop, debug or all (repeatable or comma-separated; default minimal)",
    )
    parser.add_argument("--mode", choices=["debug", "release"], help="cargo profile of the kernel crates.")
    parser.add_argument("--release", action="store_true", help="Optimised kernel (cargo release).")
    parser.add_argument("--debug", action="store_true", help="Unoptimised kernel (cargo dev).")
    parser.add_argument(
        "--qemu-exit",
        action="store_true",
        default=None,
        help="End the boot through isa-debug-exit (what automated boot checks need).",
    )
    parser.add_argument(
        "--no-qemu-exit",
        dest="qemu_exit",
        action="store_false",
        help="Halt at the end of the boot (interactive sessions).",
    )
    parser.add_argument("--images", choices=IMAGE_CHOICES, help="Images built next to each kernel ELF (default vvfat).")
    parser.add_argument("--no-images", dest="images", action="store_const", const="none", help="Kernel ELF only.")
    parser.add_argument(
        "-t",
        "--target",
        action="append",
        help="kernel, images, workspace, tools, errors or all (repeatable or comma-separated)",
    )
    parser.add_argument("--size-mib", type=int, help="Disk size of .img/.vmdk images (default 64, minimum 36).")
    parser.add_argument("-j", "--jobs", type=int, help="cargo's -j; 0 = cargo's default.")
    parser.add_argument("--out", metavar="DIR", help="Images dir (default build/images).")
    parser.add_argument("--kernel-dir", metavar="DIR", help="Kernel ELFs dir (default build/kernel).")
    parser.add_argument(
        "--clean", action="store_true", default=None, help="Delete the kernel and images dirs before building."
    )
    parser.add_argument(
        "--run", action="store_true", default=None, help="Boot interactively in QEMU (run.py) when the build is done."
    )
    parser.add_argument(
        "--smoke", action="store_true", default=None, help="Boot-check each profile in QEMU/KVM when the build is done."
    )
    parser.add_argument("--list", action="store_true", help="List the presets and the artifacts under build/ and exit.")
    parser.add_argument("--selftest", action="store_true", help="Run the headless self-test.")
    add_common_flags(parser)
    return parser


def options_from_args(args: argparse.Namespace) -> BuildOptions:
    opts = apply_preset(args.preset, BuildOptions()) if args.preset else BuildOptions()
    profiles = list_arg(args.profile, (*PROFILES, "all"), "profile")
    if profiles:
        opts.profiles = PROFILES if "all" in profiles else tuple(p for p in PROFILES if p in profiles)
    if args.mode:
        opts.release = args.mode == "release"
    if args.release:
        opts.release = True
    if args.debug:
        opts.release = False
    if args.qemu_exit is not None:
        opts.qemu_exit = args.qemu_exit
    if args.images is not None:
        opts.images = args.images
    if args.size_mib is not None:
        opts.size_mib = args.size_mib
    if args.jobs is not None:
        opts.jobs = args.jobs
    if args.out is not None:
        opts.out_dir = args.out
    if args.kernel_dir is not None:
        opts.kernel_dir = args.kernel_dir
    # `-t` names the targets to build (so `-t tools` builds only the tools); an explicit `--images`
    # keeps the kernel+images target on, because the user asked for it by name.
    targets = list_arg(args.target, TARGETS, "target")
    if targets:
        keeps_images = args.images is not None or "images" in targets or "all" in targets
        opts.kernel = "kernel" in targets or keeps_images
        if "all" in targets:
            opts.images = "all"
        elif not keeps_images:
            opts.images = "none"
        opts.workspace = "workspace" in targets or "all" in targets
        opts.tools = "tools" in targets or "all" in targets
        opts.errors = "errors" in targets or "all" in targets
    # Tri-state flags: absent keeps what the preset chose, present overrides it.
    for key in ("clean", "run", "smoke"):
        if getattr(args, key) is not None:
            setattr(opts, key, getattr(args, key))
    return opts


def main(argv: Sequence[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.selftest:
        return run_selftest()
    if args.list:
        return list_output(args)
    opts = options_from_args(args)
    steps = plan_build(opts)
    problems = validate(opts)
    gaps = prerequisite_gaps(steps)
    if args.dry_run:
        if args.json:
            dump_json(json_doc(opts, steps, gaps, problems=problems))
            return 0 if not problems else 2
        show_plan(print, opts, steps, problems, gaps)
        return 0 if not problems else 2
    if args.json:
        if problems:
            dump_json(json_doc(opts, steps, gaps, problems=problems))
            return 2
        results = run_steps(steps, cwd=REPO_ROOT)
        manifests = write_manifests(opts, results)
        doc = json_doc(opts, steps, gaps, problems=problems, results=results)
        doc["manifests"] = [rel(path) for path in manifests]
        dump_json(doc)
        return 0 if all_ok(results) else 1
    if wants_tui(args):
        return run_tui(opts, args)
    return run_plain(opts, args)


if __name__ == "__main__":
    raise SystemExit(main())
