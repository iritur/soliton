#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Run the tests a change actually touches: blast radius → crates → suites → results.

The merge gate is and stays `verify.py --tier N` (ADR-024); this is the developer front-end
that picks what to run and shows what happened:

  python3 -I tools/scripts/test.py                     TUI: scope → options → plan → live → results
  python3 -I tools/scripts/test.py --crate sol-abi     one crate, nextest, results table
  python3 -I tools/scripts/test.py --classify-only     what the blast radius says would run
  python3 -I tools/scripts/test.py --tier 1 --yes      the T1 gate without dialogs
  python3 -I tools/scripts/test.py --boot minimal      crate tests + a QEMU boot check
  python3 -I tools/scripts/test.py --lints --selftests --count-gate --yes
  python3 -I tools/scripts/test.py --list              crates and the blast radius
  python3 -I tools/scripts/test.py --selftest

Suites run under cargo-nextest (libtest-JSON events, parsed per test) and fall back to
`cargo test` text output where nextest is not installed; `--runner` forces either.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tomllib
from collections.abc import Callable, Sequence
from dataclasses import dataclass, field, replace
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
    Gap,
    Header,
    PlainCancelled,
    PlainUI,
    Preset,
    Step,
    StepResult,
    c,
    confirm,
    form,
    gaps_lines,
    menu,
    multiselect,
    plan_lines,
    prerequisite_gaps,
    print_gaps,
    render_table,
    run_step,
    run_steps_live,
    run_steps_plain,
    table,
    viewer,
)
from tui.cli import (
    REPO_ROOT,
    add_common_flags,
    dump_json,
    py_argv,
    rel,
    unattended,
    wants_tui,
)

SUBTITLE = "The merge gate is verify.py --tier N; this picks what to run for the change at hand"

# ---------- workspace packages ----------


@dataclass(frozen=True)
class Package:
    name: str  # the cargo package name, what -p takes
    path: str  # repo-relative directory
    kind: str  # guest | ui | host

    @property
    def group(self) -> str:
        return {
            "kernel": "Guest kernel",
            "system": "Guest system",
            "ui": "UI framework",
            "apps": "Applications",
            "tools": "Host tools",
        }.get(self.path.split("/")[0], "Other")


def load_packages(root: Path = REPO_ROOT) -> list[Package]:
    """Every workspace member as (package name, directory, kind), in workspace order."""
    members = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8")).get("workspace", {}).get("members", [])
    out: list[Package] = []
    for member in members:
        manifest = root / member / "Cargo.toml"
        try:
            name = tomllib.loads(manifest.read_text(encoding="utf-8")).get("package", {}).get("name", "")
        except OSError:
            continue
        if not name:
            continue
        kind = "host" if member.startswith("tools/") else ("ui" if member.startswith(("ui/", "apps/")) else "guest")
        out.append(Package(name=name, path=member, kind=kind))
    return out


# ---------- blast radius ----------


def classify(base: str, worktree: str | None = None) -> dict[str, Any] | None:
    """verify.py's classification of this checkout against `base`; None when git or the script fails."""
    argv = py_argv("verify.py", "--classify", "--base", base, "--json")
    if worktree:
        argv += ["--worktree", worktree]
    try:
        proc = subprocess.run(argv, cwd=REPO_ROOT, capture_output=True, text=True, check=False, timeout=60)
    except (OSError, subprocess.TimeoutExpired):
        return None
    start = proc.stdout.find("{")  # verify.py prints pretty JSON: parse from the first brace to the end
    if start < 0:
        return None
    try:
        return json.loads(proc.stdout[start:])
    except json.JSONDecodeError:
        return None


def radius_packages(classification: dict[str, Any] | None, packages: Sequence[Package]) -> list[str]:
    """The classified directories mapped to cargo package names, in workspace order."""
    if classification is None:
        return []
    by_path = {pkg.path: pkg.name for pkg in packages}
    wanted = {by_path[path] for path in classification.get("touched_crates", []) if path in by_path}
    return [pkg.name for pkg in packages if pkg.name in wanted]


def normalise_crates(values: Sequence[str], packages: Sequence[Package]) -> tuple[str, ...]:
    """--crate values may be package names or directories; both become package names, order kept."""
    by_name = {pkg.name for pkg in packages}
    by_path = {pkg.path: pkg.name for pkg in packages}
    out: list[str] = []
    for raw in values:
        for item in raw.split(","):
            name = item.strip()
            if not name:
                continue
            resolved = by_path.get(name.rstrip("/")) or (name if name in by_name else None)
            if resolved is None:
                known = ", ".join(pkg.name for pkg in packages[:6])
                raise SystemExit(
                    f"unknown crate {name!r}; pass a package name (-p) or a member directory such as {known} …"
                )
            if resolved not in out:
                out.append(resolved)
    return tuple(out)


# ---------- suite runners ----------

NEXTEST_JSON_ENV = {"NEXTEST_EXPERIMENTAL_LIBTEST_JSON": "1"}


@dataclass
class TestCounts:
    passed: int = 0
    failed: int = 0
    skipped: int = 0
    timed_out: int = 0
    failures: list[tuple[str, str]] = field(default_factory=list)  # (test name, output tail)

    @property
    def total(self) -> int:
        return self.passed + self.failed + self.skipped + self.timed_out

    def doc(self) -> dict[str, int | list[list[str]]]:
        return {
            "passed": self.passed,
            "failed": self.failed,
            "skipped": self.skipped,
            "timed_out": self.timed_out,
            "failures": [[name, tail] for name, tail in self.failures],
        }


def parse_nextest_events(lines: Sequence[str]) -> TestCounts:
    """libtest-JSON events: `{"type":"test","event":"ok|fail|timeout|ignored|skipped","name":…}`."""
    counts = TestCounts()
    for line in lines:
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            event = json.loads(line)
        except json.JSONDecodeError:
            continue
        if event.get("type") != "test":
            continue
        name = str(event.get("name", "?"))
        kind = event.get("event")
        if kind == "ok":
            counts.passed += 1
        elif kind in ("fail", "failed"):
            counts.failed += 1
            stdout = event.get("stdout") or ""
            counts.failures.append((name, stdout.strip()[-1500:]))
        elif kind == "timeout":
            counts.timed_out += 1
            counts.failures.append((name, "timed out"))
        elif kind in ("ignored", "skipped"):
            counts.skipped += 1
    return counts


CARGO_TEST_RESULT = re.compile(r"^test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored", re.MULTILINE)
CARGO_TEST_FAILED = re.compile(r"^test (\S+) \.\.\. FAILED$", re.MULTILINE)


def parse_cargo_test(lines: Sequence[str]) -> TestCounts:
    """`cargo test` text: `test <name> ... ok|FAILED` lines plus `test result:` summaries."""
    text = "\n".join(lines)
    counts = TestCounts()
    for match in CARGO_TEST_RESULT.finditer(text):
        counts.passed += int(match.group(2))
        counts.failed += int(match.group(3))
        counts.skipped += int(match.group(4))
    for match in CARGO_TEST_FAILED.finditer(text):
        counts.failures.append((match.group(1), ""))
    if counts.failed and not counts.failures:
        counts.failures.append((f"{counts.failed} failed tests (names above in the log)", ""))
    return counts


