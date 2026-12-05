#!/usr/bin/env -S python3 -I
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Headless self-test of the `tui` toolkit: text metrics, every dialog on scripted input, step runner.

Usage:
  python3 -I tools/scripts/tui/selftest.py            # unit tests + a real curses session over a pty
  python3 -I tools/scripts/tui/selftest.py --no-pty   # skip the pty smoke test

The dialogs run on `MemoryCanvas` (a grid that replays scripted keys), so their logic is
exercised without a terminal. The pty test then proves the real curses backend draws a
menu and a form and reads keys through a true terminal interface.
"""

from __future__ import annotations

import argparse
import os
import shutil
import struct
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from tui import (
    A_BORDER,
    A_ERR,
    A_NORMAL,
    A_OK,
    KEY_BACKSPACE,
    KEY_DELETE,
    KEY_DOWN,
    KEY_END,
    KEY_ENTER,
    KEY_ESCAPE,
    KEY_HOME,
    KEY_LEFT,
    KEY_PGDN,
    KEY_RESIZE,
    KEY_RIGHT,
    KEY_TAB,
    KEY_UP,
    App,
    Canvas,
    Choice,
    Field,
    Header,
    MemoryCanvas,
    PlainCancelled,
    PlainUI,
    Preset,
    Step,
    clip_cells,
    confirm,
    fit,
    form,
    input_line,
    menu,
    multiselect,
    prerequisite_gaps,
    render_table,
    run_step,
    run_steps,
    run_steps_live,
    sanitize,
    slice_cells,
    strip_ansi,
    table,
    text_width,
    viewer,
    wrap_cells,
)

PY = [sys.executable, "-I", "-u", "-c"]  # -u: a captured child Python must not block-buffer


def _rows(cv: MemoryCanvas, needle: str) -> list[str]:
    return [line for line in cv.text() if needle in line]


def _has_row(cv: MemoryCanvas, suffix: str) -> bool:
    """True when a rendered row's content (between the box borders) ends with `suffix`."""
    return any(line.rstrip("│").rstrip().endswith(suffix) for line in cv.text())


# ---------- 1. text metrics ----------


def _t_text() -> None:
    assert text_width("abc") == 3
    assert text_width("日本") == 4, "CJK characters are two cells"
    assert text_width("e\u0301") == 1, "combining marks take no cell"
    assert clip_cells("日本語", 5) == "日本", "a wide character is never split"
    assert clip_cells("abc", 0) == "" and clip_cells("abc", -2) == ""
    assert clip_cells("日本", 1) == ""
    assert fit("ab", 5, ">") == "   ab"
    assert fit("abcdef", 3) == "abc"
    assert fit("a", 4, "^") == " a  "
    assert fit("", 3) == "   "
    assert wrap_cells("aaa bbb ccc", 7) == ["aaa bbb", "ccc"]
    assert wrap_cells("abcdefgh", 3) == ["abc", "def", "gh"], "long words hard-break"
    assert wrap_cells("one\n\nthree", 10) == ["one", "", "three"]
    assert wrap_cells("xx", 0) == ["xx"]
    assert slice_cells("abcdef", 2, 3) == "cde"
    assert slice_cells("日本語", 2, 2) == "本"
    assert slice_cells("日本語", 4, 2) == "語"
    assert slice_cells("日本語", 1, 3) == "本", "a wide character cut in half is skipped whole"
    assert sanitize("\x1b[31mred\x1b[0m\ttab") == "red  tab"
    assert strip_ansi("\x1b[1mbold\x1b[0m") == "bold"
    assert sanitize("a\x00b\x07c") == "abc"
    table_lines = render_table(["ID", "N"], [["a", "1"], ["long-name", "22"]], aligns=["<", ">"])
    assert table_lines[0].strip().startswith("ID") and "long-name" in table_lines[3]
    assert table_lines[3].rstrip().endswith("22") and table_lines[1].strip().startswith("─")


# ---------- 2. memory canvas ----------


def _t_canvas() -> None:
    cv = MemoryCanvas(10, 4)
    cv.put(0, 0, "hello")
    cv.fill(1, "x", A_ERR)
    assert cv.cell(1, 0) == ("x", A_ERR) and cv.cell(1, 9) == (" ", A_ERR), "fill spans the whole row"
    cv.box(0, 6, 3, 4, "T")
    assert cv.text()[0] == "hello ╭──╮", "a 4-wide box has no room for its title"
    assert cv.text()[1] == "x     │  │", "fill pads with spaces after its text"
    assert cv.text()[2] == "      ╰──╯"
    assert cv.cell(1, 6) == ("│", A_BORDER) and cv.cell(1, 7) == (" ", A_ERR)
    wide = MemoryCanvas(12, 4)
    wide.box(0, 0, 3, 12, "Title")
    assert wide.text()[0] == "╭─ Title ──╮" and wide.text()[1] == "│          │"
    wide.put(1, 1, "日本z")
    assert wide.cell(1, 1) == ("日", A_NORMAL) and wide.cell(1, 2) == ("", A_NORMAL)
    assert wide.cell(1, 3) == ("本", A_NORMAL) and wide.cell(1, 5) == ("z", A_NORMAL)
    assert wide.text()[1] == "│日本z     │"
    # The bottom-right cell is never written (ncurses cannot advance the cursor from there).
    cv.put(3, 9, "Z")
    assert cv.cell(3, 9) == (" ", A_NORMAL)
    cv.put(3, 8, "日本")
    assert cv.cell(3, 8) == (" ", A_NORMAL), "a wide character that would touch the corner is clipped"
    cv.put(-1, 0, "no")
    cv.put(0, 10, "no")
    cv.put(4, 0, "no")
    assert cv.row_of("no") is None
    cv.resize(6, 2)
    assert cv.width == 6 and cv.height == 2 and all(line == "" for line in cv.text())
    cv.push(KEY_UP, KEY_ENTER)
    assert cv.getch() == KEY_UP and cv.getch() == KEY_ENTER
    cv.set_timeout(10)
    assert cv.getch() == -1


