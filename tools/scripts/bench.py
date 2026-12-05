#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Soliton dual Linux baseline runner, deterministic count gate, and claims comparator.

Implements M0.2 (`docs/plan/21-roadmap.md`, ADR-019, ADR-022, ADR-024, ADR-025):
  - `--baseline linux --config default|feature-matched|both [--out tools/bench/baselines]`
    Captures host Linux `linux-default` and `linux-feature-matched` claim suites with
    full quantile distributions (min/p50/p95/p99/max/mean), machine identity, tuning
    metadata (applied non-root parity knobs + read-only kernel sysctl snapshot), and
    prints the `docs/plan/16-principles-and-requirements.md` §5 baseline table.
  - `--count-gate`
    Runs deterministic instruction-count gating via `valgrind --tool=callgrind` and
    heap-allocation gating via `valgrind --tool=dhat` on `soliton-bench det-workload`,
    plus pure-Rust deterministic op/byte count assertions.
  - `--compare <base.toml> <cand.toml>`
    Computes ratio-to-Linux (P14) and refuses cross-machine `wall_time` comparisons
    while permitting cross-machine deterministic `count` comparisons (ADR-019).
  - `--selftest`
    Verifies quantile math, cross-machine wall-clock rejection, cross-machine count
    acceptance, TOML round-trip serialization, parsers, and table rendering.

