#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Policy lint enforcing ADR-025: zero shell scripts and zero shell-out calls in Python.

Checks:
  - No *.sh / *.bash / *.zsh / *.ksh / *.csh / *.fish files anywhere in the repo.
  - No shell shebangs (`#!/bin/sh`, `#!/usr/bin/env bash`, `#!/usr/bin/env fish`, ...).
  - No `shell=True`, `os.system`, `os.popen`, `from os import system|popen`, or
    `subprocess.*(["sh"|"bash"|"zsh"|"fish", "-c", ...])` in Python files.

Usage:
  python3 -I tools/scripts/lint_no_shell.py            # check the Soliton repository
  python3 -I tools/scripts/lint_no_shell.py --selftest # prove negative fixtures fail, then check repo
"""

from __future__ import annotations

import ast
import os
import sys
import tempfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent.parent
FORBIDDEN_SUFFIXES = frozenset({".sh", ".bash", ".zsh", ".ksh", ".csh", ".fish"})
SHELL_SHEBANG_TOKENS = ("/sh", "/bash", "/zsh", "/dash", "/ash", "/fish", " sh", " bash", " zsh", " fish")
SHELL_BINS = frozenset({"sh", "bash", "zsh", "dash", "ash", "ksh", "csh", "fish", "/bin/sh", "/bin/bash", "/usr/bin/sh", "/usr/bin/bash", "/usr/bin/zsh", "/usr/bin/fish"})
SKIP_DIRS = frozenset({".git", "target", "build", "__pycache__", ".venv", "node_modules"})


def is_shell_shebang(first_line: bytes) -> bool:
    if not first_line.startswith(b"#!"):
        return False
    text = first_line.decode("utf-8", errors="ignore").strip()
    return any(text.endswith(tok) or f"{tok} " in text for tok in SHELL_SHEBANG_TOKENS)


def check_python_ast(path: Path, source: str) -> list[str]:
    violations: list[str] = []
    try:
        tree = ast.parse(source, filename=str(path))
    except SyntaxError as exc:
        violations.append(f"{path}:{exc.lineno}: Python syntax error: {exc.msg}")
        return violations

    for node in ast.walk(tree):
        if isinstance(node, ast.ImportFrom) and node.module == "os":
            for alias in node.names:
                if alias.name in {"system", "popen"}:
                    violations.append(f"{path}:{node.lineno}: forbidden `from os import {alias.name}` (ADR-025)")
        if not isinstance(node, ast.Call):
            continue
        func = node.func
        if (
            isinstance(func, ast.Attribute)
            and isinstance(func.value, ast.Name)
            and func.value.id == "os"
            and func.attr in {"system", "popen"}
        ):
            violations.append(f"{path}:{node.lineno}: forbidden os.{func.attr}() call (ADR-025)")
        for kw in node.keywords:
            if kw.arg == "shell" and isinstance(kw.value, ast.Constant) and kw.value.value is True:
                violations.append(f"{path}:{node.lineno}: forbidden shell=True argument (ADR-025)")
        if node.args and isinstance(node.args[0], (ast.List, ast.Tuple)):
            elts = node.args[0].elts
            if len(elts) >= 2 and isinstance(elts[0], ast.Constant) and isinstance(elts[0].value, str):
                first = elts[0].value
                second = elts[1].value if isinstance(elts[1], ast.Constant) and isinstance(elts[1].value, str) else ""
                if first in SHELL_BINS and second == "-c":
                    violations.append(f"{path}:{node.lineno}: forbidden shell invocation `{first} -c` (ADR-025)")
    return violations


def scan_tree(root: Path) -> list[str]:
    root = root.resolve(strict=True)
    violations: list[str] = []
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIRS)
        base = Path(dirpath)
        for name in sorted(filenames):
            path = (base / name).resolve()
            try:
                rel = path.relative_to(root)
            except ValueError:
                continue

            if path.suffix.lower() in FORBIDDEN_SUFFIXES:
                violations.append(f"{rel}: forbidden shell script extension '{path.suffix}' (ADR-025)")
                continue

            try:
                with path.open("rb") as fh:
                    head = fh.readline(256)
            except OSError:
                continue

            if is_shell_shebang(head):
                violations.append(f"{rel}: forbidden shell shebang (ADR-025)")
                continue

            if path.suffix == ".py":
                try:
                    source = path.read_text(encoding="utf-8")
                except (OSError, UnicodeDecodeError) as exc:
                    violations.append(f"{rel}: unreadable Python file: {exc}")
                    continue
                for err in check_python_ast(rel, source):
                    violations.append(err)

    return violations


def run_selftest() -> None:
    """Every Soliton policy lint must fail on its negative fixtures (ADR-020)."""
    py_shell_true = "import subprocess\nsubprocess.run('ls', " + "shell" + "=True)\n"
    py_os_sys = "import os\nos." + "sys" + "tem('true')\n"
    py_from_os = "from os import " + "sys" + "tem\n" + "sys" + "tem('true')\n"
    py_bash_c = "import subprocess\nsubprocess.run(['ba" + "sh', '-c', 'echo hi'], shell=False)\n"
    fixtures: list[tuple[str, str, str]] = [
        ("bad_ext.sh", "echo hello\n", "forbidden shell script extension"),
        ("bad_shebang", "#!/usr/bin/env bash\necho hi\n", "forbidden shell shebang"),
        ("bad_fish", "#!/usr/bin/env fish\necho hi\n", "forbidden shell shebang"),
        ("bad_shell_true.py", py_shell_true, "shell=True"),
        ("bad_os_system.py", py_os_sys, "os.system"),
        ("bad_from_os.py", py_from_os, "from os import system"),
        ("bad_bash_c.py", py_bash_c, "bash -c"),
    ]
    for filename, content, expected in fixtures:
        with tempfile.TemporaryDirectory(prefix="soliton-lint-fixture-") as td:
            td_path = Path(td).resolve()
            (td_path / filename).write_text(content, encoding="utf-8")
            hits = scan_tree(td_path)
            if not any(expected in h for h in hits):
                raise SystemExit(
                    f"SELFTEST FAILED: fixture {filename!r} did not trigger {expected!r}; got {hits!r}"
                )

    with tempfile.TemporaryDirectory(prefix="soliton-lint-good-") as td:
        td_path = Path(td).resolve()
        (td_path / "good.py").write_text(
            "#!/usr/bin/env python3\nimport subprocess\nsubprocess.run(['/usr/bin/true'], shell=False)\n",
            encoding="utf-8",
        )
        hits = scan_tree(td_path)
        if hits:
            raise SystemExit(f"SELFTEST FAILED: clean fixture triggered unexpected hits: {hits!r}")


def main() -> int:
    selftest = "--selftest" in sys.argv[1:]
    if selftest:
        run_selftest()
        print("lint_no_shell: selftest 7 negative + 1 positive fixtures OK")

    violations = scan_tree(REPO_ROOT)
    if violations:
        for v in violations:
            print(f"ERROR: {v}", file=sys.stderr)
        return 1

    print(f"lint_no_shell: OK (0 violations in {REPO_ROOT})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
