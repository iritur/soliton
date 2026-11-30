> **Soliton research dossier — study 10 of 15.** Prepared 2026-11-30 by an automated researcher from primary sources; evidence classes are defined in [00-methodology.md](00-methodology.md) §3.3. Nothing was built or run. Independent verification: [verify/10-driver-gpu.md](verify/10-driver-gpu.md); any corrections are recorded in the addendum at the end of this file.

# Driver and GPU strategy for a new general-purpose Rust OS

Status: COMPLETE for what could be verified in budget (started 2026-11-30T14:01Z, ~85 min).
Researcher: b4 (cross-cutting strategy). Unverified items are listed in §6, not hidden.

Evidence classes: [CODE path:symbol] read in source; [DOC url] project docs; [PAPER url] peer-reviewed;
[CLAIM url] author/community statement without independent evidence; [INFERRED] my own reasoning.
Line counts are physical lines (comments and blanks included) from `find … | xargs cat | wc -l` on the
snapshots below; they are NOT SLOC. Exact commands are in Appendix A. Nothing was built or executed.

## 0. Question and method

**Question.** How does a new Rust OS obtain hardware support, above all GPU acceleration for a fast
desktop UI? Options with precedents, kernel prerequisites, measured overhead, cost and risk (§1); GPU
path precedents with numbers (§2); what running Mesa costs and the minimal subset (§3); the display and
input plumbing a kernel needs and available crates (§4); a staged strategy with person-month estimates
and explicit assumptions (§5).

**Method.**
1. Primary-source measurement on four snapshots (cloned 2026-11-30 14:02Z unless noted):

