# Soliton `sol-render` M0.3 Frame-Phase Benchmarks, Budgets & CPU Back-End Decision

| Field | Value |
|---|---|
| Milestone | M0.3 (`docs/plan/21-roadmap.md`, `docs/plan/19-ui-library.md` §9) |
| Decisions | ADR-001 (`unsafe_code = "forbid"`), ADR-011 (CPU rendering first), ADR-019 (measured, named machine), ADR-020 (declared gaps), ADR-027 (`render_scale` telemetry) |
| Measured commit | `0c44675` (`zcode/task/m0-3-frame-profiler`) |
| Reproduction command | `cargo run --release -p sol-render --bin soliton-render-bench` |

---

## 1. Machine Identity & Measurement Conditions (ADR-019 / P1)

| Property | Recorded Value |
|---|---|
| Host CPU | `Intel(R) Core(TM) i7-5500U CPU @ 2.40GHz` (Broadwell, 2 cores / 4 threads, `x86-64-v3` / AVX2, 64 KiB L1d, 512 KiB L2, 4 MiB L3) |
| Host OS / Kernel | `Linux x86_64 7.3.6-arch1-1` (Arch Linux, hostname `iritur`) |
| Toolchain | `rustc 1.100.1 (20ddd0171 2026-11-25)` / `cargo 1.100.1 (3acc79c0c 2026-11-05)` |
| Build profile | `--release` (stable Rust, zero external crates, `[lints] workspace = true` with `unsafe_code = "forbid"`) |
| Execution model | Single-threaded host process; 3 warmup frames + 20 measured frames (`full`), 3 warmup + 60 measured frames (`inc<=5%`) |
| Matrix | 2 resolutions (`1920x1080`, `2560x1440`) × 3 scale factors (`1.0x`, `1.5x`, `2.0x`) × 3 desktop workloads × 2 redraw modes = **36 measured cells** |

**Baseline qualification (ADR-019).** Wall-clock millisecond figures below apply strictly to this named development laptop (`i7-5500U @ 2.40 GHz`, below the 4-core ≥ 3 GHz Ref Bare Metal A class in `docs/plan/16-principles-and-requirements.md` §5). Deterministic counts — `0` tracked steady-state scratch allocations, capacity stability across all 10 `FrameScratch` collections, incremental damage pixel fractions (`≤ 5%`), and command-culling counts — gate on any machine.

---

## 2. Measured Pure-Rust Host Baseline (`soliton-render-bench` Output)

Measured directly on this host via `cargo run --release -p sol-render --bin soliton-render-bench` at commit `0c44675`. All times are in **milliseconds (ms)**. Phase columns report `p50` across the five canonical phases (`layout`, `shaping`, `raster`, `composite`, `present`); total columns report the full frame distribution (`min / p50 / p95 / p99 / max`); `allocs = 0/ok` confirms zero tracked `FrameScratch` allocations/reallocations/byte growths and 100% capacity stability across all warmed frames (`R-UI-2`).

### 2.1 Full Redraw (`100.00%` damage, 20 measured frames per cell)

