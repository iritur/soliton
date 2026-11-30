# Verification notes: Rust GUI / graphics stack survey (claims G1–G17)

Independent verifier, 2026-11-30. Read-only: the report (`notes/gui-stack.md`) was NOT opened; every
row below is judged from the clones and from primary web sources (crates.io API, raw.githubusercontent.com,
docs.rs, GitHub issue/commit pages). Nothing was built or executed.

## 0. Clone states (recorded first)

Command per clone: `git -C <repo> rev-parse HEAD; git -C <repo> log -1 --format='%H %ci %s'; git -C <repo> symbolic-ref --short HEAD`

| clone | HEAD | commit date | default branch | origin |
|---|---|---|---|---|
| b3-winit | b1a0534633c3afffd604c8ed7156e7d8617b266d | 2026-11-24 14:27:25 +0100 | master | rust-windowing/winit |
| b3-wgpu | 7d6a6fce9993b6df8b9a5a329e2f7b2b776f9704 | 2026-11-29 23:20:05 +0000 | trunk | gfx-rs/wgpu |
| b3-xilem | 0c1a6e022dc0f0ce870e8bfcca988d94dec3849e | 2026-11-30 13:29:52 +0000 | main | linebender/xilem |
| b3-iced | 98bd48fe011efc0ec5819fee0fa7673a7169ff11 | 2026-11-19 13:06:00 +0100 | master | iced-rs/iced |
| b3-slint | 5411f92f5e31ee7e7b3701a03eb20cd0144c5329 | 2026-11-30 15:18:41 +0200 | master | slint-ui/slint |
| b3-smithay | 840be4e6db402d2c3d92e624955e805a68604454 | 2026-11-29 13:50:29 +0100 | master | Smithay/smithay |
| b3-accesskit | 0977e030f2c162d52ec844335a5ea454b2cb4326 | 2026-11-22 17:41:17 +0100 | main | AccessKit/accesskit |
| b3-zed | e442ac5b7dd64dba7b898dcce325ec5ef79b0d11 | 2026-11-30 12:32:25 +0000 | main | zed-industries/zed |
| verify-gui-cosmic-launcher (new, mine) | dc4be6132f74bab898e855372243576a270ac80d | 2026-11-24 22:10:34 +0100 | master | pop-os/cosmic-launcher |

All eight supplied clones are blobless partial clones with full history
(`remote.origin.promisor=true`, `partialclonefilter=blob:none`). **b3-zed has no checked-out working
tree** (index shows every path as staged-deleted), so it was used only with `GIT_NO_LAZY_FETCH=1 git log`
/ `git ls-tree`; its file contents were read from `raw.githubusercontent.com` at the HEAD sha.

Line-count command used throughout (tracked Rust files only):
`git -C <repo> ls-files -- "<dir>/*.rs" | sed "s|^|<repo>/|" | xargs cat | wc -l`

## 1. Verdict table

