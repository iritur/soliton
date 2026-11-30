> **Soliton research dossier — study 14 of 15.** Prepared 2026-11-30 by an automated researcher from primary sources; evidence classes are defined in [00-methodology.md](00-methodology.md) §3.3. Nothing was built or run, and no published number was reproduced. The rasteriser figures are author-run measurements on single shapes; §2's budgets are arithmetic with stated assumptions; §5 lists what has no measurement at all. Independent verification: [verify/14-efficiency-rendering.md](verify/14-efficiency-rendering.md); any corrections are recorded in the addendum at the end of this file.

# Efficiency of rendering and UI execution — techniques, evidence, realizations (Soliton study E3, 2026-11-30)

> Status: COMPLETE (first pass, 2026-11-30). Sections marked "(pending)" would mean "not
> researched"; none remain. "No evidence found" means the area was searched and nothing
> measurable exists in the sources reached — those are listed in §5.

Tag legend: [PAPER url] peer-reviewed or archival paper · [DOC url] vendor/project documentation ·
[CODE path:symbol @commit] read from a clone · [CLAIM url] statement without independent evidence ·
[INFERRED] derived here by arithmetic or reasoning, no direct measurement.

## 0. Scope and method

**Question.** Which techniques for rendering and UI execution are known to work with measured
evidence, which realizations exist, and where is there a known solution without a good Rust
realization — for an OS whose CPU rendering path must be excellent (VMs, long-absent GPU
acceleration) and whose owner's directive is maximum efficiency.

**Method.** (1) Primary documents fetched with WebFetch: Linebender's blog index and twelve
monthly posts (tmil-14 … tmil-25) plus the `fearless_simd` AVX-512 post; two of Raph Levien's
posts; the ETH thesis behind Vello CPU (retrieved in full as text); Android's hardware-acceleration
guide; Microsoft's DXGI 1.2 page; one Igalia engineering post (WPE/WebKit Skia compositor damage);
three issue trackers (Silicon Forest, Ladybird) and libjpeg-turbo's page. (2) Read-only clones under
`/var/tmp/os-research/repos/e3-*` (`git clone --filter=blob:none`), read with `git show`, `git grep`,
`grep`, `sed -n`, `wc` — including the JSON data set behind the Vello benchmark chart; nothing was
built or executed. (3) Source reading of the candidate crates to confirm a mechanism really exists
(tile size, thread split, caches, damage tracker) — recorded as `[CODE path:symbol @commit]`.
(4) Arithmetic done here is tagged `[INFERRED]`. WebSearch was rate-limited for most of the session
(two of four queries returned results), so findings lean on primary documents. No GitHub REST API
call was used. No number below is a measurement made for this study.

**Source classes used.** `[PAPER]` peer-reviewed/archival (includes the MSc thesis, which has the
most complete published methodology of any source here); `[DOC]` project/vendor documentation;
`[CODE]` read in a clone at the recorded commit; `[CLAIM]` statement without independent evidence
(this includes *every* renderer benchmark in §1.1 — they are author-run; the raw data of the main
table is published, but nobody independent has reproduced it); `[INFERRED]` arithmetic or reasoning
from this study.

**Evidence quality — read this before using any number.** The single most important limitation of
this whole report: there is **no independent, reproducible comparison of Vello CPU, Skia's CPU
rasterizer, Blend2D and tiny-skia on desktop-sized scenes**. The best data set
(§1.1.1) is author-run, uses a micro-benchmark harness (single shapes ≤ 256×256), does not
record library versions for most renderers, and changed its own baseline between runs. Numbers
for *whole frames* (layout + raster + composite of a real desktop) do not exist in public form
for any of the candidate stacks.

**Repository snapshots (read with git/rg/Read only).**

| Clone | Commit | Date |
|---|---|---|
| `/var/tmp/os-research/repos/e3-vello` (vello_cpu, vello_gpu, vello_common, research/) | `d0edd37df5a675007a75d3d23409d3d6f7ca2259` | 2026-11-30 |
| `/var/tmp/os-research/repos/e3-vello_chart` (benchmark data behind laurenzv.github.io/vello_chart) | `86a746a647a51825628878bbefa54e0f7687fab9` | 2026-11-24 |
| `/var/tmp/os-research/repos/e3-tiny-skia` | `5d4754777746eef0828be166896eaf482c49f8f2` | 2026-08-20 |
| `/var/tmp/os-research/repos/e3-parley` | `2f36b1d8478384fe763f1a783d1cbe67c10d5ae4` | 2026-11-30 |
| `/var/tmp/os-research/repos/e3-taffy` | `d0ab9cf7344d702d2d24774d31e5237bde989c14` | 2026-11-30 |
| `/var/tmp/os-research/repos/e3-resvg` | `e627252fd9378872e71ec69b0dd1511d2200e744` | 2026-11-29 |
| `/var/tmp/os-research/repos/e3-image` | `e70e9fe5073f4b298a33b72993847241a8eaaca6` | 2026-11-11 |
| `/var/tmp/os-research/repos/e3-harfrust` | `dc7f47c5ddffa3e3e2de003640254f75c384eaf7` | 2026-11-29 |
| `/var/tmp/os-research/repos/e3-rustybuzz` | `9faca967408677f17bc15366dbdc3d2b683d1489` | 2026-07-26 |
| `/var/tmp/os-research/repos/e3-cosmic-text` | `b07cb90a872cb9fec7fea1c72d734f81907fe3ad` | 2026-10-27 |
| `/var/tmp/os-research/repos/e3-skia-fonts` (sparse: skrifa, read-fonts, font-types, write-fonts) | `5026800714d07231937d92eb4cceabf06e05d74e` | 2026-11-26 |
| pre-existing `/var/tmp/os-research/repos/b3-xilem` | `0c1a6e022dc0f0ce870e8bfcca988d94dec3849e` | 2026-11-30 |
| pre-existing `/var/tmp/os-research/repos/b3-wgpu` | `7d6a6fce9993b6df8b9a5a329e2f7b2b776f9704` | 2026-11-29 |

Clones that failed (the repository names did not resolve over HTTPS; not retried, see §5):
`linebender/fontique`, `linebender/skrifa` (the crate lives in `google/fonts` — obtained by a
sparse clone as `e3-skia-fonts` @ `5026800714d07231937d92eb4cceabf06e05d74e`), `RazrFalcon/fontdue-rs`,
`17cupsofcoffee/fontdue`, `ab-g/ab-glyph`, `RazrFalcon/swash`.

