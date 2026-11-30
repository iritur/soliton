> **Soliton research dossier — study 09 of 15.** Prepared 2026-11-30 by an automated researcher from primary sources; evidence classes are defined in [00-methodology.md](00-methodology.md) §3.3. Nothing was built or run. Independent verification: [verify/09-gui-stack.md](verify/09-gui-stack.md); any corrections are recorded in the addendum at the end of this file.

# Rust GUI and graphics stack for a new general-purpose OS (as of 2026-11)

Researcher: b3 (GUI stack). Research window: 2026-11-30 14:01–14:48 UTC (clone + read); notes written 14:48–15:14 UTC. Status: COMPLETE (see §6 for what is not verified).

## 0. Scope and method

### 0.1 Question and method

Question: what a new Rust general-purpose OS should build on to get a first-party UI library with a fast, modern backend (rendering, text, layout, accessibility), and what exactly that stack needs from the kernel and userland below it.

Method (all read-only; nothing was built or executed):

- 8 public repositories cloned with `git clone --filter=blob:none https://github.com/<org>/<repo>.git /var/tmp/os-research/repos/b3-<name>` (the zed clone also used `--no-checkout`; its files were read with `git -C <clone> show HEAD:<path>`). Snapshot command per clone: `git -C <clone> rev-parse HEAD; git -C <clone> log -1 --format='%cI %s'; git -C <clone> symbolic-ref --short HEAD`.
- Published versions were read from the crates.io registry API, not from GitHub: `curl -s -A 'os-research-bot (read-only version lookup)' https://crates.io/api/v1/crates/<name> | grep -o '"max_version":"[^"]*"\|"max_stable_version":"[^"]*"\|"updated_at":"[^"]*"' | head -3`. `max_version` is the newest published version of any kind (including pre-releases); `max_stable_version` excludes pre-releases. 0 of the 4 allowed GitHub API calls were used.
- Project pages, docs.rs and one news page were read with WebFetch/WebSearch.
- Line counts: `find <dir> -name '*.rs' | xargs wc -l | tail -1` (physical lines including blanks and comments, excludes nothing unless stated). Activity: `git -C <clone> log --oneline --since=2026-05-30 | wc -l` and `git -C <clone> log --format='%an' --since=2026-05-30 | sort -u | wc -l`.

Evidence tags. `[CODE <clone>/<path>:<symbol>]` means I read it in the pinned clone (§0.2). `[DOC S<n>]` means project documentation, `[CLAIM S<n>]` an author/community statement without independent evidence, `[PAPER S<n>]` a paper, `[INFERRED]` my own reasoning; `S<n>` resolves to a URL in §7. "The project says" and "I verified" are kept apart.

Not done, by rule: no compilation, no test runs, no benchmarks executed, no performance number reproduced. Every performance number below is quoted from its published source with its methodology caveats.

### 0.2 Repository snapshots

| clone | path | commit | commit date | default branch | clone time (UTC) |
|---|---|---|---|---|---|
| winit | /var/tmp/os-research/repos/b3-winit | b1a0534633c3afffd604c8ed7156e7d8617b266d | 2026-11-24T14:27:25+01:00 | master | 2026-11-30T14:01:48Z |
| wgpu | /var/tmp/os-research/repos/b3-wgpu | 7d6a6fce9993b6df8b9a5a329e2f7b2b776f9704 | 2026-11-29T23:20:05Z | trunk | 2026-11-30T14:01:55Z |
| xilem (Linebender monorepo) | /var/tmp/os-research/repos/b3-xilem | 0c1a6e022dc0f0ce870e8bfcca988d94dec3849e | 2026-11-30T13:29:52Z | main | 2026-11-30T14:01:58Z |
| iced | /var/tmp/os-research/repos/b3-iced | 98bd48fe011efc0ec5819fee0fa7673a7169ff11 | 2026-11-19T13:06:00+01:00 | master | 2026-11-30T14:03:16Z |
| smithay | /var/tmp/os-research/repos/b3-smithay | 840be4e6db402d2c3d92e624955e805a68604454 | 2026-11-29T13:50:29+01:00 | master | 2026-11-30T14:03:21Z |
| accesskit | /var/tmp/os-research/repos/b3-accesskit | 0977e030f2c162d52ec844335a5ea454b2cb4326 | 2026-11-22T17:41:17+01:00 | main | 2026-11-30T14:03:24Z |
| slint | /var/tmp/os-research/repos/b3-slint | 5411f92f5e31ee7e7b3701a03eb20cd0144c5329 | 2026-11-30T15:18:41+02:00 | master | 2026-11-30T14:03:36Z |
| zed (GPUI) | /var/tmp/os-research/repos/b3-zed | e442ac5b7dd64dba7b898dcce325ec5ef79b0d11 | 2026-11-30T12:32:25Z | main | 2026-11-30T14:04:09Z |