# ---------- 3. menu ----------


def _t_menu() -> None:
    choices = [
        Choice("a", "Alpha", detail="alpha details here"),
        Choice("b", "Beta", hint="2nd", badge="ok"),
        Choice("c", "Gamma", enabled=False, reason="no kvm"),
    ]
    cv = MemoryCanvas(100, 20, [KEY_ENTER])
    assert menu(cv, "Title", choices) == "a"
    assert cv.contains("Alpha") and cv.contains("alpha details here") and cv.contains("Beta")
    assert not cv.contains("Gamma"), "disabled rows are hidden"
    assert cv.contains("2nd") and cv.refreshes >= 1
    assert menu(MemoryCanvas(100, 20, [KEY_DOWN, KEY_ENTER]), "T", choices) == "b"
    assert menu(MemoryCanvas(100, 20, [ord("2")]), "T", choices) == "b", "digit quick pick"
    assert menu(MemoryCanvas(100, 20, [KEY_UP, KEY_ENTER]), "T", choices) == "b", "wraps to the last row"
    assert menu(MemoryCanvas(100, 20, [KEY_END, ord("j"), KEY_ENTER]), "T", choices) == "a", "j/k move, wraps"
    assert menu(MemoryCanvas(100, 20, [KEY_ESCAPE]), "T", choices) is None
    assert menu(MemoryCanvas(100, 20, [ord("q")]), "T", choices) is None
    assert menu(MemoryCanvas(100, 20, [KEY_ENTER]), "T", choices, start="b") == "b"
    assert menu(MemoryCanvas(100, 20, []), "T", []) is None, "an empty menu cancels"

    cv = MemoryCanvas(100, 20)
    cv.click(5, 3)
    cv.click(5, 3, clicks=2)
    assert menu(cv, "T", choices) == "b", "click selects, double-click activates"
    cv = MemoryCanvas(100, 20)
    cv.click(5, 2, clicks=2)
    assert menu(cv, "T", choices) == "a"

    # The cursor stays visible while a long list scrolls.
    many = [Choice(f"k{i}", f"Item {i}") for i in range(1, 31)]
    cv = MemoryCanvas(80, 12, [KEY_DOWN] * 25 + [KEY_ENTER])
    assert menu(cv, "Many", many, quick_picks=False) == "k26"
    assert _has_row(cv, "Item 26") and not _has_row(cv, "Item 27") and not _has_row(cv, "Item 18")

    # A tiny terminal explains itself instead of drawing garbage.
    cv = MemoryCanvas(30, 6, [KEY_ESCAPE])
    assert menu(cv, "Tiny", choices) is None
    assert cv.contains("Terminal too small")

    cv = MemoryCanvas(100, 20, [KEY_RESIZE, KEY_ENTER])
    assert menu(cv, "T", choices, subtitle="sub", footer="custom foot") == "a"
    assert cv.contains("sub") and cv.contains("custom foot")


# ---------- 4. multiselect ----------


def _t_multiselect() -> None:
    rows: list[Choice | Header] = [
        Header("Kernel"),
        Choice("k1", "sol-abi"),
        Choice("k2", "sol-arch", enabled=False, reason="no target"),
        Header("UI"),
        Choice("u1", "sol-render", detail="render details here"),
    ]
    checked = {"k1"}
    cv = MemoryCanvas(100, 20, [KEY_DOWN, KEY_DOWN, ord(" "), KEY_ENTER])
    action, result = multiselect(cv, "Pick", rows, checked)
    assert (action, result) == ("ok", {"k1", "u1"}), "headers are skipped by the cursor"
    assert cv.contains("── Kernel") and cv.contains("render details here")

    checked = set()
    multiselect(MemoryCanvas(100, 20, [KEY_DOWN, ord(" "), KEY_ENTER]), "Pick", rows, checked)
    assert checked == set(), "a disabled row cannot be checked"

    checked = {"k1"}
    multiselect(MemoryCanvas(100, 20, [ord("n"), KEY_ENTER]), "Pick", rows, checked)
    assert checked == set()
    multiselect(MemoryCanvas(100, 20, [ord("a"), KEY_ENTER]), "Pick", rows, checked)
    assert checked == {"k1", "u1"}, "'a' checks every enabled visible row"

    checked = set()
    presets = [Preset("all", "All", lambda: {"k1", "k2", "u1"})]
    action, checked = multiselect(MemoryCanvas(100, 20, [ord("1"), KEY_ENTER]), "Pick", rows, checked, presets=presets)
    assert action == "ok" and checked == {"k1", "k2", "u1"}

    # "/" filters as you type; Esc clears the filter before it goes back.
    checked = set()
    cv = MemoryCanvas(100, 20, [ord("/"), ord("r"), ord("e"), ord("n"), KEY_ENTER, ord(" "), KEY_ESCAPE])
    action, checked = multiselect(cv, "Pick", rows, checked)
    assert (action, checked) == ("back", {"u1"})
    assert cv.contains("sol-render") and not cv.contains("sol-abi")

    action, _ = multiselect(MemoryCanvas(100, 20, [KEY_ESCAPE]), "Pick", rows, set())
    assert action == "back"
    action, _ = multiselect(MemoryCanvas(100, 20, [ord("q")]), "Pick", rows, set())
    assert action == "quit"