Zero third-party Python dependencies, zero `asyncio`, zero shell invocations.
"""

from __future__ import annotations

import argparse
import contextlib
import json
import math
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import tomllib
from collections.abc import Callable, Generator, Sequence
from dataclasses import dataclass, field
from datetime import UTC, datetime
from functools import partial
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))

from tui import (
    A_DIM,
    A_ERR,
    A_KEY,
    A_NORMAL,
    A_OK,
    A_WARN,
    App,
    Choice,
    Field,
    Preset,
    Step,
    StepResult,
    c,
    confirm,
    form,
    multiselect,
    render_table,
    run_steps_live,
    table,
)
from tui.cli import add_common_flags, dump_json, py_argv, rel

REPO_ROOT = Path(__file__).resolve().parent.parent.parent
DEFAULT_OUT_DIR = REPO_ROOT / "tools" / "bench" / "baselines"
BENCH_BIN_REL = Path("target") / "release" / "soliton-bench"
SCRATCH_DIR_REL = Path("target") / "bench-tmp"
DEFAULT_MICRO_SAMPLES = 64
CLAIM_SCHEMA_VERSION = 1
VALID_PROFILES = frozenset(
    {"linux-default", "linux-feature-matched", "soliton", "count", "boot", "footprint", "render"}
)
VALID_METRIC_KINDS = frozenset({"wall_time", "count"})
VALID_DIRECTIONS = frozenset({"lower", "higher"})
VALID_STATUSES = frozenset({"ok", "not_run"})

# Deterministic count-gate bounds for `soliton-bench det-workload --iters 4096`.
# Instruction count (~1.003M Ir via callgrind) and real heap allocations (~260
# blocks / ~37 KiB under `run_det_workload`, 0 blocks in `run_ring_hot_loop`
# via valgrind DHAT) allow minor compiler/libc variance across hosts while
# catching algorithmic and allocation regressions.
DET_WORKLOAD_ITERS = 4096
DET_EXPECTED_RING_TRANSFERS = 4096
DET_EXPECTED_OPS = 9217
DET_MAX_RING_HOT_LOOP_ALLOC_BLOCKS = 0
DET_MAX_WORKLOAD_ALLOC_BLOCKS = 320
DET_MAX_WORKLOAD_ALLOC_BYTES = 48_000
DET_MAX_TOTAL_ALLOC_BLOCKS = 350
DET_MIN_BYTES_PROCESSED = 40_000
DET_MAX_CALLGRIND_IR = 2_500_000
DET_WORKLOAD_SYMBOL = "soliton_bench::det_workload::run_det_workload"
DET_RING_HOT_LOOP_SYMBOL = "soliton_bench::det_workload::run_ring_hot_loop"

CALLGRIND_SUMMARY_RE = re.compile(r"^summary:\s*(\d+)\s*$", re.MULTILINE)


@dataclass(frozen=True)
class DhatAllocSummary:
    """Real heap allocation counts parsed from `valgrind --tool=dhat` JSON."""

    total_blocks: int
    total_bytes: int
    workload_blocks: int
    workload_bytes: int
    ring_hot_loop_blocks: int
    ring_hot_loop_bytes: int


class CrossMachineWallClockError(ValueError):
    """Raised on ADR-019 violation: comparing wall-clock claims across different machines."""


@dataclass(frozen=True)
class MachineIdentity:
    hostname: str
    cpu_model: str
    logical_cores: int
    physical_cores: int
    ram_mib: int
    kernel: str
    os: str
    arch: str

    def short_id(self) -> str:
        return (
            f"{self.hostname} ({self.cpu_model}, {self.physical_cores}c/{self.logical_cores}t, "
            f"{self.ram_mib} MiB, {self.kernel}, {self.os}/{self.arch})"
        )


@dataclass(frozen=True)
class TuningMetadata:
    cpu_affinity: str
    process_priority: str
    io_mode: str
    net_mode: str
    perf_event_paranoid: str
    cpu_governor: str
    mitigations: str
    transparent_hugepage: str
    extra_sysctls: dict[str, str] = field(default_factory=dict)


@dataclass(frozen=True)
class Distribution:
    samples: int
    min: float
    p50: float
    p95: float
    p99: float
    max: float
    mean: float
    unit: str


@dataclass(frozen=True)
class ClaimEntry:
    id: str
    workload: str
    budget_ref: str
    metric_kind: str  # "wall_time" | "count"
    direction: str  # "lower" | "higher"
    status: str  # "ok" | "not_run"
    reason: str
    distribution: Distribution
    reproduce: str


@dataclass(frozen=True)
class ClaimSuite:
    schema_version: int
    captured_utc: str
    git_commit: str
    profile: str  # "linux-default" | "linux-feature-matched" | "soliton"
    machine: MachineIdentity
    tuning: TuningMetadata
    reproduce: str
    claims: list[ClaimEntry]


@dataclass(frozen=True)
class CompareRow:
    id: str
    workload: str
    metric_kind: str
    direction: str
    unit: str
    base_p50: float
    cand_p50: float
    ratio_p50: float
    base_p95: float
    cand_p95: float
    ratio_p95: float
    base_p99: float
    cand_p99: float
    ratio_p99: float
    base_mean: float
    cand_mean: float
    ratio_mean: float


# ---------- Quantiles & Distributions ----------


def percentile_sorted(sorted_vals: Sequence[float], pct: float) -> float:
    """Linearly interpolated percentile matching Rust `soliton_bench::stats::percentile_sorted`."""
    if not sorted_vals:
        raise ValueError("cannot compute percentile of empty sequence")
    clamped = max(0.0, min(100.0, pct))
    if len(sorted_vals) == 1:
        return float(sorted_vals[0])
    rank = (clamped / 100.0) * (len(sorted_vals) - 1)
    lo = math.floor(rank)
    hi = math.ceil(rank)
    frac = rank - lo
    return float(sorted_vals[lo] + frac * (sorted_vals[hi] - sorted_vals[lo]))


def compute_distribution(samples: Sequence[float], unit: str) -> Distribution:
    """Compute min/p50/p95/p99/max/mean from non-empty finite float samples."""
    if not samples:
        raise ValueError("cannot compute distribution from empty samples")
    clean: list[float] = []
    for idx, val in enumerate(samples):
        fval = float(val)
        if not math.isfinite(fval):
            raise ValueError(f"non-finite sample at index {idx}: {val!r}")
        clean.append(fval)
    clean.sort()
    return Distribution(
        samples=len(clean),
        min=clean[0],
        p50=percentile_sorted(clean, 50.0),
        p95=percentile_sorted(clean, 95.0),
        p99=percentile_sorted(clean, 99.0),
        max=clean[-1],
        mean=sum(clean) / len(clean),
        unit=unit,
    )


def zero_distribution(unit: str) -> Distribution:
    return Distribution(samples=0, min=0.0, p50=0.0, p95=0.0, p99=0.0, max=0.0, mean=0.0, unit=unit)


# ---------- TOML Serialization & Parsing (ADR-022) ----------


def _toml_quote(text: str) -> str:
    escaped = (
        text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\r", "\\r").replace("\t", "\\t")
    )
    return f'"{escaped}"'


def _toml_float(val: float) -> str:
    if not math.isfinite(val):
        return "0.0"
    norm = 0.0 if val == 0.0 else float(val)
    rendered = repr(norm)
    if "." not in rendered and "e" not in rendered and "E" not in rendered:
        rendered += ".0"
    return rendered


def suite_to_toml(suite: ClaimSuite) -> str:
    """Serialize `ClaimSuite` into canonical TOML compatible with `soliton-bench` and `tomllib`."""
    lines: list[str] = [
        "# Soliton benchmark claims file (ADR-019, ADR-022)",
        f"schema_version = {suite.schema_version}",
        f"captured_utc = {_toml_quote(suite.captured_utc)}",
        f"git_commit = {_toml_quote(suite.git_commit)}",
        f"profile = {_toml_quote(suite.profile)}",
        f"reproduce = {_toml_quote(suite.reproduce)}",
        "",
        "[machine]",
        f"hostname = {_toml_quote(suite.machine.hostname)}",
        f"cpu_model = {_toml_quote(suite.machine.cpu_model)}",
        f"logical_cores = {suite.machine.logical_cores}",
        f"physical_cores = {suite.machine.physical_cores}",
        f"ram_mib = {suite.machine.ram_mib}",
        f"kernel = {_toml_quote(suite.machine.kernel)}",
        f"os = {_toml_quote(suite.machine.os)}",
        f"arch = {_toml_quote(suite.machine.arch)}",
        "",
        "[tuning]",
        f"cpu_affinity = {_toml_quote(suite.tuning.cpu_affinity)}",
        f"process_priority = {_toml_quote(suite.tuning.process_priority)}",
        f"io_mode = {_toml_quote(suite.tuning.io_mode)}",
        f"net_mode = {_toml_quote(suite.tuning.net_mode)}",
        f"perf_event_paranoid = {_toml_quote(suite.tuning.perf_event_paranoid)}",
        f"cpu_governor = {_toml_quote(suite.tuning.cpu_governor)}",
        f"mitigations = {_toml_quote(suite.tuning.mitigations)}",
        f"transparent_hugepage = {_toml_quote(suite.tuning.transparent_hugepage)}",
        "",
        "[tuning.extra_sysctls]",
    ]
    for key in sorted(suite.tuning.extra_sysctls):
        lines.append(f"{_toml_quote(key)} = {_toml_quote(suite.tuning.extra_sysctls[key])}")

    for claim in suite.claims:
        dist = claim.distribution
        lines.extend(
            [
                "",
                "[[claims]]",
                f"id = {_toml_quote(claim.id)}",
                f"workload = {_toml_quote(claim.workload)}",
                f"budget_ref = {_toml_quote(claim.budget_ref)}",
                f"metric_kind = {_toml_quote(claim.metric_kind)}",
                f"direction = {_toml_quote(claim.direction)}",
                f"status = {_toml_quote(claim.status)}",
                f"reason = {_toml_quote(claim.reason)}",
                f"reproduce = {_toml_quote(claim.reproduce)}",
                f"samples = {dist.samples}",
                f"min = {_toml_float(dist.min)}",
                f"p50 = {_toml_float(dist.p50)}",
                f"p95 = {_toml_float(dist.p95)}",
                f"p99 = {_toml_float(dist.p99)}",
                f"max = {_toml_float(dist.max)}",
                f"mean = {_toml_float(dist.mean)}",
                f"unit = {_toml_quote(dist.unit)}",
            ]
        )
    return "\n".join(lines) + "\n"


def validate_suite(suite: ClaimSuite) -> None:
    """Validate claim suite schema, closed enums, finite floats, and unique claim IDs."""
    if suite.schema_version != CLAIM_SCHEMA_VERSION:
        raise ValueError(f"unsupported schema_version {suite.schema_version} (expected {CLAIM_SCHEMA_VERSION})")
    if suite.profile not in VALID_PROFILES:
        raise ValueError(f"unknown baseline profile `{suite.profile}` (expected {'|'.join(sorted(VALID_PROFILES))})")
    if not suite.machine.cpu_model.strip() or suite.machine.logical_cores < 1:
        raise ValueError("machine identity must include non-empty cpu_model and logical_cores >= 1")
    if not suite.reproduce.strip():
        raise ValueError("claim suite missing top-level reproduce command (ADR-019)")

    seen_ids: set[str] = set()
    for claim in suite.claims:
        if not claim.id.strip() or not claim.workload.strip():
            raise ValueError("claim entry missing non-empty id or workload")
        if claim.id in seen_ids:
            raise ValueError(f"duplicate claim id `{claim.id}` in claim suite")
        seen_ids.add(claim.id)
        if claim.metric_kind not in VALID_METRIC_KINDS:
            raise ValueError(
                f"unknown metric_kind `{claim.metric_kind}` for `{claim.id}` "
                f"(expected {'|'.join(sorted(VALID_METRIC_KINDS))})"
            )
        if claim.direction not in VALID_DIRECTIONS:
            raise ValueError(
                f"unknown direction `{claim.direction}` for `{claim.id}` "
                f"(expected {'|'.join(sorted(VALID_DIRECTIONS))})"
            )
        if claim.status not in VALID_STATUSES:
            raise ValueError(
                f"unknown status `{claim.status}` for `{claim.id}` (expected {'|'.join(sorted(VALID_STATUSES))})"
            )
        if not claim.reproduce.strip():
            raise ValueError(f"claim `{claim.id}` missing reproduce command (ADR-019)")
        dist = claim.distribution
        if dist.samples < 0:
            raise ValueError(f"claim `{claim.id}` has negative samples={dist.samples}")
        for field_name, val in (
            ("min", dist.min),
            ("p50", dist.p50),
            ("p95", dist.p95),
            ("p99", dist.p99),
            ("max", dist.max),
            ("mean", dist.mean),
        ):
            if not math.isfinite(val):
                raise ValueError(f"claim `{claim.id}` has non-finite `{field_name}`={val!r}")
        if claim.status == "ok" and dist.samples == 0:
            raise ValueError(f"claim `{claim.id}` marked ok but has samples = 0 (ADR-019 requires distribution)")
        if claim.status == "not_run" and not claim.reason.strip():
            raise ValueError(f"claim `{claim.id}` marked not_run without an explicit reason")


def _req_str(mapping: dict[str, Any], key: str, ctx: str) -> str:
    if key not in mapping:
        raise ValueError(f"missing `{key}` in {ctx}")
    val = mapping[key]
    if not isinstance(val, str):
        raise TypeError(f"expected string for `{key}` in {ctx}, got {type(val).__name__}")
    return val


def _req_int(mapping: dict[str, Any], key: str, ctx: str) -> int:
    if key not in mapping:
        raise ValueError(f"missing `{key}` in {ctx}")
    val = mapping[key]
    if isinstance(val, bool) or not isinstance(val, int):
        raise TypeError(f"expected integer for `{key}` in {ctx}, got {type(val).__name__}")
    return val


def _req_float(mapping: dict[str, Any], key: str, ctx: str) -> float:
    if key not in mapping:
        raise ValueError(f"missing `{key}` in {ctx}")
    val = mapping[key]
    if isinstance(val, bool) or not isinstance(val, (int, float)):
        raise TypeError(f"expected number for `{key}` in {ctx}, got {type(val).__name__}")
    fval = float(val)
    if not math.isfinite(fval):
        raise ValueError(f"non-finite float `{key}`={val!r} in {ctx}")
    return fval


def suite_from_toml(text: str) -> ClaimSuite:
    """Parse and strictly validate canonical claim TOML via stdlib `tomllib`."""
    raw = tomllib.loads(text)
    m = raw.get("machine")
    t = raw.get("tuning")
    if not isinstance(m, dict):
        raise TypeError("missing or invalid `[machine]` table")
    if not isinstance(t, dict):
        raise TypeError("missing or invalid `[tuning]` table")
    machine = MachineIdentity(
        hostname=_req_str(m, "hostname", "[machine]"),
        cpu_model=_req_str(m, "cpu_model", "[machine]"),
        logical_cores=_req_int(m, "logical_cores", "[machine]"),
        physical_cores=_req_int(m, "physical_cores", "[machine]"),
        ram_mib=_req_int(m, "ram_mib", "[machine]"),
        kernel=_req_str(m, "kernel", "[machine]"),
        os=_req_str(m, "os", "[machine]"),
        arch=_req_str(m, "arch", "[machine]"),
    )
    extra_raw = t.get("extra_sysctls", {})
    if not isinstance(extra_raw, dict):
        raise TypeError("invalid `[tuning.extra_sysctls]` table")
    extra_sysctls: dict[str, str] = {}
    for k, v in extra_raw.items():
        if not isinstance(v, str):
            raise TypeError(f"expected string for extra_sysctls[{k!r}]")
        extra_sysctls[str(k)] = v
    tuning = TuningMetadata(
        cpu_affinity=_req_str(t, "cpu_affinity", "[tuning]"),
        process_priority=_req_str(t, "process_priority", "[tuning]"),
        io_mode=_req_str(t, "io_mode", "[tuning]"),
        net_mode=_req_str(t, "net_mode", "[tuning]"),
        perf_event_paranoid=_req_str(t, "perf_event_paranoid", "[tuning]"),
        cpu_governor=_req_str(t, "cpu_governor", "[tuning]"),
        mitigations=_req_str(t, "mitigations", "[tuning]"),
        transparent_hugepage=_req_str(t, "transparent_hugepage", "[tuning]"),
        extra_sysctls=extra_sysctls,
    )
    raw_claims = raw.get("claims", [])
    if not isinstance(raw_claims, list):
        raise TypeError("invalid `[[claims]]` array")
    claims: list[ClaimEntry] = []
    for idx, rc in enumerate(raw_claims):
        ctx = f"[[claims]][{idx}]"
        if not isinstance(rc, dict):
            raise TypeError(f"{ctx} must be a table")
        claims.append(
            ClaimEntry(
                id=_req_str(rc, "id", ctx),
                workload=_req_str(rc, "workload", ctx),
                budget_ref=_req_str(rc, "budget_ref", ctx),
                metric_kind=_req_str(rc, "metric_kind", ctx),
                direction=_req_str(rc, "direction", ctx),
                status=_req_str(rc, "status", ctx),
                reason=_req_str(rc, "reason", ctx),
                reproduce=_req_str(rc, "reproduce", ctx),
                distribution=Distribution(
                    samples=_req_int(rc, "samples", ctx),
                    min=_req_float(rc, "min", ctx),
                    p50=_req_float(rc, "p50", ctx),
                    p95=_req_float(rc, "p95", ctx),
                    p99=_req_float(rc, "p99", ctx),
                    max=_req_float(rc, "max", ctx),
                    mean=_req_float(rc, "mean", ctx),
                    unit=_req_str(rc, "unit", ctx),
                ),
            )
        )
    suite = ClaimSuite(
        schema_version=_req_int(raw, "schema_version", "root"),
        captured_utc=_req_str(raw, "captured_utc", "root"),
        git_commit=_req_str(raw, "git_commit", "root"),
        profile=_req_str(raw, "profile", "root"),
        machine=machine,
        tuning=tuning,
        reproduce=_req_str(raw, "reproduce", "root"),
        claims=claims,
    )
    validate_suite(suite)
    return suite


def _safe_ratio(cand: float, base: float) -> float:
    if base == 0.0:
        return 1.0 if cand == 0.0 else math.inf
    return cand / base


def compare_suites(base: ClaimSuite, cand: ClaimSuite) -> list[CompareRow]:
    """Compare matched `ok` claims across two suites, enforcing ADR-019 machine identity checks."""
    validate_suite(base)
    validate_suite(cand)
    cand_by_id = {c.id: c for c in cand.claims}
    rows: list[CompareRow] = []
    for b in base.claims:
        if b.status != "ok":
            continue
        c = cand_by_id.get(b.id)
        if c is None or c.status != "ok":
            continue
        if b.metric_kind != c.metric_kind:
            raise ValueError(
                f"metric_kind mismatch for `{b.id}`: baseline={b.metric_kind} vs candidate={c.metric_kind}"
            )
        if b.direction != c.direction:
            raise ValueError(f"direction mismatch for `{b.id}`: baseline={b.direction} vs candidate={c.direction}")
        # ADR-019 (fail-closed): only deterministic `count` claims may compare across
        # different machines; any other kind (`wall_time`) requires identical machine identity.
        if b.metric_kind != "count" and base.machine != cand.machine:
            raise CrossMachineWallClockError(
                f"ADR-019 violation: refused cross-machine wall_time comparison for `{b.id}` "
                f"(baseline={base.machine.short_id()} vs candidate={cand.machine.short_id()}); "
                "wall-clock times gate only on the same machine, while deterministic counts gate anywhere"
            )
        if b.distribution.unit != c.distribution.unit:
            raise ValueError(
                f"unit mismatch for `{b.id}`: baseline={b.distribution.unit!r} vs candidate={c.distribution.unit!r}"
            )
        rows.append(
            CompareRow(
                id=b.id,
                workload=b.workload,
                metric_kind=b.metric_kind,
                direction=b.direction,
                unit=b.distribution.unit,
                base_p50=b.distribution.p50,
                cand_p50=c.distribution.p50,
                ratio_p50=_safe_ratio(c.distribution.p50, b.distribution.p50),
                base_p95=b.distribution.p95,
                cand_p95=c.distribution.p95,
                ratio_p95=_safe_ratio(c.distribution.p95, b.distribution.p95),
                base_p99=b.distribution.p99,
                cand_p99=c.distribution.p99,
                ratio_p99=_safe_ratio(c.distribution.p99, b.distribution.p99),
                base_mean=b.distribution.mean,
                cand_mean=c.distribution.mean,
                ratio_mean=_safe_ratio(c.distribution.mean, b.distribution.mean),
            )
        )
    return rows


# ---------- Table Rendering ----------


def render_baseline_table(suite: ClaimSuite) -> str:
    """Render the `docs/plan/16-principles-and-requirements.md` §5 Linux baseline table."""
    header = [
        f"Soliton Linux Baseline — profile={suite.profile}  captured={suite.captured_utc}",
        f"Machine : {suite.machine.short_id()}",
        (
            f"Tuning  : affinity={suite.tuning.cpu_affinity}  priority={suite.tuning.process_priority}  "
            f"io={suite.tuning.io_mode}  net={suite.tuning.net_mode}"
        ),
        (
            f"Kernel  : paranoid={suite.tuning.perf_event_paranoid}  governor={suite.tuning.cpu_governor}  "
            f"thp={suite.tuning.transparent_hugepage}  mitigations=({suite.tuning.mitigations})"
        ),
        "",
        (
            f"{'ID':<26} {'BUDGET REF':<18} {'N':>5} {'MIN':>10} {'P50':>10} "
            f"{'P95':>10} {'P99':>10} {'MAX':>10} {'UNIT':<12} {'STATUS'}"
        ),
        "-" * 124,
    ]
    rows: list[str] = []
    for claim in suite.claims:
        d = claim.distribution
        if claim.status == "ok":
            rows.append(
                f"{claim.id:<26} {claim.budget_ref:<18} {d.samples:>5} {d.min:>10.2f} {d.p50:>10.2f} "
                f"{d.p95:>10.2f} {d.p99:>10.2f} {d.max:>10.2f} {d.unit:<12} ok"
            )
        else:
            rows.append(
                f"{claim.id:<26} {claim.budget_ref:<18} {0:>5} {'-':>10} {'-':>10} "
                f"{'-':>10} {'-':>10} {'-':>10} {d.unit:<12} not_run ({claim.reason})"
            )
    return "\n".join(header + rows)


def render_compare_table(base: ClaimSuite, cand: ClaimSuite, rows: Sequence[CompareRow]) -> str:
    """Render ratio-to-Linux (P14) comparison table."""
    lines = [
        f"Soliton Benchmark Comparison (P14 / ADR-019): {cand.profile} vs {base.profile}",
        f"Baseline : {base.machine.short_id()}",
        f"Candidate: {cand.machine.short_id()}",
        "",
        (
            f"{'ID':<26} {'KIND':<10} {'DIR':<6} {'BASE p50':>10} {'CAND p50':>10} {'RATIO':>8} "
            f"{'BASE p99':>10} {'CAND p99':>10} {'RATIO':>8} {'UNIT'}"
        ),
        "-" * 116,
    ]
    for r in rows:
        lines.append(
            f"{r.id:<26} {r.metric_kind:<10} {r.direction:<6} "
            f"{r.base_p50:>10.2f} {r.cand_p50:>10.2f} {r.ratio_p50:>7.2f}x "
            f"{r.base_p99:>10.2f} {r.cand_p99:>10.2f} {r.ratio_p99:>7.2f}x {r.unit}"
        )
    return "\n".join(lines)


# ---------- Host Probes & Process Helpers ----------


def allocate_ephemeral_port() -> int:
    """Reserve and return a free localhost ephemeral TCP port."""
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
        sock.bind(("127.0.0.1", 0))
        return int(sock.getsockname()[1])


def parse_callgrind_ir(callgrind_text: str) -> int:
    """Parse total executed instruction count (`summary: <Ir>`) from callgrind output."""
    match = CALLGRIND_SUMMARY_RE.search(callgrind_text)
    if not match:
        raise ValueError("callgrind output missing `summary: <Ir>` line")
    return int(match.group(1))


def parse_dhat_allocations(payload: dict[str, Any]) -> DhatAllocSummary:
    """Parse real heap allocation block & byte counts from `valgrind --tool=dhat` JSON.

    Fails closed if `run_det_workload` is absent from DHAT attribution so stripped
    binaries cannot trivially pass with 0 attributed allocations.
    """
    pps = payload.get("pps")
    ftbl = payload.get("ftbl")
    if not isinstance(pps, list) or not isinstance(ftbl, list):
        raise TypeError("DHAT JSON missing `pps` or `ftbl` arrays")

    total_blocks = 0
    total_bytes = 0
    workload_blocks = 0
    workload_bytes = 0
    ring_hot_loop_blocks = 0
    ring_hot_loop_bytes = 0

    for pp in pps:
        if not isinstance(pp, dict):
            raise TypeError("DHAT `pps` entry is not an object")
        blocks = int(pp["tbk"])
        nbytes = int(pp["tb"])
        frames_idx = pp.get("fs", [])
        if not isinstance(frames_idx, list):
            raise TypeError("DHAT `pps` entry missing `fs` frame list")
        frames: list[str] = []
        for idx in frames_idx:
            f_idx = int(idx)
            if not (0 <= f_idx < len(ftbl)):
                raise ValueError(f"DHAT frame index {f_idx} out of range (ftbl len={len(ftbl)})")
            frames.append(str(ftbl[f_idx]))

        total_blocks += blocks
        total_bytes += nbytes
        if any(DET_WORKLOAD_SYMBOL in frame for frame in frames):
            workload_blocks += blocks
            workload_bytes += nbytes
        if any(DET_RING_HOT_LOOP_SYMBOL in frame for frame in frames):
            ring_hot_loop_blocks += blocks
            ring_hot_loop_bytes += nbytes

    if workload_blocks == 0:
        raise ValueError(
            f"DHAT JSON attributed 0 heap allocations to `{DET_WORKLOAD_SYMBOL}`; "
            "refusing fail-open count gate (check symbol visibility)"
        )

    return DhatAllocSummary(
        total_blocks=total_blocks,
        total_bytes=total_bytes,
        workload_blocks=workload_blocks,
        workload_bytes=workload_bytes,
        ring_hot_loop_blocks=ring_hot_loop_blocks,
        ring_hot_loop_bytes=ring_hot_loop_bytes,
    )


def parse_hyperfine_times_ms(payload: dict[str, Any]) -> list[float]:
    """Extract per-run wall-clock times in milliseconds from hyperfine v1 or v2 JSON."""
    results = payload.get("results")
    if not isinstance(results, list) or not results:
        raise ValueError("hyperfine JSON missing non-empty `results` list")
    entry = results[0]
    if "measurements" in entry and isinstance(entry["measurements"], list):
        times_ms: list[float] = []
        for m in entry["measurements"]:
            wc = m.get("time_wall_clock")
            if isinstance(wc, dict) and "value" in wc:
                times_ms.append(float(wc["value"]) * 1000.0)
        if times_ms:
            return times_ms
    if "times" in entry and isinstance(entry["times"], list) and entry["times"]:
        return [float(t) * 1000.0 for t in entry["times"]]
    raise ValueError("hyperfine JSON contains neither v2 `measurements` nor v1 `times`")


def _git_short_head() -> str:
    git_bin = shutil.which("git")
    if not git_bin:
        return "unknown"
    proc = subprocess.run(
        [git_bin, "rev-parse", "--short=12", "HEAD"],
        cwd=REPO_ROOT,
        shell=False,
        capture_output=True,
        text=True,
        check=False,
    )
    return proc.stdout.strip() if proc.returncode == 0 and proc.stdout.strip() else "unknown"


def _ensure_release_bench_bin() -> Path:
    cargo_bin = shutil.which("cargo")
    if not cargo_bin:
        raise RuntimeError("`cargo` not found on PATH; cannot build soliton-bench")
    proc = subprocess.run(
        [cargo_bin, "build", "--release", "-p", "soliton-bench"],
        cwd=REPO_ROOT,
        shell=False,
        capture_output=True,
        text=True,
        check=False,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"failed to build soliton-bench release binary:\n{proc.stderr}")
    bin_path = (REPO_ROOT / BENCH_BIN_REL).resolve(strict=True)
    return bin_path


@contextlib.contextmanager
def _pinned_affinity(enable_pin: bool) -> Generator[str]:
    """Pin current process (and inherited child probes) to deterministic CPUs for feature-matched runs."""
    if not enable_pin or not hasattr(os, "sched_getaffinity"):
        yield "unpinned"
        return
    original = os.sched_getaffinity(0)
    ordered = sorted(original)
    if len(ordered) >= 2:
        target = {ordered[0], ordered[1]}
    else:
        target = {ordered[0]}
    try:
        os.sched_setaffinity(0, target)
        yield ",".join(str(c) for c in sorted(target))
    finally:
        os.sched_setaffinity(0, original)


def _run_soliton_micro(
    bench_bin: Path,
    profile: str,
    samples: int,
    scratch_dir: Path,
) -> tuple[MachineIdentity, TuningMetadata, list[ClaimEntry]]:
    proc = subprocess.run(
        [
            str(bench_bin),
            "run-micro",
            "--profile",
            profile,
            "--samples",
            str(samples),
            "--scratch-dir",
            str(scratch_dir),
            "--json",
        ],
        cwd=REPO_ROOT,
        shell=False,
        capture_output=True,
        text=True,
        check=False,
        timeout=180,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"soliton-bench run-micro failed ({proc.returncode}): {proc.stderr}")
    data = json.loads(proc.stdout)
    m = data["machine"]
    t = data["tuning"]
    machine = MachineIdentity(
        hostname=str(m["hostname"]),
        cpu_model=str(m["cpu_model"]),
        logical_cores=int(m["logical_cores"]),
        physical_cores=int(m["physical_cores"]),
        ram_mib=int(m["ram_mib"]),
        kernel=str(m["kernel"]),
        os=str(m["os"]),
        arch=str(m["arch"]),
    )
    tuning = TuningMetadata(
        cpu_affinity=str(t["cpu_affinity"]),
        process_priority=str(t["process_priority"]),
        io_mode=str(t["io_mode"]),
        net_mode=str(t["net_mode"]),
        perf_event_paranoid=str(t["perf_event_paranoid"]),
        cpu_governor=str(t["cpu_governor"]),
        mitigations=str(t["mitigations"]),
        transparent_hugepage=str(t["transparent_hugepage"]),
        extra_sysctls={str(k): str(v) for k, v in t.get("extra_sysctls", {}).items()},
    )
    claims: list[ClaimEntry] = []
    for rc in data["claims"]:
        d = rc["distribution"]
        claims.append(
            ClaimEntry(
                id=str(rc["id"]),
                workload=str(rc["workload"]),
                budget_ref=str(rc["budget_ref"]),
                metric_kind=str(rc["metric_kind"]),
                direction=str(rc["direction"]),
                status=str(rc["status"]),
                reason=str(rc["reason"]),
                reproduce=str(rc["reproduce"]),
                distribution=Distribution(
                    samples=int(d["samples"]),
                    min=float(d["min"]),
                    p50=float(d["p50"]),
                    p95=float(d["p95"]),
                    p99=float(d["p99"]),
                    max=float(d["max"]),
                    mean=float(d["mean"]),
                    unit=str(d["unit"]),
                ),
            )
        )
    return machine, tuning, claims


def parse_fio_lat_distribution(payload: dict[str, Any], section: str) -> Distribution | None:
    """Extract completion latency distribution in `us` from fio JSON.

    Refuses payloads with non-zero `sync.lat_ns.N` because fio reports `--fsync=1`
    separately from `write.clat_ns`; durable writes must use `--sync=1` (`O_SYNC`)
    so per-IO sync time is included directly in `write.clat_ns`.
    """
    jobs = payload.get("jobs")
    if not isinstance(jobs, list) or not jobs:
        raise ValueError("fio JSON missing non-empty `jobs` list")
    job = jobs[0]
    sync_lat = job.get("sync", {}).get("lat_ns", {})
    sync_n = int(sync_lat.get("N", 0)) if isinstance(sync_lat, dict) else 0
    if sync_n > 0:
        raise ValueError(
            f"fio job emitted {sync_n} separate sync.lat_ns samples not included in "
            f"{section}.clat_ns; use --sync=1 (O_SYNC) for end-to-end durable write latency"
        )
    sec = job.get(section)
    if not isinstance(sec, dict) or "clat_ns" not in sec:
        raise ValueError(f"fio JSON missing `{section}.clat_ns`")
    clat = sec["clat_ns"]
    pct = clat.get("percentile", {})
    n_ios = int(clat.get("N", 0))
    if n_ios == 0:
        return None
    return Distribution(
        samples=n_ios,
        min=float(clat["min"]) / 1000.0,
        p50=float(pct.get("50.000000", clat["mean"])) / 1000.0,
        p95=float(pct.get("95.000000", clat["max"])) / 1000.0,
        p99=float(pct.get("99.000000", clat["max"])) / 1000.0,
        max=float(clat["max"]) / 1000.0,
        mean=float(clat["mean"]) / 1000.0,
        unit="us",
    )


def _probe_fio(profile: str, scratch_dir: Path) -> list[ClaimEntry]:
    """Run optional `fio` 4 KiB random-read and sequential-write probes without root."""
    fio_bin = shutil.which("fio")
    direct = "1" if profile == "linux-feature-matched" else "0"
    # Use `--sync=1` (`O_SYNC`) rather than `--fsync=1` so fio's `write.clat_ns`
    # measures full durable write completion latency instead of dropping fsync().
    sync = "1" if profile == "linux-feature-matched" else "0"
    repro_base = f"python3 -I tools/scripts/bench.py --baseline linux --config {'feature-matched' if direct == '1' else 'default'}"

    if not fio_bin:
        return [
            ClaimEntry(
                id="fio_4k_randread_lat",
                workload=f"fio 4 KiB random read completion latency (direct={direct})",
                budget_ref="block_io",
                metric_kind="wall_time",
                direction="lower",
                status="not_run",
                reason="fio binary not found on PATH",
                distribution=zero_distribution("us"),
                reproduce=repro_base,
            ),
            ClaimEntry(
                id="fio_4k_seqwrite_lat",
                workload=f"fio 4 KiB sequential write completion latency (direct={direct}, sync={sync})",
                budget_ref="block_io",
                metric_kind="wall_time",
                direction="lower",
                status="not_run",
                reason="fio binary not found on PATH",
                distribution=zero_distribution("us"),
                reproduce=repro_base,
            ),
        ]

    probe_dir = scratch_dir / f"fio-{os.getpid()}-{profile}"
    probe_dir.mkdir(parents=True, exist_ok=True)
    claims: list[ClaimEntry] = []

    jobs = [
        (
            "fio_4k_randread_lat",
            f"fio 4 KiB random read completion latency (direct={direct})",
            "randread",
            "read",
            ["--direct=" + direct],
        ),
        (
            "fio_4k_seqwrite_lat",
            f"fio 4 KiB sequential write completion latency (direct={direct}, sync={sync})",
            "write",
            "write",
            ["--direct=" + direct, "--sync=" + sync],
        ),
    ]
    try:
        for cid, desc, rw, section, extra_flags in jobs:
            fpath = probe_dir / f"{cid}.bin"
            cmd = [
                fio_bin,
                f"--name={cid}",
                f"--filename={fpath}",
                f"--rw={rw}",
                "--bs=4k",
                "--size=8m",
                "--numjobs=1",
                "--time_based",
                "--runtime=2",
                "--ioengine=psync",
                "--output-format=json",
                *extra_flags,
            ]
            proc = subprocess.run(
                cmd,
                cwd=REPO_ROOT,
                shell=False,
                capture_output=True,
                text=True,
                check=False,
                timeout=30,
            )
            fpath.unlink(missing_ok=True)
            if proc.returncode != 0:
                reason = (proc.stderr or proc.stdout).strip().splitlines()[-1:] or ["fio failed"]
                claims.append(
                    ClaimEntry(
                        id=cid,
                        workload=desc,
                        budget_ref="block_io",
                        metric_kind="wall_time",
                        direction="lower",
                        status="not_run",
                        reason=f"fio exit {proc.returncode}: {reason[0][:120]}",
                        distribution=zero_distribution("us"),
                        reproduce=repro_base,
                    )
                )
                continue
            data = json.loads(proc.stdout)
            dist = parse_fio_lat_distribution(data, section)
            if dist is None:
                claims.append(
                    ClaimEntry(
                        id=cid,
                        workload=desc,
                        budget_ref="block_io",
                        metric_kind="wall_time",
                        direction="lower",
                        status="not_run",
                        reason="fio recorded 0 completed IOs",
                        distribution=zero_distribution("us"),
                        reproduce=repro_base,
                    )
                )
                continue
            claims.append(
                ClaimEntry(
                    id=cid,
                    workload=desc,
                    budget_ref="block_io",
                    metric_kind="wall_time",
                    direction="lower",
                    status="ok",
                    reason="",
                    distribution=dist,
                    reproduce=repro_base,
                )
            )
    finally:
        shutil.rmtree(probe_dir, ignore_errors=True)
    return claims


def _probe_iperf3_loopback(profile: str) -> ClaimEntry:
    """Run loopback `iperf3` on a free ephemeral port with guaranteed server cleanup."""
    iperf_bin = shutil.which("iperf3")
    feature_matched = profile == "linux-feature-matched"
    repro = (
        f"python3 -I tools/scripts/bench.py --baseline linux --config "
        f"{'feature-matched' if feature_matched else 'default'}"
    )
    workload = (
        "Loopback TCP throughput (single-flow, TCP_NODELAY)" if feature_matched else "Loopback TCP throughput (default)"
    )

    if not iperf_bin:
        return ClaimEntry(
            id="tcp_loopback_throughput",
            workload=workload,
            budget_ref="net_tcp",
            metric_kind="wall_time",
            direction="higher",
            status="not_run",
            reason="iperf3 binary not found on PATH",
            distribution=zero_distribution("Mbps"),
            reproduce=repro,
        )

    port = allocate_ephemeral_port()
    server = subprocess.Popen(
        [iperf_bin, "-s", "-B", "127.0.0.1", "-p", str(port)],
        cwd=REPO_ROOT,
        shell=False,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        text=True,
    )
    try:
        # Brief wait for the ephemeral server socket to bind before running client.
        deadline = time.monotonic() + 3.0
        while time.monotonic() < deadline:
            if server.poll() is not None:
                break
            time.sleep(0.05)
            # Run client only once server has had a moment to listen (150 ms is ample).
            if time.monotonic() >= deadline - 2.8:
                break

        client_cmd = [
            iperf_bin,
            "-c",
            "127.0.0.1",
            "-p",
            str(port),
            "-t",
            "2",
            "-i",
            "0.25",
            "-J",
        ]
        if feature_matched:
            client_cmd.extend(["-P", "1", "--no-delay"])

        proc = subprocess.run(
            client_cmd,
            cwd=REPO_ROOT,
            shell=False,
            capture_output=True,
            text=True,
            check=False,
            timeout=20,
        )
        if proc.returncode != 0:
            err = (proc.stderr or proc.stdout).strip().splitlines()[-1:] or ["iperf3 failed"]
            return ClaimEntry(
                id="tcp_loopback_throughput",
                workload=workload,
                budget_ref="net_tcp",
                metric_kind="wall_time",
                direction="higher",
                status="not_run",
                reason=f"iperf3 exit {proc.returncode}: {err[0][:120]}",
                distribution=zero_distribution("Mbps"),
                reproduce=repro,
            )

        payload = json.loads(proc.stdout)
        samples_mbps = [
            float(iv["sum"]["bits_per_second"]) / 1_000_000.0
            for iv in payload.get("intervals", [])
            if isinstance(iv, dict) and "sum" in iv and "bits_per_second" in iv["sum"]
        ]
        if not samples_mbps:
            end_bps = payload.get("end", {}).get("sum_received", {}).get("bits_per_second")
            if end_bps is not None:
                samples_mbps = [float(end_bps) / 1_000_000.0]
        if not samples_mbps:
            return ClaimEntry(
                id="tcp_loopback_throughput",
                workload=workload,
                budget_ref="net_tcp",
                metric_kind="wall_time",
                direction="higher",
                status="not_run",
                reason="iperf3 JSON contained no interval throughput samples",
                distribution=zero_distribution("Mbps"),
                reproduce=repro,
            )
        return ClaimEntry(
            id="tcp_loopback_throughput",
            workload=workload,
            budget_ref="net_tcp",
            metric_kind="wall_time",
            direction="higher",
            status="ok",
            reason="",
            distribution=compute_distribution(samples_mbps, "Mbps"),
            reproduce=repro,
        )
    finally:
        server.terminate()
        try:
            server.wait(timeout=3.0)
        except subprocess.TimeoutExpired:
            server.kill()
            server.wait(timeout=3.0)
        if server.stderr is not None:
            server.stderr.close()


def _probe_hyperfine(bench_bin: Path, profile: str) -> ClaimEntry:
    """Run optional `hyperfine --shell=none` probe measuring process spawn + det-workload time."""
    hf_bin = shutil.which("hyperfine")
    cfg = "feature-matched" if profile == "linux-feature-matched" else "default"
    repro = f"python3 -I tools/scripts/bench.py --baseline linux --config {cfg}"
    workload = f"Process launch + det-workload ({DET_WORKLOAD_ITERS} iters) via hyperfine"

    if not hf_bin:
        return ClaimEntry(
            id="proc_launch_det_workload",
            workload=workload,
            budget_ref="app_launch",
            metric_kind="wall_time",
            direction="lower",
            status="not_run",
            reason="hyperfine binary not found on PATH",
            distribution=zero_distribution("ms"),
            reproduce=repro,
        )

    with tempfile.TemporaryDirectory(prefix="soliton-hf-") as td:
        json_out = Path(td) / "hyperfine.json"
        target_cmd = f"{bench_bin} det-workload --iters {DET_WORKLOAD_ITERS}"
        proc = subprocess.run(
            [
                hf_bin,
                "--shell=none",
                "--warmup",
                "3",
                "--runs",
                "15",
                "--export-json",
                str(json_out),
                target_cmd,
            ],
            cwd=REPO_ROOT,
            shell=False,
            capture_output=True,
            text=True,
            check=False,
            timeout=60,
        )
        if proc.returncode != 0 or not json_out.is_file():
            err = (proc.stderr or proc.stdout).strip().splitlines()[-1:] or ["hyperfine failed"]
            return ClaimEntry(
                id="proc_launch_det_workload",
                workload=workload,
                budget_ref="app_launch",
                metric_kind="wall_time",
                direction="lower",
                status="not_run",
                reason=f"hyperfine exit {proc.returncode}: {err[0][:120]}",
                distribution=zero_distribution("ms"),
                reproduce=repro,
            )
        times_ms = parse_hyperfine_times_ms(json.loads(json_out.read_text(encoding="utf-8")))
        return ClaimEntry(
            id="proc_launch_det_workload",
            workload=workload,
            budget_ref="app_launch",
            metric_kind="wall_time",
            direction="lower",
            status="ok",
            reason="",
            distribution=compute_distribution(times_ms, "ms"),
            reproduce=repro,
        )


def capture_linux_baseline(
    config: str,
    out_dir: Path,
    samples: int,
) -> Path:
    """Run one Linux baseline profile (`default` or `feature-matched`), save TOML, and print table."""
    profile = "linux-feature-matched" if config == "feature-matched" else "linux-default"
    bench_bin = _ensure_release_bench_bin()
    scratch_dir = REPO_ROOT / SCRATCH_DIR_REL
    scratch_dir.mkdir(parents=True, exist_ok=True)

    try:
        with _pinned_affinity(enable_pin=(config == "feature-matched")):
            # Pass repo-relative scratch dir so emitted claim `reproduce` commands
            # stay portable across machines/worktrees while using the workspace disk.
            machine, tuning, micro_claims = _run_soliton_micro(bench_bin, config, samples, SCRATCH_DIR_REL)
            if config == "feature-matched":
                tuning = TuningMetadata(
                    cpu_affinity=tuning.cpu_affinity,
                    process_priority=tuning.process_priority,
                    io_mode="fsync+direct-io",
                    net_mode="single-flow-loopback,tcp-nodelay",
                    perf_event_paranoid=tuning.perf_event_paranoid,
                    cpu_governor=tuning.cpu_governor,
                    mitigations=tuning.mitigations,
                    transparent_hugepage=tuning.transparent_hugepage,
                    extra_sysctls=tuning.extra_sysctls,
                )
            fio_claims = _probe_fio(profile, scratch_dir)
            iperf_claim = _probe_iperf3_loopback(profile)
            hf_claim = _probe_hyperfine(bench_bin, profile)
    finally:
        shutil.rmtree(scratch_dir, ignore_errors=True)

    repro_cmd = f"python3 -I tools/scripts/bench.py --baseline linux --config {config}"
    if samples != DEFAULT_MICRO_SAMPLES:
        repro_cmd += f" --samples {samples}"
    suite = ClaimSuite(
        schema_version=CLAIM_SCHEMA_VERSION,
        captured_utc=datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ"),
        git_commit=_git_short_head(),
        profile=profile,
        machine=machine,
        tuning=tuning,
        reproduce=repro_cmd,
        claims=[*micro_claims, *fio_claims, iperf_claim, hf_claim],
    )

    out_dir.mkdir(parents=True, exist_ok=True)
    out_path = out_dir / f"{profile}.toml"
    toml_text = suite_to_toml(suite)
    # Round-trip sanity check via stdlib tomllib before writing.
    _ = suite_from_toml(toml_text)
    out_path.write_text(toml_text, encoding="utf-8")

    # Cross-validate written TOML with the Rust `soliton-bench validate` parser.
    val_proc = subprocess.run(
        [str(bench_bin), "validate", str(out_path)],
        cwd=REPO_ROOT,
        shell=False,
        capture_output=True,
        text=True,
        check=False,
    )
    if val_proc.returncode != 0:
        raise RuntimeError(f"soliton-bench validate rejected `{out_path}`: {val_proc.stderr}")

    print(render_baseline_table(suite))
    print(f"\nWrote baseline claim file: {out_path}")
    return out_path


# ---------- Deterministic Count Gate (`--count-gate`) ----------


# ---------- Developer suites, results DB and regression report ----------

SUITE_NAMES = ("micro", "count", "boot", "footprint", "render")
RESULTS_DIR_REL = "build/bench/results"
BOOT_PROFILES = ("minimal", "desktop", "debug")

FOOTPRINT_LINE = re.compile(r"size \S*: PT_LOAD=(\d+) file=(\d+) B mem=(\d+) B(?: / (\d+) B \(([\d.]+)%\))?")
RENDER_LINE = re.compile(
    r"^\s*[-|]?\s*([A-Za-z][\w ./():-]{0,60}?)\s*[|:]\s*(\d+(?:\.\d+)?)\s*(ms|us|µs|ns)\s*(?:[|]|$)", re.MULTILINE
)


@dataclass
class CountMeasure:
    det: dict[str, int]
    ir_count: int
    dhat: DhatAllocSummary
    failures: list[str]


def current_machine(bench_bin: Path) -> tuple[MachineIdentity, TuningMetadata]:
    """This host's identity from the Rust collector (the same block run-micro embeds)."""
    proc = subprocess.run(
        [str(bench_bin), "machine", "--json"],
        cwd=REPO_ROOT,
        shell=False,
        capture_output=True,
        text=True,
        check=False,
        timeout=30,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"soliton-bench machine failed: {proc.stderr}")
    data = json.loads(proc.stdout)
    m, t = data["machine"], data["tuning"]
    machine = MachineIdentity(
        hostname=str(m["hostname"]),
        cpu_model=str(m["cpu_model"]),
        logical_cores=int(m["logical_cores"]),
        physical_cores=int(m["physical_cores"]),
        ram_mib=int(m["ram_mib"]),
        kernel=str(m["kernel"]),
        os=str(m["os"]),
        arch=str(m["arch"]),
    )
    tuning = TuningMetadata(
        cpu_affinity=str(t["cpu_affinity"]),
        process_priority=str(t["process_priority"]),
        io_mode=str(t["io_mode"]),
        net_mode=str(t["net_mode"]),
        perf_event_paranoid=str(t["perf_event_paranoid"]),
        cpu_governor=str(t["cpu_governor"]),
        mitigations=str(t["mitigations"]),
        transparent_hugepage=str(t["transparent_hugepage"]),
    )
    return machine, tuning


