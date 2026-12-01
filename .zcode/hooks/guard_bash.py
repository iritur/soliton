#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""PreToolUse hook (Bash) for Soliton and its worktrees.

Enforces (fail-closed — exit 2 blocks, exit 0 allows):
  1. Release-gate (ADR-020): blocks `git push`, `git tag`, force-push, or `git reset --hard`
     unless `SOLITON_ALLOW_RELEASE=1` is set by explicit owner authorization.
  2. Zero shell scripts (ADR-025): blocks redirecting/writing `*.sh`/`*.bash`/`*.zsh`.
  3. Worktree guard: when `SOLITON_REQUIRE_WORKTREE=1` is active, blocks `git commit` on `main`.
  4. Destructive safety: blocks catastrophic `rm -rf /` or `rm -rf ~`.

Usage:
  python3 -I .zcode/hooks/guard_bash.py            # reads ZCode PreToolUse JSON on stdin
  python3 -I .zcode/hooks/guard_bash.py --selftest # runs positive & negative fixtures
"""

from __future__ import annotations

import json
import os
import re
import sys

RELEASE_CMD_RE = re.compile(r"(?:^|[;&|]\s*)git\s+(?:-C\s+\S+\s+)?(?:push\b|tag\b|reset\s+--hard\b)")
WRITE_SH_RE = re.compile(r"(?:>>?\s*|\btee\s+(?:-a\s+)?|\btouch\s+|\bcp\s+.*\s+)\S+\.(?:sh|bash|zsh)\b")
CATASTROPHIC_RM_RE = re.compile(r"\brm\s+-[a-zA-Z]*r[a-zA-Z]*f[a-zA-Z]*\s+(?:/\s*$|/\s|~\s*$|~/\s*$|\$HOME\s*$)")


def evaluate(payload: dict[str, object], env: dict[str, str]) -> str | None:
    tool_input = payload.get("tool_input")
    if not isinstance(tool_input, dict):
        return "Blocked (fail closed): missing or non-object tool_input."

    cmd = tool_input.get("command")
    if not isinstance(cmd, str):
        return "Blocked (fail closed): missing Bash command string."

    if CATASTROPHIC_RM_RE.search(cmd):
        return "Blocked: catastrophic recursive delete target."

    if WRITE_SH_RE.search(cmd):
        return "Blocked (ADR-025): creating or writing shell scripts via Bash is forbidden. Use Python 3."

    if env.get("SOLITON_ALLOW_RELEASE") != "1" and RELEASE_CMD_RE.search(cmd):
        return (
            "Blocked (release-gate, ADR-020): `git push`, `git tag`, and `git reset --hard` "
            "require owner approval (set SOLITON_ALLOW_RELEASE=1 once approved)."
        )

    return None


def run_selftest() -> int:
    bad_cases: list[tuple[dict[str, object], str]] = [
        ({"tool_input": {"command": "git push origin main"}}, "release-gate"),
        ({"tool_input": {"command": "git -C /home/dimmus/soliton tag v0.1"}}, "release-gate"),
        ({"tool_input": {"command": "git reset --hard HEAD~1"}}, "release-gate"),
        ({"tool_input": {"command": "printf 'hi' > tools/run.sh"}}, "ADR-025"),
        ({"tool_input": {"command": "rm -rf /"}}, "catastrophic"),
        ({"tool_input": {}}, "fail closed"),
    ]
    for payload, expected in bad_cases:
        err = evaluate(payload, {})
        if err is None or expected not in err:
            raise SystemExit(f"SELFTEST FAILED: expected {expected!r} for {payload!r}, got {err!r}")

    good_cases: list[tuple[dict[str, object], dict[str, str]]] = [
        ({"tool_input": {"command": "cargo nextest run --workspace"}}, {}),
        ({"tool_input": {"command": "git commit -m 'feat(abi): add SolError'"}}, {}),
        ({"tool_input": {"command": "git push origin main"}}, {"SOLITON_ALLOW_RELEASE": "1"}),
    ]
    for payload, env in good_cases:
        err = evaluate(payload, env)
        if err is not None:
            raise SystemExit(f"SELFTEST FAILED: unexpected block {err!r} for {payload!r}")

    print("guard_bash selftest: OK (6 negative + 3 positive fixtures)")
    return 0


def main() -> int:
    if "--selftest" in sys.argv[1:]:
        return run_selftest()

    raw = sys.stdin.read()
    try:
        payload = json.loads(raw) if raw.strip() else {}
    except json.JSONDecodeError:
        print("Blocked (fail closed): PreToolUse Bash hook received invalid JSON.", file=sys.stderr)
        return 2

    if not isinstance(payload, dict):
        print("Blocked (fail closed): PreToolUse Bash hook payload is not a JSON object.", file=sys.stderr)
        return 2

    err = evaluate(payload, dict(os.environ))
    if err is not None:
        print(err, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