# ---------- 5. form + input box ----------


def _t_form() -> None:
    def fields() -> list[Field]:
        return [
            Field(
                "profile",
                "Profile",
                "choice",
                "desktop",
                choices=[("minimal", "minimal"), ("desktop", "desktop"), ("debug", "debug")],
                help="kernel profile",
            ),
            Field("release", "Release", "bool", False),
            Field("cpus", "vCPUs", "int", 4, minimum=1, maximum=64),
            Field("tag", "Tag", "text", "dev"),
        ]

    keys = [
        KEY_RIGHT,
        KEY_DOWN,
        KEY_ENTER,
        KEY_DOWN,
        ord("9"),
        ord("9"),
        KEY_TAB,
        KEY_TAB,
        KEY_DOWN,
        ord("x"),
        ord("!"),
        KEY_ENTER,
        KEY_TAB,
        KEY_ENTER,
    ]
    cv = MemoryCanvas(120, 24, keys)
    fs = fields()
    action = form(cv, "Options", fs, preview=lambda f: f"PREVIEW {f[2].value}")
    assert action == "ok"
    assert fs[0].value == "debug", "Right cycles a choice"
    assert fs[1].value is True, "Enter toggles a bool"
    assert fs[2].value == 64, "typed digits replace the int, clamped to the maximum"
    assert fs[3].value == "x!", "a typed character opens the editor with that character"
    assert cv.contains("PREVIEW 64"), "the preview pane follows the edited values"

    # First frame: help and the choice list of the focused field sit in the right pane.
    cv = MemoryCanvas(120, 24, [KEY_ESCAPE])
    form(cv, "Options", fields(), preview=lambda f: f"PREVIEW {f[2].value}")
    assert cv.contains("kernel profile") and cv.contains("Choices:") and cv.contains("▸ desktop")
    assert cv.contains("PREVIEW 4") and cv.contains("‹ desktop ›")

    fs = fields()
    assert form(MemoryCanvas(120, 24, [KEY_ENTER, KEY_DOWN, KEY_ENTER, KEY_ESCAPE]), "O", fs) == "back"
    assert fs[0].value == "debug", "the popup list picks a choice"

    fs = fields()
    assert form(MemoryCanvas(120, 24, [KEY_HOME, KEY_END, KEY_ESCAPE]), "O", fs) == "back"
    assert fs[0].value == "desktop" and fs[1].value is False, (
        "Home/End do nothing on a choice; Esc leaves without changes"
    )
    fs = fields()
    form(MemoryCanvas(120, 24, [KEY_RIGHT, KEY_LEFT, KEY_ESCAPE]), "O", fs)
    assert fs[0].value == "desktop", "Left cycles back"

    fs = fields()
    form(
        MemoryCanvas(120, 24, [KEY_DOWN, KEY_DOWN, KEY_RIGHT, KEY_PGDN, KEY_HOME, KEY_END, KEY_TAB, KEY_ENTER]), "O", fs
    )
    assert fs[2].value == 64, "arrows step, PgDn steps by ten, Home/End jump to the range"

    fs = fields()
    form(MemoryCanvas(120, 24, [KEY_DOWN, KEY_DOWN, ord("7"), 21, KEY_TAB, KEY_ENTER]), "O", fs)
    assert fs[2].value == 4 and fs[2].initial == 4, "Ctrl-U restores the starting value"

    fs = fields()
    form(MemoryCanvas(120, 24, [KEY_DOWN, KEY_DOWN, ord("1"), KEY_BACKSPACE, ord("5"), KEY_TAB, KEY_ENTER]), "O", fs)
    assert fs[2].value == 5, "Backspace edits the typed digits"

    fs = fields()
    form(
        MemoryCanvas(
            120, 24, [KEY_DOWN, KEY_DOWN, KEY_DOWN, KEY_ENTER, KEY_END, ord("Z"), KEY_ENTER, KEY_TAB, KEY_ENTER]
        ),
        "O",
        fs,
    )
    assert fs[3].value == "devZ", "Enter opens the editor on the current text"

    fs = fields()
    form(MemoryCanvas(120, 24, [KEY_DOWN, ord("y"), KEY_DOWN, ord("n"), ord("2"), KEY_TAB, KEY_ENTER]), "O", fs)
    assert fs[1].value is True and fs[2].value == 2, (
        "y sets a bool; a letter is ignored on an int field, a digit is typed"
    )

    fs = fields()
    assert form(MemoryCanvas(120, 24, [KEY_TAB, KEY_LEFT, KEY_ENTER]), "O", fs) == "quit", "Left lands on Quit"
    assert form(MemoryCanvas(120, 24, [ord("q")]), "O", fs) == "quit"
    assert form(MemoryCanvas(120, 24, [KEY_ESCAPE]), "O", fs) == "back"
    assert form(MemoryCanvas(120, 24, [KEY_TAB, KEY_ESCAPE]), "O", fs) == "back"
    assert (
        form(
            MemoryCanvas(120, 24, [KEY_TAB, KEY_RIGHT, KEY_RIGHT, KEY_RIGHT, KEY_ENTER]),
            "O",
            fs,
            actions=(("save", "Save"),),
        )
        == "save"
    )

    fs = fields()
    keys = [KEY_DOWN] * 4 + [KEY_UP, KEY_DOWN, KEY_ENTER]
    assert form(MemoryCanvas(120, 24, keys), "O", fs) == "ok", (
        "Down past the last field reaches the actions, Up returns to it"
    )

    fs = fields()
    cv = MemoryCanvas(100, 20)
    cv.click(4, 17)
    assert form(cv, "O", fs) == "ok", "clicking the primary button runs"

    fs = fields()
    assert form(MemoryCanvas(30, 6, [KEY_ESCAPE]), "O", fs) == "back"
    assert form(MemoryCanvas(120, 24, [KEY_ENTER]), "O", []) == "ok", "an empty form runs"

    # The standalone editor.
    cv = MemoryCanvas(80, 12, [ord("b"), KEY_HOME, ord("a"), KEY_END, KEY_BACKSPACE, KEY_DELETE, KEY_ENTER])
    assert input_line(cv, "Name:", "cd") == "acd", (
        "insert, move home, insert, backspace at the end, delete at the end is a no-op"
    )
    assert input_line(MemoryCanvas(80, 12, [KEY_ESCAPE]), "Name:", "keep") is None
    assert input_line(MemoryCanvas(80, 12, [21, ord("z"), KEY_ENTER]), "Name:", "old") == "z", "Ctrl-U clears"
    assert input_line(MemoryCanvas(80, 12, [KEY_ENTER]), "Name:", "keep") == "keep"