def nextest_argv(package: str, opts: TestOptions) -> list[str]:
    argv = ["cargo", "nextest", "run", "-p", package, "--message-format", "libtest-json"]
    if opts.release:
        argv.append("--release")
    if opts.all_features:
        argv.append("--all-features")
    elif opts.features:
        argv += ["--features", opts.features]
    if opts.filter:
        argv += ["-E", opts.filter if "(" in opts.filter else f"test({opts.filter})"]
    return argv


def cargo_test_argv(package: str, opts: TestOptions) -> list[str]:
    argv = ["cargo", "test", "-p", package]
    if opts.release:
        argv.append("--release")
    if opts.all_features:
        argv.append("--all-features")
    elif opts.features:
        argv += ["--features", opts.features]
    if opts.filter:
        argv += ["--", opts.filter]
    return argv


def suite_argv(package: str, opts: TestOptions) -> list[str]:
    if opts.runner == "nextest":
        return nextest_argv(package, opts)
    return cargo_test_argv(package, opts)


def suite_env(opts: TestOptions) -> dict[str, str]:
    return dict(NEXTEST_JSON_ENV) if opts.runner == "nextest" else {}


def parse_suite_output(result: StepResult, opts: TestOptions) -> TestCounts:
    lines = result.output.splitlines()
    return parse_nextest_events(lines) if opts.runner == "nextest" else parse_cargo_test(lines)


# ---------- options ----------


def boot_profiles(value: str) -> tuple[str, ...]:
    if not value:
        return ()
    if value == "all":
        return ("minimal", "desktop", "debug")
    return tuple(p.strip() for p in value.split(",") if p.strip())


@dataclass
class TestOptions:
    runner: str = "nextest"  # nextest | cargo-test
    crates: tuple[str, ...] = ()
    filter: str = ""
    release: bool = False
    all_features: bool = False
    features: str = ""
    repeat: int = 1
    fail_fast: bool = False
    tier: int | None = None
    boot: str = ""
    lints: bool = False
    selftests: bool = False
    count_gate: bool = False
    base: str = "main"
    worktree: str | None = None


def validate(opts: TestOptions) -> list[str]:
    problems: list[str] = []
    if opts.runner not in ("nextest", "cargo-test"):
        problems.append(f"unknown runner {opts.runner!r}; expected nextest or cargo-test")
    if opts.tier is not None and opts.tier not in (0, 1, 2, 3):
        problems.append(f"tier must be 0–3 (got {opts.tier!r})")
    if opts.repeat < 1:
        problems.append("--repeat must be at least 1")
    if opts.features and ("," in opts.features.rstrip(",") is False and " " in opts.features):
        problems.append("--features takes a comma-separated list (got spaces)")
    for profile in boot_profiles(opts.boot):
        if profile not in ("minimal", "desktop", "debug"):
            problems.append(f"unknown boot profile {profile!r}; expected minimal, desktop or debug")
    runs_suites = bool(opts.crates) or opts.count_gate
    if not runs_suites and opts.tier is None and not opts.lints and not opts.selftests and not opts.boot:
        problems.append("nothing selected: pick crates, a tier gate, lints, selftests, a count gate or a boot check")
    return problems


SELFTESTS_SRC = """import runpy, sys
for script in sys.argv[1:]:
    print(f"== {script} --selftest", flush=True)
    sys.argv = [script, "--selftest"]
    try:
        runpy.run_path(script, run_name="__main__")
    except SystemExit as exit_code:
        if exit_code.code not in (0, None):
            print(f"FAILED {script}: exit {exit_code.code}", flush=True)
            raise SystemExit(1)
print(f"python selftests: {len(sys.argv) - 1} scripts green", flush=True)
"""
SELFTEST_SCRIPTS = (
    "tools/scripts/lint_no_shell.py",
    "tools/scripts/lock.py",
    "tools/scripts/image.py",
    "tools/scripts/vm.py",
    "tools/scripts/tui/selftest.py",
    "tools/scripts/build.py",
    "tools/scripts/run.py",
    "tools/scripts/test.py",
)


def plan(opts: TestOptions, packages: Sequence[Package], *, root: Path = REPO_ROOT) -> list[Step]:
    """The whole run as ordered steps: cheap feedback first, the tier gate last."""
    steps: list[Step] = []
    if opts.lints:
        steps.append(Step("cargo fmt --check", ["cargo", "fmt", "--check", "--all"], tools=("cargo",)))
        steps.append(Step("cargo xtask lint", ["cargo", "xtask", "lint"], tools=("cargo",)))
        steps.append(
            Step("clippy --workspace", ["cargo", "clippy", "--workspace", "--", "-D", "warnings"], tools=("cargo",))
        )
    for package in opts.crates:
        for attempt in range(opts.repeat):
            suffix = f" (run {attempt + 1})" if opts.repeat > 1 else ""
            steps.append(
                Step(
                    f"Tests — {package}{suffix}",
                    suite_argv(package, opts),
                    tools=("cargo",),
                    env=suite_env(opts),
                )
            )
    if opts.selftests:
        scripts = [str(root / s) for s in SELFTEST_SCRIPTS if (root / s).is_file()]
        steps.append(Step("Python selftests", [sys.executable, "-I", "-u", "-c", SELFTESTS_SRC, *scripts]))
        steps.append(Step("xtask selftest", ["cargo", "xtask", "selftest"], tools=("cargo",)))
    if opts.count_gate:
        steps.append(Step("Count gate", py_argv("bench.py", "--count-gate"), tools=("cargo", "valgrind")))
    for profile in boot_profiles(opts.boot):
        steps.append(
            Step(
                f"Boot check — {profile}",
                py_argv("run.py", "--smoke", "--profile", profile, "--json"),
                tools=("qemu-system-x86_64",),
                files=("ovmf", "limine"),
            )
        )
    if opts.tier is not None:
        argv = py_argv("verify.py", "--tier", str(opts.tier), "--base", opts.base)
        if opts.worktree:
            argv += ["--worktree", opts.worktree]
        steps.append(Step(f"Tier {opts.tier} gate (verify.py)", argv, tools=("cargo",)))
    return steps


def rerun_steps(results: Sequence[SuiteResult], opts: TestOptions) -> list[Step]:
    """One step per failed suite, filtered to exactly the tests that failed."""
    steps: list[Step] = []
    for result in results:
        names = [name for name, _tail in result.counts.failures] if result.counts else []
        if not names:
            continue
        package = result.package or ""
        if opts.runner == "nextest":
            expression = " | ".join(f"test(={name})" for name in names[:40])
            argv = ["cargo", "nextest", "run", "-p", package, "--message-format", "libtest-json", "-E", expression]
            if opts.release:
                argv.append("--release")
            env = dict(NEXTEST_JSON_ENV)
        else:
            argv = ["cargo", "test", "-p", package, "--", *names[:40]]
            if opts.release:
                argv.append("--release")
            env = {}
        steps.append(Step(f"Re-run failed — {package}", argv, tools=("cargo",), env=env))
    return steps


# ---------- results ----------


@dataclass
class SuiteResult:
    label: str
    package: str = ""
    ok: bool = False
    runner: str = ""
    counts: TestCounts | None = None
    note: str = ""
    boot: dict[str, Any] | None = None  # a boot check's run.py JSON document

    @property
    def kind(self) -> str:
        if self.boot is not None:
            return "boot"
        return "suite" if self.counts is not None else "check"


