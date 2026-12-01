# Study 19 — Development Process Scripting Language (Research Notes)

| | |
|---|---|
| Status | v1 (2026-12-01) |
| Target project | Soliton OS (`/home/dimmus/soliton`) |
| Owner directive & question | *"Use python for every development process scripting. I do not like shell scripts. Concider lua usage if it's faster and more applicable for our purposes. May be you know some other scripting language that is faster."* |
| Evidence snapshot | 2026-12-01 (host measurements on Soliton dev VM + live 2026 ecosystem verification) |
| Methodology | `docs/research/00-methodology.md` §3.3 evidence tags (`[CODE]`, `[DOC]`, `[PAPER]`, `[CLAIM]`, `[INFERRED]`), §5 criteria C1–C7, P1 ("Measured, not asserted") |

---

## 1. Executive Verdict

1. **Adopt Python 3 (3.12+ baseline; host runs 3.14.10) as the sole scripting language for 100% of Soliton's development-process scripting, with ZERO shell scripts (`.sh`/bash) anywhere in the repository** — enforced by an automated CI policy lint with a negative fixture.
2. **Pair Python with thin, strictly bounded compiled Rust (`tools/xtask`, `tools/sim`, `tools/bench`) — Option B (weighted score 4.45 / 5.00)** — rather than replacing Python with Lua/Lune (2.40–2.85), Bun/TS (3.20), Nushell (2.45), or Pure Rust everywhere (3.90).
3. **Why Lua does NOT win despite winning startup & raw VM loops:**
   - **Measured on this host:** Lua 5.5.1 starts in **1.07 ms** vs Python 3.14's **16.27 ms** (**15× faster**) and runs a 50,000-element quantile compute loop in **22.65 ms** vs Python's **83.16 ms** (**3.7× faster**).
   - **Disqualifying stdlib & ecosystem reality:** Bare Lua 5.5's `_G` contains **zero** subprocess-with-argv, directory walking, TOML, JSON, Unix domain sockets, HTTP, or CLI argument parsing (`[CODE]` host probe). Worse, Lua's `io.popen` / `os.execute` **literally invoke `/bin/sh -c`** (verified empirically: `io.popen("echo $0")` outputs `sh`), which reintroduces shell-injection/quoting bugs and defeats the owner's explicit "no shell scripts" rule.
   - **LuaJIT 2.1** remains pinned to **Lua 5.1** semantics in rolling maintenance mode with the same stdlib vacuum.
   - **Lune (Luau + Rust batteries, v0.11.2, Nov 30, 2026)** fixes `process`/`fs`/`serde`, but is **pre-1.0 with active breaking changes** (`0.11.0` broke `handle.stop()` → `handle:stop()`), **Roblox-centric**, **bus factor ≈ 1**, **not in standard Linux distro repos**, and **lacks Unix domain sockets and UDP in `@lune/net`** (`[DOC]` official Lune API docs) — directly blocking standard QEMU QMP control over Unix sockets.
   - **None of Lua, LuaJIT, Lune, Bun, Deno, Nushell, Go, Zig, Nim, Janet, or Babashka can extend GDB.** On this host, GNU GDB 18.1 is compiled with `--with-python=/usr` (embedding Python 3.14.10 natively) and `--with-guile` — **zero Lua**. Any alternative scripting language therefore forces Soliton to maintain **three** languages (Rust + Python-for-GDB + Alternative) instead of **two** (Rust + Python).
4. **Why "faster than Python" matters in ONE place — and Rust already owns that place:**
   - On every CPU-bound workload, **compiled Rust beats Lua 5.5 by 7.5× and Python 3.14 by 27.5×** (measured 50k quantiles: Rust **3.02 ms**, Lua 5.5 **22.65 ms**, Python 3.14 **83.16 ms**; startup: Rust prebuilt **0.74 ms**).
   - Meanwhile, on every I/O- and subprocess-bound OS dev scripting workload (QEMU boot 500–5,000 ms, GDB session 155 ms+, `cargo` builds seconds–minutes, disk/ESP image assembly 100–2,000 ms, HIL serial/power seconds–hours), Python's **16–46 ms** startup is noise (<1–5%), while its **0 ms edit-run latency** eliminates Rust's compile-edit tax (measured: **143.8 ms** even for a 1-line edit to a zero-dependency Rust crate, and **24.82 ms** warm `cargo xtask` overhead on Soliton's 31-crate workspace — actually **slower** than `python3 -I`'s **16.27 ms**!).
   - **Key measured optimization for Python scripts:** Importing `asyncio` alone adds **~78 ms** on this host (`python3 -I` empty **16.23 ms** → `+asyncio` **94.02 ms**). Synchronous CLI scripts and agent hooks must stick to sync stdlib (`json`, `pathlib`, `subprocess`, `tomllib`, `argparse`: **39–46 ms** total) and reserve `asyncio`/`qemu.qmp` for long-running QEMU/HIL drivers.

---

## 2. Soliton Context & Precedent From the Dossier

