#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Run the herd7 weak-memory litmus suite for the ring protocol (roadmap 1.7).

Every file in `tools/litmus/*.litmus` encodes a state whose `exists` condition
must be FORBIDDEN under C11 (`herd7` reports `Positive: 0` / `Never`): a litmus
that allows the bad state means the abstracted ordering discipline is weaker
than the source claims. `herd7` is a T2 blast-radius check for
`kernel/abi/src/wire.rs` and `kernel/core/src/ipc/ring.rs` — the target is
< 2 s per file (ADR-004 tier table).

Usage:
  python3 -I tools/scripts/litmus.py --selftest   # structural checks, no herd7
  python3 -I tools/scripts/litmus.py              # run every litmus under herd7

herd7 comes from opam (`herdtools7`, installed by `setup.py --profile m1`):
  opam install -y herdtools7     # then `eval $(opam env)` or let this script
                                  # locate it via `opam var bin`
"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
from pathlib import Path

REPO_ROOT: Path = Path(__file__).resolve().parent.parent.parent
LITMUS_DIR: Path = REPO_ROOT / "tools" / "litmus"
HERD_TIMEOUT_S: float = 30.0

INSTALL_HINT = (
    "herd7 missing — install with: opam install -y herdtools7 "
    "(then `eval $(opam env)`), or run python3 -I tools/scripts/setup.py --profile m1"
)


def find_herd7() -> str | None:
    """PATH first, then opam's bin (`cargo` plugins aside, opam does not touch PATH)."""
    found = shutil.which("herd7")
    if found:
        return found
    try:
        bin_dir = subprocess.run(
            ["opam", "var", "bin"], shell=False, capture_output=True, text=True, check=True
        ).stdout.strip()
        candidate = Path(bin_dir) / "herd7"
        if candidate.is_file():
            return str(candidate)
    except (subprocess.CalledProcessError, FileNotFoundError, OSError):
        pass
    return None


def litmus_files() -> list[Path]:
    return sorted(LITMUS_DIR.glob("*.litmus")) if LITMUS_DIR.is_dir() else []


def structural_problems(path: Path) -> list[str]:
    """Checks that need no herd7: two threads, an `exists` bad-state condition."""
    text = path.read_text(encoding="utf-8")
    problems: list[str] = []
    if not text.lstrip().startswith("C "):
        problems.append("missing the C-litmus header line (`C <name>`)")
    if text.count("P0(") < 1 or text.count("P1(") < 1:
        problems.append("expected at least two participant threads P0/P1")
    if "exists (" not in text:
        problems.append("missing the `exists (...)` bad-state condition")
    return problems


def run_herd(herd: str, path: Path) -> tuple[bool, str]:
    """True when herd7 reports the bad state forbidden (`Positive: 0`)."""
    try:
        res = subprocess.run(
            [herd, str(path)], shell=False, capture_output=True, text=True, check=False,
            timeout=HERD_TIMEOUT_S, cwd=REPO_ROOT,
        )
    except subprocess.TimeoutExpired:
        return False, f"timeout after {HERD_TIMEOUT_S:.0f}s"
    if res.returncode != 0:
        tail = (res.stderr or res.stdout).strip().splitlines()[-2:]
        return False, " | ".join(tail)
    out = res.stdout
    if "Positive: 0" not in out:
        # The bad state is reachable: the abstracted ordering is too weak.
        detail = " | ".join(line.strip() for line in out.splitlines()[-3:])
        return False, f"bad state ALLOWED (wanted Positive: 0): {detail}"
    return True, "bad state forbidden (Positive: 0)"


def selftest() -> int:
    files = litmus_files()
    if not files:
        print(f"litmus: FAIL — no .litmus files found in {LITMUS_DIR}", file=sys.stderr)
        return 1
    failures: list[str] = []
    for path in files:
        problems = structural_problems(path)
        for problem in problems:
            failures.append(f"{path.name}: {problem}")
    # The environment probe must answer either way, never crash.
    find_herd7()
    if failures:
        for line in failures:
            print(f"FAIL {line}", file=sys.stderr)
        return 1
    print(f"litmus: OK ({len(files)} litmus structurally valid)")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--selftest", action="store_true", help="structural checks only")
    args = parser.parse_args()

    if args.selftest:
        return selftest()

    herd = find_herd7()
    if herd is None:
        print(INSTALL_HINT, file=sys.stderr)
        return 2

    files = litmus_files()
    if not files:
        print(f"litmus: FAIL — no .litmus files found in {LITMUS_DIR}", file=sys.stderr)
        return 1

    red: list[str] = []
    for path in files:
        ok, detail = run_herd(herd, path)
        tag = "OK " if ok else "RED"
        print(f"  [{tag}] {path.name}  {detail}")
        if not ok:
            red.append(path.name)

    if red:
        print(f"litmus: {len(red)}/{len(files)} RED — the ordering discipline is weaker than claimed")
        return 1
    print(f"litmus: all {len(files)} bad states forbidden")
    return 0


if __name__ == "__main__":
    sys.exit(main())
