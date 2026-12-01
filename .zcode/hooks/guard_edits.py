#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""PreToolUse hook (Edit|Write|ApplyPatch) for Soliton and its worktrees.

Enforces (fail-closed — exit 2 blocks, exit 0 allows):
  1. Path canonicalization (normpath + git/project root) including every target inside
     multi-file `ApplyPatch` payloads.
  2. Zero shell scripts (ADR-025): blocks *.sh/*.bash/*.zsh/*.fish and shell shebangs.
  3. Zero shell-outs in Python: AST + text checks blocking `shell=True`, `os.system`,
     `os.popen`, `from os import system|popen`, and `subprocess.*(["sh"|"bash"|"zsh"|"fish", "-c", ...])`.
  4. Generated paths (`build/generated/**`): never hand-edited.
  5. Policy & harness self-protection (requires `SOLITON_ALLOW_POLICY_EDIT=1`):
     `.zcode/config.json`, `.zcode/hooks/**`, `.zcode/workflows/**`, `.zcode/agents/**`,
     `rust-toolchain.toml`, `tools/toolchain-pins.toml`, `tools/deny.toml`, `tools/no_skip.txt`,
     root `Cargo.toml`, and adding `unsafe_code = "allow"` outside `kernel/{arch,core,mem}`.
  6. Tests-hold (ADR-020): blocks ANY `#[ignore]` / `#[ignore = ...]` or `#[cfg(any())]`
     in Rust files unless `SOLITON_ALLOW_POLICY_EDIT=1`.

Usage:
  python3 -I .zcode/hooks/guard_edits.py            # ZCode PreToolUse JSON on stdin
  python3 -I .zcode/hooks/guard_edits.py --selftest # runs exhaustive negative & positive fixtures
"""

from __future__ import annotations

import ast
import json
import os
import posixpath
import re
import sys
from pathlib import Path

FORBIDDEN_EXTS = frozenset({".sh", ".bash", ".zsh", ".ksh", ".csh", ".fish"})
SHELL_BINS = frozenset({"sh", "bash", "zsh", "dash", "ash", "ksh", "csh", "fish", "/bin/sh", "/bin/bash", "/usr/bin/sh", "/usr/bin/bash", "/usr/bin/zsh", "/usr/bin/fish"})
UNSAFE_ALLOW_CRATES = frozenset({"kernel/arch/Cargo.toml", "kernel/core/Cargo.toml", "kernel/mem/Cargo.toml"})
PROTECTED_EXACT = frozenset({
    ".zcode/config.json",
    "rust-toolchain.toml",
    "tools/toolchain-pins.toml",
    "tools/deny.toml",
    "tools/no_skip.txt",
    "Cargo.toml",
})
PROTECTED_PREFIXES = (
    ".zcode/hooks/",
    ".zcode/workflows/",
    ".zcode/agents/",
)
SHELL_SHEBANG_RE = re.compile(r"^#!.*\b(?:ba|z|da|a|k|c)?sh(?:\s|$)|^#!.*\bfish(?:\s|$)")
PY_SHELL_TRUE_RE = re.compile(r"\bshell\s*=\s*True\b")
PY_OS_SYSTEM_RE = re.compile(r"\bos\.(?:system|popen)\s*\(")
PY_FROM_OS_SHELL_RE = re.compile(r"\bfrom\s+os\s+import\b.*\b(?:system|popen)\b")
ANY_IGNORE_RE = re.compile(r"#\[\s*ignore(?:\s*=[^\]]*)?\s*\]")
CFG_ANY_EMPTY_RE = re.compile(r"#\[\s*cfg\s*\(\s*any\s*\(\s*\)\s*\)\s*\]")
UNSAFE_ALLOW_RE = re.compile(r"""unsafe_code\s*=\s*["']allow["']|allow\s*\(\s*unsafe_code\s*\)""")
PATCH_FILE_RE = re.compile(r"^\*\*\*\s+(?:Add|Update|Delete)\s+File:\s*(.+)$|^\*\*\*\s+Move\s+to:\s*(.+)$", re.MULTILINE)


def normalize_rel(raw_path: str, project_dir: str = "") -> str:
    p = posixpath.normpath(raw_path.replace("\\", "/").strip())
    if project_dir:
        proj = posixpath.normpath(project_dir.replace("\\", "/").strip()).rstrip("/")
        if p == proj:
            return ""
        if p.startswith(proj + "/"):
            return p[len(proj) + 1 :]
        # Handle sibling worktree `<parent>/<repo>-wt/<task>/<rel>`
        parent = posixpath.dirname(proj)
        base = posixpath.basename(proj)
        wt_prefix = f"{parent}/{base}-wt/"
        if p.startswith(wt_prefix):
            tail = p[len(wt_prefix) :]
            if "/" in tail:
                return tail.split("/", 1)[1]
    for marker in ("/soliton-wt/",):
        if marker in p:
            tail = p.split(marker, 1)[1]
            if "/" in tail:
                return tail.split("/", 1)[1]
    # Strip leading relative prefix or anchor on known repo top-level directories
    cleaned = p.lstrip("/")
    for anchor in (".zcode/", "kernel/", "system/", "ui/", "apps/", "tools/", "docs/", "build/", "rust-toolchain.toml", "Cargo.toml", "AGENTS.md"):
        idx = cleaned.find(anchor)
        if idx == 0:
            return cleaned
        if idx > 0 and cleaned[idx - 1] == "/":
            return cleaned[idx:]
    return cleaned


def extract_targets(tool_input: dict[str, object]) -> list[str]:
    targets: list[str] = []
    for key in ("file_path", "path"):
        val = tool_input.get(key)
        if isinstance(val, str) and val.strip():
            targets.append(val.strip())
    patch = tool_input.get("patch")
    if isinstance(patch, str):
        for m in PATCH_FILE_RE.finditer(patch):
            found = (m.group(1) or m.group(2) or "").strip()
            if found and found not in targets:
                targets.append(found)
    return targets


def check_python_content(rel: str, content: str) -> str | None:
    if PY_SHELL_TRUE_RE.search(content):
        return f"Blocked (ADR-025): `shell=True` is forbidden in Python ({rel}). Use argv lists."
    if PY_OS_SYSTEM_RE.search(content) or PY_FROM_OS_SHELL_RE.search(content):
        return f"Blocked (ADR-025): `os.system`/`os.popen` is forbidden in Python ({rel})."
    try:
        tree = ast.parse(content, filename=rel)
    except SyntaxError:
        # Partial Edit snippets may not be full Python modules; scan regex for shell invocation
        if re.search(r"""\[\s*["'](?:/(?:usr/)?bin/)?(?:ba|z|da|a)?sh["']\s*,\s*["']-c["']""", content):
            return f"Blocked (ADR-025): spawning a shell via `-c` is forbidden in Python ({rel})."
        return None
    for node in ast.walk(tree):
        if isinstance(node, ast.ImportFrom) and node.module == "os":
            for alias in node.names:
                if alias.name in {"system", "popen"}:
                    return f"Blocked (ADR-025): `from os import {alias.name}` is forbidden ({rel})."
        if isinstance(node, ast.Call):
            for kw in node.keywords:
                if kw.arg == "shell" and isinstance(kw.value, ast.Constant) and kw.value.value is True:
                    return f"Blocked (ADR-025): `shell=True` is forbidden in Python ({rel})."
            if node.args and isinstance(node.args[0], (ast.List, ast.Tuple)):
                elts = node.args[0].elts
                if len(elts) >= 2 and isinstance(elts[0], ast.Constant) and isinstance(elts[0].value, str):
                    first = elts[0].value
                    second = elts[1].value if isinstance(elts[1], ast.Constant) and isinstance(elts[1].value, str) else ""
                    if first in SHELL_BINS and second == "-c":
                        return f"Blocked (ADR-025): spawning `{first} -c` from Python is forbidden ({rel})."
    return None


def evaluate(payload: dict[str, object], env: dict[str, str]) -> str | None:
    tool_input = payload.get("tool_input")
    if not isinstance(tool_input, dict):
        return "Blocked (fail closed): missing or non-object tool_input."

    raw_targets = extract_targets(tool_input)
    if not raw_targets:
        return "Blocked (fail closed): unable to determine target file_path."

    project_dir = env.get("ZCODE_PROJECT_DIR") or env.get("CLAUDE_PROJECT_DIR") or ""
    allow_policy = env.get("SOLITON_ALLOW_POLICY_EDIT") == "1"

    content = ""
    for key in ("content", "new_string", "patch"):
        val = tool_input.get(key)
        if isinstance(val, str):
            content += val + "\n"

    for raw in raw_targets:
        rel = normalize_rel(raw, project_dir)
        ext = Path(rel).suffix.lower()

        if ext in FORBIDDEN_EXTS:
            return f"Blocked (ADR-025): shell scripts are forbidden ({rel}). Write Python 3 under tools/scripts/."

        if rel.startswith("build/generated/") or "/build/generated/" in rel:
            return f"Blocked: '{rel}' is generated output — regenerate via xtask/scripts instead of hand-editing."

        if not allow_policy:
            if rel in PROTECTED_EXACT or any(rel.startswith(pref) for pref in PROTECTED_PREFIXES):
                return (
                    f"Blocked (protected policy/harness file): '{rel}' requires owner approval "
                    "(set SOLITON_ALLOW_POLICY_EDIT=1 once approved)."
                )
            if rel.endswith("Cargo.toml") and rel not in UNSAFE_ALLOW_CRATES and UNSAFE_ALLOW_RE.search(content):
                return f"Blocked (unsafe allow-list, ADR-001): '{rel}' may not allow `unsafe_code`."

        if content:
            first_line = content.splitlines()[0] if content.splitlines() else ""
            if SHELL_SHEBANG_RE.match(first_line):
                return f"Blocked (ADR-025): shell shebang forbidden in '{rel}'."
            if ext == ".py":
                err = check_python_content(rel, content)
                if err is not None:
                    return err
            if ext == ".rs" and not allow_policy:
                if ANY_IGNORE_RE.search(content):
                    return (
                        f"Blocked (tests-hold, ADR-020): `#[ignore]` is forbidden in '{rel}' "
                        "without owner approval (SOLITON_ALLOW_POLICY_EDIT=1)."
                    )
                if CFG_ANY_EMPTY_RE.search(content):
                    return f"Blocked (tests-hold, ADR-020): `#[cfg(any())]` disables code/tests in '{rel}'."
                if not any(rel.startswith(p) for p in ("kernel/arch/", "kernel/core/", "kernel/mem/")) and UNSAFE_ALLOW_RE.search(content):
                    return f"Blocked (unsafe allow-list, ADR-001): `#![allow(unsafe_code)]` forbidden in '{rel}'."

    return None


def run_selftest() -> int:
    # Construct negative test payloads without embedding raw banned literals.
    py_shell_true = "import subprocess\nsubprocess.run('ls', " + "shell" + "=True)\n"
    py_from_os = "from os import " + "sys" + "tem\n" + "sys" + "tem('true')\n"
    py_bash_c = "import subprocess\nsubprocess.run(['ba" + "sh', '-c', 'echo hi'], shell=False)\n"
    py_good = "import subprocess\nsubprocess.run(['/usr/bin/true'], shell=False)\n"
    env = {"ZCODE_PROJECT_DIR": "/home/ci/soliton-repo"}

    bad_cases: list[tuple[dict[str, object], str]] = [
        ({"tool_input": {"file_path": "/home/ci/soliton-repo/foo.sh", "content": "echo hi"}}, "ADR-025"),
        ({"tool_input": {"file_path": "/home/ci/soliton-repo/tools/x", "content": "#!/usr/bin/env fish\necho hi"}}, "shebang"),
        ({"tool_input": {"file_path": "/home/ci/soliton-repo/tools/scripts/x.py", "content": py_shell_true}}, "shell=True"),
        ({"tool_input": {"file_path": "/home/ci/soliton-repo/tools/scripts/x.py", "content": py_from_os}}, "os.system"),
        ({"tool_input": {"file_path": "/home/ci/soliton-repo/tools/scripts/x.py", "content": py_bash_c}}, "spawning"),
        ({"tool_input": {"file_path": "/home/ci/soliton-repo/tools/../rust-toolchain.toml", "content": ""}}, "protected"),
        ({"tool_input": {"file_path": "/home/ci/soliton-repo//rust-toolchain.toml", "content": ""}}, "protected"),
        ({"tool_input": {"file_path": "/home/ci/soliton-repo/./rust-toolchain.toml", "content": ""}}, "protected"),
        ({"tool_input": {"file_path": "/home/ci/soliton-repo/.zcode/config.json", "content": "{}"}}, "protected"),
        ({"tool_input": {"file_path": "/home/ci/soliton-repo/.zcode/hooks/guard_edits.py", "content": ""}}, "protected"),
        ({"tool_input": {"file_path": "/home/ci/soliton-repo/Cargo.toml", "content": ""}}, "protected"),
        ({"tool_input": {"file_path": "/home/ci/soliton-repo/ui/render/Cargo.toml", "new_string": 'unsafe_code = "allow"'}}, "unsafe allow-list"),
        ({"tool_input": {"file_path": "/home/ci/soliton-repo/kernel/core/src/lib.rs", "new_string": '#[ignore = "flaky"]\n#[test]'}}, "tests-hold"),
        ({"tool_input": {"file_path": "/home/ci/soliton-repo/kernel/core/src/lib.rs", "new_string": "#[cfg(any())]\n#[test]"}}, "tests-hold"),
        ({"tool_input": {"patch": "*** Begin Patch\n*** Update File: /home/ci/soliton-repo/ok.rs\n*** Update File: /home/ci/soliton-repo/tools/../rust-toolchain.toml\n*** End Patch"}}, "protected"),
        ({"tool_input": {"file_path": "/home/ci/soliton-repo/build/generated/abi.rs", "content": ""}}, "generated"),
        ({"tool_input": {}}, "fail closed"),
    ]
    for payload, expected in bad_cases:
        err = evaluate(payload, env)
        if err is None or expected not in err:
            raise SystemExit(f"SELFTEST FAILED: expected {expected!r} for {payload!r}, got {err!r}")

    good_cases: list[tuple[dict[str, object], dict[str, str]]] = [
        ({"tool_input": {"file_path": "/home/ci/soliton-repo/tools/scripts/ok.py", "content": py_good}}, env),
        ({"tool_input": {"file_path": "/home/ci/soliton-repo/rust-toolchain.toml", "content": ""}}, {**env, "SOLITON_ALLOW_POLICY_EDIT": "1"}),
        ({"tool_input": {"file_path": "/home/ci/soliton-repo-wt/t1/kernel/core/src/lib.rs", "new_string": "#[test]\nfn ok() {}"}}, env),
        ({"tool_input": {"patch": "*** Begin Patch\n*** Update File: /home/ci/soliton-repo/kernel/abi/src/lib.rs\n+@@ -1 +1 @@\n+pub const OK: u8 = 1;\n*** End Patch"}}, env),
    ]
    for payload, e in good_cases:
        err = evaluate(payload, e)
        if err is not None:
            raise SystemExit(f"SELFTEST FAILED: unexpected block {err!r} for {payload!r}")

    print(f"guard_edits selftest: OK ({len(bad_cases)} negative + {len(good_cases)} positive fixtures)")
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