# ---------- 6. confirm / table / viewer ----------


def _t_confirm() -> None:
    lines: list[tuple[str, str] | str] = [
        ("plain line", A_NORMAL),
        ("error line", A_ERR),
        *[f"row {i}" for i in range(40)],
    ]
    assert confirm(MemoryCanvas(100, 20, [KEY_ENTER]), "Plan", lines) == "ok"
    assert confirm(MemoryCanvas(100, 20, [KEY_RIGHT, KEY_ENTER]), "Plan", lines) == "back"
    assert confirm(MemoryCanvas(100, 20, [KEY_TAB, KEY_TAB, KEY_ENTER]), "Plan", lines) == "quit"
    assert confirm(MemoryCanvas(100, 20, [KEY_LEFT, KEY_ENTER]), "Plan", lines) == "quit", (
        "Left wraps to the last button"
    )
    assert confirm(MemoryCanvas(100, 20, [KEY_ESCAPE]), "Plan", lines) == "back"
    assert confirm(MemoryCanvas(100, 20, [ord("q")]), "Plan", lines) == "quit"
    assert confirm(MemoryCanvas(100, 20, [KEY_ENTER]), "Plan", lines, (("yes", "Yes"), ("no", "No"))) == "yes"
    assert confirm(MemoryCanvas(100, 20, [KEY_ESCAPE]), "Plan", lines, (("no", "No"),)) == "no", (
        "Esc falls back to the last button"
    )
    assert confirm(MemoryCanvas(100, 20, [KEY_ENTER]), "Danger", (), danger=True) == "ok"
    cv = MemoryCanvas(100, 20, [KEY_ESCAPE])
    confirm(cv, "Plan", lines)
    assert cv.contains("plain line") and cv.contains("row 12") and not cv.contains("row 13"), (
        "the first frame shows the head"
    )
    cv = MemoryCanvas(100, 20, [KEY_DOWN, KEY_ESCAPE])
    confirm(cv, "Plan", lines)
    assert cv.contains("error line") and cv.contains("row 13") and not cv.contains("row 14"), "Down scrolls one line"
    cv = MemoryCanvas(100, 20, [KEY_PGDN, KEY_ESCAPE])
    confirm(cv, "Plan", lines)
    assert cv.contains("row 27") and not cv.contains("row 12"), "PgDn pages down"
    cv = MemoryCanvas(100, 20, [KEY_PGDN, KEY_PGDN, KEY_ESCAPE])
    assert confirm(cv, "Plan", lines) == "back"
    assert cv.contains("row 39") and not cv.contains("plain line"), "two PgDn reach the end"
    cv = MemoryCanvas(100, 20)
    cv.click(12, 17)
    assert confirm(cv, "Plan", lines) == "back", "a click on a button presses it"
    cv = MemoryCanvas(100, 20)
    cv.click(5, 17)
    assert confirm(cv, "Plan", lines) == "ok"


def _t_table() -> None:
    headers = ["ID", "KIND", "BASE p50", "CAND p50", "UNIT"]
    rows = [[f"claim_{i:02}", "wall_time", "1.0", "1.2", "ns"] for i in range(30)]
    cv = MemoryCanvas(100, 20, [KEY_DOWN, KEY_DOWN, KEY_ENTER])
    assert table(cv, "Claims", headers, rows, aligns=["<", "<", ">", ">", "<"]) == 2
    assert cv.contains("claim_02") and cv.contains("3/30")
    cv = MemoryCanvas(100, 20, [KEY_ESCAPE])
    assert (
        table(cv, "Claims", headers, rows, row_attrs=[A_ERR] * 30, cell_attrs=[[A_OK] * 5 for _ in range(30)]) is None
    )
    assert cv.contains("BASE p50") and cv.contains("claim_00")
    assert table(MemoryCanvas(100, 20, [KEY_END, KEY_ENTER]), "C", headers, rows) == 29
    assert table(MemoryCanvas(100, 20, [KEY_ESCAPE]), "C", headers, rows) is None
    assert table(MemoryCanvas(100, 20, [KEY_ENTER]), "C", headers, rows, selectable=False) is None
    assert table(MemoryCanvas(100, 20, [KEY_ENTER]), "C", headers, []) is None, "an empty table closes"
    wide = [["x" * 40, "y" * 30, "z" * 20, "w" * 20, "ns"] for _ in range(3)]
    cv = MemoryCanvas(44, 20, [KEY_ESCAPE])
    assert table(cv, "Wide", headers, wide, max_col=40) is None
    assert cv.contains("›") and not cv.contains("‹"), "a table wider than the screen says there is more to the right"
    cv = MemoryCanvas(44, 20, [KEY_RIGHT, KEY_ENTER])
    assert table(cv, "Wide", headers, wide, max_col=40) == 0
    assert cv.contains("‹"), "Right pans and says there is more to the left"
    cv = MemoryCanvas(100, 20)
    cv.click(3, 5, clicks=2)
    assert table(cv, "C", headers, rows) == 2, "a double-click picks the row"
    assert table(MemoryCanvas(100, 20, [KEY_UP, KEY_ENTER]), "C", headers, rows) == 29, "Up wraps to the last row"


