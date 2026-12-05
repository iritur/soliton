# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Plan steps and their execution, shared by build.py / run.py / test.py / bench.py.

A `Step` is one argv-only command plus what it needs: tools on PATH, firmware files, a
working directory, environment overrides, a timeout. Steps run in order; a missing
prerequisite skips its step with the install instruction and the setup.py solution
(`host.Gap`), a failed required step stops the plan, and cancelling terminates the whole
child process group. Progress is the caller's business: `echo=True` hands the terminal to
the child, `run_steps_live` feeds the `on_line`/`on_poll` callbacks into its log window.

Call other repo scripts as `python3 -I -u <script>`: isolated mode ignores `PYTHONUNBUFFERED`,
and without `-u` a child Python block-buffers its stdout into the capture pipe.
"""

from __future__ import annotations

import codecs
import os
import select
import shlex
import shutil
import signal
import subprocess
import time
from collections.abc import Callable, Sequence
from dataclasses import dataclass, field
from pathlib import Path
from typing import cast

from . import host
from .core import (
    A_CURSOR,
    A_DIM,
    A_ERR,
    A_KEY,
    A_NORMAL,
    A_OK,
    A_REVERSE,
    A_TITLE,
    A_WARN,
    KEY_DOWN,
    KEY_ESCAPE,
    KEY_PGDN,
    KEY_PGUP,
    KEY_SCROLL_DOWN,
    KEY_SCROLL_UP,
    KEY_TAB,
    KEY_UP,
    Canvas,
    c,
    raw_keys,
)

MAX_CAPTURE = 256 * 1024
MIN_ROWS = 12
MIN_COLS = 44

PollFn = Callable[[], str | None]
LineFn = Callable[[int, str], None]
Gap = host.Gap


@dataclass(frozen=True)
class Step:
    """One command to run. `argv` may be a callable so it can depend on earlier results."""

    label: str
    argv: Sequence[str] | Callable[[], Sequence[str]]
    cwd: Path | None = None
    env: dict[str, str] = field(default_factory=dict)
    timeout: float | None = None
    tools: tuple[str, ...] = ()  # binaries that must be on PATH (see host.TOOLS)
    files: tuple[str, ...] = ()  # named firmware/bootloader files (see host.FILES)
    optional: bool = False  # a failure here is reported but does not stop the plan

    def command(self) -> list[str]:
        # ty narrows `callable(x)` to `Callable[..., object]`, so both arms are pinned by cast.
        if callable(self.argv):
            return [str(arg) for arg in cast("Callable[[], Sequence[str]]", self.argv)()]
        return [str(arg) for arg in cast("Sequence[str]", self.argv)]

    def preview(self) -> str:
        return shlex.join(self.command())


@dataclass
class StepResult:
    index: int
    label: str
    ok: bool = False
    returncode: int | None = None
    elapsed_s: float = 0.0
    output: str = ""  # tail of combined output, capped at MAX_CAPTURE
    skipped: bool = False
    cancelled: bool = False
    note: str = ""


def has_tool(name: str) -> bool:
    return shutil.which(name) is not None


def step_gaps(step: Step) -> list[Gap]:
    """What the host lacks for this one step: absent binaries, then absent files."""
    return host.step_gaps(step.tools, step.files, step.label)


def prerequisite_gaps(steps: Sequence[Step]) -> list[Gap]:
    """Every gap that keeps a step of the plan from running (de-duplicated), so the plan
    can warn with install instructions before anything starts."""
    gaps: list[Gap] = []
    seen: set[tuple[str, str]] = set()
    for step in steps:
        for gap in step_gaps(step):
            key = (gap.subject, gap.affects)
            if key not in seen:
                seen.add(key)
                gaps.append(gap)
    return gaps


def all_ok(results: Sequence[StepResult]) -> bool:
    return all(r.ok for r in results)


def _terminate(proc: subprocess.Popen[bytes]) -> None:
    # The child leads its own process group, so cancelling also reaches whatever it spawned.
    try:
        os.killpg(proc.pid, signal.SIGTERM)
    except (ProcessLookupError, PermissionError):
        pass
    try:
        proc.wait(timeout=3.0)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except (ProcessLookupError, PermissionError):
            pass
        try:
            proc.wait(timeout=3.0)
        except subprocess.TimeoutExpired:
            pass


def run_step(
    step: Step,
    index: int,
    *,
    cwd: Path,
    env_extra: dict[str, str] | None = None,
    on_line: LineFn | None = None,
    on_start: Callable[[int, str], None] | None = None,
    on_poll: PollFn | None = None,
    echo: bool = False,
) -> StepResult:
    """Run one step. Without `echo` the output is captured (tail kept, every line reported)."""
    result = StepResult(index=index, label=step.label)
    gaps = step_gaps(step)
    if gaps:  # skipped, not failed: the note says what is missing and how to fix it
        result.skipped = True
        result.note = "; ".join(gap.short for gap in gaps)
        return result
    argv = step.command()
    env = dict(os.environ)
    env.update(step.env)
    if env_extra:
        env.update(env_extra)
    workdir = step.cwd if step.cwd is not None else cwd
    if on_start is not None:
        on_start(index, step.label)
    started = time.monotonic()
    try:
        proc = subprocess.Popen(
            argv,
            cwd=str(workdir),
            env=env,
            stdin=subprocess.DEVNULL,
            stdout=None if echo else subprocess.PIPE,
            stderr=None if echo else subprocess.STDOUT,
            start_new_session=True,
        )
    except (FileNotFoundError, PermissionError, NotADirectoryError) as exc:
        result.skipped = True
        result.note = f"cannot start `{argv[0]}`: {exc}"
        return result

    timed_out = False

    def finish(code: int | None) -> StepResult:
        result.returncode = code
        result.ok = code == 0 and not result.cancelled and not timed_out
        if timed_out and step.timeout is not None:
            result.note = f"timeout after {step.timeout:g} s"
        result.elapsed_s = time.monotonic() - started
        return result

    if echo:
        code: int | None = None
        try:
            while code is None:
                try:
                    code = proc.wait(timeout=0.1)
                except subprocess.TimeoutExpired:
                    if step.timeout is not None and time.monotonic() - started > step.timeout:
                        timed_out = True
                        _terminate(proc)
                        code = proc.wait()
                        break
                    if on_poll is not None and on_poll() == "cancel":
                        result.cancelled = True
                        _terminate(proc)
                        code = proc.wait()
        except KeyboardInterrupt:
            result.cancelled = True
            _terminate(proc)
            code = proc.wait()
        return finish(code)

    stream = proc.stdout
    assert stream is not None
    fd = stream.fileno()
    os.set_blocking(fd, False)
    decoder = codecs.getincrementaldecoder("utf-8")("replace")
    pending = ""
    chunks: list[str] = []
    captured = 0
    truncated = False

    def emit(line: str) -> None:
        nonlocal captured, truncated
        chunks.append(line + "\n")
        captured += len(chunks[-1])
        if captured > MAX_CAPTURE:
            del chunks[: len(chunks) // 2]
            captured = sum(len(piece) for piece in chunks)
            truncated = True
        if on_line is not None:
            on_line(index, line)

    def drain() -> None:
        nonlocal pending
        while True:
            try:
                chunk = os.read(fd, 65536)
            except (BlockingIOError, InterruptedError):
                return
            except OSError:
                return
            if not chunk:
                return
            pending += decoder.decode(chunk)
            *complete, pending = pending.split("\n")
            for line in complete:
                emit(line.rstrip("\r"))

    code = None
    try:
        while code is None:
            drain()
            code = proc.poll()
            if code is not None:
                drain()
                break
            if step.timeout is not None and time.monotonic() - started > step.timeout:
                timed_out = True
                _terminate(proc)
                code = proc.wait()
                break
            if on_poll is not None:
                if on_poll() == "cancel":
                    result.cancelled = True
                    _terminate(proc)
                    code = proc.wait()
                    break
            else:
                select.select([fd], [], [], 0.25)
    except KeyboardInterrupt:
        result.cancelled = True
        _terminate(proc)
        code = proc.wait()
    finally:
        try:
            stream.close()
        except OSError:
            pass
    pending += decoder.decode(b"", final=True)
    if pending:
        emit(pending.rstrip("\r"))
    result.output = ("… [earlier output dropped] …\n" if truncated else "") + "".join(chunks)
    return finish(code)


def run_steps(
    steps: Sequence[Step],
    *,
    cwd: Path,
    env_extra: dict[str, str] | None = None,
    on_line: LineFn | None = None,
    on_start: Callable[[int, str], None] | None = None,
    on_poll: PollFn | None = None,
    echo: bool = False,
    stop_on_fail: bool = True,
) -> list[StepResult]:
    """Run steps in order. After a failed required step the rest are recorded as skipped."""
    results: list[StepResult] = []
    halted = False
    for index, step in enumerate(steps):
        if halted:
            results.append(
                StepResult(index=index, label=step.label, skipped=True, note="not run after an earlier failure")
            )
            continue
        result = run_step(
            step,
            index,
            cwd=cwd,
            env_extra=env_extra,
            on_line=on_line,
            on_start=on_start,
            on_poll=on_poll,
            echo=echo,
        )
        results.append(result)
        if stop_on_fail and not step.optional and not result.ok:
            halted = True
    return results


# ---------- Plain (non-TUI) progress ----------


def plan_lines(steps: Sequence[Step]) -> list[tuple[str, str]]:
    out: list[tuple[str, str]] = []
    for i, step in enumerate(steps, 1):
        out.append((f"[{i:02d}] {step.label}", A_KEY + "+bold"))
        out.append((f"     $ {step.preview()}", A_NORMAL))
    return out


def result_lines(results: Sequence[StepResult]) -> list[tuple[str, str]]:
    out: list[tuple[str, str]] = []
    for r in results:
        if r.ok:
            mark, attr = " OK ", A_OK
        elif r.skipped:
            mark, attr = "SKIP", A_WARN
        elif r.cancelled:
            mark, attr = "STOP", A_WARN
        else:
            mark, attr = "FAIL", A_ERR
        note = f"  {r.note}" if r.note else ""
        out.append((f"[{mark}] {r.label:<44} {r.elapsed_s:6.2f}s{note}", attr))
    return out


def skipped_rest(steps: Sequence[Step], first: int) -> list[StepResult]:
    return [
        StepResult(index=i, label=step.label, skipped=True, note="not run after an earlier failure")
        for i, step in enumerate(steps)
        if i >= first
    ]


def run_steps_plain(
    steps: Sequence[Step],
    *,
    cwd: Path,
    env_extra: dict[str, str] | None = None,
    echo: bool = True,
    stop_on_fail: bool = True,
    out: Callable[[str], None] = print,
) -> list[StepResult]:
    """Progress for a plain terminal: a header per step, then the child's own output."""
    results: list[StepResult] = []
    total = len(steps)
    for index, step in enumerate(steps):
        out("")
        out(c(A_KEY + "+bold", f"━━━ [{index + 1}/{total}] {step.label} ━━━"))
        out(c(A_DIM, f"$ {step.preview()}"))
        result = run_step(step, index, cwd=cwd, env_extra=env_extra, echo=echo)
        results.append(result)
        if result.ok:
            out(c(A_OK, f"✓ {step.label} ({result.elapsed_s:.2f} s)"))
        elif result.skipped:
            out(c(A_WARN, f"– {step.label}: skipped — {result.note}"))
        elif result.cancelled:
            out(c(A_WARN, f"■ {step.label}: cancelled"))
        else:
            reason = f" — {result.note}" if result.note else ""
            out(c(A_ERR, f"✗ {step.label}: exit {result.returncode}{reason}"))
            if not echo and result.output:
                out(c(A_DIM, result.output.rstrip()[-2000:]))
        if stop_on_fail and not step.optional and not result.ok:
            results.extend(skipped_rest(steps, index + 1))
            break
    return results