def parse_boot_output(result: StepResult) -> dict[str, Any] | None:
    """run.py --smoke --json prints one document; find it in the captured tail."""
    for line in reversed(result.output.splitlines()):
        line = line.strip()
        if line.startswith("{"):
            try:
                doc = json.loads(line)
            except json.JSONDecodeError:
                continue
            if doc.get("tool") == "run":
                return doc
    return None


def collect(results: Sequence[StepResult], opts: TestOptions) -> list[SuiteResult]:
    out: list[SuiteResult] = []
    for result in results:
        suite = SuiteResult(label=result.label, ok=result.ok, runner=opts.runner)
        if result.skipped:
            suite.note = result.note
        elif result.label.startswith("Boot check"):
            suite.boot = parse_boot_output(result)
            if suite.boot is None:
                suite.note = result.note or "no run.py JSON document in the output"
        elif result.label.startswith("Tests"):
            suite.package = next((p for p in opts.crates if f"Tests — {p}" in result.label), "")
            suite.counts = parse_suite_output(result, opts)
            if result.ok and suite.counts.failed:
                suite.ok = False
                suite.note = "the runner exited 0 but tests failed"
        else:
            suite.note = result.note
        out.append(suite)
    return out


RESULT_ROWS_HEADERS = ("Suite", "Pass", "Fail", "Skip", "Time", "Verdict")


def result_rows(
    suites: Sequence[SuiteResult], step_results: Sequence[StepResult]
) -> tuple[list[list[str]], list[str], list[str]]:
    """(rows, row attrs, verdicts) for the results table; non-suite checks render as one row each."""
    by_label = {r.label: r for r in step_results}
    rows: list[list[str]] = []
    attrs: list[str] = []
    for suite in suites:
        step = by_label.get(suite.label)
        elapsed = f"{step.elapsed_s:.2f}s" if step else ""
        if suite.kind == "boot" and suite.boot is not None:
            markers = suite.boot.get("markers", [])
            found = sum(1 for m in markers if m.get("found"))
            total = sum(1 for m in markers if not m.get("forbidden"))
            rows.append([suite.label, f"{found}/{total}", "-", "-", elapsed, "OK" if suite.ok else "FAIL"])
        elif suite.counts is not None:
            rows.append(
                [
                    suite.label,
                    str(suite.counts.passed),
                    str(suite.counts.failed + suite.counts.timed_out),
                    str(suite.counts.skipped),
                    elapsed,
                    "OK" if suite.ok else "FAIL",
                ]
            )
        else:
            verdict = "SKIP" if step and step.skipped else ("OK" if suite.ok else "FAIL")
            rows.append([suite.label, "-", "-", "-", elapsed, verdict])
        attrs.append(A_OK if suite.ok else (A_WARN if step and step.skipped else A_ERR))
    return rows, attrs, []


def failure_lines(suites: Sequence[SuiteResult]) -> list[str]:
    out: list[str] = []
    for suite in suites:
        if suite.kind == "boot" and suite.boot is not None and not suite.ok:
            note = suite.boot.get("note", "")
            missing = [
                m["marker"] for m in suite.boot.get("markers", []) if not m.get("forbidden") and not m.get("found")
            ]
            out.append(f"── {suite.label}")
            if note:
                out.append(f"   {note}")
            if missing:
                out.append("   missing: " + ", ".join(repr(m) for m in missing))
        for name, tail in suite.counts.failures if suite.counts else []:
            out.append(f"── {suite.label} · {name}")
            if tail:
                out.extend(tail.splitlines()[-12:])
    return out


def summary_lines(suites: Sequence[SuiteResult]) -> str:
    passed = sum(1 for s in suites if s.ok)
    failed_tests = sum(s.counts.failed + s.counts.timed_out for s in suites if s.counts)
    total_tests = sum(s.counts.total for s in suites if s.counts)
    return f"{passed}/{len(suites)} steps OK · {total_tests - failed_tests}/{total_tests} tests passed"


# ---------- options form ----------

TIER_CHOICES = [("off", "off"), ("0", "0"), ("1", "1"), ("2", "2"), ("3", "3")]
BOOT_CHOICES = [("off", "off"), ("minimal", "minimal"), ("desktop,debug", "desktop,debug"), ("all", "all three")]


def make_fields(opts: TestOptions) -> list[Field]:
    return [
        Field(
            "runner",
            "Runner",
            "choice",
            opts.runner,
            choices=[("cargo-nextest (per-test JSON events)", "nextest"), ("cargo test (text output)", "cargo-test")],
            help="nextest needs cargo-nextest on PATH; the fallback parses cargo test's text output",
        ),
        Field(
            "filter",
            "Test filter",
            "text",
            opts.filter,
            placeholder="(all tests)",
            help="nextest: a substring, or a full -E filterset when it contains '('. cargo test: a substring.",
        ),
        Field("release", "Release build", "bool", opts.release, help="compile the test binaries in release mode"),
        Field("all_features", "All features", "bool", opts.all_features),
        Field(
            "features", "Features", "text", opts.features, placeholder="(none)", help="comma-separated cargo features"
        ),
        Field(
            "repeat",
            "Repeat each suite",
            "int",
            opts.repeat,
            minimum=1,
            maximum=20,
            help="run every suite N times (flakiness hunting)",
        ),
        Field("fail_fast", "Stop on first failure", "bool", opts.fail_fast),
        Field(
            "tier",
            "Tier gate (verify.py)",
            "choice",
            "off" if opts.tier is None else str(opts.tier),
            choices=TIER_CHOICES,
            help="runs the authoritative gate last; T3 boots all three profiles in QEMU",
        ),
        Field(
            "boot",
            "Boot check",
            "choice",
            opts.boot or "off",
            choices=BOOT_CHOICES,
            help="run.py --smoke on the current images after the tests",
        ),
        Field(
            "lints",
            "Lints",
            "bool",
            opts.lints,
            help="cargo fmt --check, cargo xtask lint, clippy --workspace -D warnings",
        ),
        Field(
            "selftests",
            "Selftests",
            "bool",
            opts.selftests,
            help="every Python tool's --selftest plus cargo xtask selftest",
        ),
        Field(
            "count_gate",
            "Count gate",
            "bool",
            opts.count_gate,
            help="bench.py --count-gate: valgrind instruction/heap counts must hold",
        ),
        Field("base", "Blast-radius base", "text", opts.base, help="git ref the diff is classified against"),
    ]


def options_from_fields(fields: Sequence[Field], base: TestOptions) -> TestOptions:
    v = {f.key: f.value for f in fields}

    def text(key: str, fallback: str) -> str:
        value = str(v.get(key, "")).strip()
        return value or fallback

    tier = str(v["tier"])
    return replace(
        base,
        runner=str(v["runner"]),
        filter=str(v["filter"]).strip(),
        release=bool(v["release"]),
        all_features=bool(v["all_features"]),
        features=str(v["features"]).strip(),
        repeat=int(v["repeat"]),
        fail_fast=bool(v["fail_fast"]),
        tier=None if tier == "off" else int(tier),
        boot="" if str(v["boot"]) == "off" else str(v["boot"]),
        lints=bool(v["lints"]),
        selftests=bool(v["selftests"]),
        count_gate=bool(v["count_gate"]),
        base=text("base", base.base),
    )


