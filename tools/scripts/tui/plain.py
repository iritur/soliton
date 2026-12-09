# SPDX-License-Identifier: Apache-2.0 OR MIT
"""ANSI prompt fallback for terminals without curses and for `--plain`.

Numbered menus and `[default]` prompts, mirroring the curses dialogs one for one. The
`reader` is injectable, so the selftest scripts a whole session without a terminal.
"""

from __future__ import annotations

from collections.abc import Callable, Sequence

from .core import BOLD, CYAN, DIM, RED, c
from .dialogs import DEFAULT_BUTTONS, Choice, Field, Header, Line, Preset


class PlainCancelled(Exception):
    """The reader hit end-of-file: there is nobody left to ask."""


class PlainUI:
    def __init__(self, reader: Callable[[str], str] | None = None) -> None:
        self._reader: Callable[[str], str] = reader if reader is not None else input

    def ask(self, prompt: str) -> str:
        try:
            return self._reader(prompt).strip()
        except EOFError as exc:
            raise PlainCancelled from exc

    def heading(self, title: str, subtitle: str | None = None) -> None:
        print()
        print(c(BOLD, title))
        if subtitle:
            print(c(DIM, subtitle))

    def show(self, title: str, lines: Sequence[str] = ()) -> None:
        self.heading(title)
        for line in lines:
            print(f"  {line}")

    # ---------- menu ----------

    def menu(
        self,
        title: str,
        choices: Sequence[Choice],
        *,
        subtitle: str | None = None,
        default: str | None = None,
    ) -> str | None:
        items = [ch for ch in choices if ch.enabled]
        if not items:
            return None
        self.heading(title, subtitle)
        for i, item in enumerate(items, 1):
            hint = f"  ({item.hint})" if item.hint else ""
            print(f"  {c(CYAN, f'{i}.')} {item.label}{c(DIM, hint)}")
            first = item.detail.split("\n", 1)[0].strip()
            if first:
                print(c(DIM, f"       {first}"))
        fallback = 1
        if default is not None:
            fallback = next((i for i, item in enumerate(items, 1) if item.key == default), 1)
        while True:
            ans = self.ask(f"Select [1-{len(items)}, Enter={fallback}, q=cancel]: ")
            if not ans:
                return items[fallback - 1].key
            if ans.lower() == "q":
                return None
            if ans.isdigit() and 1 <= int(ans) <= len(items):
                return items[int(ans) - 1].key
            print(c(RED, "Invalid selection."))

    # ---------- multiselect ----------

    def _list_rows(self, rows: Sequence[Choice | Header], checked: set[str]) -> list[Choice]:
        choices: list[Choice] = []
        for row in rows:
            if isinstance(row, Header):
                print(c(CYAN, f"  ── {row.label} " + (f"({row.hint})" if row.hint else "")))
                continue
            choices.append(row)
            mark = "x" if row.key in checked else " "
            hint = f"  ({row.hint})" if row.hint else ""
            flag = "" if row.enabled else "  [unavailable]"
            print(f"    [{mark}] {len(choices)}. {row.label}{c(DIM, hint)}{c(RED, flag)}")
        return choices

    def multiselect(
        self,
        title: str,
        rows: Sequence[Choice | Header],
        checked: set[str],
        *,
        subtitle: str | None = None,
        presets: Sequence[Preset] = (),
    ) -> tuple[str, set[str]]:
        self.heading(title, subtitle)
        choices = self._list_rows(rows, checked)
        foot = "numbers toggle · a all · n none · Enter continue · b back · q quit"
        if presets:  # "=N" so a bare number keeps meaning "toggle row N"
            foot += " · " + " ".join(f"={i} {p.label}" for i, p in enumerate(presets, 1))
        while True:
            try:
                ans = self.ask(f"{foot}: ").lower()
            except PlainCancelled:
                return "quit", checked
            if not ans:
                return "ok", checked
            if ans == "b":
                return "back", checked
            if ans == "q":
                return "quit", checked
            redraw = False
            if ans == "a":
                checked = {ch.key for ch in choices if ch.enabled}
                redraw = True
            elif ans == "n":
                checked = set()
                redraw = True
            elif ans.startswith("=") and ans[1:].isdigit() and 1 <= int(ans[1:]) <= len(presets):
                checked = presets[int(ans[1:]) - 1].apply()
                redraw = True
            else:
                for token in ans.replace(",", " ").split():
                    if token.isdigit() and 1 <= int(token) <= len(choices):
                        target = choices[int(token) - 1]
                        if not target.enabled:
                            print(c(RED, f"{target.label} is unavailable: {target.reason or 'not on this host'}"))
                            continue
                        if target.key in checked:
                            checked.discard(target.key)
                        else:
                            checked.add(target.key)
                        redraw = True
            if redraw:
                choices = self._list_rows(rows, checked)

    # ---------- form ----------

    def _clamp(self, value: int, f: Field) -> int:
        if f.minimum is not None:
            value = max(f.minimum, value)
        if f.maximum is not None:
            value = min(f.maximum, value)
        return value

    def _edit_field(self, f: Field) -> None:
        if f.kind == "bool":
            mark = "Y" if f.value else "N"
            ans = self.ask(f"{f.label}? [{mark}/y/n]: ").lower()
            if ans in ("y", "yes"):
                f.value = True
            elif ans in ("n", "no"):
                f.value = False
        elif f.kind == "choice" and f.choices:
            print(f"{f.label}:")
            current = next((i for i, (_lab, val) in enumerate(f.choices, 1) if val == f.value), 1)
            for i, (label, val) in enumerate(f.choices, 1):
                mark = "*" if i == current else " "
                print(f"   {mark}{i}. {label}")
            while True:
                ans = self.ask(f"Select [1-{len(f.choices)}, Enter={current}]: ")
                if not ans:
                    return
                if ans.isdigit() and 1 <= int(ans) <= len(f.choices):
                    f.value = f.choices[int(ans) - 1][1]
                    return
                print(c(RED, "Invalid selection."))
        elif f.kind == "int":
            while True:
                ans = self.ask(f"{f.label} [{f.value}]: ")
                if not ans:
                    return
                if ans.lstrip("-").isdigit():
                    f.value = self._clamp(int(ans), f)
                    return
                print(c(RED, "Enter a number."))
        else:
            ans = self.ask(f"{f.label} [{f.value}]: ")
            if ans:
                f.value = ans

    def form(
        self,
        title: str,
        fields: Sequence[Field],
        *,
        subtitle: str | None = None,
        primary: str = "Run",
        preview: Callable[[Sequence[Field]], str] | None = None,
        actions: Sequence[tuple[str, str]] = (),
    ) -> str:
        self.heading(title, subtitle)
        for f in fields:
            self._edit_field(f)
            first = f.help.split("\n", 1)[0].strip()
            if first:
                print(c(DIM, f"    {first}"))
        if preview is not None:
            print()
            print(c(CYAN, "Preview:"))
            for line in preview(fields).split("\n"):
                print(f"  {line}")
        buttons: list[tuple[str, str]] = [("ok", primary), ("back", "Back"), ("quit", "Quit"), *actions]
        return self.confirm(title, (), buttons)

    # ---------- confirm ----------

    def confirm(
        self,
        title: str,
        lines: Sequence[Line] = (),
        buttons: Sequence[tuple[str, str]] = DEFAULT_BUTTONS,
        *,
        subtitle: str | None = None,
        danger: bool = False,
    ) -> str:
        btns = list(buttons) or list(DEFAULT_BUTTONS)
        if lines:
            print()
            for entry in lines:
                text = entry if isinstance(entry, str) else entry[0]
                print(f"  {text}")
            print()
        options = "/".join(label for _key, label in btns)
        prefix = "DANGER " if danger else ""
        while True:
            try:
                ans = self.ask(f"{prefix}{title}: choose ({options}; Enter={btns[0][1]}): ").lower()
            except PlainCancelled:
                return "quit"
            if not ans:
                return btns[0][0]
            for i, (key, label) in enumerate(btns):
                if ans in (key, label.lower(), str(i + 1)):
                    return key
            print(c(RED, f"Answer one of: {options}"))
