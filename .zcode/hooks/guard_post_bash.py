#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""PostToolUse hook (Bash): catches out-of-band shell script creation in the workspace.

Runs fast (~20 ms) after Bash calls; reports any untracked/new *.sh/*.bash/*.zsh/*.fish
file via stderr + exit 2 if a shell script slipped into the repository.
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent.parent
FORBIDDEN_EXTS = frozenset({".sh", ".bash", ".zsh", ".ksh", ".csh", ".fish"})


def find_stray_shell_scripts() -> list[str]:
    res = subprocess.run(
        ["/usr/bin/git", "status", "--porcelain"],
        cwd=REPO_ROOT,
        shell=False,
        capture_output=True,
        text=True,
        check=False,
    )
    if res.returncode != 0:
        return []
    hits: list[str] = []
    for line in res.stdout.splitlines():
        if len(line) < 4:
            continue
        rel = line[3:].strip().strip('"')
        if " -> " in rel:
            rel = rel.split(" -> ", 1)[1]
        if Path(rel).suffix.lower() in FORBIDDEN_EXTS:
            hits.append(rel)
    return hits


def main() -> int:
    hits = find_stray_shell_scripts()
    if "--selftest" in sys.argv[1:]:
        if hits:
            raise SystemExit(f"SELFTEST FAILED: stray shell scripts found: {hits}")
        print("guard_post_bash selftest: OK (0 stray shell scripts)")
        return 0

    if hits:
        print(
            f"ADR-025 violation after Bash call: shell script(s) created in workspace: {', '.join(hits)}. "
            "Remove them and write Python 3 under tools/scripts/ instead.",
            file=sys.stderr,
        )
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
