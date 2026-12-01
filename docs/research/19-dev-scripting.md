# 19 — Development scripting: Python, Lua, or something faster?

| | |
|---|---|
| Status | v1 (2026-12-01); decision in [`../plan/18-decisions.md`](../plan/18-decisions.md) ADR-025 |
| Question | the owner stated and asked (2026-12-01): "Use python for every development process scripting. I do not like shell scripts. Concider lua usage if it's faster and more applicable for our purposes. May be you know some other scripting language that is faster." |
| Method | a 2026 ecosystem and stdlib audit (full notes: [`19-notes-dev-scripting.md`](19-notes-dev-scripting.md)) plus **two independent host measurements** on the Soliton development machine — [`19-bench/`](19-bench/) in-tree and the survey's own probe — because no published benchmark compares Python 3.14, Lua 5.5, Perl 5.44 and compiled Rust on OS-dev scripting tasks |
| Instrument | [`19-bench/`](19-bench/) — `cargo run --release --bin driver -- 3` reproduces §1 |

---

## 1. The measurement

Host: Intel Core i7-5500U @ 2.40 GHz (4 vCPUs, Soliton development VM, Arch Linux),
`rustc 1.100.0`, `Python 3.14.10`, `Lua 5.5.1`, `Perl 5.44.0`, `GNU gdb 18.1`. Best median
of three rounds (ms) from [`19-bench/`](19-bench/), correctness-gated on bit-identical
outputs across every runtime before timing:

| Workload | `rust-bin` | `lua 5.5` | `perl 5.44` | `python 3.14` | Notes |
|---|---:|---:|---:|---:|---|
| **Startup (`noop`, bare)** | **0.79** | **0.88** | 19.02 | 15.21 (`-S`: 10.08) | Lua starts 17× faster than bare Python |
| **Startup (`workloads.py` imports / `cargo run` warm)** | 36.75 (`cargo run` warm) | — | — | 52.42 (`json`, `subprocess`, `tomllib`, `pathlib`) | Bare `python3 -I` (15–16 ms) beats warm `cargo run` (25–37 ms) |
| **Subprocess (50× `/usr/bin/true`)** | **27.11** | 84.24 (`/bin/sh`!) | 62.19 | **78.82** (`posix_spawn`) | **Python beats Lua** (~0.5 ms vs 1.67 ms/spawn) because Lua's `os.execute` forks `/bin/sh -c` every time |
| **TSV stats (50k rows, stdlib)** | **8.04** | 53.63 | 77.02 | 103.87 (~51 ms net) | Rust is 13× faster than Python and 6.7× faster than Lua |
| **JSONL stats (20k objects, stdlib)** | **16.59** | *n/a* | 1,280.92 | **132.05** (~80 ms net) | Lua 5.5 stdlib has no JSON parser |
| **Repo TOML walk (37 files, 100 tables)** | **2.68** | *n/a* | *n/a* | **74.36** (~22 ms net) | Lua 5.5 stdlib has no directory walk and no TOML parser |

**Cross-check from the survey's independent probe** (`19-notes-dev-scripting.md` §3.2):
bare `python3 -I` **16.27 ms** vs `cargo xtask` warm on Soliton's 31-crate workspace
**24.82 ms**; sync stdlib (`argparse, json, pathlib, subprocess, tomllib`) **46.36 ms**;
**importing `asyncio` alone adds +78 ms** (`94.02 ms` total); a 1-line edit to a zero-dep
Rust crate costs **143.8 ms** edit-compile-run (realistic `xtask` with `clap`/`serde`/`syn`
is 0.5–3 s `[INFERRED]`); `gdb 18.1` batch + embedded Python **154.9 ms** (verified built
with `--with-python=/usr` embedding Python 3.14.10 and **no Lua** `[CODE]`).

---

## 2. Why Lua, LuaJIT, Lune and faster alternatives lose

