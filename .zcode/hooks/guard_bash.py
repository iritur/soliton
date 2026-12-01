#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""PreToolUse hook (Bash) for Soliton and its worktrees.

Enforces (fail-closed — exit 2 blocks, exit 0 allows):
  1. Release-gate (ADR-020): blocks `git push`, `git tag`, `git reset --hard` (regardless
     of leading whitespace, env prefixes, global git flags like `-c`/`-C`/`--git-dir`,
     `/usr/bin/git`, multiline, or subshells) unless `SOLITON_ALLOW_RELEASE=1`.
  2. Worktree guard: when `SOLITON_REQUIRE_WORKTREE=1`, blocks `git commit` targeting `main`.
  3. Zero shell scripts (ADR-025): blocks creating/writing/moving `*.sh`/`*.bash`/`*.zsh`/`*.fish`.
  4. Protected policy/harness parity: blocks Bash in-place edits/writes (`sed -i`, `>`, `tee`,
     `cp`, `mv`, `python -c ...`) targeting `.zcode/config.json`, `.zcode/hooks/**`,
     `rust-toolchain.toml`, `tools/toolchain-pins.toml`, `tools/deny.toml`, `tools/no_skip.txt`,
     or `build/generated/**` unless `SOLITON_ALLOW_POLICY_EDIT=1`.
  5. Destructive safety: blocks `rm -rf /`, `rm -fr /`, `rm -r -f /*`, `rm -rf ~`,
     `rm -rf <wt-root>`, and `git worktree remove` unless `SOLITON_ALLOW_WORKTREE_CLEANUP=1`.

Usage:
  python3 -I .zcode/hooks/guard_bash.py            # ZCode PreToolUse JSON on stdin
  python3 -I .zcode/hooks/guard_bash.py --selftest # runs exhaustive negative & positive fixtures