### 2.1 Current Soliton Repository State `[CODE]`
- Workspace (`/home/dimmus/soliton/Cargo.toml`): 31 Rust crates (edition 2024, resolver 3), `unsafe_code = "forbid"` workspace-wide; three tool stubs under `tools/`:
  - `tools/xtask` (`soliton-xtask`): stub for `verify`, kernel profiles, policy lints, claims lints (`[CODE /home/dimmus/soliton/tools/xtask/src/main.rs]`).
  - `tools/sim`: stub for deterministic component simulator (`[CODE /home/dimmus/soliton/tools/sim/src/main.rs]`).
  - `tools/bench`: stub for benchmark harness and claims registry (`[CODE /home/dimmus/soliton/tools/bench/src/main.rs]`).
- **Zero `.sh` scripts** exist in Soliton today.
- **ADR-022 (`docs/plan/18-decisions.md`):** TOML for all machine-facing files (kernel profiles, component manifests, package metadata, tool config); KDL for human-edited UI config; JSON for generated interchange; zero YAML. Python 3.11+ includes `tomllib` and `json` in its standard library — matching ADR-022 natively with zero dependencies.

### 2.2 The Shell-Script Swamp in Every Studied Rust OS `[CODE]`
Evidence already collected in the Soliton research dossier proves that *even Rust-first OS projects with Cargo tooling leak thousands of lines of brittle shell scripts* unless a first-class scripting language + CI ban is established from day one:

| OS Project | Shell Scripts (`.sh`) | Other Tooling / Scripting | Failure Mode Observed | Source |
|---|---|---|---|---|
| **Asterinas** | **198 `.sh` files (9,046 LOC)** (`qemu_args.sh`, `bench_linux_and_aster.sh`, `prepare_host.sh`, ...) | GNU Make + `cargo-osdk` (6.4k LOC Rust) | Shell scripts hold critical benchmark & QEMU logic; fragile env-var/quoting paths | `[CODE docs/research/01-asterinas.md:82,200,301]` |
| **DragonOS** | **9,540 LOC `.sh`** (`tools/run-qemu.sh` is **38 KB**, `bootstrap.sh` 22 KB, `write_disk_image.sh`, `rootfs_manifest_resolve.sh`) | **13,584 LOC Python** + GNU Make + Nix | Split-brain across Make, massive Bash scripts, and Python | `[CODE docs/research/05-dragonos.md:89,202,456]` |
| **Theseus** | **16 `.sh` files (590 LOC)** | 6 Makefiles (1,347 LOC) | Shell/Make glue for image creation & QEMU | `[CODE docs/research/04-theseus.md:105-107]` |
| **F (`iritur/f`)** | **7 `.sh` files** (6 agent hooks: `protected-paths.sh`, `no-credentials.sh`, `determinism-guard.sh`, `tests-hold.sh`, `release-gate.sh`, `rustfmt.sh` + `selftest.sh`) | **40,433-line (1.96 MB) single-file `xtask/src/main.rs`** | Monolithic Rust `xtask` became an apparatus tax **and still leaked `.sh` scripts** for agent hooks because nobody compiles Rust for a 20-line JSON-stdin hook | `[CODE docs/research/06-f-decisions.md:22,185,430]` |

**Mature non-Rust OS reference points `[DOC]`:**
- **Linux kernel**: `scripts/gdb/` uses GDB's embedded Python API (`make scripts_gdb`, required since Linux v5.1, GDB ≥ 7.2) for `lx-*` kernel debugging commands (`[DOC https://docs.kernel.org/process/debugging/gdb-kernel-debugging.html]`).
- **QEMU**: Official build and automation ecosystem is Python 3.9+ (`[DOC https://www.qemu.org/docs/master/about/build-platforms.html]`), shipping the official `qemu.qmp` asyncio QMP library (`[DOC https://qemu.readthedocs.io/projects/python-qemu-qmp/en/latest]`).

---

## 3. Host Measurements (P1: Measured, Not Asserted)

### 3.1 Environment & Instrument
- **Host:** Intel Core i7-5500U @ 2.40 GHz (4 vCPUs, Soliton development VM), Linux 7.3.6-arch1-1 x86_64.
- **Installed runtimes verified on host:**
  - `Python 3.14.10` (`--enable-optimizations --with-lto --with-computed-gotos`, GIL enabled)
  - `Lua 5.5.1` (PUC-Rio, 2026)
  - `Perl 5.44.0`
  - `rustc 1.100.0` / `cargo 1.100.0`
  - `GNU gdb 18.1` (`--with-python=/usr`, embedding Python **3.14.10**; `--with-guile`; **no Lua**)
- **Not installed on host (verified via `which`):** `uv`, `ruff`, `mypy`, `ty`, `luajit`, `lune`, `bun`, `deno`, `nu`, `go`, `zig`, `nim`, `janet`, `bb`, `qemu-system-x86_64`.
- **Instrument:** `/var/tmp/os-research/bench-scripting/` (`bench_driver.py`, `probe.py`, `probe.lua`, `rust_probe/`).
- **Correctness gates verified before timing:**
  - 50,000-element xorshift63 + sort + quantiles produced **bit-identical** `p50=4985.0 p99=9891.5` across Rust release, Lua 5.5.1, and Python 3.14.10. *(Note: initial run exposed a real Lua trap — Lua integers are signed 64-bit, so unsigned bit-63 modulo diverged from Rust/Python until masked to 63 bits.)*
  - ELF64 header unpack on `rust_probe` produced identical `machine=62 shnum=35` across all three.
  - Soliton `Cargo.toml` scan verified `files=34 packages=33`.