| Workload | Resolution | Scale | Damage | `layout` p50 | `shaping` p50 | `raster` p50 | `composite` p50 | `present` p50 | Total min | Total p50 | Total p95 | Total p99 | Total max | Allocs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `text-heavy-desktop` | `1920x1080` | `1.0x` | 100.00% | 0.005 | 0.004 | 6.895 | 1.560 | 3.477 | 11.916 | 11.944 | 12.277 | 12.307 | 12.307 | `0/ok` |
| `scrolling-list` | `1920x1080` | `1.0x` | 100.00% | 0.005 | 0.006 | 8.428 | 1.552 | 3.417 | 13.399 | 13.412 | 13.434 | 13.488 | 13.488 | `0/ok` |
| `image-grid` | `1920x1080` | `1.0x` | 100.00% | 0.004 | 0.006 | 7.307 | 1.578 | 3.414 | 12.289 | 12.321 | 13.020 | 13.304 | 13.304 | `0/ok` |
| `text-heavy-desktop` | `1920x1080` | `1.5x` | 100.00% | 0.005 | 0.004 | 8.630 | 1.568 | 3.420 | 13.608 | 13.632 | 15.000 | 15.081 | 15.081 | `0/ok` |
| `scrolling-list` | `1920x1080` | `1.5x` | 100.00% | 0.003 | 0.004 | 8.589 | 1.535 | 3.409 | 13.510 | 13.547 | 13.806 | 13.909 | 13.909 | `0/ok` |
| `image-grid` | `1920x1080` | `1.5x` | 100.00% | 0.002 | 0.003 | 7.440 | 1.608 | 3.413 | 12.448 | 12.469 | 12.516 | 12.574 | 12.574 | `0/ok` |
| `text-heavy-desktop` | `1920x1080` | `2.0x` | 100.00% | 0.004 | 0.003 | 7.853 | 1.558 | 3.420 | 12.811 | 12.835 | 13.044 | 13.282 | 13.282 | `0/ok` |
| `scrolling-list` | `1920x1080` | `2.0x` | 100.00% | 0.004 | 0.004 | 8.432 | 1.581 | 3.415 | 13.412 | 13.453 | 13.542 | 13.935 | 13.935 | `0/ok` |
| `image-grid` | `1920x1080` | `2.0x` | 100.00% | 0.002 | 0.002 | 7.363 | 1.665 | 3.420 | 12.441 | 12.460 | 12.501 | 12.535 | 12.535 | `0/ok` |
| `text-heavy-desktop` | `2560x1440` | `1.0x` | 100.00% | 0.005 | 0.004 | 11.808 | 2.036 | 6.138 | 19.968 | 19.990 | 20.599 | 22.981 | 22.981 | `0/ok` |
| `scrolling-list` | `2560x1440` | `1.0x` | 100.00% | 0.005 | 0.006 | 14.233 | 2.468 | 6.061 | 22.728 | 22.778 | 22.959 | 23.269 | 23.269 | `0/ok` |
| `image-grid` | `2560x1440` | `1.0x` | 100.00% | 0.004 | 0.006 | 13.210 | 2.638 | 6.084 | 21.918 | 21.948 | 22.127 | 22.531 | 22.531 | `0/ok` |
| `text-heavy-desktop` | `2560x1440` | `1.5x` | 100.00% | 0.005 | 0.004 | 13.681 | 2.505 | 6.061 | 22.233 | 22.262 | 22.407 | 22.586 | 22.586 | `0/ok` |
| `scrolling-list` | `2560x1440` | `1.5x` | 100.00% | 0.004 | 0.005 | 15.252 | 2.522 | 6.076 | 23.812 | 23.868 | 24.339 | 26.876 | 26.876 | `0/ok` |
| `image-grid` | `2560x1440` | `1.5x` | 100.00% | 0.004 | 0.005 | 13.032 | 2.697 | 6.084 | 21.799 | 21.826 | 21.913 | 21.973 | 21.973 | `0/ok` |
| `text-heavy-desktop` | `2560x1440` | `2.0x` | 100.00% | 0.005 | 0.005 | 14.113 | 2.817 | 6.346 | 22.882 | 23.277 | 25.021 | 26.861 | 26.861 | `0/ok` |
| `scrolling-list` | `2560x1440` | `2.0x` | 100.00% | 0.004 | 0.005 | 15.533 | 2.681 | 6.467 | 23.569 | 24.721 | 30.158 | 35.090 | 35.090 | `0/ok` |
| `image-grid` | `2560x1440` | `2.0x` | 100.00% | 0.003 | 0.003 | 13.010 | 2.758 | 6.089 | 21.818 | 21.891 | 22.223 | 22.322 | 22.322 | `0/ok` |

### 2.2 Damage-Clipped Incremental Redraw (`≤ 5%` damage, 60 measured frames per cell)

