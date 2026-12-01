#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Python 3.14 stdlib-only workloads for Study 19 dev-scripting benchmarks."""

import json
import os
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parent.parent.parent
TMP_ROOT = Path(tempfile.gettempdir()).resolve()


def resolve_under(raw_path: str, allowed_roots: tuple[Path, ...]) -> Path:
    resolved = Path(raw_path).resolve(strict=True)
    for root in allowed_roots:
        try:
            resolved.relative_to(root)
            return resolved
        except ValueError:
            continue
    raise ValueError(f"path outside allowed roots: {resolved}")


def percentiles(vals: list[float]) -> tuple[float, float, float, float]:
    vals.sort()
    n = len(vals)
    mean = sum(vals) / n
    return mean, vals[n // 2], vals[(n * 95) // 100], vals[(n * 99) // 100]


def main() -> None:
    mode = sys.argv[1] if len(sys.argv) > 1 else "noop"
    if mode == "noop":
        return
    if mode == "subproc":
        n = int(sys.argv[2]) if len(sys.argv) > 2 else 50
        for _ in range(n):
            r = subprocess.run(
                ["/usr/bin/true"],
                shell=False,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                check=True,
            )
            assert r.returncode == 0
    elif mode == "tsv":
        path = resolve_under(sys.argv[2], (TMP_ROOT, REPO_ROOT))
        vals: list[float] = []
        with path.open("r", encoding="utf-8") as fh:
            for line in fh:
                parts = line.split("\t")
                if len(parts) >= 3:
                    vals.append(float(parts[2]))
        mean, p50, p95, p99 = percentiles(vals)
        print(f"{mean:.1f} {p50:.1f} {p95:.1f} {p99:.1f}")
    elif mode == "jsonl":
        path = resolve_under(sys.argv[2], (TMP_ROOT, REPO_ROOT))
        vals = []
        with path.open("r", encoding="utf-8") as fh:
            for line in fh:
                vals.append(float(json.loads(line)["ns"]))
        mean, p50, p95, p99 = percentiles(vals)
        print(f"{mean:.1f} {p50:.1f} {p95:.1f} {p99:.1f}")
    elif mode == "toml":
        root = resolve_under(sys.argv[2], (REPO_ROOT,))
        files: list[Path] = []
        skip = {"target", ".git", "16-bench", "19-bench"}
        for dirpath, dirnames, filenames in os.walk(root):
            dirnames[:] = [d for d in dirnames if d not in skip]
            for fn in filenames:
                if fn.endswith(".toml"):
                    files.append(Path(dirpath) / fn)
        files.sort()
        tables = 0
        for f in files:
            safe_f = resolve_under(str(f), (REPO_ROOT,))
            with safe_f.open("rb") as fh:
                doc = tomllib.load(fh)
            tables += len(doc)
        print(f"{len(files)} {tables}")
    else:
        raise SystemExit(f"unknown mode: {mode}")


if __name__ == "__main__":
    main()