def preview_with(opts: TestOptions, fields: Sequence[Field]) -> str:
    """The plan preview; `opts` carries the scope (the crates are chosen in the menu, not a field)."""
    opts = options_from_fields(fields, opts)
    steps = plan(opts, load_packages())
    first = ", ".join(step.label.split(" — ")[0] for step in steps[:5])
    lines = [f"{len(steps)} step(s): {first}" + (" …" if len(steps) > 5 else "")]
    if opts.crates:
        lines.append("crates: " + ", ".join(opts.crates))
    return "\n".join(lines[:4])


# ---------- scope helpers ----------


def scope_packages(
    opts: TestOptions, packages: Sequence[Package], classification: dict[str, Any] | None
) -> tuple[str, ...]:
    """The crates a scope selects; an explicit --crate list always wins."""
    if opts.crates:
        return opts.crates
    return tuple(radius_packages(classification, packages))


def crate_choices(
    packages: Sequence[Package], checked: set[str], classification: dict[str, Any] | None
) -> list[Choice | Header]:
    rows: list[Choice | Header] = []
    group: str | None = None
    for pkg in packages:
        if pkg.group != group:
            group = pkg.group
            rows.append(Header(group, f"{sum(1 for p in packages if p.group == group)} crates"))
        in_radius = classification is not None and pkg.name in radius_packages(classification, packages)
        rows.append(
            Choice(
                pkg.name,
                pkg.name,
                hint=rel(Path(pkg.path)) + (" · in blast radius" if in_radius else ""),
                badge="ok" if in_radius else "",
            )
        )
    return rows


def radius_presets(packages: Sequence[Package], classification: dict[str, Any] | None) -> tuple[Preset, ...]:
    radius = set(radius_packages(classification, packages))
    return (
        Preset("radius", "blast radius", lambda: radius),
        Preset("guest", "guest crates", lambda: {p.name for p in packages if p.kind == "guest"}),
        Preset("ui", "ui crates", lambda: {p.name for p in packages if p.kind == "ui"}),
        Preset("host", "host tools", lambda: {p.name for p in packages if p.kind == "host"}),
        Preset("all", "everything", lambda: {p.name for p in packages}),
    )


def classify_note(classification: dict[str, Any] | None) -> list[tuple[str, str]]:
    if classification is None:
        return [("  (blast radius unavailable: git or verify.py failed — pick crates by hand)", A_WARN)]
    classes = ", ".join(classification.get("classes", []))
    tier = classification.get("min_tier", "?")
    review = " · needs security review" if classification.get("security_review") else ""
    return [(f"  blast radius: {classes} · minimum tier {tier}{review}", A_DIM)]


def summary_or(opts: TestOptions) -> str:
    parts = []
    if opts.crates:
        parts.append(f"{len(opts.crates)} crate(s)")
    if opts.tier is not None:
        parts.append(f"tier {opts.tier}")
    if boot_profiles(opts.boot):
        parts.append("boot " + ",".join(boot_profiles(opts.boot)))
    if opts.lints:
        parts.append("lints")
    if opts.selftests:
        parts.append("selftests")
    if opts.count_gate:
        parts.append("count gate")
    if opts.release:
        parts.append("release")
    return " · ".join(parts) or "checks only"


# ---------- TUI ----------


def run_and_report(
    app: Any,
    opts: TestOptions,
    steps: Sequence[Step],
    *,
    runner: Callable[..., list[StepResult]] | None = None,
) -> tuple[int, bool]:
    """Run the plan live, show the results table and the action buttons. (code, again)"""
    run = runner or (lambda **kw: list(app.run(partial(run_steps_live, **kw))))
    step_results = run(steps=steps, title=f"Testing — {summary_or(opts)}", cwd=REPO_ROOT, stop_on_fail=opts.fail_fast)
    suites = collect(step_results, opts)
    while True:
        rows, row_attrs, _ = result_rows(suites, step_results)
        app.run(
            partial(
                table,
                title=f"Results — {summary_lines(suites)}",
                headers=list(RESULT_ROWS_HEADERS),
                rows=rows,
                aligns="<rrrr>r",
                row_attrs=row_attrs,
            )
        )
        failures = failure_lines(suites)
        buttons: list[tuple[str, str]] = []
        if failures:
            buttons.append(("failures", "Failures"))
        if any(s.counts and s.counts.failures for s in suites):
            buttons.append(("rerun", "Re-run failed"))
        buttons += [("again", "Again"), ("scope", "Scope"), ("quit", "Quit")]
        act = app.run(
            partial(
                confirm, title="Test result", lines=[], buttons=tuple(buttons), danger=not all(s.ok for s in suites)
            )
        )
        if act == "failures":
            app.run(partial(viewer, title="Failures", lines=failures, wrap=True))
        elif act == "rerun":
            rerun = rerun_steps(suites, opts)
            more = run(steps=rerun, title="Re-run failed", cwd=REPO_ROOT, stop_on_fail=False)
            suites = collect([*step_results, *more], opts)
        elif act == "again" or act == "scope":
            return 0, True
        else:
            return 0 if all(s.ok for s in suites) else 1, False


def run_tui(
    opts: TestOptions,
    args: argparse.Namespace,
    *,
    app: Any = None,
    packages: Sequence[Package] | None = None,
    classification: dict[str, Any] | None = None,
) -> int:
    """Scope → options → plan → live steps → results table, until the user quits."""
    app = app or App()
    packages = packages if packages is not None else load_packages()
    classification = classification if classification is not None else classify(opts.base, opts.worktree)
    crates_chosen = bool(opts.crates)
    while True:
        if not crates_chosen:
            key = app.run(
                partial(
                    menu,
                    title="Soliton test",
                    choices=[
                        Choice(
                            "radius",
                            "Blast radius",
                            hint=", ".join(classification.get("touched_crates", [])) or "no changes vs base"
                            if classification
                            else "classification unavailable",
                            badge="ok" if classification else "warn",
                            detail="verify.py classifies the diff: the crates it touches are selected, "
                            "and the classes' minimum tier is shown in the plan.",
                        ),
                        Choice("pick", "Pick crates…", detail="multiselect over every workspace member"),
                        Choice("all", "All crates", hint=f"{len(packages)} packages"),
                        Choice(
                            "none", "Checks only", detail="no crate suites: lints, selftests, count gate, boot, tier"
                        ),
                    ],
                    subtitle=SUBTITLE,
                )
            )
            if key is None:
                return 0
            if key == "radius":
                opts = replace(opts, crates=tuple(radius_packages(classification, packages)))
            elif key == "all":
                opts = replace(opts, crates=tuple(p.name for p in packages))
            elif key == "pick":
                checked = set(radius_packages(classification, packages))
                picked = app.run(
                    partial(
                        multiselect,
                        title="Crates to test",
                        rows=crate_choices(packages, checked, classification),
                        checked=checked,
                        presets=radius_presets(packages, classification),
                        subtitle=SUBTITLE,
                    )
                )
                if picked is None:
                    continue
                action, chosen = picked
                if action == "quit":
                    return 0
                if action == "back":
                    continue
                opts = replace(opts, crates=tuple(p.name for p in packages if p.name in chosen))
            else:
                opts = replace(opts, crates=())
        crates_chosen = True
        fields = make_fields(opts)
        action = app.run(
            partial(
                form,
                title="Test options",
                fields=fields,
                subtitle=SUBTITLE,
                primary="Plan",
                preview=partial(preview_with, opts),
            )
        )
        if action == "quit":
            return 0
        if action == "back":
            crates_chosen = False
            continue
        opts = options_from_fields(fields, opts)
        while True:
            steps = plan(opts, packages)
            problems = validate(opts)
            gaps = prerequisite_gaps(steps)
            lines = [
                *((f"  ✗ {problem}", A_ERR) for problem in problems),
                *gaps_lines(gaps),
                *classify_note(classification),
                ("", A_NORMAL),
                *plan_lines(steps),
            ]
            choice = app.run(
                partial(
                    confirm,
                    title="Test plan",
                    lines=lines,
                    buttons=(("ok", "Run"), ("back", "Options"), ("scope", "Scope"), ("quit", "Quit")),
                    subtitle=summary_or(opts),
                    danger=bool(problems) or bool(gaps),
                )
            )
            if choice == "quit":
                return 0
            if choice == "scope":
                crates_chosen = False
                break
            if choice == "back" or problems:
                continue
            code, again = run_and_report(app, opts, steps)
            if not again:
                return code
            break


