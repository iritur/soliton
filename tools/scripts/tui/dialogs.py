# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Dialogs for the Soliton developer TUI: menu, multiselect, form, confirm, table, viewer.

Every dialog takes a `Canvas`, redraws itself from state after each key (so a terminal
resize or a mouse click needs no special handling), and returns a plain value. Nothing
here knows about builds, kernels or benchmarks; the scripts supply the content.
"""

from __future__ import annotations

from collections.abc import Callable, Sequence
from dataclasses import dataclass, field

from .core import (
    A_CURSOR,
    A_DIM,
    A_ERR,
    A_HEAD,
    A_KEY,
    A_NORMAL,
    A_OK,
    A_REVERSE,
    A_TITLE,
    A_WARN,
    KEY_BACKSPACE,
    KEY_BTAB,
    KEY_CLICK,
    KEY_DELETE,
    KEY_DOWN,
    KEY_END,
    KEY_ENTER,
    KEY_ESCAPE,
    KEY_HOME,
    KEY_LEFT,
    KEY_PGDN,
    KEY_PGUP,
    KEY_RESIZE,
    KEY_RIGHT,
    KEY_SCROLL_DOWN,
    KEY_SCROLL_UP,
    KEY_TAB,
    KEY_UP,
    Canvas,
    badge_attr,
    fit,
    is_printable,
    slice_cells,
    text_width,
    wrap_cells,
)

MIN_ROWS = 12
MIN_COLS = 44

FOOT_MENU = "↑/↓ Move · Enter Select · Esc/q Back"
FOOT_MULTI = "↑/↓ Move · Space Toggle · a All · n None · / Filter · Enter OK · Esc Back"
FOOT_FORM = "↑/↓ Move · ←/→ Change · Enter Edit · Space Toggle · Tab Actions · Esc Back"
FOOT_CONFIRM = "←/→ Choose · ↑/↓ Scroll · Enter Confirm · Esc Back"
FOOT_TABLE = "↑/↓ Scroll · ←/→ Pan · Enter Select · Esc/q Close"
FOOT_TABLE_RO = "↑/↓ Scroll · ←/→ Pan · Esc/q Close"
FOOT_VIEWER = "↑/↓ Scroll · PgUp/PgDn · g/G Top/End · Esc/q Close"

DEFAULT_BUTTONS: tuple[tuple[str, str], ...] = (("ok", "Run"), ("back", "Back"), ("quit", "Quit"))

Line = tuple[str, str] | str


# ---------- Content model ----------


@dataclass
class Choice:
    """One row of a menu or multiselect list."""

    key: str
    label: str
    hint: str = ""  # short right-aligned note: "T3", "installed", "12 tests"
    badge: str = ""  # "", "ok", "warn", "err" — colours the hint
    detail: str = ""  # inspector text for menu dialogs
    enabled: bool = True  # a disabled row is visible but cannot be picked or toggled
    reason: str = ""  # why it is disabled


@dataclass
class Header:
    """A non-selectable group title inside a multiselect list."""

    label: str
    hint: str = ""


@dataclass(frozen=True)
class Preset:
    """A digit quick-pick inside a multiselect (e.g. `1` = blast-radius selection)."""

    key: str
    label: str
    apply: Callable[[], set[str]]


@dataclass
class Field:
    """One editable option of a form. `value` is edited in place."""

    key: str
    label: str
    kind: str = "bool"  # "bool" | "choice" | "int" | "text"
    value: bool | int | str = False
    choices: list[tuple[str, str]] = field(default_factory=list)  # (label, value)
    help: str = ""
    minimum: int | None = None
    maximum: int | None = None
    step: int = 1
    placeholder: str = ""
    initial: bool | int | str = False

    def __post_init__(self) -> None:
        self.initial = self.value

    def display(self) -> tuple[str, str]:
        """(text, attr) shown in the option list."""
        if self.kind == "bool":
            return ("[x] on" if self.value else "[ ] off", A_OK if self.value else A_DIM)
        if self.kind == "choice":
            label = next((lab for lab, val in self.choices if val == self.value), str(self.value))
            return (f"‹ {label} ›", A_KEY)
        if self.kind == "int":
            return (str(self.value), A_NORMAL)
        text = str(self.value)
        return (text, A_NORMAL) if text else (self.placeholder or "—", A_DIM)


# ---------- Shared drawing ----------


def _frame(cv: Canvas, title: str, subtitle: str | None, footer: str) -> tuple[int, int]:
    """Title bar, optional subtitle, footer. Returns the first and the exclusive last content row."""
    cv.clear()
    cv.fill(0, " " + title, A_TITLE)
    top = 1
    if subtitle:
        cv.fill(1, " " + subtitle, A_DIM)
        top = 2
    cv.fill(cv.height - 1, " " + footer, A_REVERSE)
    return top, cv.height - 1


def _too_small(cv: Canvas) -> bool:
    return cv.height < MIN_ROWS or cv.width < MIN_COLS


def _draw_too_small(cv: Canvas, title: str) -> None:
    _frame(cv, title, None, "Resize the terminal · Esc to leave")
    cv.put(
        2,
        2,
        f"Terminal too small: need at least {MIN_COLS} cols × {MIN_ROWS} rows, have {cv.width}×{cv.height}",
        cv.width - 4,
        A_WARN,
    )


def _leave_key(ch: int) -> bool:
    return ch in (KEY_ESCAPE, ord("q"))


def _visible(scroll: int, idx: int, capacity: int) -> int:
    """Scroll offset that keeps `idx` inside a window of `capacity` rows."""
    capacity = max(1, capacity)
    if idx < scroll:
        return idx
    if idx >= scroll + capacity:
        return idx - capacity + 1
    return scroll


def _list_row(
    cv: Canvas,
    y: int,
    x: int,
    width: int,
    label: str,
    hint: str = "",
    hint_attr: str = A_DIM,
    *,
    selected: bool = False,
    enabled: bool = True,
) -> None:
    bar = A_CURSOR if selected else A_NORMAL
    cv.put(y, x, " " * width, width, bar)
    hint_w = min(text_width(hint) + 1, width // 2) if hint else 0
    if selected:
        label_attr: str = A_CURSOR + "+bold"
    elif not enabled:
        label_attr = A_DIM
    else:
        label_attr = bar
    cv.put(y, x, label, width - hint_w, label_attr)
    if hint:
        cv.put(y, x + width - hint_w, fit(hint, hint_w - 1, ">"), hint_w - 1, bar if selected else hint_attr)


def _draw_paragraphs(cv: Canvas, y: int, x: int, width: int, y_max: int, text: str, attr: str = A_NORMAL) -> int:
    for para in text.split("\n"):
        if not para.strip():
            y += 1
            if y >= y_max:
                break
            continue
        for line in wrap_cells(para, width):
            if y >= y_max:
                return y
            cv.put(y, x, line, width, attr)
            y += 1
    return y


def _expand_lines(lines: Sequence[Line], width: int) -> list[tuple[str, str]]:
    out: list[tuple[str, str]] = []
    for entry in lines:
        text, attr = (entry, A_NORMAL) if isinstance(entry, str) else entry
        out.extend((seg, attr) for seg in (wrap_cells(text, width) or [""]))
    return out


# ---------- menu ----------


def menu(
    cv: Canvas,
    title: str,
    choices: Sequence[Choice],
    *,
    subtitle: str | None = None,
    footer: str | None = None,
    start: str | int | None = None,
    quick_picks: bool = True,
    inspector: bool = True,
) -> str | None:
    """Single-choice list with an inspector pane. Returns the chosen key, or None when cancelled."""
    items = [ch for ch in choices if ch.enabled]
    if not items:
        return None
    idx = 0
    if isinstance(start, str):
        idx = next((i for i, ch in enumerate(items) if ch.key == start), 0)
    elif isinstance(start, int):
        idx = max(0, min(start, len(items) - 1))
    scroll = 0
    n = len(items)
    while True:
        if _too_small(cv):
            _draw_too_small(cv, title)
            cv.refresh()
            if _leave_key(cv.getch()):
                return None
            continue
        top, bottom = _frame(cv, title, subtitle, footer or FOOT_MENU)
        rows = bottom - top
        has_detail = inspector and any(ch.detail for ch in items)
        left_w = cv.width - 2 if not has_detail else max(30, (cv.width - 4) * 5 // 9)
        cv.box(top, 1, rows, left_w)
        capacity = rows - 2
        scroll = _visible(scroll, idx, capacity)
        for row_i, gi in enumerate(range(scroll, min(scroll + capacity, n))):
            item = items[gi]
            sel = gi == idx
            num = f"{gi + 1} " if quick_picks and gi < 9 else ""
            _list_row(
                cv,
                top + 1 + row_i,
                3,
                left_w - 5,
                ("▸ " if sel else "  ") + num + item.label,
                item.hint,
                badge_attr(item.badge),
                selected=sel,
            )
        if has_detail:
            right_x = left_w + 2
            right_w = cv.width - right_x - 1
            cv.box(top, right_x, rows, right_w)
            _draw_paragraphs(cv, top + 1, right_x + 2, right_w - 4, bottom - 1, items[idx].detail)
        cv.refresh()
        ch = cv.getch()
        if ch in (KEY_UP, ord("k")):
            idx = (idx - 1) % n
        elif ch in (KEY_DOWN, ord("j")):
            idx = (idx + 1) % n
        elif ch == KEY_PGUP:
            idx = (idx - capacity) % n
        elif ch == KEY_PGDN:
            idx = (idx + capacity) % n
        elif ch == KEY_HOME:
            idx = 0
        elif ch == KEY_END:
            idx = n - 1
        elif ch == KEY_SCROLL_UP:
            idx = (idx - 3) % n
        elif ch == KEY_SCROLL_DOWN:
            idx = (idx + 3) % n
        elif ch == KEY_ENTER:
            return items[idx].key
        elif ch == KEY_CLICK:
            m = cv.last_mouse
            if m is not None and top + 1 <= m.y < top + 1 + capacity:
                gi = scroll + (m.y - top - 1)
                if gi < n:
                    idx = gi
                    if m.clicks >= 2:
                        return items[gi].key
        elif _leave_key(ch):
            return None
        elif quick_picks and ord("1") <= ch <= ord("9") and (ch - ord("1")) < n:
            return items[ch - ord("1")].key


# ---------- multiselect ----------


def multiselect(
    cv: Canvas,
    title: str,
    rows: Sequence[Choice | Header],
    checked: set[str],
    *,
    subtitle: str | None = None,
    footer: str | None = None,
    presets: Sequence[Preset] = (),
    inspector: bool = True,
) -> tuple[str, set[str]]:
    """Checkbox list with group headers, a `/` filter and digit presets.

    Returns ("ok" | "back" | "quit", checked). `checked` is edited in place.
    """
    total = len(rows)
    pos = 0
    scroll = 0
    query = ""
    filtering = False
    visible: list[int] = list(range(total))
    base_foot = footer or FOOT_MULTI
    if presets and footer is None:
        base_foot += " · " + " ".join(f"{i}:{p.label}" for i, p in enumerate(presets, 1))
    while True:
        foot = f"filter: {query}▏  (Enter keep · Esc clear)" if filtering else base_foot
        if _too_small(cv):
            _draw_too_small(cv, title)
            cv.refresh()
            if _leave_key(cv.getch()):
                return "back", checked
            continue
        top, bottom = _frame(cv, title, subtitle, foot)
        q = query.lower()
        visible = [
            i
            for i, row in enumerate(rows)
            if (isinstance(row, Header) and not q)
            or (isinstance(row, Choice) and (not q or q in row.label.lower() or q in row.key.lower()))
        ]
        if not visible:
            pos = 0
        else:
            pos = min(pos, len(visible) - 1)
            # Headers are never the cursor: step forward to the next Choice.
            for _ in range(total + 1):
                if isinstance(rows[visible[pos]], Choice):
                    break
                pos = (pos + 1) % len(visible)
        rows_h = bottom - top
        has_detail = inspector and any(isinstance(r, Choice) and r.detail for r in rows)
        left_w = cv.width - 2 if not has_detail else max(30, (cv.width - 4) * 5 // 9)
        cv.box(top, 1, rows_h, left_w)
        capacity = rows_h - 2
        if visible:
            scroll = _visible(scroll, pos, capacity)
        for row_i, vi in enumerate(range(scroll, min(scroll + capacity, len(visible)))):
            row = rows[visible[vi]]
            y = top + 1 + row_i
            if isinstance(row, Header):
                cv.put(y, 2, f"── {row.label} ", left_w - 4, A_HEAD)
                if row.hint:
                    cv.put(y, left_w - 2 - text_width(row.hint), row.hint, left_w - 4, A_DIM)
                continue
            sel = vi == pos
            indent = "" if q else "   "
            mark = "x" if row.key in checked else " "
            _list_row(
                cv,
                y,
                3,
                left_w - 5,
                f"{indent}[{mark}] {row.label}",
                row.hint,
                badge_attr(row.badge),
                selected=sel,
                enabled=row.enabled,
            )
        if has_detail:
            right_x = left_w + 2
            right_w = cv.width - right_x - 1
            cv.box(top, right_x, rows_h, right_w)
            cur = rows[visible[pos]] if visible and pos < len(visible) else None
            if isinstance(cur, Choice):
                _draw_paragraphs(cv, top + 1, right_x + 2, right_w - 4, bottom - 1, cur.detail)
        cv.refresh()
        ch = cv.getch()
        if filtering:
            if ch == KEY_ENTER:
                filtering = False
            elif ch == KEY_ESCAPE:
                query = ""
                filtering = False
            elif ch == KEY_BACKSPACE:
                query = query[:-1]
            elif is_printable(ch) and ch != ord("/"):
                query += chr(ch)
            continue
        count = len(visible)
        cur_idx = visible[pos] if count else None
        cur = rows[cur_idx] if cur_idx is not None else None

        def toggle(target: Choice | Header | None) -> None:
            if isinstance(target, Choice) and target.enabled:
                if target.key in checked:
                    checked.discard(target.key)
                else:
                    checked.add(target.key)

        if count and ch in (KEY_UP, ord("k")):
            pos = (pos - 1) % count
        elif count and ch in (KEY_DOWN, ord("j")):
            pos = (pos + 1) % count
        elif count and ch == KEY_PGUP:
            pos = (pos - capacity) % count
        elif count and ch == KEY_PGDN:
            pos = (pos + capacity) % count
        elif count and ch == KEY_HOME:
            pos = 0
        elif count and ch == KEY_END:
            pos = count - 1
        elif ch == KEY_SCROLL_UP and count:
            pos = (pos - 3) % count
        elif ch == KEY_SCROLL_DOWN and count:
            pos = (pos + 3) % count
        elif ch == KEY_ENTER:
            return "ok", checked
        elif ch == ord(" "):
            toggle(cur)
        elif ch == ord("a"):
            for i in visible:
                row = rows[i]
                if isinstance(row, Choice) and row.enabled:
                    checked.add(row.key)
        elif ch == ord("n"):
            for i in visible:
                row = rows[i]
                if isinstance(row, Choice):
                    checked.discard(row.key)
        elif ch == ord("/"):
            filtering = True
        elif ch == KEY_ESCAPE:
            return "back", checked
        elif ch == KEY_CLICK:
            m = cv.last_mouse
            if m is not None and top + 1 <= m.y < top + 1 + capacity:
                vi = scroll + (m.y - top - 1)
                if vi < count and isinstance(rows[visible[vi]], Choice):
                    pos = vi
                    if m.clicks >= 2:
                        toggle(rows[visible[vi]])
        elif _leave_key(ch):
            return "quit", checked
        elif any(ch == ord("1") + i for i in range(min(len(presets), 9))):
            i = ch - ord("1")
            checked.clear()
            checked.update(presets[i].apply())


# ---------- input box / popup list ----------


def input_line(cv: Canvas, prompt: str, initial: str = "") -> str | None:
    """Modal single-line editor drawn over the current frame. None when cancelled."""
    text = initial
    pos = len(text)
    while True:
        w = min(max(44, text_width(prompt) + 4, 64), cv.width - 4)
        h = 6 if cv.height >= 10 else 4
        y0 = max(1, (cv.height - h) // 2)
        x0 = max(1, (cv.width - w) // 2)
        cv.box(y0, x0, h, w, prompt)
        inner = w - 4
        start = pos
        while start > 0 and text_width(text[start - 1 : pos]) < inner - 1:
            start -= 1
        cv.put(y0 + 2, x0 + 2, " " * inner, inner, A_NORMAL)
        cv.put(y0 + 2, x0 + 2, text[start:pos] + "▏" + text[pos:], inner, A_NORMAL)
        if h >= 6:
            cv.put(y0 + h - 2, x0 + 2, "Enter accept · Esc cancel · Ctrl-U clear", inner, A_DIM)
        cv.refresh()
        ch = cv.getch()
        if ch == KEY_ENTER:
            return text
        if ch == KEY_ESCAPE:
            return None
        if ch == KEY_BACKSPACE and pos > 0:
            text = text[: pos - 1] + text[pos:]
            pos -= 1
        elif ch == KEY_DELETE and pos < len(text):
            text = text[:pos] + text[pos + 1 :]
        elif ch == KEY_LEFT and pos > 0:
            pos -= 1
        elif ch == KEY_RIGHT and pos < len(text):
            pos += 1
        elif ch == KEY_HOME:
            pos = 0
        elif ch == KEY_END:
            pos = len(text)
        elif ch == 21:  # Ctrl-U
            text = ""
            pos = 0
        elif is_printable(ch):
            text = text[:pos] + chr(ch) + text[pos:]
            pos += 1


def _popup_list(cv: Canvas, title: str, options: Sequence[str], current: int = 0) -> int | None:
    """Modal list drawn over the current frame. Returns an index, or None when cancelled."""
    if not options:
        return None
    idx = max(0, min(current, len(options) - 1))
    scroll = 0
    while True:
        w = min(max([text_width(o) for o in options] + [text_width(title) + 2]) + 6, cv.width - 4)
        h = min(len(options) + 2, cv.height - 4)
        y0 = max(1, (cv.height - h) // 2)
        x0 = max(1, (cv.width - w) // 2)
        capacity = h - 2
        scroll = _visible(scroll, idx, capacity)
        cv.box(y0, x0, h, w, title)
        for row_i, gi in enumerate(range(scroll, min(scroll + capacity, len(options)))):
            sel = gi == idx
            y = y0 + 1 + row_i
            cv.put(y, x0 + 1, " " * (w - 2), w - 2, A_CURSOR if sel else A_NORMAL)
            cv.put(y, x0 + 2, ("▸ " if sel else "  ") + options[gi], w - 4, (A_CURSOR + "+bold") if sel else A_NORMAL)
        cv.refresh()
        ch = cv.getch()
        if ch == KEY_UP:
            idx = (idx - 1) % len(options)
        elif ch == KEY_DOWN:
            idx = (idx + 1) % len(options)
        elif ch == KEY_ENTER:
            return idx
        elif ch == KEY_CLICK:
            m = cv.last_mouse
            if m is not None and y0 + 1 <= m.y < y0 + 1 + capacity:
                gi = scroll + (m.y - y0 - 1)
                if gi < len(options):
                    idx = gi
                    if m.clicks >= 2:
                        return gi
        elif ch == KEY_ESCAPE:
            return None


# ---------- form ----------


def form(
    cv: Canvas,
    title: str,
    fields: Sequence[Field],
    *,
    subtitle: str | None = None,
    footer: str | None = None,
    primary: str = "Run",
    preview: Callable[[Sequence[Field]], str] | None = None,
    actions: Sequence[tuple[str, str]] = (),
) -> str:
    """Editable option list: bool, choice, int and text fields, a help pane and a live preview.

    Returns "ok" (the primary button), "back", "quit", or the key of an extra `actions` entry.
    """
    buttons: list[tuple[str, str]] = [("ok", primary), ("back", "Back"), ("quit", "Quit"), *actions]
    n = len(fields)
    if n == 0:
        return buttons[0][0]
    idx = 0
    scroll = 0
    on_actions = False
    b_idx = 0
    edit: str | None = None  # digits typed into the int field being edited

    def commit_edit() -> None:
        nonlocal edit
        if edit:
            f = fields[idx]
            value = int(edit)
            if f.minimum is not None:
                value = max(f.minimum, value)
            if f.maximum is not None:
                value = min(f.maximum, value)
            f.value = value
        edit = None

    def clamp(value: int, f: Field) -> int:
        if f.minimum is not None:
            value = max(f.minimum, value)
        if f.maximum is not None:
            value = min(f.maximum, value)
        return value

    def adjust(delta: int) -> None:
        commit_edit()
        f = fields[idx]
        f.value = clamp(int(f.value) + delta * f.step, f)

    def cycle(delta: int) -> None:
        f = fields[idx]
        if not f.choices:
            return
        values = [val for _lab, val in f.choices]
        cur = values.index(f.value) if f.value in values else 0
        f.value = values[(cur + delta) % len(values)]

    def activate() -> None:
        f = fields[idx]
        if f.kind == "bool":
            f.value = not f.value
        elif f.kind == "choice":
            labels = [lab for lab, _val in f.choices]
            current = next((i for i, (_lab, val) in enumerate(f.choices) if val == f.value), 0)
            pick = _popup_list(cv, f.label, labels, current)
            if pick is not None:
                f.value = f.choices[pick][1]
        else:
            result = input_line(cv, f"{f.label}:", str(f.value))
            if result is None:
                return
            if f.kind == "int":
                if result.strip().lstrip("-").isdigit():
                    f.value = clamp(int(result.strip()), f)
            else:
                f.value = result

    while True:
        if _too_small(cv):
            _draw_too_small(cv, title)
            cv.refresh()
            if _leave_key(cv.getch()):
                return "back"
            continue
        top, bottom = _frame(cv, title, subtitle, footer or FOOT_FORM)
        rows = bottom - top
        has_right = cv.width >= 96 and (any(f.help for f in fields) or preview is not None)
        left_w = cv.width - 2 if not has_right else max(46, (cv.width - 4) * 11 // 20)
        cv.box(top, 1, rows, left_w)
        label_w = min(max(text_width(f.label) for f in fields) + 2, 26)
        capacity = max(1, rows - 5)
        scroll = _visible(scroll, idx, capacity)
        inner_x, inner_w = 3, left_w - 5
        for row_i, gi in enumerate(range(scroll, min(scroll + capacity, n))):
            f = fields[gi]
            focused = gi == idx and not on_actions
            bar: str = A_CURSOR if focused else A_NORMAL
            y = top + 1 + row_i
            cv.put(y, inner_x, " " * inner_w, inner_w, bar)
            cv.put(y, inner_x, f.label, label_w, (A_CURSOR + "+bold") if focused else A_NORMAL)
            text, vattr = f.display()
            if focused and edit is not None:
                text = edit + "▏"
            if focused:
                vattr = A_CURSOR + "+bold"
            cv.put(y, inner_x + label_w + 1, text, inner_w - label_w - 1, vattr)
        ay = top + rows - 2
        cv.put(ay - 1, 2, "─" * (left_w - 3), left_w - 3, A_DIM)
        ax = inner_x
        button_spans: list[tuple[int, int, str]] = []
        for i, (_key, label) in enumerate(buttons):
            focused_b = on_actions and i == b_idx
            shown = f"▶ {label} " if focused_b else f"  {label} "
            cv.put(ay, ax, shown, len(shown) + 1, (A_CURSOR + "+bold") if focused_b else A_DIM)
            button_spans.append((ax, ax + len(shown), _key))
            ax += len(shown) + 2
        if has_right:
            right_x = left_w + 2
            right_w = cv.width - right_x - 1
            cv.box(top, right_x, rows, right_w)
            x, w = right_x + 2, right_w - 4
            cur = fields[idx]
            limit = bottom - 1
            plines: list[str] = []
            if preview is not None:
                plines = [seg for raw in preview(fields).split("\n") for seg in (wrap_cells(raw, w - 2) or [""])]
            pcount = min(len(plines), max(3, rows // 2 - 2)) if plines else 0
            if pcount:
                py0 = top + rows - pcount - 3  # ends one row above the pane's bottom border
                limit = py0 - 1
            y = top + 1
            cv.put(y, x, cur.label, w, A_HEAD)
            y += 2
            y = _draw_paragraphs(cv, y, x, w, limit, cur.help, A_DIM)
            if cur.kind == "choice" and cur.choices and y < limit - 1:
                y += 1
                cv.put(y, x, "Choices:", w, A_DIM)
                y += 1
                for lab, val in cur.choices:
                    if y >= limit:
                        break
                    current = val == cur.value
                    cv.put(y, x, ("▸ " if current else "  ") + lab, w, (A_KEY + "+bold") if current else A_NORMAL)
                    y += 1
            if cur.kind == "int" and (cur.minimum is not None or cur.maximum is not None) and y < limit:
                lo = "-∞" if cur.minimum is None else str(cur.minimum)
                hi = "+∞" if cur.maximum is None else str(cur.maximum)
                cv.put(y, x, f"Range {lo} … {hi} · step {cur.step}", w, A_DIM)
            if pcount:
                cv.box(py0, right_x + 1, pcount + 2, right_w - 2, "Preview")
                for i, line in enumerate(plines[:pcount]):
                    cv.put(py0 + 1 + i, right_x + 3, line, right_w - 6, A_NORMAL)
        cv.refresh()
        ch = cv.getch()
        f = fields[idx]
        if ch == KEY_RESIZE:
            continue
        if ch == KEY_CLICK:
            m = cv.last_mouse
            if m is not None:
                if m.y == ay:  # a button works wherever the keyboard focus is
                    for x0, x1, key in button_spans:
                        if x0 <= m.x < x1:
                            return key
                elif top + 1 <= m.y < top + 1 + capacity:
                    gi = scroll + (m.y - top - 1)
                    if gi < n:
                        idx = gi
                        on_actions = False
                        if m.clicks >= 2:
                            commit_edit()
                            activate()
            continue
        if ch in (KEY_TAB, KEY_BTAB):
            commit_edit()
            on_actions = not on_actions
        elif ch == KEY_UP:
            if on_actions:
                on_actions = False
                idx = n - 1
            else:
                commit_edit()
                if idx > 0:
                    idx -= 1
        elif ch == KEY_DOWN:
            if on_actions:
                on_actions = False
                idx = 0
            else:
                commit_edit()
                if idx < n - 1:
                    idx += 1
                else:
                    on_actions = True
                    b_idx = 0
        elif on_actions:
            if ch == KEY_LEFT:
                b_idx = (b_idx - 1) % len(buttons)
            elif ch == KEY_RIGHT:
                b_idx = (b_idx + 1) % len(buttons)
            elif ch == KEY_ENTER:
                return buttons[b_idx][0]
            elif ch == KEY_ESCAPE:
                return "back"
            elif _leave_key(ch):
                return "quit"
        elif ch == KEY_ENTER:
            commit_edit()
            activate()
        elif ch == KEY_ESCAPE:
            edit = None
            return "back"
        elif _leave_key(ch) and f.kind in ("bool", "choice"):
            return "quit"
        elif ch == ord(" "):
            commit_edit()
            if f.kind == "bool":
                f.value = not f.value
            elif f.kind == "choice":
                cycle(1)
        elif ch in (KEY_LEFT, KEY_RIGHT):
            direction = 1 if ch == KEY_RIGHT else -1
            if f.kind == "bool":
                f.value = not f.value
            elif f.kind == "choice":
                cycle(direction)
            elif f.kind == "int":
                adjust(direction)
        elif ch in (KEY_PGUP, KEY_PGDN) and f.kind == "int":
            adjust(10 if ch == KEY_PGDN else -10)
        elif ch == KEY_HOME and f.kind == "int" and f.minimum is not None:
            f.value = f.minimum
        elif ch == KEY_END and f.kind == "int" and f.maximum is not None:
            f.value = f.maximum
        elif ch == KEY_BACKSPACE and f.kind == "int":
            edit = (edit or "")[:-1]
        elif ch == 21:  # Ctrl-U restores the value the form started with
            f.value = f.initial
            edit = None
        elif is_printable(ch):
            c = chr(ch)
            if f.kind == "int" and c.isdigit():
                edit = (edit or "") + c
            elif f.kind == "text":
                result = input_line(cv, f"{f.label}:", c)
                if result is not None:
                    f.value = result
            elif f.kind == "bool":
                if c in "yt":
                    f.value = True
                elif c in "nf":
                    f.value = False


# ---------- confirm ----------


def confirm(
    cv: Canvas,
    title: str,
    lines: Sequence[Line] = (),
    buttons: Sequence[tuple[str, str]] = DEFAULT_BUTTONS,
    *,
    subtitle: str | None = None,
    danger: bool = False,
    footer: str | None = None,
) -> str:
    """Scrollable text (a plan, a summary) plus a button row. Returns the button key."""
    btns = list(buttons) or list(DEFAULT_BUTTONS)
    b_idx = 0
    scroll = 0
    while True:
        if _too_small(cv):
            _draw_too_small(cv, title)
            cv.refresh()
            if _leave_key(cv.getch()):
                return "back" if any(k == "back" for k, _ in btns) else btns[-1][0]
            continue
        top, bottom = _frame(cv, title, subtitle, footer or FOOT_CONFIRM)
        rows = bottom - top
        w = min(cv.width - 2, 104)
        x0 = 1 if w >= cv.width - 2 else (cv.width - w) // 2
        inner = w - 4
        expanded = _expand_lines(lines, inner)
        h = min(len(expanded) + 5, rows)
        view = max(1, h - 3)
        y0 = top + max(0, (rows - h) // 2)
        scroll = max(0, min(scroll, len(expanded) - view))
        cv.box(y0, x0, h, w)
        for row_i, (text, attr) in enumerate(expanded[scroll : scroll + view]):
            y = y0 + 1 + row_i
            cv.put(y, x0 + 2, " " * inner, inner, A_NORMAL)
            cv.put(y, x0 + 2, text, inner, attr)
        if len(expanded) > view and scroll + view < len(expanded):
            cv.put(y0 + view, x0 + w - 6, " ↓ ", 3, A_WARN)
        by = y0 + h - 2
        bx = x0 + 2
        spans: list[tuple[int, int, str]] = []
        for i, (key, label) in enumerate(btns):
            sel = i == b_idx
            shown = f"▶ {label} " if sel else f"  {label} "
            if sel and danger:
                attr = A_ERR + "+reverse+bold"
            elif sel:
                attr = A_CURSOR + "+bold"
            else:
                attr = A_DIM
            cv.put(by, bx, shown, len(shown) + 1, attr)
            spans.append((bx, bx + len(shown), key))
            bx += len(shown) + 2
        cv.refresh()
        ch = cv.getch()
        if ch in (KEY_LEFT, KEY_BTAB):
            b_idx = (b_idx - 1) % len(btns)
        elif ch in (KEY_RIGHT, KEY_TAB):
            b_idx = (b_idx + 1) % len(btns)
        elif ch == KEY_UP:
            scroll = max(0, scroll - 1)
        elif ch == KEY_DOWN:
            scroll = min(max(0, len(expanded) - view), scroll + 1)
        elif ch == KEY_PGUP:
            scroll = max(0, scroll - view)
        elif ch == KEY_PGDN:
            scroll = min(max(0, len(expanded) - view), scroll + view)
        elif ch == KEY_SCROLL_UP:
            scroll = max(0, scroll - 3)
        elif ch == KEY_SCROLL_DOWN:
            scroll = min(max(0, len(expanded) - view), scroll + 3)
        elif ch == KEY_ENTER:
            return btns[b_idx][0]
        elif ch == KEY_CLICK:
            m = cv.last_mouse
            if m is not None and m.y == by:
                for x0b, x1b, key in spans:
                    if x0b <= m.x < x1b:
                        return key
        elif ch == KEY_ESCAPE:
            return "back" if any(k == "back" for k, _ in btns) else btns[-1][0]
        elif ch == ord("q") and any(k == "quit" for k, _ in btns):
            return "quit"


# ---------- table ----------


def _col_widths(headers: Sequence[str], rows: Sequence[Sequence[str]], avail: int, max_col: int) -> list[int]:
    n = len(headers)
    widths: list[int] = []
    for i in range(n):
        w = text_width(str(headers[i]))
        for r in rows:
            if i < len(r):
                w = max(w, text_width(str(r[i])))
        widths.append(min(w, max_col))
    budget = avail - 3 * (n - 1)
    while sum(widths) > budget:
        widest = max(range(n), key=lambda i: widths[i])
        if widths[widest] <= 8:
            break
        widths[widest] -= 1
    return widths


def table(
    cv: Canvas,
    title: str,
    headers: Sequence[str],
    rows: Sequence[Sequence[str]],
    *,
    aligns: Sequence[str] = "",
    row_attrs: Sequence[str] = (),
    cell_attrs: Sequence[Sequence[str]] = (),
    subtitle: str | None = None,
    footer: str | None = None,
    selectable: bool = True,
    start: int = 0,
    max_col: int = 30,
) -> int | None:
    """Scrollable table (vertical and horizontal). Returns the selected row index, or None."""
    n = len(rows)
    idx = max(0, min(start, n - 1)) if n else -1
    scroll = 0
    xoff = 0
    widths: list[int] | None = None
    while True:
        if _too_small(cv):
            _draw_too_small(cv, title)
            cv.refresh()
            if _leave_key(cv.getch()):
                return None
            continue
        avail = cv.width - 4
        if widths is None:
            widths = _col_widths(headers, rows, avail, max_col)
        total = sum(widths) + 3 * (len(widths) - 1)
        xoff = max(0, min(xoff, total - avail))
        foot = footer or (FOOT_TABLE if selectable else FOOT_TABLE_RO)
        lead = f"{idx + 1}/{n}" if n else ""
        if xoff > 0 or total > avail:  # pan markers lead the footer: a clipped tail would hide them
            lead += ("  ‹" if xoff > 0 else "") + ("  ›" if xoff + avail < total else "")
        if lead:
            foot = f"{lead} · {foot}"
        top, bottom = _frame(cv, title, subtitle, foot)
        hy = top
        cv.fill(hy, "", A_HEAD)
        x = 2 - xoff
        for i, header in enumerate(headers):
            if x + widths[i] > 0 and x < cv.width:
                cv.put(hy, max(0, x), fit(str(header), widths[i], "^"), widths[i] - max(0, -x), A_HEAD + "+bold")
            x += widths[i] + 3
        cv.put(top + 1, 1, "─" * (cv.width - 2), cv.width - 2, A_DIM)
        capacity = bottom - (top + 2)
        if n:
            scroll = _visible(scroll, idx, capacity)
        for row_i, gi in enumerate(range(scroll, min(scroll + capacity, n))):
            y = top + 2 + row_i
            sel = gi == idx and selectable
            cv.put(y, 0, " " * cv.width, cv.width, A_CURSOR if sel else A_NORMAL)
            x = 2 - xoff
            rattr = row_attrs[gi] if gi < len(row_attrs) else A_NORMAL
            for i in range(len(headers)):
                if x + widths[i] > 0 and x < cv.width:
                    cell = str(rows[gi][i]) if i < len(rows[gi]) else ""
                    al = aligns[i] if i < len(aligns) else "<"
                    if sel:
                        cattr = A_CURSOR + "+bold"
                    elif gi < len(cell_attrs) and i < len(cell_attrs[gi]):
                        cattr = cell_attrs[gi][i]
                    else:
                        cattr = rattr
                    cv.put(y, max(0, x), fit(cell, widths[i], al), widths[i] - max(0, -x), cattr)
                x += widths[i] + 3
        cv.refresh()
        ch = cv.getch()
        if not n:
            if _leave_key(ch) or ch == KEY_ENTER:
                return None
            continue
        if ch == KEY_UP:
            idx = (idx - 1) % n
        elif ch == KEY_DOWN:
            idx = (idx + 1) % n
        elif ch == KEY_PGUP:
            idx = (idx - capacity) % n
        elif ch == KEY_PGDN:
            idx = (idx + capacity) % n
        elif ch == KEY_HOME:
            idx = 0
        elif ch == KEY_END:
            idx = n - 1
        elif ch == KEY_SCROLL_UP:
            idx = (idx - 3) % n
        elif ch == KEY_SCROLL_DOWN:
            idx = (idx + 3) % n
        elif ch == KEY_LEFT:
            xoff = max(0, xoff - 10)
        elif ch == KEY_RIGHT:
            xoff += 10
        elif ch == KEY_RESIZE:
            widths = None
        elif ch == KEY_ENTER:
            return idx if selectable else None
        elif ch == KEY_CLICK:
            m = cv.last_mouse
            if m is not None and top + 2 <= m.y < top + 2 + capacity:
                gi = scroll + (m.y - top - 2)
                if gi < n:
                    idx = gi
                    if m.clicks >= 2:
                        return idx if selectable else None
        elif _leave_key(ch):
            return None


# ---------- viewer ----------


def _log_attr(line: str) -> str:
    stripped = line.lstrip()
    if stripped.startswith(("error", "ERROR", "error[", "FAIL", "panicked")):
        return A_ERR
    if stripped.startswith(("warning", "WARN")):
        return A_WARN
    return A_NORMAL


def viewer(
    cv: Canvas,
    title: str,
    lines: Sequence[str],
    *,
    subtitle: str | None = None,
    footer: str | None = None,
    wrap: bool = False,
    colored: bool = False,
) -> None:
    """Scrollable read-only text. Closes on Esc, q or Enter."""
    pos = 0
    xoff = 0
    cache: tuple[int, int, list[str]] | None = None
    while True:
        if _too_small(cv):
            _draw_too_small(cv, title)
            cv.refresh()
            if _leave_key(cv.getch()):
                return
            continue
        top, bottom = _frame(cv, title, None, "")
        capacity = max(1, bottom - top)
        if wrap:
            width = cv.width - 2
            if cache is None or cache[0] != width or cache[1] != len(lines):
                expanded = [seg for line in lines for seg in (wrap_cells(line, width) or [""])]
                cache = (width, len(lines), expanded)
            shown = cache[2]
            xoff = 0
        else:
            shown = list(lines)
            xoff = max(0, xoff)
        pos = min(pos, max(0, len(shown) - capacity))
        for row_i, line in enumerate(shown[pos : pos + capacity]):
            y = top + row_i
            text = line if wrap else slice_cells(line, xoff, cv.width - 2)
            cv.fill(y, "", A_NORMAL)
            cv.put(y, 1, text, cv.width - 2, _log_attr(line) if colored else A_NORMAL)
        last = min(len(shown), pos + capacity)
        foot = footer or FOOT_VIEWER
        if shown:  # the position leads: a clipped tail would hide it
            foot = f"{pos + 1}-{last} of {len(shown)} · {foot}"
        cv.fill(cv.height - 1, " " + foot, A_REVERSE)
        cv.refresh()
        ch = cv.getch()
        if ch in (KEY_UP, ord("k")):
            pos = max(0, pos - 1)
        elif ch in (KEY_DOWN, ord("j")):
            pos = min(max(0, len(shown) - capacity), pos + 1)
        elif ch == KEY_PGUP:
            pos = max(0, pos - capacity)
        elif ch == KEY_PGDN:
            pos = min(max(0, len(shown) - capacity), pos + capacity)
        elif ch == KEY_SCROLL_UP:
            pos = max(0, pos - 3)
        elif ch == KEY_SCROLL_DOWN:
            pos = min(max(0, len(shown) - capacity), pos + 3)
        elif ch == KEY_HOME or ch == ord("g"):
            pos = 0
        elif ch == KEY_END or ch == ord("G"):
            pos = max(0, len(shown) - capacity)
        elif ch == KEY_LEFT:
            xoff = max(0, xoff - 10)
        elif ch == KEY_RIGHT:
            xoff += 10
        elif _leave_key(ch) or ch == KEY_ENTER:
            return
