#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Stop hook: fast end-of-turn sanity check (memory index freshness & zero-shell invariant).

Emits an advisory `additionalContext` JSON payload if `.zcode/memories/INDEX.md` is stale;
never traps the session in an infinite Stop loop.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent.parent
MEM_DIR = REPO_ROOT / ".zcode" / "memories"
RECORDS_DIR = MEM_DIR / "records"
INDEX_PATH = MEM_DIR / "INDEX.md"


def parse_frontmatter(text: str) -> dict[str, str]:
    lines = text.splitlines()
    if not lines or lines[0].strip() != "---":
        return {}
    meta: dict[str, str] = {}
    for line in lines[1:]:
        if line.strip() == "---":
            break
        if ":" in line:
            k, v = line.split(":", 1)
            meta[k.strip()] = v.strip().strip('"').strip("'")
    return meta


def expected_index() -> str:
    rows: list[tuple[str, str, str, str]] = []
    if RECORDS_DIR.is_dir():
        for path in sorted(RECORDS_DIR.glob("*.md")):
            meta = parse_frontmatter(path.read_text(encoding="utf-8"))
            rows.append(
                (
                    path.name,
                    meta.get("topics", "general"),
                    meta.get("date", "—"),
                    meta.get("summary", "(missing summary)")[:200],
                )
            )
    out = [
        "# Soliton Memory Index (generated — do not hand-edit)",
        "",
        "Regenerate with `python3 -I .zcode/memories/gen_index.py`.",
        "",
        "| Record | Topics | Date | Summary |",
        "|--------|--------|------|---------|",
    ]
    for name, topics, date, summary in rows:
        out.append(f"| [`{name}`](records/{name}) | {topics} | {date} | {summary} |")
    out.append("")
    return "\n".join(out)


def check_repo() -> list[str]:
    notes: list[str] = []
    current = INDEX_PATH.read_text(encoding="utf-8") if INDEX_PATH.is_file() else ""
    if current != expected_index():
        notes.append(".zcode/memories/INDEX.md is stale — run `python3 -I .zcode/memories/gen_index.py`.")
    return notes


def main() -> int:
    notes = check_repo()
    if "--selftest" in sys.argv[1:]:
        if notes:
            raise SystemExit(f"SELFTEST FAILED: {notes}")
        print("guard_stop selftest: OK")
        return 0

    if notes:
        print(json.dumps({"additionalContext": " ".join(notes)}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