**Bare Lua 5.5 (PUC-Rio, Dec 2025):**
* Starts in **0.88–1.07 ms** and beats Python on pure-interpreter loops (3.7× in the survey
  probe), but its global namespace `_G` audit (`19-notes` §3.3) confirms **zero** argv-safe
  subprocess API, directory walker, `stat`, JSON, TOML, Unix/TCP sockets, HTTP, `argparse`,
  or test runner.
* Worst of all, `io.popen` and `os.execute` literally pass strings to **`/bin/sh -c`**
  (verified empirically: `io.popen("echo $0")` returns `sh`). Using Lua for OS build/QEMU
  scripts violates the owner's "no shell scripts" rule *and* runs slower than Python on
  subprocess bursts (84.2 ms vs 78.8 ms for 50 spawns).

**LuaJIT 2.1:** permanently frozen at Lua 5.1 semantics, bus factor ≈ 1, identical stdlib
vacuum requiring fragile C/FFI bindings, not packaged on the host, zero GDB support.

**Lune (Luau + Rust batteries, v0.11.2, Nov 30, 2026):** fixes `@lune/process` (argv-safe),
`@lune/fs`, and `@lune/serde` (TOML + JSON), but fails three hard OS-dev checks:
1. **`@lune/net` has no Unix domain sockets or UDP** `[DOC lune-org.github.io/docs/api-reference/net]` — directly blocking QEMU's standard QMP Unix socket.
2. **Pre-1.0 churn and bus factor ≈ 1** (`0.11.0` broke `handle.stop()` → `handle:stop()`),
   Roblox-centric ecosystem, absent from standard Linux distro packages.
3. **Zero GDB integration.**

**Faster alternatives surveyed (`19-notes` §4.3):**
* **Pure Rust everywhere (`cargo -Zscript`, RFC 3424):** still unstable on Rust 1.100
  `[DOC goals.rust-lang.org/2026/cargo-script.html]`; edit-compile tax on every tweak;
  cannot run inside GDB; F's 40,433-line single-file `xtask` proved monolith bloat **and
  still leaked 7 `.sh` hook scripts** because nobody compiles Rust for a 20-line hook
  `[CODE 06-f-decisions.md]`.
* **Bun 1.4 / Deno 2.x (TypeScript):** ~5–8 ms startup `[CLAIM]`, argv `Bun.spawn`, TOML/JSON,
  but ~90–100 MB third runtime, zero GDB/QEMU/ELF/serial ecosystem, forces a third language.
* **Nushell 0.117 (Nov 2026):** still pre-1.0 with breaking syntax changes (`type` reserved
  in 0.117), zero GDB/QMP ecosystem, weaker AI-agent reliability.
* **Go / Zig / Nim / Janet / Babashka / Rhai / Rune / Starlark / Perl:** each adds a
  toolchain or lacks OS-dev libraries; **none extends GDB** (GNU GDB and LLDB both embed
  Python), so picking any of them forces maintaining **three** languages (Rust + Python for
  GDB + alternative) instead of **two** (Rust + Python).

**The shell-script swamp observed in the dossier `[CODE]`:** Asterinas carries **198 `.sh`
files (9,046 LOC)**, DragonOS **9,540 LOC `.sh`** (including a 38 KB `run-qemu.sh`),
Theseus 16 `.sh`, and even F leaked 7 `.sh` hooks. Preventing this requires both a
batteries-included scripting language *and* an automated ban on `.sh` files.

---

## 3. Why Python 3 + thin Rust is the fastest *total* workflow

1. **Where speed actually matters (CPU loops: simulator sweeps, benchmark harnesses, ELF/AST
   walks):** compiled Rust is **27× faster than Python and 7× faster than Lua**, and Soliton
   already has `tools/sim`, `tools/bench`, and `tools/xtask`.
2. **Where scripting actually runs (QEMU/KVM + QMP 0.5–60 s, GDB 155 ms+, disk/ESP assembly
   0.1–2 s, CI/HIL seconds–hours, hooks 20–45 ms):** Python's 15–46 ms startup is noise,
   its **0 ms edit-run cycle** speeds up solo + AI-agent iteration dramatically, and its
   stdlib (`tomllib`, `json`, `subprocess`, `socket`, `struct`, `pathlib`, `statistics`,
   `unittest`) matches ADR-022 (TOML + JSON) with **zero dependencies**.