def measure_counts(bench_bin: Path | None = None) -> CountMeasure:
    """The deterministic count measurements (no gate verdicts): det-workload + callgrind + DHAT."""
    bench_bin = bench_bin or _ensure_release_bench_bin()
    det_proc = subprocess.run(
        [str(bench_bin), "det-workload", "--iters", str(DET_WORKLOAD_ITERS), "--json"],
        cwd=REPO_ROOT,
        shell=False,
        capture_output=True,
        text=True,
        check=False,
        timeout=30,
    )
    if det_proc.returncode != 0:
        raise RuntimeError(f"soliton-bench det-workload failed: {det_proc.stderr}")
    det = json.loads(det_proc.stdout)

    valgrind_bin = shutil.which("valgrind")
    if not valgrind_bin:
        raise RuntimeError(
            "`valgrind` not found on PATH — install it (sudo pacman -S valgrind) or run setup.py --profile m0"
        )
    with tempfile.TemporaryDirectory(prefix="soliton-valgrind-") as td:
        cg_out = Path(td) / "callgrind.out"
        cg_proc = subprocess.run(
            [
                valgrind_bin,
                "--tool=callgrind",
                f"--callgrind-out-file={cg_out}",
                str(bench_bin),
                "det-workload",
                "--iters",
                str(DET_WORKLOAD_ITERS),
            ],
            cwd=REPO_ROOT,
            shell=False,
            capture_output=True,
            text=True,
            check=False,
            timeout=120,
        )
        if cg_proc.returncode != 0 or not cg_out.is_file():
            raise RuntimeError(f"valgrind callgrind exited {cg_proc.returncode}: {cg_proc.stderr}")
        ir_count = parse_callgrind_ir(cg_out.read_text(encoding="utf-8"))

        dhat_out = Path(td) / "dhat.json"
        dhat_proc = subprocess.run(
            [
                valgrind_bin,
                "--tool=dhat",
                f"--dhat-out-file={dhat_out}",
                str(bench_bin),
                "det-workload",
                "--iters",
                str(DET_WORKLOAD_ITERS),
            ],
            cwd=REPO_ROOT,
            shell=False,
            capture_output=True,
            text=True,
            check=False,
            timeout=120,
        )
        if dhat_proc.returncode != 0 or not dhat_out.is_file():
            raise RuntimeError(f"valgrind dhat exited {dhat_proc.returncode}: {dhat_proc.stderr}")
        dhat = parse_dhat_allocations(json.loads(dhat_out.read_text(encoding="utf-8")))

    failures: list[str] = []
    if int(det["ring_transfers"]) != DET_EXPECTED_RING_TRANSFERS:
        failures.append(f"ring_transfers={det['ring_transfers']} != expected {DET_EXPECTED_RING_TRANSFERS}")
    if int(det["ops_completed"]) != DET_EXPECTED_OPS:
        failures.append(f"ops_completed={det['ops_completed']} != expected {DET_EXPECTED_OPS}")
    if int(det["bytes_processed"]) < DET_MIN_BYTES_PROCESSED:
        failures.append(f"bytes_processed={det['bytes_processed']} < minimum {DET_MIN_BYTES_PROCESSED}")
    if ir_count > DET_MAX_CALLGRIND_IR:
        failures.append(f"callgrind Ir={ir_count:,} > ceiling {DET_MAX_CALLGRIND_IR:,}")
    if dhat.ring_hot_loop_blocks > DET_MAX_RING_HOT_LOOP_ALLOC_BLOCKS:
        failures.append(
            f"dhat ring_hot_loop_blocks={dhat.ring_hot_loop_blocks} ({dhat.ring_hot_loop_bytes} B) > ceiling {DET_MAX_RING_HOT_LOOP_ALLOC_BLOCKS}"
        )
    if dhat.workload_blocks > DET_MAX_WORKLOAD_ALLOC_BLOCKS:
        failures.append(f"dhat workload_blocks={dhat.workload_blocks} > ceiling {DET_MAX_WORKLOAD_ALLOC_BLOCKS}")
    if dhat.workload_bytes > DET_MAX_WORKLOAD_ALLOC_BYTES:
        failures.append(f"dhat workload_bytes={dhat.workload_bytes:,} > ceiling {DET_MAX_WORKLOAD_ALLOC_BYTES:,}")
    if dhat.total_blocks > DET_MAX_TOTAL_ALLOC_BLOCKS:
        failures.append(f"dhat total_blocks={dhat.total_blocks} > ceiling {DET_MAX_TOTAL_ALLOC_BLOCKS}")
    return CountMeasure(det=det, ir_count=ir_count, dhat=dhat, failures=failures)


