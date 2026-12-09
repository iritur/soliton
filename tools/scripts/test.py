#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Developer front-end: blast radius -> the make suites a change touches.

The old soliton tree drove cargo-nextest per crate; this tree's tests are the
GNUmakefile gates, so this port is deliberately thinner: classify the diff
(via verify.py's classifier), select the suites whose trigger classes
intersect it, run them fail-fast under hard timeouts, print a table.

Usage:
  python3 -I tools/scripts/test.py                 # T2-equivalent for the diff
  python3 -I tools/scripts/test.py --tier 3        # include the boot gates
  python3 -I tools/scripts/test.py --all           # everything through T3
  python3 -I tools/scripts/test.py --list          # what would run, no runs
  python3 -I tools/scripts/test.py --base trunk --worktree ../edos-wt/t1
  python3 -I tools/scripts/test.py --selftest
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

REPO_ROOT = Path(__file__).resolve().parent.parent.parent


@dataclass(frozen=True)
class Suite:
    name: str
    cmd: tuple[str, ...]
    triggers: frozenset[str]
    tier: int
    timeout_s: int
    why: str


# Selection truth table. `triggers` names the classify classes that pull a
# suite in; "any" pulls it in whenever anything changed. The boot gates (T3)
# are the expensive half: they run only when asked, or when the diff can
# change what boots.
SUITES: tuple[Suite, ...] = (
    Suite(
        "policy-selftests",
        ("/usr/bin/python3", "-I", "tools/scripts/lint_no_shell.py", "--selftest"),
        frozenset({"any"}),
        1,
        120,
        "the zero-shell policy must hold on every change",
    ),
    Suite(
        "kernel-check",
        ("/usr/bin/make", "-C", "kernel", "check"),
        frozenset({"kernel"}),
        0,
        600,
        "kernel sources type-check",
    ),
    Suite(
        "fmt-check",
        ("/usr/bin/make", "fmt-check"),
        frozenset({"kernel", "userspace", "libs", "host-tools"}),
        1,
        600,
        "rust formatting across the three domains",
    ),
    Suite(
        "clippy",
        ("/usr/bin/make", "clippy"),
        frozenset({"kernel", "userspace", "libs", "host-tools"}),
        1,
        2400,
        "warnings denied in both trees",
    ),
    Suite(
        "mkfs-tests",
        ("/usr/bin/make", "check-mkfs"),
        frozenset({"host-tools", "libs"}),
        2,
        1200,
        "efs-mkfs unit tests (image producer)",
    ),
    Suite(
        "fsck-tests",
        ("/usr/bin/make", "check-fsck"),
        frozenset({"host-tools", "libs"}),
        2,
        1200,
        "efs-fsck unit tests (image verifier)",
    ),
    Suite(
        "host-tests",
        ("/usr/bin/make", "host-tests"),
        frozenset({"userspace", "libs"}),
        2,
        1200,
        "host-decidable userspace unit tests",
    ),
    Suite(
        "kernel-suite",
        ("/usr/bin/make", "test", "AUDIODEV=none"),
        frozenset({"kernel", "libs", "host-tools", "policy-workspace"}),
        3,
        1500,
        "in-kernel scheduler suite, KVM headless",
    ),
    Suite(
        "guest-wave",
        ("/usr/bin/make", "guest-check"),
        frozenset({"kernel", "userspace", "libs", "host-tools", "policy-workspace", "guest-driving"}),
        3,
        1500,
        "one desktop boot, 21 guest suites by exit code",
    ),
)


def select_suites(classes: set[str], max_tier: int, only: str | None) -> list[Suite]:
    """The suites a diff owes, in fail-fast order (cheap first, boots last)."""
    picked: list[Suite] = []
    for s in SUITES:
        if s.tier > max_tier:
            continue
        if only and s.name != only:
            continue
        hit = "any" in s.triggers or bool(s.triggers & classes)
        if hit:
            picked.append(s)
    return sorted(picked, key=lambda s: (s.tier, s.name))


def classify(wt: Path, base: str) -> tuple[set[str], dict[str, object]]:
    res = subprocess.run(
        [
            "/usr/bin/python3", "-I",
            str(REPO_ROOT / "tools" / "scripts" / "verify.py"),
            "--classify", "--base", base, "--json",
        ],
        cwd=wt, shell=False, capture_output=True, text=True, check=False,
    )
    if res.returncode != 0:
        raise SystemExit(f"classify failed ({res.returncode}): {(res.stderr or res.stdout).strip()[:400]}")
    payload = json.loads(res.stdout)
    return set(payload["classes"]), payload


def run_suite(wt: Path, s: Suite) -> tuple[bool, float, str]:
    t0 = time.monotonic()
    try:
        proc = subprocess.run(
            list(s.cmd), cwd=wt, shell=False, capture_output=True, text=True,
            timeout=s.timeout_s, check=False,
        )
    except subprocess.TimeoutExpired as exc:
        tail = (exc.stdout or b"").decode(errors="replace").splitlines()[-5:] if isinstance(exc.stdout, bytes) else str(exc.stdout).splitlines()[-5:]
        return False, time.monotonic() - t0, f"TIMEOUT after {s.timeout_s}s | {' / '.join(tail[-2:])}"
    ok = proc.returncode == 0
    tail = (proc.stderr or proc.stdout).strip().splitlines()[-3:]
    return ok, time.monotonic() - t0, " | ".join(tail)


def run_selftest() -> int:
    docs = select_suites({"docs-only"}, 3, None)
    assert docs == [s for s in docs if "any" in s.triggers], "docs-only only pulls the always-on policy suite"
    names = {s.name for s in docs}
    assert "policy-selftests" in names and "kernel-suite" not in names and "guest-wave" not in names

    kern = select_suites({"kernel"}, 3, None)
    knames = {s.name for s in kern}
    assert {"kernel-check", "fmt-check", "clippy", "kernel-suite", "guest-wave", "policy-selftests"} <= knames
    assert "mkfs-tests" not in knames and "host-tests" not in knames

    usr = select_suites({"userspace"}, 2, None)
    unames = {s.name for s in usr}
    assert {"fmt-check", "clippy", "host-tests", "policy-selftests"} <= unames, unames
    assert "kernel-suite" not in unames and "kernel-check" not in unames, "userspace alone owes no in-kernel suite below T3"
    assert "guest-wave" not in unames, "the boot wave is T3; a tier-2 cap must not pull it"

    tools = select_suites({"host-tools"}, 2, None)
    tnames = {s.name for s in tools}
    assert {"mkfs-tests", "fsck-tests"} <= tnames and "host-tests" not in tnames

    assert select_suites({"userspace"}, 3, "guest-wave") == [
        s for s in SUITES if s.name == "guest-wave"
    ], "--only selects exactly one suite"
    assert select_suites({"kernel"}, 1, None) == [
        s for s in select_suites({"kernel"}, 3, None) if s.tier <= 1
    ], "tier caps the selection"
    print("test selftest: OK (selection truth table across 5 class sets, tier cap, --only)")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Blast-radius test front-end (make suites).")
    parser.add_argument("--base", default="trunk")
    parser.add_argument("--worktree", default=None)
    parser.add_argument("--tier", type=int, choices=[0, 1, 2, 3], default=None,
                        help="Force a tier cap instead of the diff's minimum tier.")
    parser.add_argument("--all", action="store_true", help="Everything through T3.")
    parser.add_argument("--only", help="Run exactly one suite by name.")
    parser.add_argument("--list", action="store_true", help="Print the selection and exit.")
    parser.add_argument("--selftest", action="store_true")
    args = parser.parse_args()

    if args.selftest:
        return run_selftest()

    wt = Path(args.worktree).resolve(strict=True) if args.worktree else REPO_ROOT
    classes, payload = classify(wt, args.base)
    max_tier = 3 if args.all else (args.tier if args.tier is not None else int(payload["min_tier"]))
    suites = select_suites(classes, max_tier, args.only)

    print(f"test ({wt.name}) — classes={sorted(classes)}, cap=T{max_tier}")
    if args.list:
        for s in suites:
            print(f"  [{s.name}] T{s.tier} {' '.join(s.cmd)}")
        print(f"Summary: {len(suites)} suite(s) selected")
        return 0
    if not suites:
        print("Summary: nothing to run for this diff (docs-only or clean)")
        return 0

    failures: list[str] = []
    for s in suites:
        print(f"  [RUN ] {s.name} ({s.why})")
        ok, elapsed, detail = run_suite(wt, s)
        tag = " OK " if ok else "FAIL"
        print(f"  [{tag}] {s.name:<16} {elapsed:7.2f}s  {detail[:120]}")
        if not ok:
            failures.append(s.name)
            break  # fail-fast: the first red gate is the thing to fix

    if failures:
        print(f"Summary: FAIL ({', '.join(failures)})")
        return 1
    print(f"Summary: PASS ({len(suites)} suites)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