| Repo | Commit | Date | Path |
|---|---|---|---|
| torvalds/linux "Linux 7.4-rc5" (sparse, depth 1) | fe6ff8d5d675c01793b9f051d16055dd4aa75244 | 2026-11-29 | /var/tmp/os-research/repos/b4-linux |
| SerenityOS/serenity (depth 1) | aff4fd4ed849cdff3dcd5194fa43ffd02a710344 | 2026-11-30 | /var/tmp/os-research/repos/b4-serenity |
| mesa/mesa @ freedesktop (depth 1) | 2a1934e29b57018a86ec5aa9db2cf263db76de4d | 2026-11-30 | /var/tmp/os-research/repos/b4-mesa |
| asterinas/asterinas (another researcher's full clone, read-only for me) | 8c3943b217c97c05123b1af301f660cfa380e557 | 2026-11-30 | /var/tmp/os-research/repos/asterinas |

   A fourth clone of my own (redox) failed: `gitlab.redox-os.org` connection timed out; Redox facts
   therefore come only from web sources.
2. Documents and one paper fetched (URLs in §7). The WebSearch tool was rate-limited for most of the
   session (shared IP), and several pages 404'd or timed out; those topics are in §6.
3. Cost estimates are [INFERRED] from measured code sizes plus published project histories; every
   assumption is listed in §5. They are order-of-magnitude, not plans.

**Vocabulary.** KMD = kernel-mode driver; UMD = user-space driver (the Mesa side); "DRM" = Linux Direct
Rendering Manager; "uapi" = the ioctl/struct ABI between kernel and user space.

## 1. Options for hardware support

### 1.1 Comparison table

| Option | Verified precedent | What the kernel must provide | Measured overhead | Cost | Licence | Main risk | Verdict |
|---|---|---|---|---|---|---|---|
| (a) Native Rust drivers in-house | Asterinas (265,186 Rust lines in kernel+ostd; virtio 8,564; nvme 2,793; pci 2,262; drm 5,791; i8042 1,543); SerenityOS display drivers ≈6.2k lines; Linux nova-core 19,223 / tyr 5,381 (Rust) | IRQ controllers, MSI/MSI-X, PCI/ECAM, DMA mapping (+IOMMU), MMIO, ACPI/DT, firmware loader, runtime PM | Asterinas safety checks ≤6.7% (frame alloc), <3% elsewhere; IOMMU on-vs-off ≤2.3% (Redis) to 8.3% (SQLite) [PAPER] | Small per simple device; infeasible near-term for full GPUs (10^5–10^6 C lines per vendor) | Own | Undocumented hardware; time | Default for everything except full 3D KMDs |
| (b) Linux drivers inside a compat environment | Asterinas: NOT in the 2026 tree (see 1.2(b)); FreeBSD LinuxKPI/drm-kmod [DOC]; RedBear OS "linux-kpi" [CLAIM] | A large slice of the Linux driver-facing API + the DRM core itself (84,522 C lines), TTM, scheduler, dma-buf/dma-fence | Not measured here | Medium to very large; permanent ABI chase | GPU KMDs i915/xe/nouveau mostly MIT; DRM core mixed GPL; nova GPL-2.0 | C code inside a Rust kernel defeats memory safety; licence boundary | Only credible near-term route to bare-metal 3D; prefer isolation |
| (c) Driver VM / disaggregated domain | Genode lx_kit Linux emulation environment [DOC]; Fuchsia drivers outside the kernel [DOC]; MINIX 3, UMDF (not fetched) | Hypervisor, IOMMU + interrupt remapping, PCI passthrough, shared memory, virtio-like transport, a Linux guest image | Not retrieved | Largest | GPL code stays in a separate VM | Complexity; memory footprint | Defer unless a hypervisor is needed anyway |
| (d) virtio devices | Asterinas (virtio-first roadmap [DOC]); SerenityOS; Linux virtio-gpu 6,972 lines / 11 ioctls | Virtqueue rings, notify, MSI-X, shared-memory blobs, DMA | Asterinas at parity with Linux for virtio-net/blk in a 1-vCPU KVM guest [PAPER] | Small | Spec is open; Mesa venus/virgl MIT | No acceleration on bare metal | Do first for I/O and for GPU in VMs |
| (e) UEFI GOP / firmware-retained display | Asterinas simpledrm 278 lines [CODE]; SerenityOS Generic/SimpleFramebuffer 185 lines | Nothing beyond a linear framebuffer | None (no flip, no vblank) | Tiny | n/a | No modesetting, no vblank, tearing | Stage 0 only |

### 1.2 (a) Native Rust drivers written in-house

What exists, measured:
- Asterinas components (`find <dir> -name '*.rs' -print0 | xargs -0 cat | wc -l`): virtio 8,564;
  nvme 2,793; pci 2,262; block 2,031; framebuffer 1,632; i8042 1,543; input 1,257; device model 5,597;
  drm 5,791; simpledrm 278; uart 525. Total kernel+ostd 265,186 lines.
- The ATC'25 paper: "over 100K lines of Rust code contributed by more than 50 individuals" after three
  years; devices then were "Virtio Block, Virtio Network, Virtio Vsock, USB controller, and USB HID"
  [PAPER atc25-peng-yuke.pdf §5]. (I found no directory named usb/xhci under `kernel/` at depth ≤4 on
  2026-11-30; the USB status in the current tree is unverified.)
- SerenityOS kernel display drivers: Intel 1,626; VirtIO 1,757; Console 826; 3dfx 783; VMWare 604;
  Bochs 437; Generic 185 (≈6.2k total) [CODE Kernel/Devices/GPU].
- Rust in mainline Linux: `drivers/gpu/nova-core` 19,223 lines / 86 files (gsp/ 5,152; firmware/ 1,623;
  falcon/ 781); `drivers/gpu/drm/nova` 327 lines / 4 files; `drivers/gpu/drm/tyr` ("Rust DRM support for
  ARM Mali CSF-based GPUs") 5,381 lines / 12 files. The Rust kernel abstractions they need are
  `rust/kernel` = 62,930 lines (drm subset 3,480).

What the kernel must provide (for any driver option): interrupt controller (APIC/IOAPIC or GIC) with
MSI/MSI-X; PCI configuration space and BAR mapping; DMA with coherent and streaming mappings, and an
IOMMU to make DMA safe [PAPER §4.3 Inv. 6: "Initially, no part of physical memory is DMA-accessible"];
MMIO/PIO access; ACPI or device-tree enumeration; a firmware loader (the Linux GPU drivers and even
`tyr`/`nova` select `RUST_FW_LOADER_ABSTRACTIONS` [CODE Kconfig]); power management (runtime PM,
sleep states — not researched here); hotplug.

Measured overhead of doing this safely in Rust: OSTD safety checks cost ≤6.7% on frame allocation and
<3% on the other measured operations; IOMMU enabled vs disabled: ≤2.3% (Redis), up to 8.3% (SQLite,
attributed to incomplete pooling in the block driver); methodology: direct API-level cycle counts and
macro-benchmarks in a 1-vCPU QEMU/KVM guest on an i7-10700 vs Linux 5.15 with mitigations off
[PAPER atc25-peng-yuke.pdf §6.1.3–6.1.4]. Single-vCPU only; no independent reproduction known.

Cost and risk: small devices cost person-months; a full GPU KMD is a different regime — in C:
i915 425,621 lines / 904 files, xe 152,021 / 553, amdgpu 399,302 / 657 (+ amd/display 709,887 /
1,322), nouveau 226,770 / 1,213 [CODE, Appendix A.2]. The two small Rust GPU KMDs are small because
vendor firmware does the work: nova-core targets "Nvidia GPUs based on the GPU System Processor (GSP)"
and its Kconfig still says "This driver is work in progress and may not be functional" [CODE
drivers/gpu/nova-core/Kconfig]; nova-drm has GEM only (driver.rs, file.rs, gem.rs, nova.rs).

### 1.3 (b) Linux drivers compiled for the new kernel inside a compatibility environment

**Asterinas — what I verified versus the assignment's premise.** The assignment names "Asterinas's
Linux driver environment". On the 2026-11-30 tree:
- `git log --all --name-only` over all 4,997 commits contains no path matching
  `ldf|sally|allycat|kmod|/bindings/`; `git log -E -i --grep='Linux driver|ldf|sally|allycat|kmod|driver framework'`
  returns only two unrelated `mkmod` commits. The GitHub org listing (page 1 of 3) shows no LDF repo.
- The home page states "the rest of the kernel, including all drivers for peripheral devices, is"
  written in safe Rust [DOC asterinas.github.io]; the ATC'25 paper lists only virtio and USB drivers.
- Version 0.19.0 (2026-10-13) instead added a *native Rust* DRM subsystem: "A new DRM subsystem provides
  the DRM core, the /dev/dri device nodes, GEM dumb buffers, and KMS. With it, Asterinas NixOS runs
  Xorg on its standard modesetting driver, with Mesa's software OpenGL on top" [DOC RELEASES.md, a
  project claim].
So Asterinas is a precedent for option (a) plus option (d), not for (b). I could not retrieve a primary
description of the historical Linux Driver Framework (WebSearch rate-limited), so its mechanism, the
drivers it ran and its limits are **not verified** in this report.

**Mechanism in general [INFERRED from the Linux source layout]:** a Linux KMD such as i915 does not
talk to hardware through a narrow interface; it sits on the Linux driver-facing API: device model and
bus probing, DMA mapping, IRQs, locks, workqueues, allocators, firmware loading, and — for GPUs — the
DRM core (84,522 C lines in top-level `drm_*.c`), TTM (11,622), the GPU scheduler (5,397), dma-buf,
dma-fence, dma-resv, sync_file, and memory-management services (GEM shmem backed by the page cache;
userptr pinning; VRAM management). A compatibility environment must reproduce the *behaviour*, not only
the signatures, of these. Rust-for-Linux — a compat layer written with the Linux developers' cooperation
— is 62,930 lines of abstractions, and the ATC'25 paper counted "19K lines of Rust code upstream, with
an additional 112K lines staged" as of 2024 [PAPER §2.2].

**Licence (measured SPDX tags; Appendix A.7):** i915 — 733 MIT vs 18 GPL-2.0 among 751 tagged files;
xe — 508 MIT, 15 GPL-2.0(-only), 17 "GPL-2.0 AND MIT" (13 files carry other tags); nouveau — 396 MIT;
amdgpu — only 61 of 657 files carry an SPDX tag (46 MIT, 12 "GPL-2.0 OR MIT", 1 GPL-2.0-only, 2 other),
the rest untagged (amdgpu's MIT terms are
stated in its README, which I did not open). UAPI headers in `include/uapi/drm` are MIT or
"GPL-2.0 WITH Linux-syscall-note", i.e. free to reproduce. Exceptions that matter: the Rust nova-core
is GPL-2.0 (86 files) and Linux's virtio-gpu KMD is GPL-2.0 (2 files; 1 MIT). The DRM core is mixed
(top-level .c: 16 MIT, 12 GPL-2.0-or-later, 7 "GPL-2.0 or MIT", others). Conclusion: an i915/xe/nouveau
KMD can legally be reused in a permissive-licence project; the GPL-tagged support code around it
cannot, and whether a reimplementation of the Linux driver-facing API is a derivative work is a legal
question this report does not settle.

**Limits:** (1) ABI treadmill — Linux internal driver APIs change every release, so the compat layer
tracks Linux indefinitely; (2) security — the C KMD becomes TCB unless isolated; (3) the 2026 Asterinas
team, who built such a layer once, now ships only Rust-native drivers — the stated reason was not
retrieved (not verified).

**RedBear OS (unverified, treat as CLAIM):** a "derivative of Redox OS", v0.3.4 "released · alpha ·
November 17, 2026", says "every driver is a userspace daemon", "Linux i915 via linux-kpi before Gen12",
"Native Xe Graphics (Rust)" for Gen12+, "Linux amdgpu via linux-kpi renders full desktops on hardware",
"hardware radeonsi (GLES 3.2) contexts" via Mesa, "KDE Plasma 6 on Wayland"; also "stable accelerated
desktop operation remains unverified" for one laptop; one contact person; source on a private gitolite
server [CLAIM redbearos.org]. If true it is the only precedent for option (b) with modern GPU KMDs in a
Rust OS; I could not inspect the source or reproduce it.

### 1.4 (c) Linux drivers in a separate driver VM / disaggregated driver domain

- Genode: `repos/dde_linux` is "Device drivers ported from the Linux kernel" — USB host controller, HID,
  storage and NIC, LXIP (Linux TCP/IP), WiFi (mac802.11 + wpa_supplicant); "the lx_kit separates the
  required back end functionality of the Linux emulation environment from the front end", each driver
  still depends on a private `lx_emul.h` [DOC dde_linux/README]. No Intel GPU in that README; no numbers.
- Fuchsia: "Drivers do not execute inside the Zircon kernel" — they run as privileged user-space
  processes on the driver framework [DOC fuchsia.dev magma]. (The dedicated driver-isolation pages 404'd.)
- MINIX 3 reincarnation server, Windows UMDF limits, Qubes/Xen driver domains: not fetched (§6). The only
  UMDF statement retrieved: "UMDF 2 is the latest version … Universal Windows drivers must use UMDF 2"
  [DOC learn.microsoft.com].
- Academic: "Lightweight Virtualized Domains achieve separation through EPT and VMFUNC" is cited as
  related intra-kernel isolation work [PAPER atc25-peng-yuke.pdf §7]; I did not read that paper's numbers.

Kernel prerequisites [INFERRED]: a type-1 hypervisor with nested paging, an IOMMU driver with interrupt
remapping, PCI passthrough, shared memory and a virtqueue-style transport, guest lifecycle. This is the
only option that combines Linux KMD reuse with strong isolation and clean licence separation, and the
most expensive one. No overhead number was retrieved.

### 1.5 (d) Paravirtual virtio devices

- Asterinas's roadmap states the reasoning outright: "One of the biggest challenges for a new OS kernel
  is driver support … implementing drivers for all devices on a target platform … would take a
  significant amount of time. To address this obstacle, we have decided to enter the cloud market first …
  The main device driver requirement for the VM environment is virtio, which is already supported"
  [DOC book/src/kernel/roadmap.md].
- Sizes: Asterinas virtio component 8,564 lines; Linux virtio-gpu KMD 6,972 lines / 16 files with 11
  driver ioctls; `include/uapi/linux/virtio_gpu.h` 469 lines; SerenityOS VirtIO GPU driver 1,757 lines
  plus a user-space virgl driver of 1,418 lines (`LibVirtGPU/VirGLProtocol.h`).
- Overhead: in a 1-vCPU KVM guest Asterinas vs Linux 5.15 on virtio: `lat_tcp` 12.94 vs 16.75 µs,
  `bw_tcp 64k` 1,116 vs 1,151 MB/s, `lat_udp` 11.49 vs 15.03 µs [PAPER Table 7]. These measure the
  Rust driver stack, not virtio's cost relative to bare metal.
- Limits [INFERRED]: only where a hypervisor provides it (QEMU/KVM, crosvm, cloud-hypervisor, VMware,
  VirtualBox…); GPU needs host support — for Venus the host needs Vulkan 1.1 and the guest needs
  `VIRTGPU_PARAM_CAPSET_QUERY_FIX` and `VIRTGPU_PARAM_HOST_VISIBLE` "usually means the guest kernel
  should be at least 5.16" [DOC docs/drivers/venus.rst].

### 1.6 (e) UEFI runtime services and firmware-retained drivers

A firmware framebuffer needs no driver: Asterinas `simpledrm` wraps the boot framebuffer in 278 lines
of `#![deny(unsafe_code)]` Rust and registers it with the DRM core [CODE
kernel/comps/simpledrm/src/lib.rs]; its own caveats: it "cannot turn off the firmware display", copies
row by row into the boot framebuffer, assumes XRGB8888, and assumes 60 Hz / 96 DPI. SerenityOS's
`Generic/SimpleFramebuffer.cpp` is 185 lines. What firmware does not give [INFERRED + the simpledrm
code]: no page flip, no vblank interrupt, no hotplug, no other mode (the connector reports exactly one
mode), possibly slow (uncached or stolen) memory. UEFI runtime services proper (variables, time) have
no display role; GOP is a boot-services protocol. No precedent was found for firmware-retained GPU
drivers on general-purpose hardware.

## 2. GPU acceleration paths — precedents with numbers

| Project | Kernel side | User side | Numbers (class) | Status 2026 |
|---|---|---|---|---|
| **Fuchsia (Magma)** | "Magma system driver" initialises hardware, memory spaces, buffer mapping, command-buffer scheduling, faults, power; "Drivers do not execute inside the Zircon kernel" | "Client library driver … in each application's address space … Vulkan 1.0/1.1/1.2 entry points"; OpenGL "via ANGLE"; "magma provides an interface for client drivers to communicate over IPC with the Magma system driver" instead of ioctls | No LoC, person-years or throughput retrieved | Requires a "Vulkan-conformant GPU", a GPU MMU, per-client address spaces, UMA [DOC]. Mesa-port cost and Starnix path: not verified |
| **Redox OS** | Jeremy Soller "has begun creating an Intel graphics driver": "just around mode-setting support and doesn't yet provide any hardware GPU acceleration", Kaby Lake/Tiger Lake only; "basic read-only APIs from the Linux Direct Rendering Manager (DRM)" | — | none | Dec 2025 newsletter via [CLAIM Phoronix 2026-01-06] |
| **RedBear OS** (Redox fork) | "every driver is a userspace daemon"; Linux i915/amdgpu through a "compatibility layer (linux-kpi)"; native Rust Xe driver for Gen12+ | Mesa radeonsi, iHD, KDE Plasma 6/Wayland | "about 120 FPS on GRAM1" (no methodology) | alpha 2026-11-17; [CLAIM] unverified; source not inspectable |
| **SerenityOS** | Display-only drivers ≈6.2k lines: "QEMU std-vga (and bochs-display), VirtIO GPU, VMWare SVGA II adapter, and Intel Graphics (Gen 4 only)" [DOC GraphicsSubsystem.md], plus 3dfx in the tree | `LibGPU` abstraction 1,662; `LibSoftGPU` 3,414; `LibV3DGPU` 3,045 (userspace Broadcom V3D, 12 files); `LibVirtGPU` 1,418 (userspace virgl); `LibGL` 6,884; `WindowServer` compositor 16,380 | all measured [CODE] | No AMD driver at all (`rg -i 'radeon\|amdgpu' Kernel Userland` → 0 files); the Intel driver is in the kernel, not user space. The brief's "userspace Intel/AMD graphics drivers" is not borne out |
| **Haiku** | — | — | — | Only indirect evidence: Mesa's build gives Haiku `['llvmpipe', 'softpipe']` and `with_dri_platform = 'none'` ("FIXME: haiku doesn't use dri, probably should") [CODE meson.build:200,445]. The Linux-DRM port reported for 2025–2026 could not be fetched |
| **FreeBSD / DragonFly** | `drm-kmod` "indirectly provides a range of kernel modules for use with: AMD graphics hardware [and] Intel Integrated Graphics" [DOC wiki.freebsd.org/Graphics] | Mesa unmodified | none retrieved | Mesa lists freebsd and dragonfly in `system_has_kms_drm` [CODE meson.build:162]; also **managarm**, a non-Linux kernel, is on that list. LinuxKPI internals not fetched |
| **ChromeOS/Android (virtio-gpu)** | virtio-gpu KMD 6,972 lines, 11 ioctls | Venus = "a Virtio-GPU protocol for Vulkan command serialization", renderer in virglrenderer, host Vulkan 1.1 [DOC venus.rst]; Mesa `src/virtio` 38,922 lines (venus `src/virtio/vulkan` 27,199 / 54 files); virgl 10,979 / 22; gfxstream 103,731 / 123 | measured lines; no throughput numbers retrieved | gfxstream site 404'd |
| **Asahi Linux** | Kernel driver **not in Linux 7.4-rc5**: `drivers/gpu/drm/asahi` absent, no Kconfig entry; only `include/uapi/drm/asahi_drm.h` (1,194 lines) is mainline [CODE] | Mesa driver in Rust: `src/asahi` 53,000 lines / 158 files + `gallium/drivers/asahi` 13,321 / 17; docs: "aims to provide an OpenGL implementation for the Apple M1" [CODE, DOC asahi.rst] | measured lines | Mainline status of the KMD beyond this snapshot: not verified |
| **NVIDIA Nova** | nova-core 19,223 lines Rust (GSP RPC 5,152, firmware 1,623, falcon 781); nova-drm 327 lines, GEM only; "may not be functional"; GPL-2.0 | none yet in tree | measured lines | "intends to supersede the nouveau driver for NVIDIA GPUs based on the GPU System Processor (GSP)" [CODE Documentation/gpu/nova/index.rst] |

Published effort figures found: only Asterinas's (">100K lines … more than 50 individuals", 3 years)
and Rust-for-Linux's (19K upstream, 112K staged as of 2024, both citing the ATC'25 paper). No
person-year or contributor counts were retrieved for Fuchsia, Redox, Haiku, FreeBSD's DRM port or
SerenityOS — see §6.

What the table says for strategy [INFERRED]: every hobby-scale project that shows a desktop either
(1) renders on the CPU (Asterinas, SerenityOS, Haiku, Redox), (2) forwards to a hypervisor (SerenityOS
virgl, Redox/RedBear in QEMU), or (3) reuses Linux KMD code (FreeBSD, RedBear claim). None wrote a
full hardware 3D KMD from scratch. The from-scratch Rust KMDs that exist (nova-core, tyr, Asahi) are
small only where a vendor processor or firmware carries the hardware knowledge.

## 3. The Mesa question

### 3.1 What Mesa needs from an OS (from its build system and source)

- `system_has_kms_drm = ['openbsd','netbsd','freebsd','gnu/kfreebsd','dragonfly','linux','sunos','android','managarm']`
  [CODE meson.build:162]. Off the list, Mesa falls back to software rendering only (Windows, Haiku) or
  errors ("Unknown OS").
- libdrm is required for DRI/DRI2/GBM on those systems [CODE meson.build:810-814]; in `src/`, 160 files
  include `<xf86drm.h>`, 56 call `drmIoctl(`, 23 call raw `ioctl(`, 277 reference `drm-uapi/`.
- The loader is small: `src/loader` is 2,155 lines (loader.c, loader_dri_helper.c,
  loader_wayland_helper.c, pci_id_driver_map.h) — it enumerates `/dev/dri`, picks the driver by PCI ID
  and loads it dynamically.
- GBM "only supports DRM/KMS platforms" [CODE meson.build:569].

### 3.2 The ioctl surface

- Generic DRM: `include/uapi/drm/drm.h` has 111 `DRM_IOCTL_*` defines and is 1,480 lines; the kernel
  dispatches 78 of them, about 14 of which are legacy (GET_UNIQUE/SET_UNIQUE, BLOCK/UNBLOCK,
  ADD_DRAW/RM_DRAW/UPDATE_DRAW/FINISH, legacy gamma, attach/detach mode, ADDFB, GEM_FLINK).
  `drm_mode.h` 1,632 lines, `drm_fourcc.h` 1,985 lines.
- Driver-private: virtgpu 11, xe 16, nouveau 18, amdgpu 22, radeon 40, i915 59–62 (per header and table,
  Appendix A.2).
- Mesa carries its own copy: `include/drm-uapi` = 25,918 lines in 27 headers.
- **Smallest subset demonstrated to work**: Asterinas's Rust DRM core dispatches exactly 25 ioctls
  (`rg -o 'DRM_IOCTL_[A-Z0-9_]+' kernel/comps/drm/src/ioctl/mod.rs | sort -u`): VERSION, GET_UNIQUE,
  GET_MAGIC, AUTH_MAGIC, SET_MASTER, DROP_MASTER, GET_CAP, SET_CLIENT_CAP, GEM_CLOSE, MODE_CREATE_DUMB,
  MODE_MAP_DUMB, MODE_DESTROY_DUMB, MODE_GETRESOURCES, MODE_GETCRTC, MODE_GETENCODER, MODE_GETCONNECTOR,
  MODE_GETPLANE, MODE_GETPLANERESOURCES, MODE_GETPROPERTY, MODE_GETPROPBLOB, MODE_OBJ_GETPROPERTIES,
  MODE_ADDFB, MODE_RMFB, MODE_SETCRTC, MODE_DIRTYFB [CODE]. It explicitly lacks atomic modesetting
  ("TODO: Support atomic modesetting", kms.rs:69), page flips, vblank and PRIME (`general.rs:75-78`).
  With that, the project says Xorg modesetting + Mesa software OpenGL and two 3D games run [DOC
  RELEASES.md]. It is legacy KMS only: no Wayland compositor that requires atomic (wlroots, smithay,
  KWin, Mutter — [INFERRED] from their documented requirements) would work with it.
- A modern 2D subset needs in addition [INFERRED from the kernel's ioctl list and compositor needs]:
  MODE_ATOMIC, MODE_PAGE_FLIP (+ events, PAGE_FLIP_TARGET), MODE_SETPLANE, MODE_ADDFB2 (+ modifiers),
  MODE_CLOSEFB, MODE_OBJ_SETPROPERTY, MODE_CREATE/DESTROYPROPBLOB, WAIT_VBLANK / CRTC_GET_SEQUENCE /
  CRTC_QUEUE_SEQUENCE, PRIME_HANDLE_TO_FD / FD_TO_HANDLE, GEM_OPEN, and explicit sync (SYNCOBJ_* and/or
  sync_file) → roughly 45–50 ioctls.

### 3.3 Port cost, smallest sufficient subset, alternatives

- **2D compositing + text without Mesa:** needs no DRM at all if the kernel exposes the framebuffer.
  SerenityOS does everything through its own `/dev/gpu/connectorX` ioctls: abstraction 1,662 lines,
  CPU rasteriser 3,414, compositor 16,380 [CODE].
- **2D compositing + text with Mesa (so existing GL/EGL software stacks work):** the 25-ioctl surface
  above + libdrm + Mesa `kmsro`/`kms_swrast`. Software rasterisers: softpipe 17,039 lines / 54 files
  (no LLVM); llvmpipe 45,619 / 101 plus LLVM, "the fastest software rasterizer for Mesa", multithreaded
  "up to 32" cores [CODE docs/drivers/llvmpipe.rst]. No independent throughput number retrieved.
- **Acceleration in VMs:** Mesa venus 27,199 lines + the 11 virtgpu ioctls; or virgl 10,979 lines (the
  SerenityOS user-space virgl driver is 1,418 lines, so the protocol itself is tractable).
- **Rust-native alternatives:** Vello CPU — "a 2D graphics rendering engine written in Rust for devices
  with no or underpowered GPUs", "a solid CPU-only 2D renderer … still under active development",
  "more room for performance improvements, in particular on x86 systems and also for multi-threaded
  rendering"; no benchmark numbers on its page [DOC vello_cpu README]. tiny-skia, a custom wgpu-hal
  backend, Blade: not fetched (§6). A custom wgpu-hal backend over a new kernel ABI is [INFERRED] the
  same work as a Vulkan UMD subset (shaders via naga, memory, sync) without the ecosystem benefit.
- **Memory management:** dumb buffers are shmem-backed GEM objects with an mmap offset (Asterinas
  `gem/shmem.rs` 95 lines + `gem/mmap_offset.rs` 179 lines). VRAM managers (TTM 11,622 lines, GPU buddy)
  are only needed once a real 3D KMD runs.

## 4. Display and input plumbing the kernel needs — and the Rust crates available

Kernel features (first principles plus what the Linux code contains; sizes are Linux 7.4-rc5 C lines):

| Area | What is needed | Linux reference size | Rust crate (verified on crates.io unless marked) |
|---|---|---|---|
| Modesetting core | connector/encoder/CRTC/plane objects, EDID, hotplug, atomic commit with TEST_ONLY, property blobs | DRM core 84,522 (all functions) | Asterinas `aster-drm` 5,791 (no atomic) [CODE]; `drm-fourcc` 2.2.0 (2021-09-05; format enum only) |
| Display links | DDC over I²C, DP AUX, DP/eDP/HDMI link training, panel power sequencing (firmware tables: Intel VBT, AMD ATOM, ACPI _DSM) [INFERRED] | `i915/display` 208,278 lines for all generations | none verified |
| Page flip / vblank | vblank counter, page-flip event with CRTC id + sequence + monotonic timestamp; scanout-position-derived timestamps to avoid jitter [INFERRED] | `drm_vblank.c` (in core) | none verified |
| Cursor planes | hardware overlay planes, asynchronous updates [INFERRED] | in each KMD | none verified |
| Buffer sharing | GEM handle → fd (PRIME), mmap with correct caching (WC), format modifiers, zero-copy scanout of client buffers | dma-buf + PRIME ioctls | none verified |
| Explicit sync | in-fence per plane, out-fence per flip; sync_file or syncobj; implicit sync for GL drivers | 12 SYNCOBJ_* entries in the core ioctl table | none verified |
| HDR / colour | DEGAMMA/GAMMA/CTM LUTs, Colorspace property, max bpc, 3-D LUTs [INFERRED] | `kms-properties.csv` in Documentation/gpu | none verified; defer |
| PS/2 input | i8042 controller, IRQ 1/12, scancode sets, mouse streaming | small | Asterinas `aster-i8042` 1,543 lines [CODE]; `pc-keyboard` 0.9.0 (2026-05-01) "PS/2 keyboard interface library" |
| USB | xHCI (rings, doorbells, MSI-X, streams), USB core, device/driver model | `xhci*.c` 26,776; `drivers/usb/core` 28,117; `drivers/usb/host` 89,401 | `xhci` 0.9.2 ("A library to handle xHCI") — last released 2023-07-19; no host USB stack verified |
| HID | report descriptor parsing, interrupt-IN pipes, multi-touch digitizers | `drivers/hid` 166,603 (incl. quirks); `hid-multitouch.c` 2,777; `i2c-hid/` present (size not measured) | `usbd-hid` 0.10.2 (2026-09-02) is device-side ("for use with usb-device"), not a host stack |
| Input event ABI | evdev-compatible event codes if Linux clients are to run | `input-event-codes.h` 1,022 lines; `input.h` 539 | none verified |
| ACPI / DT | table parsing (MADT, MCFG, FADT, DSDT) needed for interrupts, PCIe, GPIO/I²C resources | — | `acpi` 6.1.1 (2026-03-08), 7.0.0-pre2 (2026-11-15), "A pure-Rust library for interacting with ACPI" |
| virtio | PCI/MMIO transport, split/packed rings, virtio-gpu blobs and contexts | virtio-gpu KMD 6,972 | `virtio-drivers` 0.13.0 (2026-03-03) "VirtIO guest drivers" (GPU feature coverage not verified) |
| IOMMU, GPIO, I²C, regulators, PWM/backlight, firmware loader | required by real laptop display and input paths | not measured | none verified |

Not verified but likely relevant crates (from prior knowledge, flagged for the crate-ecosystem
researcher to confirm): `usb-device`, `aml`/`rsdp`, `x2apic`, `pcics`/`pciids`, `nvme`, `edid*`,
`i2c*`, `smithay` (compositor library with DRM backends, Linux-oriented), `wayland-client`,
`smithay-client-toolkit`, `wgpu`/`wgpu-hal`/`naga`, `vello`, `vello_cpu`, `tiny-skia`, `cosmic-text`,
`swash`, `glyphon`, `xkbcommon`.

## 5. Recommended staged strategy

### 5.1 Assumptions behind every number

- A1. One person-month (pm) = one experienced systems engineer, full time, working in a kernel that
  already boots on the target, with the substrate of §5.2 stage A in place.
- A2. Productivity calibration: Asterinas produced 265,186 Rust lines of kernel in 4.5 years with >50
  contributors (most part-time) [PAPER + measured]; its DRM core (5,791 lines) landed between the
  0.18.0 (2026-06-04) and 0.19.0 (2026-10-13) releases [DOC RELEASES.md]. I assume **1,000–2,000 lines
  of working, tested driver code per person-month** for substrate-style code and **300–600 lines per
  person-month** for code that encodes hardware behaviour. These are guesses within a factor of ~2.
- A3. No hardware-NDA knowledge is assumed; register definitions come from public specs and from
  reading MIT-licensed driver source.
- A4. The UI toolkit/compositor itself is out of scope; only kernel and graphics-driver work is costed.
- A5. A C toolchain for the target OS exists (needed for Mesa and for any reused C KMD).

### 5.2 Stages

| Stage | Deliverable | Reuse | Build natively in Rust | Estimate | Confidence |
|---|---|---|---|---|---|
| **A. Substrate** (parallel, ongoing) | IRQ/MSI-X, PCI/ECAM, DMA + IOMMU, MMIO, ACPI/DT, firmware loader, fd passing, mmap of device memory, monotonic clocks | `acpi` crate; Asterinas/OSTD design as a reference (IOMMU overhead measured ≤8.3%) | all | 12–24 pm | medium (calibrated on Asterinas component sizes) |
| **0. Firmware display + PS/2** | simpledrm-class framebuffer, serial, i8042; CPU-composited UI | Asterinas simpledrm 278 lines, i8042 1,543; `pc-keyboard` | framebuffer, i8042 | 2–4 pm | high |
| **1. DRM-lite + first real display driver** | 25-ioctl legacy KMS → extend to atomic, page flip/vblank events, PRIME, syncobj (~45–50 ioctls); libdrm-compatible; one native display-controller driver for one target platform; Mesa with softpipe/llvmpipe | Linux uapi headers (MIT / syscall-note); Mesa unmodified (softpipe 17k, llvmpipe 46k lines) | DRM-lite core 10–20k lines; display driver | 18–36 pm (core 6–12; display driver 6–12; Mesa port incl. libdrm 6–12) | medium-low: the display driver depends on A3 hardware |
| **2. virtio-gpu with 3D (Venus, optional virgl)** | GPU acceleration in every VM; this is also the CI and demo platform | `virtio-drivers` crate; Mesa venus (27k lines) + zink or virgl (11k); virtio spec | virtio transport (or reuse crate), virtio-gpu KMD (blobs, context-init, capsets), 11 ioctls | 9–18 pm (kernel 4–8; Mesa venus/zink/virgl port 5–10) | medium |
| **3. Bare-metal 3D, one vendor** | accelerated GL/Vulkan on one GPU family on real hardware | existing MIT-licensed C KMD (i915 or xe for Intel; amdgpu for AMD) inside a compatibility environment, ideally isolated; Mesa UMD unmodified | compat environment for the DRM subset; the kernel-facing ABI | 60–150 pm to first accelerated desktop + 10–20 pm/year tracking | low; depends on the compat layer's real size (FreeBSD LinuxKPI not measured) |
| **3′. Alternative to 3: rewrite the KMD in Rust** | same | register headers and documentation only | a Rust i915/xe/amdgpu equivalent | 300–1,000+ pm | low, but the order of magnitude is set by 150k–400k lines of C |
| **4. (optional) Driver domain** | Linux driver VM with GPU passthrough; host side exposes virtio-gpu/venus to the new OS | Linux as the driver guest | hypervisor, IOMMU, VFIO-like passthrough, venus host renderer | +60–120 pm on top of stage 2 | very low |
| Deferred until after stage 3 | HDR/colour management, hybrid-GPU muxing, USB4/Thunderbolt, full suspend/resume, NVIDIA pre-Turing, multi-vendor | | | not estimated | |

Totals [INFERRED]: **about 40–80 person-months to a desktop-compositor-ready kernel with real GPU
acceleration in VMs** (stages A, 0, 1, 2), and **a further 60–150 person-months for 3D on one vendor on
bare metal** via reuse. A native Rust 3D KMD is a multi-year, 10^3-pm-class project per vendor and should
not be on the critical path.

### 5.3 What to build natively first, what to reuse, what to defer

1. **Build natively (Rust):** the substrate; a uapi-compatible DRM/KMS core ("DRM-lite"); virtio
   including virtio-gpu; simple input (i8042, then xHCI + HID for keyboards, mice and touch digitisers);
   display-controller drivers for the specific machines the team owns.
2. **Reuse as-is:** the Linux DRM/KMS **uapi** (not the code) — because Mesa, Xorg modesetting and
   every Wayland compositor already speak it and it is MIT/syscall-note licensed; Mesa (unmodified C) for
   software rendering and for venus/virgl; the `acpi` and `virtio-drivers` crates.
3. **Reuse by hosting, not porting:** the vendor KMDs. Intel's and AMD's KMDs are permissively licensed
   C and are 10^5 lines each; hosting them (compat environment or driver VM) is an order of magnitude
   cheaper than rewriting and keeps the option to track upstream fixes.
4. **Defer:** native Rust 3D KMDs; HDR; NVIDIA (pre-GSP hardware needs the full nouveau; nova-core is
   GPL-2.0 and unfinished); any second GPU vendor before the first is stable.
5. **Do not skip vblank:** a firmware framebuffer has no vertical blanking signal; "fast desktop"
   perception depends on frame pacing, so stage 1's real display driver is on the critical path even if
   CPU rendering is the permanent fallback.

### 5.4 Risks and open measurements (in priority order)

1. CPU-rendering throughput on the lowest target hardware is unmeasured here; benchmark Vello CPU vs
   tiny-skia vs softpipe at 1080p and 1440p (and 2× scale) before committing to "CPU first".
2. The compat-environment size for a DRM KMD is unknown (§6); a 4–8-week spike hosting `virtio-gpu` or
   `xe` against a stub of the Linux driver-facing API would turn stage 3's estimate from low to medium
   confidence.
3. Licence: nova-core and Linux's virtio-gpu KMD are GPL-2.0; keep them out of a permissive tree. The
   derivative-work status of a reimplemented driver-facing API is a legal question.
4. uapi treadmill: Mesa tracks Linux uapi; every new ioctl a compositor starts to use must be
   implemented bit-exactly.
5. RedBear OS's claims, if confirmed by a third party, would lower stage 3's cost substantially; they
   are currently unsupported by any inspectable source.

## 6. Not verified

1. **Asterinas Linux Driver Framework**: mechanism, drivers, limits and the reason for its removal. Not
   in the 2026 tree or its commit history; no primary description retrieved (WebSearch rate-limited;
   the ATC'25 paper does not mention it). The assignment's phrase "Asterinas's Linux driver
   environment" could not be confirmed for the current project.
2. **Redox OS**: GitLab clone timed out; only Phoronix's summary of the Dec 2025 newsletter was read.
   Mesa/virgl status on Redox in 2026, and the Phoronix "September 2026" roundup, were not read.
3. **RedBear OS**: all statements are the project's own; source is not on a public host I could clone.
4. **Fuchsia**: driver-isolation pages 404'd; Mesa port cost, LoC, Starnix GPU path, Intel/Mali support
   details not retrieved.
5. **Haiku, DragonFly, FreeBSD LinuxKPI internals**: not fetched (only the FreeBSD wiki index and
   Mesa's build rules). No compat-layer line counts.
6. **MINIX 3 reincarnation server, Windows UMDF limits, Qubes/Xen driver domains, LVD paper numbers**:
   not fetched; no overhead figures for disaggregated drivers.
7. **Performance numbers**: none for Vello CPU, tiny-skia, llvmpipe throughput, Venus/gfxstream
   overhead, or Fuchsia Magma. The only measured overheads cited are Asterinas's (single vCPU, KVM).
8. **Person-years/contributors**: only Asterinas and Rust-for-Linux figures found; none for the other
   projects.
9. **Crates**: only `virtio-drivers`, `xhci`, `pc-keyboard`, `acpi`, `drm-fourcc`, `usbd-hid` were
   checked on crates.io (existence, version, date); feature coverage of `virtio-drivers` for virtio-gpu
   3D was not checked. All other crate names are from prior knowledge.
10. **amdgpu licence**: 596 of 657 files carry no SPDX tag; the MIT terms are assumed from the tagged
    files and general knowledge, not from the directory README.
11. **Asahi kernel driver**: verified absent from Linux 7.4-rc5; its out-of-tree size and mainline plans
    were not checked.
12. **Asterinas USB**: the ATC'25 paper lists USB controller and HID; I did not locate them in the tree.
13. All cost estimates in §5 are [INFERRED]; none is backed by a measured project of comparable scope
    except the Asterinas calibrations.

## 7. Sources

Repositories (commit hashes in §0 table; clone time 2026-11-30 14:02:22–14:02:44Z for my three):
- /var/tmp/os-research/repos/b4-linux — drivers/gpu/drm/*, drivers/gpu/nova-core, drivers/gpu/drm/{nova,tyr},
  rust/kernel, include/uapi/drm/*.h, include/uapi/linux/{virtio_gpu.h,input.h,input-event-codes.h},
  drivers/{usb,hid,input}, Documentation/gpu/nova/*, drivers/gpu/Makefile
- /var/tmp/os-research/repos/b4-serenity — Kernel/Devices/GPU/**, Kernel/Arch/aarch64/RPi/V3D,
  Kernel/{Bus/USB,Devices/Input}, Userland/Libraries/{LibGPU,LibSoftGPU,LibV3DGPU,LibVirtGPU,LibAccelGfx,
  LibGfx,LibGL,LibHID}, Userland/Services/WindowServer, Documentation/Kernel/GraphicsSubsystem.md
- /var/tmp/os-research/repos/b4-mesa — meson.build, include/drm-uapi, src/**, docs/drivers/{llvmpipe,
  venus,asahi}.rst, docs/license.rst
- /var/tmp/os-research/repos/asterinas — Components.toml, RELEASES.md, README.md, book/src/kernel/roadmap.md,
  book/src/SUMMARY.md, kernel/comps/{drm,simpledrm,i8042,uart}, kernel/core/comps/*; git log over all refs

Web:
- https://www.usenix.org/conference/atc25/presentation/peng-yuke and https://www.usenix.org/system/files/atc25-peng-yuke.pdf — Peng et al., "Asterinas: A Linux ABI-Compatible, Rust-Based Framekernel OS with a Small and Sound TCB", USENIX ATC '25, pp. 307–323
- https://asterinas.github.io/ and https://github.com/orgs/asterinas/repositories
- https://fuchsia.dev/fuchsia-src/concepts/graphics/magma
- https://www.phoronix.com/news/Redox-OS-Own-Intel-GPU-Driver (2026-01-06)
- https://www.redbearos.org
- https://wiki.freebsd.org/Graphics (last edited 2024-11-29)
- https://learn.microsoft.com/en-us/windows-hardware/drivers/wdf/user-mode-driver-framework-design-guide
- https://raw.githubusercontent.com/genodelabs/genode/master/repos/dde_linux/README
- https://github.com/linebender/vello/tree/main/vello_cpu
- https://crates.io/api/v1/crates/{virtio-drivers, xhci, pc-keyboard, acpi, drm-fourcc, usbd-hid}
- Unread (search hits only): https://www.phoronix.com/news/Redox-OS-September-2026, https://www.phoronix.com/news/Redox-OS-January-2026, https://www.phoronix.com/news/Redox-OS-Goes-EEVDF

Failed fetches (recorded so they are not mistaken for evidence): arxiv.org/abs/2504.13064 (an unrelated
mathematics paper), fuchsia.dev/fuchsia-src/concepts/drivers/{driver_isolation,driver-framework} (404),
doc.redox-os.org/book/ch05-04-graphics.html (404), doc.redox-os.org/book and redox-os.org/news (timeouts),
minix3.org/reliability.html (404), google.github.io/gfxstream (404), asahilinux.org (no GPU status),
git clone gitlab.redox-os.org/redox-os/redox.git (connection timed out).

## Appendix A: Raw measurements (reproducible)

Legend for all line counts: "lines" = newline count of concatenated files matched by the given
find expression (physical lines incl. comments/blank), measured on the host with GNU wc; they are
NOT sloc and not function counts. Commands are shown with `<repo>` = the clone path.

### A.1 Snapshots (clone time UTC 2026-11-30)

| Clone | Path | Commit | Commit date | Branch | Cloned (UTC) |
|---|---|---|---|---|---|
| torvalds/linux (sparse, blob:none, depth 1) | /var/tmp/os-research/repos/b4-linux | fe6ff8d5d675c01793b9f051d16055dd4aa75244 ("Linux 7.4-rc5") | 2026-11-29T14:20:14-08:00 | master | 14:02:22-14:02:27 |
| SerenityOS/serenity (depth 1) | /var/tmp/os-research/repos/b4-serenity | aff4fd4ed849cdff3dcd5194fa43ffd02a710344 | 2026-11-30T10:38:41+01:00 | master | 14:02:22-14:02:44 |
| mesa/mesa @ freedesktop (depth 1) | /var/tmp/os-research/repos/b4-mesa | 2a1934e29b57018a86ec5aa9db2cf263db76de4d | 2026-11-30T12:47:37Z | main | 14:02:22-14:02:42 |
| asterinas/asterinas (another researcher's full clone; read-only for me) | /var/tmp/os-research/repos/asterinas | 8c3943b217c97c05123b1af301f660cfa380e557 ("Add LoongArch FPU and SIMD support") | 2026-11-30T21:08:54+08:00 | main | not mine (dir mtime 14:01Z) |

### A.2 Linux 7.4-rc5 DRM subsystem

Command pattern: `find <dir> -type f \( -name '*.c' -o -name '*.h' \) -print0 | xargs -0 cat | wc -l`.

| Directory (drivers/gpu/drm/…) | lines (C+H) | files |
|---|---|---|
| whole drivers/gpu/drm | 8,673,967 | 7,739 |
| amd (all) | 6,739,879 | 2,987 |
| amd/include (mostly generated register headers) | 5,373,810 | 590 |
| amd/display | 709,887 | 1,322 |
| amd/amdgpu | 399,302 | 657 |
| amd/amdkfd | 49,377 | 62 |
| i915 (all) | 425,621 | 904 |
| i915/display | 208,278 | 345 |
| i915/gt | 94,268 | 226 |
| nouveau | 226,770 | 1,213 |
| radeon | 195,283 | 200 |
| xe | 152,021 | 553 |
| msm | 118,182 | 249 |
| core (top-level `drm_*.c` only) | 84,522 | 95 |
| vmwgfx | 46,862 | 67 |
| ttm | 11,622 | 26 |
| etnaviv | 10,838 | 32 |
| virtio (virtio-gpu) | 6,972 | 16 |
| scheduler | 5,397 | 10 |

Rust (`find <dir> -type f -name '*.rs' -print0 | xargs -0 cat | wc -l`):
`drivers/gpu/nova-core` = 19,223 lines / 86 files (gsp/ 5,152; firmware/ 1,623; falcon/ 781);
`drivers/gpu/drm/nova` = 327 lines / 4 files (driver.rs, file.rs, gem.rs, nova.rs);
`drivers/gpu/drm/tyr` = 5,381 lines / 12 files;
`rust/kernel` (all Rust kernel abstractions) = 62,930 lines / 169 files, of which `rust/kernel/drm` = 3,480.
[CODE b4-linux/drivers/gpu/nova-core/Kconfig] "for Nvidia GPUs based on the GPU System Processor (GSP). This is
true for Turing and later GPUs. This driver is work in progress and may not be functional."
`drivers/gpu/drm/asahi`: directory absent; no `asahi` in drivers/gpu/drm/Kconfig or Makefile;
`include/uapi/drm/asahi_drm.h` present, 1,194 lines.

ioctl surface (`rg -c '^#define\s+DRM_IOCTL_' <file>` over include/uapi/drm/*.h):
drm.h 111; i915_drm.h 62; radeon_drm.h 42; tegra_drm.h 22; amdgpu_drm.h 22; xe_drm.h 16;
vc4_drm.h 15; v3d_drm.h 14; pvr_drm.h 14; panfrost_drm.h 14; nouveau_drm.h 14; msm_drm.h 14;
virtgpu_drm.h 11; total over all headers 465 (`cat include/uapi/drm/*.h | grep -c -E '^#define[[:space:]]+DRM_IOCTL_'`).
Header sizes (`wc -l`): drm.h 1,480; drm_mode.h 1,632; drm_fourcc.h 1,985 lines.

Kernel dispatch tables (`rg -c 'DRM_IOCTL_DEF(_DRV)?\(' <file or dir>`): core drm_ioctl.c 78 entries
(of which legacy: GET_UNIQUE, SET_UNIQUE, BLOCK, UNBLOCK, ADD_DRAW, RM_DRAW, UPDATE_DRAW, FINISH,
MODE_GETGAMMA, MODE_SETGAMMA, MODE_ATTACHMODE, MODE_DETACHMODE, ADDFB, GEM_FLINK ≈ 14);
per driver (driver-private ioctls): i915 59, radeon 40, vmwgfx 33, amdgpu 22, xe 18, nouveau 18,
v3d 14, msm 14, virtgpu 11.

### A.3 Mesa main (2a1934e29b57)

`src/` total: 4,035,960 lines C/C++ in 7,489 files + 147,685 lines Rust in 291 files.
Top dirs (C/C++ lines): gallium 1,194,129; intel 477,488; amd 457,448; compiler 285,343; mesa 222,935;
nouveau 212,910; freedreno 168,441; panfrost 132,053; imagination 119,475; gfxstream 103,731;
util 102,300; vulkan 89,916; virtio 38,922; asahi 53,000; egl 24,910; glx 26,906; gbm 3,816; loader 2,155.

Components: include/drm-uapi 25,918 lines / 27 headers; src/loader 2,155 / 8 files
(loader.c, loader_dri_helper.c, loader_wayland_helper.c, pci_id_driver_map.h);
gallium/auxiliary 187,322; gallium/frontends 99,534 (224 files, part Rust);
softpipe 17,039 / 54; llvmpipe 45,619 / 101; zink 58,427 / 55;
src/virtio 38,922 / 122 (venus = src/virtio/vulkan 27,199 / 54); gallium/drivers/virgl 10,979 / 22;
src/asahi 53,000 / 158 (Rust) + gallium/drivers/asahi 13,321 / 17.
Dependencies: 160 files in src `#include <xf86drm.h>`; 56 files call `drmIoctl(`; 23 files call raw `ioctl(`;
277 files reference `drm-uapi/`.
Build rules [CODE meson.build]: line 162 `system_has_kms_drm`; line 200 Haiku → `['llvmpipe','softpipe']`;
line 441-448 `with_dri_platform` 'drm' / 'pseudo-drm' / 'none'; line 569 GBM requires DRM/KMS; lines
810-814 libdrm required for dri/dri2/gbm.

### A.4 SerenityOS master (aff4fd4ed849)

Kernel display drivers (`find <dir> -type f \( -name '*.cpp' -o -name '*.h' \) -print0 | xargs -0 cat | wc -l`):
Kernel/Devices/GPU = Intel 1,626; VirtIO 1,757; Console 826; 3dfx 783; VMWare 604; Bochs 437; Generic 185
(≈6.2k + top-level files); V3D (Raspberry Pi, Kernel/Arch/aarch64/RPi/V3D) 1,003; Kernel/Bus/USB 9,171;
Kernel/Devices/Input 3,142.
Userland: LibGPU 1,662 (abstraction); LibSoftGPU 3,414 (software rasteriser); LibV3DGPU 3,045 (userspace
V3D driver, 12 files); LibVirtGPU 1,418 (userspace virgl, includes VirGLProtocol.h); LibAccelGfx 1,880;
LibGfx 76,306; LibGL 6,884; WindowServer 16,380 (compositor, 56 files); LibHID 1,024.
`rg -l -i 'radeon|amdgpu' Kernel Userland` → no matches: there is NO AMD graphics driver in SerenityOS,
and the Intel driver is a kernel *display* driver (Gen 4), not a 3D driver.

### A.5 Asterinas main (8c3943b217c9)

`find <dir> -name '*.rs' -print0 | xargs -0 cat | wc -l`: kernel/comps/drm 5,791 lines / 27 files;
kernel/comps/simpledrm 278 / 1; kernel/comps/i8042 1,543 / 5; kernel/comps/uart 525 / 8;
kernel/core/comps/virtio 8,564; nvme 2,793; pci 2,262; block 2,031; framebuffer 1,632; input 1,257;
device 5,597; network 167. Total `kernel` + `ostd` = 265,186 lines.
Components.toml lists components: block, cmdline, console, core, device, drm, framebuffer, i8042, input,
logger, mlsdisk, network, nvme, pci, simpledrm, softirq, systree, time, uart, virtio.
No path in the 4,997-commit history (all refs) matches `ldf|sally|allycat|kmod|/bindings/`
(`git log --all --name-only --format='' | grep -i -E '…'`); no commit message matches
`git log -E -i --grep='Linux driver|ldf|sally|allycat|kmod|driver framework'` except two `mkmod` hits.
DRM ioctl dispatch [CODE kernel/comps/drm/src/ioctl/mod.rs]: 25 commands (`rg -o 'DRM_IOCTL_[A-Z0-9_]+' … | sort -u`);
file sizes: ioctl/kms.rs 1,160; file.rs 487; device.rs 313; ioctl/mod.rs 233; gem/mmap_offset.rs 179.
kms.rs:69 "TODO: Support atomic modesetting"; general.rs:75-78 PRIME not implemented.

### A.6 Linux USB / HID / input (7.4-rc5)

drivers/usb/core 28,117; drivers/usb/host 89,401 (xhci*.c alone 26,776); drivers/hid 166,603
(hid-multitouch.c 2,777); drivers/input 218,289; include/uapi/linux/input-event-codes.h 1,022;
input.h 539; virtio_gpu.h 469.

### A.7 SPDX licence tags (first `SPDX-License-Identifier` per file; `rg -o -m1 --no-filename`)

i915: 751 of 904 files tagged — MIT 733, GPL-2.0 18. xe: 553 of 553 — MIT 508, GPL-2.0(-only) 15,
"GPL-2.0 AND MIT" 17 (13 files carry other tags). nouveau: 397 of 1,213 — MIT 396, "GPL-2.0 OR MIT" 1.
amdgpu: 61 of 657 tagged — MIT 46, "GPL-2.0 OR MIT" 12, GPL-2.0-only 1 (2 files carry other tags). amd/display: 507 of 1,322 — MIT 481, "GPL-2.0 OR MIT" 26.
DRM core top-level .c: MIT 16, GPL-2.0-or-later 12, "GPL-2.0 or MIT" 7, "GPL-2.0 OR MIT" 4,
"GPL-2.0-only OR MIT" 4, GPL-2.0 4. include/uapi/drm: MIT 12, the rest "GPL-2.0 WITH Linux-syscall-note"
(or OR MIT / OR BSD-3-Clause). nova-core .rs: GPL-2.0 86 files (tyr: "GPL-2.0 or MIT" 12 files).
virtio-gpu KMD: GPL-2.0 2 files, MIT 1 file.

### A.8 crates.io (fetched 2026-11-30 via https://crates.io/api/v1/crates/<name>)

virtio-drivers 0.13.0 (2026-03-03; 448,840 downloads; "VirtIO guest drivers."); xhci 0.9.2 (2023-07-19;
125,049; "A library to handle xHCI"; MIT OR Apache-2.0); pc-keyboard 0.9.0 (2026-05-01; 650,532;
"PS/2 keyboard interface library."); acpi 6.1.1 (2026-03-08) and 7.0.0-pre2 (2026-11-15; 1,455,991;
"A pure-Rust library for interacting with ACPI"); drm-fourcc 2.2.0 (2021-09-05; 14,373,959; "Provides an
enum with every valid Direct Rendering Manager (DRM) format fourcc"); usbd-hid 0.10.2 (2026-09-02;
1,631,346; "A HID class for use with usb-device.").

---

## Addendum — corrections after independent verification (2026-11-30)

Verification report: [`verify/10-driver-gpu.md`](verify/10-driver-gpu.md) — forty verdict rows.
Every line count, every SPDX tag count, the Asterinas paper's numbers and the roadmap quotation
held exactly. Four qualitative or dated facts were wrong:

1. **§2, Asahi.** The Asahi Mesa driver is C/C++, not Rust — 66,321 lines across `src/asahi`
   and `src/gallium/drivers/asahi`, with no `.rs` file; the Linux tree carries only its UAPI
   header. This removes the only large data point for "Rust GPU drivers exist at scale": the
   in-tree Rust GPU corpus is about 25k lines of pre-functional kernel code (Nova plus Tyr),
   and all of Mesa, Asahi included, is C. A Rust operating system therefore needs a C-capable
   toolchain and ABI for its graphics stack.
2. **§2 and Appendix A, licences.** Linux's virtio-gpu kernel driver is MIT (13 of 16 files;
   `MODULE_LICENSE("GPL and additional rights")`), not GPL-2.0. `amdgpu` is MIT by header —
   642 of 657 files never mention the GPL — and its display code is 1,290 of 1,322 MIT; the low
   SPDX-tag count (61 of 657) hid this. With i915, xe and nouveau, about 1.1 million lines of
   AMD display and GPU driver code are in the permissively licensed pool. The UAPI headers of
   i915, xe and amdgpu are MIT.
3. **§2, Rust for Linux.** "19k lines upstream, 112k staged" is a 2024 statement, quoted by the
   Asterinas paper. In Linux 7.4-rc5, `rust/kernel` is 62,930 lines and the drivers hold
   another 37,606.
4. **§3 and Appendix A, counts.** `drm.h` defines 110 ioctls and the kernel dispatches 77 —
   one fewer each than stated (the extra hits were the `DRM_IOCTL_BASE` definition and the
   `DRM_IOCTL_DEF` macro). SerenityOS's `Kernel/Devices/GPU` is 7,233 lines across five drivers.

Also settled by the verification: RedBear OS has no public source tree — access is by SSH key
allowlist — so its Linux-driver compatibility layer can be neither evaluated nor reused.
Asterinas's DRM core dispatches exactly 25 ioctls, with atomic modesetting, page flip and
PRIME as explicit TODOs and no vblank ioctl; the Asterinas study (`01`) reports 28, and that
study's own verification arbitrates between the two.