3. **One GDB/QEMU/HIL/stats language:** GDB embeds Python 3.14 natively; QEMU ships the
   official `qemu.qmp` Python library; `pyelftools`, `pyserial`, and `scipy` sit one PEP 723
   `# /// script` header (`uv run`) away without virtualenv drift.

---

## 4. Criteria scores (ADR-025 options)

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Weighted |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **B. Python 3 for ALL dev scripting (`tools/scripts/` + hooks + GDB) + thin Rust (`xtask` ≤ ~3k LOC, `sim`, `bench`); ZERO `.sh`** | 4 | 5 | 5 | 4 | 5 | 4 | 5 | **4.45** |
| A. Python for everything + Rust only for `sim`/`bench`/ABI-compiler | 3 | 5 | 5 | 4 | 4 | 4 | 5 | 4.10 |
| E. Pure Rust everywhere (`cargo xtask` + `cargo -Zscript`) | 5 | 2 | 3 | 5 | 4 | 3 | 3 | 3.90 |
| D. Bun/TypeScript + Rust `xtask` | 4 | 3 | 2 | 4 | 3 | 2 | 2 | 3.20 |
| C2. Lune (Luau) + Rust `xtask` | 3 | 3 | 2 | 4 | 2 | 2 | 2 | 2.85 |
| F. Nushell + Rust `xtask` | 3 | 2 | 2 | 3 | 2 | 2 | 2 | 2.45 |
| C1. Bare Lua 5.5 / LuaJIT + Rust `xtask` | 2 | 2 | 1 | 4 | 2 | 2 | 2 | 2.40 |

**Division of labour (ADR-025):**
* **Python (`tools/scripts/`, `python3 -I`, stdlib-first + PEP 723/`uv` for optional deps):**
  QEMU/KVM + QMP runner & `wedge-probe`, GDB pretty-printers (`tools/scripts/gdb/`),
  UEFI ESP/disk/ISO image assembly, CI/tier driver & agent hooks, non-AST repo lints (TOML
  manifests, no-shell-scripts, dir-size, claims freshness), benchmark orchestration & stats
  tables, fuzz corpus triage, bare-metal HIL (`pyserial`/PDU).
* **Thin Rust (`tools/xtask`, capped ~3k LOC, modular; plus `tools/sim`, `tools/bench`):**
  Cargo profile→feature resolution + `-Zbuild-std`, `manifest.toml` → `#[repr(C)]` `sol-abi`
  compiler, `syn`-based Rust AST policy lints (`unsafe`, `Env` determinism, per-CPU), and
  all CPU-heavy simulation/benchmark workloads.
* **Hard rules:** zero `.sh`/`.bash` files anywhere (CI lint + negative fixture);
  `shell=True` and `os.system` forbidden by `ruff` (`S602`/`S605`) + policy lint; **no
  `asyncio` in synchronous hooks or fast CLI scripts** (measured +78 ms); PEP 484 types
  checked by `ty`/`mypy`, formatted by `ruff`.

---

## 5. Not verified

* Runtimes not installed on this host (`luajit`, `lune`, `bun`, `deno`, `nu`, `go`, `zig`,
  `nim`, `janet`, `bb`, `uv`, `ruff`, `ty`) were evaluated from 2025–2026 docs/benchmarks,
  not measured locally.
* Incremental rebuild cost of a real multi-dep `xtask` (`clap`+`serde`+`toml`+`syn`) is
  inferred (0.5–3 s) from the zero-dep 144 ms measurement.
* Python 3.14 free-threaded/JIT builds were not benchmarked (host ships standard GIL
  computed-gotos 3.14.10).

## 6. Sources

* In-tree benchmark instrument: [`19-bench/`](19-bench/).
* Full survey notes, `_G` audit, and 2026 citations: [`19-notes-dev-scripting.md`](19-notes-dev-scripting.md).