- **Reproducibility command:**
  `cargo build --release --manifest-path /var/tmp/os-research/bench-scripting/rust_probe/Cargo.toml && python3 -I /var/tmp/os-research/bench-scripting/bench_driver.py`

### 3.2 Benchmark Results Table `[CODE /var/tmp/os-research/bench-scripting/bench_driver.py]`

| Workload | Runs | p50 (ms) | p95 (ms) | min (ms) | Key Takeaway |
|---|---:|---:|---:|---:|---|
| **Startup: Rust prebuilt release binary** | 50 | **0.74** | 0.86 | 0.67 | Fastest possible invocation |
| **Startup: Lua 5.5.1 (file noop)** | 50 | **1.07** | 1.90 | 0.90 | 15× faster cold start than Python |
| **Startup: Perl 5.44.0 (`-e ''`)** | 50 | **2.79** | 7.08 | 1.69 | Fast, but obsolete for modern OS dev |
| **Startup: Python 3.14 (`-I -S`, no `site`)** | 50 | **11.38** | 13.61 | 11.13 | Fast minimal hook mode |
| **Startup: Python 3.14 (`-I` default)** | 50 | **16.27** | 16.61 | 16.12 | **Faster than warm `cargo xtask`!** |
| **Startup: `cargo run --quiet` (1-crate prebuilt)** | 20 | **19.28** | 20.70 | 19.07 | Cargo freshness check > Python startup |
| **Startup: `cargo xtask` (31-crate Soliton stub)** | 15 | **24.82** | 25.27 | 24.53 | **1.5× slower than `python3 -I`** |
| **Startup: Python 3.14 (`-I` + `json,socket,subprocess`)** | 25 | **39.14** | — | 37.87 | Sync QMP/subprocess stack (~23 ms import) |
| **Startup: Python 3.14 (`-I` + `argparse,json,pathlib,subprocess,tomllib`)** | 25 | **46.36** | — | 44.20 | Full sync CLI+TOML+FS stack (~30 ms import) |
| **Startup: Python 3.14 (`-I` + `asyncio`)** | 25 | **94.02** | — | 92.06 | **`asyncio` alone adds ~78 ms** — avoid in hooks! |
| **Startup: Python 3.14 (`-I` + all 8 stdlib modules)** | 50 | **104.09** | 106.22 | 103.26 | Dominated by `asyncio` import |
| **Subprocess ×10: Rust `Command` (`/usr/bin/true`)** | 30 | **5.32** | 5.65 | 5.09 | Direct exec, ~0.46 ms/spawn |
| **Subprocess ×10: Lua 5.5 `io.popen` (`/bin/sh`)** | 30 | **17.34** | 18.39 | 16.91 | Fast only because `/bin/sh` is small, **violates no-shell rule** |
| **Subprocess ×10: Python 3.14 `subprocess.run`** | 30 | **36.67** | 39.54 | 36.01 | Direct `posix_spawn`, zero `/bin/sh`, full argv/pipes/timeout |
| **Compute 50k quantiles: Rust release** | 30 | **3.02** | 3.10 | 2.97 | **27.5× faster than Python; 7.5× faster than Lua 5.5** |
| **Compute 50k quantiles: Lua 5.5.1** | 20 | **22.65** | 23.36 | 22.57 | **3.7× faster than Python** (no JIT), 7.5× slower than Rust |
| **Compute 50k quantiles: Python 3.14.10** | 20 | **83.16** | 86.48 | 80.97 | Fine for orchestration; offload hot loops to Rust |
| **JSONL 50k parse + quantiles (~2.7 MB): Python stdlib `json`** | 15 | **196.94** | 207.92 | 190.45 | Zero deps; ~14 MB/s end-to-end (Lua has no stdlib JSON) |
| **TOML scan (34 Soliton `Cargo.toml` files): Python `tomllib`** | 30 | **54.29** | 58.33 | 45.32 | Zero deps; walks tree + parses all 34 TOMLs (Lua has neither) |
| **ELF64 header parse: Rust release** | 40 | **1.08** | 1.24 | 1.00 | Native speed |
| **ELF64 header parse: Lua 5.5 `string.unpack`** | 40 | **1.09** | 1.37 | 1.02 | Matches Rust for single tiny binary read |
| **ELF64 header parse: Python 3.14 `struct.unpack`** | 40 | **17.56** | 22.90 | 16.76 | Dominated by 16.3 ms interpreter startup |
| **GDB 18.1 batch + embedded Python** | 15 | **154.90** | 173.70 | 144.01 | Native embedded Python 3.14.10; zero extra process |
| **Edit-compile-run (1-line edit, zero-dep Rust crate, debug)** | 5 | **143.80** | — | 139.30 | Real `xtask` w/ `clap`+`serde`+`toml`+`syn` is 0.5–3 s; Python is **0 ms compile** |