def _t_viewer() -> None:
    lines = [f"line {i}" for i in range(100)]
    cv = MemoryCanvas(60, 14, [KEY_ESCAPE])
    viewer(cv, "Log", lines)
    assert cv.contains("line 11") and not cv.contains("line 12") and cv.contains("of 100")
    cv = MemoryCanvas(60, 14, [KEY_PGDN, KEY_ESCAPE])
    viewer(cv, "Log", lines)
    assert cv.contains("line 12") and cv.contains("line 23") and not cv.contains("line 11"), "PgDn pages down"
    cv = MemoryCanvas(60, 14, [KEY_END, KEY_ESCAPE])
    viewer(cv, "Log", lines)
    assert cv.contains("line 99"), "End jumps to the tail"
    cv = MemoryCanvas(60, 14, [KEY_ESCAPE])
    viewer(cv, "Log", ["word " * 100], wrap=True)
    assert sum(1 for line in cv.text() if "word" in line) == 10, "wrap mode breaks a long line across rows"


# ---------- 7. plain prompts ----------


def _t_plain() -> None:
    import contextlib
    import io

    sink = io.StringIO()
    with contextlib.redirect_stdout(sink):  # the prompts go to a buffer, not into the selftest report
        _plain_scenarios()
    out = sink.getvalue()
    assert "1. Alpha" in out and "[x] 1. A" in out and "Pick:" in out, out


def _plain_scenarios() -> None:
    def ui(*answers: str) -> PlainUI:
        pool = list(answers)
        return PlainUI(reader=lambda _prompt: pool.pop(0))

    choices = [Choice("a", "Alpha", detail="first line\nsecond"), Choice("b", "Beta", hint="2nd")]
    assert ui("2").menu("T", choices) == "b"
    assert ui("").menu("T", choices, default="b") == "b"
    assert ui("q").menu("T", choices) is None
    assert ui("9", "1").menu("T", choices) == "a"

    rows: list[Choice | Header] = [
        Header("G"),
        Choice("a", "A"),
        Choice("b", "B", enabled=False, reason="x"),
        Choice("c", "C"),
    ]
    assert ui("1 3", "").multiselect("T", rows, set()) == ("ok", {"a", "c"})
    assert ui("2", "").multiselect("T", rows, set()) == ("ok", set()), "a disabled row stays unchecked"
    assert ui("a", "").multiselect("T", rows, set())[1] == {"a", "c"}
    assert ui("b").multiselect("T", rows, set())[0] == "back"
    assert ui("q").multiselect("T", rows, set())[0] == "quit"
    presets = [Preset("all", "All", lambda: {"a", "b", "c"})]
    assert ui("=1", "").multiselect("T", rows, set(), presets=presets)[1] == {"a", "b", "c"}

    fs = [
        Field("b", "On", "bool", True),
        Field("c", "Pick", "choice", "x", choices=[("Ex", "x"), ("Why", "y")]),
        Field("n", "Num", "int", 4, minimum=1, maximum=9),
        Field("t", "Tag", "text", "old"),
    ]
    assert ui("", "2", "99", "", "").form("F", fs) == "ok"
    assert fs[0].value is True and fs[1].value == "y" and fs[2].value == 9 and fs[3].value == "old"
    fs = [Field("b", "On", "bool", False)]
    assert ui("y", "back").form("F", fs) == "back"
    assert fs[0].value is True
    assert ui("").confirm("Go") == "ok"
    assert ui("back").confirm("Go") == "back"
    assert ui("3").confirm("Go") == "quit"
    assert ui("").confirm("Go", (), (("yes", "Yes"),)) == "yes"

    def eof(_prompt: str) -> str:
        raise EOFError

    try:
        PlainUI(reader=eof).menu("T", choices)
        raise AssertionError("EOF must raise PlainCancelled at a menu")
    except PlainCancelled:
        pass
    assert PlainUI(reader=eof).confirm("Go") == "quit"
    assert PlainUI(reader=eof).multiselect("T", rows, set())[0] == "quit"


# ---------- 8. steps ----------