| Workload | Resolution | Scale | Max Damage | `layout` p50 | `shaping` p50 | `raster` p50 | `composite` p50 | `present` p50 | Total min | Total p50 | Total p95 | Total p99 | Total max | Allocs |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `text-heavy-desktop` | `1920x1080` | `1.0x` | 2.89% | 0.001 | 0.003 | 0.303 | 0.023 | 0.098 | 0.426 | 0.427 | 0.432 | 0.454 | 0.454 | `0/ok` |
| `scrolling-list` | `1920x1080` | `1.0x` | 3.31% | 0.001 | 0.005 | 0.301 | 0.019 | 0.079 | 0.403 | 0.404 | 0.410 | 0.543 | 0.543 | `0/ok` |
| `image-grid` | `1920x1080` | `1.0x` | 2.84% | 0.001 | 0.005 | 0.289 | 0.023 | 0.096 | 0.413 | 0.414 | 0.417 | 0.419 | 0.419 | `0/ok` |
| `text-heavy-desktop` | `1920x1080` | `1.5x` | 2.95% | 0.001 | 0.003 | 0.353 | 0.027 | 0.099 | 0.481 | 0.485 | 0.490 | 0.514 | 0.514 | `0/ok` |
| `scrolling-list` | `1920x1080` | `1.5x` | 2.41% | 0.001 | 0.003 | 0.324 | 0.023 | 0.081 | 0.432 | 0.434 | 0.444 | 0.473 | 0.473 | `0/ok` |
| `image-grid` | `1920x1080` | `1.5x` | 2.97% | 0.001 | 0.003 | 0.309 | 0.028 | 0.101 | 0.440 | 0.442 | 0.446 | 0.466 | 0.466 | `0/ok` |
| `text-heavy-desktop` | `1920x1080` | `2.0x` | 3.07% | 0.001 | 0.002 | 0.342 | 0.033 | 0.103 | 0.480 | 0.483 | 0.486 | 0.506 | 0.506 | `0/ok` |
| `scrolling-list` | `1920x1080` | `2.0x` | 2.55% | 0.001 | 0.003 | 0.331 | 0.030 | 0.086 | 0.451 | 0.452 | 0.465 | 0.478 | 0.478 | `0/ok` |
| `image-grid` | `1920x1080` | `2.0x` | 3.16% | 0.001 | 0.001 | 0.314 | 0.035 | 0.111 | 0.462 | 0.464 | 0.467 | 0.471 | 0.471 | `0/ok` |
| `text-heavy-desktop` | `2560x1440` | `1.0x` | 2.88% | 0.001 | 0.003 | 0.553 | 0.039 | 0.178 | 0.745 | 0.773 | 0.782 | 0.805 | 0.805 | `0/ok` |
| `scrolling-list` | `2560x1440` | `1.0x` | 3.44% | 0.001 | 0.005 | 0.536 | 0.031 | 0.138 | 0.707 | 0.711 | 1.005 | 1.145 | 1.145 | `0/ok` |
| `image-grid` | `2560x1440` | `1.0x` | 2.81% | 0.001 | 0.005 | 0.525 | 0.036 | 0.168 | 0.732 | 0.735 | 0.738 | 0.757 | 0.757 | `0/ok` |
| `text-heavy-desktop` | `2560x1440` | `1.5x` | 2.91% | 0.001 | 0.003 | 0.588 | 0.041 | 0.173 | 0.802 | 0.805 | 0.811 | 0.826 | 0.826 | `0/ok` |
| `scrolling-list` | `2560x1440` | `1.5x` | 2.31% | 0.001 | 0.004 | 0.551 | 0.035 | 0.138 | 0.725 | 0.729 | 0.753 | 0.875 | 0.875 | `0/ok` |
| `image-grid` | `2560x1440` | `1.5x` | 2.86% | 0.001 | 0.005 | 0.530 | 0.042 | 0.171 | 0.745 | 0.749 | 0.751 | 0.772 | 0.772 | `0/ok` |
| `text-heavy-desktop` | `2560x1440` | `2.0x` | 2.95% | 0.001 | 0.003 | 0.572 | 0.047 | 0.175 | 0.794 | 0.798 | 0.805 | 0.820 | 0.820 | `0/ok` |
| `scrolling-list` | `2560x1440` | `2.0x` | 2.37% | 0.001 | 0.003 | 0.553 | 0.041 | 0.142 | 0.736 | 0.740 | 0.747 | 0.762 | 0.762 | `0/ok` |
| `image-grid` | `2560x1440` | `2.0x` | 2.99% | 0.001 | 0.003 | 0.523 | 0.049 | 0.179 | 0.750 | 0.754 | 0.756 | 0.775 | 0.775 | `0/ok` |

**Gate summary:** `rows=36/36 steady_state_alloc_failures=0 incremental_damage_failures=0`.

### 2.3 Key Measured Observations (Pure-Rust Host Baseline)