Not cloned (read through web pages only, or not read at all): linebender/vello, linebender/parley, DioxusLabs/taffy, wayland-rs, SerenityOS, redox-os/orbital, pop-os/libcosmic, pop-os/cosmic-comp, emilk/egui, makepad, DioxusLabs/blitz, lapce/floem, marc2332/freya. Vello and Parley are **not** in the xilem repository (the monorepo's `Cargo.toml` members list does not contain them [CODE b3-xilem/Cargo.toml:members]); they are separate repositories that the xilem repo consumes as crates.io/git dependencies.

### 0.3 Three landscape changes since the common 2024–2025 picture

These matter for the synthesis because several briefs written earlier (including the one that framed this task) assume the older picture.

1. **winit has been split into a trait crate plus one crate per platform, and it already ships a Redox backend.** `winit` 0.31.0-beta.4 at HEAD is a facade over `winit-core` (traits: `EventLoopProvider`, `ActiveEventLoop`, `Window`, …), `winit-common`, and the platform crates `winit-android`, `winit-appkit`, `winit-orbital`, `winit-uikit`, `winit-wayland`, `winit-web`, `winit-win32`, `winit-x11` [CODE b3-winit/winit/src/platform_impl/mod.rs; b3-winit/Cargo.toml:members]. The facade picks the backend by `cfg` and hits `compile_error!("The platform you're compiling for is not supported by winit")` when none matches [CODE b3-winit/winit/src/platform_impl/mod.rs].
2. **GPUI no longer uses Blade.** Zed commit `af8ea0d6c2` (2026-02-13) is titled "gpui: Remove blade, reimplement linux renderer with wgpu (#46758)"; there is no `crates/blade*` in the HEAD tree, and `crates/gpui_wgpu/Cargo.toml` depends on wgpu with the `std, metal, gles, vulkan, wgsl, webgpu` features [CODE b3-zed (git log, git ls-tree)]. "GPUI + Blade" is therefore an obsolete pairing.
3. **Masonry's renderer is in migration from Vello to an unreleased crate.** `masonry_core` at HEAD depends on `imaging` from `https://github.com/forest-rs/imaging.git` at a pinned revision, and its paint pass produces a `VisualLayerPlan` rather than a Vello scene [CODE b3-xilem/Cargo.toml; b3-xilem/masonry_core/src/app/visual_layers.rs:VisualLayerPlan]. The published Xilem/Masonry 0.4.0 (2025-10-29) predates this. Also: **Masonry does not use Taffy** — zero matches for `taffy` in any `.rs` or `.toml` of the monorepo (`rg -l -i taffy --glob '*.rs' --glob '*.toml' .` → nothing); its only Taffy integration (`TaffyLayout`) was removed with `xilem_classic` in commit `139395b` (2024-05-08). Taffy belongs to the wider Linebender/Dioxus ecosystem, not to Masonry's layout.

A fourth, smaller correction: the task brief calls Iced "1.x"; crates.io's newest `iced` is **0.14.0 (2025-12-07)** and the repository is at `0.15.0-dev`.

## 1. Landscape table

Versions are crates.io `max_version` unless marked "repo". "Health" uses the 6-month activity counts defined in §0.1 where I have a clone.

| framework / crate | kind | rendering backend(s) | text stack | layout | accessibility | licence | latest release + date | health | what it needs from the OS |
|---|---|---|---|---|---|---|---|---|---|
| winit | foundation (windowing, events, IME, clipboard/DnD) | none (hands out `rwh_06` handles) | — | — | none itself; `accesskit_winit` 0.34.2 is separate | Apache-2.0 | 0.31.0-beta.4, 2026-10-24 (stable line 0.30.13) | 112 commits / 43 authors in 6 months; weekly maintainer meeting [DOC S1] | an fd-multiplexed event loop with timeouts, a wake-up channel, window objects, a keymap (C libxkbcommon via `xkbcommon-dl` on Linux) |
| wgpu (+ wgpu-hal, naga, wgpu-core) | foundation (GPU abstraction) | Vulkan, GLES/EGL, Metal, DX12, browser WebGPU, Noop; **no CPU backend** | — | — | — | MIT OR Apache-2.0 | 30.0.2, 2026-11-12 | 958 commits / 139 authors in 6 months | `dlopen` of libvulkan / libEGL / libGLESv2, threads, rwh handles, memory-mappable buffers |
| Xilem | framework (declarative, view-diffing) | via Masonry | Parley | via Masonry | via Masonry (AccessKit) | Apache-2.0 | 0.4.0, 2025-10-29 | 49 commits / 19 authors in 6 months (low) | via Masonry + winit + wgpu |
| Masonry (+ masonry_core, masonry_winit) | foundation (retained widget tree, pass system) | Vello in 0.4.0; `imaging` (Vello GPU / hybrid / CPU backends) on main | Parley 0.12 (repo), Fontique, HarfRust, Skrifa | hand-written per widget (no Taffy) | AccessKit 0.25.2 built into every widget | Apache-2.0 | 0.4.0, 2025-10-29 | same repo as Xilem | winit, wgpu, AccessKit platform adapter |
| Vello (vello, vello_cpu, vello_common) | 2D renderer | GPU compute (wgpu, experimental); `vello_gpu` (wgpu + WebGL2, no compute); `vello_cpu` (SIMD, multithreaded) | rasterises glyphs via Skrifa | — | — | Apache-2.0 OR MIT | vello 0.12.0 / vello_cpu 0.4.0, 2026-11-11 | active | GPU: wgpu; CPU: threads + SIMD only |
| Parley + Fontique | text layout | — | HarfRust, Skrifa, ICU4X | line breaking, bidi, selection/edit helpers | — | Apache-2.0 OR MIT | parley 0.13.0, 2026-11-12 | active | font files, mmap for lazy loading [DOC S5] |
| Taffy | layout engine | — | — | CSS block, flexbox, grid | — | MIT | 0.16.1, 2026-11-30 | active | pure computation |
| Skrifa | font reading / glyph outlines | — | — | — | — | not verified | 0.50.0, 2026-11-10 | active | files only |
| Iced | framework (Elm-style) | wgpu; tiny-skia in 0.14, `vello_cpu` on master | cosmic-text (fork) | own flex (Druid-derived) + grid | **none** in the repo | MIT | 0.14.0, 2025-12-07 (repo: 0.15.0-dev) | 550 commits / 24 authors, but ~91% by one person | winit (a fork), wgpu, arboard, softbuffer |
| libcosmic + COSMIC desktop | framework + shipping desktop | iced wgpu or software | cosmic-text | iced | "experimental" feature | libcosmic MPL-2.0; cosmic-comp GPL-3.0 | COSMIC Epoch 1, 2025-12-11; 1.10 reported 2026-10-08 | shipped on Pop!_OS 24.04 LTS | Linux: Wayland (cosmic-comp), X11 via winit, xdg portals, D-Bus |
| cosmic-comp | compositor | via smithay (GLES, etc.) | — | — | — | GPL-3.0 | epoch tags | shipped | libinput, libseat, udev, libxkbcommon, EGL, PipeWire |
| egui / epaint | framework (immediate mode) | wgpu, glow | not verified | immediate mode | AccessKit, optional | MIT OR Apache-2.0 | 0.37.0, 2026-10-15 | active | winit or web |
| GPUI (Zed) | framework | wgpu through `gpui_wgpu` (Linux and web); native Metal/D3D elsewhere | cosmic-text 0.19, swash, font-kit | own (Taffy is listed as used by Zed [DOC S21]) | accesskit_unix on Linux | Apache-2.0 | 0.2.2, 2026-10-30 | Zed-driven | its **own platform layer**: on Linux calloop, wayland-client 0.31, XCB, xkbcommon, xim |
| Blade (blade-graphics) | graphics layer | Vulkan, Metal, DX12, WebGL | — | — | — | not verified | 0.9.0, 2026-09-06 | no longer used by Zed | graphics API loaders |
| Slint | framework + .slint DSL | Skia (femtovg), software rasterizer, `anyrender` (wgpu 29/30) | rustybuzz, swash, skrifa, fontique | own | AccessKit (winit backend) | GPL-3.0-only OR Royalty-free-2.0 OR Commercial | 1.19.1, 2026-11-24 (repo 1.20.0) | 3,730 commits / 116 authors in 6 months, company-backed | winit backend, `linuxkms` (DRM + GBM + libinput), Android, Qt |
| Makepad | framework + DSL | own per-OS: WebGL, Metal, DX11, OpenGL | not verified | own | not verified | MIT | makepad-widgets 1.0.0, 2025-05-13 | active `work` branch [DOC S26] | own platform layer |
| Dioxus Blitz | framework (HTML/CSS renderer) | Vello via `anyrender` | Parley | Taffy + Stylo | AccessKit | Apache-2.0 OR MIT | git; dioxus 0.8.0-alpha.4, 2026-11-27 | "beta state" [DOC S16] | winit |
| Floem (Lapce) | framework (fine-grained reactive) | vger, Vello, Skia (`anyrender`), tiny-skia CPU | not verified | Taffy | not verified | MIT | 0.2.0, 2024-11-14 on crates.io | "still maturing" [DOC S27] | winit |
| Freya | framework (declarative) | Skia | not verified | not verified | some (a11y ids) | MIT | 0.6.0-alpha.3, 2026-11-29 (stable 0.5.4) | active | Skia binaries |
| Orbclient / Orbital (Redox) | client library + display server protocol | software framebuffer | unifont bitmap font | — | — | MIT | 0.4.6, 2026-09-05 | Redox-maintained, nightly toolchain | Redox `display:` scheme, mmap |
| AccessKit (+ accesskit_consumer, adapters) | accessibility infrastructure | — | — | — | itself | Apache-2.0 OR MIT | 0.25.2, 2026-10-25 | 90 commits / 7 authors, 82% by one person | a platform adapter; Unix one needs D-Bus + AT-SPI |
| smithay | compositor library | GLES/glow, Pixman, multi-GPU; GBM and Vulkan allocators | C libxkbcommon through `xkbcommon` crate bindings | — | — | MIT | 0.7.0, 2025-06-24 | 232 commits / 60 authors in 6 months | libdrm, GBM, EGL, libinput, udev, libseat, calloop; Wayland socket |
| wayland-rs (wayland-server 0.31.15, wayland-backend 0.3.17) | Wayland protocol implementation | — | — | — | — | not verified | wayland-backend 0.3.17, 2026-08-14 | active | Unix stream sockets, fd passing, mmap |
| xkbcommon (rust-x-bindings) | keymap handling | — | — | — | — | not verified | 0.9.0, 2025-08-09 | quiet since 2025-08 | C libxkbcommon ("Rust bindings and wrappers for libxkbcommon") |
| softbuffer | CPU presentation | CPU blit to window | — | — | — | MIT OR Apache-2.0 | 0.4.8, 2025-12-13 | stable | rwh handles; lists Orbital, Wayland, X11, Win32, AppKit… |
| raw-window-handle 0.6.2 | handle vocabulary | — | — | — | — | not verified | 0.6.2, 2024-05-17 | frozen on 0.6 by most of the ecosystem | an enum variant per window system (`Orbital` exists) |

## 2. Deep profiles

Word budget: each profile covers architecture, rendering, text, layout, accessibility, IME/input, theming, performance evidence, strengths, weaknesses, governance, and OS requirements. Where I could not verify an item from a clone or a project page it says "not verified" rather than repeating folklore.

### 2.1 The Linebender stack (Xilem, Masonry, Vello, Parley and foundation crates)

**What the project says.** Xilem is "an experimental Rust architecture for reactive UI"; Masonry "provides a retained widget tree and runs event handling and update passes on it"; both are "built on top of winit for window creation, Vello and wgpu for 2D graphics, Parley and Fontique for the text stack, AccessKit for plugging into accessibility APIs" [DOC S3].

**Architecture (verified in the clone).** The repository is a monorepo of eleven crates [CODE b3-xilem/Cargo.toml:members]. Non-example `.rs` line counts: `masonry` 29,158, `xilem_web` 12,163, `xilem_masonry` 8,714, `xilem_core` 7,531, `masonry_testing` 2,737, `xilem` 2,162, `masonry_winit` 2,007, `tree_arena` 1,893, `masonry_imaging` 761, `masonry_core` 14,028. The split is deliberate: `xilem_core` holds the framework-agnostic traits (`View<State, Action, Context>`, `ViewSequence`, `ViewElement`, `Resource`) so that a non-Masonry backend (`xilem_web`, on the DOM) can exist [CODE b3-xilem/xilem_core/src/view.rs:View]. Xilem's model is view diffing: "The new view tree is compared against the previous view tree. Based on the differences, the back-end creates an updates a retained element tree" [DOC S7]. Masonry is the retained backend: a composition root `RenderRoot` owns the widget tree and runs passes — mutate, `on_xxx_event`, anim, update, layout, compose, paint, accessibility [DOC b3-xilem/masonry/ARCHITECTURE.md]. `RenderRoot::redraw` returns `(VisualLayerPlan, Option<TreeUpdate>)`, i.e. one call yields both the paint output and the accessibility delta [CODE b3-xilem/masonry_core/src/app/render_root.rs:redraw]. The `Widget` trait is small and explicit: `on_pointer_event`, `on_text_event`, `on_access_event`, `register_children`, `update`, `property_changed`, `layout`, `compose`, `paint`, `accessibility_role`, `accessibility`, `children_ids` [CODE b3-xilem/masonry_core/src/core/widget.rs:Widget]. The HEAD commit of my clone (2026-11-30) adds widget timers (`next_timer_deadline`, `handle_timers`) for delayed behaviour. Event types come from a separate shared crate, `ui-events` 0.3.0 plus `ui-events-winit`, "for interoperability" [CODE b3-xilem/masonry_core/src/lib.rs (crate docs); b3-xilem/Cargo.toml]. The workspace lints set `rust.unsafe_code = "deny"` for Xilem and Masonry, with `tree_arena` as the acknowledged exception [CODE b3-xilem/Cargo.toml:workspace.lints]. MSRV at HEAD is 1.100; licence Apache-2.0.

**Rendering.** `masonry_winit` owns the wgpu device/queue/surface setup (its `vello_util.rs` is "based on `vello::util` … with modifications") [CODE b3-xilem/masonry_winit/src/vello_util.rs]. The published 0.4.0 draws through Vello. On `main`, `masonry_core` no longer depends on Vello at all: the paint pass records into `imaging::record::Scene` and `redraw` returns a `VisualLayerPlan` that hosts replay into any `PaintSink` [CODE b3-xilem/masonry_core/src/app/visual_layers.rs]. `imaging` is a new crate from the `forest-rs` organisation: "a Rust command stream for 2D drawing", `no_std` core, with backends `imaging_vello_cpu`, `imaging_vello`, `imaging_vello_hybrid`, `imaging_tiny_skia`, `imaging_skia`, `imaging_wgpu`; "The core API is experimental and may change"; it has no release yet and Xilem tracks it by git revision with the comment "TODO: Switch back to released versions once imaging publishes its wgpu 30 support" [DOC S4; CODE b3-xilem/Cargo.toml]. Vello itself now has three renderers: `vello_cpu` ("optimized for multithreading and SIMD"), `vello_gpu` (CPU preprocessing, GPU rasterisation and compositing, WebGL2 and wgpu backends "without requiring compute shaders"), and the compute-shader `vello` crate which "remains an experimental implementation"; "Vello GPU is intended to become the primary renderer for production GPU use cases as it matures; Vello CPU is currently overall more mature" [DOC S6]. Published: vello 0.12.0, vello_cpu 0.4.0, vello_common 0.4.0, all 2026-11-11 [S22].

**Text.** Parley 0.13.0 (2026-11-12) "has four key dependencies: Fontique, HarfRust, Skrifa, and ICU4X": font enumeration and fallback (with memory-mapped lazy loading), a Rust port of HarfBuzz, font parsing and glyph outlines, and bidi/segmentation; WPT can be run against it via Blitz's runner [DOC S5]. The xilem repo pins parley 0.12.0 and skrifa 0.44 [CODE b3-xilem/Cargo.toml]. This is the only stack in the survey whose shaping, bidi, font parsing and fallback are all pure Rust with no C library, which is why Blitz, Slint (Fontique only) and others share it.

**Layout.** Hand-written per widget; no layout engine. The 37 widgets in `masonry/src/widgets` (button, checkbox, radio, text_input, text_area, scroll_bar, portal, virtual_scroll, slider, split, svg, prose, …) each implement `layout` by calling `LayoutCtx::compute_size` / `run_layout` / `place_child` on children [DOC b3-xilem/masonry/ARCHITECTURE.md]. Taffy is not a dependency (§0.3).

**Accessibility, IME, theming.** Every widget has an `accessibility` method and the accessibility pass emits an AccessKit `TreeUpdate`; assistive-technology actions come back through `RenderRoot::handle_access_event(ActionRequest)` [CODE b3-xilem/masonry_core/src/app/render_root.rs]. `accesskit_winit` 0.34.2 with the `accesskit_unix` feature is wired in `masonry_winit`. Masonry claims "advanced text layout, IME, accessibility trees and styling" [DOC S7] and has text input widgets, but I did not test IME behaviour. Theming is a property system ("Almost all widget methods take a `PropertiesRef` or `PropertiesMut`"; `DefaultProperties`, property stacks) [DOC b3-xilem/masonry/ARCHITECTURE.md].

**Performance evidence.** None that I could verify. Xilem "aims for the 'performant by default' class" and warns that "when the tree becomes large it can create performance issues", mitigated by `Memoize` [DOC S7]. No published frame times, no independent reproduction.

**Strengths.** Cleanest layering in the survey (framework traits, retained engine, renderer, text, all separable); accessibility is a first-class pass, not an add-on; pure-Rust text; `masonry_testing`'s `TestHarness` with screenshot tests; `unsafe_code = deny`; the only stack where a second backend (DOM) proves the trait boundary is real.

**Weaknesses.** Self-described experimental; last release 0.4.0 on 2025-10-29, 13 months ago, while `main` has moved to an unreleased renderer dependency; 49 commits from 19 authors in six months, 17 of them by one person [CODE b3-xilem (git log --since=2026-05-30)] — a thin, volunteer core (the top two names in that window account for 24 of the 49 commits). No CSS-grade layout. No release-quality widget theme. Small real-application base (StefanSalewski's chess app is the showcase [DOC S3]).

**OS requirements.** Everything reaches the OS through winit (0.30.13 pinned), wgpu (30.0.1), AccessKit's adapter, and Fontique's font enumeration. None of those crates contains platform code itself [INFERRED from the dependency graph in b3-xilem/Cargo.toml]. Timers need `std::time::Instant`; Parley layout is `Send` and may be run on worker threads by hosts [INFERRED, not verified].

### 2.2 Iced

**What the project says.** "A cross-platform GUI library inspired by Elm" [CODE b3-iced/Cargo.toml:description], maintenance badge "actively-developed".

**Architecture (verified).** Published 0.14.0 (2025-12-07); the repository is at `0.15.0-dev`, edition 2024, MSRV 1.93, MIT [CODE b3-iced/Cargo.toml]. Workspace crates and non-example `.rs` lines: `widget` 36,084, `core` 16,384, `wgpu` 8,193, `graphics` 5,202, `winit` 4,420, `vello_cpu` 3,361, `runtime` 2,752, `test` 2,367, `tester` 1,439, `futures` 1,344, `devtools` 782, `beacon` 688, `renderer` 684, `program` 501, plus `highlighter`, `selector`, `debug`. The model is Elm: `iced::application()` takes `boot`, `update`, `view`, `title`, `theme`, `style`, `subscription`, `executor` closures [CODE b3-iced/src/application.rs], and `UserInterface::{build, update, draw}` drives it [CODE b3-iced/runtime/src/user_interface.rs]. Side effects are `Task`s and `Subscription`s in `iced_runtime`; the `program` crate isolates the message/update contract so that non-winit hosts can run it. The widget set is broad: button, checkbox, toggle, radio, slider, pick_list, combo_box, text_editor, table, grid, pane_grid, scrollable, markdown, qr_code, canvas, svg, image, tooltip, popover, sensor, keyed, lazy, responsive [CODE b3-iced/widget/src]. 0.14 added reactive rendering, time-travel debugging, an `Animation` API, headless-mode testing, end-to-end testing, input-method support, hot reloading, the `comet` debugger and `devtools`, `table` and `grid` widgets, primitive culling and basic layer merging [DOC b3-iced/CHANGELOG.md]. The testing and debugging tooling is the most developed of any framework here.

**Rendering.** The backend boundary is a small trait: `Compositor` with `new`, `create_renderer`, `create_surface(window: impl Window)`, `configure_surface`, `present`, `screenshot`, over `Window: HasWindowHandle + …` and `Display: HasDisplayHandle + …` [CODE b3-iced/graphics/src/compositor.rs]. Two backends exist: `iced_wgpu` (quad, triangle, text and image/layer pipelines, with a damage tracker in `graphics/src/damage.rs`) and `iced_vello_cpu`; `renderer/src/fallback.rs` defines `Renderer<A, B>` to "compose existing renderers and create type-safe fallback strategies" [CODE b3-iced/renderer/src/fallback.rs]. Default features on master are `wgpu` plus `vello-cpu` [CODE b3-iced/Cargo.toml], i.e. a GPU path with a CPU fallback by default. Which CPU renderer shipped in 0.14 I did not verify from the tag (the Phoronix article only says "the software renderer").

**Text and layout.** Text is `cosmic-text` (pop-os, "Pure Rust multi-line text handling", 0.19.0 on crates.io) consumed through a fork at a pinned revision (`hecrj/cosmic-text` rev `6adc2364`) [CODE b3-iced/Cargo.toml; S22]. Layout is Iced's own: `core/src/layout/flex.rs` carries a `DRUID_LICENSE` file alongside it, so it derives from Druid's layout, and `grid` is a widget rather than a general engine [CODE b3-iced/core/src/layout]. There is no flexbox/grid engine in the Taffy sense.

**Accessibility.** None. `rg -l -i accesskit` over every `.rs` and `.toml` in the repository returns zero files [CODE b3-iced]. The roadmap and README do not mention accessibility. libcosmic adds an opt-in feature described as "Experimental accessibility support" [DOC S10].

**Input, IME, theming.** Input-method support landed in 0.14 [DOC b3-iced/CHANGELOG.md]. Theming is a `Theme`/`Palette` style-function system (`core/src/theme`), with a `themer` widget and system-theme detection through `mundy` on Linux [CODE b3-iced/winit/Cargo.toml]. Clipboard is `arboard`; Wayland client-side decorations use winit's `wayland-csd-adwaita`.

**Windowing.** Iced depends on a **fork** of winit (`iced-rs/winit` at rev `48116469`, features `rwh_06` only) rather than on the released crate [CODE b3-iced/Cargo.toml]. That is a maintenance signal: the framework carries its own windowing patches.

**Performance evidence.** No controlled benchmark from the project. The strongest public data point is indirect: COSMIC Epoch 1.10 (reported 2026-10-08) switched the COSMIC Launcher to GPU "WGPU" rendering by default "due to some systems performing extremely slow with the software renderer that it feels sluggish"; the motivating bug report, "Cosmic Launcher still the slowest launcher in existence", quotes a user measuring "approx 1fps" when scrolling on Intel, AMD and Nvidia machines [DOC S14]. That is a user report on one app, not a benchmark, but the official response (GPU by default) is a fact. On the other side, the same release notes record "Disable wgpu feature in cosmic-files-applet. Reduces VRAM usage" [DOC S13], so the GPU path costs memory where it is not needed.

**Strengths.** Mature API and widget set; first-class testing (headless, end-to-end, presets, time travel); debugger; small and clean `Compositor` boundary that only needs raw-window-handle; two production renderers with typed fallback; very active.

**Weaknesses.** No accessibility at all in the toolkit; no real layout engine; governance is one person: 550 commits from 24 authors in six months, of which 445 plus 57 ("Héctor") are Héctor Ramón Jiménez, about 91% [CODE b3-iced (git log --since=2026-05-30)]; still 0.x with breaking changes between minors; a forked winit.

**OS requirements.** Through winit (fork), wgpu with `std, wgsl`, `vello_cpu` (`std, u8_pipeline`), `softbuffer` 0.4, `arboard`. Nothing platform-specific in `core`, `widget` or `runtime` [INFERRED from the manifests]. A new OS therefore needs: a winit backend, a wgpu backend (or a third `Compositor`), and a clipboard/IME story through winit.

### 2.3 libcosmic and the COSMIC desktop

**What the project says.** libcosmic is "A platform toolkit based on iced for creating applets and applications for the COSMIC™ desktop", "Licensed under the Mozilla Public License 2.0", vendoring iced as a submodule (commit `115018b`) rather than depending on the crate [DOC S10]. Its feature list shows the shape of the toolkit: `a11y: Experimental accessibility support`, `wgpu: GPU accelerated rendering with WGPU` with softbuffer as the default software path, `wayland: Wayland-compatible client windows` and `winit: Cross-platform and X11 client window support`, `xdg-portal`, a choice of `smol` or `tokio`, and an `i18n` folder [DOC S10]. It ships `cosmic-theme` and `cosmic-config` crates, an applet API, and templates for applications and panel applets.

**COSMIC as a shipped product.** "The first release, Epoch 1, ships in Pop!_OS 24.04"; the README still calls it "a work in progress with many moving pieces" with "no backwards-compatibility guarantees" for packaging [DOC S11]. Epoch 1 was released 2025-12-11 and follows a rolling model in which "Point releases include new features and bug fixes" (1.0.8 was tagged 2026-02-24) [DOC S13]. Epoch 1.10 was reported on 2026-10-08 [DOC S14]. This makes COSMIC the only complete desktop shipped by a company on a Rust GUI stack on top of Linux (Redox Orbital being the other full-desktop example, on its own kernel).

**Compositor.** cosmic-comp is the "Compositor for the COSMIC desktop environment", GPL-3.0 [DOC S12]. That it is smithay-based is confirmed only indirectly by the release notes line "Update smithay to fix image-copy memory leak" under cosmic-comp [DOC S13]; the README itself lists build tooling only and no feature or protocol list. The release notes also show protocol exposure being extended incrementally ("Expose wl_fixes protocol to clients", 1.0.6) and fix classes of bugs that a compositor must expect ("Fix panic when full-screening windows", "Fix window state preservation for maximized/snapped windows") [DOC S13]. Build dependencies for the desktop are the standard Linux set: libwayland, libinput, libseat, libxkbcommon, udev, dbus, mesa or a third-party libEGL/libGL, optionally libpipewire and libgbm [DOC S11].

**Rendering, text, layout, accessibility, theming.** Inherited from iced with cosmic additions: wgpu or software (softbuffer) per application; cosmic-text; iced's flex; an experimental a11y layer on top of a toolkit that has none itself. Theming is a first-class product feature (`cosmic-theme`, `cosmic-config`, dark/light palettes, accent colours, per-app theming) and is the part of libcosmic that is furthest ahead of upstream iced. I did not read the libcosmic source, so the internals of its a11y and theming implementation are not verified.

**Performance evidence.** The 1.0.8 notes list many application-level performance fixes ("Improve large file load time and memory usage, fixes crash when opening large files", "Wide set of performance improvements" in COSMIC Store, "Parallelize gradient generation") [DOC S13], and the 1.10 change of the Launcher from software to GPU default after ~1 fps scroll reports [DOC S14]. Read together they say: the stack works, but performance was being fixed app by app a year after the stable release. No compositor or toolkit benchmark has been published.

**Strengths.** A real company-funded reference for "OS vendor ships its own toolkit, compositor and apps in Rust": MPL-2.0 toolkit, GPL compositor, xdg-desktop-portal integration, i18n, applets, theming, settings. It proves the iced/winit/wgpu/smithay path can ship an LTS desktop.

**Weaknesses.** Performance problems surfaced in shipped software; accessibility still "experimental" after a stable release; the toolkit vendors a private iced so upstream and downstream drift; documentation of the compositor is thin; libcosmic is not on crates.io under that name (the crates.io API returns no entry), so third-party packaging depends on git.

**OS requirements (for a new OS adopting the same design).** Wayland as the client protocol (cosmic-comp), X11 only through winit, D-Bus for portals and settings, xdg-desktop-portal, libseat/logind-style session management, PipeWire for screencast. It is the least portable of the candidates because it assumes the Linux desktop plumbing.

### 2.4 egui

**What the project says.** "a simple, fast, and highly portable immediate mode GUI library"; "Pure immediate mode: no callbacks"; "egui is a library you call into, not an environment you program for" [DOC S9]. Version 0.37.0 (2026-10-15), MIT OR Apache-2.0 [S22; DOC S9].

**Architecture.** The application runs its GUI code every frame; each widget returns its outcome ("`if ui.button(\"Save file\").clicked() { save(file); }`"); the integration gathers input, runs the GUI code, handles output and renders "the triangle mesh egui produces" [DOC S9]. There is no retained widget tree and no diffing; the cost is paid every frame, and the README is explicit about the consequence: large scroll areas can be slow "since content is laid out every frame". egui "uses a single RwLock for short-time locks on each access of Context data" [DOC S9].

**Rendering.** `epaint` is "a simple 2D graphics API for custom painting"; official integrations are `eframe` (desktop and web, on winit), `egui_glow` (glow) and `egui-wgpu`; "the native demo backend is egui-wgpu (using wgpu)" [DOC S9]. So the GPU path is a tessellated mesh drawn through wgpu or glow; there is no dedicated CPU rasteriser in egui itself — a host that wants software rendering supplies its own texture-present path (softbuffer is the usual answer) [INFERRED, not verified in this pass].

**Text, layout.** Not stated in the README [not verified]. Layout is immediate mode, computed per frame, with regions and closures ("egui prefers to use FnOnce closures passed to a wrapping function") [DOC S9].

**Accessibility.** "egui includes optional support for AccessKit, which currently implements the native accessibility APIs on Windows and macOS", plus "an experimental built-in screen reader" for other platforms including web [DOC S9]. (AccessKit's repository does contain a Unix/AT-SPI adapter [CODE b3-accesskit/adapters/unix], so the README statement understates what the adapter library offers; whether egui's integration enables it was not checked.) Because the tree is rebuilt every frame, the AccessKit update is also rebuilt every frame.

**IME and input.** Not described on the README; not verified.

**Theming.** Style/visuals structs set per frame; no system theme integration described [DOC S9].

**Performance evidence (all author claims, no methodology).** "Responsive: target 60 Hz in debug build"; "For most cases you can expect egui to take up 1-2 ms per frame"; "egui only repaints when there is interaction (e.g. mouse movement) or an animation" [DOC S9]. No hardware, no frame composition, no independent reproduction. The egui demo page I intended to check (`www.emilkris.com/egui/`) did not resolve.

**Stability.** "egui is in active development. It works well for what it does, but it lacks many features and the interfaces are still in flux"; "New releases will have breaking changes"; "If you want something that doesn't break when you upgrade it, egui isn't for you (yet)" [DOC S9].

**Strengths.** Smallest conceptual model of any framework here; excellent for tools, debuggers, inspectors and IDE panels inside an OS; huge install base through game engines; wgpu and glow backends; portable to web.

**Weaknesses.** Immediate mode is a poor foundation for a first-party desktop toolkit: no retained tree for accessibility, text input and virtualisation, full relayout per frame, and a public statement that breaking changes are routine. Text, IME and complex-document support are not design centre.

**OS requirements.** Only through winit (or a web runtime) and wgpu/glow. Nothing else. That also makes it the easiest framework to get running first on a new OS once winit and wgpu work — a useful early bootstrap and diagnostics tool even if it is not the main toolkit [INFERRED].

### 2.5 GPUI (Zed) and the fate of Blade

**What changed.** Zed's history contains commit `af8ea0d6c2`, 2026-02-13, "gpui: Remove blade, reimplement linux renderer with wgpu (#46758)"; the HEAD tree has no `crates/blade*` at all [CODE b3-zed (git log; git ls-tree)]. Blade's crates remain on crates.io (`blade-graphics` 0.9.0, 2026-09-06 [S22]) but their most prominent user has left. Any plan that pairs GPUI with Blade is out of date.

**Architecture (verified in the tree).** GPUI has been split into a core and per-platform crates: `gpui`, `gpui_platform`, `gpui_linux`, `gpui_macos`, `gpui_windows`, `gpui_apple`, `gpui_ios`, `gpui_web`, `gpui_wgpu`, plus support crates `gpui_macros`, `gpui_shared_string`, `gpui_tokio`, `gpui_util` [CODE b3-zed (git ls-tree HEAD crates/)]. `gpui` is published as 0.2.2 (2026-10-30), Apache-2.0, `publish = true` [CODE b3-zed crates/gpui/Cargo.toml; S22]. Inside `gpui/src/platform/` sit the platform-neutral pieces: `app_menu.rs`, `keyboard.rs`, `keystroke.rs`, `layer_shell.rs`, `popup.rs`, `platform_info.rs`, `scap_screen_capture.rs`, `test.rs`, `threaded_dispatcher.rs`, `visual_test.rs` [CODE b3-zed (git ls-tree)]. The internal reactive model (entities, views, per-frame element rendering) is well known from the project's documentation, but I did not read it in this pass and do not rely on it here.

**The important fact for an OS builder: GPUI does not use winit.** It has its own platform layer. On Linux, `gpui_linux` depends directly on `calloop` 0.14.3 (the event loop), `wayland-client` 0.31.11, `wayland-cursor`, `wayland-protocols` 0.32.9 with the `-plasma` and `-wlr` families, `xkbcommon`, `accesskit_unix`, `ashpd` (portals), and an `xim` fork for X11 input methods, with X11 as a second window system [CODE b3-zed crates/gpui_linux/Cargo.toml]. The cost of this independence is visible: two window systems, a protocols surface that includes wlr-protocols and Plasma protocols, an XIM implementation, and a hand-rolled Wayland client. It is exactly the surface that winit and `smithay-client-toolkit` maintain for everyone else.

**Rendering.** `gpui_wgpu` renders through wgpu with `features = ["std", "metal", "gles", "vulkan", "wgsl", "webgpu"]` on Linux and FreeBSD, and a `webgl` build for the web [CODE b3-zed crates/gpui_wgpu/Cargo.toml]. It has its own line-layout benchmark (`benches`, `layout_line`, validated "with the same Naga revision that wgpu uses at runtime") [same]. Apple and Windows platforms use their native graphics APIs directly through the platform crates (not read in detail). After five years of a home-grown graphics abstraction, GPUI converged on wgpu — evidence that even a well-funded application finds a private graphics layer not worth carrying [INFERRED].

**Text.** `cosmic-text` 0.19.0 with `swash`, `font-kit` ("only needed on platforms with multiple font sources (e.g. Linux)"), `unicode-bidi`, `unicode-segmentation` [CODE b3-zed crates/gpui_wgpu/Cargo.toml]. Layout is GPUI's own; the Taffy README lists "Zed (via the GPUI UI framework)" among its users [DOC S21], so at least part of Zed's layout goes through Taffy.

**Accessibility.** `accesskit_unix` is an optional dependency of `gpui_linux`, and the `gpui` example list contains an `a11y` example [CODE b3-zed (Cargo.toml files)].

**Governance and bus factor.** GPUI is developed inside the Zed monorepo by Zed Industries for one product (the Zed editor). Its API is subordinate to the editor's needs, the crate is published but the platform crates are internal, and the Linux platform is not the vendor's primary platform. The commit that removed Blade is an example of large internal change driven by product needs.

**Strengths.** Proven at scale for a very demanding, GPU-rendered, text-heavy application; a clean core/platform split; wgpu-based; AccessKit on Linux; a built-in visual test harness; published on crates.io.

**Weaknesses.** Not a general-purpose toolkit (no desktop widget set for an OS); own windowing stack that an OS would have to port in full; heavy dependency footprint (ashpd, xim, wayland-protocols families); documentation aimed at Zed contributors; no stable API.

**OS requirements.** A Linux-like environment: calloop's needs (fd readiness and timers), Wayland client sockets with fd passing, X11/XCB, XIM, xdg-desktop-portal and D-Bus (ashpd), fontconfig-class font enumeration (font-kit), plus wgpu's loader assumptions. Porting GPUI natively to a non-Linux kernel means writing a `gpui_<os>` platform crate that re-implements `gpui_platform`'s contract (13 `fn` items appear in `gpui_platform.rs`; the full trait lives in `gpui/src/platform`, not read) [CODE b3-zed crates/gpui_platform/src/gpui_platform.rs].

### 2.6 Slint

**What the project says.** Slint is a declarative UI toolkit with its own `.slint` language, a Rust API, and bindings for C++, Node, Python and WebAssembly (`api/cpp`, `api/node`, `api/python`, `api/rs`, `api/wasm-interpreter`) [CODE b3-slint (tree)]. Repository version 1.20.0; published 1.19.1 on 2026-11-24; MSRV 1.95; edition 2024 [CODE b3-slint/Cargo.toml; S22]. The Cargo license expression is `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0` [CODE b3-slint/Cargo.toml].

**Licence — the decisive issue for an OS.** The repository's `LICENSE.md` states the three options: a Royalty-free License that "Permits use in proprietary desktop, mobile, and web applications at no cost. Use in embedded systems is excluded"; GPLv3; and a Commercial license [CODE b3-slint/LICENSE.md]. The Royalty-free text (version 2.0) grants a right "to use, reproduce, make available, modify, display, perform, distribute the Software as part of a Desktop, Mobile, or Web Application", requires an attribution (the `AboutSlint` widget or the badge), and then limits it: "The License does not permit to distribute or make the Software publicly available alone and without integration into an Application"; "does not permit the use of the Software within Embedded Systems"; and, crucially, "does not permit the distribution of Application that exposes the APIs, in part or in total, of the Software" [CODE b3-slint/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md]. Contributions are MIT-0, so the copyright situation is designed to let SixtyFPS GmbH relicense [CODE b3-slint/LICENSE.md].

What this means for an OS [INFERRED from the licence text; I am not a lawyer and this is not legal advice]: a first-party UI *library* that the OS ships to third-party application developers is exactly "an application that exposes the APIs of the Software". Under the Royalty-free option that is not permitted. Under GPLv3 it is permitted only if every application that links the toolkit (all first-party apps, and every third-party app) is distributed under GPL-compatible terms — which no general-purpose OS ecosystem imposes on its developers. The remaining route is a Commercial licence negotiated with Slint for the right to redistribute the toolkit as part of an SDK. Slint is therefore not a permissive foundation for an OS SDK; it is a commercial product with a free-application option. It remains attractive for closed device UIs under commercial licence.

**Architecture.** The `.slint` markup is compiled by `internal/compiler` (or interpreted by `internal/interpreter`); `internal/core` holds the item tree, property system, input, layout and rendering abstractions; renderers and backends are separate crates [CODE b3-slint (tree)]. The platform boundary is a `Platform` trait (creating window adapters, running the event loop, clipboard, text style) plus a `WindowAdapter` trait with `window`, `set_visible`, `position`, `set_size`, `size`, `request_redraw`, `renderer`, `update_window_properties`, `set_mouse_cursor`, `input_method_request`, `handle_focus_change`, `window_handle_06`, `display_handle_06` [CODE b3-slint/internal/core/api.rs:Platform; b3-slint/internal/core/window.rs:WindowAdapter]. Backends: `winit`, `android-activity`, `qt`, `selector`, `testing`, and **`linuxkms`** [CODE b3-slint/internal/backends]. `linuxkms` is a direct KMS backend: `drm` 0.14, optional `gbm` 0.18, `libinput` via the `input` crate, `xkbcommon`, `nix`, calloop, with a fullscreen window adapter [CODE b3-slint/internal/backends/linuxkms/Cargo.toml]. It is the closest existing precedent for "a toolkit talking straight to a kernel display interface without X11 or Wayland".

**Rendering.** Four renderer families: `femtovg` (Skia-based GL), `skia`, `software`, and `anyrender`, which can drive wgpu 29 or 30 (the manifest carries both `wgpu-29`/`wgpu-30` and `wgpu-hal-29`/`wgpu-hal-30` aliases) and other sinks; `softbuffer` 0.4.4 is available for software presentation [CODE b3-slint/Cargo.toml; internal/renderers]. Skia means a large C++ binary in the stack; the software renderer is pure Rust [not verified].

**Text and layout.** `rustybuzz` 0.20 (shaping), `swash` 0.2.7, `skrifa` 0.49, `fontique` 0.13 (font enumeration and fallback taken from the Parley project) [CODE b3-slint/Cargo.toml]. Slint has its own layout system in the language (vertical/horizontal boxes, grids, constraints); Taffy's README lists Slint as a user, so flexbox/grid go through Taffy [DOC S21]. Text layout is not Parley's; it is Slint's own on top of rustybuzz.

**Accessibility.** `internal/backends/winit/accesskit.rs` wires AccessKit in the winit backend [CODE b3-slint (tree)].

**Governance.** The most corporate and highest-velocity project in the survey: 3,730 commits from 116 authors in six months, led by Olivier Goffart (1,138) and Simon Hausmann (940) of SixtyFPS GmbH [CODE b3-slint (git log --since=2026-05-30)]. Professional support, security policy (`SECURITY.md`), LTS-style releases, extensive docs and examples.

**Strengths.** Most mature and best-documented toolkit here; compiled UI language with a live preview and an editor; multi-language bindings; real software renderer and GPU renderers; KMS backend; Android, web and Qt backends; excellent tooling (testing backend with introspection, `mcp_server`).

**Weaknesses.** The licence (above). A custom language is a strategic dependency on the vendor's compiler. Skia in the default GPU path. The Rust API is not the design centre; the `.slint` language is.

**OS requirements.** With winit: winit's needs plus wgpu or Skia. With `linuxkms`: DRM/KMS ioctls, GBM or another allocator, libinput, udev — i.e. a Linux-compatible kernel interface.

### 2.7 Makepad

**What the project says.** "Makepad is an AI-accelerated application and game development environment for Rust": a "cross-platform UI runtime for native and web targets", "a Rust-first framework with a scriptable UI DSL", "GPU-accelerated 2D and 3D rendering", and a live-editable script engine; it "compiles to wasm/webGL, osx/metal, windows/dx11 linux/opengl" [DOC S26]. MIT licence; `makepad-widgets` 1.0.0 was published 2025-05-13 [S22]; development happens on a fast-moving `work` branch that is squashed onto `main` roughly weekly [DOC S26].

**Architecture.** Repository top level: `draw`, `widgets`, `platform`, `xr`, `code_editor`, `tools`, `libs`, `examples`, `apps` [DOC S26]. `platform` is Makepad's own platform abstraction and `draw` its own render stack, targeting each OS's native graphics API directly (WebGL, Metal, DX11, OpenGL on Linux). Neither wgpu nor Skia is used [DOC S26]. It also contains a forward 3D renderer for XR ("making games on Quest") [DOC S26].

**Rendering.** Own shaders and pipelines per API. Linux is served by OpenGL only [DOC S26], which on a new OS would mean a GL driver stack; there is no Vulkan path mentioned. No CPU renderer is described; none verified.

**Text, layout, accessibility, IME, theming.** Not documented on the README and not verified in this pass. The only text-related statement is that the `small` profile "uses smaller fonts" [DOC S26].

**Performance evidence.** None published beyond "GPU-accelerated", "high-performance UI runtime" and wasm size tooling [DOC S26].

**Strengths.** Self-contained (no windowing or graphics middleware); genuinely multi-platform including web, mobile and XR; live scripting; designer tooling (Studio with "AI automation inside Studio to control and inspect UI") [DOC S26]; permissive licence; a real design environment rather than a widget set.

**Weaknesses.** Least documentation of the major frameworks; a DSL-centric, studio-centric workflow that is the opposite of a system-widget library; OpenGL-only on Linux; no accessibility story that I could find; single-vendor direction with a `work` branch that discourages outside contribution [INFERRED from the branching description]. The README's framing has moved toward an AI application builder, away from a general toolkit [DOC S26].

**OS requirements.** Whatever its `platform` layer needs: window creation, an event loop, input, and an OpenGL/EGL-like context [INFERRED]. For an OS this would be a from-scratch platform and GL backend.

**Assessment for an OS [INFERRED].** Interesting as a model for how to write a fully self-contained platform layer, but not a candidate for a first-party accessible desktop toolkit on the evidence available.

**Why the evidence stops here, and what an evaluator should read next.** The eight-clone budget went to the substrate crates and the two licence-critical projects; for Makepad only the README was read. Anyone considering it should read, in the repository: `platform/` for how each OS's event loop and graphics context are created (this is the part an OS would have to replace); `draw/` for the shader and pipeline abstraction (to judge how much of it would need a Vulkan or software backend); the text shaping code; and any accessibility code — none of which the README mentions. Two data points from crates.io: `makepad-widgets` 1.0.0 is the newest version at 2025-05-13, eighteen months before this survey [S22], while the README describes weekly squashes from `work` to `main` [DOC S26]; taken together they say users are expected to track git, not releases.

**Why I rank it low as a foundation [INFERRED].** Every graphics abstraction that thrives in this ecosystem has several independent users — wgpu (Iced, Xilem, egui, Slint, GPUI, Blitz, Floem), Vello (Xilem, Floem, Blitz), tiny-skia (Iced, Floem, softbuffer-adjacent), Parley, Taffy. Makepad's renderer and platform layer have exactly one user, Makepad. That is the same position GPUI's Blade was in before GPUI gave it up for wgpu (§2.5). A new OS that built on Makepad would inherit that single-user abstraction *and* have to port it.

### 2.8 Dioxus Blitz

**What the project says.** "Blitz is currently in a beta state"; it can "render many popular no-JS websites (Wikipedia, (Old) Reddit, etc)" while acknowledging "still many bugs and missing features" [DOC S16]. Dual licensed Apache-2.0 OR MIT; ~4.6k stars, 2,364 commits [DOC S16]. The git version depends on "Dioxus 0.8.0-alpha.3"; the newest `dioxus` on crates.io is 0.8.0-alpha.4 (2026-11-27) [S22].

**Architecture.** Modular crates around a DOM: `blitz-dom` ("style resolution, layout and event handling" using **Stylo** for CSS, **Taffy** for box layout and **Parley** for text layout), `blitz-traits`, `blitz-net` (reqwest), `blitz-paint` (DOM to `anyrender` draw commands), `blitz-html` (html5ever/xml5ever), `blitz-shell` (winit windowing, AccessKit, Muda menus) [DOC S16]. Two front ends sit on top: `blitz` (render HTML/markdown strings, "currently lacks interactivity") and `dioxus-native` (render a Dioxus VirtualDom "with full interactivity support via Dioxus's event handling") [DOC S16]. There is no JavaScript engine, by design; WebRTC, websockets, bluetooth and localstorage are explicitly out of scope [DOC S16].

**Why it matters to an OS.** Blitz is the only project that brings a real browser CSS engine (Stylo, Servo's) to native Rust applications with Parley text and Taffy layout, and it is the conformance test bed for Parley ("Web Platform Tests … can be run against Parley via Blitz's WPT test runner" [DOC S5]). The `anyrender` abstraction it produced ("has moved to its own repo") is now shared: Slint has an `anyrender` renderer and Floem uses AnyRender's Skia [DOC S16; CODE b3-slint/internal/renderers/anyrender; DOC S27]. So Blitz's architectural influence exceeds its own maturity.

**Rendering.** Vello through `anyrender`, with winit windowing [DOC S16]. No CPU renderer mentioned.

**Layout and text.** The most standards-complete combination available: Stylo for style, Taffy (block, flexbox, grid) for layout, Parley for text. This is the "web-grade layout" that Iced, Masonry and GPUI lack.

**Accessibility.** AccessKit in `blitz-shell` [DOC S16].

**Governance.** Dioxus Labs; active but pre-1.0 and tied to an alpha of Dioxus. The non-interactive `blitz` crate and the interactive `dioxus-native` crate split signals an API still in motion.

**Strengths.** Web-engine layout and CSS in pure Rust; AccessKit; shares its components with the rest of the ecosystem.

**Weaknesses.** Beta; bugs and missing features by its own account; tied to Dioxus's alpha cycle; only one renderer.

**OS requirements.** winit plus Vello/wgpu. Same as the Linebender stack.

**Cost of the web-engine parts.** Stylo is Servo's CSS engine, so the dependency tree carries a large slice of a browser engine (style, selectors, cssparser, system-font hooks); `blitz-net` adds reqwest with its TLS stack. I did not measure build time or binary size, and none is published on the README. For an OS this is real: a settings panel should not need an HTTP client to render. The counter-argument is that Stylo gives correct CSS cascade, selectors, media queries and variables for free [DOC S16 lists "Advanced CSS (complex selectors, media queries, css variables)" among goals].

**Where it could fit an OS [INFERRED].** Not as the base toolkit — beta, one renderer, Dioxus-alpha coupling — but as the *rich-content* component of a first-party toolkit: HTML and Markdown for help, documentation, mail and inline rich text, rendered by the same Parley text and Taffy layout the rest of the toolkit uses, so fonts, shaping and accessibility stay consistent. Blitz's `blitz-paint` → `anyrender` split is what makes that plausible; its own README notes the abstraction "has moved to its own repo" [DOC S16], and Slint and Floem already consume it. Downloads of a Browser UI exist for Windows, macOS, Linux and Android [DOC S16]; no other language bindings yet.

### 2.9 Floem (Lapce)

**What the project says.** "A native Rust UI library with fine-grained reactivity and great ergonomics", inspired by Xilem, Leptos and rui; "The project is still maturing. We will make occasional breaking changes and add missing features on our way to v1" [DOC S27]. MIT; ~4.4k stars, 1,038 commits [DOC S27]. crates.io shows `floem` 0.2.0 last updated 2024-11-14 [S22], so the published crate is two years old and users are presumably expected to consume git revisions (not verified).

**Architecture.** Reactive primitives modelled on `leptos_reactive`; "Its view tree is created a single time", so there is no per-render view generation [DOC S27]. Views are retained, and fine-grained signals drive updates. The repository contains `skia`, `vello`, `vger`, `tiny_skia`, `renderer` and `ui-events-winit` directories [DOC S27] — the last being Linebender's shared event crate (`ui-events-winit` 0.3.0 from `endoli/ui-events`, also used by Masonry) [S22; CODE b3-xilem/Cargo.toml].

**Rendering.** "Cross-platform GPU rendering via wgpu using vger or vello, as well as an option using AnyRender's GPU-backed Skia renderer. Without a GPU, a CPU fallback powered by tiny-skia will be used" [DOC S27]. That is the right shape for an OS (GPU plus CPU fallback from the same widget code), and Floem is the only framework in this list that states it as a design feature in so many words.

**Layout.** "Using Taffy, the library provides the Flexbox and Grid layout systems, which can be applied to any View node" [DOC S27]. Taffy's README lists "Lapce (via the Floem UI framework)" as a user [DOC S21].

**Text.** Not described on the README; there is an `editor-core` directory, and Floem drives Lapce's editor, so rich text editing exists in practice [DOC S27; INFERRED].

**Accessibility.** Not mentioned on the README; not verified.

**Features.** Theming with classes, transitions and keyframe animations with spring easing, "a browser-style element inspector", light/dark global themes, localisation via Fluent [DOC S27].

**Performance evidence.** Only the architectural claim that building the view tree once avoids "view-generation bottlenecks" [DOC S27]. No numbers.

**Governance.** Lapce team (also Lapdev); a second product-driven toolkit, like GPUI, but with a permissive and more conventional dependency set (winit, wgpu, Taffy).

**Strengths.** Fine-grained reactivity with a retained tree; Taffy; three GPU renderers and a CPU fallback; inspector; animation.

**Weaknesses.** Pre-1.0; stale crates.io releases; small team; documentation thin; unverified accessibility.

**OS requirements.** winit, wgpu, tiny-skia (pure Rust). A winit backend and a wgpu backend are enough.

**Reactive model, compared.** Floem is the clearest alternative to Xilem's approach in this survey. Xilem rebuilds a lightweight view tree on every update and diffs it (§2.1); Floem builds the view tree once and lets fine-grained signals propagate changes into it, the Leptos/Solid model [DOC S27]. Both avoid the per-frame work of immediate mode. They differ in where the cost lands: diffing scales with view-tree size ("when the tree becomes large it can create performance issues" [DOC S7]), signals scale with the number of live subscriptions and put the burden on the developer to keep them clean. Neither project has published measurements, so the choice cannot be settled on evidence; for a first-party toolkit it is a matter of which model the OS's app developers find easier to reason about.

**Evidence from the field.** Floem is the toolkit of Lapce, an IDE — a workload with heavy text layout, trees, a terminal emulator and plugins, which exercises a toolkit harder than most desktop apps. Its sharing of `ui-events-winit` with Masonry (both consume `endoli/ui-events` 0.3.0 [CODE b3-xilem/Cargo.toml; S22]) shows that a framework-neutral event vocabulary is already emerging in this ecosystem, and an OS's native winit backend should produce exactly those event types.

### 2.10 Freya

**What the project says.** "a cross-platform, native, declarative GUI library for Rust"; "Starting 0.4 Freya does no longer use Dioxus, instead it uses its own reactive core" (0.1–0.3 were "based on the core crates of Dioxus"); components re-render "when state changes" [DOC S25]. MIT; stable `freya = "0.5"`, pre-release 0.6.0-alpha.3 (2026-11-29 on crates.io, stable line 0.5.4) [DOC S25; S22].

**Architecture.** Component model with its own reactive core; "any type implementing `Component` works, and the root app can just be a function" [DOC S25]. State management is channel-based ("only receive updates when data is mutated and notified through their channel") [DOC S25].

**Rendering.** Skia through rust-skia ("thanks to rust-skia's author for prebuilt binaries") [DOC S25]. This makes Freya dependent on a large prebuilt C++ library for every target — a serious obstacle for a new OS, which would have to cross-compile Skia for it. "Incremental rendering" is credited to a contributor [DOC S25]. CPU and GPU are both Skia's own backends.

**Text, layout.** Not described in the README. Freya provides rich-text editing (cursor management, selection, virtualisation, a code editor built on Rope and tree-sitter) [DOC S25], so text handling is substantial. Whether layout is Taffy is not verified.

**Accessibility.** An `a11y_id` pattern appears in the examples and a contributor is thanked for "improvements in accessibility and rendering" [DOC S25]; the mechanism (AccessKit or other) is not verified.

**Platforms.** Desktop, Android, and a web target implied by tags; winit not mentioned on the README [DOC S25]. A `hotpath` integration badge suggests performance profiling in CI [DOC S25].

**Performance evidence.** None published beyond the incremental-rendering credit.

**Governance.** Essentially one maintainer (marc2332) with contributors; active through 2026.

**Strengths.** Declarative and approachable; strong text-editing features; active.

**Weaknesses.** Skia dependency; single-maintainer; small ecosystem; API still moving (0.6 alpha).

**OS requirements.** Skia's: OpenGL/Vulkan/ANGLE backends and their build complexity, plus whatever windowing it uses (winit by background knowledge, not verified).

**Release facts.** crates.io lists `freya` 0.6.0-alpha.3 published 2026-11-29, the day before this survey, with 0.5.4 as the newest stable [S22]; the README's install section offers `"0.5"`, `0.6.0-alpha.3`, or a git dependency [DOC S25]. A known caveat on the README is compile trouble on `windows-gnu` [DOC S25].

**Why Skia is decisive against it for a new OS [INFERRED].** rust-skia distributes prebuilt binaries for mainstream targets; for a new `target_os` none exists, so Skia's C++ build (which itself needs a working C++ toolchain, libjpeg, libpng, libwebp, ICU data and a GL or Vulkan header set) must be cross-compiled before the first window appears — a dependency of a different order from a pure-Rust renderer. Skia also brings its own text shaping and font management underneath Freya, so the OS's font configuration and accessibility text would run through a second stack. Freya is a good choice on established platforms; on a new kernel it moves the critical path into C++.

**What would change the assessment.** A renderer trait that admits a pure-Rust backend (Vello, tiny-skia) with Skia as an option, and a documented accessibility mechanism. Neither is described on the README.

### 2.11 Orbclient and Orbital (Redox OS)

**What the project says.** Orbclient is "The Orbital Client Library. Compatible with Redox and SDL2 (on Linux and Macos)", a mirror of a GitLab repository, MIT, usable with or without `std` (it is used by UEFI firmware tools) [DOC S28]. Orbital is Redox's default desktop environment: it has "a display server, window manager, wallpaper daemon, effects compositor, image viewer and basic terminal" [DOC S29]. It is "not advanced like X11 and Wayland yet but enough to port most Linux/BSD programs", and "Compared to Wayland, Orbital has one protocol server implementation" [DOC S29]. Its security model is Wayland-like: "a GUI program cannot read input events or the content (framebuffer) from windows of other GUI programs" [DOC S29].

**Graphics.** "As we don't support 2D/3D hardware acceleration yet, we use LLVMpipe to support OpenGL and Vulkan applications for CPU rendering"; Orbital "supports the user-space side of Linux DRM API (libdrm C library and Rust equivalent) to ease porting to Redox's GPU driver API"; the page claims Orbital "had the fastest native software rendering performance" (no methodology given) [DOC S29]. GPU drivers are immature ("we don't have GPU drivers yet", partial Intel mode-setting) [DOC S29].

**Ecosystem evidence.** Redox ports GUI programs by moving them to winit (Rust) or liborbital (C/C++); listed supported libraries: winit, softbuffer, Slint, Iced, egui, SDL1.2, SDL2, Mesa's OSMesa [DOC S29]. I verified three of these in code. (1) winit has a first-class `winit-orbital` crate, 1,584 lines in total (`event_loop.rs` 904, `window.rs` 517, `lib.rs` 137), selected by `cfg(target_os = "redox")` in the facade and built on `libredox`, `orbclient` and `redox_event` [CODE b3-winit/winit-orbital; b3-winit/winit/Cargo.toml]. (2) Its window exposes `RawWindowHandle::Orbital` and `RawDisplayHandle::Orbital` [CODE b3-winit/winit-orbital/src/window.rs]. (3) Many `Window` methods are no-ops or unsupported: `set_cursor`, `set_window_icon`, `request_ime_update`, `focus_window`, `show_window_menu`, `set_blur` [CODE b3-winit/winit-orbital/src/window.rs], which shows the protocol's ceiling: no IME, no cursor images, no window icons. softbuffer's platform table lists Orbital and notes "Orbital requires nightly Rust" [DOC S8]; winit's README likewise: "Redox OS is also not covered by this MSRV policy, as it requires a Rust nightly toolchain to compile" [DOC b3-winit/winit-core/README.md].

**The Orbital precedent, read carefully.** It shows both halves of the trade. A small, clean, single-implementation display protocol was enough to get winit, softbuffer and several toolkits running on a new kernel — a real achievement and a proof that the winit-core/`rwh_06` seams work. It also shows the ceiling: years in, there is no hardware acceleration, GL and Vulkan run through LLVMpipe, and the windowing feature set is the minimum. Orbclient's GitHub mirror shows 34 stars and 527 commits [DOC S28].

**Text, layout, accessibility.** A bundled unifont bitmap font; no shaping, no layout engine, no accessibility API [DOC S28; INFERRED from the winit backend's unsupported list].

**OS requirements (what Orbital needs from Redox).** The winit backend uses `redox_event::EventQueue` with `EventFlags::READ` subscriptions and a wake socket for timeouts, and `orbclient::Window` for surfaces [CODE b3-winit/winit-orbital/src/event_loop.rs]. That is: an fd-based event multiplexer with timeout sources, and a display service that maps framebuffers into clients.

**How the winit backend grew (from winit's own changelog).** Orbital support arrived in winit 0.28 ("Added Orbital support for Redox OS" [DOC b3-winit/winit/src/changelog/v0.28.md]). Version 0.29 then filled in window-management methods one by one — `set_cursor_grab`, `set_cursor_visible`, `drag_window`, `drag_resize_window`, `set_transparent`, `set_visible`, `set_resizable`, `set_maximized`, `set_decorations`, `set_window_level`, `DeviceEvent::MouseMotion`, modifier-changed events [DOC b3-winit/winit/src/changelog/v0.29.md] — and 0.31 added `fullscreen`, `MonitorHandle::name()`, `pump_app_events`, more scancodes, `EINTR` handling on the event socket and logical-key reporting [DOC b3-winit/winit/src/changelog/v0.31.md]. The backend was split into its own crate on 2025-05-21 ("Split Orbital backend out into `winit-orbital` (#4243)") [CODE b3-winit (git log -- winit-orbital)], with 28 commits touching that directory in total. This is the realistic curve for a new OS's backend too: a first frame quickly, then a long tail of window-management details supplied as applications hit them.

**What Orbital demonstrates and what it does not.** It demonstrates that `winit-core`'s traits plus an `rwh_06` handle variant are enough to bring winit, softbuffer and several toolkits to a new kernel with about 1,500 lines. It does not demonstrate a GPU path, an input-method path, or accessibility, none of which the backend implements (§3.1). Whether that is a limit of Redox's driver work rather than of the Orbital protocol I cannot tell from the sources I could reach [not verified].

## 3. Platform substrate analysis

This is the part that matters for the OS. Every framework above reaches the system through four seams: **winit** (windows and events), **wgpu** or a similar graphics abstraction (GPU), **AccessKit adapters** (assistive technology), and — for the compositor — **smithay** on **wayland-rs**. Below each I list the trait surface I read, the OS services it presumes, and the measured size of the precedent that shows what a port costs. Sizes marked [INFERRED] are my estimates from those precedents, not measurements of a port.

### 3.1 winit (0.31.0-beta.4 at HEAD; stable 0.30.13; Apache-2.0; MSRV 1.88)

**Structure.** `winit-core` (7,935 lines) holds the platform-independent traits and types; `winit-common` (3,178) is shared Linux code (xkb keymap handling, CSD positioner, text helpers); each platform is its own crate: `winit-wayland` 10,490, `winit-x11` 11,771, `winit-win32` 13,099, `winit-appkit` 8,752, `winit-web` 7,794, `winit-orbital` 1,558, plus `winit-android` and `winit-uikit` [CODE b3-winit (find <crate>/src -name '*.rs' | xargs wc -l)]. The facade (`winit`, 824 lines) picks one with `cfg` and emits `compile_error!("The platform you're compiling for is not supported by winit")` otherwise [CODE b3-winit/winit/src/platform_impl/mod.rs].

**Trait boundary.** Three traits define a platform [CODE paths given per item]:

- `EventLoopProvider` — `run_app<A: ApplicationHandler + 'static>(self, app)`, `create_proxy`, `owned_display_handle`, `listen_device_events`, `set_control_flow`, `create_custom_cursor` [CODE b3-winit/winit-core/src/event_loop/mod.rs:EventLoopProvider]. The documented loop is: `new_events`, `can_create_surfaces`, `proxy_wake_up`, window/device events, `RedrawRequested` for pending redraws, `about_to_wait`, then wait. `ControlFlow` is `Wait`, `WaitUntil` or `Poll`.
- `ActiveEventLoop` — `create_window(attrs) -> Result<Box<dyn Window>, _>`, monitors, theme, `exit`, clipboard and drag-and-drop through the **data transfer API** (`DataTransfer`, `DataTransferSend`, `start_drag`, `primary_selection_ext`) [same file]. The data-transfer API is new in 0.31 ("Add `ActiveEventLoop::clipboard` and `set_clipboard` … implemented on Wayland, X11, macOS and Windows" [DOC b3-winit/winit/src/changelog/v0.31.md]).
- `Window` — about 73 `fn` items in `window.rs`: id, scale factor, sizes and positions, visibility, decorations, fullscreen, level, icon, IME (`set_ime_allowed`, `set_ime_cursor_area`, `request_ime_update(ImeRequest)`, `ime_capabilities`), focus, theme, cursor, grabs, `drag_window`, `drag_resize_window`, `show_window_menu`, monitors, and the `rwh_06` `window_handle` / `display_handle` [CODE b3-winit/winit-core/src/window.rs:Window]. Many have default no-op bodies.
- `EventLoopProxyProvider::wake_up` for cross-thread wake-ups, and extension traits `EventLoopExtRunOnDemand`, `EventLoopExtRegister`, `EventLoopExtPumpEvents` (`pump_app_events` returning `PumpStatus`) so hosts that own their own loop can embed winit's [CODE b3-winit/winit-core/src/event_loop/{run_on_demand,register,pump_events}.rs].

**Event-loop assumptions.** One event loop on one thread that owns window creation; `run_app` consumes the loop; redraws are coalesced and delivered per window after input; the host must be able to block until an event, a timeout, or a proxy wake-up. There is no assumption about *how* the platform waits — the Orbital backend waits on a `redox_event::EventQueue`, the Linux backend on calloop (`calloop = "0.14.3"` [CODE b3-winit/Cargo.toml]).

**What adding a backend involves.** (1) a `cfg` alias in `winit/build.rs` keyed on your `target_os` (today: `orbital_platform: { redox }`, `x11_platform`, `wayland_platform`, …); (2) a `winit-<os>` crate implementing the three traits and re-exported as `platform` in `winit/src/platform_impl/mod.rs`; (3) a target-specific dependency block in `winit/Cargo.toml`; (4) key handling: map the OS key codes to `winit_core::keyboard::{KeyCode, PhysicalKey, NamedKey}` (the Orbital backend does this with a hand-written scancode table, 100 lines) [CODE b3-winit/winit-orbital/src/event_loop.rs:convert_scancode]; (5) raw handles: return a `RawWindowHandle`/`RawDisplayHandle` variant that the renderer stack understands.

**Precedent and size.** `winit-orbital` is 1,558 lines for a complete but minimal backend (no IME, no cursor images, no icons, no clipboard: `set_cursor`, `set_window_icon`, `request_ime_update`, `show_window_menu`, `set_blur` are no-ops [CODE b3-winit/winit-orbital/src/window.rs]). A full desktop-class backend is 8,000–13,000 lines (appkit 8,752, web 7,794, wayland 10,490, x11 11,771, win32 13,099) [CODE, measured as above]. So: [INFERRED] a new-OS winit backend is ~1.5–3k lines for a first frame and ~8–12k for parity with Windows or macOS, the bulk being IME, drag-and-drop, clipboard formats, popups/positioners, custom cursors, and multi-monitor scale handling.

**OS services a winit backend needs.** An fd readiness multiplexer with timeouts and a wake-up channel; a window object with properties and a resize/RedrawRequested protocol; input events (scancodes + a keymap, relative and absolute pointer motion, buttons, wheel with horizontal and pixel deltas, touch, tablets); a text-input/IME channel (preedit, commit, delete-surrounding, cursor rectangle); clipboard, primary selection and drag-and-drop with MIME-like types; monitor enumeration, scale factor and theme changes; cursor shapes and custom cursor images; popups with positioners (xdg_positioner semantics — winit now exposes this on every platform [DOC b3-winit/winit/src/changelog/v0.31.md]); and a surface handle for the graphics API.

### 3.2 wgpu (30.0.2 published 2026-11-12; HEAD 30.0.0+; MIT OR Apache-2.0; MSRV 1.87 for crates, 1.95 for the workspace)

**Structure.** `wgpu` (public API and the dispatch layer), `wgpu-core` (validation, resource tracking, queues), `wgpu-hal` (the backends), `wgpu-types`, `naga` (shader translation: WGSL in, SPIR-V/GLSL/HLSL/MSL/Metal out), `wgpu-naga-bridge`, `wgpu-sync`, `wgpu-core-remote` [CODE b3-wgpu (tree)]. `GOVERNANCE.md` and a `release-checklist.md` exist in the repository.

**HAL backends.** Only four real ones plus a stub: `vulkan` 17,366 lines, `gles` 11,904, `metal` 10,213, `dx12` 11,064, `noop` 922 [CODE b3-wgpu/wgpu-hal/src (find … | xargs wc -l)]. **There is no CPU backend.** The `noop` backend "performs no rendering or computation", its textures "do not store any texels" and "there are no compatible surfaces" [CODE b3-wgpu/wgpu-types/src/backend.rs]. CPU rendering in this ecosystem is always done by separate 2D rasterisers (vello_cpu, tiny-skia) presented through softbuffer or a CPU-composited surface, never through wgpu.

**HAL trait surface.** `wgpu-hal/src/lib.rs` is 3,339 lines and declares 141 `fn` items of which about 16 have default bodies. The `Api` trait binds about twenty associated types (Instance, Surface, Adapter, Device, Queue, CommandEncoder, CommandBuffer, Buffer, Texture, SurfaceTexture, TextureView, Sampler, QuerySet, Fence, BindGroupLayout, BindGroup, PipelineLayout, ShaderModule, RenderPipeline, ComputePipeline, RayTracingPipeline, PipelineCache, AccelerationStructure) [CODE b3-wgpu/wgpu-hal/src/lib.rs:Api]. `Instance::init` and `create_surface(RawDisplayHandle, RawWindowHandle)`; `Surface::{configure, acquire_texture(timeout, fence), discard_texture, unconfigure}`; then `Device` (resource creation, pipeline compilation, memory mapping), `Queue` (`submit`, `present`), `CommandEncoder` (render, compute, ray-tracing passes, copies) [same file]. A HAL backend is essentially a complete implementation of a WebGPU-class API over a driver.

**How backends are wired.** `wgpu_core::Instance::new` adds the compiled-in backends with `cfg`: `#[cfg(all(vulkan, not(target_os = "netbsd")))] this.try_add_hal(hal::api::Vulkan)`, then Metal, Dx12, Gles, Noop [CODE b3-wgpu/wgpu-core/src/instance.rs:Instance::new]. The `Backend` enum has exactly `Noop, Vulkan, Metal, Dx12, Gl, BrowserWebGpu` — no `Custom` variant [CODE b3-wgpu/wgpu-types/src/backend.rs]. So a third-party HAL cannot be added without patching wgpu-core/wgpu-types, unless it masquerades as an existing variant.

**The supported extension point is above the HAL.** wgpu has a `dispatch` layer with public traits — `InstanceInterface`, `AdapterInterface`, `DeviceInterface`, `QueueInterface`, `ShaderModuleInterface`, `BufferInterface`, `TextureInterface`, `CommandEncoderInterface`, `ComputePassInterface`, `RenderPassInterface`, `SurfaceInterface`, and so on — with 183 `fn` items, 174 of them required (essentially no defaults) [CODE b3-wgpu/wgpu/src/dispatch.rs]; `backend/custom.rs` holds the `Dyn*` wrappers and `backend/webgpu.rs` (4,830 lines) is a full in-tree example of a non-HAL backend [CODE b3-wgpu/wgpu/src/backend]. The changelog keeps a standing "Breaking for custom backends" note and has grown `Texture::from_custom` and `as_custom` over several releases [DOC b3-wgpu/CHANGELOG.md]. So a new OS has two honest options: **(a)** implement the dispatch traits (~174 methods, plus your own validation and resource tracking, which wgpu-core normally provides) — [INFERRED] 10–20k lines for something GPU-complete, comparable in size to a HAL backend plus the slice of wgpu-core you need; or **(b)** provide a **Vulkan** or **GLES/EGL** driver interface on the OS and change nothing in wgpu.

**Loader and dynamic-library assumptions.** The Vulkan backend calls `ash::Entry::load()` — a `dlopen` of the Vulkan loader (`libvulkan.so`) — except on OpenHarmony where it uses `load_from("libvulkan.so")`; failure yields "missing Vulkan entry points" [CODE b3-wgpu/wgpu-hal/src/vulkan/instance.rs:init_with_callback]. The GLES backend does `khronos_egl::DynamicInstance::<EGL1_4>::load_required()` (`libEGL.dll`, `libEGL.dylib`, or the default search on other systems), with a static EGL instance only on Emscripten [CODE b3-wgpu/wgpu-hal/src/gles/egl.rs:init]. `libloading` is a direct dependency of both features [CODE b3-wgpu/wgpu-hal/Cargo.toml]. So wgpu on a new OS needs either a working `dlopen`/`dlsym` with a Vulkan loader and an EGL library, or source patches to link the driver interface statically.

**Window-system binding (WSI).** The Vulkan backend creates `VkSurfaceKHR` only for a fixed set of raw handles — it requests `VK_KHR_xlib_surface`, `VK_KHR_xcb_surface`, `VK_KHR_wayland_surface`, `VK_KHR_android_surface`, `VK_EXT_metal_surface` and the display-extension chain — and comments that for a new platform "VK_KHR_wayland_surface is certainly not going to be available" [CODE b3-wgpu/wgpu-hal/src/vulkan/instance.rs:306–357]. A new OS therefore needs its Vulkan driver/WSI to accept one of the existing handle types, or a patched wgpu-hal with a new `RawDisplayHandle` arm and a vendor WSI extension. This single fact is the strongest technical argument for making the OS's display service Wayland-wire compatible (§4): a Wayland-compatible socket plus a Mesa-class driver stack gives you `VK_KHR_wayland_surface`, wgpu, winit-wayland and smithay without patches.

**New in wgpu that an OS can exploit.** `Queue::present_with_damage` passes the changed regions "as a hint for the compositor", implemented for Vulkan (`VK_KHR_incremental_present`) and EGL (`EGL_KHR_swap_buffers_with_damage`), and `hal::Queue::present` gained a `damage_rects` parameter (2026-11-14) [DOC b3-wgpu/CHANGELOG.md]. If the OS compositor can consume damage hints, a custom backend gets partial presentation for free.

**What wgpu needs from the OS.** Threads and `Send`/`Sync` resources; memory mapping (`dlopen` above; buffer `mapAsync` needs mmap-like semantics); fences or timeline semaphores with CPU waiting; a swapchain with `acquire(timeout)` and vblank-paced `present`; a way to share textures with a compositor (dmabuf-like export with format and modifier, and explicit sync objects); and the loader.

### 3.3 smithay (0.7.0 published 2025-06-24; HEAD 2026-11-29; MIT; MSRV 1.88)

**Size and shape.** 111,438 lines of Rust in `src/`. By subsystem [CODE b3-smithay/src (find <dir> -name '*.rs' | xargs wc -l)]: `wayland/` 34,930 (protocol state machines), `backend/renderer/` 21,244 (gles, pixman, multigpu, glow, element, damage tracking, utils), `backend/drm/` 12,319, input (`backend/input` + `input/`) 9,867, `xwayland/` 8,181, allocator + egl + vulkan 8,349, `desktop/` 5,070, `utils/` 3,959. Features: `backend_drm`, `backend_gbm`, `backend_libinput`, `backend_udev`, `backend_session`, `backend_session_libseat`, `backend_x11`, `backend_winit`, `backend_egl`, `backend_vulkan`, `backend_libei`, `renderer_gl`, `renderer_glow`, `renderer_multi`, `renderer_pixman`, `renderer_test`, `wayland_frontend`, `xwayland`, `use_system_lib` [CODE b3-smithay/Cargo.toml]. Listed system dependencies: libwayland, libxkbcommon, libudev, libinput, libgbm, libseat, xwayland, libEGL, libpixman, libdisplay-info [DOC b3-smithay/README.md]. Sixteen compositors are listed as users, among them COSMIC, Niri, XFce's `xfwl4` and Sudbury ("Compositor designed for ChromeOS") [DOC b3-smithay/README.md].

**Trait surfaces (the part that is portable).**

- `Renderer: RendererSuper` with `TextureId`, `Error`, capabilities; import traits `ImportMem`, `ImportDma`, `ImportEgl`; `ExportMem`; `Blit`; `Offscreen`; and `Frame` — `clear`, `draw_solid`, `render_texture_from_to`, `wait(&SyncPoint)`, `finish() -> Result<SyncPoint>` with damage and opaque-region inputs on every draw [CODE b3-smithay/src/backend/renderer/mod.rs:Frame]. This is a compositing-oriented API: textured quads with damage, not a general scene graph.
- `Allocator::create_buffer(width, height, fourcc: DrmFourcc, modifiers: &[DrmModifier]) -> Buffer` [CODE b3-smithay/src/backend/allocator/mod.rs:Allocator]. The DRM format/modifier vocabulary is baked in (`drm_fourcc::DrmFormat as Format, DrmFourcc as Fourcc, DrmModifier as Modifier`).
- `InputBackend`, generic over 27 associated event types (key, button, axis, motion, absolute motion, three gesture families, touch, tablet, switch) plus a `SpecialEvent` [CODE b3-smithay/src/backend/input/mod.rs:InputBackend]. `LibinputInputBackend` is one implementation [CODE b3-smithay/src/backend/libinput/mod.rs]; `DummyRenderer` exists for tests [CODE b3-smithay/src/backend/renderer/test.rs].
- `ClockSource` with `const ID: ClockId`, implemented with `rustix::time::clock_gettime` (Unix `clockid_t`) [CODE b3-smithay/src/utils/clock.rs]; `Fence` for sync [CODE b3-smithay/src/backend/renderer/sync/mod.rs]; `Session` for seat management [CODE b3-smithay/src/backend/session/mod.rs]; `EGLNativeDisplay` / `EGLNativeSurface` for EGL contexts.

**What is Linux-shaped (not portable).** The DRM output stack is concrete, not abstract: `DrmCompositor`, `DrmOutput`, `DrmOutputManager`, `DrmSurface` (atomic commits, planes) [CODE b3-smithay/src/backend/drm/{compositor,output,surface}] over the `drm`/`drm-ffi` crates; GBM and Vulkan allocators; the EGL and GBM context types; udev and libseat backends. Keymap handling goes through the `xkbcommon` crate 0.9.0 ("Rust bindings and wrappers for libxkbcommon" [S22]) with a `wayland` feature [CODE b3-smithay/Cargo.toml], i.e. the C library. The event loop is calloop 0.14.5; the syscall layer is `rustix` 1.0.7 with the features `event, fs, mm, net, pipe, process, shm, time, param` [same].

**Can the compositor logic be reused on a new OS?** Largely yes, because the protocol state machines do not know about DRM. Everything under `src/wayland/` is written against `wayland-server` dispatch and handler traits that take generic buffers: `BufferHandler`, `DmabufHandler: BufferHandler`, `AsDmabuf` [CODE b3-smithay/src/wayland/{buffer,dmabuf}/mod.rs]. The protocol inventory is the best available checklist for "what a modern desktop needs" [CODE b3-smithay/src/wayland (directory listing)]: compositor, shm, dmabuf, xdg-shell (with dialogs, server-side decorations, toplevel icons and tags), wlr-layer-shell, session-lock, drm-lease, xdg-activation, xdg-foreign, foreign-toplevel-list, presentation, fifo, commit-timing, fractional-scale, viewporter, security-context, content-type, alpha-modifier, `ext-background-effect`, pointer-constraints, pointer-gestures, relative-pointer, pointer-warp, tablet-manager, text-input, input-method, virtual-keyboard and virtual-pointer, keyboard-shortcuts-inhibit, idle-notify, idle-inhibit, image-copy-capture with capture sources, drm-syncobj, single-pixel-buffer, xdg-system-bell, selection (data device, primary, wlr-data-control), xwayland-shell. `desktop/` (`Space`, layer maps, popup grabber) is generic over `SpaceElement`; `backend/renderer/element` (1,842 lines) and damage tracking are generic over `R: Renderer`.

**What a native port takes (no libdrm, no EGL, no libinput).** Implement: a `Renderer` (or adapt `GlesRenderer`, 3,674 lines, to your GL/EGL-equivalent, or write a wgpu-based one); an `Allocator` and `AsDmabuf` over your buffer-sharing mechanism, speaking DRM fourcc/modifier codes; an `InputBackend` over your input devices; an output/present type replacing `DrmCompositor`/`DrmOutput` (4,452 + 1,030 lines of reference for atomic modesetting and frame scheduling) that feeds `RenderElement`s, honours damage, and drives frame callbacks, `wp_presentation` and fifo; a clock with the `clockid_t` semantics presentation-time promises; and a session/seat layer. [INFERRED from the reference implementations' sizes] 6,000–12,000 lines, the wide range being whether you reuse the GLES renderer. That is smaller than wgpu's dispatch surface and far smaller than writing a compositor.

**Caveat.** smithay's release cadence is slow relative to its development: 0.7.0 is from 2025-06-24 while 232 commits from 60 authors have landed since 2026-05-30 [CODE b3-smithay (git log)], so a new OS would consume a git revision, as COSMIC and niri do.

### 3.4 wayland-rs and the Rust backend

Versions: `wayland-client` 0.31.15 (2026-07-22), `wayland-backend` 0.3.17 (2026-08-14) [S22]. smithay depends on `wayland-server` 0.31.13 and `wayland-backend` 0.3.15, and its `use_system_lib` feature is what switches to `wayland-backend/server_system` — i.e. the default build uses the pure-Rust backend and libwayland is optional [CODE b3-smithay/Cargo.toml]. winit's `wayland-dlopen` feature maps to `wayland-backend/dlopen` [CODE b3-winit/winit/Cargo.toml].

**What transport it needs.** I could not read the backend source in this pass (the docs.rs source view and raw GitHub URLs returned 404), so the following is from how smithay and winit use it, not from the backend's own code. The server binds a Unix listening socket by name: `ListeningSocket::bind_auto("wayland", 1..33)` [CODE b3-smithay/src/wayland/socket.rs:ListeningSocketSource::new_auto]. Clients connect to it and exchange a length-prefixed binary message stream with 32-bit object IDs. File descriptors are passed in both directions for `wl_shm` pools and for dmabufs, which on Linux means `SCM_RIGHTS` ancillary data on a `AF_UNIX` stream socket; shared memory is then mapped with `mmap`. [INFERRED; see §6] The OS services this implies: `AF_UNIX`-equivalent stream sockets, fd passing between unrelated processes, mmap of shared memory objects, per-user runtime directory for the socket path, and nothing else — the backend contains no dependency on libwayland, libdrm or udev.

### 3.5 softbuffer (0.4.8; MIT OR Apache-2.0; MSRV 1.71)

"Enables software rendering via drawing an image straight to a window"; "integrates with the raw-window-handle crate"; "does not rely on the GPU or hardware accelerated graphics stack in any way" [DOC S8]. Supported platform marks: Android NDK, AppKit, Orbital, UIKit, Wayland, Web, Win32, XCB, Xlib; "all major desktop platforms that winit uses on desktop are supported"; "Orbital requires nightly Rust" [DOC S8]. It is the standard CPU-fallback presenter under winit (winit's own examples use it [CODE b3-winit/winit/Cargo.toml dev-dependencies]; Iced lists it [CODE b3-iced/Cargo.toml]; Slint uses 0.4.4 [CODE b3-slint/Cargo.toml]). A new OS needs a softbuffer backend that takes a window's raw handle and pushes a pixel buffer — the Orbital backend is the model. [INFERRED] small: hundreds of lines.

### 3.6 raw-window-handle / raw-display-handle 0.6.2 (2024-05-17)

The vocabulary every seam speaks: winit exposes `rwh_06` handles; wgpu-hal's `Instance::create_surface` takes `RawDisplayHandle` and `RawWindowHandle`; Iced's `Compositor` takes `HasWindowHandle + HasDisplayHandle`; AccessKit's winit adapter has an `rwh_06` feature [CODE manifests]. The crate has not been released since 2024-05-17 [S22], and the ecosystem is pinned to 0.6 (winit 0.31 still names its dependency `rwh_06`). A new OS must either add a variant (`RawDisplayHandle::Orbital` shows it has been done for Redox [CODE b3-winit/winit-orbital/src/window.rs]) — which is a breaking change that ripples through every consumer's `match`: wgpu-hal Vulkan and GLES surface creation, softbuffer, AccessKit's adapters, glutin — or reuse an existing variant, which is what a Wayland-compatible OS gets for free (`RawDisplayHandle::Wayland`).

### 3.7 xkbcommon-rs

crates.io `xkbcommon` 0.9.0 (2025-08-09), repository `rust-x-bindings/xkbcommon-rs`, description "Rust bindings and wrappers for libxkbcommon" [S22]. winit uses `xkbcommon-dl` 0.4.2 (the C library loaded at run time) for its Linux backends [CODE b3-winit/Cargo.toml]; smithay uses `xkbcommon` 0.9.0 with the `wayland` feature and lists libxkbcommon among its system dependencies [CODE b3-smithay/Cargo.toml; DOC b3-smithay/README.md]; GPUI's Linux platform depends on it too [CODE b3-zed crates/gpui_linux/Cargo.toml]. Whether 0.9 contains a pure-Rust keymap compiler that can build without the C library I could not verify (the docs.rs landing page showed only an `xkb` module [S23]). For an OS this is a concrete dependency to resolve: XKB keymaps from evdev scancodes, including compose, modifiers, LEDs and `keymap` events to clients, are required by every stack here.

### 3.8 AccessKit (0.25.2, 2026-10-25)

`accesskit` (4,568 lines) defines `Node`, `Role`, `TreeUpdate`, `Action`, and the `ActionHandler` trait with one method, `do_action(ActionRequest)` — "The thread on which this method is called is platform-dependent" [CODE b3-accesskit/accesskit/src/lib.rs:ActionHandler]. `accesskit_consumer` (10,363 lines) retains the tree and applies updates [DOC b3-accesskit/ARCHITECTURE.md]. Platform adapters are "best-effort implementations": `adapters/unix` 2,765 + `adapters/atspi-common` 4,418 (AT-SPI 0.29 over `zbus` 5.19, i.e. D-Bus), `windows` 4,845, `macos` 2,959, `android` 3,632, `ios` 3,540, `winit` 1,059 [CODE b3-accesskit (find … | xargs wc -l; adapters/unix/Cargo.toml)]. Masonry, egui, Slint, Blitz and GPUI(Linux) all feed it. A new OS needs **a new adapter** — [INFERRED from the existing ones] 1,000–5,000 lines that serialise tree updates and actions over the OS's own accessibility IPC — **and** an assistive technology on the other side (a screen reader), without which the adapter has no client. Adopting AT-SPI's D-Bus interface verbatim would let Orca-class readers be ported, at the price of D-Bus.

### 3.9 The minimal OS-service set (consolidated)

| service | needed by | interface shape implied by the code | evidence |
|---|---|---|---|
| threads, mutexes, condvars/futexes, TLS, atomics, unwinding | everything (Rust `std`) | a Tier-3 `std` port with pthread-equivalent semantics | [INFERRED] from every crate requiring `std` |
| `mmap` (anonymous shared and file-backed private), `mprotect` | wl_shm, Fontique's lazy font loading, buffer mapping in wgpu | map by fd; shared writable for client buffers | [DOC S5]; [INFERRED] |
| buffer sharing (dmabuf-like) | wgpu textures, smithay `Allocator`/`AsDmabuf`, `zwp_linux_dmabuf_v1` | allocate(format, modifier) → fd; import into GPU and display; mappable for software clients | [CODE b3-smithay/src/backend/allocator/mod.rs] |
| explicit synchronisation | smithay `Fence`/`SyncPoint`, wgpu fences, `wp_linux_drm_syncobj_v1` | fence fd or timeline that GPU, display and CPU can wait on | [CODE b3-smithay/src/backend/renderer/sync/mod.rs] |
| event loop: fd readiness + timers + wake-up | winit `EventLoopProvider`, calloop (winit, smithay, GPUI) | epoll-like multiplexer; one-shot and periodic timers; cross-thread wake | [CODE b3-winit/winit-orbital/src/event_loop.rs; b3-smithay/Cargo.toml] |
| display mode control and vblank | compositor (DrmOutput replacement), `wp_presentation`, fifo, commit-timing | modeset, page-flip event with monotonic timestamp and sequence, refresh interval, clock id | [CODE b3-smithay/src/wayland/{presentation,fifo,commit_timing}] |
| monotonic and realtime clocks | `ClockSource` (clockid_t), winit `Instant`, timers | `clock_gettime`-equivalent | [CODE b3-smithay/src/utils/clock.rs] |
| input devices | winit, smithay `InputBackend`, libinput replacement | evdev-like records (scancode key events, relative/absolute motion, touch, tablet, switches), hotplug, LEDs | [CODE b3-smithay/src/backend/input/mod.rs] |
| keymap handling | winit, smithay, GPUI | XKB keymaps; today the C library via `xkbcommon-dl`/`xkbcommon` | [CODE manifests] |
| session/seat management | smithay `Session`, logind/libseat replacement | seat acquire/release, VT switch, device access | [CODE b3-smithay/src/backend/session/mod.rs] |
| dynamic loading (`dlopen`/`dlsym`) | wgpu Vulkan and EGL loaders; winit `wayland-dlopen`; smithay EGL | or static-link patches | [CODE b3-wgpu/wgpu-hal/src/{vulkan,gles}] |
| Unix-domain sockets + fd passing | wayland-rs Rust backend, D-Bus if adopted | `AF_UNIX` streams, `SCM_RIGHTS` | [CODE b3-smithay/src/wayland/socket.rs]; [INFERRED] |
| window/display objects and raw handles | winit, softbuffer, rwh | `RawWindowHandle`/`RawDisplayHandle` variant understood by renderers | [CODE b3-winit/winit-core/src/window.rs] |
| accessibility IPC | AccessKit adapter | tree updates out, action requests in | [CODE b3-accesskit/accesskit/src/lib.rs] |
| runtime directory, font directories | socket paths, Fontique/fontconfig | per-user dir, system font path | [DOC S5]; [INFERRED] |

### 3.10 Size of each porting job

| job | measured precedent | estimate for a new OS |
|---|---|---|
| winit backend, first frame | `winit-orbital` 1,558 lines | [INFERRED] 1.5–3k lines |
| winit backend, desktop parity | `winit-wayland` 10,490, `winit-x11` 11,771, `winit-appkit` 8,752, `winit-win32` 13,099 | [INFERRED] 8–12k lines (IME, DnD, clipboard, popups, cursors, scale) |
| wgpu via Vulkan or EGL | zero code if the OS provides a loader and a WSI handle type | 0 lines, but a driver stack is implied |
| wgpu via dispatch traits | 174 required methods; `backend/webgpu.rs` 4,830 lines as an in-tree example of the pattern; HAL backends 10–17k | [INFERRED] 10–20k lines |
| wgpu via HAL | `noop` 922; needs a wgpu-types/wgpu-core patch (no `Custom` backend) | not recommended |
| smithay native backends | `PixmanRenderer` 1,406, `GlesRenderer` 3,674, `DrmCompositor` 4,452, `DrmOutput` 1,030, `LibinputInputBackend` 902 | [INFERRED] 6–12k lines; protocol state machines reused as-is |
| AccessKit adapter | adapters 1,059–4,845 | [INFERRED] 1–5k lines, plus a screen reader |
| softbuffer backend | not measured | [INFERRED] hundreds of lines |
| raw-window-handle variant | `Orbital` variant | small code, large cross-project coordination |
| `std` + `libc`/`rustix` target | out of scope of this report | the dominant cost; everything above presumes it |

## 4. Wayland-wire compatibility as a strategy

"WIRE compatibility" here means: the OS's display service accepts the Wayland protocol (core plus a chosen set of extensions) over a Unix-style socket, so that unmodified clients — toolkits, applications, drivers' window-system bindings — work without source changes. It says nothing about using libwayland, DRM, GBM, EGL or libinput inside the OS.

### 4.1 Pros

1. **The windowing and graphics seams come for free.** `winit-wayland` (10,490 lines) is selected by the build-script alias `wayland_platform: { all(feature = "wayland", free_unix, not(redox)) }` [CODE b3-winit/winit/build.rs] and needs only a Wayland socket; wgpu's Vulkan backend gains a surface through `VK_KHR_wayland_surface`, which its instance code requests by default alongside the xlib/xcb ones [CODE b3-wgpu/wgpu-hal/src/vulkan/instance.rs:306–357]; softbuffer has a Wayland backend [DOC S8]; the raw handles are `RawDisplayHandle::Wayland` / `RawWindowHandle::Wayland`, which every renderer already matches. A custom protocol, by contrast, needs a new winit backend (1.5–12k lines, §3.10), a new rwh variant, a WSI extension, and patches in every renderer.
2. **The compositor side is a solved problem.** smithay's `wayland/` tree (34,930 lines) is a library of protocol state machines that are generic over buffers and renderers (§3.3), and sixteen compositors including a shipping desktop (COSMIC), a ChromeOS project (Sudbury) and an XFCE component build on it [DOC b3-smithay/README.md]. Its conformance harness is in-tree (`compile_wlcs.sh`, `wlcs_anvil`) [CODE b3-smithay (tree)].
3. **"What a modern desktop needs" is already enumerated.** The protocol inventory in §3.3 is the list; a new OS would otherwise have to discover it by omission.
4. **Security model.** Wayland's isolation (a client cannot read other clients' input or pixels) is the model Redox chose to copy for Orbital [DOC S29].

### 4.2 Cons

1. **Surface size and accretion.** smithay implements about 45 protocol modules, and a desktop compositor has to write a handler for most of them [CODE b3-smithay/src/wayland (listing)]. Recent additions show the accretion pattern: `fifo`, `commit_timing`, `alpha_modifier`, `background_effect`, `drm_syncobj`, `image_copy_capture` all address gaps that the 2012 core left open (variable refresh, tearing, opacity hints, blur, explicit sync, screencasting) [same].
2. **Linux-named extensions encode the Linux kernel ABI.** `zwp_linux_dmabuf_v1` speaks DRM fourcc format codes and DRM modifiers and passes device fds; `wp_linux_drm_syncobj_v1` speaks DRM sync objects; smithay's `Allocator` takes `DrmFourcc` and `DrmModifier` directly [CODE b3-smithay/src/backend/allocator/mod.rs; b3-smithay/src/wayland/{dmabuf,drm_syncobj}/mod.rs]. A non-Linux kernel must implement buffers and sync objects that are *semantically* dmabufs and syncobjs — or the clients and drivers that rely on those extensions do not work. In practice this means adopting the DRM format/modifier vocabulary as the OS's own, which is a small price (they are just integer codes with published meanings) but must be decided consciously.
3. **XKB is on the wire.** `wl_keyboard.keymap` carries an XKB keymap string; every client parses it with xkbcommon (C) — the dependency in §3.7 cannot be designed away if unmodified clients are a goal.
4. **Governance.** The protocol is defined by the freedesktop.org/Wayland/Mesa community with reference implementations (Mutter, wlroots, Weston) as the de facto specification. A new OS is a consumer, not a stakeholder; behavioural corner cases (when a frame callback fires, how `xdg_popup` grabs interact with layer-shell) are learned from reference implementations rather than from the XML.
5. **You inherit a client-side stack you do not control** (CSD, xdg-desktop-portal, D-Bus-based services such as screen recorders and input methods) — not required by the protocol, but assumed by most clients.

### 4.3 Required protocol set for a modern desktop (synthesis)

Interface names below are smithay's module names where I read them (`xdg`, `fifo`, `commit_timing`, `session_lock`, `drm_syncobj`, …); exact wire names and version suffixes are from memory of the wayland-protocols XML and are flagged in §6.

Tier 1 — without these nothing works [INFERRED from smithay's inventory and winit's Wayland feature list; CODE b3-smithay/src/wayland; CODE b3-winit/winit/Cargo.toml features]: `wayland` core (compositor, shm, seat with pointer/keyboard/touch, output, subcompositor, data device manager); `xdg-wm-base` (toplevel, popup, positioner); `xdg-decoration`; `wl_shm` with `wl_release`; `zwp_linux_dmabuf_v1` (version 4 feedback); `wp_viewporter`; `wp_fractional_scale_v1`; `wl_seat` capabilities and `wl_data_device` clipboard; `wl_output` with name/description.

Tier 2 — expected of a desktop: `wp_presentation` (presentation-time, the clock contract for frame pacing), `wp_fifo_v1` and `wp_commit_timing_v1` (frame throttling), `wp_linux_drm_syncobj_v1` (explicit sync), `xdg-activation`, `xdg-foreign`, `ext-foreign-toplevel-list`/`foreign-toplevel-list`, `wlr-layer-shell` (panels and overlays), `session-lock`, `wp_primary-selection` (unified `wp_primary_selection`), `wlr-data-control` (clipboard managers), `zwp_pointer-constraints`, `zwp_relative-pointer`, `wp_pointer-warp`, `wp_pointer-gestures`, `zwp_tablet-manager` v2, `zwp_text-input` v3 + `zwp_input-method` v2 (IME), `ext-idle-notify`, `idle-inhibit`, `keyboard-shortcuts-inhibit`, `wp_content_type_v1`, `single-pixel-buffer`, `xdg-system-bell`, `xdg-toplevel-icon`.

Tier 3 — for a complete desktop: `ext-image-copy-capture` with capture sources (screenshots and screencast), `security-context` (sandboxes), `wlr-drm-lease` (VR), `alpha-modifier`, `ext-background-effect`, `xdg-dialog`, `xdg-toplevel-tag`, `virtual-keyboard`/`virtual-pointer` (remote desktop, automation), `pointer-warp`, tearing control (referenced by smithay's fifo and by winit's Wayland popups, not inventoried separately here).

### 4.4 Precedents

- **Redox Orbital** — the counter-example. A small custom protocol with one implementation got winit (1,558-line backend), softbuffer and several toolkits running on a new kernel, and copied Wayland's security model [DOC S29; S8; CODE b3-winit/winit-orbital]. What it did not get, years in, is hardware acceleration: "we don't support 2D/3D hardware acceleration yet, we use LLVMpipe" [DOC S29]. [INFERRED] The Redox page attributes the missing acceleration to absent GPU drivers rather than to the protocol. What is verifiable is the outcome (software rendering; LLVMpipe for GL and Vulkan clients) and the fact that a non-Wayland window system additionally needs its own WSI binding, because wgpu's Vulkan backend only knows the standard surface extensions [CODE b3-wgpu/wgpu-hal/src/vulkan/instance.rs]. The lesson I draw from it: a custom protocol is viable for *windows*, but a Wayland-wire surface is what buys the graphics and compositor software without patches.
- **SerenityOS** — not verified. I could not reach its WindowServer documentation (404 and index-only pages, §7); a search summary claimed that WindowServer "has since been migrated to Wayland protocol", which I could not confirm and do not rely on.
- **Non-Linux Wayland** exists in the smithay user list: an Android app "for running GUI Linux via PRoot and Wayland" and a ChromeOS compositor [DOC b3-smithay/README.md] — small evidence that the wire protocol is not bound to the Linux kernel in practice, although both examples still run on Linux kernels.
- **COSMIC** shows the cost of the Linux-shaped path: libwayland, libinput, libseat, libxkbcommon, udev, dbus, EGL as build dependencies [DOC S11] — a list to shrink, not to copy.

### 4.5 Verdict

Adopt Wayland-wire compatibility for the application-to-compositor protocol, implemented natively: wayland-rs's Rust backend on a Unix-socket transport, smithay's protocol state machines unmodified, a native renderer/allocator/output layer behind smithay's traits, and kernel buffers and sync objects that honour the dmabuf and syncobj semantics (DRM fourcc and modifier codes included). Add OS-specific behaviour as new versioned extensions the way wlroots, KDE, COSMIC (`wl_fixes`) and GTK do, rather than by forking existing ones [DOC S13]. Reserve a thin native fast path (a `winit-<os>` backend is 1.5–3k lines) for the shell itself only if measurement shows the Wayland round-trips matter; the Orbital backend shows how small it can be.

## 5. Recommendation

All of this is [INFERRED] from the evidence above unless a tag says otherwise. It is an engineering judgement, not a measured result.

### 5.1 The stack for a first-party UI library

| layer | recommendation | why | alternative kept in view |
|---|---|---|---|
| windowing and events | **winit**, consuming `winit-core`'s traits; first through the unmodified `winit-wayland` backend on a Wayland-wire display service, with an optional thin native `winit-<os>` backend later | the only windowing layer used by Xilem, Iced, egui, Slint, Blitz, Floem, softbuffer; its 0.31 crate split makes a native backend a supported configuration (Orbital precedent, 1,558 lines) | GPUI-style private platform layer (rejected: 2 window systems, XIM, protocol families to maintain) |
| GPU abstraction | **wgpu over Vulkan** (or GLES/EGL) with a Mesa-class or native driver that supports a Wayland WSI | zero code in wgpu; a dispatch-level custom backend is 174 required methods and 10–20k lines with no CPU backend to gain | custom dispatch backend only if no Vulkan driver will ever exist |
| CPU fallback | **softbuffer + `vello_cpu`** (or tiny-skia where vello_cpu is too heavy) | wgpu has no CPU backend [CODE]; `vello_cpu` is "overall more mature" than Vello GPU [DOC S6]; softbuffer lists Orbital, Wayland, X11 [DOC S8] | Skia software rasteriser (rejected: C++) |
| 2D renderer | **Vello's sparse-strips design**: GPU renderer on wgpu for hardware, `vello_cpu` for software, behind an **in-house command-stream trait** modelled on `imaging`'s `PaintSink` (record, validate, replay) | one widget code base renders on both; `imaging` is the right abstraction but unreleased ("may change") [DOC S4], so do not take it as a dependency yet | Slint FemtoVG/Skia (licence and C++); Iced's quad/triangle pipelines (not a general 2D API) |
| text | **Parley** (Fontique + HarfRust + Skrifa + ICU4X) | pure Rust end to end; shared by Blitz, Slint's font enumeration, Masonry; WPT-tested through Blitz [DOC S5] | cosmic-text (Iced, GPUI: fewer pieces, no independent conformance evidence found) |
| layout | **Taffy 0.16** (block, flexbox, grid) | the cross-team standard: Servo, Bevy, Slint, Blitz, Floem, GPUI [DOC S21]; Masonry's lack of it is a known gap | hand-written per widget (Masonry, Iced) — rejected for a general toolkit |
| accessibility | **AccessKit** core + consumer, with a **new OS adapter** and a first-party screen reader | used by Masonry, egui, Slint, Blitz, GPUI; adapters are 1–5k lines; Iced's zero shows retrofitting is the alternative | building on Iced/libcosmic's "experimental" a11y — rejected |
| retained widget engine | **Masonry's architecture**: retained tree, pass system (event, update, layout, compose, paint, accessibility), `WidgetMut` discipline, `TestHarness` — adopted or forked from `masonry_core`, **not** its widget set as-is | the only Rust engine with accessibility and IME as first-class passes and `unsafe_code = deny` [DOC b3-xilem/masonry/ARCHITECTURE.md; CODE b3-xilem/Cargo.toml] | Iced's `UserInterface` (rejected: no a11y, no layout engine, one maintainer) |
| application model | **Xilem's view-diffing on top, optional**; the first-party apps may use either Xilem or the Masonry driver directly | Xilem's design is sound and its traits are backend-independent (`xilem_core`), but it is "experimental" with 49 commits in six months | Iced's Elm model (good tooling, bus factor 1) |
| compositor | **smithay** protocol state machines + native renderer/allocator/output | 35k lines of protocol logic reused; 16 listed users | writing protocol state machines (rejected) |
| display protocol | **Wayland wire, native implementation** (§4) | buys winit, wgpu WSI, softbuffer, smithay, and unmodified clients | Orbital-style custom protocol (rejected: no GPU path) |

### 5.2 Rationale in one paragraph

The Rust GUI ecosystem has converged, de facto, on one substrate: winit for windows, wgpu for GPU, Parley for text, Taffy for layout, AccessKit for accessibility, Vello or a sibling for 2D, smithay for compositors, and the Wayland wire between them. Every framework in §2 uses at least four of these, and the two that tried to stay outside — GPUI with Blade and its own platform layer, Makepad with its own everything — have either converged (GPUI to wgpu) or stayed isolated. An OS that adopts the substrate inherits the ecosystem: unmodified third-party toolkits and applications from day one, one set of porting jobs (§3.10), and a protocol surface that is already documented. What the OS should own is what no one else can: the retained widget engine's platform integration (theme, fonts, input methods, accessibility adapter), the first-party widget set and design language, the compositor's native backend, and the kernel services in §3.9.

### 5.3 What the OS must provide, in order

1. A Rust `std` target with threads, `mmap`, clocks, Unix sockets with fd passing, an fd-readiness event loop with timers and wake-ups, and `dlopen` (or static-link patches for wgpu). Everything else presumes this. [INFERRED]
2. A Wayland-wire display service implementing Tier 1 of §4.3 on shm only, with a software compositor — enough for winit-wayland, softbuffer, `vello_cpu`, tiny-skia, and therefore every toolkit's CPU path. Reference size: smithay's protocol state machines are reused; the native renderer is modelled on `PixmanRenderer` (1,406 lines) [CODE].
3. Kernel buffer sharing and explicit sync with dmabuf and syncobj semantics, then a Vulkan or GLES driver with a Wayland WSI. This unlocks wgpu, Vello GPU, and GPU compositing. It is the largest external dependency of the whole plan and should be scoped first; Redox's LLVMpipe situation is what "later" looks like [DOC S29].
4. Tier 2 protocols, including `text-input`/`input-method` (IME) and `presentation`/`fifo`/`commit-timing` (frame pacing); XKB keymap handling (resolve the C dependency or accept it).
5. An accessibility IPC and AccessKit adapter, shipped with a screen reader, **before** the first party apps hard-code their trees — Iced and COSMIC show the cost of adding it late.

### 5.4 Risks

- **Vulkan driver availability** on the new OS is the single biggest risk; without it the stack is CPU-only and the GPU half of §5.1 is deferred indefinitely.
- **Linebender bus factor and release cadence**: Xilem/Masonry 0.4.0 is 13 months old, the renderer moved to an unreleased crate, 49 commits in six months, 17 by one person [CODE]. Mitigation: fork `masonry_core` deliberately and treat upstream as a source of ideas, not a dependency; keep Vello/Parley/Taffy as dependencies (they are separately released and widely used).
- **Vello GPU maturity**: "intended to become the primary renderer … as it matures"; the compute renderer "remains an experimental implementation" [DOC S6]. Mitigation: the in-house command-stream trait lets the renderer be swapped (vello_cpu, tiny-skia, a future `imaging_vello`).
- **winit 0.31 is still beta** (`0.31.0-beta.4`, stable line 0.30.13 has no `winit-core` split published — `winit-core`'s max stable version is 0.0.0 [S22]). Pin to a beta or vendor.
- **xkbcommon**: C library on the critical path (§3.7).
- **Protocol surface growth**: every new extension is a handler to write; budget for it.

### 5.5 Alternatives rejected, with the reason on record

- **Iced / libcosmic as the first-party toolkit** — most mature API and tooling, and the only one with a shipping desktop; rejected because core has no accessibility (zero `accesskit` references [CODE]), no layout engine, a forked winit, one maintainer (91% of commits), and shipped software needed a GPU-default switch after ~1 fps reports [DOC S14]. libcosmic's theming, applet and portal work is worth copying.
- **Slint** — best-engineered toolkit here; rejected on licence for an SDK (the Royalty-free option forbids exposing the APIs; GPL would force app licences; Commercial is a vendor negotiation) [CODE licence text].
- **GPUI** — proven in Zed; rejected as a base because it is product-specific, has no desktop widget set, and carries its own windowing stack.
- **egui** — keep it as a bootstrap and diagnostics tool (easiest first GPU app once wgpu works), not as the toolkit.
- **Makepad, Freya, Floem, Blitz** — each interesting (self-contained platform; text editing; fine-grained reactivity with CPU fallback; web-engine layout), none mature enough or documented enough to carry an OS UI; Blitz's Stylo+Taffy+Parley combination is the one to watch for rich document layout.
- **A custom wgpu backend** — 10–20k lines for no CPU gain; only if Vulkan is impossible.
- **A custom display protocol** — the Orbital lesson (§4.4).

## 6. Not verified

Listed so the synthesis does not mistake silence for confirmation.

Performance
- No performance number in this report was reproduced or measured. egui's "1-2 ms per frame" and "target 60 Hz in debug build" are author claims with no hardware or methodology [DOC S9]. Redox's "fastest native software rendering performance" has no methodology [DOC S29]. The COSMIC launcher's "approx 1fps" is one user's bug report; the official fact is only that GPU rendering became the default [DOC S14]. I found no benchmark comparing any two of these toolkits on identical hardware.
- Vello, Parley, Taffy and `imaging` publish no frame-time numbers that I could read; `imaging_wind_tunnel` exists as a benchmark crate but I read no results [DOC S4].

Source not read
- **wayland-rs**: the Rust backend's source (`wayland-backend/src/backend/rs.rs`) was not reached (docs.rs source view, raw GitHub and the GitHub tree URL all failed, §7 S24/S31). The transport description in §3.4 is inferred from smithay's and winit's use of the crate.
- **Vello, Parley, Taffy**: no clone; statements come from READMEs and crates.io metadata only.
- **libcosmic and cosmic-comp**: no source read. That cosmic-comp uses smithay rests on one release-note line ("Update smithay to fix image-copy memory leak") [DOC S13].
- **SerenityOS WindowServer**: documentation unreachable (404; the Documentation index has no WindowServer page) [S17; S33]. Nothing about its protocol is verified, including a search-summary claim that it moved to Wayland.
- **Orbital's protocol internals**: the `display:` / `event:` scheme paths and mmap sharing are inferred from `winit-orbital`'s imports (`libredox`, `orbclient`, `redox_event`) [CODE]; the Redox book chapter with those details returned 404 (§7 S30), and the mirror page I could read does not describe them [S29].
- **GPUI internals**: the entity/view model and the full `Platform` trait (in `gpui/src/platform`, not fetched) were not read; only manifests and tree listings were. Blade's licence was not read.
- **Slint**: only the licence files, manifests, trait signature lines and directory listings were read; which renderer parts are pure Rust, and the full `Platform` trait method list, are not verified.
- **AccessKit 0.25.2's adapter entry point**: `Adapter::new` lives in a file I did not locate; only `ActionHandler` and the adapter sizes were read.
- **Iced**: which CPU renderer shipped in 0.14 (I believe tiny-skia) — the pickaxe search on a blobless clone was started and aborted before producing output; the differences in the `iced-rs/winit` fork were not read.

Facts asserted from general knowledge or weak evidence
- Interface names and versions in §4.3 beyond smithay's module names (e.g. `zwp_text_input_v3`, `wp_content_type_v1`) come from memory of the wayland-protocols XML, not from reading it in this pass.
- Whether `xkbcommon` 0.9 can build without the C libxkbcommon. The crates.io description says "bindings and wrappers" [S22]; the docs.rs landing page shows one module [S23].
- Whether unmodified GTK 4, Qt 6, Firefox or Electron would work on a Wayland-wire OS; I did not examine their protocol needs. They are widely described as Wayland clients, which is all I can say.
- egui's text stack and IME support; whether egui's AccessKit integration enables the Unix adapter.
- Makepad: text, layout, accessibility, CPU rendering, platform needs. Freya: layout engine, accessibility mechanism, windowing layer. Floem: text stack, accessibility, release practice. Blitz: governance beyond the README.
- Licences read from files: winit, wgpu, xilem, iced, smithay, accesskit, slint (and the Royalty-free text), zed's gpui/gpui_wgpu/gpui_linux. All others (egui, Makepad, Floem, Freya, Blitz, Orbclient, softbuffer, Taffy, Vello, Parley) are README or crates.io statements.

Method caveats
- Activity counts are commit counts over a six-month window and include bots (`renovate[bot]` is the fifth-largest committer in wgpu and contributes to Slint's count), so they overstate human effort; they say nothing about code quality.
- Line counts include comments and blank lines. "Non-example" counts exclude `examples/` directories.
- The `Window` trait "about 73 `fn` items" and the dispatch "174 required of 183" are regex counts over whole files and include non-trait `fn` items; the trait's true size is somewhat smaller.
- `winit-core`'s crates.io `max_stable_version` of 0.0.0 means no stable release of the split crate exists; I did not check when the first beta was published.
- libcosmic and cosmic-comp return no crates.io entry; their release tags were not enumerated.
- Budget forced choices: eight clones only, no vello/parley/taffy/wayland-rs clones, and web search was rate-limited on three of four follow-up queries about Orbital.

## 7. Sources

### 7.1 Clones (read with git/rg/Read only; nothing executed)

| id | repository | path | commit |
|---|---|---|---|
| b3-winit | https://github.com/rust-windowing/winit | /var/tmp/os-research/repos/b3-winit | b1a0534633c3afffd604c8ed7156e7d8617b266d |
| b3-wgpu | https://github.com/gfx-rs/wgpu | /var/tmp/os-research/repos/b3-wgpu | 7d6a6fce9993b6df8b9a5a329e2f7b2b776f9704 |
| b3-xilem | https://github.com/linebender/xilem | /var/tmp/os-research/repos/b3-xilem | 0c1a6e022dc0f0ce870e8bfcca988d94dec3849e |
| b3-iced | https://github.com/iced-rs/iced | /var/tmp/os-research/repos/b3-iced | 98bd48fe011efc0ec5819fee0fa7673a7169ff11 |
| b3-smithay | https://github.com/Smithay/smithay | /var/tmp/os-research/repos/b3-smithay | 840be4e6db402d2c3d92e624955e805a68604454 |
| b3-accesskit | https://github.com/AccessKit/accesskit | /var/tmp/os-research/repos/b3-accesskit | 0977e030f2c162d52ec844335a5ea454b2cb4326 |
| b3-slint | https://github.com/slint-ui/slint | /var/tmp/os-research/repos/b3-slint | 5411f92f5e31ee7e7b3701a03eb20cd0144c5329 |
| b3-zed | https://github.com/zed-industries/zed | /var/tmp/os-research/repos/b3-zed | e442ac5b7dd64dba7b898dcce325ec5ef79b0d11 |

Files read in the clones (paths relative to the clone root): winit — `Cargo.toml`, `winit/Cargo.toml`, `winit/build.rs`, `winit/src/platform_impl/mod.rs`, `winit/src/changelog/v0.31.md`, `winit/src/changelog/v0.29.md`, `winit-core/README.md`, `winit-core/src/event_loop/{mod,run_on_demand,register,pump_events}.rs`, `winit-core/src/window.rs`, `winit-orbital/{Cargo.toml,README.md,src/lib.rs,src/event_loop.rs,src/window.rs}`, `winit-wayland/Cargo.toml`, `winit-x11/Cargo.toml`, `winit-common/Cargo.toml`. wgpu — `Cargo.toml`, `wgpu/Cargo.toml`, `wgpu-hal/Cargo.toml`, `wgpu-hal/src/lib.rs`, `wgpu-hal/src/vulkan/instance.rs`, `wgpu-hal/src/gles/egl.rs`, `wgpu-core/src/instance.rs`, `wgpu-types/src/backend.rs`, `wgpu/src/{lib.rs,dispatch.rs,backend/custom.rs}`, `CHANGELOG.md`. xilem — `Cargo.toml`, `README.md`, `ARCHITECTURE.md`, `masonry/ARCHITECTURE.md`, `masonry_core/src/lib.rs`, `masonry_core/src/core/widget.rs`, `masonry_core/src/app/{render_root,visual_layers}.rs`, `masonry_core/src/passes/paint.rs`, `masonry_winit/src/{lib.rs,vello_util.rs}`, `masonry_winit/Cargo.toml`, `masonry_core/Cargo.toml`, `xilem_core/src/view.rs`. iced — `Cargo.toml`, `CHANGELOG.md`, `src/application.rs`, `runtime/src/user_interface.rs`, `graphics/src/{compositor,shell}.rs`, `renderer/src/fallback.rs`, `winit/Cargo.toml`. smithay — `Cargo.toml`, `README.md`, `src/backend/{renderer/mod.rs,allocator/mod.rs,input/mod.rs,libinput/mod.rs,renderer/test.rs,session/mod.rs,renderer/sync/mod.rs}`, `src/utils/clock.rs`, `src/wayland/socket.rs`, directory listings of `src/wayland`. accesskit — `ARCHITECTURE.md`, `accesskit/src/lib.rs`, `adapters/unix/Cargo.toml`, `adapters/atspi-common/Cargo.toml`. slint — `LICENSE.md`, `LICENSES/LicenseRef-Slint-Royalty-free-2.0.md`, `Cargo.toml`, `internal/core/api.rs`, `internal/core/window.rs`, `internal/backends/linuxkms/Cargo.toml`, directory listings. zed (via `git show`) — `crates/gpui/Cargo.toml`, `crates/gpui_wgpu/Cargo.toml`, `crates/gpui_linux/Cargo.toml`, `crates/gpui_platform/src/gpui_platform.rs`, `git log` for Blade.

### 7.2 Web pages

| id | URL | what it supported |
|---|---|---|
| S1 | https://github.com/rust-windowing/winit | winit README; maintainer meetings, MSRV policy |
| S2 | https://github.com/gfx-rs/wgpu | (same content as the clone) |
| S3 | https://github.com/linebender/xilem | Xilem/Masonry self-description, dependency list |
| S4 | https://github.com/forest-rs/imaging | `imaging` design, backends, "experimental", no release |
| S5 | https://github.com/linebender/parley | Parley's four dependencies, mmap, WPT via Blitz, MSRV 1.96 |
| S6 | https://github.com/linebender/vello | three renderers, maturity statements, MSRV 1.89 |
| S7 | https://github.com/linebender/xilem/blob/main/xilem/ARCHITECTURE.md | view diffing, "performant by default", large-tree caveat |
| S8 | https://docs.rs/softbuffer/latest/softbuffer/ | softbuffer 0.4.8 platform table, rwh integration |
| S9 | https://github.com/emilk/egui | immediate mode, backends, AccessKit, performance claims, stability |
| S10 | https://github.com/pop-os/libcosmic | toolkit description, MPL-2.0, features, iced submodule |
| S11 | https://github.com/pop-os/cosmic-epoch | Epoch releases, build dependencies |
| S12 | https://github.com/pop-os/cosmic-comp | one-line description, GPL-3.0 |
| S13 | https://system76.com/blog/post/cosmic-1-0-8-released | Epoch 1 date 2025-12-11, rolling point releases, smithay and wl_fixes lines |
| S14 | https://www.phoronix.com/news/COSMIC-Epoch-1.10 | Launcher GPU default, ~1 fps bug report, 2026-10-08 |
| S15 | https://github.com/zed-industries/zed | (same content as the clone) |
| S16 | https://github.com/DioxusLabs/blitz | beta state, crates, Stylo/Taffy/Parley, Dioxus 0.8 alpha, licence |
| S17 | https://github.com/SerenityOS/serenity/blob/master/Documentation/README.md | documentation index only (no WindowServer page) |
| S18 | WebSearch "COSMIC desktop Pop!_OS 24.04 … 2026" (summary of system76.com/cosmic, phoronix.com, reddit.com) | lead only; confirmed by S13 and S14 |
| S19 | WebSearch "SerenityOS WindowServer.md protocol …" (summary) | lead only; the Wayland-migration remark was not confirmed and is not relied on |
| S20 | WebSearch "Redox OS Orbital display server …" (summary) | lead to S29 |
| S21 | https://github.com/DioxusLabs/taffy | block/flexbox/grid, list of users (Servo, Blitz, Bevy, Slint, Lapce, Zed) |
| S22 | https://crates.io/api/v1/crates/<name> | all versions and dates (command in §0.1); xkbcommon description; ui-events repository |
| S23 | https://docs.rs/xkbcommon/latest/xkbcommon/ | version 0.9.0, single `xkb` module |
| S24 | https://docs.rs/crate/wayland-backend/latest/source/src/backend/rs.rs | landing page only; source not obtained |
| S25 | https://github.com/marc2332/freya | own reactive core since 0.4, Skia, MIT, versions |
| S26 | https://github.com/makepad/makepad | self-description, per-OS graphics APIs, MIT, `work` branch |
| S27 | https://github.com/lapce/floem | reactivity, Taffy, renderers and CPU fallback, MIT, "still maturing" |
| S28 | https://github.com/redox-os/orbclient | Orbital client library, SDL2, no_std, MIT |
| S29 | https://projects.localizethedocs.org/redoxos-book-l10n/en-us/master/graphics-windowing.html | Redox book mirror: Orbital components, LLVMpipe, security model, supported libraries |

### 7.3 URLs that failed (not used as evidence)

- (S30) https://doc.redox-os.org/book/ch05-05-display-server.html (404)
- (S30) https://doc.redox-os.org/book/ch12-02-windowing-graphics.html (404)
- (S30) https://raw.githubusercontent.com/redox-os/book/main/src/ch05-05-display-server.md (404)
- (S31) https://raw.githubusercontent.com/wayland-rs/wayland-rs/main/wayland-backend/src/backend/rs.rs (404)
- (S31) https://github.com/wayland-rs/wayland-rs/blob/main/wayland-backend/src/backend/rs.rs (404)
- (S31) https://github.com/wayland-rs/wayland-rs/tree/main/wayland-backend/src/backend (404)
- (S33) https://github.com/SerenityOS/serenity/blob/master/Documentation/Process/WindowServer.md (404)
- (S32) https://www.emilkris.com/egui/ (DNS failure)

### 7.4 Commands behind every measured number

- Clone and snapshot: see §0.1–0.2.
- Crate versions and dates: `curl -s -A '…' https://crates.io/api/v1/crates/<name> | grep -o '"max_version":"[^"]*"\|"max_stable_version":"[^"]*"\|"updated_at":"[^"]*"' | head -3` (§0.1).
- Crate sizes: `find <dir> -name '*.rs' [-not -path '*/examples/*'] | xargs wc -l | tail -1`.
- wgpu HAL trait methods: `rg -c '^\s+(unsafe )?fn [a-z_0-9]+' wgpu-hal/src/lib.rs` → 141; defaults approximated by `rg -U -c 'fn [a-z_0-9]+[^;]*\{\s*$'` → 16.
- wgpu dispatch methods: `rg -n '^    (unsafe )?fn [a-z_0-9]+' wgpu/src/dispatch.rs | wc -l` → 183; without `unsafe` → 174.
- winit `Window` items: `rg -n 'Window::|fn [a-z_]+\(' winit-core/src/window.rs | rg -c '^\d+:    fn '` → 73 (approximate).
- Activity: `git -C <clone> log --oneline --since=2026-05-30 | wc -l`; authors: `git -C <clone> log --format='%an' --since=2026-05-30 | sort -u | wc -l`; ranking: `… | sort | uniq -c | sort -rn | head -6`.
- Blade removal: `git -C b3-zed log --format='%h %ad %s' --date=short -i --grep='blade'`.
- Taffy absence in Masonry: `rg -l -i 'taffy' --glob '*.rs' --glob '*.toml' .` in b3-xilem → no output; `rg -n 'taffy' Cargo.toml masonry*/Cargo.toml` → no output.
- AccessKit absence in Iced: `rg -l -i 'accesskit' --glob '*.rs' --glob '*.toml' .` in b3-iced → `wc -l` = 0.

---

## Addendum — corrections after independent verification (2026-11-30)

Verification report: [`verify/09-gui-stack.md`](verify/09-gui-stack.md). Seventeen claim
groups were re-checked against the clones and crates.io by a second party: eleven confirmed,
five corrected, one refuted. Every line count and activity figure reproduced exactly, and the
commit, licence and feature quotes are exact. The corrections that change a planning input:

1. **§3.7 and §4.2, XKB is C, not Rust — refuted.** The `xkbcommon` 0.9.0 crate that smithay
   depends on is FFI (`#[link(name = "xkbcommon")]`), and winit loads the C library through
   `xkbcommon-dl`. Neither uses `xkbcommon-sys`, and neither uses a Rust port. There is
   therefore **no C-free keyboard path in winit or smithay**: a new operating system must port
   `libxkbcommon` or adopt the separate `xkbcommon-rs` 0.1.2 port (rust-x-bindings) that
   neither toolkit uses.
2. **§3.4, §3.9 and §5.3, libwayland.** wayland-rs's pure-Rust backend exists and is the
   default in that crate, but it has no `rust_backend` or `client_backend` features; the
   opt-in features are `client_system`, `server_system` and `dlopen` — and `winit-wayland` and
   softbuffer select the system ones, so by default they load the C `libwayland`. A new
   operating system's build must select the Rust backend explicitly.
3. **§2.1 and §5.4, Masonry.** It uses no Taffy — confirmed — but it does reach `vello 0.11.0`,
   through `imaging_vello` in the default feature graph. `imaging` is published (0.1.0 would be
   wrong: it is 0.0.1, 2026-05-21); Xilem pins a git revision because that release lacks
   `wgpu` 30 support. The conclusion — do not depend on Masonry — stands.
4. **§2.2, Iced's maintainer share.** 91 % is the share of the last twelve months (766 of 840
   commits); all-time it is 82 % (5,984 of 7,331). The forked winit and the `vello_cpu`
   renderer exist only on unreleased master.
5. **§1, GPUI's date.** 0.2.2 was published on 2025-10-22 (2026-10-30 is the crate's update
   stamp). The published GPUI is therefore over a year old and still Blade-based; the
   wgpu-based GPUI exists only as a git dependency.

Confirmed exactly, among others: GPUI removed Blade for wgpu on 2026-02-13 (`af8ea0d6`,
#46758); wgpu has no CPU backend and no `Custom` variant, and a custom backend means 31
dispatch traits with 174 required methods; the Slint royalty-free licence sentence; the
COSMIC launcher's switch to GPU rendering by default on 2026-10-07 after issue #465 ("approx
1fps"); smithay's figures, and that its `wayland_frontend` feature pulls in no DRM, EGL or
libinput; `vello` 0.12.0 depends on `wgpu` 30, and its README says `vello_gpu` improves "as it
matures" and calls the compute `vello` crate "experimental".