def run_count_gate() -> int:
    """Run deterministic instruction & allocation count gates cleanly on host (ADR-019, ADR-024)."""
    try:
        measure = measure_counts()
    except RuntimeError as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        return 1
    det, ir_count, dhat = measure.det, measure.ir_count, measure.dhat
    print("Soliton Deterministic Count Gate (ADR-019 / ADR-024)")
    print(f"  callgrind_ir               : {ir_count:>12,} instructions  (ceiling <= {DET_MAX_CALLGRIND_IR:,})")
    print(
        f"  dhat_ring_hot_loop_allocs  : {dhat.ring_hot_loop_blocks:>12} blocks        (ceiling <= {DET_MAX_RING_HOT_LOOP_ALLOC_BLOCKS})"
    )
    print(
        f"  dhat_workload_alloc_blocks : {dhat.workload_blocks:>12} blocks        (ceiling <= {DET_MAX_WORKLOAD_ALLOC_BLOCKS})"
    )
    print(
        f"  dhat_workload_alloc_bytes  : {dhat.workload_bytes:>12,} bytes         (ceiling <= {DET_MAX_WORKLOAD_ALLOC_BYTES:,})"
    )
    print(
        f"  dhat_total_alloc_blocks    : {dhat.total_blocks:>12} blocks        (ceiling <= {DET_MAX_TOTAL_ALLOC_BLOCKS})"
    )
    print(
        f"  ring_transfers             : {det['ring_transfers']:>12} transfers     (exact   == {DET_EXPECTED_RING_TRANSFERS})"
    )
    print(f"  ops_completed              : {det['ops_completed']:>12} ops           (exact   == {DET_EXPECTED_OPS})")
    print(
        f"  bytes_processed            : {det['bytes_processed']:>12} bytes         (floor   >= {DET_MIN_BYTES_PROCESSED})"
    )
    print(f"  checksum                   : 0x{int(det['checksum']):016x}")
    if measure.failures:
        for msg in measure.failures:
            print(f"COUNT GATE FAILED: {msg}", file=sys.stderr)
        return 1
    print("Count gate: PASS")
    return 0


def _count_claim(
    claim_id: str,
    workload: str,
    value: float,
    unit: str,
    direction: str,
    machine: MachineIdentity,
    tuning: TuningMetadata,
) -> ClaimEntry:
    return ClaimEntry(
        id=claim_id,
        workload=workload,
        budget_ref="det-workload count ceilings (ADR-019)",
        metric_kind="count",
        direction=direction,
        status="ok",
        reason="",
        distribution=compute_distribution([float(value)], unit),
        reproduce="python3 -I tools/scripts/bench.py --suite count",
    )


def count_suite(measure: CountMeasure) -> ClaimSuite:
    """The count measurements as one claims suite (gates anywhere, ADR-019)."""
    machine, tuning = current_machine(_ensure_release_bench_bin())
    d = measure.dhat
    return ClaimSuite(
        schema_version=CLAIM_SCHEMA_VERSION,
        captured_utc=datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ"),
        git_commit=_git_short_head(),
        profile="count",
        machine=machine,
        tuning=tuning,
        reproduce="python3 -I tools/scripts/bench.py --suite count",
        claims=[
            _count_claim(
                "count/callgrind_ir",
                "det-workload instruction count",
                measure.ir_count,
                "instructions",
                "lower",
                machine,
                tuning,
            ),
            _count_claim(
                "count/dhat_ring_hot_loop_blocks",
                "det-workload ring hot-loop heap blocks",
                d.ring_hot_loop_blocks,
                "blocks",
                "lower",
                machine,
                tuning,
            ),
            _count_claim(
                "count/dhat_workload_blocks",
                "det-workload heap blocks",
                d.workload_blocks,
                "blocks",
                "lower",
                machine,
                tuning,
            ),
            _count_claim(
                "count/dhat_workload_bytes",
                "det-workload heap bytes",
                d.workload_bytes,
                "bytes",
                "lower",
                machine,
                tuning,
            ),
            _count_claim(
                "count/dhat_total_blocks",
                "det-workload total heap blocks",
                d.total_blocks,
                "blocks",
                "lower",
                machine,
                tuning,
            ),
            _count_claim(
                "count/bytes_processed",
                "det-workload bytes processed",
                measure.det["bytes_processed"],
                "bytes",
                "higher",
                machine,
                tuning,
            ),
        ],
    )


