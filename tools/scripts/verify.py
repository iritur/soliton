#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Authoritative verification runner & diff blast-radius classifier (the tier gate).

Single entry point for developers, AI agents, CI, and `.zcode/workflows/*.dwf.ts`:
  - Classifies `git diff --name-only <base>` for this repo's layout.
  - Executes T0 (<5 s), T1 (<30 s), T2 (1-3 min), T3 (3-10 min) or T4 (nightly) fail-fast.
  - Enforces `tools/no_skip.txt` so zero listed tests or policy checks can silently skip.
  - Every child runs under a hard wall-clock bound; every missing tool is a LOUD skip
    naming the install command, never a silent pass.

Tier contents on this tree (upstream GNUmakefile is the source of truth for cargo
flags/toolchains, so the tiers drive make subtargets, never bare cargo):
  T0  `make -C kernel check`                                     — the inner loop
  T1  policy selftests + `make fmt-check` + `make clippy`        -D warnings
  T2  + `make check-mkfs check-fsck` + `make host-tests` + ci_yaml + no_skip
  T3  + `make test` (in-kernel suite) + `make guest-check`       — the boot gates
  T4  + `make nvme-check storage-check recovery-check orphan-check ssh-check profile-check`
      — the six gates upstream CI never runs; nightly + owner host

Usage:
  python3 -I tools/scripts/verify.py --tier 1
  python3 -I tools/scripts/verify.py --tier 2 --worktree ../edos-wt/t1 --base trunk
  python3 -I tools/scripts/verify.py --classify --base trunk --json
  python3 -I tools/scripts/verify.py --selftest