# ---------- plain ----------


def run_plain(
    opts: TestOptions,
    args: argparse.Namespace,
    *,
    packages: Sequence[Package] | None = None,
    classification: dict[str, Any] | None = None,
    ui: PlainUI | None = None,
    out: Callable[[str], None] = print,
    runner: Callable[..., list[StepResult]] | None = None,
) -> int:
    """Numbered prompts when somebody can answer; otherwise straight to the plan."""
    packages = packages if packages is not None else load_packages()
    classification = classification if classification is not None else classify(opts.base, opts.worktree)
    ui = ui or (None if unattended(args) else PlainUI())
    steps: list[Step] = []
    problems: list[str] = []
    gaps: list[Gap] = []
    if ui is not None:
        try:
            while True:
                if not opts.crates:
                    key = ui.menu(
                        "Soliton test",
                        [
                            Choice(
                                "radius",
                                "Blast radius",
                                hint=", ".join(classification.get("touched_crates", [])) if classification else "",
                            ),
                            Choice("pick", "Pick crates…"),
                            Choice("all", "All crates"),
                            Choice("none", "Checks only"),
                        ],
                        subtitle=SUBTITLE,
                        default="radius",
                    )
                    if key is None:
                        return 0
                    if key == "radius":
                        opts = replace(opts, crates=tuple(radius_packages(classification, packages)))
                    elif key == "all":
                        opts = replace(opts, crates=tuple(p.name for p in packages))
                    elif key == "pick":
                        checked = set(radius_packages(classification, packages))
                        action, chosen = ui.multiselect(
                            "Crates to test",
                            crate_choices(packages, checked, classification),
                            checked,
                            presets=radius_presets(packages, classification),
                        )
                        if action == "quit":
                            return 0
                        if action == "back":
                            continue
                        opts = replace(opts, crates=tuple(p.name for p in packages if p.name in chosen))
                    else:
                        opts = replace(opts, crates=())
                fields = make_fields(opts)
                action = ui.form(
                    "Test options", fields, subtitle=SUBTITLE, primary="Plan", preview=partial(preview_with, opts)
                )
                if action == "quit":
                    return 0
                if action == "back":
                    opts = replace(opts, crates=())
                    continue
                opts = options_from_fields(fields, opts)
                steps = plan(opts, packages)
                problems = validate(opts)
                gaps = prerequisite_gaps(steps)
                entries = [
                    *(f"✗ {problem}" for problem in problems),
                    *(entry[0] if isinstance(entry, tuple) else entry for entry in gaps_lines(gaps)),
                    *(text for text, _attr in classify_note(classification)),
                    *(entry if isinstance(entry, str) else entry[0] for entry in plan_lines(steps)),
                ]
                choice = ui.confirm(
                    "Test plan",
                    entries,
                    buttons=(("ok", "Run"), ("back", "Options"), ("quit", "Quit")),
                    subtitle=summary_or(opts),
                )
                if choice == "quit":
                    return 0
                if choice == "back":
                    opts = replace(opts, crates=())
                    continue
                break
        except PlainCancelled:
            return 0
    else:
        steps = plan(opts, packages)
        problems = validate(opts)
        gaps = prerequisite_gaps(steps)
    for text, attr in [
        *((f"✗ {problem}", A_ERR) for problem in problems),
        *gaps_lines(gaps),
        *classify_note(classification),
        *plan_lines(steps),
    ]:
        out(c(attr, text) if attr in (A_KEY, A_DIM, A_ERR) else text)
    if problems:
        return 2
    if gaps:
        print_gaps(gaps)
    if runner is not None:
        step_results = runner(steps=steps, cwd=REPO_ROOT, stop_on_fail=opts.fail_fast)
    else:
        # echo off: suite output must be captured for the per-test parsers (progress comes from the step lines)
        step_results = run_steps_plain(steps, cwd=REPO_ROOT, out=out, stop_on_fail=opts.fail_fast, echo=False)
    suites = collect(step_results, opts)
    rows, _row_attrs, _ = result_rows(suites, step_results)
    out("")
    out("\n".join(render_table(RESULT_ROWS_HEADERS, rows, aligns="<rrrr>r", indent=2)) if rows else "(nothing ran)")
    out(c(A_KEY + "+bold", summary_lines(suites)))
    failures = failure_lines(suites)
    if failures:
        out("")
        for line in failures:
            out(line)
    if not all(s.ok for s in suites):
        rerun = rerun_steps(suites, opts)
        if rerun:
            out(c(A_DIM, "re-run: " + "; ".join(step.preview() for step in rerun)))
        return 1
    return 0


# ---------- entry point ----------


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Run the tests a change actually touches: blast radius → crates → suites → results."
    )
    parser.add_argument(
        "-c",
        "--crate",
        action="append",
        metavar="CRATE",
        help="package name or member directory (repeatable/comma-separated).",
    )
    parser.add_argument("--workspace", action="store_true", help="every workspace crate.")
    parser.add_argument(
        "-f", "--filter", help="test-name substring (a full nextest -E filterset when it contains '(')."
    )
    parser.add_argument("--tier", type=int, choices=[0, 1, 2, 3], help="also run verify.py's tier gate (last).")
    parser.add_argument(
        "--boot",
        nargs="?",
        const="minimal",
        metavar="PROFILES",
        help="boot check via run.py --smoke (default minimal; comma list or 'all').",
    )
    parser.add_argument("--lints", action="store_true", help="cargo fmt --check, cargo xtask lint, clippy -D warnings.")
    parser.add_argument(
        "--selftests", action="store_true", help="every Python tool's --selftest + cargo xtask selftest."
    )
    parser.add_argument(
        "--count-gate", dest="count_gate", action="store_true", help="bench.py --count-gate (valgrind counts)."
    )
    parser.add_argument(
        "--runner",
        choices=["nextest", "cargo-test"],
        help="suite runner (default nextest, falling back to cargo test).",
    )
    parser.add_argument("--release", action="store_true", help="build the test binaries in release mode.")
    parser.add_argument("--all-features", dest="all_features", action="store_true", help="cargo --all-features.")
    parser.add_argument("--features", metavar="LIST", help="comma-separated cargo features.")
    parser.add_argument("--repeat", type=int, default=None, help="run each suite N times (default 1).")
    parser.add_argument(
        "--fail-fast", dest="fail_fast", action="store_true", help="stop the plan at the first failed step."
    )
    parser.add_argument("--base", default=None, help="blast-radius base ref (default main).")
    parser.add_argument("--worktree", metavar="PATH", help="classify/verify another checkout.")
    parser.add_argument("--classify-only", action="store_true", help="print the blast-radius classification and exit.")
    parser.add_argument("--list", action="store_true", help="list workspace crates and the blast radius, then exit.")
    parser.add_argument("--selftest", action="store_true", help="run the headless self-test.")
    add_common_flags(parser)
    return parser