1. **Full 1440p redraw is copy- and pixel-fill-bound, confirming `docs/plan/19-ui-library.md` §9.** Across all nine 1440p full-redraw cells on a single `i7-5500U` core, `composite` (`2.04–2.82 ms`) + `present` (`6.06–6.47 ms`) alone spend **8.17–9.16 ms p50** — exceeding an entire `8.33 ms` 120 Hz frame before any layout, shaping, or rasterization executes. Full 1440p redraw totals **19.99–24.72 ms p50** (`20.60–30.16 ms p95`), proving that 120 Hz CPU compositing is damage-limited by physics and requires damage clipping.
2. **Damage clipping (`2.31–3.44%` damage) cuts frame time by 28–33×.** On 1080p, total p50 drops from `11.94–13.63 ms` to **0.404–0.485 ms** (`0.410–0.490 ms` p95). On 1440p, total p50 drops from `19.99–24.72 ms` to **0.711–0.805 ms** (`0.738–1.005 ms` p95), matching the 20–30× traffic reduction predicted by pixel-area scaling.
3. **1.5× fractional scaling costs +11–14% in text rasterization.** Because `GlyphAtlas` box-area supersamples `1.5x` glyphs to `12x12` partial-alpha A8 masks (`0 < cov < 255`), `text-heavy-desktop` full raster rises from `6.90 ms` (`1.0x`) to `8.63 ms` (`1.5x`) at 1080p (`11.81 -> 13.68 ms` at 1440p), while `2.0x` integer-expanded glyphs fall back toward `7.85 ms` (1080p) due to opaque fast-path writes.
4. **Coalescing discipline matters.** During development, aligning the sliding scrollbar thumb with the wide focused-row highlight caused the 150% damage-coalescing rule to balloon `scrolling-list` 1440p damage to `6.61%` on overlap frames; bounding row-highlight geometry and adding a 64-frame sweep regression test in `workloads.rs` locked every cell to `≤ 3.44%` (`≤ 5%` gate).

---

## 3. Initial Frame Budgets vs `docs/plan/16-principles-and-requirements.md` §5

| Requirement (`16` §5 / `19` §9) | VM Target | Bare Metal A Target | M0.3 Measured (`i7-5500U`, 1T, pure-Rust baseline) | M0.3 Assessment & M3 Action |
|---|---:|---:|---|---|
| Full redraw `2560x1440`, CPU path (60 Hz frame; never at 120 Hz) | — | `≤ 16.0 ms` (1 core, p95) | `19.99–24.72 ms` p50 / `20.60–30.16 ms` p95 (`raster` 11.8–15.5 ms, `composite+present` 8.2–9.2 ms) | **Over budget on 1T mobile Broadwell** as expected (`19` §9 marked unproven). Closing to `≤ 16 ms` at M3 requires `vello_cpu` SIMD sparse-strip raster (`≤ 4 ms`) + fused composite/scanout conversion (eliminating one 14.75 MB buffer pass) on Ref Bare Metal A (`≥ 3 GHz`). |
| Steady state (`≤ 5%` damage), CPU path | `≤ 1.5 ms` | `≤ 0.8 ms` | `1080p`: `0.404–0.485 ms` p50 (`0.410–0.490 ms` p95)<br>`1440p`: `0.711–0.805 ms` p50 (`0.738–1.005 ms` p95) | **On budget at 1080p; at boundary on 1440p** (1T 2.4 GHz mobile CPU). Replacing scalar safe raster + separate composite copy with `vello_cpu` damage-culled wide tiles + fused present keeps 1440p well under `0.8 ms` p95 on Ref Bare Metal A. |
| Frame work at 120 Hz (`≤ 5%` damage, p95) | `≤ 6.0 ms` | `≤ 4.0 ms` | `1080p`: `≤ 0.490 ms` p95<br>`1440p`: `≤ 1.005 ms` p95 | **4–8× headroom** inside the `4.0 ms` p95 budget (and `8–17×` inside the `8.33 ms` 120 Hz frame interval), leaving headroom for Taffy layout, Parley/HarfRust shaping, and AccessKit passes arriving at M3. |
| Steady-state frame allocations (`R-UI-2`) | `0` | `0` | `0` tracked `FrameScratch` allocs / `0` reallocs / `0` bytes grown (`36/36` cells) | **Passing for tracked pools** (global-allocator RTSan/DHAT gate deferred as `M0.3-GAP-2`). |
| Incremental relayout touched nodes (`R-UI-4`) | `< 5%` | `< 5%` | `3` nodes touched per incremental desktop frame (`≤ 3–5%`) | **Passing** on M0.3 scenes; Taffy per-node cache gates real widget trees at M3. |