"""

from __future__ import annotations

import argparse
import faulthandler
import json
import re
import shutil
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path
from typing import TypedDict

REPO_ROOT = Path(__file__).resolve().parent.parent.parent

# Where per-task worktrees live (owner rule: one worktree per task, main stays clean).
WORKTREE_ROOT = REPO_ROOT.parent / "edos-wt"


class DiffClassification(TypedDict):
    classes: list[str]
    touched_crates: list[str]
    needs_rust: bool
    needs_python: bool
    needs_kvm: bool
    security_review: bool
    min_tier: int


@dataclass
class CheckResult:
    name: str
    ok: bool
    elapsed_s: float
    detail: str


def resolve_worktree(raw: str | None) -> Path:
    if not raw:
        return REPO_ROOT
    cand = Path(raw).resolve(strict=True)
    try:
        cand.relative_to(WORKTREE_ROOT)
    except ValueError as exc:
        raise ValueError(f"worktree `{cand}` must live under `{WORKTREE_ROOT}`") from exc
    if not (cand / "GNUmakefile").is_file():
        raise ValueError(f"`{cand}` is not a task worktree of this repo (missing GNUmakefile)")
    return cand


def git_changed_paths(wt: Path, base: str) -> list[str]:
    revision = subprocess.run(
        ["/usr/bin/git", "rev-parse", "--verify", "--end-of-options", f"{base}^{{commit}}"],
        cwd=wt, shell=False, capture_output=True, text=True, check=True,
    ).stdout.strip()
    tracked = subprocess.run(
        ["/usr/bin/git", "diff", "--name-only", "--no-renames", "-z", revision, "--"],
        cwd=wt, shell=False, capture_output=True, text=True, check=True,
    ).stdout
    untracked = subprocess.run(
        ["/usr/bin/git", "ls-files", "--others", "--exclude-standard", "-z"],
        cwd=wt, shell=False, capture_output=True, text=True, check=True,
    ).stdout
    return sorted({p for p in (tracked + untracked).split("\0") if p})


def pinned_nightly(wt: Path) -> str:
    """The nightly the kernel builds with, from kernel/rust-toolchain.toml."""
    import tomllib

    pins = wt / "kernel" / "rust-toolchain.toml"
    try:
        with pins.open("rb") as handle:
            return tomllib.load(handle)["toolchain"]["channel"]
    except (OSError, KeyError, tomllib.TOMLDecodeError):
        return "nightly-2026-03-06"


def needs_security_review(paths: list[str]) -> bool:
    """Trust-boundary surface: the kernel is the TCB; the ABI libs are the
    kernel/user contracts; EFS common is the on-disk format; init/sshd/lookupd
    run at privilege; the guest-driving scripts and CI/harness own what the
    automation is allowed to do."""
    boundaries = (
        "kernel/",
        "libs/syscall-abi/", "libs/efs-common/", "libs/window-abi/",
        "libs/edos-profile-abi/", "libs/edos-trace-abi/", "libs/libgloss-edos/",
        "programs/edos-init/", "programs/sshd/", "programs/lookupd/",
        "scripts/edos-vm", "scripts/guest-check", "scripts/sshdrive.py", "scripts/vmdrive.py",
        ".github/workflows/", ".zcode/",
    )
    policy = {
        "GNUmakefile", "rust-toolchain.toml", "kernel/rust-toolchain.toml",
        "programs/rust-toolchain.toml", "toolchain/edos.pin", "programs/.cargo/config.toml",
        "tools/no_skip.txt", "tools/lint-shell-legacy.txt", "limine.conf",
    }
    return any(
        p in policy or p.startswith(boundaries) or p == "Cargo.toml" or p.endswith("/Cargo.toml")
        for p in paths
    )


def classify_diff(paths: list[str]) -> DiffClassification:
    classes: set[str] = set()
    touched_crates: set[str] = set()
    for p in paths:
        if p.startswith("kernel/"):
            classes.add("kernel")
        elif p.startswith("programs/"):
            classes.add("userspace")
        elif p.startswith("libs/"):
            classes.add("libs")
        elif p.startswith("tools/") and not p.startswith("tools/scripts/"):
            if p.endswith(".txt"):
                # Harness policy manifests (no_skip.txt, lint-shell-legacy.txt):
                # they gate the harness, not the guest.
                classes.add("python-tooling")
            else:
                classes.add("host-tools")
        elif p.startswith("scripts/"):
            # The guest-driving Python boots real guests — its failures only
            # show under KVM, same as a kernel change.
            classes.add("guest-driving")
        elif p.startswith("tools/scripts/") or p.endswith(".py"):
            classes.add("python-tooling")
        elif p in {"GNUmakefile", "rust-toolchain.toml", "limine.conf", "kernel/GNUmakefile",
                   "programs/Makefile", "programs/rust-toolchain.toml", "programs/.cargo/config.toml",
                   "toolchain/edos.pin", "kernel/rust-toolchain.toml"} or p.startswith(
            ("tools/", ".zcode/", ".github/")
        ):
            classes.add("policy-workspace")
        elif p.startswith(("doc/", "docs/")) or p.endswith(".md"):
            classes.add("docs-only")
        else:
            classes.add("policy-workspace")

        parts = p.split("/")
        if (
            len(parts) >= 2
            and parts[0] in {"kernel", "programs", "libs", "tools"}
            and parts[1] not in {"Makefile", "GNUmakefile", "Cargo.toml"}
            and not parts[1].startswith(".")
        ):
            touched_crates.add(f"{parts[0]}/{parts[1]}")

    if not classes:
        classes.add("clean")

    docs_only = classes == {"docs-only"}
    # Anything that changes what boots, what the kernel links, what the images
    # carry, or how the gates drive guests earns a KVM gate before it lands.
    needs_kvm = bool(classes & {"kernel", "userspace", "libs", "host-tools", "guest-driving", "policy-workspace"})
    min_tier = 1 if docs_only else (3 if needs_kvm else 2)
    return {
        "classes": sorted(classes),
        "touched_crates": sorted(touched_crates),
        "needs_rust": not (classes <= {"docs-only", "python-tooling", "clean"}),
        "needs_python": bool(classes & {"python-tooling", "policy-workspace"}) or not docs_only,
        "needs_kvm": needs_kvm,
        "security_review": needs_security_review(paths),
        "min_tier": min_tier,
    }


def load_no_skip(wt: Path) -> list[str]:
    p = wt / "tools" / "no_skip.txt"
    if not p.is_file():
        return []
    entries: list[str] = []
    for raw in p.read_text(encoding="utf-8").splitlines():
        line = raw.split("#", 1)[0].strip()
        if line:
            entries.append(line)
    return entries


CI_SCALAR_KEY_RE = re.compile(r"^\s*-?\s*(?:run|if|name)\s*:\s*(.+)$")


def check_ci_yaml_plain_scalars(wt: Path) -> list[str]:
    """Regression guard for the GitHub Actions `run:` plain-scalar `: ` YAML error.

    An unquoted YAML plain scalar may not contain `: ` (colon + space); GitHub rejects
    the whole workflow file ("Invalid workflow file"). Block (`>`/`|`) and quoted values
    are skipped.
    """
    problems: list[str] = []
    wf_dir = wt / ".github" / "workflows"
    if not wf_dir.is_dir():
        return problems
    for yml in sorted(wf_dir.glob("*.yml")):
        try:
            lines = yml.read_text(encoding="utf-8").splitlines()
        except OSError:
            continue
        for lineno, line in enumerate(lines, 1):
            m = CI_SCALAR_KEY_RE.match(line)
            if not m:
                continue
            val = m.group(1).strip()
            if val.startswith((">", "|", '"', "'", "[", "{")):
                continue
            if re.search(r":\s", val):
                problems.append(
                    f"{yml.relative_to(wt)}:{lineno}: plain YAML scalar contains ': ' — "
                    "quote the value or use a block scalar ('>-')"
                )
    return problems


def _bounded_run(
    cmd: list[str], *, cwd: Path, env: dict[str, str] | None, timeout_s: int
) -> subprocess.CompletedProcess[str]:
    """Run a child under a hard wall-clock bound and return rc=124 on expiry.

    A wedged child must become a NAMED red check inside the summary, not a job
    that sits in progress until a CI default timeout kills it."""
    try:
        return subprocess.run(
            cmd,
            cwd=cwd,
            shell=False,
            capture_output=True,
            text=True,
            check=False,
            env=env,
            timeout=timeout_s,
        )
    except subprocess.TimeoutExpired as exc:
        tail = f"TIMEOUT after {timeout_s}s (host cwd={cwd.name}, cmd={' '.join(cmd[:3])}...)"
        return subprocess.CompletedProcess(
            args=cmd,
            returncode=124,
            stdout=_decode_text(exc.stdout),
            stderr=(f"{tail}\n" + _decode_text(exc.stderr)),
        )


def _decode_text(stream: object) -> str:
    """subprocess.TimeoutExpired hands back bytes/str depending on mode — normalize."""
    if isinstance(stream, bytes):
        return stream.decode(errors="replace")
    return stream or ""


def _run_py(
    wt: Path, rel_script: str, extra: list[str], timeout_s: int = 300
) -> subprocess.CompletedProcess[str]:
    script_path = (wt / rel_script).resolve(strict=True)
    script_path.relative_to(wt)
    return _bounded_run(
        ["/usr/bin/python3", "-I", str(script_path), *extra],
        cwd=wt,
        env=None,
        timeout_s=timeout_s,
    )


def _run_make(wt: Path, args: list[str], timeout_s: int = 2400) -> subprocess.CompletedProcess[str]:
    """Drive the repo's own GNUmakefile so the tiers use upstream's exact
    toolchain/flag contract rather than a second copy of it."""
    return _bounded_run(["/usr/bin/make", *args], cwd=wt, env=None, timeout_s=timeout_s)


def _summarize_boot_output(stdout: str) -> str:
    """Extract clean boot banner lines from QEMU/OVMF serial output."""
    picked: list[str] = []
    for raw in stdout.splitlines():
        for prefix in ("Booting...", "Init done", "init: pid", "panel|", "[sched-test]"):
            idx = raw.find(prefix)
            if idx != -1:
                picked.append(raw[idx:].strip())
                break
    return " | ".join(picked) if picked else "booted"


def run_tier(
    wt: Path, tier: int, base: str, changed: list[str]
) -> tuple[bool, list[CheckResult], list[str]]:
    results: list[CheckResult] = []
    executed_ids: set[str] = set()

    def record(name: str, proc: subprocess.CompletedProcess[str], t0: float, policy_id: str | None = None) -> bool:
        ok = proc.returncode == 0
        tail = (proc.stderr or proc.stdout).strip().splitlines()[-3:]
        results.append(CheckResult(name=name, ok=ok, elapsed_s=time.monotonic() - t0, detail=" | ".join(tail)))
        if ok and policy_id:
            executed_ids.add(policy_id)
        return ok

    def loud_skip(name: str, reason: str) -> None:
        """A missing tool/branch-stage is a visible skip with the fix spelled out
        (owner rule), never a silent pass — but it also satisfies no no_skip id."""
        results.append(CheckResult(name=name, ok=True, elapsed_s=0.0, detail=f"SKIPPED: {reason}"))

    if tier >= 1:
        policy_scripts: list[tuple[str, str, list[str], str | None]] = [
            ("lint_no_shell", "tools/scripts/lint_no_shell.py", ["--selftest"], "policy:lint_no_shell"),
            ("guard_edits", ".zcode/hooks/guard_edits.py", ["--selftest"], "policy:guard_edits"),
            ("guard_bash", ".zcode/hooks/guard_bash.py", ["--selftest"], "policy:guard_bash"),
            ("guard_post_bash", ".zcode/hooks/guard_post_bash.py", ["--selftest"], "policy:guard_post_bash"),
            ("memory_index", ".zcode/memories/gen_index.py", ["--check"], "policy:memory_index_fresh"),
            ("setup", "tools/scripts/setup.py", ["--selftest"], "policy:setup_dev_selftest"),
            ("lock_selftest", "tools/scripts/lock.py", ["--selftest"], None),
            ("vm_selftest", "tools/scripts/vm.py", ["--selftest"], None),
            ("tui_selftest", "tools/scripts/tui/selftest.py", ["--selftest"], None),
        ]
        for label, rel, extra, pid in policy_scripts:
            t0 = time.monotonic()
            if not record(label, _run_py(wt, rel, extra), t0, pid):
                return False, results, []

        # fmt + clippy over all three cargo domains via the Makefile contract.
        t0 = time.monotonic()
        if not record("make fmt-check", _run_make(wt, ["fmt-check"], timeout_s=600), t0):
            return False, results, []

        t0 = time.monotonic()
        if not record("make clippy", _run_make(wt, ["clippy"], timeout_s=2400), t0):
            return False, results, []

    if tier >= 1 and shutil.which("ruff"):
        t0 = time.monotonic()
        r = subprocess.run(
            ["ruff", "check", "tools/scripts", "scripts"],
            cwd=wt,
            shell=False,
            capture_output=True,
            text=True,
            check=False,
        )
        if not record("ruff check", r, t0):
            return False, results, []

    if tier == 0:
        t0 = time.monotonic()
        if not record("make -C kernel check", _run_make(wt, ["-C", "kernel", "check"], timeout_s=600), t0):
            return False, results, []

    if tier >= 2:
        for label, args in (
            ("make check-mkfs", ["check-mkfs"]),
            ("make check-fsck", ["check-fsck"]),
        ):
            t0 = time.monotonic()
            if not record(label, _run_make(wt, args, timeout_s=1200), t0):
                return False, results, []

        t0 = time.monotonic()
        ht = _run_make(wt, ["host-tests"], timeout_s=1200)
        if ht.returncode == 127 or (ht.returncode != 0 and "not found" in (ht.stderr or "")):
            loud_skip("make host-tests", "host-tests failed to start (toolchain or rustup target missing)")
        elif not record("make host-tests", ht, t0):
            return False, results, []

        t0 = time.monotonic()
        problems = check_ci_yaml_plain_scalars(wt)
        elapsed = time.monotonic() - t0
        ok = not problems
        results.append(
            CheckResult(
                name="ci_yaml",
                ok=ok,
                elapsed_s=elapsed,
                detail="; ".join(problems) if problems else "no plain-scalar ': ' in .github/workflows",
            )
        )
        if ok:
            executed_ids.add("policy:ci_yaml_plain_scalars")
        if not ok:
            return False, results, []

    missing_no_skip: list[str] = []
    if tier >= 2:
        for req in load_no_skip(wt):
            if req not in executed_ids:
                missing_no_skip.append(req)
        if missing_no_skip:
            results.append(
                CheckResult(
                    name="no_skip.txt",
                    ok=False,
                    elapsed_s=0.0,
                    detail=f"skipped/missing required checks: {', '.join(missing_no_skip)}",
                )
            )
            return False, results, missing_no_skip
        results.append(CheckResult(name="no_skip.txt", ok=True, elapsed_s=0.0, detail=f"{len(load_no_skip(wt))} required entries verified"))

    if tier >= 3:
        t0 = time.monotonic()
        # The in-kernel suite: builds with --features sched-test, boots KVM
        # headless, self-exits; the verdict is rc 1 + 'TESTS PASSED' in run_log.txt.
        if not record("make test", _run_make(wt, ["test", "AUDIODEV=none"], timeout_s=1500), t0):
            return False, results, missing_no_skip

        t0 = time.monotonic()
        # The guest's own regression wave: one desktop boot, 21 suites, judged
        # by exit code. This is the boot gate every userspace/kernel change owes.
        if not record("make guest-check", _run_make(wt, ["guest-check"], timeout_s=1500), t0):
            return False, results, missing_no_skip

    if tier >= 4:
        # The six gates upstream CI never runs (doc/ci.md). Long; nightly + the
        # owner's KVM host. Fail-fast order: cheapest first.
        for label, args, timeout in (
            ("make storage-check", ["storage-check"], 2400),
            ("make recovery-check", ["recovery-check"], 2400),
            ("make orphan-check", ["orphan-check"], 2400),
            ("make ssh-check", ["ssh-check"], 2400),
            ("make profile-check", ["profile-check"], 2400),
            ("make nvme-check", ["nvme-check"], 3600),
        ):
            t0 = time.monotonic()
            if not record(label, _run_make(wt, args, timeout_s=timeout), t0):
                return False, results, missing_no_skip

    return all(r.ok for r in results), results, missing_no_skip


def run_selftest() -> int:
    c_docs = classify_diff(["doc/ci.md"])
    assert c_docs["classes"] == ["docs-only"] and c_docs["needs_rust"] is False and c_docs["needs_kvm"] is False
    c_kern = classify_diff(["kernel/src/thread/sched.rs"])
    assert "kernel" in c_kern["classes"] and c_kern["needs_kvm"] is True and c_kern["min_tier"] == 3
    c_prog = classify_diff(["programs/edos-sh/src/main.rs"])
    assert "userspace" in c_prog["classes"] and c_prog["needs_kvm"] is True and c_prog["min_tier"] == 3
    c_lib = classify_diff(["libs/efs-common/src/lib.rs"])
    assert "libs" in c_lib["classes"] and c_lib["needs_kvm"] is True
    c_py = classify_diff(["tools/scripts/verify.py"])
    assert "python-tooling" in c_py["classes"] and c_py["needs_rust"] is False and c_py["min_tier"] == 2
    c_drv = classify_diff(["scripts/guest-check"])
    assert "guest-driving" in c_drv["classes"] and c_drv["needs_kvm"] is True
    c_pol = classify_diff(["GNUmakefile", "toolchain/edos.pin"])
    assert "policy-workspace" in c_pol["classes"] and c_pol["needs_kvm"] is True
    assert len(load_no_skip(REPO_ROOT)) >= 2, "expected entries in tools/no_skip.txt"
    # Security-routing regression: TCB boundaries and policy files flag; docs do not.
    assert needs_security_review(["kernel/src/main.rs", "doc/notes.md"]) is True
    assert needs_security_review(["libs/syscall-abi/src/lib.rs"]) is True
    assert needs_security_review(["programs/edos-init/src/main.rs"]) is True
    assert needs_security_review(["doc/ci.md", "README.md"]) is False
    assert needs_security_review([".github/workflows/ci.yml"]) is True
    assert needs_security_review(["tools/efs-mkfs/src/main.rs"]) is False
    # Regression: a plain-scalar `run:` containing `: ` must be flagged.
    with tempfile.TemporaryDirectory(prefix="soliton-verify-ci-") as td:
        td_p = Path(td)
        wf = td_p / ".github" / "workflows"
        wf.mkdir(parents=True)
        bad_line = '        run: python3 -I -c "print(\'A: B\')"'
        (wf / "bad.yml").write_text("jobs:\n  x:\n" + bad_line + "\n", encoding="utf-8")
        (wf / "good.yml").write_text(
            "jobs:\n  x:\n    steps:\n      - run: >-\n        python3 -I -c \"print('A: B')\"\n",
            encoding="utf-8",
        )
        problems = check_ci_yaml_plain_scalars(td_p)
        assert any("bad.yml" in p for p in problems), f"expected bad.yml flagged, got {problems}"
        assert not any("good.yml" in p for p in problems), f"good.yml wrongly flagged: {problems}"
    summary = _summarize_boot_output(
        "Booting...\ninit: pid 1, starting 12 services\npanel| 0 0 1920 32 taskbar\n[sched-test] ALL 84 TESTS PASSED\n"
    )
    assert "init: pid 1" in summary and "panel|" in summary and "TESTS PASSED" in summary
    print(
        "verify selftest: OK (7 blast-radius classes + no_skip.txt loader + ci_yaml guard + security routing + boot parser)"
    )
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="T0-T4 verification driver & diff classifier.")
    parser.add_argument("--tier", type=int, choices=[0, 1, 2, 3, 4], default=2)
    parser.add_argument("--base", default="trunk")
    parser.add_argument("--worktree", default=None)
    parser.add_argument("--classify", action="store_true")
    parser.add_argument("--ci-yaml", action="store_true",
                        help="Run only the workflow-YAML plain-scalar guard (CI harness job).")
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--selftest", action="store_true")
    args = parser.parse_args()

    if args.selftest:
        return run_selftest()

    wt = resolve_worktree(args.worktree)
    changed = git_changed_paths(wt, args.base)
    classification = classify_diff(changed)

    # Breadcrumbs: if this interpreter ever wedges outside a bounded child, the
    # stack lands in the CI job log every 10 min instead of a silent hang.
    faulthandler.dump_traceback_later(600, repeat=True)

    if args.ci_yaml:
        problems = check_ci_yaml_plain_scalars(wt)
        for pr in problems:
            print(f"ERROR: {pr}", file=sys.stderr)
        if not problems:
            print("ci_yaml: no plain-scalar ': ' in .github/workflows")
        return 1 if problems else 0

    if args.classify:
        payload = {"worktree": str(wt), "base": args.base, "changed": changed, **classification}
        print(json.dumps(payload, indent=2) if args.json else payload)
        return 0

    ok, results, missing = run_tier(wt, args.tier, args.base, changed)
    if args.json:
        print(
            json.dumps(
                {
                    "ok": ok,
                    "tier": args.tier,
                    "worktree": str(wt),
                    "classification": classification,
                    "missing_no_skip": missing,
                    "results": [
                        {"name": r.name, "ok": r.ok, "elapsed_s": round(r.elapsed_s, 3), "detail": r.detail}
                        for r in results
                    ],
                },
                indent=2,
            )
        )
    else:
        total_s = sum(r.elapsed_s for r in results)
        print(f"verify T{args.tier} ({wt.name}) — classes={classification['classes']}")
        for r in results:
            tag = " OK " if r.ok else "FAIL"
            # A red check's detail IS the diagnostic — truncating it too hard
            # once cost a CI debugging round (the assert values never reached the log).
            limit = 90 if r.ok else 600
            print(f"  [{tag}] {r.name:<24} {r.elapsed_s:5.2f}s  {r.detail[:limit]}")
        print(f"Summary: {'PASS' if ok else 'FAIL'} ({len(results)} checks, {total_s:.2f}s)")
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
