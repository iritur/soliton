# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Core of the shared terminal UI toolkit for Soliton developer CLIs (ADR-024, ADR-025).

Every dialog is written against the small `Canvas` protocol, which has two backends:

  - `CursesCanvas` draws through the stdlib `curses` module on a POSIX TTY, using the
    rounded boxes and the palette of `tools/scripts/setup.py`.
  - `MemoryCanvas` keeps cells in a grid and replays scripted keys, so `--selftest`
    exercises the real dialog logic without a terminal.

`curses` is imported defensively: the scripts must stay runnable on Windows and on
terminals without terminfo, where they fall back to `tui.plain.PlainUI` prompts.

Usage (library):
    from tui import App, menu, Choice

    App().run(lambda cv: menu(cv, "Title", [Choice("a", "Alpha"), Choice("b", "Beta")]))
"""

from __future__ import annotations

import os
import re
import sys
import time
import unicodedata
from collections.abc import Callable, Sequence
from dataclasses import dataclass
from typing import Any, Protocol, TypeVar

_curses: Any
try:
    import curses as _curses_mod

    _curses = _curses_mod
except ImportError:
    _curses = None

T = TypeVar("T")

# ---------- ANSI (plain mode) ----------

RESET = "\033[0m"
BOLD = "\033[1m"
DIM = "\033[2m"
CYAN = "\033[36m"
GREEN = "\033[32m"
YELLOW = "\033[33m"
RED = "\033[31m"
BLUE = "\033[34m"
MAGENTA = "\033[35m"

STATUS_COLOR = {"ok": GREEN, "warn": YELLOW, "err": RED, "": ""}


def use_color(stream: Any = None) -> bool:
    stream = sys.stdout if stream is None else stream
    try:
        tty = bool(stream.isatty())
    except (AttributeError, ValueError):
        tty = False
    return tty and os.environ.get("NO_COLOR") is None and os.environ.get("TERM") != "dumb"


def c(code: str, text: str) -> str:
    """Wrap `text` in an ANSI colour when the terminal supports it."""
    return f"{code}{text}{RESET}" if code and use_color() else text


# ---------- Attribute tokens (backend independent) ----------
# Tokens join with "+": "err+bold", "dim+reverse".

A_NORMAL = ""
A_TITLE = "title"  # white on blue: the top bar
A_BORDER = "border"  # cyan: boxes and headers
A_OK = "ok"
A_WARN = "warn"
A_ERR = "err"
A_CURSOR = "cursor"  # black on cyan: the selection bar
A_DIM = "dim"
A_BOLD = "bold"
A_REVERSE = "reverse"
A_ACCENT = "accent"  # magenta: hotkeys and tags
A_HEAD = "head"
A_KEY = "key"
A_UNDERLINE = "underline"

_BADGE_ATTR = {"ok": A_OK, "warn": A_WARN, "err": A_ERR}


def badge_attr(badge: str) -> str:
    return _BADGE_ATTR.get(badge, A_DIM)


# ---------- Text metrics ----------

# CSI sequences, OSC strings, two-character escapes and charset selections such as `ESC ( B`.
_ANSI_RE = re.compile(r"\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[()*+][0-~]|\x1b[@-Z\\-_]")
_CTRL_RE = re.compile(r"[\x00-\x08\x0b-\x1f\x7f-\x9f]")
_ZERO_WIDTH = frozenset("\u200b\u200c\u200d\u2060\ufe0f")


def strip_ansi(text: str) -> str:
    return _ANSI_RE.sub("", text)


def sanitize(text: str) -> str:
    """Make text drawable: drop escape sequences and control characters, expand tabs."""
    return _CTRL_RE.sub("", strip_ansi(text).replace("\t", "  "))


def char_width(ch: str) -> int:
    """Terminal cells taken by one character (2 for CJK/emoji, 0 for combining marks)."""
    if ch in _ZERO_WIDTH or unicodedata.combining(ch):
        return 0
    return 2 if unicodedata.east_asian_width(ch) in ("W", "F") else 1


def text_width(text: str) -> int:
    return sum(char_width(ch) for ch in text)


def clip_cells(text: str, max_cells: int) -> str:
    """Truncate to at most `max_cells` cells without splitting a wide character."""
    if max_cells <= 0:
        return ""
    out: list[str] = []
    used = 0
    for ch in text:
        width = char_width(ch)
        if used + width > max_cells:
            break
        out.append(ch)
        used += width
    return "".join(out)


def fit(text: str, width: int, align: str = "<") -> str:
    """Clip or pad `text` to exactly `width` cells. align: "<" left, ">" right, "^" centre."""
    clipped = clip_cells(text, width)
    pad = max(0, width - text_width(clipped))
    if align == ">":
        return " " * pad + clipped
    if align == "^":
        left = pad // 2
        return " " * left + clipped + " " * (pad - left)
    return clipped + " " * pad


def slice_cells(text: str, start: int, width: int) -> str:
    """The `width`-cell window of `text` beginning `start` cells in (horizontal panning)."""
    out: list[str] = []
    used = 0
    for ch in text:
        w = char_width(ch)
        if used + w <= start:
            used += w
            continue
        if used < start:  # a wide character straddles the cut
            used += w
            continue
        if used - start + w > width:
            break
        out.append(ch)
        used += w
    return "".join(out)


def ellipsize(text: str, width: int) -> str:
    """Clip to `width` cells, marking a cut with a leading ellipsis."""
    if text_width(text) <= width:
        return text
    return ("…" + clip_cells(text, max(0, width - 1)))[-max(1, width) :]


def wrap_cells(text: str, width: int) -> list[str]:
    """Word-wrap to `width` cells; words longer than the width are hard-broken."""
    if width <= 0:
        return [text]
    out: list[str] = []
    for raw in text.split("\n"):
        line = ""
        for word in raw.split(" "):
            candidate = word if not line else f"{line} {word}"
            if text_width(candidate) <= width:
                line = candidate
                continue
            if line:
                out.append(line)
            piece = ""
            for ch in word:
                if text_width(piece) + char_width(ch) > width:
                    out.append(piece)
                    piece = ""
                piece += ch
            line = piece
        out.append(line)
    return out


# ---------- Keys (normalised across backends) ----------

KEY_NONE = -1
KEY_ESCAPE = 27
KEY_ENTER = 10
KEY_TAB = 9
KEY_BACKSPACE = 127
KEY_UP = -100
KEY_DOWN = -101
KEY_LEFT = -102
KEY_RIGHT = -103
KEY_HOME = -104
KEY_END = -105
KEY_PGUP = -106
KEY_PGDN = -107
KEY_DELETE = -108
KEY_INSERT = -109
KEY_RESIZE = -110
KEY_BTAB = -111
KEY_SCROLL_UP = -112
KEY_SCROLL_DOWN = -113
KEY_CLICK = -114

_ARROW_KEYS = ("KEY_UP", "KEY_DOWN", "KEY_LEFT", "KEY_RIGHT", "KEY_HOME", "KEY_END")

# Final byte of the two common cursor-key escape forms: CSI (`ESC [ A`) and SS3 (`ESC O A`).
_ESC_FINAL = {"A": KEY_UP, "B": KEY_DOWN, "C": KEY_RIGHT, "D": KEY_LEFT, "H": KEY_HOME, "F": KEY_END}


def normalize_key(ch: int) -> int:
    """Map raw `curses.getch()` values onto the backend-independent key constants."""
    if _curses is None:
        return ch
    table: list[tuple[Any, int]] = [
        (_curses.KEY_UP, KEY_UP),
        (_curses.KEY_DOWN, KEY_DOWN),
        (_curses.KEY_LEFT, KEY_LEFT),
        (_curses.KEY_RIGHT, KEY_RIGHT),
        (_curses.KEY_HOME, KEY_HOME),
        (_curses.KEY_END, KEY_END),
        (_curses.KEY_NPAGE, KEY_PGDN),
        (_curses.KEY_PPAGE, KEY_PGUP),
        (_curses.KEY_DC, KEY_DELETE),
        (_curses.KEY_IC, KEY_INSERT),
        (_curses.KEY_BACKSPACE, KEY_BACKSPACE),
        (_curses.KEY_BTAB, KEY_BTAB),
        (8, KEY_BACKSPACE),
        (13, KEY_ENTER),
        (343, KEY_ENTER),  # KEY_ENTER on the keypad
    ]
    for raw, norm in table:
        if ch == raw:
            return norm
    # Shifted cursor keys arrive as separate curses constants; treat them as their base key.
    for name in _ARROW_KEYS:
        shifted = getattr(_curses, f"KEY_S{name[4:]}", None)
        if shifted is not None and ch == shifted:
            return normalize_key(getattr(_curses, name))
    for shifted, base in (
        (getattr(_curses, "KEY_SNEXT", None), KEY_PGDN),
        (getattr(_curses, "KEY_SPREVIOUS", None), KEY_PGUP),
        (263, KEY_BACKSPACE),
    ):
        if shifted is not None and ch == shifted:
            return base
    return ch


def is_printable(ch: int) -> bool:
    return 0x20 <= ch < 0x7F or ch >= 0xA0


# ---------- Canvas ----------


@dataclass(frozen=True)
class MouseEvent:
    x: int
    y: int
    clicks: int = 1


class ScriptedInputExhausted(RuntimeError):
    """A MemoryCanvas dialog asked for more keys than the script provided."""


# An exhausted script must die loudly, not drip KEY_NONE forever: a dialog that
# redraws on every poll would spin a test (or a CI job) to its wall-clock kill
# instead of naming the flow/script mismatch. High enough that legitimate
# polling loops (live_window redraws at ~10 Hz for a <= 20 s boot) never trip.
MEMORY_SPIN_LIMIT: int = 10_000


class Canvas(Protocol):
    """Drawing and input surface every dialog is written against."""

    last_mouse: MouseEvent | None

    @property
    def height(self) -> int: ...

    @property
    def width(self) -> int: ...

    def clear(self) -> None: ...

    def put(self, y: int, x: int, text: str, width: int | None = None, attr: str = A_NORMAL) -> None: ...

    def fill(self, y: int, text: str = "", attr: str = A_NORMAL) -> None: ...

    def box(self, y: int, x: int, h: int, w: int, title: str = "", attr: str = A_BORDER) -> None: ...

    def refresh(self) -> None: ...

    def getch(self) -> int: ...

    def set_timeout(self, ms: int) -> None: ...


class MemoryCanvas:
    """Grid-backed canvas: records every cell and replays scripted input."""

    def __init__(self, width: int = 100, height: int = 30, keys: Sequence[int | MouseEvent] = ()) -> None:
        self._w = width
        self._h = height
        self.grid: list[list[tuple[str, str]]] = [[(" ", A_NORMAL) for _ in range(width)] for _ in range(height)]
        self._events: list[int | MouseEvent] = list(keys)
        self.refreshes = 0
        self.timeout_ms = -1
        self.last_mouse: MouseEvent | None = None
        self.consumed = 0
        self._idle = 0

    @property
    def height(self) -> int:
        return self._h

    @property
    def width(self) -> int:
        return self._w

    def resize(self, width: int, height: int) -> None:
        self._w, self._h = width, height
        self.grid = [[(" ", A_NORMAL) for _ in range(width)] for _ in range(height)]

    def push(self, *events: int | MouseEvent) -> None:
        self._events.extend(events)

    def click(self, x: int, y: int, clicks: int = 1) -> None:
        self.push(MouseEvent(x, y, clicks), KEY_CLICK)

    def clear(self) -> None:
        for row in self.grid:
            for x, cell in enumerate(row):
                row[x] = (" ", A_NORMAL)

    def put(self, y: int, x: int, text: str, width: int | None = None, attr: str = A_NORMAL) -> None:
        if y < 0 or y >= self._h or x < 0 or x >= self._w:
            return
        limit = self._w - x - (1 if y == self._h - 1 else 0)
        if width is not None:
            limit = min(limit, width)
        for ch in clip_cells(sanitize(text), limit):
            width_ch = char_width(ch)
            if width_ch == 0:
                # Combining marks join the cell they modify so `text()` reproduces the glyph.
                if x == 0:
                    continue
                prev = self.grid[y][x - 1]
                self.grid[y][x - 1] = (prev[0] + ch, prev[1])
                continue
            if width_ch == 2 and x + 1 < self._w:
                self.grid[y][x + 1] = ("", attr)
            self.grid[y][x] = (ch, attr)
            x += width_ch

    def fill(self, y: int, text: str = "", attr: str = A_NORMAL) -> None:
        if y < 0 or y >= self._h:
            return
        limit = self._w - (1 if y == self._h - 1 else 0)
        self.put(y, 0, fit(sanitize(text), limit), limit, attr)

    def box(self, y: int, x: int, h: int, w: int, title: str = "", attr: str = A_BORDER) -> None:
        if h < 3 or w < 4:
            return
        self.put(y, x, "╭" + "─" * (w - 2) + "╮", w, attr)
        for row in range(y + 1, y + h - 1):
            self.put(row, x, "│", 1, attr)
            self.put(row, x + w - 1, "│", 1, attr)
        self.put(y + h - 1, x, "╰" + "─" * (w - 2) + "╯", w, attr)
        if title:
            self.put(y, x + 2, f" {title} ", w - 4, attr + "+bold")

    def refresh(self) -> None:
        self.refreshes += 1

    def set_timeout(self, ms: int) -> None:
        self.timeout_ms = ms

    def getch(self) -> int:
        if self._events:
            self.consumed += 1
            self._idle = 0
            event = self._events.pop(0)
            if isinstance(event, MouseEvent):
                self.last_mouse = event
                return KEY_CLICK
            return event
        if self.timeout_ms > 0:
            self._idle += 1
            if self._idle >= MEMORY_SPIN_LIMIT:
                raise ScriptedInputExhausted(
                    f"scripted flow consumed {self.consumed} keys and then spun {self._idle} idle polls "
                    "waiting for more — the flow wants keys the script does not provide"
                )
            return KEY_NONE
        raise ScriptedInputExhausted("scripted input exhausted while a dialog waited for a key")

    def text(self) -> list[str]:
        return ["".join(cell[0] for cell in row).rstrip() for row in self.grid]

    def cell(self, y: int, x: int) -> tuple[str, str]:
        return self.grid[y][x]

    def row_of(self, needle: str) -> int | None:
        for y, line in enumerate(self.text()):
            if needle in line:
                return y
        return None

    def contains(self, needle: str) -> bool:
        return self.row_of(needle) is not None


class CursesCanvas:
    """Curses-backed canvas. Clipping and the bottom-right corner are handled here."""

    def __init__(self, win: Any, *, mouse: bool = True) -> None:
        self._win = win
        self.last_mouse: MouseEvent | None = None
        if _curses.has_colors():
            _curses.start_color()
            try:
                _curses.use_default_colors()
            except _curses.error:
                pass
            _curses.init_pair(1, _curses.COLOR_CYAN, -1)
            _curses.init_pair(2, _curses.COLOR_GREEN, -1)
            _curses.init_pair(3, _curses.COLOR_YELLOW, -1)
            _curses.init_pair(4, _curses.COLOR_RED, -1)
            _curses.init_pair(5, _curses.COLOR_BLACK, _curses.COLOR_CYAN)
            _curses.init_pair(6, _curses.COLOR_WHITE, _curses.COLOR_BLUE)
            _curses.init_pair(7, _curses.COLOR_MAGENTA, -1)
        if mouse:
            try:
                _curses.mousemask(_curses.ALL_MOUSE_EVENTS | _curses.REPORT_MOUSE_POSITION)
            except _curses.error:
                pass
        try:
            _curses.curs_set(0)
        except _curses.error:
            pass
        try:
            # Esc must feel instant: the default 1 s delay would make "Esc = back" look broken.
            _curses.set_escdelay(25)
        except AttributeError:
            pass
        win.keypad(True)

    def _attr(self, token: str) -> int:
        pairs = {"title": 6, "border": 1, "ok": 2, "warn": 3, "err": 4, "cursor": 5, "accent": 7, "head": 1, "key": 1}
        flags = {
            "bold": _curses.A_BOLD,
            "dim": _curses.A_DIM,
            "reverse": _curses.A_REVERSE,
            "underline": _curses.A_UNDERLINE,
        }
        attr = 0
        for part in token.split("+"):
            if part in pairs:
                attr |= _curses.color_pair(pairs[part])
            elif part in flags:
                attr |= flags[part]
        return attr

    @property
    def height(self) -> int:
        return int(self._win.getmaxyx()[0])

    @property
    def width(self) -> int:
        return int(self._win.getmaxyx()[1])

    def clear(self) -> None:
        self._win.erase()

    def put(self, y: int, x: int, text: str, width: int | None = None, attr: str = A_NORMAL) -> None:
        rows, cols = self._win.getmaxyx()
        if y < 0 or y >= rows or x < 0 or x >= cols:
            return
        # Writing the bottom-right cell makes ncurses fail to advance the cursor and raise.
        limit = cols - x - (1 if y == rows - 1 else 0)
        if width is not None:
            limit = min(limit, width)
        clipped = clip_cells(sanitize(text), limit)
        if clipped:
            try:
                self._win.addstr(y, x, clipped, self._attr(attr))
            except _curses.error:
                pass

    def fill(self, y: int, text: str = "", attr: str = A_NORMAL) -> None:
        rows, cols = self._win.getmaxyx()
        if y < 0 or y >= rows:
            return
        limit = cols - (1 if y == rows - 1 else 0)
        clipped = clip_cells(sanitize(text), limit)
        padded = clipped + " " * (limit - text_width(clipped))
        try:
            self._win.addstr(y, 0, padded, self._attr(attr))
        except _curses.error:
            pass

    def box(self, y: int, x: int, h: int, w: int, title: str = "", attr: str = A_BORDER) -> None:
        if h < 3 or w < 4:
            return
        self.put(y, x, "╭" + "─" * (w - 2) + "╮", w, attr)
        for row in range(y + 1, y + h - 1):
            self.put(row, x, "│", 1, attr)
            self.put(row, x + w - 1, "│", 1, attr)
        self.put(y + h - 1, x, "╰" + "─" * (w - 2) + "╯", w, attr)
        if title:
            self.put(y, x + 2, f" {title} ", w - 4, attr + "+bold")

    def refresh(self) -> None:
        try:
            self._win.noutrefresh()
            _curses.doupdate()
        except _curses.error:
            pass

    def set_timeout(self, ms: int) -> None:
        self._win.timeout(ms)

    def _peek(self, wait_ms: int) -> int:
        """Next key without blocking longer than `wait_ms`; -1 when nothing follows an Escape."""
        self._win.nodelay(True)
        try:
            deadline = time.monotonic() + wait_ms / 1000.0
            while True:
                ch = self._win.getch()
                if ch != -1:
                    return int(ch)
                if time.monotonic() >= deadline:
                    return -1
                time.sleep(0.002)
        finally:
            self._win.nodelay(False)

    def _escape(self) -> int:
        """Decode what follows an Escape that curses did not match itself.

        curses only recognises the arrow-key form its terminfo expects (application mode,
        `ESC O B`); a terminal in normal mode sends `ESC [ B`, which comes back as a bare
        Escape plus leftover bytes and would otherwise read as "cancel".
        """
        first = self._peek(40)
        if first == -1:
            return KEY_ESCAPE
        if first in (ord("["), ord("O")):
            second = self._peek(40)
            key = _ESC_FINAL.get(chr(second)) if 0 <= second < 128 else None
            return key if key is not None else KEY_NONE
        return KEY_NONE  # Alt+<key>: the dialogs bind no Alt combinations

    def getch(self) -> int:
        ch = self._win.getch()
        if ch == -1:
            return KEY_NONE
        if ch == _curses.KEY_RESIZE:
            return KEY_RESIZE
        if ch == _curses.KEY_MOUSE:
            return self._mouse_event()
        if ch == KEY_ESCAPE:
            return self._escape()
        return normalize_key(ch)

    def _mouse_event(self) -> int:
        try:
            _id, mx, my, _mz, bstate = _curses.getmouse()
        except _curses.error:
            return KEY_NONE
        if bstate & (_curses.BUTTON4_PRESSED | _curses.BUTTON4_CLICKED):
            return KEY_SCROLL_UP
        if bstate & (_curses.BUTTON5_PRESSED | _curses.BUTTON5_CLICKED):
            return KEY_SCROLL_DOWN
        if bstate & (_curses.BUTTON1_PRESSED | _curses.BUTTON1_CLICKED | _curses.BUTTON1_DOUBLE_CLICKED):
            clicks = 2 if bstate & _curses.BUTTON1_DOUBLE_CLICKED else 1
            self.last_mouse = MouseEvent(int(mx), int(my), clicks)
            return KEY_CLICK
        return KEY_NONE


class NoTuiError(RuntimeError):
    """A curses dialog was requested where no curses backend exists."""


_session_active = False  # True only between `App.run`'s initscr and endwin


class raw_keys:
    """While active, Ctrl-C arrives as a key instead of SIGINT (the live runner's two-press cancel)."""

    def __enter__(self) -> None:
        if _session_active:
            _curses.raw()

    def __exit__(self, *_exc: object) -> None:
        if _session_active:
            _curses.cbreak()


class App:
    """Owns a curses session: `run(dialog)` restores the terminal on every exit path."""

    def __init__(self, *, mouse: bool = True) -> None:
        self.mouse = mouse

    @staticmethod
    def available() -> bool:
        return _curses is not None

    def run(self, dialog: Callable[[Canvas], T]) -> T:
        if _curses is None:
            raise NoTuiError("curses is unavailable on this platform; pass --plain for ANSI prompts")

        def _main(win: Any) -> T:
            global _session_active
            _session_active = True
            cv = CursesCanvas(win, mouse=self.mouse)
            try:
                return dialog(cv)
            finally:
                _session_active = False
                try:
                    _curses.mousemask(0)
                except _curses.error:
                    pass

        return _curses.wrapper(_main)


# ---------- Plain (ANSI) output helpers ----------


def banner(title: str, subtitle: str = "") -> str:
    width = max(78, text_width(title) + 4, text_width(subtitle) + 4)
    lines = [c(CYAN, "╭" + "─" * (width - 2) + "╮")]
    lines.append(c(CYAN, "│ ") + c(BOLD, fit(title, width - 4)) + c(CYAN, " │"))
    lines.append(c(CYAN, "│ ") + c(DIM, fit(subtitle, width - 4)) + c(CYAN, " │"))
    lines.append(c(CYAN, "╰" + "─" * (width - 2) + "╯"))
    return "\n".join(lines)


def print_banner(title: str, subtitle: str = "") -> None:
    print(banner(title, subtitle))


def render_table(
    headers: Sequence[str],
    rows: Sequence[Sequence[str]],
    *,
    aligns: Sequence[str] = "",
    indent: int = 2,
    max_width: int | None = None,
) -> list[str]:
    """Plain-text table: header, rule, rows. Columns separate with ' │ '."""
    count = len(headers)
    if count == 0:
        return []
    align_list = [aligns[i] if i < len(aligns) else "<" for i in range(count)]

    def cells_of(row: Sequence[str]) -> list[str]:
        return [str(row[i]) if i < len(row) else "" for i in range(count)]

    widths = [text_width(str(h)) for h in headers]
    for row in rows:
        for i, cell in enumerate(cells_of(row)):
            widths[i] = max(widths[i], text_width(cell))
    sep = text_width(" │ ") * (count - 1) + indent
    if max_width is not None:
        budget = max_width - sep
        while sum(widths) > budget:
            widest = max(range(count), key=lambda i: widths[i])
            if widths[widest] <= 6:
                break
            widths[widest] -= 1
    out = [" " * indent + " │ ".join(fit(str(h), widths[i], "^") for i, h in enumerate(headers)).rstrip()]
    out.append(" " * indent + "─" * (sum(widths) + text_width(" │ ") * (count - 1)))
    for row in rows:
        cells = cells_of(row)
        line = " │ ".join(fit(cells[i], widths[i], align_list[i]) for i in range(count))
        out.append(" " * indent + line.rstrip())
    return out


def format_bytes(count: int) -> str:
    value = float(count)
    for unit in ("B", "KiB", "MiB", "GiB"):
        if value < 1024.0 or unit == "GiB":
            return f"{int(value)} {unit}" if unit == "B" else f"{value:.1f} {unit}"
        value /= 1024.0
    return f"{count} B"


def format_duration(seconds: float) -> str:
    if seconds < 60.0:
        return f"{seconds:.2f} s"
    minutes, sec = divmod(int(seconds), 60)
    if minutes < 60:
        return f"{minutes}m {sec:02d}s"
    hours, minutes = divmod(minutes, 60)
    return f"{hours}h {minutes:02d}m"


def format_age(timestamp: float, *, now: float | None = None) -> str:
    ref = time.time() if now is None else now
    delta = max(0.0, ref - timestamp)
    if delta < 45.0:
        return "just now"
    if delta < 5400.0:
        return f"{int(delta // 60)} min ago"
    if delta < 129_600.0:
        return f"{delta / 3600.0:.1f} h ago"
    return f"{int(delta // 86400)} d ago"
