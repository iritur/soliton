#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Policy lint enforcing ADR-025: zero shell scripts and zero shell-out calls in Python.

Usage:
  python3 -I tools/scripts/lint_no_shell.py            # check the Soliton repository
  python3 -I tools/scripts/lint_no_shell.py --selftest # prove negative fixtures fail, then check repo

Exit code: 0 on pass, 1 on any policy violation or broken negative fixture.
"""

import ast
import os
import sys
import tempfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent.parent
FORBIDDEN_SUFFIXES = frozenset({".sh", ".bash", ".zsh", ".ksh", ".csh", ".fish"})
SHELL_SHEBANG_TOKENS = ("/sh", "/bash", "/zsh", "/dash", "/ash", " sh", " bash", " zsh")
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
        if not isinstance(node, ast.Call):
            continue
        func = node.func
        # Flag os.system(...) and os.popen(...)
        if (
            isinstance(func, ast.Attribute)
            and isinstance(func.value, ast.Name)
            and func.value.id == "os"
            and func.attr in {"system", "popen"}
        ):
            violations.append(f"{path}:{node.lineno}: forbidden os.{func.attr}() call (ADR-025)")
        # Flag shell=True in subprocess calls
        for kw in node.keywords:
            if kw.arg == "shell" and isinstance(kw.value, ast.Constant) and kw.value.value is True:
                violations.append(f"{path}:{node.lineno}: forbidden shell=True argument (ADR-025)")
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
    fixtures: list[tuple[str, str, str]] = [
        ("bad_ext.sh", "echo hello\n", "forbidden shell script extension"),
        ("bad_shebang", "#!/usr/bin/env bash\necho hi\n", "forbidden shell shebang"),
        ("bad_shell_true.py", "import subprocess\nsubprocess.run('ls', shell=True)\n", "shell=True"),
        ("bad_os_system.py", "import os\nos.system('true')\n", "os.system"),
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
        print("lint_no_shell: selftest negative + positive fixtures OK")

    violations = scan_tree(REPO_ROOT)
    if violations:
        for v in violations:
            print(f"ERROR: {v}", file=sys.stderr)
        return 1

    print(f"lint_no_shell: OK (0 violations in {REPO_ROOT})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
