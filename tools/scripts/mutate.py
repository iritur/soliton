#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Named source mutations for the capability negative suite (ADR-028).

Each escape in `kernel/core/tests/escapes.rs` is pinned by at least one
named mutation: applying the mutation must turn the pinned case red, or
the check it was supposed to prove is gone (the `mutate-*` rule of the T3
gate, inherited from F's test taxonomy). This script applies mutations in
place, runs the sol-core suite, expects it to fail, and restores the tree
from git.

Usage:
  python3 -I tools/scripts/mutate.py --selftest   # every mutation's anchor
                                                  # exists exactly once
  python3 -I tools/scripts/mutate.py              # run all mutations
  python3 -I tools/scripts/mutate.py --mutate mutate-rights-check
  python3 -I tools/scripts/mutate.py --list

The tree must be clean of uncommitted changes to the mutated files before
a run: the restore is a `git checkout -- <file>`, and clobbering uncommitted
work is the one way this script could eat someone's code.
"""

from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path
from typing import Final

REPO_ROOT: Final[Path] = Path(__file__).resolve().parent.parent.parent
TEST_COMMAND: Final[list[str]] = ["cargo", "nextest", "run", "-p", "sol-core"]
# Litmus command for the ring fence mutation: only the loom model observes a
# missing memory fence (roadmap 1.7 harness — `wire.rs` `mod litmus`).
LOOM_LITMUS_COMMAND: Final[list[str]] = [
    "cargo",
    "nextest",
    "run",
    "-p",
    "sol-abi",
    "--features",
    "loom",
    "doorbell_never_loses_a_wakeup",
]


def _mutation(
    name: str,
    file: str,
    old: str,
    new: str,
    pins: str,
    command: list[str] | None = None,
) -> dict:
    return {"name": name, "file": file, "old": old, "new": new, "pins": pins,
            "command": command if command is not None else TEST_COMMAND}


MUTATIONS: Final[tuple[dict[str, str], ...]] = (
    _mutation(
        "mutate-unchecked-index",
        "kernel/core/src/handle.rs",
        "if index >= CAPACITY as u32 {",
        "if false {",
        "forge, beyond: an index past the table must refuse",
    ),
    _mutation(
        "mutate-generation",
        "kernel/core/src/handle.rs",
        "if generation == 0 {\n            generation = 1;\n        }",
        "if false {}",
        "forge/stale: generation 0 stays unmintable, including across the wrap",
    ),
    _mutation(
        "mutate-believed-header",
        "kernel/core/src/ipc/ring.rs",
        "        || (1u64 << claimed_capacity) != layout.capacity()",
        "        || false",
        "believed-header: the page is checked against the kernel's record",
    ),
    _mutation(
        "mutate-rights-check",
        "kernel/core/src/dispatch.rs",
        "if !requirement.satisfied_by(ty, rights) {",
        "if false {",
        "rights, type: the declaration's requirements are demanded at dispatch",
    ),
    _mutation(
        "mutate-transfer-right",
        "kernel/core/src/kernel.rs",
        "let (_, rights, _) = process.table().lookup_full(handle)?;\n            if !rights.contains(Rights::TRANSFER) {",
        "let (_, rights, _) = process.table().lookup_full(handle)?;\n            if false {",
        "rights: a handle without TRANSFER never leaves its table",
    ),
    _mutation(
        "mutate-revoke-depth",
        "kernel/core/src/kernel.rs",
        "            if died_this_wave == 0 {\n                break;\n            }",
        "            if died_this_wave == 0 {\n                break;\n            }\n            if revoked > 1 {\n                break;\n            }",
        "unmap: the revoke waves run until no descendant is left",
    ),
    _mutation(
        "mutate-transferred-lineage",
        "kernel/core/src/kernel.rs",
        "                    // there, and they die with the ancestor (F A20).\n                    if dead_count < REVOKE_DEAD {",
        "                    if false && dead_count < REVOKE_DEAD {",
        "unmap: descendants derived BEFORE a transfer die with the ancestor",
    ),
    _mutation(
        "mutate-handle-quota",
        "kernel/core/src/kernel.rs",
        "            if process.table().live_handles() >= bound {",
        "            if false {",
        "flood, quota: the handle bound is enforced at the one mint choke point",
    ),
    _mutation(
        "mutate-channel-reachability",
        "kernel/core/src/kernel.rs",
        "            if core.armed && !reachable[cell] {",
        "            if false {",
        "flood: a channel pinned by its own records is reclaimed (the self-send cycle)",
    ),
    _mutation(
        "mutate-state-guard",
        "kernel/core/src/kernel.rs",
        "        if target.state() != ProcessState::Alive {",
        "        if false {",
        "state: an exited process takes no new threads",
    ),
    # The §3.4 lost-wake-up guard's fence (ADR-028 decision 5: declared
    # not-run until the 1.7 litmus harness existed — landed 2026-12-05 as the
    # loom model `doorbell_never_loses_a_wakeup` in `wire.rs` plus the herd7
    # litmus in `tools/litmus/`; removing the fence goes red under loom).
    _mutation(
        "mutate-no-doorbell-fence",
        "kernel/abi/src/wire.rs",
        "        self.flags.fetch_or(NEED_WAKEUP, Ordering::Relaxed);\n        fence(Ordering::SeqCst);",
        "        self.flags.fetch_or(NEED_WAKEUP, Ordering::Relaxed);",
        "state/ring: the lost-wake-up guard's fence",
        command=LOOM_LITMUS_COMMAND,
    ),
)


def git(*args: str) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run(
        ["git", "-C", str(REPO_ROOT), *args], check=False, capture_output=True
    )


def mutated_files() -> list[Path]:
    return [REPO_ROOT / m["file"] for m in MUTATIONS]


def ensure_clean() -> None:
    dirty = git("status", "--porcelain", "--", *[str(p) for p in mutated_files()])
    if dirty.returncode != 0:
        print(
            f"git status failed: {dirty.stderr.decode(errors='replace')}",
            file=sys.stderr,
        )
        raise SystemExit(2)
    if dirty.stdout.strip():
        print(
            "refusing to run: the mutated files carry uncommitted changes;\n"
            "commit or stash them first (the restore is a git checkout).",
            file=sys.stderr,
        )
        raise SystemExit(2)


def anchor_count(m: dict[str, str]) -> int:
    return (REPO_ROOT / m["file"]).read_text(encoding="utf-8").count(m["old"])


def apply(m: dict[str, str]) -> None:
    path = REPO_ROOT / m["file"]
    text = path.read_text(encoding="utf-8")
    if text.count(m["old"]) != 1:
        print(
            f"{m['name']}: anchor not found exactly once in {m['file']}",
            file=sys.stderr,
        )
        raise SystemExit(2)
    path.write_text(text.replace(m["old"], m["new"]), encoding="utf-8")


def restore() -> None:
    files = [m["file"] for m in MUTATIONS]
    res = git("checkout", "--", *files)
    if res.returncode != 0:
        print(f"restore failed: {res.stderr.decode(errors='replace')}", file=sys.stderr)
        raise SystemExit(2)


def run_suite(m: dict) -> int:
    res = subprocess.run(m["command"], cwd=REPO_ROOT, check=False, capture_output=True)
    return res.returncode


def selftest() -> int:
    failures: list[str] = []
    for m in MUTATIONS:
        count = anchor_count(m)
        if count != 1:
            failures.append(f"{m['name']}: anchor found {count} times in {m['file']}")
        if m["new"] == m["old"]:
            failures.append(f"{m['name']}: the mutation is a no-op")
    if failures:
        for line in failures:
            print(f"FAIL {line}", file=sys.stderr)
        return 1
    print(f"mutate: OK ({len(MUTATIONS)} anchors found exactly once)")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--selftest", action="store_true", help="check the anchors only"
    )
    parser.add_argument("--mutate", metavar="NAME", help="run one mutation by name")
    parser.add_argument(
        "--list", action="store_true", help="list the mutations and exit"
    )
    args = parser.parse_args()

    if args.list:
        for m in MUTATIONS:
            print(f"{m['name']}  ({m['file']})\n    pins: {m['pins']}")
        return 0
    if args.selftest:
        return selftest()

    selected = MUTATIONS
    if args.mutate:
        selected = tuple(m for m in MUTATIONS if m["name"] == args.mutate)
        if not selected:
            print(f"unknown mutation: {args.mutate}", file=sys.stderr)
            return 2

    ensure_clean()
    red: list[str] = []
    survived: list[str] = []
    try:
        for m in selected:
            apply(m)
            code = run_suite(m)
            restore()
            if code != 0:
                red.append(m["name"])
                print(f"RED   {m['name']} (the suite caught it)")
            else:
                survived.append(m["name"])
                print(f"GREEN {m['name']} (NOT CAUGHT — a check is missing)")
    finally:
        restore()

    if survived:
        for name in survived:
            print(f"SURVIVED: {name}", file=sys.stderr)
        return 1
    print(f"mutate: OK ({len(red)}/{len(selected)} mutations red, tree restored)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
