#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""POSIX flock concurrency lock manager for parallel Soliton worktrees, QEMU slots, and merges.

Usage (library or CLI):
  python3 -I tools/scripts/lock.py --slot merge --check
  python3 -I tools/scripts/lock.py --selftest
"""

from __future__ import annotations

import argparse
import contextlib
import fcntl
import os
import re
import sys
import tempfile
import time
from collections.abc import Iterator
from pathlib import Path

LOCK_DIR = Path(tempfile.gettempdir()) / "soliton-locks"
SLOT_RE = re.compile(r"^[a-z0-9][a-z0-9._-]{0,47}$")


def validate_slot(slot: str) -> str:
    if not SLOT_RE.match(slot):
        raise ValueError(f"invalid lock slot name: {slot!r}")
    return slot


def lock_path(slot: str) -> Path:
    safe = validate_slot(slot)
    LOCK_DIR.mkdir(parents=True, exist_ok=True)
    return LOCK_DIR / f"{safe}.lock"


@contextlib.contextmanager
def acquire_slot(slot: str, timeout_s: float = 30.0) -> Iterator[Path]:
    """Acquire an exclusive flock on `slot`, waiting up to `timeout_s` seconds."""
    path = lock_path(slot)
    deadline = time.monotonic() + timeout_s
    fh = path.open("a+", encoding="utf-8")
    try:
        while True:
            try:
                fcntl.flock(fh.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
                break
            except BlockingIOError:
                if time.monotonic() >= deadline:
                    raise TimeoutError(f"timed out waiting {timeout_s}s for lock slot `{slot}` ({path})")
                time.sleep(0.05)
        fh.seek(0)
        fh.truncate()
        fh.write(f"pid={os.getpid()}\tslot={slot}\n")
        fh.flush()
        yield path
    finally:
        try:
            fcntl.flock(fh.fileno(), fcntl.LOCK_UN)
        finally:
            fh.close()


@contextlib.contextmanager
def acquire_first_free(prefix: str, count: int = 4, timeout_s: float = 60.0) -> Iterator[tuple[int, Path]]:
    """Acquire the first free numbered slot `<prefix>-0 .. <prefix>-(count-1)` (for QEMU slots)."""
    validate_slot(prefix)
    deadline = time.monotonic() + timeout_s
    while True:
        for idx in range(count):
            slot = f"{prefix}-{idx}"
            path = lock_path(slot)
            fh = path.open("a+", encoding="utf-8")
            try:
                fcntl.flock(fh.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                fh.close()
                continue
            try:
                fh.seek(0)
                fh.truncate()
                fh.write(f"pid={os.getpid()}\tslot={slot}\n")
                fh.flush()
                yield idx, path
                return
            finally:
                try:
                    fcntl.flock(fh.fileno(), fcntl.LOCK_UN)
                finally:
                    fh.close()
        if time.monotonic() >= deadline:
            raise TimeoutError(f"all {count} `{prefix}-*` slots busy after {timeout_s}s")
        time.sleep(0.1)


def run_selftest() -> int:
    with acquire_slot("selftest-lock", timeout_s=2.0) as p:
        assert p.is_file()
        # A second non-blocking acquire on the same slot must time out.
        blocked = False
        try:
            with acquire_slot("selftest-lock", timeout_s=0.05):
                pass
        except TimeoutError:
            blocked = True
        assert blocked, "exclusive flock did not block concurrent acquire"

    with acquire_first_free("selftest-vm", count=2, timeout_s=2.0) as (idx, p):
        assert idx == 0 and p.is_file()
        with acquire_first_free("selftest-vm", count=2, timeout_s=2.0) as (idx2, _):
            assert idx2 == 1, f"expected slot 1 while slot 0 held, got {idx2}"

    try:
        validate_slot("bad/slot")
        raise SystemExit("SELFTEST FAILED: invalid slot accepted")
    except ValueError:
        pass

    print("lock selftest: OK (exclusive flock + multi-slot allocation + slot validation)")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Soliton flock concurrency manager.")
    parser.add_argument("--slot", help="Lock slot name to probe.")
    parser.add_argument("--check", action="store_true", help="Check if slot can be acquired non-blocking.")
    parser.add_argument("--selftest", action="store_true", help="Run self-test.")
    args = parser.parse_args()

    if args.selftest:
        return run_selftest()
    if args.slot and args.check:
        with acquire_slot(args.slot, timeout_s=0.1) as p:
            print(f"slot `{args.slot}` free ({p})")
        return 0
    parser.print_help()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
