# 19 — The UI library and its backend

| | |
|---|---|
| Status | v1 (2026-11-30); budgets in §9 are replaced by measured values at M0 |
| Decisions | ADR-010 (display protocol), ADR-011 (GPU path), ADR-012 (framework) in `18-decisions.md` |
| Satisfies | R-UI-1 … R-UI-7, R-DISP-1 … R-DISP-3 in `16-principles-and-requirements.md` |

---

## 1. What is owned, what is reused

The Rust ecosystem has converged on one substrate (`docs/research/09-gui-stack.md`):
`winit` for windows, `wgpu` for the GPU, Parley for text, Taffy for layout, AccessKit for
accessibility, Vello for 2D, smithay for compositors and the Wayland wire between them. Every
framework studied uses at least four of these. Soliton adopts the substrate and owns what no
one else can: the retained widget engine, the command stream, the compositor, the shell, and
the design language.

| Layer | Crate | Reused | Owned |
|-------|-------|--------|-------|
| windowing and events | `sol-app` | `winit` (`winit-wayland` backend) | the runtime above it |
| GPU access | `sol-render`, compositor | `wgpu` (Venus in VMs later) | — |
| rasterisation | `sol-render` | `vello_cpu` (the most mature of Vello's three renderers); `vello_gpu` — fragment shaders, no compute — as the GPU rung | the command-stream trait and its serialization |
| text | `sol-text` | Parley (Fontique, HarfRust, Skrifa, ICU4X) — HarfRust is at parity with HarfBuzz; rustybuzz is deprecated | caches, the input-method state, the font service protocol, the glyph rasteriser (`14` gap 3) |
| layout | `sol-layout` | Taffy | incremental relayout |
| accessibility | `sol-widgets`, `sol-app` | AccessKit core | the OS adapter and a screen reader |
| widget engine | `sol-widgets` | Masonry's *architecture* (passes, `WidgetMut` discipline, `TestHarness`) | the engine and the widget set |
| compositor | `sol-compositor` | smithay's protocol state machines | scene, damage, frame clock, colour, native back ends |
| shell | `soliton-shell` | — | everything |

Not used: Slint (its royalty-free licence forbids exposing its APIs, which an SDK must do);
Iced or libcosmic as a base (no accessibility code, one maintainer); Masonry as a dependency
(on `main` it uses no Taffy and reaches Vello only through a git-pinned crate whose sole release lacks current `wgpu` support).

---

## 2. The one structural decision: scenes, not pixels

A first-party application does not send pixels to the compositor. It sends a **retained
scene**: a tree of nodes — transform, clip, layer, path, image, glyph run, rectangle,
semantic tag — with stable identifiers, plus the damage its last update caused. The compositor
merges every application's scene into one graph and rasterises **once per frame**, on
`vello_cpu` or, where a GPU path exists, on `vello_gpu` — Vello's fragment-shader renderer,
which needs no compute shaders and shares its CPU-side preprocessing with `vello_cpu`. The
compute-shader renderer is experimental and is not a rung (`14` §3).

| Consequence | Why it matters | Evidence |
|-------------|----------------|----------|
| Applications never need the GPU | a sandboxed application holds no GPU device; one context, one driver, one attack surface | F's bet 05 (`06` A42); Flatland's model |
| One glyph cache and one font mapping for the whole desktop | font files are shared memory objects mapped once; glyphs are rasterised once and reused by every window | memory footprint (R-UI-3, `16` §5) |
| An update is proportional to what changed | fifty deltas are about two kilobytes against a thirty-three-megabyte 4K frame | F's figure (`06` §2.1), asserted there; measured here in M4 |
| GPU acceleration is one renderer away | when Venus or a native driver arrives, only the compositor's back end changes | ADR-011 |
| Accessibility comes for free | the semantic tree *is* the scene's semantic tags; the accessibility pass exports it | F A42, A43 |
| Third-party applications are unaffected | they speak the Wayland wire and send pixels through `wl_shm`, exactly as on any compositor | ADR-010 |

Precedents for server-side retained scenes: Fuchsia's Flatland, Android's render nodes on the
render thread, Core Animation's render server. Soliton's addition is to carry **glyph runs**
rather than rasterised text, which is what makes the single glyph cache possible.

The shell skips the boundary altogether: it links the compositor library and commits its
scene in process.

---

## 3. The backend, layer by layer

### 3.1 Command stream (`sol-render`)

One trait — record, validate, replay — with three obligations:

* **Record**: a widget writes draw commands into a per-widget stream; nothing is executed.
* **Validate**: a stream is checked before it is replayed anywhere, because after crossing a
  process boundary it is untrusted input (the ring rules of `17-architecture.md` §3.4 apply
  to scenes as to any other shared memory).
* **Replay**: a back end renders a validated stream. Two exist — `vello_cpu` and
  `vello_gpu` on `wgpu` — and they must produce the same pixels within tolerance (R-UI-1).

A stream is **retained**: a widget whose state did not changed contributes the same stream
bytes, identified by a content hash, and the compositor keeps the previous one. This is the
mechanism behind "zero allocation on a steady-state frame" (R-UI-2) and behind damage
tracking: damage is the union of the rectangles of the streams that changed.

### 3.2 Damage and caches

* **Damage** is tracked per window as a never-cleared sequence counter plus an accumulated
  rectangle, consumed by the one reader that acts on it — the design edos measured at
  263 MB/s → 0.085 MB/s of display traffic and 14 % → 0.36 % CPU at idle (`03`). Coalescing
  merges two rectangles only if their union is at most 150 % of their parts; edos found that a
  naive bounding box shipped 86 % of the screen per frame. Damage also drives *rasterisation*:
  `vello_cpu` always rasterises a whole context, so Soliton adds a region entry point that
  culls wide tiles outside the damage before fine rasterisation (`14`, gap 1). Per-element
  bookkeeping has its own cost — one compositor's CPU use rose from 3.2 % to 29.8 % between 1
  and 192 animated elements at constant damage — so damage is bounded by a coarse cell grid,
  and the cursor is a small sprite composited last, so that pointer motion costs two small
  rectangles (`14` §1.3).
* **Layer cache**: a sub-tree that is expensive and unchanged (a blurred backdrop, a long
  list) is rasterised once into a cache surface and composited as an image until it changes.
* **Glyph atlas**: a shared, packed atlas per scale factor; glyphs are rasterised on first use
  and never again.
* **Image cache**: decoded images are shared memory objects referenced by handle; decode
  happens off the frame.

### 3.3 Colour, scale, refresh

* **Colour**: scenes are authored in a known colour space per node; the compositor works in
  linear light with 16-bit floats, tone-maps SDR content against the display's reference
  white, and converts once to the display encoding (sRGB or PQ). Where the display controller
  offers lookup tables, the final conversion is hardware; elsewhere it is the compositor's.
  Per-surface colour spaces follow Wayland's colour-management protocol so that third-party
  clients interoperate (R-DISP-3).
* **Scale & HiDPI supersampling (`render_scale`, ADR-027)**: layout is in logical pixels;
  every monitor has an `output_scale` (including fractional ones) and an optional
  per-output `render-scale` (`output_scale ≤ render_scale ≤ 3.0`, defaulting to
  `output_scale`, configured in human KDL per ADR-022). Logical geometry, `wl_output.scale`
  (`ceil(output_scale)`) and `xdg-output` stay strictly at `output_scale`; nothing moves or
  resizes. For **Wayland buffer clients**, only the buffer-scale hints change —
  `wp_fractional_scale_v1.preferred_scale = round(render_scale * 120)` and
  `wl_surface.preferred_buffer_scale = ceil(render_scale)` — and every downscaled buffer
  draw uses an **exact linear-light 2D area-averaging filter** (never silently downgraded to
  bilinear): on the GPU rung (`vello_gpu`/Venus), exact $2\times$ collapses to 1 hardware
  bilinear fetch on an sRGB view and any non-integer $1 < r \le 2$ collapses from 9
  `texelFetch`es to **4 hardware bilinear fetches**; on the CPU rung (`vello_cpu`),
  downscaling runs damage-clipped via a dedicated $2\times 2$ fast path or a **separable
  2-pass Q15 AVX2 filter** (never a naive 2D float loop), and downscaled surfaces bypass
  KMS direct scanout so hardware scalers cannot override the area filter. For **first-party
  retained-scene applications**, `sol-compositor` never allocates a $2\times$ offscreen
  framebuffer (59 MB at 1440p); scenes rasterise directly with analytic coverage at
  `output_scale`, while `sol-render`'s glyph atlas uses `render_scale` once on cache miss to
  supersample and linear-area-downsample glyphs into the 1× device-pixel atlas at zero
  per-frame bandwidth cost.
* **Refresh**: each display has a frame clock fed by its vblank timestamps or, under
  virtio-gpu, by a predicted cadence; a frame starts at its deadline minus a high-percentile
  render time; refresh is independent per display; animations advance by that one frame
  timestamp and never by a timer, and nothing wakes when nothing animates (R-DISP-1,
  R-DISP-2). `winit`'s documented advice to poll for refresh-rate rendering is a busy loop on a
  CPU path and is not followed (`14`, gap 2).

### 3.4 The fallback ladder

Four rungs, named before any is needed (`06`, A46): `vello_gpu` on `wgpu` → `vello_cpu` on
several threads → `vello_cpu` on one thread with reduced effects → a tessellating floor. (F
names its rungs compute, hybrid, exact CPU and tessellating; Vello's compute renderer is
experimental and is not one of them — `14` §3.) The compositor descends in fidelity, never
silently: a machine
that satisfies none is refused a compositor. Within a frame it degrades in a fixed order —
effect detail first, shadows, then blur — rather than miss its deadline (A48), and it
re-reads the pointer position immediately before submitting, which recovers about a frame of
input latency (A49).

---

## 4. Text (`sol-text`)

Parley for shaping and line layout — pure Rust end to end, shared by Blitz, Slint's font
enumeration and Masonry, and exercised by Web Platform Tests through Blitz (`09`). Around it:

* a **layout cache** keyed by text, properties and scale: shaping is never repeated for
  unchanged text;
* **font fallback** through Fontique over a font service that maps font files as shared
  memory objects;
* **bidi and line breaking** through ICU4X;
* **glyph runs** in the scene (font resource, glyph identifiers, positions, size), so that
  rasterisation is central;
* **caret and selection geometry**, and the **input-method state** (composition, candidate
  window position) that the text-input protocol delivers (R-UI-7).

Conformance is a corpus, not an opinion: Latin, Arabic, Hebrew, Devanagari, CJK and emoji
render with no missing glyph, and caret navigation is correct in right-to-left text (R-UI-3).

---

## 5. Layout (`sol-layout`)

Taffy for flexbox and block — the cross-team standard used by Servo, Bevy, Slint, Blitz,
Floem and GPUI (`09`) — with dirty flags so that a one-label change touches under 5 % of the
tree (R-UI-4). Text measurement is wired from `sol-text`; a widget receives its rectangle
and baseline and nothing else.

---

## 6. The widget engine (`sol-widgets`)

A retained tree that runs six passes per frame in a fixed order, after Masonry's
architecture:

| Pass | Does | Must not |
|------|------|----------|
| event | route pointer, keyboard, IME, drag-and-drop to the widget that should see them | broadcast to widgets that are not hit |
| update | apply fine-grained state changes; mark what changed | diff a whole tree |
| layout | run `sol-layout` on the marked sub-trees | lay out an unchanged sub-tree |
| compose | turn widget state into command streams; reuse unchanged streams | allocate for an unchanged widget |
| paint | hand streams and damage to the compositor | rasterise anything itself |
| accessibility | export the semantic tree to the adapter | be skipped when no client is listening — the tree is the contract |

Fine-grained reactivity replaces tree diffing: a widget re-renders when a signal it read
changes. An optional declarative layer (Xilem-style view diffing over the same engine) is
kept for application ergonomics, especially for agents writing UI code.

**Standard widget set** (M3 first, M4 complete): text and rich-text editing, buttons,
toggles, sliders, scroll containers with kinetic scrolling, virtualised lists and grids, tree
views, menus, popups, tooltips, dialogs, notifications, tabs, split views and docking, images,
progress, spinners, date and colour pickers, a file picker through the powerbox.

**Theming**: compiled themes — tokens for colour roles, spacing, radii, typography and
elevation, never values — resolved at compile time; a theme may not make an interface
unreadable (contrast is checked when the tokens resolve, after F A45); light, dark and
high-contrast; hot reload. **Localisation** through ICU4X and Fluent (R-UI-6).

**Accessibility** is a pass, not an afterthought: every standard widget exposes name, role,
state, value and actions through AccessKit to an OS adapter and a first-party screen reader,
shipped *before* the first-party applications hard-code their trees — Iced and COSMIC show
what retrofitting costs (`09`) (R-UI-5).

---

## 7. The platform runtime (`sol-app`)

Above `winit`: window and event loop, the frame clock, theming, localisation, the
accessibility wiring, input-method and clipboard plumbing, and the back end selected by
target — a Linux host back end for development and tests, and on Soliton the runtime over the
kernel interface. An application written against `sol-app` builds unchanged on both
(principle P4), which is what lets the whole framework be developed and measured on a Linux
machine before Soliton has a display.

---

## 8. The compositor as seen by clients

| Client | Speaks | Sends |
|--------|--------|-------|
| the shell | the library, in process | scenes |
| a first-party application | the Soliton scene protocol — a private Wayland extension | scenes, glyph runs, damage |
| any other application | the Wayland wire, Tier 1 and Tier 2 | pixels through `wl_shm`, damage, frame callbacks |

The scene protocol carries create, update, transform, remove and an atomic commit with a
frame token and a deadline; a commit is never counted against an application's delta budget,
so a pathological frame loses changes and never the frame (`06`, A42). Scene buffers are
versioned and negotiated like every other interface (R-MOD-4).

---

## 9. Budgets, evidence, and how they will be measured

**The arithmetic that shapes the design** (`docs/research/14-efficiency-rendering.md` §2,
corrected by its verification). At 2560×1440 a frame is 14.75 MB at 8 or 10 bits per channel
and 29.5 MB at FP16. A *full* redraw moves that frame several times over — render, copy to the
scanout buffer, format conversion — and one core copies at 0.68–1.2 GB/s (the lower figure is
measured on one M1 efficiency core; the higher is an optimistic assumption). **A single
full-screen copy therefore takes 12–22 ms of single-core time** — already more than the 8.33 ms
of a 120 Hz frame before anything is rendered; four transfers are 49–87 ms. The only
end-to-end measurement agrees: a full repaint took 37 ms on one M1 efficiency core, 33 ms of it
in conversion and presentation, while a pointer update took 0.038 ms. A full redraw is thus
**copy-bandwidth bound, not rasteriser bound** — rasterising a full screen of solid fill costs
about 0.8 ms on one M1 Pro core by extrapolation from the thesis. **A 120 Hz frame is
therefore damage-limited by design**: at 5 % damage the traffic falls to 177–708 MB/s (one-way
or read-and-write accounting) and the compositing to a fraction of a millisecond. HDR in 10
bits costs the same bandwidth as 8 bits; FP16 doubles it, which is why the internal path is
10-bit.

| Budget (initial target; `16` §5) | Bare metal A | Evidence it is reachable | Measurement |
|----------------------------------|--------------|---------------------------|-------------|
| full redraw 2560×1440, CPU path | ≤ 16 ms on one core — a 60 Hz frame; never attempted at 120 Hz | unproven: a single full-screen copy is 12–22 ms, and the one end-to-end measurement is 37 ms on an M1 efficiency core, 33 ms of it conversion and presentation — this budget is what M3's damage and presentation work has to achieve | frame telemetry, p95 |
| steady state (≤ 5 % damage), CPU path | ≤ 0.8 ms | pointer motion 0.038 ms on one M1 efficiency core in a Rust compositor (Smithay with tiny-skia, 2560×1600) | frame telemetry |
| frame work at 120 Hz, p95 | ≤ 4 ms with ≤ 5 % damage | as above | frame telemetry |
| input → photon added by the compositor | ≤ 1 frame + 2 ms | starting a frame at deadline minus a high-percentile render time took one Android trace from 37 ms to 17 ms | photodiode rig or display timestamps |
| frame deadline jitter at 120 Hz | ≤ 0.5 ms | a deadline scheduler on a predicted-vblank clock | frame clock trace |
| allocation on a steady-state frame | 0 | Vello already gates its rasteriser on an allocation benchmark; the widget engine will too | allocation counter in instrumented builds |

**What the measurements say about the pieces** (`14` §1, with its verification's
corrections): `vello_cpu` — sparse strips, the most mature of Vello's three renderers — is
1.5–2.7× slower than Blend2D on solid fills of 256×256 (the single run that showed 1.55× is an
outlier), 1.5–2.3× on strokes and up to 4.2× on image fills; against Skia's CPU rasteriser it is
2.5–5.8× faster on the same fills, and tiny-skia 5.4–11.7× — but its advantage over Skia
disappears, or reverses, on shapes smaller than about 32 px. It gains 3.4–5.1× on 8 cores and
15 % from AVX-512 on Zen 4; its strip caches are 2.7–9.5× smaller than bitmaps. Taffy costs
0.27–1.2 µs per node at 10,000 nodes, so a full relayout of such a tree is 2.7–11.9 ms — its
per-node cache is mandatory, not optional. HarfRust matches HarfBuzz 15.2 with similar
performance on Latin text; rustybuzz is archived and 1.5–2× slower than C++ HarfBuzz. All of
the rasteriser figures are author-run measurements of single shapes no larger than 256×256 on a
512×600 canvas; none is a whole frame.

**The first task of M0** is therefore not a choice but an instrument and a measurement: a
frame-phase profiler with an allocation counter (`14`, gap 0 — nothing in the public record
breaks a Rust UI frame into layout, shaping, raster, composite and present time), then
`vello_cpu` against Blend2D, Skia and tiny-skia on whole frames — text-heavy desktop,
scrolling list, image grid — at 1080p and 1440p, 1×, 1.5× and 2×.

**What no Rust realization provides, and Soliton builds** (`14` §4):

| # | Gap | Why it matters | Lands |
|---|-----|----------------|-------|
| 0 | a frame-phase profiler with an allocation counter | every later optimisation must be gated on before-and-after numbers | M0 |
| 1 | a damage-aware rasteriser and a damage-driven compositor | `vello_cpu` always rasterises and packs a whole context; a compositor that redraws in full cannot hold 120 Hz | M3 |
| 2 | a deadline frame scheduler on a predicted-vblank clock | `winit`'s own advice for refresh-rate rendering is a busy loop; a timer-paced loop jitters | M3 |
| 3 | a SIMD glyph rasteriser with an atlas or strip cache and subpixel positioning | no Rust glyph rasteriser publishes a reproducible throughput number (fontdue publishes plots); Vello's own glyph caching is "experimental and not recommended"; text dominates flat UI, and `vello_cpu` is weakest on small geometry | M3–M4 |
| 4 | extending `vello_svg` — an `usvg` to Vello converter exists (0.11.0) but has no masks, filters or patterns and needs a custom sink for raster images | resvg rasterises through tiny-skia, 3.6–10× slower on fills | M4 |
| 5 | a 10-bit output path and tone mapping in the compositor | `vello_cpu` is `Rgba8` only; HDR is a day-one requirement | M4 |
| 6 | caches keyed by exact device scale | a window moving between monitors must re-rasterise, not re-lay-out | M4 |

---

## 10. Order of work

| Milestone | Delivers |
|-----------|----------|
| M0 | the frame-phase profiler with an allocation counter; whole-frame renderer benchmarks on the host (`vello_cpu` against Blend2D, Skia, tiny-skia); the command-stream trait; measurement harness |
| M3 | `sol-render` (`vello_cpu`), `sol-text`, `sol-layout`, `sol-widgets` v1, `sol-app` host back end; the compositor with the Wayland wire Tier 1 and a software compositor; the shell in process; terminal, files, editor |
| M4 | the scene protocol; the accessibility adapter and screen reader; Tier 2 (frame pacing, input methods); multi-monitor and fractional scaling; the colour pipeline; damage and layer caching measured |
| M5 | the GPU rung — `vello_gpu` through Venus in virtual machines, if the M4 spike's numbers allow; hardware colour pipelines on native display controllers |