def options_from_args(args: argparse.Namespace) -> TestOptions:
    packages = load_packages()
    opts = TestOptions(base=args.base if args.base is not None else "main")
    if args.runner:
        opts.runner = args.runner
    opts.worktree = args.worktree
    if args.crate:
        opts.crates = normalise_crates(args.crate, packages)
    if args.workspace:
        opts.crates = tuple(p.name for p in packages)
    if args.filter:
        opts.filter = args.filter.strip()
    if args.tier is not None:
        opts.tier = args.tier
    if args.boot is not None:
        opts.boot = args.boot
    opts.lints = args.lints
    opts.selftests = args.selftests
    opts.count_gate = args.count_gate
    opts.release = args.release
    opts.all_features = args.all_features
    if args.features:
        opts.features = args.features.strip()
    if args.repeat is not None:
        opts.repeat = args.repeat
    opts.fail_fast = args.fail_fast
    return opts


def classification_doc(classification: dict[str, Any] | None) -> dict[str, Any]:
    return classification if classification is not None else {"error": "classification unavailable"}


def list_output(args: argparse.Namespace) -> int:
    packages = load_packages()
    classification = classify(args.base or "main", args.worktree)
    if args.json:
        dump_json(
            {
                "tool": "test --list",
                "packages": [{"name": p.name, "path": p.path, "kind": p.kind} for p in packages],
                "classification": classification_doc(classification),
            }
        )
        return 0
    radius = radius_packages(classification, packages)
    touched = ", ".join(classification.get("touched_crates", []) or ["no changes"]) if classification else "unavailable"
    rows = [[p.name, rel(Path(p.path)), p.group, "←" if p.name in radius else ""] for p in packages]
    print(f"Workspace crates (blast radius vs {args.base or 'main'}: {touched}):")
    print("\n".join(render_table(["Package", "Path", "Group", "Radius"], rows, aligns="<<<l", indent=2)))
    print()
    print("Run some:  python3 -I tools/scripts/test.py --crate sol-abi")
    print("          python3 -I tools/scripts/test.py            (TUI, picks the blast radius)")
    return 0