def _t_steps() -> None:
    assert Step("s", ["echo", "a b"]).preview() == "echo 'a b'"
    assert Step("s", lambda: ["x", "1"]).command() == ["x", "1"], "argv may be resolved late"
    ghost = "soliton-no-such-tool-xyz"
    fake = Step("needs a ghost", ["true"], tools=(ghost, "true"))
    gaps = prerequisite_gaps([fake])
    assert len(gaps) == 1 and gaps[0].subject == f"`{ghost}`" and gaps[0].affects == "needs a ghost"
    assert "not in the tool catalog" in gaps[0].note
    assert prerequisite_gaps([fake, fake]) == gaps, "gaps are de-duplicated"
    assert prerequisite_gaps([]) == []
    present = Path(sys.executable).name
    if shutil.which(present):
        assert prerequisite_gaps([Step("ok", ["true"], tools=(present,))]) == []

    seen: list[str] = []
    with tempfile.TemporaryDirectory(prefix="soliton-tui-steps-") as td:
        root = Path(td)
        good = Step("say", [*PY, "import sys; print('hi'); print('there', file=sys.stderr)"])
        result = run_step(good, 0, cwd=root, on_line=lambda _i, line: seen.append(line))
        assert result.ok and result.returncode == 0, result.output
        # stdout and stderr share one pipe; with -u the order is the order the child wrote them.
        assert result.output.splitlines() == ["hi", "there"] and seen == ["hi", "there"], result.output

        bad = Step("fail", [*PY, "raise SystemExit(3)"])
        result = run_step(bad, 1, cwd=root)
        assert not result.ok and result.returncode == 3

        skipped = run_step(fake, 0, cwd=root)
        assert skipped.skipped and not skipped.ok and ghost in skipped.note

        gone = run_step(Step("nope", [ghost]), 0, cwd=root)
        assert gone.skipped and "cannot start" in gone.note

        slow = Step("slow", [*PY, "import time; time.sleep(30)"], timeout=0.4)
        started = time.monotonic()
        result = run_step(slow, 0, cwd=root)
        assert not result.ok and "timeout" in result.note and time.monotonic() - started < 4.0

        polls = iter([None, None, "cancel"])

        def cancel_after_start() -> str | None:
            return next(polls, "cancel")

        result = run_step(slow, 0, cwd=root, on_poll=cancel_after_start)
        assert result.cancelled and not result.ok and time.monotonic() - started < 8.0

        echoed = run_step(Step("quiet", [*PY, "pass"]), 0, cwd=root, echo=True)
        assert echoed.ok and echoed.output == "", "echo hands the terminal to the child"

        plan = [good, bad, Step("never", [*PY, "print('x')"])]
        results = run_steps(plan, cwd=root)
        assert [r.ok for r in results[:2]] == [True, False]
        assert results[2].skipped and results[2].returncode is None, "a failed step stops the plan"
        results = run_steps([Step("opt", [*PY, "raise SystemExit(1)"], optional=True), good], cwd=root)
        assert results[0].ok is False and results[1].ok, "an optional failure does not stop the plan"
        results = run_steps(plan, cwd=root, stop_on_fail=False)
        assert results[2].ok

        # an empty plan draws no window and runs nothing (the Boot check button once hit this)
        cv = MemoryCanvas(100, 24, [])
        results = run_steps_live(cv, [], title="Empty", cwd=root)
        assert results == [] and not cv.contains("nothing to run")

        # Live runner without a TTY: MemoryCanvas with a timeout plays the role of the screen.
        cv = MemoryCanvas(100, 24, [])
        cv.set_timeout(1)
        results = run_steps_live(cv, [good], title="Building", cwd=root, log_path=root / "logs" / "x.log")
        assert results[0].ok and cv.contains("PASS") and cv.contains("✓")
        assert (root / "logs" / "x.log").read_text(encoding="utf-8").startswith("\n===== [1/1] say =====\nhi\n")

        cv = MemoryCanvas(100, 24, [3, 3])
        results = run_steps_live(cv, [slow], title="Stuck", cwd=root)
        assert results[0].cancelled and cv.contains("cancelled"), "two Ctrl-C presses cancel"

        cv = MemoryCanvas(100, 24, [])
        results = run_steps_live(cv, [bad, good], title="Failing", cwd=root)
        assert not results[0].ok and results[1].skipped and cv.contains("1 failed")

        from tui import run_steps_plain

        printed: list[str] = []
        results = run_steps_plain([bad], cwd=root, echo=False, out=printed.append)
        assert not results[0].ok and any("exit 3" in line for line in printed)
        printed = []
        results = run_steps_plain([fake], cwd=root, echo=False, out=printed.append)
        assert results[0].skipped and any(ghost in line and "needs a ghost" in line for line in printed), printed


# ---------- 8b. host prerequisites ----------


