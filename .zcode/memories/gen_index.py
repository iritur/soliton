#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Generate `.zcode/memories/INDEX.md` from `.zcode/memories/records/*.md` frontmatter.

Usage:
  python3 -I .zcode/memories/gen_index.py            # write INDEX.md
  python3 -I .zcode/memories/gen_index.py --check    # exit 1 if INDEX.md is stale
  python3 -I .zcode/memories/gen_index.py --selftest # validate parser on in-memory sample
"""

from __future__ import annotations

import sys
from pathlib import Path

MEM_DIR = Path(__file__).resolve().parent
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


def build_index() -> str:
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


def main() -> int:
    if "--selftest" in sys.argv[1:]:
        meta = parse_frontmatter("---\nsummary: test trap\ntopics: vm, qemu\ndate: 2026-12-01\n---\nbody\n")
        assert meta["summary"] == "test trap" and meta["topics"] == "vm, qemu"
        print("gen_index selftest: OK")
        return 0

    rendered = build_index()
    if "--check" in sys.argv[1:]:
        current = INDEX_PATH.read_text(encoding="utf-8") if INDEX_PATH.is_file() else ""
        if current != rendered:
            print("ERROR: .zcode/memories/INDEX.md is stale — run `python3 -I .zcode/memories/gen_index.py`", file=sys.stderr)
            return 1
        print("gen_index: INDEX.md up to date")
        return 0

    INDEX_PATH.write_text(rendered, encoding="utf-8")
    print(f"gen_index: wrote {INDEX_PATH}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