def parse_boot_docs(profiles: Sequence[str], docs: Sequence[dict[str, Any]]) -> list[ClaimEntry]:
    """run.py --smoke --json documents → per-profile total and per-marker wall_time claims."""
    by_profile: dict[str, list[dict[str, Any]]] = {}
    for doc in docs:
        by_profile.setdefault(str(doc.get("profile", "minimal")), []).append(doc)
    claims: list[ClaimEntry] = []
    repro = "python3 -I tools/scripts/bench.py --suite boot"
    for profile in profiles:
        runs = by_profile.get(profile, [])
        ok_runs = [d for d in runs if d.get("ok")]
        total = [float(d["elapsed_s"]) * 1000.0 for d in ok_runs]
        if total:
            claims.append(
                ClaimEntry(
                    id=f"boot/{profile}/total",
                    workload=f"QEMU/KVM boot to last marker, profile {profile}",
                    budget_ref="boot time budget (informational; gates on the named machine only)",
                    metric_kind="wall_time",
                    direction="lower",
                    status="ok",
                    reason="",
                    distribution=compute_distribution(total, "ms"),
                    reproduce=repro,
                )
            )
        marker_times: dict[str, list[float]] = {}
        for doc in ok_runs:
            for marker in doc.get("markers", []):
                at = marker.get("at_s")
                if at is not None:
                    marker_times.setdefault(str(marker["marker"]), []).append(float(at) * 1000.0)
        for marker, times in sorted(marker_times.items()):
            slug = re.sub(r"[^a-z0-9]+", "-", marker.lower()).strip("-")[:48]
            claims.append(
                ClaimEntry(
                    id=f"boot/{profile}/{slug}",
                    workload=f"marker {marker!r} on profile {profile}",
                    budget_ref="boot marker budget (informational)",
                    metric_kind="wall_time",
                    direction="lower",
                    status="ok",
                    reason="",
                    distribution=compute_distribution(times, "ms"),
                    reproduce=repro,
                )
            )
        # failed runs get their own count claim: the schema forbids duplicate ids, and a
        # growing failure count is itself a regression worth gating on
        missing = len(runs) - len(ok_runs)
        if missing:
            claims.append(
                ClaimEntry(
                    id=f"boot/{profile}/runs_failed",
                    workload=f"failed boot runs, profile {profile}",
                    budget_ref="boot checks must pass",
                    metric_kind="count",
                    direction="lower",
                    status="ok",
                    reason="",
                    distribution=compute_distribution([float(missing)], "runs"),
                    reproduce=repro,
                )
            )
        if not runs:
            claims.append(
                ClaimEntry(
                    id=f"boot/{profile}/total",
                    workload=f"QEMU/KVM boot to last marker, profile {profile}",
                    budget_ref="boot time budget (informational)",
                    metric_kind="wall_time",
                    direction="lower",
                    status="not_run",
                    reason="no boot runs were executed",
                    distribution=zero_distribution("ms"),
                    reproduce=repro,
                )
            )
    return claims


def footprint_claims(
    profiles: Sequence[str] = BOOT_PROFILES, *, size_runner: Callable[[Path], tuple[int, str]] | None = None
) -> list[ClaimEntry]:
    """`cargo xtask size` on every kernel ELF present under build/kernel → count claims (bytes)."""
    claims: list[ClaimEntry] = []
    for profile in profiles:
        elfs = sorted((REPO_ROOT / "build" / "kernel").glob(f"soliton-{profile}*.elf"))
        if not elfs:
            claims.append(
                ClaimEntry(
                    id=f"footprint/{profile}/mem",
                    workload=f"kernel ELF memory footprint, profile {profile}",
                    budget_ref="minimal kernel ≤ 2 MiB PT_LOAD (R-EFF-5)",
                    metric_kind="count",
                    direction="lower",
                    status="not_run",
                    reason=f"no kernel ELF under build/kernel for profile {profile} — build one with build.py",
                    distribution=zero_distribution("bytes"),
                    reproduce="python3 -I tools/scripts/build.py --preset kernel",
                )
            )
            continue
        elf = elfs[0]
        if size_runner is not None:
            code, text = size_runner(elf)
        else:
            proc = subprocess.run(
                ["cargo", "xtask", "size", str(elf)],
                cwd=REPO_ROOT,
                shell=False,
                capture_output=True,
                text=True,
                check=False,
                timeout=120,
            )
            code, text = proc.returncode, proc.stdout
        match = FOOTPRINT_LINE.search(text)
        if code != 0 or match is None:
            claims.append(
                ClaimEntry(
                    id=f"footprint/{profile}/mem",
                    workload=f"kernel ELF memory footprint, profile {profile}",
                    budget_ref="minimal kernel ≤ 2 MiB PT_LOAD (R-EFF-5)",
                    metric_kind="count",
                    direction="lower",
                    status="not_run",
                    reason=f"cargo xtask size could not parse {elf.name}: {text.strip()[-160:]}",
                    distribution=zero_distribution("bytes"),
                    reproduce="python3 -I tools/scripts/build.py --preset kernel",
                )
            )
            continue
        _pt, file_bytes, mem_bytes = int(match.group(1)), int(match.group(2)), int(match.group(3))
        repro = f"cargo xtask size {rel(Path(elf))}"
        for kind, value in (("mem", mem_bytes), ("file", file_bytes)):
            claims.append(
                ClaimEntry(
                    id=f"footprint/{profile}/{kind}",
                    workload=f"kernel ELF {kind} footprint, profile {profile}",
                    budget_ref="minimal kernel ≤ 2 MiB PT_LOAD (R-EFF-5)",
                    metric_kind="count",
                    direction="lower",
                    status="ok",
                    reason="",
                    distribution=compute_distribution([float(value)], "bytes"),
                    reproduce=repro,
                )
            )
    return claims