def _t_host() -> None:
    from tui import host

    assert host.platform_id() in {
        "arch",
        "ubuntu",
        "debian",
        "fedora",
        "opensuse",
        "alpine",
        "macos",
        "windows",
        "freebsd",
        "generic",
    }
    assert host.install_command("pkg", "arch") == "sudo pacman -S pkg"
    assert host.install_command("pkg", "ubuntu") == "sudo apt install pkg"
    assert host.install_command("pkg", "debian") == "sudo apt install pkg"
    assert host.install_command("pkg", "fedora") == "sudo dnf install pkg"
    assert host.install_command("pkg", "opensuse") == "sudo zypper install pkg"
    assert host.install_command("pkg", "alpine") == "sudo apk add pkg"
    assert host.install_command("pkg", "macos") == "brew install pkg"
    assert "package manager" in host.install_command("pkg", "generic")

    # Package names mirror the setup catalogs: Arch from toolchain-pins.toml, Ubuntu from setup-platforms.toml.
    assert host.describe_tool("qemu-img", "x", "arch").install == "sudo pacman -S qemu-img"
    assert host.describe_tool("qemu-img", "x", "ubuntu").install == "sudo apt install qemu-utils"
    assert host.describe_tool("qemu-img", "x", "debian").install == "sudo apt install qemu-utils"
    assert host.describe_tool("sgdisk", "x", "arch").install == "sudo pacman -S gptfdisk"
    assert host.describe_tool("sgdisk", "x", "ubuntu").install == "sudo apt install gdisk"
    assert host.describe_tool("xorriso", "x", "arch").install == "sudo pacman -S libisoburn"
    assert host.describe_tool("mcopy", "x", "opensuse").install == "sudo zypper install mtools"
    assert host.describe_tool("valgrind", "x", "fedora").install == "sudo dnf install valgrind"
    cargo = host.describe_tool("cargo", "compile", "arch")
    assert (
        cargo.install == "sudo pacman -S rustup"
        and cargo.solution == host.SETUP_BUILD
        and cargo.purpose.startswith("compile")
    )
    unknown = host.describe_tool("no-such-binary-xyz", "step x", "arch")
    assert unknown.subject == "`no-such-binary-xyz`" and "not in the tool catalog" in unknown.note
    vmware = host.describe_tool("vmware", "launch", "arch")
    assert (
        vmware.install == "" and "AUR" in vmware.note and "copy the prepared" in vmware.note and vmware.solution == ""
    )

    ovmf = host.describe_file("ovmf", "boot", "arch")
    assert ovmf.install == "sudo pacman -S edk2-ovmf" and ovmf.solution == host.SETUP_M0 and "/usr/share/" in ovmf.note
    assert host.describe_file("ovmf", "boot", "ubuntu").install == "sudo apt install ovmf"
    limine = host.describe_file("limine-cd", "iso", "ubuntu")
    assert limine.install == "" and "no Limine package" in limine.note, "Ubuntu has no Limine package: say so"
    assert "unknown file key" in host.describe_file("no-such-file-key", "x", "arch").note

    # The warning names what, why, and how to fix it; the one-line note does the same for a skipped step.
    gap = host.describe_tool("qemu-img", "VMware .vmdk disks", "arch")
    rows = [row[0] for row in gap.lines()]
    assert rows[0].startswith("  ! Missing `qemu-img` — convert") and rows[1].endswith(
        "needed for : VMware .vmdk disks"
    )
    text = "\n".join(rows)
    assert "install    : sudo pacman -S qemu-img" in text and "or run     : " + host.SETUP_M0 in text, text
    assert gap.short == "missing `qemu-img` — needed for VMware .vmdk disks; fix: sudo pacman -S qemu-img"
    assert gap.console().splitlines()[0].endswith(".vmdk disk.")
    block = host.gaps_lines([gap, host.describe_tool("sgdisk", "gpt", "arch")])
    assert block[0][0].startswith("  ! Missing prerequisites — 2 step(s)") and block[0][1] == A_ERR
    assert host.gaps_lines([]) == []
    # A tool without a distro package offers the repo-side solution first and keeps its manual instructions.
    no_pkg = host.describe_tool("vmware", "launch", "ubuntu")
    rows = [row[0] for row in no_pkg.lines()]
    assert not any("install    :" in row for row in rows) and "or run" not in " ".join(rows)
    assert any("note       :" in row and "copy the prepared" in row for row in rows)

    # Live checks: a present tool is no gap; an absent one is, with this host's package manager.
    present = Path(sys.executable).name
    if shutil.which(present):
        assert host.tool_gap(present, "x") is None
    ghost = "soliton-no-such-tool-xyz"
    live = host.tool_gap(ghost, "y")
    assert live is not None and live.subject == f"`{ghost}`"
    assert host.describe_tool(ghost, "y", host.platform_id()) == live
    assert host.file_gap("no-such-file-key", "x") is not None
    kvm = host.kvm_gap("x")
    assert kvm is None or "kvm" in kvm.subject.lower()
    assert host.step_gaps((), ("no-such-file-key",), "iso") == [
        host.describe_file("no-such-file-key", "iso", host.platform_id())
    ]


# ---------- 9. real curses over a pseudo-terminal ----------


class _Shadow(MemoryCanvas):
    """A MemoryCanvas that forwards every draw call to a real canvas of the same size."""

    def __init__(self, real: Canvas) -> None:
        super().__init__(real.width, real.height)
        self._real = real

    def clear(self) -> None:
        self._real.clear()
        super().clear()

    def put(self, y: int, x: int, text: str, width: int | None = None, attr: str = A_NORMAL) -> None:
        self._real.put(y, x, text, width, attr)
        super().put(y, x, text, width, attr)

    def fill(self, y: int, text: str = "", attr: str = A_NORMAL) -> None:
        self._real.fill(y, text, attr)
        super().fill(y, text, attr)

    def box(self, y: int, x: int, h: int, w: int, title: str = "", attr: str = A_BORDER) -> None:
        self._real.box(y, x, h, w, title, attr)
        super().box(y, x, h, w, title, attr)

    def refresh(self) -> None:
        self._real.refresh()

    def set_timeout(self, ms: int) -> None:
        self._real.set_timeout(ms)

    def getch(self) -> int:
        key = self._real.getch()
        self.last_mouse = self._real.last_mouse
        return key