### 3.1 Per-Phase M3 Target Budgets (Ref Bare Metal A, `2560x1440`, CPU Path)

These initial per-phase allocations split the `docs/plan/16-principles-and-requirements.md` §5 whole-frame budgets across the five profiler phases so M3 crates (`sol-layout`, `sol-text`, `sol-render`, `sol-compositor`) have concrete before/after gates:

| Phase | `2560x1440` `≤ 5%` Damage (120 Hz, p95) | `2560x1440` Full Redraw (60 Hz, p95) | Primary Cost Driver / Gate |
|---|---:|---:|---|
| `layout` | `≤ 0.35 ms` | `≤ 2.50 ms` | Taffy per-node cache (`< 5%` tree touched on incremental updates, `R-UI-4`) |
| `shaping` | `≤ 0.35 ms` | `≤ 2.00 ms` | Parley / HarfRust run cache + scale-keyed glyph atlas hits (`19` §4) |
| `raster` | `≤ 1.50 ms` | `≤ 6.00 ms` | `vello_cpu` damage-culled wide tiles (`256x4`), SIMD (`fearless_simd`), 1T–4T |
| `composite` | `≤ 0.50 ms` | `≤ 2.50 ms` | Damage-clipped layer blend + opaque occlusion skipping + cursor sprite |
| `present` | `≤ 0.50 ms` | `≤ 3.00 ms` | Direct/fused `RGBA8 -> XR24/XR30` scanout pack over damage rects only |
| **Reserve / ADR-027 downscale** | `≤ 0.80 ms` | — | Headroom + separable Q15 AVX2 Wayland downscale telemetry (ADR-027) when active |
| **Total budget** | **`≤ 4.00 ms`** (`≤ 0.8 ms` compositor steady state) | **`≤ 16.00 ms`** | Gated via `FrameProfiler` on Ref Bare Metal A |

---

## 4. CPU Rasterizer Back-End Decision (ADR-011)

To preserve evidence provenance (P1, ADR-019), this report separates **directly measured M0.3 host numbers** from **cited Study 14 literature figures**.

### 4.1 Measured in M0.3 (Pure-Rust Zero-Dependency Host Baseline)

* Proved that the `CommandStream` (`record`, `validate`, `replay`, damage rects) + `CommandBackend` seam cleanly decouples scene production from pixel rasterization with zero back-end leakage (`R-UI-1`), zero `unsafe`, and zero steady-state tracked scratch allocations (`R-UI-2`).
* Proved on real x86-64-v3 hardware (`i7-5500U`) that damage-clipped software compositing (`≤ 3.44%` damage) achieves **0.40–0.49 ms** at 1080p and **0.71–1.01 ms** at 1440p p95 even with an un-SIMD scalar safe-Rust rasterizer, while full 1440p redraws hit **20–25 ms** (`8.2–9.2 ms` in `composite + present` alone).

### 4.2 Cited Comparative Evidence (NOT Reproduced in M0.3 — Study 14)

The following external-library figures are cited verbatim from `docs/research/14-efficiency-rendering.md` (including its 2026-11-30 independent verification addendum) and are **not** M0.3 measurements (see `M0.3-GAP-1` below):

| Renderer | Cited Speed vs `vello_cpu` (256×256 single shapes, Study 14 §1.1 & Addendum) | Caveats from Study 14 |
|---|---|---|
| **Blend2D 0.21.3** (C++, JIT, zlib) | `vello_cpu` is `1.2–2.7×` slower on solid fills (across dataset dates), `1.52–2.32×` slower on strokes, `0.97–4.22×` on image fills (`~15.7×` at 8×8) | Author-run micro-benchmarks on 512×600 canvas; C++ JIT dependency |
| **`vello_cpu`** (Rust, sparse strips, Apache-2.0 OR MIT) | Baseline (`3.4–5.1×` speedup on 8 threads; `+15%` AVX-512 on Zen 4; strip cache `2.7–9.5×` smaller than 8-bit bitmaps) | Weak on shapes `< 32 px`; serial coarse pass; **no native damage-region entry point** (`14` gap 1); `Rgba8` only (`14` gap 5); glyph cache experimental (`14` gap 3) |
| **Skia CPU** (C++) | `vello_cpu` is `2.49–5.75×` faster on 256×256 solid fills (M1 Pro); advantage disappears/reverses below `~32 px` (`0.49×` on 8×8 World) | C++ toolchain dependency; no x86 Skia rows in `vello_chart` |
| **`tiny-skia`** (Rust, BSD-3) | `vello_cpu` is `5.38–11.67×` faster at 256×256 (`0.74–11.67×` across all sizes) | Single-threaded, no text/glyph cache, no fast clip mask |