"""

from __future__ import annotations

import json
import os
import re
import shlex
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent.parent
FORBIDDEN_SH_EXT_RE = re.compile(r"\.(?:sh|bash|zsh|ksh|csh|fish)\b", re.IGNORECASE)
PROTECTED_TOKENS = (
    ".zcode/config.json",
    ".zcode/hooks/",
    "rust-toolchain.toml",
    "tools/toolchain-pins.toml",
    "tools/deny.toml",
    "tools/no_skip.txt",
    "build/generated/",
)
GIT_GLOBAL_VALUE_FLAGS = frozenset({"-C", "-c", "--git-dir", "--work-tree", "--namespace", "--config-env"})
SEGMENT_SPLIT_RE = re.compile(r"(?:&&|\|\||[;\n|])")


def _strip_wrappers(tokens: list[str]) -> list[str]:
    i = 0
    while i < len(tokens):
        tok = tokens[i]
        tok_clean = tok.lstrip("(")
        if tok_clean != tok:
            tokens[i] = tok_clean
            tok = tok_clean
        if not tok:
            i += 1
            continue
        if re.match(r"^[A-Za-z_][A-Za-z0-9_]*=", tok):
            i += 1
            continue
        if tok in {"env", "/usr/bin/env", "sudo", "/usr/bin/sudo", "command", "nohup", "time"}:
            i += 1
            while i < len(tokens) and tokens[i].startswith("-"):
                i += 1
            continue
        break
    return tokens[i:]


def _git_subcommand(tokens: list[str]) -> tuple[str | None, str | None, list[str]]:
    if not tokens:
        return None, None, []
    exe = Path(tokens[0]).name
    if exe != "git":
        return None, None, []
    repo_dir: str | None = None
    i = 1
    while i < len(tokens):
        tok = tokens[i]
        if tok in GIT_GLOBAL_VALUE_FLAGS:
            if tok == "-C" and i + 1 < len(tokens):
                repo_dir = tokens[i + 1]
            i += 2
            continue
        if tok.startswith("-"):
            i += 1
            continue
        return repo_dir, tok, tokens[i + 1 :]
    return repo_dir, None, []


def _current_branch(repo_dir: str | None, env: dict[str, str]) -> str | None:
    if env.get("SOLITON_TEST_BRANCH"):
        return env["SOLITON_TEST_BRANCH"]
    base_parent = REPO_ROOT.parent.resolve()
    target = REPO_ROOT
    if repo_dir:
        try:
            cand = Path(repo_dir).resolve(strict=True)
            cand.relative_to(base_parent)
            target = cand
        except (OSError, ValueError):
            return "main"
    res = subprocess.run(
        ["/usr/bin/git", "-C", str(target), "rev-parse", "--abbrev-ref", "HEAD"],
        shell=False,
        capture_output=True,
        text=True,
        check=False,
    )
    return res.stdout.strip() if res.returncode == 0 else None


def _is_catastrophic_rm(tokens: list[str]) -> bool:
    if not tokens or Path(tokens[0]).name != "rm":
        return False
    has_r = False
    has_f = False
    paths: list[str] = []
    for tok in tokens[1:]:
        if tok == "--":
            continue
        if tok.startswith("--"):
            if tok == "--recursive":
                has_r = True
            elif tok == "--force":
                has_f = True
        elif tok.startswith("-") and len(tok) > 1:
            if "r" in tok or "R" in tok:
                has_r = True
            if "f" in tok:
                has_f = True
        else:
            paths.append(tok.rstrip(")"))
    if not (has_r and has_f):
        return False
    for p in paths:
        norm = p.rstrip("/") or "/"
        if norm in {"/", "/*", "~", "$HOME", ".."} or p.startswith("/*") or norm.endswith("soliton-wt"):
            return True
    return False


def _writes_target(seg: str, tokens: list[str], target_pred: object) -> bool:
    for m in re.finditer(r">>\s*(\S+)|>\s*(\S+)", seg):
        dest = (m.group(1) or m.group(2) or "").strip("'\"()")
        if target_pred(dest):  # type: ignore[operator]
            return True
    if not tokens:
        return False
    exe = Path(tokens[0]).name
    if exe in {"tee", "touch", "cp", "mv", "install", "truncate", "dd"}:
        for tok in tokens[1:]:
            if target_pred(tok.strip("'\"()")):  # type: ignore[operator]
                return True
    if exe == "sed" and any(t == "-i" or t.startswith("-i") for t in tokens[1:]):
        for tok in tokens[1:]:
            if target_pred(tok.strip("'\"()")):  # type: ignore[operator]
                return True
    if exe.startswith("python") and ("open(" in seg or "write_text(" in seg or "write_bytes(" in seg):
        if target_pred(seg):  # type: ignore[operator]
            return True
    return False


def evaluate(payload: dict[str, object], env: dict[str, str]) -> str | None:
    tool_input = payload.get("tool_input")
    if not isinstance(tool_input, dict):
        return "Blocked (fail closed): missing or non-object tool_input."

    cmd = tool_input.get("command")
    if not isinstance(cmd, str):
        return "Blocked (fail closed): missing Bash command string."

    allow_release = env.get("SOLITON_ALLOW_RELEASE") == "1"
    allow_policy = env.get("SOLITON_ALLOW_POLICY_EDIT") == "1"
    allow_wt_cleanup = env.get("SOLITON_ALLOW_WORKTREE_CLEANUP") == "1"
    require_wt = env.get("SOLITON_REQUIRE_WORKTREE") == "1"

    if not allow_release and re.search(r"""["']git["']\s*,\s*["'](?:push|tag)["']""", cmd):
        return "Blocked (release-gate, ADR-020): git push/tag via script requires SOLITON_ALLOW_RELEASE=1."

    for raw_seg in SEGMENT_SPLIT_RE.split(cmd):
        seg = raw_seg.strip()
        if not seg:
            continue
        try:
            tokens = _strip_wrappers(shlex.split(seg, comments=False))
        except ValueError:
            tokens = _strip_wrappers(seg.split())

        if _is_catastrophic_rm(tokens):
            return "Blocked: catastrophic recursive delete target."

        if _writes_target(seg, tokens, lambda s: bool(FORBIDDEN_SH_EXT_RE.search(s))):
            return "Blocked (ADR-025): creating or writing shell scripts via Bash is forbidden. Use Python 3."

        if not allow_policy and _writes_target(seg, tokens, lambda s: any(p in s for p in PROTECTED_TOKENS)):
            return (
                "Blocked (protected policy/harness path): editing policy/hook/generated files via Bash "
                "requires SOLITON_ALLOW_POLICY_EDIT=1."
            )

        repo_dir, sub, rest = _git_subcommand(tokens)
        if sub is not None:
            if not allow_release:
                if sub in {"push", "tag"}:
                    return f"Blocked (release-gate, ADR-020): `git {sub}` requires owner approval (SOLITON_ALLOW_RELEASE=1)."
                if sub == "reset" and any(t == "--hard" for t in rest):
                    return "Blocked (release-gate, ADR-020): `git reset --hard` requires owner approval (SOLITON_ALLOW_RELEASE=1)."
            if sub == "worktree" and rest and rest[0] == "remove" and not allow_wt_cleanup:
                return (
                    "Blocked (parallel worktree safety): `git worktree remove` requires "
                    "SOLITON_ALLOW_WORKTREE_CLEANUP=1 so sibling agent worktrees are never clobbered."
                )
            if sub == "commit" and require_wt:
                branch = _current_branch(repo_dir, env)
                if branch in {"main", "master"}:
                    return (
                        f"Blocked (worktree guard): `SOLITON_REQUIRE_WORKTREE=1` forbids committing directly on `{branch}`. "
                        "Use a task worktree under `soliton-wt/<task-id>`."
                    )

    return None


