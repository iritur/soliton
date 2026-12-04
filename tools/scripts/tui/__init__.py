# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Shared terminal UI toolkit for the Soliton developer CLIs (ADR-024, ADR-025).

`build.py`, `run.py`, `test.py` and `bench.py` are built from these parts:

  - `core`:     ANSI colours, cell-accurate text metrics, keys, `Canvas` (curses + memory).
  - `dialogs`:  menu, multiselect, form, confirm, table, viewer.
  - `plain`:    numbered ANSI prompts for `--plain` and for terminals without curses.
  - `steps`:    argv-only plan steps, plain and live-TUI progress.
  - `selftest`: headless tests of all of the above (`python3 -I tools/scripts/tui/selftest.py`).

Everything is stdlib; `curses` is optional.
"""

from __future__ import annotations

from .core import (
    A_ACCENT as A_ACCENT,
)
from .core import (
    A_BOLD as A_BOLD,
)
from .core import (
    A_BORDER as A_BORDER,
)
from .core import (
    A_CURSOR as A_CURSOR,
)
from .core import (
    A_DIM as A_DIM,
)
from .core import (
    A_ERR as A_ERR,
)
from .core import (
    A_HEAD as A_HEAD,
)
from .core import (
    A_KEY as A_KEY,
)
from .core import (
    A_NORMAL as A_NORMAL,
)
from .core import (
    A_OK as A_OK,
)
from .core import (
    A_REVERSE as A_REVERSE,
)
from .core import (
    A_TITLE as A_TITLE,
)
from .core import (
    A_WARN as A_WARN,
)
from .core import (
    BLUE as BLUE,
)
from .core import (
    BOLD as BOLD,
)
from .core import (
    CYAN as CYAN,
)
from .core import (
    DIM as DIM,
)
from .core import (
    GREEN as GREEN,
)
from .core import (
    KEY_BACKSPACE as KEY_BACKSPACE,
)
from .core import (
    KEY_BTAB as KEY_BTAB,
)
from .core import (
    KEY_CLICK as KEY_CLICK,
)
from .core import (
    KEY_DELETE as KEY_DELETE,
)
from .core import (
    KEY_DOWN as KEY_DOWN,
)
from .core import (
    KEY_END as KEY_END,
)
from .core import (
    KEY_ENTER as KEY_ENTER,
)
from .core import (
    KEY_ESCAPE as KEY_ESCAPE,
)
from .core import (
    KEY_HOME as KEY_HOME,
)
from .core import (
    KEY_LEFT as KEY_LEFT,
)
from .core import (
    KEY_NONE as KEY_NONE,
)
from .core import (
    KEY_PGDN as KEY_PGDN,
)
from .core import (
    KEY_PGUP as KEY_PGUP,
)
from .core import (
    KEY_RESIZE as KEY_RESIZE,
)
from .core import (
    KEY_RIGHT as KEY_RIGHT,
)
from .core import (
    KEY_SCROLL_DOWN as KEY_SCROLL_DOWN,
)
from .core import (
    KEY_SCROLL_UP as KEY_SCROLL_UP,
)
from .core import (
    KEY_TAB as KEY_TAB,
)
from .core import (
    KEY_UP as KEY_UP,
)
from .core import (
    MAGENTA as MAGENTA,
)
from .core import (
    RED as RED,
)
from .core import (
    RESET as RESET,
)
from .core import (
    YELLOW as YELLOW,
)
from .core import (
    App as App,
)
from .core import (
    Canvas as Canvas,
)
from .core import (
    MemoryCanvas as MemoryCanvas,
)
from .core import (
    MouseEvent as MouseEvent,
)
from .core import (
    NoTuiError as NoTuiError,
)
from .core import (
    banner as banner,
)
from .core import (
    c as c,
)
from .core import (
    char_width as char_width,
)
from .core import (
    clip_cells as clip_cells,
)
from .core import (
    ellipsize as ellipsize,
)
from .core import (
    fit as fit,
)
from .core import (
    format_age as format_age,
)
from .core import (
    format_bytes as format_bytes,
)
from .core import (
    format_duration as format_duration,
)
from .core import (
    print_banner as print_banner,
)
from .core import (
    raw_keys as raw_keys,
)
from .core import (
    render_table as render_table,
)
from .core import (
    sanitize as sanitize,
)
from .core import (
    slice_cells as slice_cells,
)
from .core import (
    strip_ansi as strip_ansi,
)
from .core import (
    text_width as text_width,
)
from .core import (
    use_color as use_color,
)
from .core import (
    wrap_cells as wrap_cells,
)
from .dialogs import (
    DEFAULT_BUTTONS as DEFAULT_BUTTONS,
)
from .dialogs import (
    Choice as Choice,
)
from .dialogs import (
    Field as Field,
)
from .dialogs import (
    Header as Header,
)
from .dialogs import (
    Preset as Preset,
)
from .dialogs import (
    confirm as confirm,
)
from .dialogs import (
    form as form,
)
from .dialogs import (
    input_line as input_line,
)
from .dialogs import (
    menu as menu,
)
from .dialogs import (
    multiselect as multiselect,
)
from .dialogs import (
    table as table,
)
from .dialogs import (
    viewer as viewer,
)
from .plain import PlainCancelled as PlainCancelled
from .plain import PlainUI as PlainUI
from .steps import (
    Step as Step,
)
from .steps import (
    StepResult as StepResult,
)
from .steps import (
    all_ok as all_ok,
)
from .steps import (
    has_tool as has_tool,
)
from .steps import (
    missing_tools as missing_tools,
)
from .steps import (
    plan_lines as plan_lines,
)
from .steps import (
    result_lines as result_lines,
)
from .steps import (
    run_step as run_step,
)
from .steps import (
    run_steps as run_steps,
)
from .steps import (
    run_steps_live as run_steps_live,
)
from .steps import (
    run_steps_plain as run_steps_plain,
)

__all__ = [
    "A_ACCENT",
    "A_BOLD",
    "A_BORDER",
    "A_CURSOR",
    "A_DIM",
    "A_ERR",
    "A_HEAD",
    "A_KEY",
    "A_NORMAL",
    "A_OK",
    "A_REVERSE",
    "A_TITLE",
    "A_WARN",
    "BLUE",
    "BOLD",
    "CYAN",
    "DEFAULT_BUTTONS",
    "DIM",
    "GREEN",
    "KEY_BACKSPACE",
    "KEY_BTAB",
    "KEY_CLICK",
    "KEY_DELETE",
    "KEY_DOWN",
    "KEY_END",
    "KEY_ENTER",
    "KEY_ESCAPE",
    "KEY_HOME",
    "KEY_LEFT",
    "KEY_NONE",
    "KEY_PGDN",
    "KEY_PGUP",
    "KEY_RESIZE",
    "KEY_RIGHT",
    "KEY_SCROLL_DOWN",
    "KEY_SCROLL_UP",
    "KEY_TAB",
    "KEY_UP",
    "MAGENTA",
    "RED",
    "RESET",
    "YELLOW",
    "App",
    "Canvas",
    "Choice",
    "Field",
    "Header",
    "MemoryCanvas",
    "MouseEvent",
    "NoTuiError",
    "PlainCancelled",
    "PlainUI",
    "Preset",
    "Step",
    "StepResult",
    "all_ok",
    "banner",
    "c",
    "char_width",
    "clip_cells",
    "confirm",
    "ellipsize",
    "fit",
    "form",
    "format_age",
    "format_bytes",
    "format_duration",
    "has_tool",
    "input_line",
    "menu",
    "missing_tools",
    "multiselect",
    "plan_lines",
    "print_banner",
    "raw_keys",
    "render_table",
    "result_lines",
    "run_step",
    "run_steps",
    "run_steps_live",
    "run_steps_plain",
    "sanitize",
    "slice_cells",
    "strip_ansi",
    "table",
    "text_width",
    "use_color",
    "viewer",
    "wrap_cells",
]
