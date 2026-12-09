# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Shared start-up for the developer CLIs: repo paths, child-script argv, dialog mode, JSON.

build.py, run.py, test.py and bench.py all answer the same questions first — where is the
repo, how are the other repo scripts invoked, and does the user get curses dialogs or
numbered plain prompts — so the answers live here once.
"""

from __future__ import annotations

import json
import sys
from argparse import ArgumentParser, Namespace
from collections.abc import Sequence
from pathlib import Path

from .core import App

REPO_ROOT = Path(__file__).resolve().parents[3]
SCRIPTS = REPO_ROOT / "tools" / "scripts"
BUILD_DIR = REPO_ROOT / "build"


def py_argv(script: str | Path, *args: str) -> list[str]:
    """Argv for a repo Python script: isolated and unbuffered (see `tui.steps`)."""
    return [sys.executable, "-I", "-u", str(SCRIPTS / script), *args]


def add_common_flags(parser: ArgumentParser, *, dry_run: bool = True) -> None:
    """`--yes`, `--plain`, `--json` and `--dry-run`: the flags every developer CLI shares."""
    parser.add_argument(
        "--yes",
        action="store_true",
        help="Run without confirmation prompts (implied when stdin is not a terminal).",
    )
    parser.add_argument(
        "--plain",
        action="store_true",
        help="Numbered prompts and plain progress instead of curses dialogs.",
    )
    parser.add_argument(
        "--json",
        action="store_true",
        help="Print one JSON document instead of dialogs and progress.",
    )
    if dry_run:
        parser.add_argument("--dry-run", action="store_true", help="Show what would run and exit.")


def wants_tui(args: Namespace) -> bool:
    """Curses dialogs only on a real terminal that asked for them.

    `--plain`, `--json` and `--dry-run` are plain by definition; so is a pipe on either side.
    """
    return (
        App.available()
        and not getattr(args, "plain", False)
        and not getattr(args, "json", False)
        and not getattr(args, "dry_run", False)
        and sys.stdin.isatty()
        and sys.stdout.isatty()
    )


def unattended(args: Namespace) -> bool:
    """True when nobody can answer a prompt: `--yes`, or a pipe instead of a terminal."""
    return bool(getattr(args, "yes", False)) or not (sys.stdin.isatty() and sys.stdout.isatty())


def dump_json(doc: object) -> None:
    """The machine-readable interchange format of every CLI (ADR-022: JSON is generated output)."""
    print(json.dumps(doc, indent=2, ensure_ascii=False, default=str))


def list_arg(values: Sequence[str] | None, allowed: Sequence[str], what: str) -> tuple[str, ...]:
    """Normalise a repeatable, comma-separated flag into a validated tuple (order kept, dupes dropped)."""
    out: list[str] = []
    for raw in values or ():
        for item in raw.split(","):
            name = item.strip()
            if not name:
                continue
            if name not in allowed:
                raise SystemExit(f"unknown {what} {name!r}; expected one of: {', '.join(allowed)}")
            if name not in out:
                out.append(name)
    return tuple(out)


def rel(path: Path) -> str:
    """A path relative to the repo when inside it (shorter plans and logs), absolute otherwise."""
    try:
        return str(path.resolve().relative_to(REPO_ROOT))
    except ValueError:
        return str(path)