### 3.3 Empirical Lua 5.5 Stdlib Audit `[CODE]`
- **Shell invocation proof:** Running `lua probe.lua shell_check` (`io.popen("echo $0", "r")`) prints `io.popen_shell=sh`. Every `io.popen` and `os.execute` call in PUC Lua passes a single string through POSIX `popen()`/`system()` → `/bin/sh -c`.
- **Global namespace proof:** Listing every key in Lua 5.5.1 `_G` returns exclusively:
  `_G, _VERSION, arg, assert, collectgarbage, coroutine, debug, dofile, error, getmetatable, io, ipairs, load, loadfile, math, next, os, package, pairs, pcall, print, rawequal, rawget, rawlen, rawset, require, select, setmetatable, string, table, tonumber, tostring, type, utf8, warn, xpcall`.
  Absent from stdlib: argv-based subprocess execution, stderr/stdout separation, process timeouts, directory traversal, `stat`/symlinks, JSON, TOML, Unix/TCP sockets, HTTP, `argparse`, signals, temporary files with safe permissions, unit test runner.

---

## 4. Candidate-by-Candidate Technical Evaluation (2026 Status)

### 4.1 Python 3 (3.12–3.14+, `uv` + PEP 723, `ruff`, `mypy`/`ty`)
- **2026 Runtime Status `[DOC]`:**
  - **Python 3.14** (released Oct 2025; host runs 3.14.10) introduced the **tail-call C interpreter** (~3–5% speedup; `[DOC https://astral.sh/blog/python-3.14]`) and **officially supported free-threading (no-GIL)** with single-threaded overhead cut to ~5–10% (`[DOC https://docs.python.org/3/whatsnew/3.14.html]`). The copy-and-patch JIT remains experimental and off by default (`[DOC https://discuss.python.org/t/news-faster-cpython-jit-and-3-14/85326]`).
  - **Packaging & static quality solved in 2025–2026:**
    - Core scripts use **stdlib only** (`python3 -I` isolated mode: `tomllib`, `json`, `subprocess`, `pathlib`, `argparse`, `socket`, `struct`, `statistics`, `asyncio`, `unittest`) — zero virtualenv, zero install step on any Linux machine.
    - Scripts needing third-party packages (`qemu.qmp`, `pyelftools`, `pyserial`, `scipy`/`matplotlib`) declare **PEP 723 inline script metadata** (`# /// script`) and execute via **`uv run`** (`[DOC https://docs.astral.sh/uv/guides/scripts]`), eliminating `requirements.txt` and global `pip` pollution.
    - **`ruff`** (lint + format) and **`ty`** (Astral's Rust-based Python type checker with PEP 723 support, released Dec 2025; `[DOC https://astral.sh/blog/uv-ty-integration]`) or **`mypy`** provide fast CI type checking. *(Note: several third-party sources report OpenAI acquired Astral in March 2026 with `uv`/`ruff`/`ty` remaining MIT-licensed `[CLAIM]`; verify governance if depending on proprietary features, though PEP 723 is an open Python standard independent of `uv`.)*
- **OS Development Ecosystem Fit (Unmatched):**
  - **GDB:** Built natively into GNU GDB since 7.0 (`gdb.Command`, `gdb.printing` pretty-printers; verified on host GDB 18.1 with Python 3.14.10). LLDB also embeds Python.
  - **QEMU/KVM:** Official `qemu.qmp` asyncio library (`[DOC https://gitlab.com/qemu-project/python-qemu-qmp]`, Python 3.8+, zero mandatory deps) plus stdlib `socket.AF_UNIX` + `json` for zero-dependency synchronous QMP.
  - **ELF/DWARF & Binary Inspection:** Stdlib `struct` + `pyelftools` (public domain).
  - **Hardware-in-the-Loop (HIL):** `pyserial` (BSD-3), stdlib `http.client`/`urllib`, `paramiko`/SSH, IPMI/PDU control.
  - **Benchmark Statistics & Reporting:** Stdlib `statistics` for quantiles/medians + optional `numpy`/`scipy`/`matplotlib` via PEP 723 for Mann-Whitney tests, bootstrap CIs, and regression plots.
  - **AI-Agent Fluency:** Highest code-generation and debugging accuracy of any scripting language across all LLMs — directly amplifying Soliton's "one engineer + AI coding agents" model (C2).
- **Weaknesses & Mitigations:**
  - Startup latency (16–46 ms sync; 94 ms with `asyncio`) → negligible vs QEMU/Cargo/GDB/HIL; ban `asyncio` in short-lived hooks.
  - Slow CPU loops (27.5× slower than Rust on 50k compute) → enforce hard boundary: hot loops live in compiled Rust (`tools/sim`, `tools/bench`).
  - Dynamic runtime typing → enforce strict PEP 484 type annotations + `ruff` + `ty`/`mypy` + `unittest`/`pytest` in CI.

### 4.2 Lua 5.4/5.5, LuaJIT 2.1, and Luau + Lune
- **Lua 5.5 (5.5.0 released Dec 22, 2025; host has 5.5.1) `[DOC https://www.lua.org/versions.html]`:**
  - Adds explicit `global` declarations, named vararg tables, ~60% more compact large arrays, and incremental major GC (`[DOC https://www.phoronix.com/news/Lua-5.5-Released]`).
  - **Strengths:** Tiny (~300 KB), 1.07 ms startup, 3.7× faster than Python on pure interpreter loops, clean embeddable C API.
  - **Disqualifiers for OS dev scripting:** Deliberately minimal ANSI-C stdlib (no argv subprocess, no directory walk, no TOML/JSON, no sockets, no CLI parser, no test runner); `io.popen`/`os.execute` shells out to `/bin/sh`; zero GDB/QMP/HIL ecosystem; signed-64-bit integer surprises on unsigned bitmasks.
- **LuaJIT 2.1 `[DOC]`:**
  - Fastest dynamic JIT (often approaching C on tight numeric loops) + C FFI.
  - **Disqualifiers:** Permanently pinned to **Lua 5.1** language semantics; rolling maintenance mode (bus factor ≈ 1 Mike Pall, plus OpenResty fork); same stdlib vacuum requiring fragile C/FFI bindings (`ljsyscall`, `luasocket`, `dkjson`, `luafilesystem`); not installed on host; zero GDB/QMP integration.
- **Lune (Rust-hosted Luau runtime, `lune-org/lune`) `[DOC https://github.com/lune-org/lune/releases]`:**
  - Latest release **v0.11.2 (2026-11-30)**, active cadence, MPL-2.0, ~5 MB binary, Luau 0.748 with gradual typing, built-in `@lune/fs`, `@lune/process` (argv-based, no `/bin/sh`), `@lune/serde` (JSON + TOML), `@lune/net` (HTTP/WS/TCP), `@lune/task`.
  - **Disqualifiers for Soliton:**
    1. **No Unix domain sockets or UDP** in `@lune/net` (verified directly on `https://lune-org.github.io/docs/api-reference/net` and issue `#208`) — breaks standard QEMU QMP over Unix sockets.
    2. **Pre-1.0 churn:** Active breaking changes in minor releases (e.g., `0.11.0` changed `handle.stop()` → `handle:stop()`).
    3. **Ecosystem & bus factor:** Primary audience is Roblox tooling (`@lune/roblox`, `rbx-dom`), primary maintainer bus factor ≈ 1 (Filip Tibell), not packaged in standard Linux distro repos.
    4. **Zero GDB integration**, zero `qemu.qmp`/ELF/serial/stats libraries — forces keeping Python anyway!
- **Where Lua *could* still belong in Soliton (different layer):** Embedded scripting *inside* a future Soliton userland app/editor/compositor if a tiny sandboxed embedded VM is ever desired — **never** as the host OS development scripting language.

### 4.3 Faster & Modern Alternatives Evaluated
| Candidate | 2026 Status & Speed | Strengths | Why Rejected vs Python + Thin Rust `xtask` |
|---|---|---|---|
| **Compiled Rust (`cargo xtask` + `cargo -Zscript` RFC 3424)** | Rust 1.100 (Nov 12, 2026). Prebuilt binary: **0.74 ms** start, **27.5×** faster compute than Python. **`cargo -Zscript` still NOT stabilized** as of Rust 1.100 (ongoing 2026 goal, blocked on edition policy / cargo#16569; `[DOC https://goals.rust-lang.org/2026/cargo-script.html]`). | Maximum safety & speed; shares `kernel/abi` `#[repr(C)]` types & Cargo workspace directly. | Warm `cargo xtask` is **24.82 ms** (slower than `python3 -I`!); 1-line edit costs **144 ms** (0-dep) to **0.5–3 s** (real deps); F's 40,433-line `xtask` proved monolith bloat **and still leaked `.sh` hooks**; **cannot run inside GDB**. Keep Rust strictly for `sim`, `bench`, and thin ABI/AST `xtask`! |
| **Bun 1.4 / Deno 2.x (TypeScript)** | Bun **1.4.0** (Aug 20, 2026, 500k-LOC Zig→Rust rewrite; v1.4.5 Nov 19, 2026; `[DOC https://bun.com/blog/bun-v1.4]`). Startup **~5–8 ms** (Bun) / ~35 ms (Deno) `[CLAIM]`. | Built-in TS, `Bun.spawn` argv arrays, fast JSC JIT, JSON/TOML. | Heavy extra runtime (~90–100 MB, not preinstalled on Linux/host); near-zero OS-dev libraries (no GDB, no `qemu.qmp`, weak ELF/serial/stats); forces a **3rd language ecosystem** alongside Rust + Python-for-GDB. |
| **Nushell** | **v0.117.0** (Nov 9, 2026; `[DOC https://www.nushell.sh/blog/2026-11-09-nushell_v0_117_0.html]`). Still **pre-1.0** (`#18297`). | Typed tables, native TOML/JSON, no bash quoting bugs. | Frequent breaking changes (0.117 made `type` a reserved keyword); not preinstalled; zero GDB/QMP/HIL ecosystem; low AI-agent reliability. |
| **Go (`go run`)** | Mature, fast compile (~100–300 ms), ~1–2 ms binary start. | Strong stdlib, concurrency, single binaries. | Requires ~250 MB Go toolchain in a Rust OS repo; duplicates Rust's compiled-tool role without sharing Rust ABI types; no GDB integration; verbose glue code. |
| **Zig / Nim** | Fast native binaries; Zig pre-1.0 with ongoing stdlib churn; Nim small ecosystem. | Fast execution, low-level binary access. | Extra compiler toolchain; Zig breaking churn; low AI-agent fluency; no GDB/QMP ecosystem; duplicates Rust poorly. |
| **Janet / Babashka** | Janet: tiny C runtime, ~2–5 ms start `[CLAIM]`. Babashka: GraalVM native-image Clojure, ~10–40 ms start (`[CLAIM https://news.ycombinator.com/item?id=33909241]`, ~50–80 MB). | Lisp expressiveness, fast startup (Janet). | Niche Lisp ecosystems; not preinstalled on Linux; zero GDB/QMP/ELF/HIL libraries; low contributor & AI-agent fluency. |
| **Rhai / Rune / Starlark** | Embedded Rust scripting (Rhai/Rune) or hermetic config language (Starlark). | Easy to embed in a Rust binary (Rhai/Rune); hermetic builds (Starlark). | Starlark deliberately forbids arbitrary OS I/O/subprocesses (not a dev process driver). Rhai/Rune require building & maintaining your own custom stdlib (subprocess/sockets/QMP/FS) inside Rust — reinventing Python poorly with zero ecosystem. |
| **Perl 5.44** | Installed on host; **2.79 ms** startup (measured). | Preinstalled on Linux, fast regex. | No stdlib JSON/TOML/asyncio; zero GDB integration; declining ecosystem; poor readability and AI-agent maintainability. |

---

## 5. Workload-by-Workload Mapping for Soliton OS

| Soliton Dev Workload | Typical Wall Time | Python Overhead Share | Best Owner & Exact Tools |
|---|---|---|---|
| **1. QEMU/KVM launch + QMP JSON socket control + serial capture** | 500 ms – 60 s | <1–8% | **Python** (`subprocess.Popen(..., shell=False)` + `qemu.qmp` or stdlib `socket.AF_UNIX` + `json`) |
| **2. GDB debugger extensions & kernel pretty-printers** | 155 ms – hours | 0% (embedded) | **Python ONLY** (`tools/scripts/gdb/soliton_gdb.py` using native GDB `gdb.Command` / `gdb.printing`) |
| **3. Disk / UEFI ESP / GPT / Limine ISO assembly** | 100 ms – 2 s | 2–15% | **Python** (stdlib `struct`/`pathlib`/`subprocess` driving `mkfs.fat`/`mtools`/`xorriso` with argv lists; zero `dd`/bash) |
| **4. Benchmark orchestration + stats + Linux A/B tables** | Seconds – hours | <0.1% | **Rust `tools/bench`** (workload execution & cycle/ns timing) + **Python** (orchestration, p50/p95/p99/CI stats, Markdown/JSON tables, optional `scipy`/`matplotlib` via `uv`) |
| **5. CI workflow driver & agent Pre/PostToolUse hooks** | 30 ms (hook) – 15 min (CI) | Acceptable (sync stdlib 20–45 ms; **ban `asyncio`**) | **Python** (`#!/usr/bin/env -S python3 -I`, sync stdlib only; replaces all 6 of F's `.sh` hooks!) |
| **6. Policy lints & negative-fixture runner** | 50 ms – 5 s | Minor | **Split cleanly:** Non-AST repo lints (TOML/manifest schema, no-shell-scripts, licence, dir-size ADR-021, claims freshness) in **Python** (54 ms across 34 TOMLs!); Rust AST lints (`unsafe`, `Env` determinism, per-CPU) in **thin Rust `tools/xtask`** (`syn`) |
| **7. Kernel profiles & component manifest binary compiler** | 25 ms – 2 s | N/A | **Thin Rust `tools/xtask`** (shares `kernel/abi` `#[repr(C)]` types & Cargo `-Zbuild-std` directly) |
| **8. Deterministic simulator (`sim`) & fuzzing / HIL** | Seconds – hours | 0% | **Rust `tools/sim`** (27.5× faster sweeps on real wire types) + **Python** (fuzz corpus triage, crash replay via QEMU/GDB, bare-metal HIL `pyserial`/IPMI/PDU automation) |

---

## 6. Architectural Division of Labor & Criteria Scoring (`00-methodology.md` §5)

Weights from `docs/research/00-methodology.md` §5:
`C1 Correctness & safety (0.20)`, `C2 Delivery velocity (0.15)`, `C3 Reuse leverage & licence fit (0.10)`, `C4 Performance (0.25)`, `C5 Future-proofness (0.15)`, `C6 Delivery risk (0.10)`, `C7 Operability (0.05)`.

| Option | C1 (0.20) | C2 (0.15) | C3 (0.10) | C4 (0.25) | C5 (0.15) | C6 (0.10) | C7 (0.05) | **Weighted** |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **B. Hybrid (Recommended): Python 3 for ALL dev scripting (`tools/scripts/` + hooks + GDB) + Thin Rust `tools/xtask` (Cargo/ABI/AST only) + Rust `sim`/`bench`; ZERO `.sh`** | 4 | 5 | 5 | 4 | 5 | 4 | 5 | **4.45** |
| **A. Python for ALL orchestration & dev scripting + Rust ONLY for `sim`/`bench`/ABI-compiler (retire `tools/xtask`)** | 3 | 5 | 5 | 4 | 4 | 4 | 5 | **4.10** |
| **E. Pure Rust everywhere (`cargo xtask` + `cargo -Zscript`, no Python)** | 5 | 2 | 3 | 5 | 4 | 3 | 3 | **3.90** |
| **D. Bun / Deno TypeScript + Rust `xtask`** | 4 | 3 | 2 | 4 | 3 | 2 | 2 | **3.20** |
| **C2. Lune (Luau) + Rust `xtask`** | 3 | 3 | 2 | 4 | 2 | 2 | 2 | **2.85** |
| **F. Nushell + Rust `xtask`** | 3 | 2 | 2 | 3 | 2 | 2 | 2 | **2.45** |
| **C1. Bare Lua 5.5 / LuaJIT + Rust `xtask`** | 2 | 2 | 1 | 4 | 2 | 2 | 2 | **2.40** |

### Why Option B beats Option A (4.45 vs 4.10)
- **Option B directly fulfills the owner's directive** (*"Use python for every development process scripting. I do not like shell scripts."*) — **100% of scripts** (QEMU/QMP, GDB, ESP/disk image, CI, hooks, stats, HIL, fuzz triage, TOML/tree policy lints) are Python, and **zero shell scripts** exist anywhere.
- Simultaneously, Option B preserves Soliton's already-committed ADR-020 / ADR-021 `cargo xtask` contract for the **three strictly Rust-coupled tasks** where Python would be weaker or duplicate compiler work: (1) Cargo profile→feature resolution + `-Zbuild-std`, (2) compiling `manifest.toml` into `#[repr(C)]` `kernel/abi` records, and (3) `syn`-based Rust AST policy lints (`unsafe`, determinism `Env`, per-CPU).
- To prevent F's 40,433-line `xtask` failure mode, **Option B caps `tools/xtask` strictly** (modular, one file per command, hard soft-limit ~3,000 LOC; no QEMU/QMP/image/stats/HIL/hook logic allowed in `xtask`!).

### Binding Engineering Rules for Option B (Ready for ADR-023)
1. **Zero Shell Scripts Policy (CI-gated with negative fixture):** No `*.sh`, `*.bash`, `*.zsh`, or `#!/bin/(ba|z)?sh` files anywhere in the repo; CI workflow YAML uses single-line dispatch to `python3 -I tools/scripts/...` or `cargo xtask ...` only (no multi-line embedded bash logic).
2. **Python 3.12+ Stdlib-First Core (`python3 -I`):** Core development scripts (CI, hooks, QEMU/sync-QMP, image assembly, repo lints) MUST run on system `python3 -I` with **zero third-party dependencies** using stdlib (`tomllib`, `json`, `subprocess`, `pathlib`, `argparse`, `socket`, `struct`, `statistics`, `unittest`).
3. **PEP 723 + `uv` for Optional Dependencies:** Scripts needing `qemu.qmp`, `pyelftools`, `pyserial`, or `scipy`/`matplotlib` declare PEP 723 `# /// script` inline metadata and run via `uv run` — zero `requirements.txt` or repo-wide virtualenv drift.
4. **Static Hygiene & Safety Rules:**
   - `subprocess.run(..., shell=True)` and `os.system(...)` are **forbidden** (enforced by `ruff` `S602`/`S605` + policy lint) — preventing shell scripts from sneaking back inside Python strings!
   - Full PEP 484 type annotations checked by `ty` or `mypy`; formatted/linted by `ruff`.
   - Unit tests (`unittest`/`pytest`) required for non-trivial scripts and every policy lint's negative fixture.
   - **No `asyncio` import in synchronous CLI scripts or agent hooks** (measured +78 ms tax on host).
5. **Clear Rust vs Python Boundary:** If a script spends >500 ms in pure Python CPU loops or needs direct `kernel/abi` struct layout coupling or `syn` AST inspection, move that kernel-adjacent computation into `tools/sim`, `tools/bench`, or thin `tools/xtask` and keep orchestration in Python.

### Reversal Conditions
- **Option B → Option A (retire `xtask`):** If `tools/xtask` grows past ~3,000 LOC or its edit-compile latency measurably slows M0/M1 iteration, move remaining orchestration to `tools/scripts/` and keep Rust strictly for `sim`, `bench`, and a tiny standalone manifest compiler.
- **Python → Rust single-file scripts:** If `cargo -Zscript` (RFC 3424) stabilizes AND achieves <50 ms edit-compile-run with TOML/JSON/subprocess deps, non-GDB/non-QMP scripts may optionally migrate to Rust; GDB extensions remain Python as long as GDB embeds Python.
- **Python → Lua/Lune:** Only if a Lua/Luau runtime reaches 1.0 stability, gains standard Linux distro packaging + native Unix domain sockets + argv subprocess without `/bin/sh`, AND an actual measured Soliton dev script is bottlenecked by Python startup/compute *where moving the hot loop to Rust is impractical*.

---

## 7. Not Verified

- **Uninstalled runtimes not benchmarked locally on this host:** `luajit`, `lune`, `bun`, `deno`, `nu`, `go`, `zig`, `nim`, `janet`, `bb`, `uv`, `ruff`, `ty`, and `qemu-system-x86_64` are not installed on this Arch Linux VM. Their startup times and binary sizes are cited from published 2025–2026 benchmarks/docs (`[DOC]`/`[CLAIM]`), not reproduced on this i7-5500U VM.
- **Real `xtask` incremental rebuild latency with full dependency tree:** Measured 143.8 ms on a zero-dependency crate (`rust_probe`); incremental rebuild times for a realistic `xtask` with `clap` + `serde` + `toml` + `syn` (0.5–3 s `[INFERRED]`) were not measured on this host because `tools/xtask` is currently a zero-dependency stub.
- **Python 3.14 free-threaded (`3.14t`) and JIT builds:** The Arch Linux system Python 3.14.10 runs with GIL enabled (`sys._is_gil_enabled() == True`) and standard computed-gotos (`--with-computed-gotos`), not the free-threaded or experimental JIT build.
- **OpenAI acquisition of Astral (March 2026):** Surfaced in multiple third-party 2026 search snippets (`[CLAIM]`); not verified against an official `astral.sh` press release, and does not affect our recommendation because Soliton's core scripts are stdlib-only and PEP 723 is an open Python standard.
- **Lune Unix domain socket PRs after 2026-11-30:** Verified absent from `@lune/net` official API documentation as of v0.11.2 (2026-11-30); unpublished forks or future PRs not checked.

---

## 8. Sources

### Host & Repository Primary Sources (`[CODE]`)
- Soliton workspace & tool stubs: `/home/dimmus/soliton/Cargo.toml`, `/home/dimmus/soliton/AGENTS.md`, `/home/dimmus/soliton/tools/README.md`, `/home/dimmus/soliton/tools/{xtask,sim,bench}/src/main.rs`
- Soliton dossier & ADRs: `/home/dimmus/soliton/docs/research/{00-methodology,01-asterinas,04-theseus,05-dragonos,06-f-decisions,16-config-language}.md`, `/home/dimmus/soliton/docs/plan/18-decisions.md` (ADR-020, ADR-021, ADR-022)
- Host benchmark instrument: `/var/tmp/os-research/bench-scripting/{bench_driver.py,probe.py,probe.lua,rust_probe/}`

### External Documentation & 2026 Ecosystem Sources (`[DOC]` / `[CLAIM]`)
- Python 3.14 What's New (official docs): https://docs.python.org/3/whatsnew/3.14.html
- Astral blog on Python 3.14 tail-call interpreter: https://astral.sh/blog/python-3.14
- CPython JIT & 3.14 status discussion: https://discuss.python.org/t/news-faster-cpython-jit-and-3-14/85326
- `uv` Running Scripts & PEP 723 Inline Script Metadata: https://docs.astral.sh/uv/guides/scripts
- Astral `uv` and `ty` PEP 723 integration: https://astral.sh/blog/uv-ty-integration
- Lua versions & Lua 5.5 release: https://www.lua.org/versions.html ; https://www.phoronix.com/news/Lua-5.5-Released ; https://github.com/lua/lua/releases
- Lune (Luau runtime) repository, v0.11.2 releases & `@lune/net` API reference: https://github.com/lune-org/lune ; https://github.com/lune-org/lune/releases ; https://lune-org.github.io/docs/api-reference/net ; https://github.com/lune-org/lune/issues/208
- Rust RFC 3424 (`cargo-script`) & 2026 Project Goal: https://rust-lang.github.io/rfcs/3424-cargo-script.html ; https://goals.rust-lang.org/2026/cargo-script.html ; https://github.com/rust-lang/rust/issues/152254
- QEMU `qemu.qmp` asyncio library & Python requirements: https://qemu.readthedocs.io/projects/python-qemu-qmp/en/latest ; https://gitlab.com/qemu-project/python-qemu-qmp ; https://www.qemu.org/docs/master/about/build-platforms.html
- Linux kernel `scripts/gdb` Python debugging docs: https://docs.kernel.org/process/debugging/gdb-kernel-debugging.html ; https://docs.kernel.org/process/changes.html
- GDB Pretty-Printer Python API docs: https://www.zeuthen.desy.de/unix/unixguide/infohtml/gdb/Writing-a-Pretty_002dPrinter.html
- Bun 1.3 & Bun 1.4 (Aug 2026 Rust rewrite): https://bun.com/blog/bun-v1.3 ; https://bun.com/blog/bun-v1.4
- Nushell 0.114 / 0.117 (Nov 2026) & Road to 1.0: https://www.nushell.sh/blog/2026-11-09-nushell_v0_117_0.html ; https://github.com/nushell/nushell/issues/18297
- Interpreter startup times & Babashka/Janet comparisons: https://github.com/MaxGyver83/interpreter-startup-times ; https://news.ycombinator.com/item?id=33909241 ; https://news.ycombinator.com/item?id=48374896