| # | claim (short) | verdict | evidence |
|---|---|---|---|
| G1 | winit stable 0.30.13, next 0.31.0-beta.4; 0.31 split into winit-core + per-platform crates; lines orbital 1,558 / core 7,935 / wayland 10,490 / x11 11,771 | CONFIRMED | crates.io API: `winit` max_stable_version "0.30.13" (2026-03-02), max_version "0.31.0-beta.4" (2026-10-24); `winit-core` "0.31.0-beta.4". `b3-winit/Cargo.toml:3` `members = ["dpi", "winit*"]`, `:11` `version = "0.31.0-beta.4"`, `:17-26` lists winit-{android,appkit,common,core,orbital,uikit,wayland,web,win32,x11}. Recount → 7935 / 1558 / 10490 / 11771 exactly. |
| G2 | GPUI dropped Blade for wgpu on 2026-02-13 (~PR #46758) | CONFIRMED | zed commit `af8ea0d6c26192c45f44f473c0d4a7d6f72ed018`, 2026-02-13 02:55:42 -0500, Leonard Seibold, "gpui: Remove blade, reimplement linux renderer with wgpu (#46758)"; 25 files, +2315/−2030. |
| G3 | Masonry main uses neither Taffy nor Vello; paints into unreleased forest-rs `imaging`; Xilem/Masonry 0.4.0 of 2025-10-29 are last published | CORRECTED | No Taffy (absent from all Cargo.toml and Cargo.lock). But `vello 0.11.0` IS in the default feature graph via `imaging_vello`. `imaging` IS published (crates.io `imaging` 0.0.1, 2026-05-21; `imaging_vello` 0.0.2, 2026-05-30) — xilem pins git rev f3f932a because the release lacks wgpu-30 support. Versions/dates 0.4.0 / 2025-10-29 confirmed. |
| G4 | Iced latest 0.14.0; no accessibility code; ~91 % commits by one person; forked winit; tiny-skia replaced by vello_cpu on master | CORRECTED | 0.14.0 (2025-12-07) confirmed; zero a11y matches confirmed; forked-winit line confirmed (`Cargo.toml:249`, master only); vello_cpu merge confirmed (PR #3306, 2026-11-19, unreleased). Author share: 91.2 % over the last 12 months (766/840) but 81.6 % all-time (5984/7331). |
| G5 | wgpu has no CPU backend and no `Custom` `Backend` variant; custom backends implement dispatch traits with 174 required methods; HAL lines Vulkan 17,366 / GLES 11,904 / Metal 10,213 / DX12 11,064 / noop 922 | CONFIRMED | `wgpu-types/src/backend.rs:22-69` `enum Backend { Noop, Vulkan, Metal, Dx12, Gl, BrowserWebGpu }`. `wgpu/src/dispatch.rs`: 31 `pub trait *Interface`, 181 `fn` declarations − 3 default-provided − 4 cfg-gated = 174 unconditional required methods. HAL recount exact. |
| G6 | Slint Royalty-free licence forbids distributing an application "that exposes the APIs, in part or the total, of the Software" | CONFIRMED | `b3-slint/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md:35` exact sentence. |
| G7 | COSMIC launcher switched to GPU rendering by default in Oct 2026 after a ~1 fps bug report | CONFIRMED | pop-os/cosmic-launcher commit `03195ddb097c6ad83c4072917d60d900b8bd944f`, 2026-10-07, "feat: enable wgpu GPU rendering by default" (`default = []` → `default = ["wgpu"]`); issue #465 opened 2026-09-13 "approx 1fps", closed by PR #475 on 2026-10-07. |
| G8 | smithay 111,438 lines; protocols 34,930; renderer 21,244; DRM 12,319; latest 0.7.0 (2025-06-24); protocol part usable without DRM/EGL/libinput | CONFIRMED | Recount exact (src/ 111,438; src/wayland 34,930; src/backend/renderer 21,244; src/backend/drm 12,319). crates.io newest 0.7.0, 2025-06-24, nothing newer. Feature `wayland_frontend = ["wayland-server","wayland-protocols","wayland-protocols-wlr","wayland-protocols-misc","tempfile","siphasher"]` pulls no backend. |
| G9 | Latest crates.io: wgpu 30.0.2 (2026-11-12); Slint 1.19.1 (2026-11-24); AccessKit 0.25.2 (2026-10-25); Taffy 0.16.1 (2026-11-30); Parley 0.13.0 (2026-11-12); Vello 0.12.0 (2026-11-11); egui 0.37.0 (2026-10-15); GPUI 0.2.2 (2026-10-30) | CORRECTED | 7 of 8 exact. GPUI: version 0.2.2 was created 2025-10-22T03:56:29Z; 2026-10-30 is the crate-level `updated_at`. Latest GPUI release is 12 months old and still Blade-based (deps list `blade-graphics`, no `wgpu`). |
| G10 | 6-month commits/authors: Xilem 49/19; Iced 550/24; AccessKit 90/7; winit 112/43; smithay 232/60; wgpu 958/139 | CONFIRMED | `git log --since=2026-05-30`: all six reproduce exactly when authors are distinct `%an` (winit is 45 and wgpu 142 by name+email). |
| G11 | wgpu Vulkan: libvulkan loading, surface extensions, surface only from raw-window-handle? | CONFIRMED (with detail) | Dynamic loading: `ash::Entry::load()` at `wgpu-hal/src/vulkan/instance.rs:828` (ash 0.38.0 default features `loaded`,`libloading`). Extensions at `:319-377`. Linux window surfaces only from raw-window-handle; plus an opt-in DRM path. |
| G12 | Minimum OS interface for the software path (winit-wayland, softbuffer, vello_cpu) | CONFIRMED (with one correction) | Sockets+FD passing, poll-based readiness loop, pipes, shm (memfd/shm_open + mmap) are all needed; vello_cpu 0.4.0 has no OS dependency at all. Correction: winit-wayland and softbuffer use the **system C libwayland** (`client_system` + `dlopen`), not the pure-Rust backend. |
| G13 | winit-wayland and smithay use a pure-Rust xkbcommon (crate `xkbcommon` 0.9.x)? | REFUTED | Both use the **C library**. winit: `xkbcommon-dl 0.4.2` (dlopen). smithay: `xkbcommon = "0.9.0"` (rust-x-bindings/xkbcommon-rs) = FFI bindings, `#[link(name = "xkbcommon")]` (`src/xkb/ffi.rs:114`). Neither uses `xkbcommon-sys`. No pure-Rust option exists in either tree. |
| G14 | wayland-rs has a pure-Rust backend (feature "rust_backend"/"client_backend") needing no libwayland | CORRECTED | Backend exists and is the default; README quote confirmed. But there are no `rust_backend`/`client_backend` cargo features: the opt-in features are `client_system`, `server_system`, `dlopen` (wayland-backend) and `system`, `dlopen` (wayland-client/-server). |
| G15 | AccessKit adapter-crate model; Unix adapter speaks AT-SPI over D-Bus; adapters 1,059–4,845 lines | CONFIRMED | `adapters/{android,atspi-common,ios,macos,unix,windows,winit}`; `accesskit_unix` deps `atspi 0.29`, `zbus 5.19`; lines: winit 1059 … windows 4845. |
| G16 | vello 0.12 depends on wgpu; vello_cpu exists; Vello docs say maturing/experimental | CONFIRMED | `vello 0.12.0` deps include `wgpu ^30.0.0` (optional, on by default). `vello_cpu` 0.4.0, 2026-11-11. README quotes for both words. |
| G17 | GPUI and Makepad graphics/text dependencies and licences | CONFIRMED (answers below) | GPUI: Apache-2.0; wgpu (git rev) via `gpui_wgpu`; cosmic-text 0.19.0 + swash + optional font-kit; no parley/skribo. Makepad: MIT OR Apache-2.0; no wgpu, own Vulkan/Metal/Windows bindings; vendored rustybuzz + ttf-parser. |

## 2. Details per claim

### G1 — winit versions and sizes (CONFIRMED)

- crates.io `https://crates.io/api/v1/crates/winit`: `max_stable_version: "0.30.13"` (created 2026-03-02T13:50:47Z), `max_version: "0.31.0-beta.4"` (created 2026-10-24T07:19:41Z). `https://crates.io/api/v1/crates/winit-core`: `max_version: "0.31.0-beta.4"`, `max_stable_version: "0.0.0"`.
- `b3-winit/Cargo.toml:3` `members = ["dpi", "winit*"]`; `:11` `version = "0.31.0-beta.4"`; `:17-26` workspace deps `winit-android`, `winit-appkit`, `winit-common`, `winit-core`, `winit-orbital`, `winit-uikit`, `winit-wayland`, `winit-web`, `winit-win32`, `winit-x11`. `winit/Cargo.toml:104-115` selects the platform crate by `cfg` (`winit-orbital` under `cfg(target_os = "redox")`).
- winit-core is trait-based: `rg '^\s*pub(\([a-z]+\))? trait ' winit-core/src` → 18 traits (`Window`, `ActiveEventLoop`, `ApplicationHandler`, `MonitorHandleProvider`, `IconProvider`, `DataTransfer`, …). It has no platform dependency except optional `web-time` (`winit-core/Cargo.toml:25-36`).
- Recount (`.rs` files / lines): winit-core 19/7935, winit-orbital 3/1558, winit-wayland 35/10490, winit-x11 32/11771; extra: winit-common 15/3178, winit-win32 17/13099, winit-appkit 15/8752, winit-web 32/7794, winit 27/4738 (17 of the 27 are tests/examples), winit-android 3/1886, winit-uikit 7/3472, dpi 2/1279.
- `winit-orbital/Cargo.toml:2` `description = "Winit's Orbital/Redox backend"`.

### G2 — GPUI Blade → wgpu (CONFIRMED)

```
GIT_NO_LAZY_FETCH=1 git -C b3-zed log --since=2025-12-01 --until=2026-04-30 -i \
  --grep=blade --grep=wgpu --format='%H %ci %an | %s' -- crates/gpui
af8ea0d6c26192c45f44f473c0d4a7d6f72ed018 2026-02-13 02:55:42 -0500 Leonard Seibold | gpui: Remove blade, reimplement linux renderer with wgpu (#46758)
```

Commit body (verbatim): "The blade graphics library is a mess and causes several issues for both Zed users as well as other 3rd party apps using GPUI. This PR removes blade and implements the linux platform using `wgpu` which is the de-facto standard in the rust UI and graphics ecosystem."
GitHub commit page: 25 files changed, +2,315 / −2,030; removed `crates/gpui/src/platform/blade/*`, added `crates/gpui/src/platform/wgpu/*` (`wgpu_atlas.rs`, `wgpu_context.rs`, `wgpu_renderer.rs`, `shaders.wgsl`).

### G3 — Masonry / Xilem (CORRECTED)

- Taffy: `rg -i 'taffy' Cargo.toml Cargo.lock` over the clone → nothing (no direct or transitive Taffy). CONFIRMED.
- Vello: no direct dependency, but `Cargo.toml:64` `imaging_vello = { git = "https://github.com/forest-rs/imaging.git", rev = "f3f932a8…" }` is the **default feature** of `masonry` (`masonry/Cargo.toml:20`), `masonry_imaging` (`:19`), `masonry_winit` (`:21`) and `xilem` (`:35`). `Cargo.lock` package `imaging_vello 0.0.2` depends on `vello` (`vello 0.11.0` in lock). So Masonry's default renderer is still Vello, reached through forest-rs' `imaging` command stream. Alternatives: `imaging_vello_hybrid`, `imaging_skia`.
- `imaging` published: crates.io `imaging` 0.0.1 (created 2026-05-21T17:14:17Z, "Backend-agnostic imaging IR and recording for forest-rs.", repository forest-rs/imaging); `imaging_vello` 0.0.2 (2026-05-30). Why xilem uses git: `Cargo.toml:58` `# TODO: Switch back to released versions once imaging publishes its wgpu 30 support.`
- crates.io `xilem`: max_version 0.4.0, created 2025-10-29T10:11:56Z; `masonry`: 0.4.0, 2025-10-29T10:11:50Z. CONFIRMED.

### G4 — Iced (CORRECTED on the author share)

- crates.io `iced`: max_version 0.14.0, created 2025-12-07T20:51:51Z (no 0.15). Workspace on master: `version = "0.15.0-dev"` (`Cargo.toml:170`).
- Accessibility: `rg -i 'accesskit|accessib' <clone>` → only 4 incidental hits (`accessible`, `Inaccessible`, `image::Error::Inaccessible`); `git grep -i -E 'a11y|accesskit|screen reader|at-spi|atspi' HEAD` → 0 files.
- Author share (`git log --format='%an' | sort | uniq -c | sort -rn`, names beginning "Héctor"): all history 5984 / 7331 = **81.63 %**; since 2025-11-30: 766 / 840 = **91.19 %**.
- Forked winit, master `Cargo.toml:249`:
  `winit = { git = "https://github.com/iced-rs/winit.git", rev = "48116469f15d3bc52b5e56bb516694be8882870d", default-features = false, features = ["rwh_06"] }`
  (the `0.14` release branch uses crates.io `winit = { version = "0.30", … }`).
- tiny-skia → vello_cpu: merge `7dd9754ad940611606461f66f4784fc2499a75a4` 2026-11-19 "Merge pull request #3306 from iced-rs/vello_cpu". On master no tiny-skia source files; `renderer/Cargo.toml:17-19` features are `wgpu`, `wgpu-bare`, `vello-cpu`; `renderer/src/lib.rs:27` `fallback::Renderer<iced_wgpu::Renderer, iced_vello_cpu::Renderer>`. tiny-skia remains in Cargo.lock only transitively (resvg, usvg, sctk-adwaita). The 0.14 branch still has `tiny-skia = ["iced_renderer/tiny-skia"]`. README.md:39-41 still advertises tiny-skia (stale).

### G5 — wgpu backends, dispatch traits, HAL sizes (CONFIRMED)

- `wgpu-types/src/backend.rs:22-69`: `pub enum Backend { Noop = 0, Vulkan = 1, Metal = 2, Dx12 = 3, Gl = 4, BrowserWebGpu = 5 }` — no CPU, no `Custom`. (`DeviceType::Cpu` exists, but that is an adapter property, not a backend.)
- Custom backends: cargo feature `custom = []` (`wgpu/Cargo.toml:104`), `wgpu/src/lib.rs:93-94` `#[cfg(custom)] pub use backend::custom;` which re-exports `crate::dispatch::*`; entry point `wgpu/src/api/instance.rs:425` `pub fn from_custom<T: InstanceInterface>(instance: T) -> Self`.
- Trait names (`wgpu/src/dispatch.rs:92-726`): `InstanceInterface`, `AdapterInterface`, `DeviceInterface`, `QueueInterface`, `ShaderModuleInterface`, `BindGroupLayoutInterface`, `BindGroupInterface`, `TextureViewInterface`, `SamplerInterface`, `BufferInterface`, `TextureInterface`, `ExternalTextureInterface`, `BlasInterface`, `TlasInterface`, `QuerySetInterface`, `PipelineLayoutInterface`, `RenderPipelineInterface`, `ComputePipelineInterface`, `RayTracingPipelineInterface`, `PipelineCacheInterface`, `CommandEncoderInterface`, `ComputePassInterface`, `RenderPassInterface`, `RayTracingPassInterface`, `RenderBundleEncoderInterface`, `CommandBufferInterface`, `RenderBundleInterface`, `SurfaceInterface`, `SurfaceOutputDetailInterface`, `QueueWriteBufferInterface`, `BufferMappedRangeInterface` — 31 traits.
- Method count: 181 `fn` declarations at trait-body indentation in lines 92-727; default-provided 3 (`QueueInterface::present_with_damage` :278, `TextureInterface::mark_externally_initialized` :340, `SurfaceInterface::display_hdr_info` :683); cfg-gated 4 (`wgsl_language_features` `#[cfg(feature = "wgsl")]` :109-110, `copy_external_image_to_texture` `#[cfg(web)]` :257-258, `finish_boxed` `#[cfg(custom)]` :666-667, `as_uint8array` `#[cfg(webgpu)]` :724-725). 181 − 3 − 4 = **174** unconditional required methods. (On a native build with default features plus `custom`, 176 are required: +`wgsl_language_features`, +`finish_boxed`.)
- HAL sizes: `wgpu-hal/src/vulkan` 15 files / 17366; `gles` 11 / 11904; `metal` 10 / 10213; `dx12` 12 / 11064; `noop` 3 / 922. Whole `wgpu-hal` 82 files / 62145 lines.

### G6 — Slint licence (CONFIRMED)

File: `/var/tmp/os-research/repos/b3-slint/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md` ("Slint Royalty-free Desktop, Mobile, and Web Applications License, Version 2.0"), §3 Limitations, line 35:

> The License does not permit the distribution of Application that exposes the APIs, in part or the total, of the Software.

The identical sentence is in `LICENSES/LicenseRef-Slint-Software-3.0.md:37` (the paid licence). Crate manifests declare `license = "GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0"`.

### G7 — COSMIC launcher (CONFIRMED)

- Issue: https://github.com/pop-os/cosmic-launcher/issues/465 — "Cosmic Launcher still the slowest launcher in existence", by orcinus, opened 2026-09-13, closed as completed. Body: "the moment you type in anything into the search box, the scroll through the list becomes unbearably slow (approx 1fps)". Comment (Pandapip1, 2026-09-22): "I'm pretty sure this is because cosmic-launcher (and the xdg-desktop-portal-cosmic) is software-rendered by default." Closed by PR #475 on 2026-10-07.
- Change (own clone `verify-gui-cosmic-launcher`):
  ```
  commit 03195ddb097c6ad83c4072917d60d900b8bd944f
  author Michael Aaron Murphy <michael@mmurphy.dev>
  date   2026-10-07 12:28:50 -0400
  feat: enable wgpu GPU rendering by default
  -default = []
  +default = ["wgpu"]
   wgpu = ["libcosmic/wgpu"]
  ```
  Follow-ups: `eb74145` 2026-10-26 "fix: retain the default discrete GPU", `3c52515` 2026-11-04 "fix: do not set GPU by pref override if the ID is the default".
- History note: the same switch was made and reverted on 2024-06-12 (`9e927ef`, `e40b3be`).

### G8 — smithay (CONFIRMED)

- Recount: `src/` 262 files / **111438**; `src/wayland` 112 / **34930**; `src/backend/renderer` 33 / **21244**; `src/backend/drm` 19 / **12319**. Others: backend/egl 3978, backend/libinput 1097, backend/session 466, backend/winit 1437, backend/x11 2294, backend/allocator 3283, xwayland 8181, desktop 5070, input 8663, utils 3959. (Whole repo incl. anvil/smallvil/etc.: 313 files / 126822.)
- crates.io `smithay`: newest 0.7.0, created 2025-06-24T21:18:51Z; no newer version as of 2026-11-30 (master `Cargo.toml:3` still `version = "0.7.0"`).
- Features (`Cargo.toml:91-118`): default = backend_drm, backend_gbm, backend_libinput, backend_udev, backend_session_libseat, backend_x11, backend_winit, desktop, renderer_gl, renderer_pixman, renderer_multi, xwayland, wayland_frontend, backend_vulkan, backend_libei.
  `wayland_frontend = ["wayland-server", "wayland-protocols", "wayland-protocols-wlr", "wayland-protocols-misc", "tempfile", "siphasher"]` (`:115`) — none of the drm/egl/gbm/libinput/session crates.
  Gated off without it: `backend_drm` → `src/wayland/drm_lease`, `drm_syncobj` (`src/wayland/mod.rs:60-63`); `xwayland` → `xwayland_*` modules (`:98-101`). `drm` inside `dmabuf`/`image_copy_capture` is cfg'd per item.
  Evidence it builds standalone: examples `seat` and `compositor` declare `required-features = ["wayland_frontend"]` only (`Cargo.toml:124-130`).
- Always-on dependencies the protocol part still carries: `calloop 0.14.5`, `rustix 1.0.7` [event, fs, mm, net, pipe, process, shm, time, param], `libc`, `xkbcommon 0.9.0` [wayland] (C library, see G13), `reis 0.7` (libei), `drm-fourcc`.
- `wayland-server = "0.31.13"` with default features → pure-Rust server backend; the system libwayland is used only with `use_system_lib = [… "wayland-backend/server_system", "wayland-sys" …]` (`:113`).

### G9 — crates.io versions (GPUI date corrected)

| crate | newest | created_at | report | verdict |
|---|---|---|---|---|
| wgpu | 30.0.2 | 2026-11-12T18:39:07Z | 30.0.2 (2026-11-12) | ✓ |
| slint | 1.19.1 | 2026-11-24T09:29:03Z | 1.19.1 (2026-11-24) | ✓ |
| accesskit | 0.25.2 | 2026-10-25T21:06:38Z | 0.25.2 (2026-10-25) | ✓ |
| taffy | 0.16.1 | 2026-11-30T12:39:10Z | 0.16.1 (2026-11-30) | ✓ |
| parley | 0.13.0 | 2026-11-12T10:49:31Z | 0.13.0 (2026-11-12) | ✓ |
| vello | 0.12.0 | 2026-11-11T18:03:31Z | 0.12.0 (2026-11-11) | ✓ |
| egui | 0.37.0 | 2026-10-15T14:49:16Z | 0.37.0 (2026-10-15) | ✓ |
| gpui | 0.2.2 | **2025-10-22T03:56:29Z** | 0.2.2 (2026-10-30) | ✗ date |

Source: `https://crates.io/api/v1/crates/<name>` and `…/gpui/0.2.2` (version `created_at` 2025-10-22; the crate-level `updated_at` is 2026-10-30T17:21:27Z, which is what the report used). Dependency list of published gpui 0.2.2 contains `blade-graphics`, `blade-macros`, `blade-util`, `metal`, optional `cosmic-text ^0.14`, `zed-font-kit`, `taffy =0.9.0`; **no `wgpu`**.

### G10 — six-month activity (CONFIRMED)

Command per repo: `git -C <repo> rev-list --count --since=2026-05-30 HEAD` and `git -C <repo> log --since=2026-05-30 --format='%an' | sort -u | wc -l`.

| repo | commits | authors (%an) | authors (%an <%ae>) | report |
|---|---|---|---|---|
| xilem | 49 | 19 | 20 | 49 / 19 ✓ |
| iced | 550 (483 non-merge) | 24 | 24 | 550 / 24 ✓ |
| accesskit | 90 | 7 | 7 | 90 / 7 ✓ |
| winit | 112 | 43 | 45 | 112 / 43 ✓ |
| smithay | 232 | 60 | 60 | 232 / 60 ✓ |
| wgpu | 958 | 139 | 142 | 958 / 139 ✓ |

### G11 — wgpu Vulkan backend (CONFIRMED, details)

- Loading: `wgpu-hal/src/vulkan/instance.rs:821-830` — `let loaded = ash::Entry::load();` (`ash::Entry::load_from("libvulkan.so")` only for OpenHarmony). `ash = "0.38"` (`Cargo.toml:298` of the workspace) → lockfile `ash 0.38.0+1.3.281` depending on `libloading`; docs.rs lists ash default features `debug, loaded, libloading, std` (the `linked` feature is off). So libvulkan is obtained by **dynamic loading (dlopen)** at runtime, never linked.
- Instance extensions (`instance.rs:309-392`, `desired_extensions`): always `VK_KHR_surface` (`:320`), `VK_EXT_swapchain_colorspace` (`:372`), `VK_KHR_get_physical_device_properties2` (`:377`); on Unix except Android/macOS `VK_KHR_xlib_surface`, `VK_KHR_xcb_surface`, `VK_KHR_wayland_surface` (`:331-336`); Android `VK_KHR_android_surface`; Windows `VK_KHR_win32_surface` (`:348-349`); macOS `VK_EXT_metal_surface` + `VK_KHR_portability_enumeration`; with the `drm` feature `VK_EXT_acquire_drm_display`, `VK_EXT_direct_mode_display`, `VK_KHR_display`, `VK_KHR_get_display_properties2`; with debug flags `VK_EXT_debug_utils`. Only extensions the driver reports are kept (`extensions.retain(...)`, `:380-390`).
- Surfaces: HAL trait `unsafe fn create_surface(&self, display_handle: RawDisplayHandle, window_handle: RawWindowHandle)` (`wgpu-hal/src/lib.rs:698-702`); Vulkan impl matches `(Rwh::Wayland, Rdh::Wayland)`, `Xlib`, `Xcb`, `Drm` (`#[cfg(drm)]`), `AndroidNdk`, `Win32`, `AppKit`/`UiKit` (`instance.rs:1153-1209`). Public API: `Instance::create_surface(impl Into<SurfaceTarget>)` — `SurfaceTarget::DisplayAndWindow(Box<dyn DisplayAndWindowHandle>)` / `::Window` (`wgpu/src/api/surface.rs:284-335`), and `create_surface_unsafe(SurfaceTargetUnsafe)` with `RawHandle { raw_display_handle: Option<RawDisplayHandle>, raw_window_handle: RawWindowHandle }` (`:391-397`) and, behind the `drm` feature, `Drm { fd, plane, connector_id, width, height, refresh_rate }` (`:408-422`, Vulkan only: `wgpu-core/src/instance.rs:262`). So yes: on Linux a wgpu window surface exists only from raw-window-handle values (which may be supplied as raw pointers without a real window object), plus the optional DRM-plane path.

### G12 — OS facilities for the software path

| layer | crates / features | OS facility |
|---|---|---|
| winit-wayland (default `dlopen`, `csd-adwaita`) | `winit-wayland/Cargo.toml:34-48`: `calloop 0.14.3`, `rustix 1.0.7` [std, system, thread, process, event, pipe], `libc`, `memmap2`, `sctk 0.21.0` [calloop], `wayland-backend 0.3.10` [client_system] (+`dlopen`), `wayland-client 0.31.14`, `wayland-protocols 0.32.12` [staging, unstable], `wayland-protocols-plasma`, `winit-common` [xkb, wayland] | readiness via `rustix::event::poll` (`src/event_loop/mod.rs:15, 935`) and calloop; wake-up pipes `rustix::pipe`, `rustix::io::{read,write}` (`:16, 885, 932`; `data_transfer.rs:14`); timers `calloop::timer`; keymap fd mapped with `memmap2` (`winit-common/src/xkb/keymap.rs:986`); C libxkbcommon via `xkbcommon-dl` |
| wayland-backend 0.3.10 (published) | deps `rustix ^0.38.42` [event, fs, net, process], `smallvec`, `downcast-rs`, `wayland-sys`, optional `scoped-tls`; features `client_system`, `server_system`, `dlopen` | Unix-domain sockets with ancillary FDs (rustix `net`), readiness (rustix `event`) |
| smithay-client-toolkit 0.21.0 (published) | `rustix` [fs, pipe, shm], `memmap2`, `wayland-client 0.31.14`, `wayland-protocols*`, `xkeysym`; optional `calloop`, `calloop-wayland-source`, `xkbcommon ^0.8 [wayland]` | shared memory (memfd/shm_open) + mmap for wl_shm pools, pipes |
| softbuffer 0.4.8 (latest, 2025-12-13) | features: `wayland = [dep:wayland-backend, dep:wayland-client, dep:wayland-sys, dep:memmap2, dep:rustix, dep:fastrand]`, `wayland-dlopen = ["wayland-sys/dlopen", …]`, `x11 = [as-raw-xcb-connection, fastrand, rustix, tiny-xlib, x11rb]`, `x11-dlopen = ["tiny-xlib/dlopen", "x11rb/dl-libxcb"]`, `kms = [dep:drm, dep:rustix]`; `rustix` [fs, mm, shm, std]; Unix deps gated by `cfg(not(any(android, apple, redox, wasm, windows)))` | shm (memfd/shm_open) + mmap; sockets and event loop via wayland-client |
| vello_cpu 0.4.0 (2026-11-11) | `bytemuck`, `fearless_simd`, `fearless_simd_macros`, `hashbrown`, `vello_common`; optional `crossbeam-channel`, `glifo`, `ordered-channel`, `png`, `rayon`, `thread_local` | **none** — no libc/rustix/wayland/x11/windows-sys/libloading, no target-specific dependency. `std` feature comment: "Get floating point functions from the standard library (likely using your target's libc)" |

Sources: crates.io dependency endpoints for `wayland-backend/0.3.10`, `smithay-client-toolkit/0.21.0`, `softbuffer/0.4.8`, `vello_cpu/0.4.0`; softbuffer and vello_cpu manifests from their repositories.

Minimum set for a Unix-like target running winit-wayland + softbuffer + vello_cpu: Unix-domain sockets with FD passing, a poll-style readiness loop plus pipes, shared memory (memfd/shm_open and mmap), threads; for clocks only the API surface was checked (`calloop::timer` used by `winit-wayland/src/seat/keyboard/mod.rs:6`; calloop's internals not read). Correction to any "pure Rust" assumption: both winit-wayland and softbuffer request `wayland-backend/client_system` (with `dlopen` by default), so they load the **system C libwayland** at runtime; winit additionally loads the **C libxkbcommon** (G13). Only vello_cpu is OS-independent.

### G13 — xkbcommon (REFUTED)

- winit-wayland default: C library through `xkbcommon-dl 0.4.2`, dlopen'ed. `winit-wayland/Cargo.toml:48` `winit-common = { workspace = true, features = ["xkb", "wayland"] }`; `winit-common/Cargo.toml:21` `xkb = ["dep:xkbcommon-dl", "dep:smol_str"]`, `:38` `xkbcommon-dl = { workspace = true, optional = true }`; workspace `Cargo.toml:79` `xkbcommon-dl = "0.4.2"`. Source `winit-common/src/xkb/mod.rs:12-15` `use xkbcommon_dl::{… xkbcommon_compose_handle, xkbcommon_handle};`, `:33-34` `LazyLock::new(xkbcommon_handle)`. No `xkbcommon-sys`.
- smithay default: `Cargo.toml:69` `xkbcommon = { version = "0.9.0", features = ["wayland"]}` (non-optional). That crate (https://github.com/rust-x-bindings/xkbcommon-rs, description "Rust bindings and wrappers for libxkbcommon") is **FFI to the C library**: `src/xkb/ffi.rs:114-115` `#[link(name = "xkbcommon")] extern "C" { … xkb_context_new … }` (verified on docs.rs source of 0.9.0). Features: `default = ["wayland"]`, `wayland = ["memmap2"]`, `x11 = ["as-raw-xcb-connection"]`; dependencies `libc`, `xkeysym`, optional `memmap2`, `as-raw-xcb-connection`; no `xkbcommon-sys`, no dlopen — libxkbcommon must be present at **link time**.
- Answer to "can the Rust implementation be built without the C library": there is no Rust implementation in either dependency tree. A separate pure-Rust port exists — crates.io `xkbcommon-rs` 0.1.2, "a port of libxkbcommon in safe Rust", repository wysiwys/xkbcommon-rs — used by neither winit nor smithay.
- Lockfile cross-check (xilem, iced): the only xkbcommon package is `xkbcommon-dl 0.4.2`, depended on by `winit` alone.

### G14 — wayland-rs backend (CORRECTED on feature names)

`wayland-backend/README.md` (Smithay/wayland-rs, master), lines 13-24:

> Two possible backends are provided by this crate: the system backend ([`sys`] module) which relies on the system-provided wayland libraries, and the rust backend ([`rs`] module) which is an alternative rust implementation of the protocol. The rust backend is always available, and the system backend is controlled by the `client_system` and `server_system` cargo features. The `dlopen` cargo feature ensures that the system wayland libraries are loaded dynamically at runtime, so that your executable does not link them and can gracefully handle their absence (for example by falling back to X11).
> Additionnaly the default backends are reexported as toplevel `client` and `server` modules in this crate. For both client and server, the default backend is the system one if the associated cargo feature is enabled, and the rust one otherwise.

Feature sections (master): `wayland-backend`: `client_system`, `server_system`, `dlopen`, `libwayland_client_1_23`, `libwayland_server_1_22`, `libwayland_server_1_23`; `wayland-client`: `system = ["wayland-backend/client_system"]`, `dlopen`; `wayland-server`: `system = ["wayland-backend/server_system"]`, `dlopen`. No cargo feature is named `rust_backend` or `client_backend`. Crates.io `wayland-backend` newest 0.3.17 (2026-08-14).

### G15 — AccessKit adapters (CONFIRMED)

- Layout: `accesskit/` (core: `Node`, `Role`, `TreeUpdate`, `Action`; `pub trait ActionHandler { fn do_action(&mut self, request: ActionRequest); }` at `accesskit/src/lib.rs:3366-3377`), `accesskit_consumer/` (10,363 lines; `Tree` + `ChangeHandler`, `tree.rs:581-589`, which retain the tree and apply updates), `adapters/{android, atspi-common, ios, macos, unix, windows, winit}`. `ARCHITECTURE.md:46-48`: "This folder stores a list of crates that we call "platform adapters". Adapters translate between accesskit's tree format and a given platform's accessibility API; you can think of them as backends for accesskit."
- Model: each adapter crate defines its own `Adapter` type constructed from the application's handlers, e.g. Unix (`adapters/unix/src/adapter.rs:133-136`): `pub fn new(activation_handler: impl 'static + ActivationHandler + Send, action_handler: impl 'static + ActionHandler + Send, deactivation_handler: impl 'static + DeactivationHandler + Send) -> Self` ("All of the handlers will always be called from another thread."). An OS adapter is therefore: one crate implementing those callbacks, a mirror of the tree in `accesskit_consumer::Tree`, and the platform protocol on top (D-Bus interfaces on Unix, each in `adapters/unix/src/atspi/interfaces/*.rs`).
- Unix adapter: crate `accesskit_unix 0.24.1`, "AccessKit UI accessibility infrastructure: Linux adapter" (`adapters/unix/Cargo.toml:2-6`); deps `accesskit_atspi_common 0.21.1`, `atspi 0.29` [proxies], `zbus 5.19` [async-io] (`:20-25`); executors `async-io` (default) or `tokio`. It registers D-Bus interfaces and emits `org.a11y.atspi.Event.*`, `org.a11y.atspi.Cache` (`adapters/unix/src/atspi/bus.rs:269, 415, 434, 472`). So yes: **AT-SPI2 over D-Bus**, through pure-Rust zbus.
- Lines (tracked `.rs`): winit 1059, unix 2765, macos 2959, ios 3540, android 3632, atspi-common 4418, windows 4845. `accesskit_winit 0.34.2` is glue that picks the platform adapter from raw-window-handle (`adapters/winit/Cargo.toml:28-41`), not an OS adapter itself.

### G16 — Vello (CONFIRMED)

- `https://crates.io/api/v1/crates/vello/0.12.0/dependencies`: `wgpu ^30.0.0`, optional, default features off, features [std, wgsl]. Manifest (`research/vello_research/Cargo.toml`, package `vello`): `default = ["wgpu", "wgpu_default"]`, `wgpu = ["dep:wgpu", "dep:vello_shaders", "dep:futures-intrusive"]`.
- `vello_cpu` on crates.io: newest 0.4.0, created 2026-11-11T18:03:38Z (first 0.0.1 on 2025-05-09), repository linebender/vello. A third crate `vello_gpu` 0.4.0 (same day) is the newer GPU renderer ("A GPU renderer for Vello with CPU-side preprocessing").
- README (`raw.githubusercontent.com/linebender/vello/main/README.md`, lines 20-40):
  - "[`vello_cpu`] is a CPU-only renderer optimized for multithreading and SIMD. It is the most mature choice when predictable CPU rendering, software rendering, or support for devices without a suitable GPU is required."
  - "Vello GPU is intended to become the primary renderer for production GPU use cases as it matures; Vello CPU is currently overall more mature."
  - "The [`vello`] crate is the original compute-centric renderer. It performs most rendering work in GPU compute shaders and remains an experimental implementation for compute-capable GPUs."
  Both words occur: "as it matures" describes `vello_gpu`; "experimental" describes the crates.io `vello` crate itself.

### G17 — GPUI and Makepad on main (2026-11-30)

GPUI (zed `e442ac5b`, `crates/gpui/Cargo.toml`): `version = "0.2.2"`, `license = "Apache-2.0"`, `keywords = ["desktop", "gui", "immediate"]`.
- Graphics: core `gpui` has no wgpu/blade; `crates/gpui_wgpu/Cargo.toml:45` `wgpu = { workspace = true, features = ["std", "metal", "gles", "vulkan", "wgsl", "webgpu"] }` on Linux/FreeBSD, default-features elsewhere; the workspace pins `wgpu = { git = "https://github.com/gfx-rs/wgpu", rev = "40f4aac8…", default-features = false }`. Optional `objc2-metal` on macOS. Geometry: `lyon_path 1.0.19`, `tiny-skia-path 0.12`, `resvg`/`usvg`.
- Text: `cosmic-text = "0.19.0"` and `swash` in `gpui_wgpu`; `font-kit` optional (the `font-kit` feature; it is `zed-font-kit 0.14.1-zed`, a zed fork); `ttf-parser = "0.25"` in core. No `parley`, no `skribo`.
- Layout `taffy = "=0.15.0"`; accessibility `accesskit 0.24.0`. Linux platform crate `gpui_linux`: `wayland-client 0.31.11`, `wayland-backend 0.3.15`, `wayland-protocols*`, `calloop-wayland-source`, `xkbcommon` [wayland, x11], `x11rb`.
- Caution: the crates.io release `gpui 0.2.2` (2025-10-22) predates the wgpu switch and is Blade-based (see G9).

Makepad (`makepad/makepad`, branch main): `platform/Cargo.toml` `makepad-platform 2.0.0`, `license = "MIT OR Apache-2.0"`; `draw/Cargo.toml` `makepad-draw 2.0.0`, same licence.
- Renderer dependencies: **no wgpu**. Own backends: `makepad-vulkan` ("Vulkan bindings for Makepad, generated from the Khronos registry by tools/vulkan_codegen") on Linux/Android (`platform/hal/Cargo.toml:20-21`), `makepad-apple-sys` + `makepad-objc-sys` on Apple (Metal), `makepad-windows-sys` on Windows (graphics API not checked), WebGL on wasm.
- Text: vendored `rustybuzz 0.18.0`, `ttf-parser 0.24.1` [gvar-alloc], `makepad-font-core`, `unicode-bidi`, `unicode-script`, `unicode-segmentation` (`draw/Cargo.toml:16-26`). No parley/cosmic-text/font-kit.
- Linux: vendored `wayland-client`/`wayland-protocols` under `libs/linux`, own `makepad-atspi` + `makepad-dbus-wire` for accessibility.
- Latest published `makepad-platform` on crates.io: 1.0.0 (2025-05-13); main is at 2.0.0.

## 3. Things not verified

- Exact syscalls inside softbuffer's Wayland shm code (source file path on `master` was not found; the manifest/dependency evidence is used instead).
- Makepad's Windows graphics API and its shader-compiler stack.
- smithay has no tracked `Cargo.lock`, so the transitive resolution of `xkbcommon 0.9.0` was checked through the crates.io dependency endpoint and docs.rs source, not a lockfile.