def run_selftest() -> int:
    py_open_pin = "python3 -I -c \"" + "op" + "en('rust-toolchain.toml','w').write('')\""
    bad_cases: list[tuple[dict[str, object], dict[str, str], str]] = [
        ({"tool_input": {"command": "git push origin main"}}, {}, "release-gate"),
        ({"tool_input": {"command": "   git push origin main"}}, {}, "release-gate"),
        ({"tool_input": {"command": "FOO=1 git push origin main"}}, {}, "release-gate"),
        ({"tool_input": {"command": "git -c user.name=a push origin main"}}, {}, "release-gate"),
        ({"tool_input": {"command": "/usr/bin/git push origin main"}}, {}, "release-gate"),
        ({"tool_input": {"command": "echo hi\ngit push origin main"}}, {}, "release-gate"),
        ({"tool_input": {"command": "(git push origin main)"}}, {}, "release-gate"),
        ({"tool_input": {"command": "git reset -q --hard HEAD~1"}}, {}, "release-gate"),
        ({"tool_input": {"command": "git -C /home/dimmus/soliton tag v0.1"}}, {}, "release-gate"),
        ({"tool_input": {"command": "python3 -I -c 'import subprocess; subprocess.run([\"git\",\"push\"])'"}}, {}, "release-gate"),
        ({"tool_input": {"command": "git commit -m 'direct'"}}, {"SOLITON_REQUIRE_WORKTREE": "1", "SOLITON_TEST_BRANCH": "main"}, "worktree guard"),
        ({"tool_input": {"command": "printf 'hi' > tools/run.sh"}}, {}, "ADR-025"),
        ({"tool_input": {"command": "mv foo.txt foo.sh"}}, {}, "ADR-025"),
        ({"tool_input": {"command": "sed -i 's/true/false/' .zcode/config.json"}}, {}, "protected"),
        ({"tool_input": {"command": py_open_pin}}, {}, "protected"),
        ({"tool_input": {"command": "rm -fr /"}}, {}, "catastrophic"),
        ({"tool_input": {"command": "rm -r -f /*"}}, {}, "catastrophic"),
        ({"tool_input": {"command": "rm -rf /home/dimmus/soliton-wt"}}, {}, "catastrophic"),
        ({"tool_input": {"command": "git worktree remove --force /home/dimmus/soliton-wt/other"}}, {}, "worktree safety"),
        ({"tool_input": {}}, {}, "fail closed"),
    ]
    for payload, env, expected in bad_cases:
        err = evaluate(payload, env)
        if err is None or expected not in err:
            raise SystemExit(f"SELFTEST FAILED: expected {expected!r} for {payload!r}, got {err!r}")

    good_cases: list[tuple[dict[str, object], dict[str, str]]] = [
        ({"tool_input": {"command": "cargo nextest run --workspace"}}, {}),
        ({"tool_input": {"command": "git commit -m 'feat(abi): add SolError'"}}, {"SOLITON_REQUIRE_WORKTREE": "1", "SOLITON_TEST_BRANCH": "zcode/task/t1"}),
        ({"tool_input": {"command": "git push origin main"}}, {"SOLITON_ALLOW_RELEASE": "1"}),
        ({"tool_input": {"command": "git worktree remove /home/dimmus/soliton-wt/done"}}, {"SOLITON_ALLOW_WORKTREE_CLEANUP": "1"}),
    ]
    for payload, env in good_cases:
        err = evaluate(payload, env)
        if err is not None:
            raise SystemExit(f"SELFTEST FAILED: unexpected block {err!r} for {payload!r}")

    print(f"guard_bash selftest: OK ({len(bad_cases)} negative + {len(good_cases)} positive fixtures)")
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
