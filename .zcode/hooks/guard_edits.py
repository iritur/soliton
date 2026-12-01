#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""PreToolUse hook (Edit|Write|ApplyPatch) for Soliton and its worktrees.

Enforces (fail-closed — exit 2 blocks, exit 0 allows):
  1. Zero shell scripts (ADR-025): blocks writing *.sh/*.bash/*.zsh or shell shebangs.
  2. Zero shell-outs in Python: blocks `shell=True` and `os.system`/`os.popen`.
  3. No hand-edits to generated outputs (`build/generated/**`).
  4. Protected policy pins (`rust-toolchain.toml`, `tools/toolchain-pins.toml`,
     `tools/deny.toml`, `tools/no_skip.txt`) require `SOLITON_ALLOW_POLICY_EDIT=1`.
  5. Tests-hold (ADR-020): blocks introducing bare `#[ignore]` in Rust files.

Usage:
  python3 -I .zcode/hooks/guard_edits.py            # reads ZCode PreToolUse JSON on stdin
  python3 -I .zcode/hooks/guard_edits.py --selftest # runs positive & negative fixtures
"""

from __future__ import annotations

import json
import os
import re
import sys
from pathlib import Path

FORBIDDEN_EXTS = frozenset({".sh", ".bash", ".zsh", ".ksh", ".csh", ".fish"})
PROTECTED_BASES = (
    "rust-toolchain.toml",
    "tools/toolchain-pins.toml",
    "tools/deny.toml",
    "tools/no_skip.txt",
)
SHELL_SHEBANG_RE = re.compile(r"^#!.*\b(?:ba|z|da|a|k|c)?sh(?:\s|$)")
PY_SHELL_TRUE_RE = re.compile(r"\bshell\s*=\s*True\b")
PY_OS_SYSTEM_RE = re.compile(r"\bos\.(?:system|popen)\s*\(")
BARE_IGNORE_RE = re.compile(r"#\[\s*ignore\s*\]")


def normalize_rel(file_path: str) -> str:
    p = file_path.replace("\\", "/")
    for marker in ("/soliton/", "/soliton-wt/"):
        if marker in p:
            tail = p.split(marker, 1)[1]
            if marker == "/soliton-wt/" and "/" in tail:
                return tail.split("/", 1)[1]
            return tail
    return p.lstrip("./")


def evaluate(payload: dict[str, object], env: dict[str, str]) -> str | None:
    tool_input = payload.get("tool_input")
    if not isinstance(tool_input, dict):
        return "Blocked (fail closed): missing or non-object tool_input."

    raw_path = tool_input.get("file_path") or tool_input.get("path") or ""
    if not isinstance(raw_path, str) or not raw_path.strip():
        return "Blocked (fail closed): unable to determine target file_path."

    rel = normalize_rel(raw_path)
    ext = Path(rel).suffix.lower()

    if ext in FORBIDDEN_EXTS:
        return f"Blocked (ADR-025): shell scripts are forbidden ({rel}). Write Python 3 under tools/scripts/."

    if rel.startswith("build/generated/") or "/build/generated/" in rel:
        return f"Blocked: '{rel}' is generated output — regenerate via xtask/scripts instead of hand-editing."

    if env.get("SOLITON_ALLOW_POLICY_EDIT") != "1":
        for protected in PROTECTED_BASES:
            if rel == protected:
                return (
                    f"Blocked (protected policy pin): '{rel}' requires owner approval "
                    "(set SOLITON_ALLOW_POLICY_EDIT=1 once approved)."
                )

    content = ""
    for key in ("content", "new_string", "patch"):
        val = tool_input.get(key)
        if isinstance(val, str):
            content += val + "\n"

    if content:
        first_line = content.splitlines()[0] if content.splitlines() else ""
        if SHELL_SHEBANG_RE.match(first_line):
            return f"Blocked (ADR-025): shell shebang forbidden in '{rel}'."
        if ext == ".py" and rel not in {".zcode/hooks/guard_edits.py", "tools/scripts/lint_no_shell.py"}:
            if PY_SHELL_TRUE_RE.search(content):
                return f"Blocked (ADR-025): `shell=True` is forbidden in Python ({rel}). Use argv lists."
            if PY_OS_SYSTEM_RE.search(content):
                return f"Blocked (ADR-025): `os.system`/`os.popen` is forbidden in Python ({rel})."
        if ext == ".rs" and BARE_IGNORE_RE.search(content):
            return (
                f"Blocked (tests-hold, ADR-020): bare `#[ignore]` is forbidden in '{rel}'. "
                "Fix the test or use `#[ignore = \"<reason/tracking>\"]` only with owner approval."
            )

    return None


def run_selftest() -> int:
    bad_py = "import subprocess\n" + "subprocess.run('ls', " + "shell" + "=True)\n"
    good_py = "import subprocess\n" + "subprocess.run(['/usr/bin/true'], " + "shell" + "=False)\n"
    bad_cases: list[tuple[dict[str, object], str]] = [
        ({"tool_input": {"file_path": "/tmp/soliton/foo.sh", "content": "echo hi"}}, "ADR-025"),
        ({"tool_input": {"file_path": "/tmp/soliton/tools/scripts/x.py", "content": bad_py}}, "shell=True"),
        ({"tool_input": {"file_path": "/tmp/soliton/rust-toolchain.toml", "content": ""}}, "protected policy pin"),
        ({"tool_input": {"file_path": "/tmp/soliton/kernel/core/src/lib.rs", "new_string": "#[ignore]\n#[test]"}}, "tests-hold"),
        ({"tool_input": {"file_path": "/tmp/soliton/build/generated/abi.rs", "content": ""}}, "generated"),
        ({"tool_input": {}}, "fail closed"),
    ]
    for payload, expected in bad_cases:
        err = evaluate(payload, {})
        if err is None or expected not in err:
            raise SystemExit(f"SELFTEST FAILED: expected {expected!r} for {payload!r}, got {err!r}")

    good_cases: list[tuple[dict[str, object], dict[str, str]]] = [
        ({"tool_input": {"file_path": "/tmp/soliton/tools/scripts/ok.py", "content": good_py}}, {}),
        ({"tool_input": {"file_path": "/tmp/soliton/rust-toolchain.toml", "content": ""}}, {"SOLITON_ALLOW_POLICY_EDIT": "1"}),
        ({"tool_input": {"file_path": "/tmp/soliton-wt/t1/kernel/core/src/lib.rs", "new_string": "#[test]\nfn ok() {}"}}, {}),
    ]
    for payload, env in good_cases:
        err = evaluate(payload, env)
        if err is not None:
            raise SystemExit(f"SELFTEST FAILED: unexpected block {err!r} for {payload!r}")

    print("guard_edits selftest: OK (6 negative + 3 positive fixtures)")
    return 0


def main() -> int:
    if "--selftest" in sys.argv[1:]:
        return run_selftest()

    raw = sys.stdin.read()
    try:
        payload = json.loads(raw) if raw.strip() else {}
    except json.JSONDecodeError:
        print("Blocked (fail closed): PreToolUse hook received invalid JSON.", file=sys.stderr)
        return 2

    if not isinstance(payload, dict):
        print("Blocked (fail closed): PreToolUse hook payload is not a JSON object.", file=sys.stderr)
        return 2

    err = evaluate(payload, dict(os.environ))
    if err is not None:
        print(err, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