def render_claims(samples: int = 3, *, bench_runner: Callable[[], list[str]] | None = None) -> list[ClaimEntry]:
    """`render_bench` output → wall_time claims per rendered workload (mean≈p50, documented)."""
    claims: list[ClaimEntry] = []
    collected: dict[str, list[float]] = {}
    ran = 0
    for _ in range(max(1, samples)):
        if bench_runner is not None:
            outputs = bench_runner()
            if not outputs:
                continue
        else:
            proc = subprocess.run(
                ["cargo", "run", "--release", "-p", "sol-render", "--bin", "render_bench"],
                cwd=REPO_ROOT,
                shell=False,
                capture_output=True,
                text=True,
                check=False,
                timeout=600,
            )
            outputs = [proc.stdout] if proc.returncode == 0 else []
        if not outputs:
            continue
        ran += 1
        for match in RENDER_LINE.finditer("\n".join(outputs)):
            name, value, unit = match.group(1).strip(), float(match.group(2)), match.group(3)
            ms = value * {"ms": 1.0, "us": 0.001, "µs": 0.001, "ns": 0.000001}[unit]
            collected.setdefault(re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")[:48], []).append(ms)
    for slug, times in sorted(collected.items()):
        claims.append(
            ClaimEntry(
                id=f"render/{slug}",
                workload=f"render_bench: {slug}",
                budget_ref="frame-time budget (informational; gates on the named machine only)",
                metric_kind="wall_time",
                direction="lower",
                status="ok",
                reason="",
                distribution=compute_distribution(times, "ms"),
                reproduce="python3 -I tools/scripts/bench.py --suite render",
            )
        )
    if ran == 0:
        claims.append(
            ClaimEntry(
                id="render/frame",
                workload="render_bench",
                budget_ref="frame-time budget (informational)",
                metric_kind="wall_time",
                direction="lower",
                status="not_run",
                reason="render_bench did not run (build the workspace or check tools/bench output)",
                distribution=zero_distribution("ms"),
                reproduce="cargo run --release -p sol-render --bin render_bench",
            )
        )
    return claims


def claims_suite(
    profile: str, claims: list[ClaimEntry], machine: MachineIdentity, tuning: TuningMetadata, reproduce: str
) -> ClaimSuite:
    return ClaimSuite(
        schema_version=CLAIM_SCHEMA_VERSION,
        captured_utc=datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ"),
        git_commit=_git_short_head(),
        profile=profile,
        machine=machine,
        tuning=tuning,
        reproduce=reproduce,
        claims=claims,
    )


# ---------- results DB, baseline picker, regression report ----------


def save_suite(suite: ClaimSuite, out_dir: Path) -> Path:
    """Persist a candidate suite into the local results DB (TOML, cross-checked by the Rust parser)."""
    out_dir.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now(UTC).strftime("%Y%m%d-%H%M%S")
    host = re.sub(r"[^A-Za-z0-9_-]+", "-", suite.machine.hostname)[:24]
    path = out_dir / f"{suite.profile}-{host}-{stamp}.toml"
    text = suite_to_toml(suite)
    _ = suite_from_toml(text)  # round-trip sanity before writing
    path.write_text(text, encoding="utf-8")
    return path


def load_suites(paths: Sequence[Path]) -> tuple[list[ClaimSuite], list[str]]:
    """Every parseable claim suite with its path; the unparseable ones come back as warnings."""
    suites: list[ClaimSuite] = []
    warnings: list[str] = []
    for path in paths:
        try:
            suites.append(suite_from_toml(path.read_text(encoding="utf-8")))
        except (OSError, ValueError, TypeError, KeyError, tomllib.TOMLDecodeError) as exc:
            warnings.append(f"{rel(path)}: {exc}")
    return suites, warnings


def result_paths(results_dir: Path) -> list[Path]:
    return sorted(results_dir.glob("*.toml"))


def reference_paths() -> list[Path]:
    return sorted((REPO_ROOT / "tools" / "bench" / "baselines").glob("*.toml"))


def same_host(a: MachineIdentity, b: MachineIdentity) -> bool:
    """The same physical machine: hostname, CPU and architecture.

    Full `MachineIdentity` equality is too strict for wall-time gating: a kernel or OS update
    (which legitimately shifts wall times anyway) would silently demote every comparison of
    this machine against its own baseline to "nearest machine, informational".
    """
    return (a.hostname, a.cpu_model, a.arch) == (b.hostname, b.cpu_model, b.arch)


def machine_similarity(a: MachineIdentity, b: MachineIdentity) -> float:
    """How close two machines look (higher is closer); equality is handled before this is called."""
    score = 0.0
    if a.cpu_model == b.cpu_model:
        score += 3.0
    if a.arch == b.arch:
        score += 1.0
    if a.os == b.os:
        score += 1.0
    for mine, theirs in (
        (a.logical_cores, b.logical_cores),
        (a.physical_cores, b.physical_cores),
        (a.ram_mib, b.ram_mib),
    ):
        bigger = max(mine, theirs, 1)
        score += 1.0 - min(1.0, abs(mine - theirs) / bigger)
    return score


def pick_baseline(
    candidate: ClaimSuite,
    mode: str,
    *,
    results_dir: Path | None = None,
    explicit: Path | None = None,
    skip_reference_baselines: bool = False,
) -> tuple[ClaimSuite | None, str]:
    """The baseline to compare against: exact machine first (ADR-019), else the closest machine.

    mode: auto (same machine if any, else nearest) | same-machine | nearest | none | a TOML path.
    """
    if mode == "none":
        return None, "comparison disabled (--compare-with none)"
    if explicit is not None or (
        mode not in ("auto", "same-machine", "nearest") and "/" in mode or mode.endswith(".toml")
    ):
        path = explicit or Path(mode)
        suites, warnings = load_suites([path])
        if warnings:
            return None, f"cannot read {rel(path)}: {warnings[0]}"
        return suites[0], f"explicit baseline {rel(path)}"
    committed = [] if skip_reference_baselines else reference_paths()
    refs, warnings = load_suites([*committed, *result_paths(results_dir or (REPO_ROOT / RESULTS_DIR_REL))])
    if not refs:
        return None, "no baselines: none under tools/bench/baselines and none in the results DB yet"
    same = [s for s in refs if same_host(s.machine, candidate.machine)]
    if mode in ("auto", "same-machine") and same:
        same.sort(key=lambda s: s.captured_utc, reverse=True)
        return same[
            0
        ], f"same machine ({same[0].machine.hostname}), captured {same[0].captured_utc} [{same[0].profile}]"
    if mode == "same-machine":
        return None, "no baseline from this machine yet (run the suite once to seed the results DB)"
    best = min(refs, key=lambda ref: -machine_similarity(candidate.machine, ref.machine))
    best_score = machine_similarity(candidate.machine, best.machine)
    note = f"nearest machine ({best.machine.hostname}), similarity {best_score:.2f}/8 — wall times are informational only (ADR-019)"
    return best, note


@dataclass
class ReportRow:
    claim_id: str
    workload: str
    metric_kind: str
    unit: str
    base_p50: float
    cand_p50: float
    delta_pct: float
    base_p99: float
    cand_p99: float
    verdict: str  # OK | REGRESSION | IMPROVED | info | gate


def _verdict_of(row: CompareRow, threshold: float, *, gate: bool) -> str:
    changed = (row.ratio_p50 - 1.0) * 100.0
    worse = changed > threshold if row.direction == "lower" else changed < -threshold
    better = changed < -threshold if row.direction == "lower" else changed > threshold
    if worse:
        return "REGRESSION" if gate else "gate(info)"
    if better:
        return "IMPROVED" if gate else "improved(info)"
    return "OK"


def build_report(
    candidate: ClaimSuite,
    baseline: ClaimSuite | None,
    *,
    threshold_pct: float = 10.0,
) -> tuple[list[ReportRow], bool]:
    """The regression table rows and whether the comparison gates clean.

    Counts gate against any machine (ADR-019); wall times gate only against the same machine and
    are informational against a nearest-machine baseline.
    """
    if baseline is None:
        return [], True
    same_machine = same_host(candidate.machine, baseline.machine)
    rows: list[ReportRow] = []
    gate_ok = True
    if same_machine:
        compare_rows = compare_suites(baseline, candidate)
        for row in compare_rows:
            verdict = _verdict_of(row, threshold_pct, gate=True)
            if verdict == "REGRESSION":
                gate_ok = False
            rows.append(
                ReportRow(
                    claim_id=row.id,
                    workload=row.workload,
                    metric_kind=row.metric_kind,
                    unit=row.unit,
                    base_p50=row.base_p50,
                    cand_p50=row.cand_p50,
                    delta_pct=(row.ratio_p50 - 1.0) * 100.0,
                    base_p99=row.base_p99,
                    cand_p99=row.cand_p99,
                    verdict=verdict,
                )
            )
        return rows, gate_ok
    # Cross machine: counts compare and gate; wall times are shown but never gate (ADR-019).
    cand_by_id = {c.id: c for c in candidate.claims}
    for base in baseline.claims:
        cand = cand_by_id.get(base.id)
        if base.status != "ok" or cand is None or cand.status != "ok":
            continue
        if base.distribution.unit != cand.distribution.unit or base.direction != cand.direction:
            continue
        gate = base.metric_kind == "count"
        delta = (_safe_ratio(cand.distribution.p50, base.distribution.p50) - 1.0) * 100.0
        if gate:
            worse = delta > threshold_pct if base.direction == "lower" else delta < -threshold_pct
            better = delta < -threshold_pct if base.direction == "lower" else delta > threshold_pct
            verdict = "REGRESSION" if worse else ("IMPROVED" if better else "OK")
            if worse:
                gate_ok = False
        else:
            verdict = "info"
        rows.append(
            ReportRow(
                claim_id=base.id,
                workload=base.workload,
                metric_kind=base.metric_kind,
                unit=base.distribution.unit,
                base_p50=base.distribution.p50,
                cand_p50=cand.distribution.p50,
                delta_pct=delta,
                base_p99=base.distribution.p99,
                cand_p99=cand.distribution.p99,
                verdict=verdict,
            )
        )
    return rows, gate_ok


REPORT_HEADERS = ("Claim", "Kind", "Base p50", "Cand p50", "Δ", "Base p99", "Cand p99", "Unit", "Verdict")


def report_rows_for_table(rows: Sequence[ReportRow]) -> tuple[list[list[str]], list[str]]:
    table_rows: list[list[str]] = []
    attrs: list[str] = []
    for row in rows:
        table_rows.append(
            [
                row.claim_id,
                row.metric_kind,
                f"{row.base_p50:,.2f}",
                f"{row.cand_p50:,.2f}",
                f"{row.delta_pct:+.1f}%",
                f"{row.base_p99:,.2f}",
                f"{row.cand_p99:,.2f}",
                row.unit,
                row.verdict,
            ]
        )
        attrs.append(
            {"REGRESSION": A_ERR, "gate(info)": A_WARN, "info": A_DIM, "improved(info)": A_DIM, "IMPROVED": A_OK}.get(
                row.verdict, A_NORMAL
            )
        )
    return table_rows, attrs


def report_plain_table(rows: Sequence[ReportRow]) -> str:
    table_rows, _attrs = report_rows_for_table(rows)
    if not table_rows:
        return "(no comparable claims)"
    return "\n".join(render_table(REPORT_HEADERS, table_rows, aligns="<lrrrrrrl>", indent=2))


def report_json_doc(
    candidate: ClaimSuite, baseline: ClaimSuite | None, rows: Sequence[ReportRow], gate_ok: bool, note: str
) -> dict[str, Any]:
    return {
        "tool": "bench",
        "candidate": {
            "profile": candidate.profile,
            "machine": candidate.machine.short_id(),
            "captured_utc": candidate.captured_utc,
            "git": candidate.git_commit,
        },
        "baseline": None
        if baseline is None
        else {
            "profile": baseline.profile,
            "machine": baseline.machine.short_id(),
            "captured_utc": baseline.captured_utc,
        },
        "note": note,
        "rows": [
            {
                "id": row.claim_id,
                "kind": row.metric_kind,
                "base_p50": row.base_p50,
                "cand_p50": row.cand_p50,
                "delta_pct": round(row.delta_pct, 2),
                "base_p99": row.base_p99,
                "cand_p99": row.cand_p99,
                "unit": row.unit,
                "verdict": row.verdict,
            }
            for row in rows
        ],
        "gate_ok": gate_ok,
    }


def capture_suite(name: str, samples: int, boot_profile_list: Sequence[str] = ("minimal",)) -> ClaimSuite:
    """One developer suite as a claims suite (the heavy lifting of --suite)."""
    bench_bin = _ensure_release_bench_bin()
    machine, tuning = current_machine(bench_bin)
    if name == "count":
        return count_suite(measure_counts(bench_bin))
    if name == "boot":
        docs: list[dict[str, Any]] = []
        for profile in boot_profile_list:
            argv = py_argv("run.py", "--smoke", "--profile", profile, "--json")
            print(f"$ {' '.join(argv[3:])}", flush=True)
            proc = subprocess.run(
                argv, cwd=REPO_ROOT, shell=False, capture_output=True, text=True, check=False, timeout=600
            )
            for line in reversed(proc.stdout.splitlines()):
                line = line.strip()
                if line.startswith("{"):
                    try:
                        docs.append(json.loads(line))
                        break
                    except json.JSONDecodeError:
                        continue
        return claims_suite(
            "boot",
            parse_boot_docs(boot_profile_list, docs),
            machine,
            tuning,
            "python3 -I tools/scripts/bench.py --suite boot",
        )
    if name == "footprint":
        return claims_suite(
            "footprint",
            footprint_claims(BOOT_PROFILES),
            machine,
            tuning,
            "python3 -I tools/scripts/bench.py --suite footprint",
        )
    if name == "render":
        return claims_suite(
            "render", render_claims(samples), machine, tuning, "python3 -I tools/scripts/bench.py --suite render"
        )
    if name == "micro":
        out_path = capture_linux_baseline("default", REPO_ROOT / RESULTS_DIR_REL, max(4, samples))
        return suite_from_toml(out_path.read_text(encoding="utf-8"))
    raise SystemExit(f"unknown suite {name!r}; expected: {', '.join(SUITE_NAMES)}")


def run_suites_plain(
    suites: Sequence[str],
    samples: int,
    boot_profile_list: Sequence[str],
    compare_mode: str,
    threshold_pct: float,
    save: bool,
    results_dir: Path,
    out: Callable[[str], None] = print,
) -> int:
    """Capture each suite, save it, compare, print the regression table. Gate exit code."""
    gate_ok = True
    for name in suites:
        out(c(A_KEY + "+bold", f"── suite {name} ──────────────────────────────"))
        try:
            candidate = capture_suite(name, samples, boot_profile_list)
        except (RuntimeError, SystemExit) as exc:
            out(c(A_ERR, f"  ✗ {exc}"))
            gate_ok = False
            continue
        baseline, note = pick_baseline(candidate, compare_mode, results_dir=results_dir)
        out(c(A_DIM, f"  baseline: {note}"))
        if save:
            path = save_suite(candidate, results_dir)
            out(c(A_DIM, f"  saved {rel(path)}"))
        rows, ok = build_report(candidate, baseline, threshold_pct=threshold_pct)
        out(report_plain_table(rows))
        if not ok:
            gate_ok = False
            out(c(A_ERR, "  ✗ regression beyond the threshold"))
        out("")
    return 0 if gate_ok else 1


# ---------- suite CLI/TUI ----------

SUITE_DETAIL = {
    "micro": "process-launch, ring, IPC, sched, paging and I/O baselines of the host (the Linux baseline)",
    "count": "deterministic callgrind/DHAT counts of the det-workload — gates anywhere (ADR-019)",
    "boot": "QEMU/KVM boot checks per profile: total and per-marker times from run.py --smoke",
    "footprint": "kernel ELF PT_LOAD file/mem bytes per profile via cargo xtask size",
    "render": "sol-render render_bench frame times (wall time, informational)",
}


def expand_suites(values: Sequence[str] | None) -> tuple[str, ...]:
    out: list[str] = []
    for raw in values or ():
        for item in raw.split(","):
            name = item.strip()
            if not name:
                continue
            if name == "all":
                for suite in SUITE_NAMES:
                    if suite not in out:
                        out.append(suite)
                continue
            if name not in SUITE_NAMES:
                raise SystemExit(f"unknown suite {name!r}; expected: {', '.join(SUITE_NAMES)} or all")
            if name not in out:
                out.append(name)
    return tuple(out)


def parse_boot_profile_arg(value: str) -> tuple[str, ...]:
    if value.strip() == "all":
        return BOOT_PROFILES
    out = []
    for item in value.split(","):
        profile = item.strip()
        if not profile:
            continue
        if profile not in BOOT_PROFILES:
            raise SystemExit(f"unknown boot profile {profile!r}; expected: {', '.join(BOOT_PROFILES)} or all")
        if profile not in out:
            out.append(profile)
    return tuple(out) or ("minimal",)


def suite_json_doc(
    name: str, saved: str | None, baseline_note: str, rows: Sequence[ReportRow], gate_ok: bool
) -> dict[str, Any]:
    return {
        "suite": name,
        "saved": saved,
        "baseline_note": baseline_note,
        "rows": [
            {
                "id": row.claim_id,
                "kind": row.metric_kind,
                "base_p50": row.base_p50,
                "cand_p50": row.cand_p50,
                "delta_pct": round(row.delta_pct, 2),
                "base_p99": row.base_p99,
                "cand_p99": row.cand_p99,
                "unit": row.unit,
                "verdict": row.verdict,
            }
            for row in rows
        ],
        "gate_ok": gate_ok,
    }


def run_suites_json(args: argparse.Namespace) -> int:
    """--suite … --json: capture, save, compare, print one JSON document per run."""
    names = expand_suites(args.suite)
    results_dir = (args.results_dir_path or (REPO_ROOT / RESULTS_DIR_REL)).resolve()
    gate_ok = True
    docs: list[dict[str, Any]] = []
    for name in names:
        try:
            candidate = capture_suite(name, args.samples, parse_boot_profile_arg(args.boot_profiles))
        except (RuntimeError, SystemExit) as exc:
            docs.append({"suite": name, "error": str(exc), "gate_ok": False})
            gate_ok = False
            continue
        # pick before saving: the candidate must never become its own baseline
        baseline, note = pick_baseline(
            candidate,
            args.compare_with,
            results_dir=results_dir,
            explicit=Path(args.compare_with) if args.compare_with.endswith(".toml") else None,
        )
        saved = None
        if args.save:
            saved = rel(save_suite(candidate, results_dir))
        rows, ok = build_report(candidate, baseline, threshold_pct=args.threshold_pct)
        gate_ok = gate_ok and ok
        docs.append(suite_json_doc(name, saved, note, rows, ok))
    dump_json({"tool": "bench", "suites": docs, "gate_ok": gate_ok})
    return 0 if gate_ok else 1


def make_suite_fields(args: argparse.Namespace) -> list[Field]:
    return [
        Field(
            "samples",
            "Samples per claim",
            "int",
            args.samples,
            minimum=1,
            maximum=512,
            help="micro/render: how often each measurement repeats (boot: how many boot runs per profile)",
        ),
        Field(
            "boot_profiles",
            "Boot profiles",
            "choice",
            args.boot_profiles,
            choices=[("minimal (fast)", "minimal"), ("desktop,debug", "desktop,debug"), ("all three", "all")],
            help="which profiles the boot suite checks; desktop/debug need those images built",
        ),
        Field(
            "threshold_pct",
            "Regression threshold (%)",
            "int",
            int(args.threshold_pct),
            minimum=1,
            maximum=500,
            help="a p50 beyond this counts as REGRESSION (counts gate anywhere; wall times only on this machine)",
        ),
        Field(
            "compare_with",
            "Compare with",
            "choice",
            args.compare_with,
            choices=[
                ("auto (same machine, else nearest)", "auto"),
                ("same machine only", "same-machine"),
                ("nearest machine (informational wall times)", "nearest"),
                ("nothing", "none"),
            ],
            help="baselines come from tools/bench/baselines plus the local results DB",
        ),
        Field(
            "save",
            "Save into results DB",
            "bool",
            args.save,
            help="writes the captured suite under build/bench/results as the next run's same-machine baseline",
        ),
    ]


def run_suites_tui(
    args: argparse.Namespace,
    *,
    app: Any = None,
    runner: Callable[..., list[StepResult]] | None = None,
) -> int:
    """Suites → options → live steps → the regression table, until the user quits."""
    app = app or App()
    at_pick = True
    chosen: list[str] = []
    fields = make_suite_fields(args)
    while True:
        if at_pick:
            picked = app.run(
                partial(
                    multiselect,
                    title="Soliton bench",
                    rows=[
                        Choice(n, SUITE_DETAIL[n], hint="count" if n == "count" or n == "footprint" else "wall time")
                        for n in SUITE_NAMES
                    ],
                    checked=set(expand_suites(args.suite)) or {"footprint", "count"},
                    presets=(
                        Preset("fast", "footprint + boot", lambda: {"footprint", "boot"}),
                        Preset("det", "deterministic counts", lambda: {"count", "footprint"}),
                        Preset("everything", "all suites", lambda: set(SUITE_NAMES)),
                    ),
                    subtitle="Counts gate anywhere; wall times gate on this machine only (ADR-019)",
                )
            )
            if picked is None:
                return 0
            action, chosen_set = picked
            if action == "quit":
                return 0
            if action == "back":
                continue
            chosen = [n for n in SUITE_NAMES if n in chosen_set]
            if not chosen:
                continue
        at_pick = True
        picked = list(chosen)

        def suite_preview(fs: Sequence[Field], _picked=picked) -> str:
            threshold = next(f.value for f in fs if f.key == "threshold_pct")
            mode = next(f.value for f in fs if f.key == "compare_with")
            return f"{', '.join(_picked)}\nthreshold {threshold}% · compare {mode}"

        action = app.run(partial(form, title="Bench options", fields=fields, primary="Plan", preview=suite_preview))
        if action == "quit":
            return 0
        if action == "back":
            at_pick = True
            continue
        values = {f.key: f.value for f in fields}
        samples, threshold = int(values["samples"]), int(values["threshold_pct"])
        compare_mode = str(values["compare_with"])
        save = bool(values["save"])
        boot_profile_list = parse_boot_profile_arg(str(values["boot_profiles"]))
        steps = []
        for name in chosen:
            argv = py_argv(
                "bench.py",
                "--suite",
                name,
                "--samples",
                str(samples),
                "--boot-profiles",
                ",".join(boot_profile_list),
                "--compare-with",
                compare_mode,
                "--threshold-pct",
                str(threshold),
                *(("--no-save",) if not save else ()),
                "--json",
            )
            tools = ("cargo", "valgrind") if name == "count" else ("cargo",)
            steps.append(Step(f"{name} suite", argv, tools=tools))
        run = runner or (lambda **kw: list(app.run(partial(run_steps_live, **kw))))
        run_steps_res = run(steps=steps, title=f"Benching — {', '.join(chosen)}", cwd=REPO_ROOT, stop_on_fail=False)
        docs: list[dict[str, Any]] = []
        for result in run_steps_res:
            start = result.output.find("{")
            if start < 0:
                continue
            try:
                docs.append(json.loads(result.output[start:]))
            except json.JSONDecodeError:
                continue
        gate_ok = bool(docs) and all(doc.get("gate_ok") for doc in docs) and len(docs) == len(steps)
        rows: list[ReportRow] = []
        for doc in docs:
            for row in doc.get("rows", []):
                rows.append(
                    ReportRow(
                        claim_id=row["id"],
                        workload="",
                        metric_kind=row["kind"],
                        unit=row["unit"],
                        base_p50=row["base_p50"],
                        cand_p50=row["cand_p50"],
                        delta_pct=row["delta_pct"],
                        base_p99=row["base_p99"],
                        cand_p99=row["cand_p99"],
                        verdict=row["verdict"],
                    )
                )
        notes = [doc.get("baseline_note", "") for doc in docs]
        while True:
            table_rows, attrs = report_rows_for_table(rows)
            app.run(
                partial(
                    table,
                    title=f"Regression report — {', '.join(chosen)}",
                    headers=list(REPORT_HEADERS),
                    rows=table_rows,
                    aligns="<lrrrrrrl>",
                    row_attrs=attrs,
                    subtitle="; ".join(n for n in notes if n) or None,
                )
            )
            act = app.run(
                partial(
                    confirm,
                    title=f"Result — {'GATES OK' if gate_ok else 'REGRESSION'}",
                    lines=[],
                    buttons=(("again", "Again"), ("suites", "Suites"), ("quit", "Quit")),
                    danger=not gate_ok,
                )
            )
            if act == "quit":
                return 0 if gate_ok else 1
            if act == "again":
                break  # re-run the same steps
            at_pick = True  # back to the suite picker
            break
        continue


# ---------- Self-test (`--selftest`) ----------


def _fixture_suite(
    hostname: str,
    cpu_model: str,
    wall_p50: float,
    count_p50: float,
    include_wall: bool = True,
) -> ClaimSuite:
    claims: list[ClaimEntry] = []
    if include_wall:
        claims.append(
            ClaimEntry(
                id="null_syscall",
                workload="Linux getpid null syscall",
                budget_ref="kernel_handle_op",
                metric_kind="wall_time",
                direction="lower",
                status="ok",
                reason="",
                reproduce="python3 -I tools/scripts/bench.py --baseline linux --config default",
                distribution=Distribution(
                    samples=100,
                    min=wall_p50 * 0.9,
                    p50=wall_p50,
                    p95=wall_p50 * 1.1,
                    p99=wall_p50 * 1.2,
                    max=wall_p50 * 1.4,
                    mean=wall_p50 * 1.02,
                    unit="ns",
                ),
            )
        )
    claims.append(
        ClaimEntry(
            id="det_instructions",
            workload="Deterministic callgrind instruction count",
            budget_ref="det_count_gate",
            metric_kind="count",
            direction="lower",
            status="ok",
            reason="",
            reproduce="python3 -I tools/scripts/bench.py --count-gate",
            distribution=Distribution(
                samples=1,
                min=count_p50,
                p50=count_p50,
                p95=count_p50,
                p99=count_p50,
                max=count_p50,
                mean=count_p50,
                unit="instructions",
            ),
        )
    )
    return ClaimSuite(
        schema_version=CLAIM_SCHEMA_VERSION,
        captured_utc="2026-12-03T00:00:00Z",
        git_commit="deadbeef",
        profile="linux-default",
        machine=MachineIdentity(
            hostname=hostname,
            cpu_model=cpu_model,
            logical_cores=4,
            physical_cores=2,
            ram_mib=16384,
            kernel="Linux 7.3.6-arch1-1",
            os="linux",
            arch="x86_64",
        ),
        tuning=TuningMetadata(
            cpu_affinity="0-3",
            process_priority="nice=0",
            io_mode="buffered",
            net_mode="default",
            perf_event_paranoid="0",
            cpu_governor="schedutil",
            mitigations="mitigated=10, not_affected=4, vulnerable=0, other=0",
            transparent_hugepage="always",
            extra_sysctls={"kernel.randomize_va_space": "2"},
        ),
        reproduce="python3 -I tools/scripts/bench.py --baseline linux --config default",
        claims=claims,
    )


def run_selftest() -> int:
    import contextlib
    import io

    """Verify quantile math, ADR-019 cross-machine gates, TOML round-trip, parsers, and tables."""
    # 1. Quantile math (positive + negative fixtures).
    dist = compute_distribution(list(range(1, 102)), "ns")
    assert dist.samples == 101
    assert math.isclose(dist.min, 1.0)
    assert math.isclose(dist.p50, 51.0)
    assert math.isclose(dist.p95, 96.0)
    assert math.isclose(dist.p99, 100.0)
    assert math.isclose(dist.max, 101.0)
    assert math.isclose(dist.mean, 51.0)

    dist4 = compute_distribution([40.0, 10.0, 30.0, 20.0], "us")
    assert math.isclose(dist4.p50, 25.0)
    assert math.isclose(dist4.p95, 38.5)
    assert math.isclose(dist4.p99, 39.7)

    dist1 = compute_distribution([42.5], "ms")
    assert math.isclose(dist1.p50, 42.5) and math.isclose(dist1.p99, 42.5)

    for bad_samples in ([], [1.0, math.nan], [1.0, math.inf]):
        rejected = False
        try:
            compute_distribution(bad_samples, "ns")
        except ValueError:
            rejected = True
        assert rejected, f"invalid samples {bad_samples!r} must be rejected"

    # 2. Claim TOML serialization + tomllib round-trip.
    host_a = _fixture_suite("host-a", "Intel i7-5500U", 400.0, 1_000_000.0)
    toml_text = suite_to_toml(host_a)
    parsed = suite_from_toml(toml_text)
    assert parsed == host_a, "TOML round-trip mismatch"

    # 3. ADR-019 negative fixture: cross-machine wall_time MUST be rejected.
    host_b = _fixture_suite("host-b", "AMD Ryzen 9", 250.0, 900_000.0)
    refused = False
    try:
        compare_suites(host_a, host_b)
    except CrossMachineWallClockError as exc:
        refused = "ADR-019" in str(exc) and "null_syscall" in str(exc)
    assert refused, "cross-machine wall_time comparison MUST fail with CrossMachineWallClockError"

    # 4. ADR-019 positive fixture: cross-machine count MUST be accepted.
    count_a = _fixture_suite("host-a", "Intel i7-5500U", 400.0, 1_000_000.0, include_wall=False)
    count_b = _fixture_suite("host-b", "AMD Ryzen 9", 250.0, 900_000.0, include_wall=False)
    count_rows = compare_suites(count_a, count_b)
    assert len(count_rows) == 1 and count_rows[0].id == "det_instructions"
    assert math.isclose(count_rows[0].ratio_p50, 0.9)

    # 5. Same-machine wall_time comparison + ratio calculation.
    host_a_cand = _fixture_suite("host-a", "Intel i7-5500U", 300.0, 1_000_000.0)
    same_rows = compare_suites(host_a, host_a_cand)
    assert len(same_rows) == 2 and math.isclose(same_rows[0].ratio_p50, 0.75)

    # 6. Table rendering (baseline + compare).
    base_table = render_baseline_table(host_a)
    assert "null_syscall" in base_table and "kernel_handle_op" in base_table and "linux-default" in base_table
    cmp_table = render_compare_table(host_a, host_a_cand, same_rows)
    assert "0.75x" in cmp_table and "null_syscall" in cmp_table

    # 7. Callgrind & hyperfine parsers (positive + negative) + ephemeral port.
    assert parse_callgrind_ir("events: Ir\nsummary: 1003216\n") == 1_003_216
    cg_rejected = False
    try:
        parse_callgrind_ir("events: Ir\nno summary here\n")
    except ValueError:
        cg_rejected = True
    assert cg_rejected, "malformed callgrind output must be rejected"

    assert parse_hyperfine_times_ms({"results": [{"measurements": [{"time_wall_clock": {"value": 0.002}}]}]}) == [2.0]
    assert parse_hyperfine_times_ms({"results": [{"times": [0.005]}]}) == [5.0]
    port = allocate_ephemeral_port()
    assert 1024 <= port <= 65535

    # 8. fio latency parser: accepts O_SYNC (sync.lat_ns.N == 0), rejects uncaptured fsync.
    fio_ok = parse_fio_lat_distribution(
        {
            "jobs": [
                {
                    "write": {
                        "clat_ns": {
                            "N": 120,
                            "min": 8_000_000,
                            "max": 25_000_000,
                            "mean": 15_000_000.0,
                            "percentile": {
                                "50.000000": 14_000_000,
                                "95.000000": 22_000_000,
                                "99.000000": 24_000_000,
                            },
                        }
                    },
                    "sync": {"lat_ns": {"N": 0}},
                }
            ]
        },
        "write",
    )
    assert fio_ok is not None
    assert fio_ok.samples == 120 and math.isclose(fio_ok.p50, 14_000.0) and fio_ok.unit == "us"
    assert (
        parse_fio_lat_distribution(
            {"jobs": [{"write": {"clat_ns": {"N": 0}}, "sync": {"lat_ns": {"N": 0}}}]},
            "write",
        )
        is None
    )
    fio_dropped_sync = False
    try:
        parse_fio_lat_distribution(
            {
                "jobs": [
                    {
                        "write": {"clat_ns": {"N": 218, "min": 70_000, "max": 370_000, "mean": 170_000.0}},
                        "sync": {"lat_ns": {"N": 218, "min": 3_000_000, "max": 19_000_000, "mean": 9_000_000.0}},
                    }
                ]
            },
            "write",
        )
    except ValueError as exc:
        fio_dropped_sync = "sync.lat_ns" in str(exc)
    assert fio_dropped_sync, "fio payload with uncaptured sync.lat_ns MUST be rejected"

    # 9. DHAT real heap-allocation parser: positive, hot-loop regression detection, fail-closed missing symbol.
    dhat_clean = parse_dhat_allocations(
        {
            "ftbl": [
                "0x100: malloc (vgpreload_dhat.so)",
                "0x200: soliton_bench::det_workload::run_det_workload (in soliton-bench)",
                "0x300: std::rt::lang_start (in soliton-bench)",
            ],
            "pps": [
                {"tbk": 260, "tb": 37_277, "fs": [0, 1]},
                {"tbk": 16, "tb": 3_954, "fs": [0, 2]},
            ],
        }
    )
    assert dhat_clean.total_blocks == 276 and dhat_clean.total_bytes == 41_231
    assert dhat_clean.workload_blocks == 260 and dhat_clean.workload_bytes == 37_277
    assert dhat_clean.ring_hot_loop_blocks == 0 and dhat_clean.ring_hot_loop_bytes == 0

    dhat_hot_alloc = parse_dhat_allocations(
        {
            "ftbl": [
                "0x100: malloc (vgpreload_dhat.so)",
                "0x200: soliton_bench::det_workload::run_ring_hot_loop (in soliton-bench)",
                "0x300: soliton_bench::det_workload::run_det_workload (in soliton-bench)",
            ],
            "pps": [
                {"tbk": 4, "tb": 256, "fs": [0, 1, 2]},
                {"tbk": 100, "tb": 12_000, "fs": [0, 2]},
            ],
        }
    )
    assert dhat_hot_alloc.ring_hot_loop_blocks == 4 and dhat_hot_alloc.ring_hot_loop_bytes == 256
    assert dhat_hot_alloc.workload_blocks == 104

    dhat_stripped = False
    try:
        parse_dhat_allocations(
            {
                "ftbl": ["0x100: malloc (vgpreload_dhat.so)", "0x200: ??? (in soliton-bench)"],
                "pps": [{"tbk": 276, "tb": 41_231, "fs": [0, 1]}],
            }
        )
    except ValueError as exc:
        dhat_stripped = DET_WORKLOAD_SYMBOL in str(exc)
    assert dhat_stripped, "DHAT output missing run_det_workload symbol MUST fail closed"

    # 10. Schema & enum validation in suite_from_toml and compare_suites (fail-closed ADR-019).
    invalid_toml_cases = [
        ("unknown metric_kind", toml_text.replace('metric_kind = "wall_time"', 'metric_kind = "wall_clock"', 1)),
        ("unknown profile", toml_text.replace('profile = "linux-default"', 'profile = "unknown-profile"', 1)),
        ("bad schema_version", toml_text.replace("schema_version = 1", "schema_version = 99", 1)),
        ("unknown direction", toml_text.replace('direction = "lower"', 'direction = "sideways"', 1)),
        ("unknown status", toml_text.replace('status = "ok"', 'status = "skipped"', 1)),
        ("ok with samples=0", toml_text.replace("samples = 100", "samples = 0", 1)),
        ("not_run without reason", toml_text.replace('status = "ok"', 'status = "not_run"', 1)),
        ("non-finite p50", toml_text.replace("p50 = 400.0", "p50 = nan", 1)),
        (
            "duplicate claim id",
            toml_text.replace('id = "det_instructions"', 'id = "null_syscall"', 1),
        ),
    ]
    for label, bad_toml in invalid_toml_cases:
        rejected = False
        try:
            suite_from_toml(bad_toml)
        except ValueError:
            rejected = True
        assert rejected, f"suite_from_toml MUST reject `{label}`"

    # Programmatic ClaimSuite with bogus metric_kind MUST NOT bypass ADR-019 in compare_suites.
    bogus_claim = ClaimEntry(
        id="null_syscall",
        workload="Linux getpid null syscall",
        budget_ref="kernel_handle_op",
        metric_kind="wall_clock",
        direction="lower",
        status="ok",
        reason="",
        reproduce="python3 -I tools/scripts/bench.py --baseline linux --config default",
        distribution=host_a.claims[0].distribution,
    )
    bogus_a = ClaimSuite(
        schema_version=host_a.schema_version,
        captured_utc=host_a.captured_utc,
        git_commit=host_a.git_commit,
        profile=host_a.profile,
        machine=host_a.machine,
        tuning=host_a.tuning,
        reproduce=host_a.reproduce,
        claims=[bogus_claim],
    )
    bogus_b = ClaimSuite(
        schema_version=host_b.schema_version,
        captured_utc=host_b.captured_utc,
        git_commit=host_b.git_commit,
        profile=host_b.profile,
        machine=host_b.machine,
        tuning=host_b.tuning,
        reproduce=host_b.reproduce,
        claims=[bogus_claim],
    )
    bogus_rejected = False
    try:
        compare_suites(bogus_a, bogus_b)
    except ValueError:
        bogus_rejected = True
    assert bogus_rejected, "compare_suites MUST reject unknown metric_kind instead of failing open"

    # Direction mismatch between baseline and candidate MUST be rejected.
    flipped_claim = ClaimEntry(
        id="null_syscall",
        workload="Linux getpid null syscall",
        budget_ref="kernel_handle_op",
        metric_kind="wall_time",
        direction="higher",
        status="ok",
        reason="",
        reproduce="python3 -I tools/scripts/bench.py --baseline linux --config default",
        distribution=host_a.claims[0].distribution,
    )
    flipped_cand = ClaimSuite(
        schema_version=host_a.schema_version,
        captured_utc=host_a.captured_utc,
        git_commit=host_a.git_commit,
        profile=host_a.profile,
        machine=host_a.machine,
        tuning=host_a.tuning,
        reproduce=host_a.reproduce,
        claims=[flipped_claim],
    )
    dir_rejected = False
    try:
        compare_suites(host_a, flipped_cand)
    except ValueError as exc:
        dir_rejected = "direction mismatch" in str(exc)
    assert dir_rejected, "compare_suites MUST reject direction mismatches"

    # ---- developer suites, results DB and regression report (this section) ----
    with tempfile.TemporaryDirectory(prefix="soliton-bench-dev-") as dev_td:
        dev = Path(dev_td)

        # baseline picking: exact machine beats similarity; modes behave
        mine = _fixture_suite("this-box", "AMD Ryzen 9", 100.0, 1000.0)
        other = _fixture_suite("other-box", "Intel i7", 100.0, 1000.0)
        mine_path = save_suite(mine, dev / "results")
        saved = suite_from_toml(mine_path.read_text(encoding="utf-8"))
        assert saved.machine == mine.machine
        validate_suite(saved)
        candidate = _fixture_suite("this-box", "AMD Ryzen 9", 110.0, 1000.0)
        assert same_host(candidate.machine, mine.machine)
        baseline, note = pick_baseline(candidate, "auto", results_dir=dev / "results")
        assert baseline is not None and baseline.machine.hostname == "this-box" and "same machine" in note, note
        baseline, note = pick_baseline(candidate, "nearest", results_dir=dev / "results")
        assert baseline is not None and baseline.machine.hostname == "this-box"
        # deterministic nearest: only the local DB, without the committed baselines
        _ = save_suite(other, dev / "results")
        sibling = _fixture_suite("xeon-box", "Intel Xeon", 100.0, 1000.0)
        _ = save_suite(sibling, dev / "results")
        stranger = _fixture_suite("third-box", "Intel Xeon", 100.0, 1000.0)
        baseline, note = pick_baseline(stranger, "auto", results_dir=dev / "results", skip_reference_baselines=True)
        assert baseline is not None and baseline.machine.hostname == "xeon-box" and "nearest machine" in note, note
        assert machine_similarity(stranger.machine, sibling.machine) > machine_similarity(
            stranger.machine, other.machine
        )

        baseline, note = pick_baseline(candidate, str(mine_path))
        assert baseline is not None and "explicit baseline" in note

        # same-machine regression report: wall times gate, direction respected
        rows, gate_ok = build_report(candidate, mine, threshold_pct=5.0)
        wall = next(r for r in rows if r.metric_kind == "wall_time")
        assert wall.verdict == "REGRESSION" and wall.delta_pct > 5.0 and not gate_ok
        rows, gate_ok = build_report(mine, mine, threshold_pct=5.0)
        assert gate_ok and all(r.verdict == "OK" for r in rows)
        improved = _fixture_suite("this-box", "AMD Ryzen 9", 80.0, 1000.0)
        rows, gate_ok = build_report(improved, mine, threshold_pct=5.0)
        assert next(r for r in rows if r.metric_kind == "wall_time").verdict == "IMPROVED" and gate_ok
        table_rows, attrs = report_rows_for_table(rows)
        assert len(table_rows) == len(rows) and attrs[0] == A_OK
        text = report_plain_table(rows)
        assert "IMPROVED" in text and "Claim" in text

        # cross machine: counts gate, wall times are informational (ADR-019)
        faster_count = _fixture_suite("third-box", "Intel Xeon", 100.0, 3000.0)
        assert not same_host(faster_count.machine, mine.machine)
        rows, gate_ok = build_report(faster_count, mine, threshold_pct=5.0)
        count_row = next(r for r in rows if r.metric_kind == "count")
        wall_row = next(r for r in rows if r.metric_kind == "wall_time")
        assert count_row.verdict == "REGRESSION" and not gate_ok, count_row.verdict
        assert wall_row.verdict == "info" and wall_row.delta_pct == 0.0
        doc = report_json_doc(faster_count, mine, rows, gate_ok, "nearest machine")
        assert doc["gate_ok"] is False and doc["baseline"]["machine"] == mine.machine.short_id()

        # boot claims: totals, marker slugs, failed-run accounting
        good = {
            "tool": "run",
            "ok": True,
            "profile": "minimal",
            "state": "exited",
            "elapsed_s": 1.5,
            "markers": [
                {"marker": "M0 ok", "forbidden": False, "found": True, "at_s": 1.2},
                {"marker": "gop: unavailable", "forbidden": True, "found": False},
            ],
        }
        slow = dict(good, elapsed_s=2.5, markers=[{"marker": "M0 ok", "forbidden": False, "found": True, "at_s": 2.2}])
        bad = dict(good, ok=False, state="timeout", markers=[])
        claims = parse_boot_docs(("minimal",), [good, slow, bad])
        validate_suite(claims_suite("boot", claims, mine.machine, mine.tuning, "repro"))
        total = next(c for c in claims if c.id == "boot/minimal/total")
        assert total.status == "ok" and total.distribution.samples == 2 and total.distribution.p50 == 2000.0, (
            total.distribution
        )
        marker = next(c for c in claims if c.id == "boot/minimal/m0-ok")
        assert marker.distribution.samples == 2 and marker.distribution.unit == "ms"
        assert not any(c.id.endswith("gop-unavailable") for c in claims), "forbidden markers carry no timing"
        claims = parse_boot_docs(("minimal",), [bad])
        assert not any(c.id == "boot/minimal/total" for c in claims), "a failed run has no time to compare"
        failed = next(c for c in claims if c.id == "boot/minimal/runs_failed")
        assert failed.distribution.p50 == 1.0 and failed.direction == "lower"
        claims = parse_boot_docs(("minimal",), [])
        assert claims and claims[0].status == "not_run" and "no boot runs" in claims[0].reason

        # footprint claims: the xtask size line parser and the not_run path
        match = FOOTPRINT_LINE.search(
            "size build/kernel/soliton-minimal.elf: PT_LOAD=3 file=62526 B mem=62526 B / 2097152 B (3.0%)"
        )
        assert match and match.group(3) == "62526" and match.group(5) == "3.0"
        assert FOOTPRINT_LINE.search("no such line") is None
        missing = footprint_claims(("debug",))
        assert (
            missing[0].status == "not_run" and "no kernel ELF under build/kernel for profile debug" in missing[0].reason
        )

        def fake_size(_elf: Path) -> tuple[int, str]:
            return 0, "size x: PT_LOAD=3 file=1000 B mem=2000 B / 2097152 B (0.1%)"

        # render claims from canned bench output (units normalised to ms)
        outputs = ["fill_rect  |  1.234 ms\n\nclear: 12.5 us", "fill_rect  |  2.345 ms"]
        claims = render_claims(2, bench_runner=lambda: outputs)
        validate_suite(claims_suite("render", claims, mine.machine, mine.tuning, "repro"))
        fill = next(c for c in claims if c.id == "render/fill-rect")
        # the fixture bench output has one fill_rect line per output block, twice per canned run
        assert fill.distribution.samples == 4 and abs(fill.distribution.p50 - 1.7895) < 0.01, fill.distribution
        clear = next(c for c in claims if c.id == "render/clear")
        assert clear.distribution.p50 == 0.0125

        # count suite round-trips through the schema
        measure = CountMeasure(
            det={"ring_transfers": 1, "ops_completed": 2, "bytes_processed": 3, "checksum": 0},
            ir_count=1000,
            dhat=DhatAllocSummary(
                ring_hot_loop_blocks=0,
                ring_hot_loop_bytes=0,
                workload_blocks=4,
                workload_bytes=512,
                total_blocks=8,
                total_bytes=1024,
            ),
            failures=[],
        )
        suite = count_suite(measure)
        assert suite.profile == "count" and all(c.metric_kind == "count" for c in suite.claims)
        assert next(c for c in suite.claims if c.id == "count/bytes_processed").direction == "higher"
        validate_suite(suite_from_toml(suite_to_toml(suite)))

        # suite/profile argument parsing
        assert expand_suites(["all"]) == SUITE_NAMES
        assert expand_suites(["count", "footprint,count"]) == ("count", "footprint")
        try:
            expand_suites(["nope"])
            raise AssertionError("unknown suite accepted")
        except SystemExit as exc:
            assert "unknown suite" in str(exc)
        assert parse_boot_profile_arg("all") == BOOT_PROFILES
        assert parse_boot_profile_arg("desktop, minimal") == ("desktop", "minimal")
        try:
            parse_boot_profile_arg("huge")
            raise AssertionError("unknown boot profile accepted")
        except SystemExit as exc:
            assert "unknown boot profile" in str(exc)
        assert suite_json_doc("count", "p", "note", [], True)["gate_ok"] is True

        # a real cheap suite end to end through main(): footprint over the kernels in build/
        if any((REPO_ROOT / "build" / "kernel").glob("soliton-*.elf")):
            # first run seeds a fresh results dir (no baseline yet → no rows), second compares on this machine
            results_dir = dev / "cli-results"
            sink = io.StringIO()
            with contextlib.redirect_stdout(sink):
                code = main(["--suite", "footprint", "--json", "--results-dir", str(results_dir)])
            doc = json.loads(sink.getvalue())
            assert code == 0 and doc["gate_ok"] is True, doc
            suite_doc = doc["suites"][0]
            assert suite_doc["suite"] == "footprint" and suite_doc["saved"], suite_doc
            assert suite_doc["rows"] == [], suite_doc["rows"]
            sink = io.StringIO()
            with contextlib.redirect_stdout(sink):
                code = main(["--suite", "footprint", "--json", "--no-save", "--results-dir", str(results_dir)])
            doc = json.loads(sink.getvalue())
            suite_doc = doc["suites"][0]
            assert code == 0 and suite_doc["saved"] is None
            ids = {row["id"] for row in suite_doc["rows"]}
            assert any(i.startswith("footprint/minimal/") for i in ids), ids
            assert suite_doc["baseline_note"].startswith("same machine"), suite_doc["baseline_note"]
        try:
            main(["--suite", "nope", "--json"])
            raise AssertionError("unknown suite accepted by main")
        except SystemExit as exc:
            assert "unknown suite" in str(exc)
    print(
        "bench selftest: OK (quantiles + ADR-019 cross-machine wall refusal + "
        "cross-machine count acceptance + TOML round-trip + schema validation + parsers + tables + suites/DB/regression report)"
    )
    return 0


def cmd_compare(base_path: Path, cand_path: Path) -> int:
    try:
        base = suite_from_toml(base_path.read_text(encoding="utf-8"))
        cand = suite_from_toml(cand_path.read_text(encoding="utf-8"))
        rows = compare_suites(base, cand)
    except (CrossMachineWallClockError, ValueError, TypeError, KeyError, tomllib.TOMLDecodeError) as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1
    print(render_compare_table(base, cand, rows))
    return 0


def main(argv: Sequence[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Soliton dual Linux baseline runner, deterministic count gate, and claims comparator."
    )
    parser.add_argument(
        "--baseline",
        choices=["linux"],
        help="Capture baseline claims on this host (currently `linux`).",
    )
    parser.add_argument(
        "--config",
        choices=["default", "feature-matched", "both"],
        default="both",
        help="Linux baseline configuration profile (default: both).",
    )
    parser.add_argument(
        "--out",
        default=str(DEFAULT_OUT_DIR),
        help=f"Output directory for claim TOML files (default: {DEFAULT_OUT_DIR}).",
    )
    parser.add_argument(
        "--samples",
        type=int,
        default=DEFAULT_MICRO_SAMPLES,
        help=f"Sample count for micro-benchmarks (default: {DEFAULT_MICRO_SAMPLES}).",
    )
    parser.add_argument(
        "--count-gate",
        action="store_true",
        help="Run deterministic valgrind callgrind (Ir) & DHAT (heap allocation) count gates.",
    )
    parser.add_argument(
        "--compare",
        nargs=2,
        metavar=("BASE_TOML", "CAND_TOML"),
        help="Compare two claim TOML files (enforces ADR-019 cross-machine wall-clock refusal).",
    )
    parser.add_argument(
        "--suite",
        action="append",
        metavar="SUITE",
        help=f"Capture developer suites: {', '.join(SUITE_NAMES)} or all (repeatable/comma-separated).",
    )
    parser.add_argument(
        "--boot-profiles",
        default="minimal",
        help="Profiles for the boot suite: comma list or all (default minimal).",
    )
    parser.add_argument(
        "--results-dir",
        default=RESULTS_DIR_REL,
        help=f"Local results DB directory (default: {RESULTS_DIR_REL}).",
    )
    parser.add_argument(
        "--compare-with",
        default="auto",
        help="auto | same-machine | nearest | none | a claim TOML path (default auto).",
    )
    parser.add_argument(
        "--threshold-pct",
        type=float,
        default=10.0,
        help="Regression threshold in percent (default 10).",
    )
    parser.add_argument(
        "--no-save",
        dest="save",
        action="store_false",
        help="Do not write the captured suite into the results DB.",
    )
    parser.add_argument(
        "--tui",
        action="store_true",
        help="Force the interactive suite picker and the TUI regression table.",
    )
    parser.add_argument(
        "--selftest",
        action="store_true",
        help="Run built-in positive and negative fixture self-tests.",
    )
    add_common_flags(parser, dry_run=False)
    args = parser.parse_args(argv)
    args.results_dir_path = (
        (REPO_ROOT / args.results_dir).resolve() if not Path(args.results_dir).is_absolute() else Path(args.results_dir)
    )

    if args.selftest:
        return run_selftest()
    if args.count_gate:
        return run_count_gate()
    if args.compare:
        return cmd_compare(Path(args.compare[0]), Path(args.compare[1]))
    if args.suite:
        if args.json:
            return run_suites_json(args)
        if args.tui or (App.available() and not args.plain and sys.stdin.isatty() and sys.stdout.isatty()):
            return run_suites_tui(args)
        return run_suites_plain(
            expand_suites(args.suite),
            args.samples,
            parse_boot_profile_arg(args.boot_profiles),
            args.compare_with,
            args.threshold_pct,
            args.save,
            args.results_dir_path,
        )
    if args.baseline == "linux":
        out_dir = Path(args.out)
        if not out_dir.is_absolute():
            out_dir = (REPO_ROOT / out_dir).resolve()
        configs = ["default", "feature-matched"] if args.config == "both" else [args.config]
        for cfg in configs:
            capture_linux_baseline(cfg, out_dir, max(4, args.samples))
            if cfg != configs[-1]:
                print()
        return 0

    parser.print_help()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