def _t_pty() -> None:
    """A real curses session on a pseudo-terminal: keys in, the exact rendered frames out."""
    import fcntl
    import pty
    import select
    import termios

    master, slave = pty.openpty()
    frames_r, frames_w = os.pipe()
    # Fix the window size before the child starts so curses sees a known geometry.
    fcntl.ioctl(master, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 110, 0, 0))
    pid = os.fork()
    if pid == 0:  # child: own the pty as its controlling terminal and run real dialogs
        code = 4
        try:
            os.setsid()
            fcntl.ioctl(slave, termios.TIOCSCTTY, 0)
            os.dup2(slave, 0)
            os.dup2(slave, 1)
            os.dup2(slave, 2)
            os.close(master)
            os.close(slave)
            os.close(frames_r)
            os.environ["TERM"] = "xterm-256color"
            os.environ["LINES"] = "30"
            os.environ["COLUMNS"] = "110"
            snapshots: list[str] = []

            def dialog(cv: Canvas) -> int:
                shadow = _Shadow(cv)
                pick = menu(
                    shadow,
                    "Soliton pty smoke",
                    [
                        Choice("a", "Alpha", hint="first", detail="details of alpha"),
                        Choice("b", "Beta", hint="second", detail="details of beta"),
                    ],
                    subtitle="subtitle here",
                )
                snapshots.append("\n".join(shadow.text()))
                if pick != "b":
                    return 3
                shadow.clear()
                fs = [Field("cpus", "vCPUs", "int", 2, minimum=1, maximum=8, help="cpu count")]
                res = form(shadow, "Form smoke", fs, preview=lambda _f: "PREVIEW-MARK")
                snapshots.append("\n".join(shadow.text()))
                if res != "ok" or fs[0].value != 3:
                    return 5
                return 0

            code = App(mouse=False).run(dialog)
            os.write(frames_w, ("\x00FRAME\x00".join(snapshots) + "\x00END\x00").encode("utf-8"))
        except BaseException:  # noqa: BLE001 — a forked child must never fall through into the parent's code
            code = 4
        os._exit(code)

    os.close(slave)
    os.close(frames_w)
    os.set_blocking(master, False)
    os.set_blocking(frames_r, False)
    screen = bytearray()
    frames = bytearray()

    def pump(duration: float) -> None:
        deadline = time.monotonic() + duration
        while time.monotonic() < deadline:
            ready, _w, _x = select.select([master, frames_r], [], [], 0.05)
            for fd in ready:
                try:
                    chunk = os.read(fd, 65536)
                except OSError:
                    continue
                if fd == master:
                    screen.extend(chunk)
                else:
                    frames.extend(chunk)

    def send(data: bytes) -> None:
        pump(0.4)
        os.write(master, data)

    status: int | None = None
    try:
        pump(1.0)
        send(b"\x1b[B")  # Down (normal-mode cursor key form) → Beta
        send(b"\r")  # Enter
        send(b"\x1bOC")  # Right (application-mode form) → vCPUs = 3
        send(b"\t")  # Tab → actions
        send(b"\r")  # Enter → Run
        deadline = time.monotonic() + 10.0
        while time.monotonic() < deadline:
            pump(0.1)
            done, raw = os.waitpid(pid, os.WNOHANG)
            if done:
                status = os.waitstatus_to_exitcode(raw)
                break
        else:
            os.kill(pid, 9)
            os.waitpid(pid, 0)
            raise AssertionError("pty smoke test: the curses session did not finish in time")
        pump(0.3)
    finally:
        os.close(master)
        os.close(frames_r)
    assert status == 0, f"pty smoke test: the dialog flow exited with {status}"
    parts = bytes(frames).decode("utf-8", errors="replace").split("\x00FRAME\x00")
    assert len(parts) == 2 and parts[1].endswith("\x00END\x00"), "pty smoke test: the child sent no frames"
    menu_frame, form_frame = parts[0], parts[1][: -len("\x00END\x00")]
    # The snapshot is the last frame before Enter: the cursor already sits on Beta.
    for needle in (
        "Soliton pty smoke",
        "subtitle here",
        "Alpha",
        "Beta",
        "details of beta",
        "first",
        "second",
        "▸ 2 Beta",
    ):
        assert needle in menu_frame, f"pty smoke test: {needle!r} missing from the rendered menu frame"
    for needle in ("Form smoke", "vCPUs", "cpu count", "PREVIEW-MARK", "▶ Run", "Range 1 … 8"):
        assert needle in form_frame, f"pty smoke test: {needle!r} missing from the rendered form frame"
    raw_screen = bytes(screen)
    assert b"\x1b[?1049l" in raw_screen, "pty smoke test: curses must leave the alternate screen on exit"
    assert b"Soliton pty smoke" in raw_screen, "pty smoke test: the title never reached the terminal"


def run_selftest(*, pty_test: bool = True) -> int:
    _t_text()
    _t_canvas()
    _t_menu()
    _t_multiselect()
    _t_form()
    _t_confirm()
    _t_table()
    _t_viewer()
    _t_plain()
    _t_steps()
    _t_host()
    ran_pty = False
    if pty_test and sys.platform not in ("win32",) and App.available():
        try:
            import fcntl  # noqa: F401
            import pty  # noqa: F401
            import termios  # noqa: F401
        except ImportError:
            pass
        else:
            _t_pty()
            ran_pty = True
    suffix = " + real curses over a pty" if ran_pty else ""
    print(
        "tui selftest: OK (text metrics + canvas + menu/multiselect/form/confirm/table/viewer "
        f"on scripted input + plain prompts + step runner + host prerequisites{suffix})"
    )
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Headless self-test of the Soliton tui toolkit.")
    parser.add_argument("--no-pty", action="store_true", help="Skip the real-curses pseudo-terminal smoke test.")
    parser.add_argument("--selftest", action="store_true", help="Present for symmetry with the other scripts.")
    args = parser.parse_args()
    return run_selftest(pty_test=not args.no_pty)


if __name__ == "__main__":
    raise SystemExit(main())