# ---------- Live TUI progress ----------


class _Live:
    """Steps/log split screen, fed by `run_step` callbacks while the plan runs."""

    def __init__(self, cv: Canvas, steps: Sequence[Step], title: str, log_path: Path | None) -> None:
        self.cv = cv
        self.steps = steps
        self.title = title
        self.status = ["·"] * len(steps)  # · pending · ▶ running · ✓ ok · ✗ fail · – skipped
        self.elapsed = [""] * len(steps)
        self.notes = [""] * len(steps)
        self.lines: list[str] = []
        self.starts: list[int] = []
        self.current = 0
        self.offset: int | None = None  # None follows the tail
        self.full = False
        self.armed = 0.0
        self.dirty = True
        self.last_draw = 0.0
        self.view_h = 1
        self.summary = ""
        if log_path is not None:
            log_path.parent.mkdir(parents=True, exist_ok=True)
        self.log = log_path.open("a", encoding="utf-8") if log_path is not None else None

    def close(self) -> None:
        if self.log is not None:
            self.log.close()
            self.log = None

    def on_start(self, index: int, label: str) -> None:
        self.current = index
        self.status[index] = "▶"
        self.starts.append(len(self.lines))
        self.offset = None
        if self.log is not None:
            self.log.write(f"\n===== [{index + 1}/{len(self.steps)}] {label} =====\n")
            self.log.flush()
        self.dirty = True

    def on_line(self, index: int, line: str) -> None:
        self.lines.append(line)
        if len(self.lines) > 20_000:  # bound the in-memory log; the file keeps everything
            drop = 10_000
            del self.lines[:drop]
            self.starts = [max(0, s - drop) for s in self.starts]
            if self.offset is not None:
                self.offset = max(0, self.offset - drop)
        if self.log is not None:
            self.log.write(line + "\n")
        self.dirty = True

    def on_result(self, result: StepResult) -> None:
        i = result.index
        self.elapsed[i] = f"{result.elapsed_s:6.2f}s"
        self.notes[i] = result.note
        if result.ok:
            self.status[i] = "✓"
        elif result.skipped:
            self.status[i] = "–"
        else:
            self.status[i] = "✗"
        if self.log is not None:
            verdict = "ok" if result.ok else f"FAILED ({result.note or f'exit {result.returncode}'})"
            self.log.write(f"===== {verdict} in {result.elapsed_s:.2f} s =====\n")
            self.log.flush()
        self.dirty = True

    def pool(self) -> list[str]:
        if self.full or not self.starts:
            return self.lines
        return self.lines[self.starts[self.current] :]

    def scroll_up(self, amount: int) -> None:
        last = max(0, len(self.pool()) - self.view_h)
        self.offset = last if self.offset is None else max(0, self.offset - amount)
        self.dirty = True

    def scroll_down(self, amount: int) -> None:
        if self.offset is not None:
            self.offset += amount
            if self.offset >= max(0, len(self.pool()) - self.view_h):
                self.offset = None
        self.dirty = True

    def on_poll(self) -> str | None:
        ch = self.cv.getch()
        now = time.monotonic()
        if ch in (3, ord("q"), ord("Q"), KEY_ESCAPE):
            if self.armed and now - self.armed < 4.0:
                return "cancel"
            # Cancelling needs two presses: one is far too easy to hit by accident.
            self.armed = now
            self.dirty = True
        elif ch == KEY_TAB:
            self.full = not self.full
            self.offset = None
            self.dirty = True
        elif ch in (KEY_UP, KEY_SCROLL_UP):
            self.scroll_up(1 if ch == KEY_UP else 3)
        elif ch in (KEY_DOWN, KEY_SCROLL_DOWN):
            self.scroll_down(1 if ch == KEY_DOWN else 3)
        elif ch == KEY_PGUP:
            self.scroll_up(self.view_h)
        elif ch == KEY_PGDN:
            self.offset = None
            self.dirty = True
        if self.armed and now - self.armed >= 4.0:
            self.armed = 0.0
            self.dirty = True
        if self.dirty or now - self.last_draw > 0.2:
            self.draw()
            self.dirty = False
            self.last_draw = now
        return None

    def draw(self) -> None:
        cv = self.cv
        h, w = cv.height, cv.width
        cv.clear()
        done = sum(1 for s in self.status if s in ("✓", "✗", "–"))
        cv.fill(0, f" {self.title} — {done}/{len(self.steps)} done{self.summary}", A_TITLE)
        foot = "Ctrl-C/q again to cancel the running command" if self.armed else "Ctrl-C/q: cancel"
        foot += " · ↑/↓ scroll · Tab full log · Esc leave"
        if h < MIN_ROWS or w < MIN_COLS:
            cv.put(2, 1, f"Terminal too small ({w}×{h}); need {MIN_COLS}×{MIN_ROWS}", w - 2, A_WARN)
            cv.fill(h - 1, " " + foot, A_REVERSE)
            cv.refresh()
            return
        top, bottom = 1, h - 1
        steps_h = 0 if self.full else min(len(self.steps) + 2, max(3, (bottom - top) * 2 // 3))
        if steps_h:
            cv.box(top, 1, steps_h, w - 2)
            capacity = steps_h - 2
            scroll = max(0, min(self.current, len(self.steps) - capacity, self.current - capacity + 1))
            for row_i, i in enumerate(range(scroll, min(scroll + capacity, len(self.steps)))):
                y = top + 1 + row_i
                st = self.status[i]
                running = st == "▶"
                glyph, attr = {
                    "·": ("·", A_DIM),
                    "▶": ("▶", A_CURSOR),
                    "✓": ("✓", A_OK),
                    "✗": ("✗", A_ERR),
                    "–": ("–", A_WARN),
                }[st]
                cv.put(y, 0, " " * w, w, A_CURSOR if running else A_NORMAL)
                cv.put(y, 2, glyph, 2, A_CURSOR if running else attr)
                note = f"  — {self.notes[i]}" if self.notes[i] and st in ("✗", "–") else ""
                label_attr = (A_CURSOR + "+bold") if running else (A_DIM if st in ("·", "–") else A_NORMAL)
                cv.put(y, 5, self.steps[i].label + note, w - 18, label_attr)
                cv.put(y, w - 12, self.elapsed[i], 10, A_CURSOR if running else A_DIM)
        oy = top + steps_h
        oh = bottom - oy
        if oh >= 3:
            if self.steps:
                heading = "Output — all steps" if self.full else f"Output — {self.steps[self.current].label}"
            else:
                heading = "Output — nothing to run"
            cv.box(oy, 1, oh, w - 2, heading)
            self.view_h = oh - 2
            pool = self.pool()
            last = max(0, len(pool) - self.view_h)
            first = last if self.offset is None else max(0, min(self.offset, last))
            for row_i, line in enumerate(pool[first : first + self.view_h]):
                cv.put(oy + 1 + row_i, 2, line, w - 4, A_NORMAL)
            if first > 0 or first < last:
                cv.put(oy, w - 18, f" {first + 1}-{min(len(pool), first + self.view_h)} of {len(pool)} ", 16, A_DIM)
        cv.fill(h - 1, " " + foot, A_REVERSE)
        cv.refresh()


def run_steps_live(
    cv: Canvas,
    steps: Sequence[Step],
    *,
    title: str,
    cwd: Path,
    env_extra: dict[str, str] | None = None,
    stop_on_fail: bool = True,
    log_path: Path | None = None,
) -> list[StepResult]:
    """Run steps behind the live steps/log window. Returns once the plan ends; the final frame stays."""
    if not steps:
        return []  # an empty plan (a button or preset that selects nothing) draws no window
    live = _Live(cv, steps, title, log_path)
    cv.set_timeout(40)
    results: list[StepResult] = []
    interrupted = False
    try:
        with raw_keys():  # Ctrl-C arrives as a key so it can arm the two-press cancel
            for index, step in enumerate(steps):
                result = run_step(
                    step,
                    index,
                    cwd=cwd,
                    env_extra=env_extra,
                    on_line=live.on_line,
                    on_start=live.on_start,
                    on_poll=live.on_poll,
                )
                results.append(result)
                live.on_result(result)
                if result.cancelled or (stop_on_fail and not step.optional and not result.ok):
                    results.extend(skipped_rest(steps, index + 1))
                    break
    except KeyboardInterrupt:
        interrupted = True
    finally:
        live.close()
    for result in results:
        if result.skipped and live.status[result.index] == "·":
            live.status[result.index] = "–"
            live.notes[result.index] = result.note
    failed = sum(1 for r in results if not r.ok and not r.skipped and not r.cancelled)
    skipped = sum(1 for r in results if r.skipped)
    if interrupted or any(r.cancelled for r in results):
        live.summary = " — cancelled"
    elif failed:
        live.summary = f" — {failed} failed" + (f", {skipped} skipped" if skipped else "")
    elif skipped:
        live.summary = f" — done, {skipped} skipped"
    else:
        live.summary = " — PASS"
    live.offset = None
    live.draw()
    return results