def main(argv: Sequence[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.selftest:
        return run_selftest()
    opts = options_from_args(args)
    if args.classify_only:
        classification = classify(opts.base, opts.worktree)
        if args.json:
            dump_json(classification_doc(classification))
            return 0 if classification is not None else 1
        if classification is None:
            print("classification unavailable (git or verify.py failed)")
            return 1
        for key in (
            "classes",
            "touched_crates",
            "needs_rust",
            "needs_python",
            "needs_kvm",
            "security_review",
            "min_tier",
        ):
            print(f"{key:16} {classification.get(key)}")
        return 0
    if args.list:
        return list_output(args)
    problems = validate(opts)
    packages = load_packages()
    steps = plan(opts, packages)
    gaps = prerequisite_gaps(steps)
    if args.dry_run:
        classification = classify(opts.base, opts.worktree)
        if args.json:
            dump_json(
                {
                    "tool": "test",
                    "options": {**{k: list(v) if isinstance(v, tuple) else v for k, v in vars(opts).items()}},
                    "problems": problems,
                    "steps": [{"index": i, "label": s.label, "command": s.preview()} for i, s in enumerate(steps, 1)],
                    "gaps": [
                        {"subject": g.subject, "affects": g.affects, "install": g.install, "solution": g.solution}
                        for g in gaps
                    ],
                    "classification": classification_doc(classification),
                }
            )
            return 0 if not problems else 2
        print(c(A_KEY + "+bold", f"Soliton test — {summary_or(opts)}"))
        print_gaps(gaps)
        for text, attr in classify_note(classification):
            print(c(attr, text) if attr != A_NORMAL else text)
        for text, attr in plan_lines(steps):
            print(c(attr, text))
        for problem in problems:
            print(c(A_ERR, f"  ✗ {problem}"))
        return 0 if not problems else 2
    if problems:
        for problem in problems:
            print(c(A_ERR, f"  ✗ {problem}"))
        return 2
    if wants_tui(args):
        return run_tui(opts, args)
    return run_plain(opts, args)


# ---------- self-test ----------


def run_selftest() -> int:
    import contextlib
    import io

    from tui import KEY_ENTER, KEY_ESCAPE, KEY_RIGHT, KEY_TAB, MemoryCanvas

    parse = build_parser().parse_args

    # packages and classification
    packages = load_packages()
    names = {p.name for p in packages}
    assert "sol-arch" in names and "soliton-xtask" in names and "sol-text" in names, sorted(names)[:6]
    kinds = {p.kind for p in packages}
    assert kinds == {"guest", "ui", "host"}, kinds
    classification = classify("main")
    assert classification is not None and "classes" in classification and "min_tier" in classification, classification
    assert radius_packages(None, packages) == []
    assert radius_packages({"touched_crates": ["kernel/arch", "tools/scripts", "nope/x"]}, packages) == ["sol-arch"]

    # --crate normalisation: names, directories, dupes, unknowns
    assert normalise_crates(["sol-abi", "kernel/abi", "sol-abi"], packages) == ("sol-abi",)
    assert normalise_crates(["ui/text", "tools/bench"], packages) == ("sol-text", "soliton-bench")
    try:
        normalise_crates(["nope"], packages)
        raise AssertionError("unknown crate accepted")
    except SystemExit as exc:
        assert "unknown crate" in str(exc)

    # argv builders
    o = TestOptions()
    assert nextest_argv("sol-abi", o) == [
        "cargo",
        "nextest",
        "run",
        "-p",
        "sol-abi",
        "--message-format",
        "libtest-json",
    ]
    assert suite_env(o) == {"NEXTEST_EXPERIMENTAL_LIBTEST_JSON": "1"}
    assert (
        cargo_test_argv("sol-abi", o) == ["cargo", "test", "-p", "sol-abi"]
        and suite_env(replace(o, runner="cargo-test")) == {}
    )
    o = TestOptions(release=True, all_features=True, filter="diag")
    assert nextest_argv("x", o) == [
        "cargo",
        "nextest",
        "run",
        "-p",
        "x",
        "--message-format",
        "libtest-json",
        "--release",
        "--all-features",
        "-E",
        "test(diag)",
    ]
    assert cargo_test_argv("x", o)[:6] == ["cargo", "test", "-p", "x", "--release", "--all-features"]
    o = replace(o, all_features=False, features="std,heap", filter="test(=a) | test(=b)")
    argv = nextest_argv("x", o)
    assert argv[8:10] == ["--features", "std,heap"] and argv[10:] == ["-E", "test(=a) | test(=b)"], argv
    assert cargo_test_argv("x", o)[-2:] == ["--", "test(=a) | test(=b)"]

    # parsers
    events = [
        '{"type":"suite","event":"started","test_count":2}',
        '{"type":"test","event":"started","name":"a"}',
        '{"type":"test","event":"ok","name":"a","exec_time":0.001}',
        '{"type":"test","event":"fail","name":"b","stdout":"panic at b\\nnot ok"}',
        '{"type":"test","event":"timeout","name":"c"}',
        '{"type":"test","event":"ignored","name":"d"}',
        "not json at all",
    ]
    counts = parse_nextest_events(events)
    assert (counts.passed, counts.failed, counts.timed_out, counts.skipped) == (1, 1, 1, 1)
    assert (
        counts.failures[0][0] == "b"
        and "panic at b" in counts.failures[0][1]
        and counts.failures[1] == ("c", "timed out")
    )
    cargo_lines = [
        "test a ... ok",
        "test b ... ok",
        "test c ... FAILED",
        "failures:",
        "    c",
        "test result: FAILED. 2 passed; 1 failed; 3 ignored; 0 measured; 0 filtered out",
    ]
    counts = parse_cargo_test(cargo_lines)
    assert (counts.passed, counts.failed, counts.skipped) == (2, 1, 3) and counts.failures[0][0] == "c"
    assert parse_cargo_test(["test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out"]).passed == 5

    # plans
    o = TestOptions(crates=("sol-abi",), tier=1, lints=True, selftests=True, count_gate=True, boot="minimal", repeat=2)
    steps = plan(o, packages)
    labels = [s.label for s in steps]
    assert labels == [
        "cargo fmt --check",
        "cargo xtask lint",
        "clippy --workspace",
        "Tests — sol-abi (run 1)",
        "Tests — sol-abi (run 2)",
        "Python selftests",
        "xtask selftest",
        "Count gate",
        "Boot check — minimal",
        "Tier 1 gate (verify.py)",
    ], labels
    assert steps[3].env == {"NEXTEST_EXPERIMENTAL_LIBTEST_JSON": "1"} and steps[3].tools == ("cargo",)
    assert steps[5].command()[0] == sys.executable and steps[5].command()[3] == "-c"
    assert steps[6].command() == ["cargo", "xtask", "selftest"]
    assert steps[7].command()[3].endswith("tools/scripts/bench.py") and steps[7].tools == ("cargo", "valgrind")
    assert steps[8].command()[3].endswith("tools/scripts/run.py") and steps[8].command()[4:] == [
        "--smoke",
        "--profile",
        "minimal",
        "--json",
    ]
    assert steps[9].command()[3].endswith("tools/scripts/verify.py") and steps[9].command()[4:6] == ["--tier", "1"]
    empty = plan(TestOptions(tier=0, worktree="/tmp/wt"), packages)
    assert len(empty) == 1 and empty[0].command()[-2:] == ["--worktree", "/tmp/wt"]
    o = replace(o, boot="all")
    assert [s.label for s in plan(o, packages) if s.label.startswith("Boot")] == [
        f"Boot check — {p}" for p in ("minimal", "desktop", "debug")
    ]

    # validation
    assert validate(TestOptions(crates=("sol-abi",))) == []
    assert validate(TestOptions(tier=9)) and validate(TestOptions(repeat=0)) and validate(TestOptions(runner="x"))
    assert validate(TestOptions(boot="huge")) and validate(TestOptions())
    assert validate(TestOptions(lints=True)) == [] and validate(TestOptions(tier=3, boot="minimal,desktop")) == []

    # rerun steps: exact failed tests, per package, respecting the runner and release
    suites = [
        SuiteResult(
            "Tests — sol-abi", package="sol-abi", ok=False, counts=TestCounts(failed=2, failures=[("a", ""), ("b", "")])
        ),
        SuiteResult("Tests — sol-text", package="sol-text", ok=True, counts=TestCounts(passed=3)),
    ]
    rerun = rerun_steps(suites, TestOptions())
    assert len(rerun) == 1 and rerun[0].label == "Re-run failed — sol-abi"
    assert rerun[0].command() == [
        "cargo",
        "nextest",
        "run",
        "-p",
        "sol-abi",
        "--message-format",
        "libtest-json",
        "-E",
        "test(=a) | test(=b)",
    ]
    rerun = rerun_steps(suites, TestOptions(runner="cargo-test", release=True))
    assert rerun[0].command() == ["cargo", "test", "-p", "sol-abi", "--", "a", "b", "--release"]
    assert rerun_steps([suites[1]], TestOptions()) == []

    # results tables and failure rendering
    steps_results = [
        StepResult(index=0, label="Tests — sol-abi", ok=False, elapsed_s=1.0, output=""),
        StepResult(index=1, label="Tests — sol-text", ok=True, elapsed_s=2.0),
    ]
    # result_rows works on the synthetic suites directly; collect() would re-parse the (empty) output
    rows, attrs, _ = result_rows(suites, steps_results)
    assert rows[0] == ["Tests — sol-abi", "0", "2", "0", "1.00s", "FAIL"] and rows[1][5] == "OK", rows
    assert attrs[0] == A_ERR and attrs[1] == A_OK
    lines = failure_lines(suites)
    assert any("Tests — sol-abi · a" in line for line in lines)
    assert summary_lines(suites) == "1/2 steps OK · 3/5 tests passed"
    boot_doc = {
        "tool": "run",
        "ok": False,
        "note": "timeout",
        "markers": [{"marker": "M0 ok", "forbidden": False, "found": False}],
    }
    boot_step = StepResult(index=2, label="Boot check — minimal", ok=False, elapsed_s=9.0, output=json.dumps(boot_doc))
    suites = suites + collect([boot_step], TestOptions())  # the synthetic counts of the first two stay intact
    assert suites[2].kind == "boot" and suites[2].boot == boot_doc
    rows, _attrs, _ = result_rows(suites, [*steps_results, boot_step])
    assert rows[2][:3] == ["Boot check — minimal", "0/1", "-"]
    assert any("missing: 'M0 ok'" in line for line in failure_lines(suites))
    assert summary_lines(suites) == "1/3 steps OK · 3/5 tests passed", summary_lines(suites)

    # a real nextest round trip through the Step machinery with a fake runner emitting libtest-JSON
    fake_runner = [
        sys.executable,
        "-I",
        "-u",
        "-c",
        "import json\nfor n, ev in [('a','ok'),('b','fail'),('c','ok')]:\n    print(json.dumps({'type':'test','event':ev,'name':n,'stdout':'boom' if ev=='fail' else ''}), flush=True)",
    ]
    o = TestOptions(runner="nextest")
    result = run_step(
        Step("Tests — fake", fake_runner, env={"NEXTEST_EXPERIMENTAL_LIBTEST_JSON": "1"}), 0, cwd=REPO_ROOT
    )
    assert result.ok
    counts = parse_suite_output(result, o)
    assert (counts.passed, counts.failed) == (2, 1) and counts.failures[0][1] == "boom"

    # options form round trip
    for o in (
        TestOptions(),
        TestOptions(
            runner="cargo-test",
            filter="diag",
            release=True,
            features="std",
            repeat=3,
            fail_fast=True,
            tier=2,
            boot="all",
            lints=True,
            selftests=True,
            count_gate=True,
            base="HEAD~1",
        ),
    ):
        assert options_from_fields(make_fields(o), o) == o, o
    text = preview_with(TestOptions(crates=("sol-abi",), tier=2), make_fields(TestOptions(crates=("sol-abi",), tier=2)))
    assert "step(s)" in text and "sol-abi" in text, text
    assert (
        summary_or(TestOptions(crates=("a", "b"), tier=3, boot="minimal", lints=True))
        == "2 crate(s) · tier 3 · boot minimal · lints"
    )

    # flags → options
    o = options_from_args(
        parse(
            [
                "-c",
                "kernel/abi",
                "-c",
                "sol-text",
                "--filter",
                "diag",
                "--tier",
                "2",
                "--boot",
                "--release",
                "--all-features",
                "--features",
                "std",
                "--repeat",
                "2",
                "--fail-fast",
                "--lints",
                "--selftests",
                "--count-gate",
                "--runner",
                "cargo-test",
                "--base",
                "HEAD",
            ]
        )
    )
    assert o.crates == ("sol-abi", "sol-text") and o.filter == "diag" and o.tier == 2 and o.boot == "minimal"
    assert o.release and o.all_features and o.features == "std" and o.repeat == 2 and o.fail_fast
    assert o.lints and o.selftests and o.count_gate and o.runner == "cargo-test" and o.base == "HEAD"
    assert options_from_args(parse(["--workspace"])).crates == tuple(p.name for p in packages)
    assert options_from_args(parse([])) == TestOptions()

    # dry-run, --list, --classify-only need no terminal and run nothing
    def run_main(*argv: str) -> tuple[int, str]:
        sink = io.StringIO()
        with contextlib.redirect_stdout(sink):
            code = main(list(argv))
        return code, sink.getvalue()

    code, out = run_main("--crate", "sol-abi", "--dry-run")
    assert code == 0 and "$ cargo nextest run -p sol-abi --message-format libtest-json" in out, out
    assert "blast radius:" in out
    code, out = run_main("--dry-run")
    assert code == 2 and "nothing selected" in out
    code, out = run_main("--crate", "sol-abi", "--dry-run", "--json")
    doc = json.loads(out)
    assert (
        doc["options"]["crates"] == ["sol-abi"]
        and doc["steps"][0]["label"] == "Tests — sol-abi"
        and "classes" in doc["classification"]
    )
    code, out = run_main("--list")
    assert code == 0 and "sol-arch" in out and "Workspace crates" in out, out
    code, out = run_main("--list", "--json")
    listed = json.loads(out)
    assert listed["packages"][0]["name"] == "sol-abi" and "classes" in listed["classification"]
    code, out = run_main("--classify-only")
    assert code == 0 and out.splitlines()[0].startswith("classes"), out
    code, out = run_main("--classify-only", "--json")
    assert json.loads(out)["min_tier"] in (1, 2, 3)

    # TUI flow on a scripted canvas: options → plan → live → results table → buttons → quit.
    # The live runner gets no keys (hold): the queued keys are for the dialogs around it.
    class _Gated(MemoryCanvas):
        hold = False

        def getch(self) -> int:
            return -1 if self.hold else super().getch()

    seen: list[str] = []

    class _FakeApp:
        def __init__(self, cv: _Gated) -> None:
            self.cv = cv

        def run(self, dialog: partial) -> Any:
            name = getattr(dialog.func, "__name__", "")
            seen.append(dialog.keywords.get("title", name))
            self.cv.hold = name == "run_steps_live"
            if self.cv.hold:
                dialog.keywords["steps"] = [Step("noop", [sys.executable, "-I", "-c", "pass"])]
            code = dialog(self.cv)
            self.cv.hold = False
            return code

    keys = [
        KEY_TAB,  # form: to the actions
        KEY_ENTER,  # Run
        KEY_ENTER,  # plan: Run
        KEY_ESCAPE,  # results table: leave
        KEY_RIGHT,
        KEY_RIGHT,  # buttons: again → scope → quit is third; land on quit
        KEY_ENTER,
        KEY_ESCAPE,
        KEY_ESCAPE,
    ]
    cv = _Gated(120, 34, keys)
    cv.set_timeout(1)
    code = run_tui(
        TestOptions(crates=("sol-abi",)),
        parse([]),
        app=_FakeApp(cv),
        classification={"classes": ["kernel-abi"], "touched_crates": ["kernel/arch"], "min_tier": 3},
    )
    assert code == 0, (code, seen)
    assert any(title.startswith("Results —") for title in seen), seen  # the results table was shown
    assert seen[-1] == "Test result" and "Test plan" in seen

    # plain: scripted prompts; unattended --yes runs the plan and prints the table
    asked: list[str] = []

    def reader(prompt: str) -> str:
        asked.append(prompt)
        return ""

    with contextlib.redirect_stdout(io.StringIO()):
        printed: list[str] = []
        code = run_plain(
            TestOptions(crates=("sol-abi",), runner="cargo-test"),
            parse([]),
            classification={"classes": ["kernel-abi"], "touched_crates": ["kernel/arch"], "min_tier": 3},
            ui=PlainUI(reader),
            out=printed.append,
            # Hermetic: the flow under test is the prompts/plan/table plumbing, and
            # the default nextest runner would fail on hosts without cargo-nextest
            # (CI runners) — the 2026-12-05 runner-only reds. Canned passing results
            # in cargo-test format keep the parsers and the table exercised.
            runner=lambda *, steps, cwd, stop_on_fail: [
                StepResult(
                    index=i,
                    label=s.label,
                    ok=True,
                    returncode=0,
                    elapsed_s=0.05,
                    output="running 3 tests\ntest wire::smoke ... ok\ntest result: ok. 3 passed; 0 failed; 0 ignored",
                )
                for i, s in enumerate(steps)
            ],
        )
    plain_text = "\n".join(printed)
    assert code == 0 and asked[0].startswith("Select [1-") and asked[-1].startswith("Test plan"), (
        code,
        asked,
        plain_text[-800:],
    )
    assert len(asked) == 1 + len(make_fields(TestOptions())) + 1, len(asked)  # menu, each field, the plan confirm
    assert "Tests — sol-abi" in plain_text and "tests passed" in plain_text, plain_text[-800:]
    printed = []
    code = run_plain(
        TestOptions(crates=("sol-abi",), runner="cargo-test"),
        parse(["--yes"]),
        classification={"classes": ["kernel-abi"], "touched_crates": ["kernel/arch"], "min_tier": 3},
        out=printed.append,
    )
    plain_text = "\n".join(printed)
    assert code == 0 and "$ cargo test -p sol-abi" in plain_text and "tests passed" in plain_text, plain_text[:400]

    print(
        "test selftest: OK (packages, classify, argv builders, nextest+cargo parsers, plans, rerun, results, TUI + plain flows)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
