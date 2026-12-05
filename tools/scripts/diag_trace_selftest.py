#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""TEMP CI diagnostic (2026-12-05): run run.py --selftest with per-dialog key counters.

The runner consumes all 14 scripted keys yet ends spinning in the picker —
the per-dialog distribution differs from local. This wrapper logs every
menu/confirm/form/viewer entry+exit with the keys left, so the red log names
the dialog that eats differently. Delete together with the ci.yml diag step.
"""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.argv = ["run.py", "--selftest"]

import run as R


def wrap(name: str) -> None:
    orig = getattr(R, name)

    def w(cv, *a, **k):  # type: ignore[no-untyped-def]
        before = len(getattr(cv, "_events", []))
        r = orig(cv, *a, **k)
        print(f"DIALOG {name} {before} -> {r!r} left {len(getattr(cv, '_events', []))}", flush=True)
        return r

    setattr(R, name, w)


for _n in ("menu", "confirm", "form", "viewer"):
    wrap(_n)

print("RC", R.run_selftest(), flush=True)