**Landscape note that changes the brief.** The brief says "Vello (GPU and hybrid) and vello_cpu".
At the cloned HEAD the repository has three renderers: `vello_cpu` ("the most mature choice when
predictable CPU rendering, software rendering, or support for devices without a suitable GPU is
required"), `vello_gpu` ("preprocesses paths on the CPU and uses the GPU for rasterization and
compositing … without requiring compute shaders"; this is the former "Vello Hybrid"), and the
original compute-shader `vello` crate, now kept under `research/` as "an experimental
implementation for compute-capable GPUs". The README states "Vello CPU is currently overall more
mature" [CODE e3-vello:README.md, ARCHITECTURE.md @d0edd37]. So "Vello for GPU" now means
`vello_gpu`, a fragment-shader renderer for which this study found **no published benchmark**;
all published GPU numbers are for the compute renderer's ancestor (§1.1.5).

## 1. Technique catalogue

### 1.1 Published performance of the candidate renderers

#### 1.1.1 The only renderer-vs-renderer table that includes Vello CPU: the vello_chart data set

**Source.** `LaurenzV/vello_chart`, data files `data/x86/2026-11-24.json` and
`data/arm/2026-11-24.json` [CODE `data/*/2026-11-24.json`, `app.js:updateChart`
@86a746a6]. The Linebender status post introduces it as a fork of the **Blend2D benchmark
harness** and summarises: Blend2D wins overall; "vello-cpu takes second place in many of the
benchmarks, often beating other mature renderers such as Skia and Cairo"; results "only
preliminary" [CLAIM https://linebender.org/blog/tmil-20/].

**Methodology as far as the data records it.** Canvas 512×600, format `prgb32`; one shape of
side 8, 16, 32, 64, 128 or 256 px drawn per render call; `quantity: 0`, `repeat: 1`; metric
`rcpms` = render calls per millisecond; composite op `SrcOver`; styles Solid / Linear / Radial /
Conic / Pattern; tests FillRectA, FillRectU, FillRectRot, FillRoundU, FillRoundRot,
FillTriangle, FillPoly{NZ,EO}i{10,20,40}, Fill{Butterfly,Fish,Dragon,World}, Stroke{RectA,
RectU,RectRot,RoundU,RoundRot,Triangle,Poly{10,20,40},Butterfly,Fish,Dragon,World}.
`time per call [µs] = 1000 / rcpms` [INFERRED from app.js, which plots exactly `1000 / rcpms`].
x86 data: Windows, Intel Core i9-14900K. ARM data: macOS, Apple M1 Pro.

**x86, i9-14900K, Windows, shape 256×256, SrcOver, Solid, single-threaded, µs per call**

| Test | Blend2D 0.21.3 | Vello CPU | tiny-skia | AGG | Cairo 1.18.2 | raqote |
|---|---|---|---|---|---|---|
| FillRectA (axis-aligned rect) | 10.7 | 16.6 | 162 | 186 | 23.1 | 91.7 |
| FillRoundRot | 27.3 | 31.4 | 250 | 377 | 125 | 221 |
| FillPolyNZi20 (20-vertex polygon) | 46.3 | 59.9 | 332 | 255 | 320 | 226 |
| FillFish (complex path) | 139 | 146 | 725 | 455 | 1129 | 437 |
| FillWorld (complex path) | 79.4 | 108 | 465 | 248 | 671 | 238 |
| StrokePoly10 | 29.3 | 48.1 | 332 | 138 | 279 | 146 |
| StrokeFish (complex stroke) | 446 | 690 | 1555 | 962 | 2179 | 1329 |

**x86, same, 8 threads**

| Test | Blend2D 8T | Vello CPU 8T | Vello CPU ST→8T speed-up |
|---|---|---|---|
| FillRectA | 3.92 | 7.09 | 2.3× |
| FillRoundRot | 8.70 | 9.01 | 3.5× |
| FillPolyNZi20 | 13.9 | 15.3 | 3.9× |
| FillFish | 40.7 | 40.5 | 3.6× |
| FillWorld | 22.4 | 27.2 | 4.0× |
| StrokePoly10 | 8.70 | 13.4 | 3.6× |
| StrokeFish | 114 | 130 | 5.3× |

**ARM, Apple M1 Pro, macOS, shape 256×256, SrcOver, Solid, single-threaded, µs per call**

| Test | Blend2D 0.21.3 | Vello CPU | Skia | tiny-skia | AGG | Cairo 1.18.6 | raqote | JUCE 8.0.8 |
|---|---|---|---|---|---|---|---|---|
| FillRectA | 9.71 | 7.94 | 36.5 | 132.5 | 35.5 | 19.1 | 38.9 | 117 |
| FillRoundRot | 20.4 | 19.9 | 74.6 | 214 | 122.5 | 81.3 | 164 | 140 |
| FillPolyNZi20 | 30.4 | 39.8 | 148 | 311 | 132.5 | 216 | 157 | 83.3 |
| FillFish | 84.0 | 90.1 | 450 | 613 | 263 | 870 | 288 | 197 |
| FillWorld | 49.5 | 67.1 | 287 | 389 | 138 | 459 | 149 | 103 |
| StrokePoly10 | 18.2 | 28.2 | 144 | 313 | 80.6 | 183 | 103 | 47.2 |
| StrokeFish | 265 | 419 | 1176 | 1302 | 621 | 1580 | 826 | 397 |

Source class for all three tables: **[CLAIM]** (author-run; data and harness family public;
not independently reproduced).

**Derived statements [INFERRED from the tables above]**

- Vello CPU single-threaded is within **1.05–1.65× of Blend2D** on x86 for solid fills/strokes at
  256 px, and 0.82–1.58× on M1 Pro. Blend2D is the reference for "Skia-class" CPU rasterization
  performance (Blend2D's own site claims a large lead over Skia — [CLAIM
  https://blend2d.com/performance.html], not verified, see §5).
- Vello CPU is **2.3×–9.8× faster than tiny-skia** on x86 and **3.1×–16.7×** on M1 Pro for the
  same shapes. Tiny-skia is *not* in the same class; it should not be Soliton's CPU fallback.
- On M1 Pro Vello CPU is **2.8×–5.1× faster than Skia's CPU rasterizer** on these shapes. This
  is the only public number pitting the two against each other, and it is from the Vello author's
  harness, so treat the magnitude as indicative and the sign as probably right (it agrees with the
  Blend2D/Skia ordering Blend2D publishes).
- Threading scales **2.3× (pure fill) to 5.3× (stroke)** at 8 threads on a 14900K, i.e. the
  geometry-heavy work parallelizes well and the pixel-fill work is memory-bound.
- Solid-rect pixel throughput at 256×256 on the 14900K: Blend2D 6.1 Gpx/s, Vello CPU 4.0 Gpx/s
  single-threaded; 16.7 / 9.2 Gpx/s at 8 threads. Scaling in Vello CPU ST FillRectA
  (0.41, 0.55, 1.05, 2.24, 5.38, 16.6 µs for 8→256 px) shows cost approaching linear in pixel
  count only at the larger sizes (last step ×3.08 time for ×4 pixels) — a 256×256 target is
  L2-resident, a full frame is not.

**What these numbers do not show (author's caveats plus this study's)**

- Micro-benchmark, not a scene: one shape at a time, ≤ 256×256, no clipping, layers, images,
  text or blend modes beyond SrcOver. Nothing here measures a desktop frame.
- The x86 data set has **no Skia and no JUCE run**; Skia is only compared on M1 Pro.
- Versions of Vello CPU, tiny-skia, AGG, Skia and raqote are **not recorded** in the 2026-11-24
  files (only Blend2D 0.21.3, Cairo and JUCE carry a version field).
- **Blend2D's own numbers moved between dataset dates** (FillFish 256 px: 13.1 rcpms on
  2025-09-14 vs 7.20 on 2026-11-24; StrokeFish 4.18 vs 2.24), so the harness or its settings
  changed; compare only within one date.
- Two different operating systems (Windows for x86, macOS for ARM).
- Author-run by the Vello CPU maintainer; no independent reproduction found.

#### 1.1.2 The thesis behind the data set: Stampfl (ETH Zürich, 2025-10-10)

*High-performance 2D graphics rendering on the CPU using sparse strips* [PAPER
https://ethz.ch/content/dam/ethz/special-interest/infk/inst-pls/plf-dam/documents/StudentProjects/MasterTheses/2025-Laurenz-Thesis.pdf]
(advisors R. Jung, R. Levien). Methodology (§5.1–5.2): Blend2D benchmark suite, to which the
author added C bindings for vello-cpu, tiny-skia and raqote; 512×600 pixmap; every render call
randomises colour/opacity/position "to prevent caching"; the harness repeats each test **ten
times and takes the best**; all Rust crates compiled with `target-feature=+avx2` on x86; machines
MacBook M1 Pro (8 cores: 6P + 2E, 16 GB) and i9-14900K (8P + 16E, 64 GB), only M1 results printed
(full data = the vello_chart site). Qt6 and CoreGraphics were "excluded … as they turned out to
be very slow in many cases".

**A. Thesis, Apple M1 Pro, single-threaded, 256×256 shape, µs per render call** (thesis prints
"time for 1000 render calls in ms"; the value in ms is numerically µs per call):

| Test (fill unless noted) | Blend2D | vello-cpu | Skia CPU | Cairo | AGG | JUCE | tiny-skia | raqote | vello÷Blend2D | vello÷Skia |
|---|---|---|---|---|---|---|---|---|---|---|
| Solid RectA (pixel-aligned) | 9.17 | 14.0 | 34.8 | 18.6 | 35.0 | 114 | 136 | 35.3 | 1.53 | 0.40 |
| Solid RectU (unaligned) | 10.8 | 14.2 | 50.3 | 21.9 | 113 | 115 | 164 | 146 | 1.31 | 0.28 |
| Solid PolyNZi40 | 53.5 | 68.0 | 275 | 476 | 260 | 150 | 481 | 254 | 1.27 | 0.25 |
| Solid Fish (many small curves) | 84.0 | 100 | 422 | 813 | 263 | 182 | 610 | 271 | 1.19 | 0.24 |
| Solid World (many lines) | 40.3 | 69.9 | 260 | 240 | 80.0 | 53.2 | 221 | 143 | 1.73 | 0.27 |
| Stroke World | 90.9 | 211 | 885 | 1103 | 408 | 220 | 1013 | 719 | 2.32 | 0.24 |
| Stroke Butterfly | 89.3 | 162 | 498 | 299 | 105 | 65.4 | 444 | 162 | 1.81 | 0.33 |
| Linear gradient RectA | 35.2 | 51.8 | 222 | 263 | 289 | 192 | 392 | 117 | 1.47 | 0.23 |
| Pattern NN RectA (image fill) | 11.8 | 49.8 | 100 | 26.7 | — | 138 | 353 | 41.2 | 4.22 | 0.50 |

Ratios computed here. Source class **[CLAIM]** (author-run; harness family public; no independent
reproduction found). The 2026-11-24 M1 re-run reproduces the picture: Solid RectA Blend2D 9.7 /
vello-cpu 7.9 / Skia 36.5 / tiny-skia 132 µs; Solid Fish 84.0 / 90.1 / 450 / 613; Solid World
49.5 / 67.1 / 287 / 389; Stroke Fish 265 / 419 / 1176 / 1302.

**B. Multi-threading** (thesis, M1 Pro, speed-up over own single thread, 256×256): vello-cpu RectA
1.9× (2 workers) → 3.1× (4) → 3.4× (8); PolyNZi40 1.9× → 3.8× → 5.1×; Fish 1.8× → 3.6× → 4.6×;
Linear RectA 1.7× → 3.3× → 4.1×. Blend2D: RectA 2.0× → 3.6× → 4.7×; PolyNZi40 1.8× → 3.2× → 4.4×;
Fish 1.8× → 2.9× → 4.6×; Linear RectA 1.9× → 3.5× → 4.5×. (Blend2D counts its main thread as a
worker; vello-cpu's "NT" means N workers plus a main thread that only dispatches and coarse-rasterises.)

**C. Phase profile** (share of single-thread runtime, 8×8 shape): Fill-Solid-World — strip generation
40.4 %, tile generation 26.1 %, tile sorting 21.5 %, flattening 9.8 %, fine rasterization 2.2 %;
Stroke-Solid-Butterfly — stroke expansion 82.1 %, strip generation 5.8 %, tile generation 4.2 %,
flattening 3.5 %, fine rasterization 3.3 %. For large shapes fine rasterization dominates instead
(vello-cpu Linear RectA: 1.27 µs at 8×8 → 51.8 µs at 256×256).

**D. What the thesis itself names as weaknesses:** small geometry (at 8×8 "more than twice as slow
as Skia and raqote" on World; crossover at 64×64, caused by the fixed 4×4 tile); stroke expansion;
image fills (bounds-checked sampling in safe Rust: "a significant slow down"); gradient LUT build-up
cost for tiny shapes (256/512/1024-entry LUT "inspired by the approach used in Blend2D");
sub-linear thread scaling because coarse rasterization is serial. Two attempted fixes were measured
slower and discarded: coarse rasterization behind a mutex on worker threads, and per-band workers
(strip broadcast overhead, no index to find a band's strip range).

#### 1.1.3 Pipeline facts that explain the numbers (sparse strips) [PAPER thesis §3; CODE e3-vello]

- Stages: stroke expansion in cubic space (kurbo, tolerance 0.25) → flattening (tolerance 0.25 px;
  curves that cannot exceed tolerance become one line; `powf` replaced by a 16-entry table) →
  tile generation (**4×4 px** tiles, one per line crossing a tile, `sort_unstable` by y then x) →
  strip generation (merge adjacent tiles; analytic per-pixel signed coverage as trapezoid area,
  u8) → coarse rasterization (`Fill` and `AlphaFill` commands on **wide tiles of 256×4 px**) →
  fine rasterization (per wide tile into a column-major scratch buffer, then blending) → packing
  (scratch → row-major pixmap, SIMD transpose, "speed up higher than 3x").
  [CODE e3-vello:vello_common/src/tile.rs `Tile::WIDTH = 4`, `Tile::HEIGHT = 4`
  @d0edd37]
- **Cost scales with boundary length, not filled area** — fill gaps between strips are implicit.
  Cache size for the butterfly as strips vs 8-bit coverage bitmap: 256² ≈ 24 KB vs 65 KB; 512² ≈
  50 KB vs 262 KB; 1024² ≈ 105 KB vs 1 MB ("nearly tenfold decrease").
- Clips: a novel per-row segment algorithm; the only expensive case is strip×strip (per-pixel
  opacity product), everything else is a copy or a no-op.
- SIMD through `fearless_simd` with runtime dispatch (`Level::try_detect()`); at thesis time
  NEON/WASM/SSE4.2 at 128 bits; AVX2 at 256 bits was added in late 2025 (tmil-22/23) and HEAD
  defaults to the detected level [CODE e3-vello:vello_cpu/src/render.rs `RenderSettings::default`
  @d0edd37]. Strip generation is limited to 128-bit because each pixel's winding depends on its
  left neighbour; fine rasterization is embarrassingly parallel.
- Two precision pipelines: `RenderMode::OptimizeSpeed` (u8/u16 with a shift-add division by 255)
  is the default and "highly recommended … for real-time rendering"; `OptimizeQuality` is f32
  [CODE e3-vello:vello_cpu/src/render.rs `RasterizerSettings` @d0edd37].
- Threads: default `available_parallelism() − 1` capped at **8** workers (rayon pool,
  crossbeam-channel, ordered-channel); commands are batched by a cost estimate before dispatch
  [CODE e3-vello:vello_cpu/src/render.rs `RenderSettings::default`, vello_cpu/src/dispatch/
  multi_threaded.rs @d0edd37].
- `RenderContext` is reusable and keeps its allocations across frames — the thesis explicitly
  motivates this by GUI rendering at 60 Hz [PAPER thesis §3.1].
- Later optimisations listed without numbers: fast paths bypassing full coarse rasterization,
  rectangle special cases, glyph cache for hinting instances and outline paths (vello#1215),
  "optimized layer blending for src-over", "optimizations for opaque full-tile images", "30 %
  performance improvement in this flower's case with the new overdraw handling" (vello#1327),
  u8/f32 switch (vello#1294), reduced wide-tile command memory (vello#1325)
  [DOC https://linebender.org/blog/tmil-25/, https://linebender.org/blog/tmil-24/].

#### 1.1.4 tiny-skia versus Skia (2022-era, dated)

[CLAIM, methodology in `benches/README.md` @5d475477]: "tiny-skia is 20-100% slower than Skia
on x86-64 and about 100-300% slower on ARM". Environment: Gentoo, AMD Ryzen 7 3700X; Apple M1;
Skia m90; tiny-skia SSE2 (`-Ctarget-cpu=x86-64`) and AVX (`haswell`); cairo 1.16.0; Rust 1.62;
clang 13. The result page (`https://linebender.org/tiny-skia/x86_64.html`) is JavaScript-rendered
and could not be read, so the per-benchmark rows are **not verified**. The vello_chart M1 Pro
table above (Skia 36.5 µs vs tiny-skia 132.5 µs for a 256 px solid rect, 3.6×) is consistent with
the "100–300% slower on ARM" statement. The README also records that Skia's
`SkRasterPipeline` lowp path is "15-30 times slower" when built without clang's vector
extensions, and that tiny-skia deliberately omits Skia's fast clip mask algorithm
[CODE `README.md` @5d475477].

#### 1.1.5 Vello GPU (compute) and Vello Hybrid/GPU (sparse strips)

- piet-gpu (the ancestor of the compute renderer), 2020: canvas 2048×1536; hardware Intel
  i7-7700HQ with Nvidia GTX 1060 and Intel HD 630; dense text scene "paper-1" rendered in
  **7.6 ms on the Intel HD 630** ("60fps is possible with plenty of room to spare"); encoding of
  the tiger scene "about 200µs"; HD 630 "roughly 5x slower" than the GTX 1060; raqote "roughly
  1.5x-2x slower than Cairo". Most numbers were only in graphs linked to a spreadsheet, which
  is not readable now. The author lists the usual GPU-timing caveats himself ("take with a grain
  of salt"). [CLAIM https://raphlinus.github.io/rust/graphics/gpu/2020/06/13/fast-2d-rendering.html]
- "30% performance improvement in this flower's case with the new overdraw handling in Vello CPU
  / Vello Hybrid" (vello#1327, "Eliminated overdraw for opaque image fills") — no hardware, no
  scene file, no methodology. [CLAIM https://linebender.org/blog/tmil-24/]
- Vello Hybrid was described as "roughly beta quality" with "performance work to be done" in
  April 2026 [CLAIM https://linebender.org/blog/tmil-25/]; by HEAD the repository calls the
  production renderer `vello_gpu`, "supports a native WebGL2 backend and a wgpu backend without
  requiring compute shaders", and states "Vello CPU is currently overall more mature"
  [CODE `README.md` @d0edd37d].
- **No published table compares Vello GPU, Vello Hybrid and Vello CPU on the same scene and
  hardware.** Not found in any Linebender status post from 2025-01 to 2026-04 (tmil-13 … tmil-25
  were each fetched; none contains a benchmark table).

#### 1.1.6 Blend2D and Skia's own published numbers

Blend2D publishes per-primitive throughput tables against AGG, Cairo, FreeType, Qt and Skia at
`https://blend2d.com/performance.html` (linked as the description of what each test does by the
vello_chart page). The fetch timed out twice, so **no Blend2D number is recorded here**. Its
benchmark sources are public, which makes its methodology the best-documented of the set, but the
numbers are vendor-run [CLAIM]. Skia publishes no CPU rasterizer performance numbers at all that
this study could find.

#### 1.1.7 What this means for a CPU-first OS

1. The gap between the best pure-Rust CPU renderer and the C++ state of the art has closed to a
   factor of ~1.0–1.6 on single shapes [INFERRED from §1.1.1]; the gap between tiny-skia and
   the state of the art is 2–17×.
2. "Skia-class" on CPU is set by Blend2D, not by Skia: Skia's CPU rasterizer is 3.7–7.9× behind
   Blend2D on these shapes on M1 Pro (36.5/9.71 = 3.8× for FillRectA; 450/84.0 = 5.4× for
   FillFish; 144/18.2 = 7.9× for StrokePoly10) [INFERRED].
3. The measurements stop where the hard part begins: none of them exercises a 2560×1440 target,
   damage, layers, text or images. For those, see §1.2–§1.4 and §2.

### 1.2 CPU rasterization techniques

Papers in this section were **not read**; they are cited through the thesis bibliography (refs
[1]–[3], [15], [16]) and are marked accordingly.

#### 1.2.1 Boundary-cost rasterization: tiles + sparse strips (vs scanline/active-edge and edge-equation)

- **Problem.** Per-pixel coverage of vector paths. Scanline rasterizers (FreeType's smooth
  rasterizer, Cairo, raqote, Blend2D) keep an active-edge list per scanline and emit coverage
  cells for every pixel row the shape spans; supersampling/MSAA multiplies that cost.
- **Mechanism** [PAPER thesis §3–4; CODE e3-vello]. Flatten → bin each line segment into 4×4
  tiles it crosses → sort tiles (y, then x) → merge adjacent tiles into strips and compute
  analytic coverage **only for pixels inside strips** → emit `Fill` (implicit, no per-pixel
  data) and `AlphaFill` (strip) commands onto 256×4 wide tiles → fine-rasterise each wide tile
  independently. Work ∝ boundary length + painted pixels; never ∝ (area × samples).
- **Measured evidence**

| Result | Conditions | Source class |
|---|---|---|
| vello-cpu vs raqote (scanline + 4×4 MSAA, no SIMD, single thread) at 256×256: 1.9–7.0× faster on i9-14900K; 0.8–10.3× on M1 Pro (it *loses* on image fills, 0.83×, and ties on Stroke-Butterfly). At 8×8 on M1 Pro: from 2.8× slower (World) to 3.8× faster (RectA) | Blend2D harness; thesis Figs. 39–49; vello_chart | T/C |
| Inside a small line-heavy shape, 88 % of time is boundary work: strip generation 40.4 %, tile generation 26.1 %, tile sorting 21.5 %; fine rasterization 2.2 % | Fill-Solid-World 8×8, M1 Pro, Instruments | T |
| Strip cache of the butterfly: ~24 KB / 50 KB / 105 KB at 256² / 512² / 1024² vs 65 KB / 262 KB / 1 MB as an 8-bit mask | thesis §3.6.6 | T |
| Packing (column-major wide tile → row-major pixmap) SIMD: "> 3×" speed-up | thesis §3.10.2, no hardware given | T |
| GPU analogue: piet-gpu "paper-1" dense text 2048×1536 in 7.6 ms on Intel HD 630; CPU encoding of tiger ≈ 200 µs | 2020, sort-middle/tile binning/prefix-sum pipeline [CLAIM fast-2d-rendering] | C |

- **Related literature** [PAPER, cited via thesis bibliography, not read]: Li, Hou, Zhou,
  *Efficient GPU Path Rendering Using Scanline Rasterization*, ACM TOG 35(6), 2016,
  doi:10.1145/2980179.2982434 — the thesis says sparse strips "borrows some key ideas from …
  merged boundary fragments"; Ganacim et al., *Massively-parallel vector graphics*, TOG 33(6),
  2014, doi:10.1145/2661229.2661274; Kilgard & Bolz, *GPU-accelerated path rendering*, TOG 31(6),
  2012, doi:10.1145/2366145.2366191 (stencil-then-cover); Nehab, *Converting stroked primitives
  to filled primitives*, TOG 39, 2020 (stroke expansion); Levien, *Flattening quadratic Bézier
  curves* (2019) [DOC https://raphlinus.github.io/graphics/curves/2019/12/23/flatten-quadbez.html].
  The term "path-coherent rasterization" from the brief could **not** be matched to any
  publication; the idea it names is realised as the sparse-strips pipeline (origin: Raph
  Levien's January 2024 design note and the "Potato" hybrid-renderer note, both Google Docs
  linked from [CODE e3-vello:ARCHITECTURE.md] — not fetched, see §5).
- **Realizations.** Vello CPU (`vello_cpu`, Apache-2.0 OR MIT, "most mature" of the Vello
  renderers per README, x86 SSE4.2/AVX2 + NEON + WASM SIMD, multithreaded behind the
  `multithreading` feature); Blend2D (C++, zlib-licensed, JIT pipelines, per-band threading — the
  performance reference, thesis §4.2); raqote (Rust, scanline + MSAA, unmaintained-class
  performance); tiny-skia (Rust port of a Skia subset, scanline analytic AA).
- **Contested.** (1) Small geometry: fixed 4×4 tiles make tiny shapes all-strip; the author names
  it the main weakness and proposes variable-width strips. (2) Strip height 4 makes vertical
  translation of a cached glyph non-trivial (open problem in the thesis' future work). (3) Blend2D
  still leads 1.05–2.3×; its JIT is the stated reason. (4) Serial coarse rasterization limits
  thread scaling (3.4× on 8 cores for plain fills).

#### 1.2.2 Analytic coverage vs multi-sample / supersampled AA

- **Problem.** Anti-aliasing cost and quality.
- **Mechanism.** Analytic: compute exact fractional coverage per pixel from trapezoid areas
  (Vello CPU, Skia, Blend2D, FreeType). MSAA/SSAA: evaluate coverage at N sample points per
  pixel (raqote: 4×4 = 16 samples, thesis §4.1 Fig. 37).
- **Measured evidence.** Only indirect: raqote "computes alpha masks … for all pixels, even the
  ones that are strictly on the inside" and is 4.3–10× slower at 256² (thesis §4.1, §5.3). The
  thesis states MSAA "is usually more expensive" and that 16×16 sampling "is performance-wise
  usually only feasible when using the GPU" [T].
- **Contested.** Analytic coverage conflates coverage with opacity → "conflation artifacts"
  where two shapes share an edge (two 50 %-covered pixels composited give a visible seam;
  thesis §2.9). MSAA keeps sample identity and avoids this. No measurement of the visual cost in
  real UI was found.

#### 1.2.3 SIMD strategy (width, masking, dispatch, precision)

| Result | Conditions | Source class |
|---|---|---|
| AVX-512 gives a "15% end-to-end runtime improvement" over AVX2 in Vello CPU "requiring no code changes" | AMD Zen 4 desktop (no native 512-bit registers) [CLAIM https://linebender.org/blog/fearless-simd-0-6/] | C |
| Early Skylake: any AVX-512 instruction "immediately reduce[s] the frequencies" of all cores — "usually hurts performance more than it helps"; fixed in Ice Lake, absent on AMD; `fearless_simd` enables AVX-512 only on Ice Lake+ Intel | same | C |
| LLVM can emit AVX-512 scatter/gather on Zen 4 that is slower than scalar — "a dramatic performance drop" vs AVX2 (LLVM issue #91370) | same | C |
| "much of the AVX-512 gain comes from new instructions and doubled register counts, not 512-bit width itself" | same | C |
| Strip generation is limited to 128-bit vectors because each pixel's winding depends on its left neighbour; fine rasterization uses 256-bit "by default" with 128/512 "in certain places"; 512-bit risks register pressure | thesis §3.10.2 (pre-AVX2 code) | T |

- **Mechanism.** Write kernels generic over a `Simd` trait; compile per ISA level; select at run
  time (`Level::try_detect()`); `dispatch!` macro; optional cfg switches to drop a level
  (`--cfg=disable_dispatch_avx512`) to cut binary size. Masked lanes are handled by the
  abstraction, not by scalar tails (not verified per-kernel — see §5).
- **Realizations.** `fearless_simd` (Linebender; v1.0 announced 2026-09-22 [DOC
  https://linebender.org/blog/fearless-simd-1-0/]; licence not checked in this session);
  `std::simd` (nightly `portable_simd`); `pulp`; `wide`; direct `core::arch` intrinsics.
- **Contested.** Whether 512-bit is worth carrying for a desktop kernel set at all: +15 % on Zen 4
  with doubled register file; on true 512-bit hardware no number was published. Binary size per
  extra level is the stated cost.

#### 1.2.4 Low-precision pipelines

- u8/u16 arithmetic with a shift-add division by 255 versus f32: "The integer-based pipeline is
  usually faster as it allows processing more pixels at the same time"; chosen as the default
  `RenderMode::OptimizeSpeed`, "highly recommended" for real-time use [T §3.8.4; CODE
  e3-vello:vello_cpu/src/render.rs `RasterizerSettings`]. Separate speed-up not published.
- Skia's analogous lowp `SkRasterPipeline` is "15-30 times slower" if the clang vector extensions
  are not used [CODE e3-tiny-skia:README.md].

#### 1.2.5 Caching encoded scenes and rasterised layers

| Result | Conditions | Source class |
|---|---|---|
| Sparse-strip cache 2.7–9.5× smaller than an 8-bit coverage bitmap (same shape, growing with size) | thesis §3.6.6 | T |
| Android: only display lists of invalidated views are re-recorded; "Views that have not been invalidated can be redrawn simply by re-issuing the previously recorded display list"; changing alpha/rotation needs no invalidation of the target view | Android hardware-accelerated pipeline [DOC https://developer.android.com/develop/ui/views/graphics/hardware-accel] | D |
| Android view layers: "its drawing code does not have to be executed until the view calls invalidate()" — but "hardware layers consume video memory" and should be enabled only for the animation's duration | same | D |
| Reusing one `RenderContext` keeps allocations alive across frames; motivated explicitly by 60 Hz GUI rendering | thesis §3.1; `vello_bench --bench allocations` enforces per-frame allocation limits ("fixed workloads, fallback SIMD, single-threaded") [CODE e3-vello:vello_bench/README.md] | T/D |

- **Realizations in Rust.** Vello CPU: command recorder + reusable context; hinting-instance and
  outline-path glyph cache (`HintCacheConfig`, vello#1215); `vello_common::image_cache`,
  `multi_atlas` [CODE e3-vello]. Xilem/Masonry paint pass: every widget contributes a Vello
  scene fragment stitched in pre-order [CODE b3-xilem:masonry_core/src/doc/pass_system.md
  @0c1a6e02]. **No cross-frame incremental or damage API exists in `vello_cpu`**: grep for
  damage/dirty/partial/invalidat over `vello_cpu/src` and `vello_common/src` returns only
  `derive(PartialEq)` lines; `RenderContext` offers `reset()` and `render*()` only [CODE
  @d0edd37] → gap (§4).
- **Contested.** Layer caches trade memory for time; Flutter's raster cache and Skia picture
  caching were not examined (no measurement found in the time budget — §5).

#### 1.2.6 Glyph rasterisation and caching

- **What is evidenced.** (1) Vello CPU added "First cut at glyph caching – more work is needed"
  (tmil-25) and a cache for hinting instances and outline paths (vello#1215, tmil-21) — no
  numbers. (2) The thesis argues strips make a compact glyph cache but that 4-row strips cannot
  be shifted vertically except by multiples of four [T §6]. (3) Android added `setSubpixelText`
  only in API 28 [DOC] — evidence that subpixel positioning is a late/expensive addition in a
  mature stack, with no number published. (4) Linebender published "JIT bitmap text rendering
  for microcontrollers" (2026-11-07) [DOC https://linebender.org/blog/jit-bitmap-text/] — not read;
  MCU scope.
- **Rust crates.** `skrifa` (google/fonts; outline scaling, no rasteriser of its own — README
  not present in the sparse checkout, statement from the crate's role in Masonry's dependency
  graph [CODE b3-xilem:ARCHITECTURE.md]); `swash` (scaling + rasterisation, used by cosmic-text's
  `SwashCache` [CODE e3-cosmic-text:src/swash.rs:132]); `cosmic-text` `glyph_cache.rs`
  (`CacheKey`, `CacheKeyFlags`); `fontdue`, `zeno`, `ab_glyph` — **not obtained** (clones failed,
  see §0). SDF vs bitmap: Valve's alpha-tested magnification (Green, SIGGRAPH 2007) is the usual
  reference — not fetched here; no speed comparison of SDF vs bitmap cache was found.
- **Honest status: no measured glyph-rasterisation throughput for any of skrifa/swash/fontdue/
  zeno/ab_glyph was found.** This is the largest evidence hole for a text-heavy CPU desktop
  (§5).

#### 1.2.7 How far is the fastest pure-Rust pipeline from "Skia-class"?

Vello CPU is already **ahead of Skia's CPU rasteriser** (2.4–5× on the M1 Pro runs) and **1.05–1.7×
behind Blend2D** on solid fills, 1.6–2.3× on strokes, 1.3–2.2× on gradients, 4.2× on image fills
(§1.1.2). tiny-skia is 3.6–10× behind Skia and Vello. "Skia-class" is therefore the wrong bar:
the state of the art on CPU is Blend2D, and the remaining distance to it is in stroke expansion,
gradient/paint set-up, image sampling and the serial coarse pass — not in fill rasterisation.

### 1.3 Compositing and damage

#### 1.3.1 Damage tracking (what to repaint and re-present)

**Before/after measurements found** (all author-reported; none independently reproduced):

| Result | Conditions | Source class |
|---|---|---|
| Full repaint 290 ms → 37 ms; pointer motion 290 ms → **0.038 ms**; 800×600 client commit 309 ms → 9.7 ms | "Silicon Forest" hobby OS in Rust, Apple M1 **one E-core**, 2560×1600, Smithay Wayland front end + tiny-skia, SHM client buffers, no vsync. Before: a new 16 MB pixmap per frame, a second 16 MB conversion buffer, "4.1 million individual volatile writes" to the framebuffer, every pointer event repainted everything. After: persistent buffers, row-wise `copy_nonoverlapping`, rectangle damage (cursor = old + new rect), damage-region client commits [CLAIM https://github.com/chriskearney/siliconforest/issues/28] | C |
| MotionMark ~100 % → ~123 % when the Skia compositor became default, then "low 130s" (final gain ~+35 %); MotionMark Composition ~100 % → ~125 % with damage → ~152 % with batched painting (+45 %) | WPE WebKit, Skia compositor, **Raspberry Pi 4**, GPU-rendered, 30 FPS caps, dashboard medians; TextureMapper = 100 % baseline [CLAIM https://blogs.igalia.com/nzimmermann/posts/2026-09-21-skia-compositor-damaging/] | C |
| Twelve animated SVG waves, *variable* speed: GPU load plateau ~20 % (old compositor) vs "a few percent" with damage; *constant* speed: 0.8 % vs 0.6 % (marginal) | same; MotionMark itself "barely moves with damage on/off, since most of the frame changes by design" | C |
| Damage first enabled: composition fell from ~148 % to ~64 % (missing whole-draw coverage check); disabled next day, re-enabled fixed three days later "at no cost" | same — a measured warning that bookkeeping can cost more than it saves | C |
| Compositor CPU with constant ~522×112 px damage: 3.2 % (1 animated element), 10.3 % (48), 29.8 % (192); WebContent 0 % | Ladybird, headless, Fedora x86_64, 6 s window [CLAIM https://github.com/LadybirdBrowser/ladybird/issues/15491] | C |
| Android software model redraws every view intersecting the dirty region ("requires execution of a lot of code on every draw pass"); hardware model re-records only invalidated display lists | [DOC developer.android.com hardware-accel] | D |
| DXGI 1.2 flip model: "optimized presentation wherein you specify dirty rectangles and scrolled areas" | [DOC https://learn.microsoft.com/en-us/windows/win32/direct3ddxgi/dxgi-1-2-improvements] | D |

**Design details worth copying** (WPE/Igalia): per-layer damage plus two rectangles per layer per
frame (last and current paint location) so moved/vanished layers damage their old area; **one
damage record per swap-chain buffer** (a buffer can be several frames stale; its record clears
only when it is presented) — the compositor repaints the union of the buffer's record and fresh
damage; non-overlapping rectangles bounded by a 256-px cell grid (one rect per cell, merged
bounding boxes beyond a tunable limit, previously four); each draw is planned as **Skip**,
**SplitByRect** (one draw per damage rect, trimmed, preserving batching) or **ClipToDamage**
(rotated/skewed content — flushes batches, slow path); the canvas is never clipped to a
multi-rect region; full repaint is decided from the actual rects, not their bounding box.

**Representation — bounding box vs rectangles vs tiles.** Evidence found is for rectangle lists
with a grid-bounded count (WPE), rectangles (Silicon Forest, DXGI), and per-element commit
counters + opaque-region occlusion (smithay `OutputDamageTracker` [CODE
b3-smithay:src/backend/renderer/damage/mod.rs @840be4e6]). No published comparison of bounding
box vs rect list vs tile mask was found. [INFERRED] bounding boxes degrade to full repaint as
soon as two distant regions change (a clock in a corner and a cursor); a tile mask of 256-px
cells costs 160 bits for a 2560×1440 output and cannot blow up; see §2 for the bandwidth this
decides. The Ladybird numbers show that once damage is small, **per-element bookkeeping
dominates**, so damage tracking must be paired with display-list reuse.

**Not found:** a published memory-bandwidth measurement for damage tracking in a desktop
compositor; numbers for SerenityOS (clone has `LibWeb/Painting/DisplayList*` and
`CSS/StyleInvalidation`, but no measured effect was located), Android or Flutter.

#### 1.3.2 Retained display lists and layer caching

See §1.2.5. Additional: smithay skips "elements fully occluded by opaque regions as defined by
elements higher in the stack" [CODE b3-smithay]. Skia pictures / Flutter raster cache: mechanism
known, no measurement collected (§5).

#### 1.3.3 Overdraw reduction

- Android rule of thumb: "do not draw more than 2.5 times the number of pixels on screen per
  frame (transparent pixels in a bitmap count!)"; alpha on a view renders into an off-screen
  buffer "which doubles the required fill-rate" [DOC developer.android.com].
- Vello #1327 "Eliminated overdraw for opaque image fills" → "30 % performance improvement in
  this flower's case" [CLAIM tmil-24].
- Arithmetic: every opaque full-screen layer costs one read + one write of the frame (§2).

#### 1.3.4 Hardware overlay and cursor planes

- Raph Levien: hardware overlays (typically 3–4) can remove the compositor's one-frame latency
  on Windows "with jank risk on transitions"; Android schedules overlays at compositor timing
  *for power savings* [CLAIM https://raphlinus.github.io/ui/graphics/gpu/2021/10/22/swapchain-frame-pacing.html].
- **No power or bandwidth measurement for overlay/cursor planes was found.** For a software
  compositor the relevant evidence is the Silicon Forest pointer-motion number (0.038 ms with
  rectangle damage, no hardware plane).

#### 1.3.5 Buffer formats, buffering depth — see §2.

#### 1.3.6 Double vs triple buffering

- Double buffering + blocking vsync "optimize[s] for throughput at the expense of latency"; triple
  buffering gives best-case tear-free latency as rendering gets faster but "wastes power
  (discarded frames, thermal throttling)" and adds jitter of "a uniform distribution of zero to
  one GPU rendering interval"; the author is "not recommending it, especially for mobile/UI"
  [CLAIM swapchain-frame-pacing]. Memory cost: one more full frame (§2).

### 1.4 Text and layout efficiency

#### 1.4.1 Shaping throughput

| Result | Conditions | Source class |
|---|---|---|
| "Recent comparisons show similar performance on common Latin workloads, with HarfRust faster on some workloads and HarfBuzz faster on others; there is no single percentage" | README; comparison harness `harfbuzz/benchmark-harf` (one Google-Benchmark executable, both C APIs linked into one process; `/hb`, `/hr`, `/hb-hr` variants) [CODE e3-harfrust:README.md, HARFBUZZ.md @dc7f47c5] | D |
| "We recommend that all users switch to HarfRust" … "performance isn't that great. We're 1.5-2x slower than harfbuzz" | rustybuzz README (matches HarfBuzz 10.1.0; 2221/2252 shaping tests) [CODE e3-rustybuzz:README.md @9faca967] | D |

No absolute figure (µs per glyph or per paragraph) was found in the time budget. cosmic-text
shapes through HarfRust and keeps a `ShapeRunCache` and per-run `shape_run_cached` [CODE
e3-cosmic-text:src/font/mod.rs:96, src/shape.rs:430, src/shape_run_cache.rs:17 @b07cb90a].

#### 1.4.2 Layout throughput and caching

Taffy README benchmarks (criterion; 2021 MacBook Pro M1 Pro; layout computation only; Yoga 3.2.1
via bindings; Taffy at commit e747f6e) [CODE e3-taffy:README.md @d0ab9cf7] — source class C:

| Case | Nodes | Depth | Yoga | Taffy | Taffy per node [I] |
|---|---|---|---|---|---|
| 'huge nested' | 1,000 / 10,000 / 100,000 | 3 / 4 / 5 | 328 µs / 3.29 ms / 41.7 ms | 250 µs / 2.69 ms / 32.9 ms | 0.25 / 0.27 / 0.33 µs |
| big trees (wide) | 10,000 / 100,000 | 2 | 4.87 ms / 63.3 ms | 4.80 ms / 58.1 ms | 0.48 / 0.58 µs |
| absolutely positioned leaves | 10,000 | 2 | 4.39 ms | 2.79 ms | 0.28 µs |
| deep, auto size | 4,000 / 10,000 / 100,000 | 12 / 14 / 17 | 32.9 ms / 103 ms / 2.35 s | 4.74 ms / 11.9 ms / 164 ms | 1.2 / 1.2 / 1.6 µs |
| 'super deep' | 300 | 100 | did not finish (>9 min) | 367 µs | 1.2 µs |

The README notes "Most popular websites seem to have between 3,000 and 10,000 nodes". [INFERRED]
a *full* relayout of a 10,000-node tree costs 2.7–11.9 ms — 32–143 % of a 120 Hz frame (8.33 ms)
on an M1 Pro performance core — so incremental layout is not optional at that node count.

**Taffy's cache** [CODE e3-taffy:src/tree/cache.rs, src/tree/traits.rs:261, src/compute/mod.rs:333
@d0ab9cf7]: one `Cache` per node holding a single `final_layout_entry` plus `CACHE_SIZE = 9`
measure entries; `CacheKey` packs two non-negative f32 into a u64 with the `RequestedAxis` in the
sign bits; a `CacheMode` (sizing mode, collapsible margins) that invalidates entries when it
changes; recently-used flags with a clock-style eviction cursor; `CacheTree` trait
(`cache_get`/`cache_store`/`cache_clear`); `compute_cached_layout`; a `relayout` benchmark exists
(`benches/benches/relayout.rs`) but **its results are not published** in the README.

**Masonry** (retained side of Xilem): a layout/measurement cache "to avoid relayouts when
constraints haven't changed" (tmil-20) [CODE b3-xilem:masonry_core/src/layout/measurement_cache.rs];
rewrite passes "complete without doing any work, unless pass-dependent invalidation flags are
set" [CODE masonry_core/src/doc/pass_system.md].

**Parley**: internal caching "improving performance significantly" (tmil-21); option to
"quantize vertical layout metrics" (parley#344, tmil-17); line-height optimisation (parley#449,
tmil-23); benchmark suite uses Tango paired benchmarking with `-align-all-functions=6` for
run-to-run consistency [CODE e3-parley:parley_bench/README.md @2f36b1d8]; LRU cache in
`parley_engine` [CODE parley_engine/src/lru_cache.rs]. **No numbers in any post read.**

#### 1.4.3 Is text/layout the dominant cost? — no breakdown published

No frame-time breakdown (layout / shape / raster / composite) exists for the candidate stack or
any Rust UI toolkit that this study could find. What exists: rasteriser-internal phase splits
(§1.2.1), compositor-only CPU in Ladybird (§1.3.1), and one unverified anecdote (GPUI 0.2.2:
"a single spinner re-rendered my whole window at 120 Hz and cost a third of a core", Reddit —
not read). → gap (§4, §5).

### 1.5 Frame scheduling and idle cost

#### 1.5.1 On-demand rendering and event-driven shells

- Masonry runs render passes only when a frame "is requested"; hosts sleep on the event loop
  between requests; keyed widget timers with `RenderRoot::next_timer_deadline()` "to schedule a
  wakeup" and `handle_timers` on a monotonic clock — timers are explicitly recommended over
  frame callbacks for "cursor blinking, tooltip delays, debounce" [CODE
  b3-xilem:masonry_core/src/doc/pass_system.md @0c1a6e02].
- winit's `ControlFlow` defaults to `Wait` ("suspend the thread until another event arrives");
  `WaitUntil(Instant)` is "useful for implementing efficient timers"; but the same documentation
  says "Applications which want to render at the display's native refresh rate should instead use
  [`Poll`] and the VSync functionality of a graphics API to reduce odds of missed frames"
  [CODE b3-winit:winit-core/src/event_loop/mod.rs:549 `ControlFlow` @b1a05346]. On a software
  path with no blocking vsync primitive, following that advice is a busy loop — the opposite of
  the owner's directive. On Wayland, `RedrawRequested` is "aligned with the frame callbacks when
  `pre_present_notify` is used" [CODE b3-winit:winit-core/src/window.rs `request_redraw`].
- **No published idle-CPU or wake-ups-per-second measurement of an existing desktop shell was
  obtained** (search was rate-limited) — see §5.

#### 1.5.2 Frame pacing with a deadline clock and predicted vsync

[CLAIM https://raphlinus.github.io/ui/graphics/gpu/2021/10/22/swapchain-frame-pacing.html] — an
Android systrace (Pixel 6 Pro, 120 Hz): frame 408 — `acquireNextImage` blocks 7 ms, ≈ 2 ms CPU
command-buffer work, GPU 5 ms (1713–1718 ms), SurfaceFlinger latches at 1727 ms, scanout 1737 ms;
input-to-scanout "about 37 ms" where starting the render at 1720 ms would have given "about 17 ms".
Proposal: start each frame at *deadline − (say) 99.99th percentile of render time* ("a jank event
every minute or so"); two mechanisms: fixed-latency objects (Microsoft; max frame latency 1–3) or
adaptive control with future-vsync prediction (`VK_GOOGLE_display_timing`) and past-present
statistics. A consistent 30 Hz timebase looks smoother than mixed 16.6/33.3 ms frames. Control-loop
warning: predicting render time feeds back through DVFS. Measure with photon-level testers,
Perfetto, PresentMon.

#### 1.5.3 Timer coalescing

Mechanism exists in Masonry (keyed timers, one host deadline) [CODE]; Android's frame pacing
library (Swappy) is referenced by Levien. No measurement collected.

#### 1.5.4 Fractional scaling

- Android's hardware pipeline "was built first to support unscaled drawing, with some drawing
  operations degrading quality significantly at higher scale values … implemented as textures
  drawn at scale 1.0, transformed by the GPU"; per-operation fixes arrived in API 17–28 (text
  18, `drawPath` and complex shapes 28) [DOC developer.android.com]. Lesson: scale must be baked
  into rasterisation (path flattening tolerance, glyph size, hairline width), not applied to
  already-rasterised pixels.
- Masonry gained pixel snapping and a layout cache (tmil-20); Vello "exported the scale factor
  for limited use cases (such as single-pixel lines)" (vello#872, tmil-14) [DOC].
- **Cost of per-monitor scale-aware rasterisation: no measurement found.** [INFERRED] every
  cached raster (glyphs, strips, images) is keyed by scale, so mixed-DPI multi-monitor setups
  multiply cache occupancy by the number of distinct scales; layout can stay in logical px.

#### 1.5.5 HDR compositing cost

**No measurement found.** Facts that exist: `vello_cpu::PixelFormat` has a single variant,
`Rgba8` [CODE e3-vello:vello_cpu/src/render.rs:89–93 @d0edd37] — no 10-bit or FP16 target — and
the `OptimizeQuality` f32 pipeline is an internal precision choice, not an HDR output format.
Arithmetic (§2): FP16 doubles frame bytes and scanout bandwidth versus 8/10-bit.

### 1.6 Widget-engine efficiency

- **Retained with dirty flags (Masonry).** Passes: event (pointer/text/access, bubbling to each
  ancestor), rewrite (mutate, tree update, disabled/stashed/focusable/focus, **layout**, scrolls,
  compose, pointer, props), render (paint → Vello scene fragments, accessibility → AccessKit
  tree). "By default, each of these passes completes without doing any work, unless
  pass-dependent invalidation flags are set"; reruns are bounded and overflow "delayed to a later
  frame" [CODE b3-xilem:masonry_core/src/doc/pass_system.md @0c1a6e02]. Tree storage is a
  `tree_arena` with O(1) access to any element [CODE b3-xilem:ARCHITECTURE.md].
- **View diffing (Xilem).** Views are rebuilt and diffed each update to patch the retained tree;
  the team fixed "per-frame potential allocations in multi-child views (Flex, Grid)"
  (xilem#1257, tmil-20) and added virtual scrolling that "loads child widgets only when visible"
  (xilem#882, tmil-15) [DOC]. `masonry/benches/widget_list.rs` exists; results not published in the
  repository.
- **Measured comparisons of retained vs immediate-mode vs view-diffing, or of fine-grained
  reactivity vs tree diffing (Solid, signals) in Rust: none found.** No allocation count for a
  steady-state frame of any Rust widget engine was found either; the only enforced allocation
  budget in the stack is Vello's `allocations` bench for rasterisation, not for the widget tree.
- **Well-argued differences only** [INFERRED from the mechanisms above]: retained + dirty flags
  gives O(changed) work per frame but pays O(tree) for passes that must visit every node
  (accessibility sync, pointer-hover update) unless they are themselves index-driven; view
  diffing costs O(view count) per update for the diff itself; immediate mode costs O(view count ×
  paint) per frame and depends on a display-list cache to avoid re-rasterising.
- **Event routing in large trees:** Masonry dispatches to the hit target and its ancestors only
  (O(depth)), not O(nodes); pointer-hover is a separate pass [CODE]. No measurement.

### 1.7 Images and vector graphics

| Result | Conditions | Source class |
|---|---|---|
| libjpeg-turbo "generally 2-6x as fast as libjpeg" | project front page; SIMD for baseline and progressive encode/decode; faster Huffman routines even without SIMD [CLAIM https://libjpeg-turbo.org/] | C |
| `image` crate decodes JPEG with pure-Rust `zune-jpeg` (+ `jpeg-encoder`) and PNG with the `png` crate; `rayon` on by default; inline `benchmarks` feature is "useful only during development" | [CODE e3-image:Cargo.toml @e70e9fe5] | D |
| resvg declines to compare: "Comparing performance between different SVG rendering libraries is like comparing apples and oranges … as `resvg` is written in Rust and uses [tiny-skia] for rendering - it's pretty fast. There should also still be quite a lot of room for improvement." | [CODE e3-resvg:README.md @e627252f] | D |

- **image-rs vs libjpeg-turbo/libpng decode numbers: not found in the time budget** (§5). The
  structural fact is enough for a decision: the default `image` JPEG path is pure Rust and the
  reference decoder with SIMD (libjpeg-turbo) is a C library; on a CPU-first OS, image decode
  should be off the frame path (worker thread + decoded cache) regardless.
- **resvg** rasterises through tiny-skia, which §1.1 shows to be 3.6–10× slower than Vello CPU
  on path fills; `usvg` is explicitly designed so that "you can easily write your own renderer
  on top of `usvg` using any 2D library of your liking" [CODE e3-resvg:README.md]. [INFERRED]
  a `usvg` → Vello-scene path would give resvg-class SVG at Vello CPU speed; no measurement.
- **Caching of decoded/rasterised assets:** `vello_common::image_cache`, `multi_atlas`
  (`MAX_SHELF_ITEMS = u16::MAX`) [CODE e3-vello:vello_common/src/multi_atlas.rs:22,
  image_cache.rs]; no measurement. Nearest-neighbour image fills are a measured weak spot of
  Vello CPU (4.2× behind Blend2D, thesis §5.3.3: bounds-checked sampling).

## 2. Budget arithmetic

All values below are computed here (**[INFERRED]**); every input is listed with its source. MB =
10⁶ bytes, GB/s = 10⁹ bytes/s. Frame time budget: 16.67 ms at 60 Hz, 8.33 ms at 120 Hz.

**Assumptions**

| # | Assumption | Source |
|---|---|---|
| A1 | Output 2560×1440 = 3,686,400 px (1920×1080 = 2,073,600; 3840×2160 = 8,294,400) | arithmetic |
| A2 | Bytes per pixel: SDR 8-bit (DRM `XR24`/`AR24`, i.e. BGRA/RGBA8888) = 4; 10-bit (`XR30`, RGB10A2) = 4; FP16 (`AB4B`, RGBA16F) = 8 | DRM fourcc layout (standard; not fetched — §5) |
| A3 | Compositing one opaque source region costs one read of the source + one write of the destination; a SrcOver blend adds one read of the destination | definition of the operation |
| A4 | The display controller reads the whole scanout buffer once per refresh, regardless of damage | standard scanout behaviour (no partial-update panel assumed) |
| A5 | Vello CPU solid axis-aligned rect fill, i9-14900K, 256×256 target (L1/L2-resident): 16.56 µs single-thread = **3.95 Gpx/s**; 7.09 µs with 8 workers = **9.24 Gpx/s**. Blend2D 0.21.3: 6.14 / 16.7 Gpx/s | §1.1.1, vello_chart 2026-11-24 (C) — an *upper* bound, see caveat |
| A6 | Large-buffer copy rate on one core ≈ **10 GB/s** (bytes touched) | assumption from general knowledge, not measured here |
| A7 | "Full redraw" = every pixel of the output rewritten once per screenful of content; rows are given for 1 screenful and for 4 screenfuls (wallpaper + window + transient + panel ≈ 4×; Android's rule of thumb is ≤ 2.5×, §1.3.3) | §1.3.3 (D) |
| A8 | "5 % damage" = 184,320 px (≈ 640×288) repainted and recommitted; scanout is unaffected | definition |
| A9 | Vello CPU adds a packing pass (column-major 256×4 scratch → row-major pixmap) after fine rasterization | thesis §3.9 (T) |

**Table 1 — memory per frame buffer (bytes; MiB)**

| Format | B/px | 1920×1080 | 2560×1440 | 3840×2160 | double / triple buffering @1440p |
|---|---|---|---|---|---|
| SDR 8-bit | 4 | 8.29 MB (7.91 MiB) | 14.75 MB (14.06 MiB) | 33.18 MB (31.64 MiB) | 29.5 / 44.2 MB |
| 10-bit | 4 | 8.29 MB | 14.75 MB | 33.18 MB | 29.5 / 44.2 MB |
| FP16 | 8 | 16.59 MB (15.82 MiB) | 29.49 MB (28.13 MiB) | 66.36 MB (63.28 MiB) | 59.0 / 88.5 MB |

A 1920×1080 client window at 8-bit adds 8.29 MB per buffer (16.6 / 24.9 MB double / triple).

**Table 2 — memory traffic per second at 2560×1440**

| Workload | SDR 8-bit / 10-bit, 60 Hz | same, 120 Hz | FP16, 60 Hz | FP16, 120 Hz |
|---|---|---|---|---|
| Scanout read only (A4) | 0.88 GB/s | 1.77 GB/s | 1.77 GB/s | 3.54 GB/s |
| Full redraw, 1 opaque screenful (29.5 MB/frame) | 1.77 GB/s | 3.54 GB/s | 3.54 GB/s | 7.08 GB/s |
| Full redraw, 1 blended screenful (44.2 MB/frame) | 2.65 GB/s | 5.31 GB/s | 5.31 GB/s | 10.6 GB/s |
| Full redraw, 4 opaque screenfuls (118 MB/frame) | 7.08 GB/s | 14.2 GB/s | 14.2 GB/s | 28.3 GB/s |
| Full redraw, 4 screenfuls **+ scanout** | 7.96 GB/s | 15.9 GB/s | 15.9 GB/s | 31.9 GB/s |
| 5 % damage, 1 opaque layer (1.47 MB/frame) | 88 MB/s | 177 MB/s | 177 MB/s | 354 MB/s |
| 5 % damage, 4 layers (5.90 MB/frame) | 354 MB/s | 708 MB/s | 708 MB/s | 1.42 GB/s |
| 5 % damage, 4 layers + scanout | 1.24 GB/s | 2.48 GB/s | 2.48 GB/s | 4.96 GB/s |

Reading: damage tracking cuts **compositing** traffic 20× (1/0.05), but not scanout; at 5 %
damage the scanout read dominates (0.88 GB/s of 1.24 GB/s at 60 Hz, 8-bit). FP16 doubles every
row. A 120 Hz full redraw with 4 screenfuls (14–16 GB/s) is roughly a third of a dual-channel
DDR4-3200 system's theoretical 51 GB/s (figure from general knowledge, not verified) and more
than one core can stream (A6).

**Table 3 — CPU time per frame at 2560×1440**

| Work item | Single thread | 8 workers | Share of 16.67 ms / 8.33 ms frame (single thread) |
|---|---|---|---|
| Vello CPU solid fill, full screen @3.95 / 9.24 Gpx/s (A5) | 0.93 ms | 0.40 ms | 5.6 % / 11.2 % |
| … ×4 screenfuls | 3.73 ms | 1.60 ms | 22 % / 45 % |
| … 5 % damage, 1 layer | 0.047 ms | 0.020 ms | 0.3 % / 0.6 % |
| … 5 % damage, 4 layers | 0.19 ms | 0.080 ms | 1.1 % / 2.2 % |
| Plain copy of the screen (read + write, 29.5 MB @10 GB/s, A6) | 2.95 ms | — (bandwidth-bound) | 18 % / 35 % |
| … ×4 screenfuls | 11.8 ms | — | 71 % / 141 % |
| … 5 % damage | 0.15 ms | — | 0.9 % / 1.8 % |
| Packing pass (A9), full frame (read scratch + write pixmap, 29.5 MB) | 2.95 ms | — | 18 % / 35 % |

Measured anchor points for comparison (not derived): Silicon Forest, one M1 **efficiency** core,
2560×1600, tiny-skia, after all fixes — full repaint 37 ms, 800×600 client commit 9.7 ms, pointer
motion 0.038 ms [C, §1.3.1]; Vello CPU "Fill-Solid-RectA" scales ×3.08 in time for ×4 in pixels
between 128² and 256² on the 14900K [C, §1.1.1], so the cache-resident Gpx/s of A5 will **not**
hold for a 14.75 MB frame — treat Table 3's Vello rows as lower bounds and the copy-rate rows as
the realistic order of magnitude.

**What the arithmetic says**

1. At 120 Hz, a compositor that repaints the whole output on every change spends ≥ 3 ms
   (single core) in pure memory traffic for one screenful and ≥ 12 ms for four — it cannot hold
   the 8.33 ms budget. With 5 % damage the same work is 0.15–0.6 ms.
2. FP16 compositing costs exactly 2× the bandwidth of 8/10-bit; for HDR the cheaper
   representation is 10-bit (same bytes as SDR) unless tone-mapping/blend precision forces FP16.
3. Triple buffering buys latency tolerance for one extra frame (14.75 MB at 1440p, 33 MB at 4K,
   8-bit) — affordable, but Raph Levien's power argument against triple buffering stands for
   battery devices (§1.3.6).
4. Damage granularity decides the win: two bounding boxes (cursor + caret) are trivial; one
   bounding box around cursor and a clock is the whole screen. Rect lists/tile masks are required,
   not optional (§1.3.1).
5. Because the CPU rasterizer's rate falls as targets exceed cache, the first optimisation is
   always "touch fewer pixels" (damage, occlusion, opaque fast paths), the second "touch each
   pixel once" (avoid the scratch→pixmap packing pass on the composite path by keeping the
   compositor's own buffers in wide-tile layout and packing only the damaged region — an
   [INFERRED] design, not something Vello CPU offers today).

## 3. Applicability to Soliton

| Technique | Fits | Why |
|---|---|---|
| Sparse-strips CPU rasterization (Vello CPU) | **yes** | Best-measured pure-Rust renderer; 1.05–1.7× behind Blend2D on fills, ahead of Skia's CPU rasterizer; multithreaded; `no_std`-capable; Apache-2.0 OR MIT. The in-house command-stream trait must be able to carry strips/fills and not force a re-encode per frame. |
| Vello GPU (`vello_gpu`, fragment-shader) as the later GPU path | **with changes** | Same CPU-side preprocessing and `vello_common` data as Vello CPU, so one command stream serves both; but it is "beta quality", and there is **no published benchmark** of it. Budget for measuring before committing; keep the CPU path first-class. |
| Compute-shader Vello (`vello` crate under `research/`) | **no** (for now) | Needs compute-capable GPUs — absent on the hardware Soliton targets first; experimental status. |
| tiny-skia as CPU fallback (incl. via resvg) | **no** | 2.3–10× slower than Vello CPU on fills (§1.1); no text; no threading. |
| Analytic AA with u8/u16 low-precision pipeline | **yes** | Default `OptimizeSpeed` mode; fast; accept conflation seams or add per-shape coverage masking only where it shows (no evidence it shows in flat UI). |
| `fearless_simd` runtime dispatch (SSE4.2 / AVX2 / AVX-512-gated) | **yes** | +15 % end-to-end from AVX-512 on Zen 4 with no code change; gating avoids Skylake downclock; an OS controls its own kernel/CPUID policy, so Soliton can pin the dispatch at boot instead of per-process. |
| Reusable render context + allocation-free steady-state rasterization | **yes** | `RenderContext` reuse; `vello_bench --bench allocations` as the regression gate. Extend the gate to the widget engine, where no allocation budget exists. |
| Sparse-strip / display-list caching of unchanged widgets | **yes** | Android's display-list model and the thesis' strip-cache argument; 2.7–9.5× smaller than bitmap caches; Masonry already emits per-widget Vello scenes. Needs y-shift support (open problem) for glyph reuse. |
| Glyph atlas (A8/R8 bitmap) with subpixel positioning | **with changes** | Standard and necessary, but **no Rust glyph rasterizer has published throughput** (§1.2.6); Vello's own glyph cache is a "first cut". Soliton should route glyph rasterization through the same SIMD kernels as paths and measure. |
| Damage tracking in the compositor (rect lists / tile mask, per-buffer damage records) | **yes** | 20× less compositing traffic at 5 % damage (§2); measured 290→37 ms and 0.038 ms pointer motion on one E-core; the WPE design (Skip / SplitByRect / ClipToDamage, never multi-rect-clip the canvas) is documented. |
| Damage-aware *rasterization* (subset a scene by damage) | **with changes** (build) | `vello_cpu` has no damage API and always packs the whole context; needs a "render only wide tiles intersecting region R into an offset pixmap" entry point (`render_with` offset/clip is a starting point). |
| Hardware overlay / cursor planes | **with changes** | Valuable on real hardware once DRM planes exist; no measurement for power or bandwidth found; the software path must stay fast without it (it is: 0.038 ms). |
| 10-bit / FP16 compositing for HDR and wide gamut | **with changes** (build) | `vello_cpu::PixelFormat` is `Rgba8` only. Need a u16 output path and a colour-management/tone-mapping step in the compositor; bandwidth arithmetic says prefer 10-bit over FP16. |
| Double buffering with deadline pacing | **yes** (triple only when needed) | Latency and power arguments (§1.3.6, §1.5.2). |
| On-demand rendering with a single timer deadline | **yes** | Masonry's `next_timer_deadline` + winit `ControlFlow::Wait`/`WaitUntil`; **do not** follow winit's `Poll` advice on the CPU path — pace on a predicted-vblank clock instead. |
| Per-monitor scale baked into rasterization; layout in logical px | **yes** | Android's history shows the quality cost of post-scaling; caches must be keyed by scale. No measurement exists — measure. |
| Retained widget tree with dirty-flag passes (Masonry-style) | **yes** | O(changed) work per frame; passes are no-ops unless invalidated. Ensure whole-tree passes (accessibility, hover) are index-driven. |
| View diffing on top (Xilem-style) | **with changes** | Convenient API; costs O(views) per update and had per-frame allocations in multi-child views until 2026. Only acceptable with a diff arena that does not allocate in steady state — unmeasured. |
| Immediate-mode / egui-style | **no** | Re-executes all paint each frame; relies on a display-list cache downstream; contrary to the efficiency directive on a CPU path. |
| Taffy with per-node cache + text measurement cache | **yes** | 0.27–1.6 µs/node full layout; cache has 9 measure entries + 1 layout entry per node; a 10k-node *full* relayout is 2.7–11.9 ms, so the cache is mandatory, not optional. |
| HarfRust shaping with run cache | **yes** | Parity with HarfBuzz on Latin; rustybuzz is deprecated and 1.5–2× slower. |
| Worker-thread image decoding with decoded/rasterized asset caches | **yes** | Decode is off the frame path regardless of decoder; nearest-neighbour image fills are a Vello CPU weak spot. |
| `usvg` → Vello scene for SVG | **with changes** (build) | Replaces tiny-skia rasterization (3.6–10× slower) with the system renderer; unmeasured. |
| Pure-Rust SIMD image codecs vs libjpeg-turbo | **undecided** | No decode measurement obtained; libjpeg-turbo claims 2–6× over libjpeg. Benchmark before choosing; C library conflicts with a Rust-only user space only if the OS mandates it. |

## 4. Realization gaps

Ranked by (expected benefit × confidence) ÷ effort. "Benefit" = effect on frame CPU time or
bandwidth at the owner's stated targets; "confidence" = quality of the evidence that the
technique works; "effort" = engineering for one engineer with agents (S ≈ days, M ≈ weeks,
L ≈ months). The first entry is an enabler, not a rendering technique; it is listed first because
every other ranking below it rests on evidence that is thinner than it should be.

| # | Gap | Benefit | Confidence | Effort | Score (qualitative) |
|---|---|---|---|---|---|
| 0 | Whole-stack frame-phase profiler + allocation counter (layout / shape / raster / composite / present) | enables all others | — | S | first |
| 1 | Damage-aware CPU rasterizer and damage-driven software compositor | high | medium-high | M–L | very high |
| 2 | Deadline-based frame scheduler on a predicted-vblank clock | medium (latency + power) | medium | S–M | high |
| 3 | High-throughput SIMD glyph rasterizer with strip/atlas cache and subpixel positioning | high | low-medium | M | high |
| 4 | `usvg` → Vello-scene SVG renderer | medium-low | medium | S–M | medium |
| 5 | 10-bit / FP16 compositing path and HDR tone mapping in the compositor | required feature; bandwidth-neutral vs 8-bit at 10-bit | none measured | M | medium (requirement-driven) |
| 6 | Scale-keyed caches for mixed-DPI multi-monitor | medium | low | S–M | medium |
| 7 | Parallel coarse rasterization in Vello CPU | medium (fill-bound frames) | medium (two attempts failed) | M–L | medium-low |
| 8 | Variable-width strips for small geometry | medium for icon/text-heavy UI | medium | M–L | medium-low |
| 9 | SIMD pure-Rust JPEG/PNG decode at libjpeg-turbo level, or a measurement showing it is unnecessary | low-medium | low | M | low |

**0. Frame-phase profiler.** Nothing in the public record breaks a UI frame of the candidate
stack into layout, shaping, raster, composite and present time, and no Rust widget engine
publishes an allocation count for a steady-state frame. Proposal: a compile-time-instrumented
build of the widget engine, Parley, Taffy and the Vello CPU back end that emits per-frame
`METRIC phase=µs` counters and an allocation delta, plus a scripted desktop workload (idle,
cursor motion, caret blink, window drag, 10k-node relayout, scroll) run on the vmware-class VM
and on real hardware. Gate every later optimisation on this harness before/after, as Vello
already does for rasterisation (`vello_bench --bench allocations`).

**1. Damage-aware rasterizer and compositor.** Evidence: 20× less compositing traffic at 5 %
damage (§2); 290 → 37 ms full repaint and 0.038 ms pointer motion on one efficiency core with a
comparable Rust stack (§1.3.1); WPE's +35–45 % from its compositor with damage and batching, and
its measured −57 % when damage was first enabled wrongly. Realization: `vello_cpu` always
renders and packs the whole `RenderContext`; its only pixel format is `Rgba8`; smithay has a
damage *tracker* but its software path is tiny-skia-based. Proposal: (a) an in-crate API
`render_region(&mut self, region: &Region, pixmap: PixmapMut, offset)` that culls wide tiles
outside the region before fine rasterization and packs only touched wide tiles; (b) in
Soliton's compositor, per-element commit counters and opaque-occlusion skipping as in smithay,
rectangle lists bounded by a 256-px cell grid, **one damage record per scanout buffer** keyed by
buffer age, and a Skip / SplitByRect / ClipToDamage planner; (c) client damage carried on the
surface commit (surface-local and buffer-local damage as in Wayland) expanded to whole wide
tiles; (d) the cursor as a separate small sprite composited last so pointer motion costs two
small rectangles.

**2. Deadline-based frame scheduler.** Evidence: Levien's Android trace (37 ms → 17 ms
input-to-scanout if rendering starts at the right time) and the power argument against triple
buffering; winit's documentation recommends `Poll` for refresh-rate rendering, which is a busy
loop on a CPU path. Proposal: a per-output frame clock fed by the display's vblank timestamps
(page-flip events or a predicted model — refresh period, a few past vsyncs, 99.99th-percentile
render time measured by the profiler of gap 0); `sleep_until(deadline − render_time − margin)`
then render, commit, and present before the target vblank; all animations read one frame
timestamp so they advance on a consistent timebase; widget timers coalesce onto the same
deadline (Masonry already exposes `next_timer_deadline`); zero wake-ups when nothing is
animating.

**3. SIMD glyph rasterizer.** Evidence for the *need* is structural (text dominates flat UI;
every glyph is a small path; Vello CPU is weakest on small geometry; its own glyph cache is a
"first cut"; no Rust rasterizer publishes throughput). Proposal: rasterise glyph outlines with
the same flatten → tile → strip kernels as paths (shared code, same `fearless_simd` dispatch),
cache the result keyed by (font, glyph, size, hinting instance, x-subpixel phase, scale factor),
and composite through the existing `AlphaFill` command so glyph blits reuse the fine-rasterizer
instead of a separate atlas blender; add vertical placement by storing strips relative to the
glyph origin and re-binning rows on insertion (the thesis' open y-shift problem), or, simpler,
rasterise to an A8 atlas tile with an AVX2 pack kernel and accept 4 phase slots per glyph.
Validate with the profiler; fall back to the atlas-only design if strip placement costs more.

**4. `usvg` → Vello.** Evidence: resvg rasterises with tiny-skia, measured 3.6–10× slower than
Vello CPU on fills; `usvg` is documented as renderer-agnostic. Proposal: a converter from
`usvg`'s resolved tree to the in-house command stream (paths, gradients with LUT, clip paths,
images via `vello_common::image_cache`), snapshot-tested against resvg's reference PNGs.

**5. HDR / wide gamut compositing.** No measurement exists for HDR compositing cost on CPU;
the arithmetic (§2) says 10-bit costs the same bandwidth as 8-bit and FP16 twice as much.
Proposal: a u16 internal path in the compositor (Vello's u8/u16 pipeline already exists for
fine rasterization), a `PixelFormat::Rgba1010102`/`Rgba16F` output, colour-space tags per
surface and per output, tone mapping only for surfaces that exceed the output's luminance
range, SDR mastered at a reference nit level scaled by the output's HDR headroom.

**6. Scale-keyed caches.** Proposal: every raster cache (glyphs, strips, images, icons) keyed by
exact device scale; layout and widget state in logical px so a window moving between monitors
re-rasterises but does not re-lay-out; integer and common fractional scales pre-warmed.

**7. Parallel coarse rasterization.** Evidence: serial coarse pass caps Vello CPU at 3.4× on 8
cores for fills; two attempted fixes were slower. Proposal: bin strips to wide-tile rows on the
producing worker, and give each consumer thread an index (row → strip range) so bands can be
coarse-rasterised without scanning — the thesis names exactly this index as future work.

**8. Variable-width strips.** Proposal: store each tile's horizontal line extent and compute
winding only for covered pixel columns; cost is that strip width is no longer a multiple of four
in the SIMD code.

**9. Image decode.** Proposal: benchmark `image`'s `zune-jpeg`/`png` against libjpeg-turbo and
libpng on target hardware first; only if the gap matters for wallpaper/icon/thumbnail loads
invest in SIMD decoders. Decoding never belongs on the frame thread either way.

## 5. Not verified

1. **No number in this report was reproduced.** Every timing is author-reported; the Blend2D
   harness fork used for vello_chart is not published alongside the data (the thesis cites
   `LaurenzV/vello_cpu_c`, `tiny_skia_c`, `raqote_c` binding repos — not read).
2. **Renderer versions** of Vello CPU, Skia, tiny-skia, AGG and raqote in the 2026-11-24
   vello_chart files are not recorded; Blend2D's own numbers moved between dataset dates.
3. **Blend2D's published performance page** (`https://blend2d.com/performance.html`) timed out
   twice — no Blend2D-vs-Skia vendor number is recorded.
4. **tiny-skia's per-benchmark result pages** are script-rendered; the README's "20–100 % slower
   than Skia" (Skia m90, 2022) could not be reconciled with the 3.6–5× gap seen on M1 Pro in
   2026.
5. **No benchmark of `vello_gpu`** (the fragment-shader GPU renderer in the repository now) was
   found; the only GPU numbers are for the 2020 compute-shader ancestor, mostly in graphs.
6. **No whole-frame measurement** of any Rust UI stack (layout + paint + raster + composite)
   and no frame-phase breakdown; no glyph-rasterisation throughput for skrifa, swash, fontdue,
   zeno or ab_glyph. `fontdue`, `fontdue-rs`, `ab-glyph`, `fontique` and `swash` clones failed
   (names did not resolve); the skrifa README is not in the sparse checkout.
7. **No memory-bandwidth measurement for damage tracking** in a desktop compositor; the
   Silicon Forest numbers combine four fixes in one before/after, on one E-core, no vsync, and
   come from a hobby-OS issue tracker. The WPE numbers are GPU-side, on a Raspberry Pi 4, and
   the +35–45 % includes the whole compositor switch, not damage alone.
8. **SerenityOS, Android and Flutter**: mechanisms documented, but no before/after numbers for
   damage tracking were obtained; Flutter's raster cache and Skia pictures were not examined.
   SerenityOS was only listed for file names (`LibWeb/Painting/DisplayList*`,
   `CSS/StyleInvalidation`); nothing was read.
9. **Hardware overlay / cursor planes**: no power or bandwidth measurement found.
10. **Idle cost**: no measurement of idle CPU or wake-ups per second of any existing shell was
    obtained (WebSearch was rate-limited).
11. **Fractional scaling cost and HDR compositing cost**: nothing measured found; DRM fourcc
    byte layouts and DRAM bandwidth figures in §2 are from general knowledge.
12. **"Path-coherent rasterization"** (term from the brief) was not matched to a publication;
    the Google Docs it may refer to were not fetched. Papers cited from the thesis bibliography
    were not read.
13. **Not read** (listed for follow-up): Linebender "Advice for the next 100 Rust GUIs"
    (2026-11-21), "Fearless SIMD v1.0 is here", "JIT bitmap text rendering for
    microcontrollers", "A plan for SIMD"; Raph Levien "The compositor is evil", "Xilem: an
    architecture for UI in Rust", "Next dozen GUIs"; `harfbuzz/benchmark-harf`; Owen Taylor's
    compositor benchmark post; the Valve SDF paper; the GPUI/Reddit anecdote.
14. **Widget-engine measurements**: none exist in the sources read; §1.6's comparisons are
    arguments from mechanism, tagged [INFERRED].
15. **Licences** of `fearless_simd`, `swash`, `skrifa`, `fontdue`, `zeno`, `ab_glyph`,
    `cosmic-text`, `rustybuzz`, `harfrust`, `resvg`, `image` were not checked in this session
    (the Vello repository is Apache-2.0 OR MIT; tiny-skia is BSD-3 as a Skia port per its
    README). The sibling study `gui-stack.md` covers crate licences.
16. GitHub REST API: **0 calls used**. `gh` was not used.

## 6. Sources

### 6.1 Papers and theses

- Laurenz Stampfl, *High-performance 2D graphics rendering on the CPU using sparse strips*, MSc
  thesis, ETH Zürich, 2025-10-10 (advisors R. Jung, R. Levien) — read in full as text.
  https://ethz.ch/content/dam/ethz/special-interest/infk/inst-pls/plf-dam/documents/StudentProjects/MasterTheses/2025-Laurenz-Thesis.pdf
  Sections used: §2.9 (conflation), §3.1–3.12 (pipeline, SIMD, threading, clips), §3.6.6 (strip
  cache sizes), §4 (raqote, Blend2D comparison), §5 (evaluation, Figures 39–53), §6 (future work).
- Cited via the thesis bibliography only (not read): Kilgard & Bolz 2012, TOG 31(6),
  doi:10.1145/2366145.2366191; Li, Hou & Zhou 2016, TOG 35(6), doi:10.1145/2980179.2982434;
  Ganacim et al. 2014, TOG 33(6), doi:10.1145/2661229.2661274; Nehab 2020, *Converting stroked
  primitives to filled primitives*, TOG 39, 137:1–137:17 (the thesis bibliography gives no DOI;
  none was looked up); Levien,
  *Flattening quadratic Bézier curves*, 2019.

### 6.2 Documentation, posts and issue trackers (fetched 2026-11-30)

- https://linebender.org/blog/ (index) and the posts `https://linebender.org/blog/tmil-14/`
  … `tmil-25/` (tmil-14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25 each fetched).
- https://linebender.org/blog/fearless-simd-0-6/ (AVX-512, +15 % on Zen 4).
- https://raphlinus.github.io/ (index);
  https://raphlinus.github.io/rust/graphics/gpu/2020/06/13/fast-2d-rendering.html;
  https://raphlinus.github.io/ui/graphics/gpu/2021/10/22/swapchain-frame-pacing.html.
- https://laurenzv.github.io/vello_chart/ (viewer page; data read from the clone below).
- https://developer.android.com/develop/ui/views/graphics/hardware-accel (display lists, layers,
  overdraw rule, canvas-scaling table).
- https://learn.microsoft.com/en-us/windows/win32/direct3ddxgi/dxgi-1-2-improvements (flip
  model, dirty rectangles and scrolled areas).
- https://github.com/chriskearney/siliconforest/issues/28 (Rust OS compositor, M1, damage
  before/after).
- https://blogs.igalia.com/nzimmermann/posts/2026-09-21-skia-compositor-damaging/ (WPE/WebKit
  Skia compositor damage).
- https://github.com/LadybirdBrowser/ladybird/issues/15491 (compositor CPU vs animated elements).
- https://libjpeg-turbo.org/ (2–6× claim).
- Failed: `https://linebender.org/blog/vello-0-2/` (404), `https://linebender.org/blog/vello-0-4/`
  (404), `https://blend2d.com/performance.html` (timeout ×2),
  `https://linebender.org/tiny-skia/x86_64.html` (script-rendered, no table).

### 6.3 Code read (clones; nothing executed)

| Repo @ commit | Files / symbols |
|---|---|
| linebender/vello @ `d0edd37df5a675007a75d3d23409d3d6f7ca2259` (`e3-vello`) | `README.md`; `ARCHITECTURE.md`; `vello_cpu/README.md`; `vello_bench/README.md`; `research/doc/blogs.md`; `vello_common/src/tile.rs` (`Tile::WIDTH = 4`, `Tile::HEIGHT = 4`); `vello_common/src/flatten_simd.rs` (`MAX_QUADS = 16`); `vello_common/src/multi_atlas.rs:22`; `vello_common/src/image_cache.rs`; `vello_cpu/src/render.rs` (`PixelFormat` 89–93, `RasterizerSettings`, `RenderMode`, `RenderSettings::default`, `render_with` docs); `vello_cpu/src/dispatch/multi_threaded.rs`; `vello_cpu/src/region.rs`; grep for damage/dirty/partial/invalidat over `vello_cpu/src`, `vello_common/src` (no hits) |
| LaurenzV/vello_chart @ `86a746a647a51825628878bbefa54e0f7687fab9` (`e3-vello_chart`) | `data/manifest.json`; `data/x86/2025-09-14.json`, `2026-01-22.json`, `2026-11-24.json`; `data/arm/2026-11-24.json`; `app.js` (`updateChart`, `1000 / rcpms`) |
| linebender/tiny-skia @ `5d4754777746eef0828be166896eaf482c49f8f2` (`e3-tiny-skia`) | `README.md`; `benches/README.md` |
| DioxusLabs/taffy @ `d0ab9cf7344d702d2d24774d31e5237bde989c14` (`e3-taffy`) | `README.md` (benchmark table); `src/tree/cache.rs` (`CACHE_SIZE = 9`, `Cache`, `CacheKey`); `src/tree/traits.rs:261` (`CacheTree`); `src/compute/mod.rs:333` (`compute_cached_layout`); `benches/benches/relayout.rs` (exists) |
| linebender/parley @ `2f36b1d8478384fe763f1a783d1cbe67c10d5ae4` (`e3-parley`) | `parley_bench/README.md`; `parley_engine/src/lru_cache.rs` (exists) |
| harfbuzz/harfrust @ `dc7f47c5ddffa3e3e2de003640254f75c384eaf7` (`e3-harfrust`) | `README.md` (Performance); `HARFBUZZ.md` (benchmark-harf section) |
| RazrFalcon/rustybuzz @ `9faca967408677f17bc15366dbdc3d2b683d1489` (`e3-rustybuzz`) | `README.md` |
| pop-os/cosmic-text @ `b07cb90a872cb9fec7fea1c72d734f81907fe3ad` (`e3-cosmic-text`) | `src/font/mod.rs:96`; `src/shape.rs:430` (`shape_run_cached`); `src/shape_run_cache.rs:17`; `src/glyph_cache.rs:19` (`CacheKey`); `src/swash.rs:132` (`SwashCache`) |
| linebender/resvg @ `e627252fd9378872e71ec69b0dd1511d2200e744` (`e3-resvg`) | `README.md` |
| image-rs/image @ `e70e9fe5073f4b298a33b72993847241a8eaaca6` (`e3-image`) | `Cargo.toml` (`[features]`) |
| google/fonts @ `5026800714d07231937d92eb4cceabf06e05d74e` (`e3-skia-fonts`, sparse) | directory listing only |
| linebender/xilem @ `0c1a6e022dc0f0ce870e8bfcca988d94dec3849e` (pre-existing `b3-xilem`) | `ARCHITECTURE.md`; `masonry_core/src/doc/pass_system.md`; `masonry_core/src/layout/measurement_cache.rs` (exists); `masonry/benches/widget_list.rs` (exists) |
| winit @ `b1a0534633c3afffd604c8ed7156e7d8617b266d` (pre-existing `b3-winit`) | `winit-core/src/event_loop/mod.rs:549` (`ControlFlow`); `winit-core/src/window.rs` (`request_redraw` docs) |
| smithay @ `840be4e6db402d2c3d92e624955e805a68604454` (pre-existing `b3-smithay`) | `src/backend/renderer/damage/mod.rs` (`OutputDamageTracker` docs) |
| SerenityOS @ `aff4fd4ed849cdff3dcd5194fa43ffd02a710344` (pre-existing `b4-serenity`) | file listing only (`LibWeb/Painting/DisplayList*`, `CSS/StyleInvalidation.*`) |
| wgpu @ `7d6a6fce9993b6df8b9a5a329e2f7b2b776f9704` (pre-existing `b3-wgpu`) | commit recorded; not used |

### 6.4 Commands behind the derived numbers

- `time per call [µs] = 1000 / rcpms` for every vello_chart value (e.g. FillRectA x86: Blend2D ST
  93.6 → 10.68 µs; vello-cpu ST 60.4 → 16.56 µs; vello-cpu 8T 141 → 7.09 µs).
- Pixel rates: 65,536 px ÷ 16.56 µs = 3.95 Gpx/s; ÷ 7.09 µs = 9.24 Gpx/s; Blend2D 65,536 ÷
  10.68 µs = 6.14 Gpx/s.
- Taffy per-node: Taffy time ÷ node count from the README table.
- §2: bytes = px × B/px; GB/s = MB/frame × refresh; CPU ms = px ÷ Gpx/s, or MB moved ÷ 10 GB/s.

---

## Addendum — corrections after independent verification (2026-11-30)

Verification report: [`verify/14-efficiency-rendering.md`](verify/14-efficiency-rendering.md).
Forty claim rows were re-checked against the thesis, its published data, the repositories and
the project blogs by a second party: twenty-nine confirmed, nine corrected, two refuted, none
unverifiable. Every direct quotation traced was verbatim, and the compositor measurements
(Silicon Forest, WPE, Ladybird) were exact. The corrections:

1. **§1.1, the Blend2D comparison.** The i9 figure (1.05–1.65× slower on solid fills; 10.7
   against 16.6 µs) comes from the run of 2026-11-24 — a single repetition in which every
   non-Vello renderer ran at about half its earlier speed. The same test gave 2.60× and 2.72×
   in the runs of 2025-09-14 and 2026-01-22. Across shapes at 256×256 the range is 1.2–2.7×.
   The thesis presents only the M1 results.
2. **§1.1, the other ranges.** Strokes: 1.52–2.32× (thirteen solid strokes at 256×256). Image
   fills: 0.97–4.22× at 256×256 — the 4.2× is the worst shape — and about 15.7× at 8×8.
   Against Skia's CPU rasteriser on solid fills at 256×256: 2.49–5.75× faster (2.49–4.20× on
   the thesis's five shapes); below about 32 px the advantage disappears or reverses (World at
   8×8: 0.49×). Against tiny-skia: 5.38–11.67× at 256×256 and 0.74–11.67× over all sizes —
   "2.3–10×" is not reproducible.
3. **§1.4, Taffy.** 0.27–1.19 µs per node at 10,000 nodes (2.69–11.89 ms per full layout); the
   1.64 µs figure occurs only at 100,000 nodes. The per-node cache is confirmed.
4. **§1.4, rustybuzz — refuted.** Its README says "We're 1.5-2x slower than harfbuzz" — the
   C++ library. No rustybuzz-versus-HarfRust figure exists. HarfRust "matches HarfBuzz 15.2.0"
   with "similar performance on common Latin workloads", while passing the HarfBuzz test
   suites only "for the most part".
5. **§1.3.1, Silicon Forest.** The numbers are exact (one efficiency core under the m1n1
   hypervisor, a 2560×1600 panel; a full repaint of 290 → 37 ms, split 4.7 ms composite,
   8.6 ms convert, 24 ms present; pointer motion 290 → 0.038 ms; an 800×600 commit 309 → 9.7
   ms). It is not a Rust operating system, though: a Darwin/XNU system with a Rust compositor
   (Smithay's Wayland front end with tiny-skia). The 290 ms "before" is a naive first renderer,
   not a tiny-skia baseline; compositing alone fell 115 → 4.7 ms across four fixes, which damage
   cannot explain by itself.
6. **§1.3, WPE and Ladybird.** The WPE figures are exact, with the authors' caveat that part
   of the gain is Skia's rendering rather than the compositor; the "20 % to a few percent"
   figure was measured with damage enabled. The Ladybird figures (3.2 % → 29.8 % between 1 and
   192 elements at constant damage) are one user's headless report in an open issue with no
   maintainer comment.
7. **§2, the budget arithmetic.** A frame is 14.75 MB at 8 or 10 bits per channel and 29.5 MB
   at FP16 — confirmed, with 10-bit assuming 32-bit packing. "Four screenfuls" has no source;
   four one-way transfers are 3.54 GB/s at 60 Hz and 7.08 GB/s at 120 Hz, and the stated 7.1
   and 14.2 GB/s need each of four screenfuls to be read and written. At the assumed 1.2 GB/s
   one full-screen copy is 12.3 ms and four are 49 ms; the rate is unsourced, and Silicon Forest
   measured 0.68–1.02 GB/s on one efficiency core, which makes one copy 14–22 ms. At 5 %
   damage the traffic is 177–354 MB/s one-way or 354–708 MB/s read-and-write. **The planning
   conclusion stands, restated:** a single-core full redraw at 120 Hz is copy-bandwidth bound —
   rasterisation is not the limit, since a full screen of solid fill extrapolates to about
   0.8 ms on one M1 Pro core — and its remedy is damage tracking, not a faster rasteriser.
8. **§1.2 and §4, gaps 3 and 4 — two refutations.** A `usvg` to Vello converter exists:
   `vello_svg` 0.11.0 (linebender, 2026-09-10) takes a parsed `usvg::Tree`; it has no masks,
   filters or patterns, and raster images need a custom render sink. And one Rust glyph
   rasteriser does publish performance material — fontdue, with benchmark plots whose numbers
   are inside the images. What stands: Vello's glyph caching is "experimental and not
   recommended for use".
9. **§1.5, `winit`.** Its documentation does recommend `Poll` for refresh-rate rendering and
   describes `Poll` as beginning a new iteration regardless of events; that this is a busy loop
   on a CPU path is the survey's inference, not winit's statement.

Confirmed exactly, among others: the three renderers and their maturity wording; `vello_gpu`
as the renamed Hybrid, without compute shaders; the threading gain of 3.4–5.1× limited by the
serial coarse pass; the strip-cache sizes; AVX-512's 15 % on Zen 4 and its gating to Ice Lake or
newer; `PixelFormat` being `Rgba8` only; the absence of any region parameter in the rasteriser
entry point; and Levien's "deadline minus the 99.99th percentile" with the 37 ms → 17 ms trace.