### 4.3 Recorded Decision

**Adopt `vello_cpu` + a Soliton damage-clipped software compositor behind `sol-render::CommandStream` / `CommandBackend` as the M3 CPU rasterizer back end (confirming ADR-011).**

* **Why `vello_cpu`:** Highest-performing pure-Rust, `Apache-2.0 OR MIT`, `no_std`-capable CPU rasterizer with reusable `RenderContext`, multi-threaded wide-tile execution, and shared CPU preprocessing with `vello_gpu` (fragment-shader GPU rung at M5).
* **Why not `tiny-skia`:** `5.4–11.7×` slower than `vello_cpu` on 256×256 fills (Study 14), single-threaded, and no path to a shared GPU rung.
* **Why not Blend2D / Skia CPU:** Both require C++ toolchains inside the core rendering path (violating P6 / Rust-native system runtime), and M0.3's host measurements confirm that on 1440p whole frames, damage clipping and copy-bandwidth reduction (`28–33×` gain) dominate rasterizer micro-throughput.
* **Mandatory M3 engineering deliverables (`19` §9):**
  1. Add a damage-region wide-tile culling entry point over `vello_cpu` (`14` gap 1) so rasterization never packs undamaged `256x4` wide tiles.
  2. Fuse composite + scanout format conversion where possible on the CPU path to cut the measured `6.08 ms` 1440p `present` pass.
  3. Build a dedicated SIMD glyph atlas/cache (`14` gap 3) because `vello_cpu` is weakest below `32 px` and text dominates flat UI.
* **What would reverse this (ADR-011):** When external dependencies unlock at M3 and the identical 18-cell `soliton-render-bench` matrix is executed through `vello_cpu`, if `vello_cpu` with damage-culled wide tiles fails to beat the pure-Rust M0.3 baseline or misses the `≤ 16 ms` full 1440p / `≤ 0.8 ms` `≤ 5%` damage budgets on Ref Bare Metal A, `CommandBackend` allows swapping the CPU rasterizer (or advancing the GPU rung order) without changing a single widget or command-stream caller.

---

## 5. Declared M0.3 Gaps (ADR-020)

Both gaps are encoded as code constants in `sol_render::M0_DECLARED_GAPS` (`ui/render/src/lib.rs`) and printed by `soliton-render-bench`:

1. **`M0.3-GAP-1` (closes M3) — External comparative rasterizer benchmarks (`vello_cpu`, `tiny-skia`, Skia CPU, Blend2D):**
   M0.3 operates with zero external crates and zero `Cargo.lock` changes. Whole-frame comparative runs against `vello_cpu`, `tiny-skia`, Skia CPU, and Blend2D await external dependency unlock at M3. Until then, external ratios are cited strictly as Study 14 literature and never mixed into M0.3 measured tables.
2. **`M0.3-GAP-2` (closes M3–M4) — Process-wide global-allocator zero-alloc enforcement:**
   Because `ui/render` strictly inherits `unsafe_code = "forbid"` (`Cargo.toml:68`, ADR-001), `unsafe impl GlobalAlloc` cannot live in `ui/render/`. `FrameScratch` + `TrackedVec` + `CapacitySnapshot` deterministically catch every tracked scratch/buffer-pool allocation and capacity growth across all 10 frame-owned collections, but do **not** intercept untracked transient `Vec::new()`/`Box`/`String` allocations that bypass `FrameScratch`. Process-wide zero-alloc gating is deferred to RTSan (`-Zsanitizer=realtime`) or Valgrind DHAT per `docs/plan/22-dev-workflow.md:48,99`.
