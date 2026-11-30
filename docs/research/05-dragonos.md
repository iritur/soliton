> **Soliton research dossier — study 05 of 15.** Prepared 2026-11-30 by an automated researcher from primary sources; evidence classes are defined in [00-methodology.md](00-methodology.md) §3.3. Nothing was built or run. Independent verification: [verify/05-dragonos.md](verify/05-dragonos.md); any corrections are recorded in the addendum at the end of this file.

# DragonOS — deep architectural study

Research date: 2026-11-30 (UTC). Read-only study; nothing was built or executed from the clone.
Evidence tags: [CODE path:symbol] read in source · [DOC url-or-path] project docs · [PAPER url] · [CLAIM url]
author/community statement without independent evidence · [INFERRED] my own reasoning.
Paths are relative to the clone at `/var/tmp/os-research/repos/dragonos` unless stated otherwise.
All LOC figures are raw lines (comments and blanks included) measured with `git ls-files | grep '\.rs$'` +
`wc -l`, or `find … -name '*.rs' -print0 | xargs -0 cat | wc -l` per directory.

## 0. Summary card

DragonOS is a **monolithic, Linux-ABI-compatible kernel written from scratch in Rust** (single crate
`dragonos_kernel`, ~568k raw Rust lines in `kernel/src` plus ~140k lines of vendored crates), built with the
**upstream nightly Rust toolchain** (`nightly-2026-02-24`, `-Zbuild-std`, JSON target specs — no toolchain fork,
no custom `std`, no custom libc: userland is stock Ubuntu 24.04 glibc/musl). It deliberately mirrors Linux's
design (device model, VFS, EEVDF/CFS scheduler, cgroup v2, namespaces, IRQ layers, procfs/sysfs) and measures
itself by gVisor's syscall test suite (6,192 cases passing on the 2026-11-30 HEAD according to its own dashboard).
It was founded by 龙进 (Long Jin, handles fslongjin/LoGin) in January 2022 as a hobby/student community project
and has been re-positioned during 2025–2026 from "independent server OS" to "lightweight guest OS for AI-agent
sandboxes and cloud-native workloads" (target platform: Tencent Cloud's CubeSandbox microVM). It is **not a
desktop OS and has essentially no GUI/GPU/input/power-management stack**; its value for a new OS project is as a
worked example of how to get a Rust kernel to run unmodified Linux distributions, and as a source of small
reusable mechanisms (link-section registration, initcall levels, compat-tracking CI dashboard). The project is
GPLv2, founder-centred (75% of commits) and has shipped no release in 2026.

| Item | Value | Evidence |
|---|---|---|
| Origin | First commit `eb37e8a20c9f` 2022-01-15 ("创建了boot程序！", fslongjin). Community founded July 2022; accepted into China's OSPP (开源之夏) 2023 | [CODE] `git rev-list --max-parents=0`; [DOC] https://dragonos.org/archives/174 |
| Latest commit | `cf2dd5dbf9bc3a0c6dc25a08f7b69aa6657750e4`, 2026-11-30T15:46:27+08:00, "fix(net): translate Unix message credentials for the receiver (#2744)" | [CODE] `git log -1` |
| Latest release | **V0.4.0, 2025-12-22** (`kernel/Cargo.toml` version = "0.4.0"); 14 tags, 10 GitHub releases; no tag in 2026 | [CODE] `git for-each-ref refs/tags`; [DOC] https://github.com/DragonOS-Community/DragonOS/releases |
| Licence(s) | **GPLv2** (README; root `LICENSE` is the GPL-2.0 text; GitHub SPDX `GPL-2.0`). Permissive island inside: smoltcp 0BSD, virtio-drivers MIT, static-keys MIT/Apache-2.0, rust-jhash BSD-3, another_ext4 MIT, intertrait (original MIT/Apache-2.0, DragonOS modifications GPLv2+). See §5 | [CODE] `LICENSE`, `kernel/crates/*/Cargo.toml` |
| Repository status | Active: 2,313 commits, 808 of them in 2026; 1,236 stars, 205 forks, 136 open issues, 16 open PRs (2026-11-30). Default branch `master` | [CODE] `git log`; https://api.github.com/orgs/DragonOS-Community/repos (one API call) |
| Governance / funding | Community Management Committee = Project Management Committee (7 people, chair 龙进), Legal & Compliance Committee, Finance & Audit Committee; 5 SIGs (Main, Cloud Provider, Network, Virtualization, Observation & Testing). Funding: corporate sponsors 中国·雅安大数据产业园 (中国雅云, since 2023, "long-term supporter"), Tencent Cloud EdgeOne (CDN, since the 0.3.0 cycle), 50+ individuals. Founder calls it "纯兴趣爱好驱动" (hobby-driven). No legal entity named ("©2022-2026 DragonOS Community") | [DOC] https://community.dragonos.org/governance/staff-info.html, /sigs/; https://dragonos.org/archives/393; https://dragonos.org/ |
| Stated goals | (a) "independent kernel written from scratch in Rust, Linux binary (ABI) compatibility"; (b) "lightweight Guest OS … run AI Agent sandboxes and cloud-native services efficiently and securely"; (c) long-term: "为国家数字基础设施建设注入完全独立自主的底层核心动力 … 2032年前" | [DOC] README.md; https://dragonos.org/ |
| Stated non-goals | None stated explicitly. Implied: not a general-purpose legacy kernel ("sheds the legacy baggage of traditional general-purpose kernels"); server/cloud only ("面向服务器领域"); no desktop ambitions found | [DOC] README.md:19; https://dragonos.org/ |

Provenance notes. The founder is 龙进 <longjin@dragonos.org> (earlier addresses `fslongjin@vip.qq.com`,
`longjin@RinGoTek.cn`) [CODE git log; DOC staff-info]. A CMC member, 汤峰, lists an `scut.edu.cn` address and
mentored an OSPP task on group scheduling [DOC https://dragonos.org/archives/174]; a contributor used an
`m.scnu.edu.cn` address in 2023 [CODE `git log`]. The website claims "more than 6 universities, nearly 60
developers" [DOC https://dragonos.org/]. The org also hosts teaching repos (`rust_camp_tutorial`,
`OS_lab_tutorial`, `rust_camp_code`) and contest CI images (`dragonos-oscomp-ci-docker`, `ci-os-contest-image`)
[DOC api.github.com/orgs/DragonOS-Community/repos]. Commercial ties: Tencent Cloud EdgeOne sponsors CDN, and
DragonOS targets Tencent Cloud's CubeSandbox; CubeSandbox's own README does **not** mention DragonOS
[DOC https://github.com/TencentCloud/CubeSandbox]. The `ringotek.cn` domain and `mirrors.ringotek.cn` mirror
suggest a company (RinGoTek) associated with the founder — **not verified** (no page names it).

## 1. Metrics

All measured 2026-11-30 on clone at `cf2dd5db` (clone time 14:55:29Z, `--filter=blob:none`, full history, not
shallow; submodule `kernel/submodules/DragonStub` initialised at `8515606674058ca81cd1c0b99453e326875c5c0d`,
a 2024-01-23 commit).

**GitHub (source: repo HTML page + one REST call, 2026-11-30):** 1,236 stars · 205 forks · 20 watching ·
136 open issues · 16 open PRs · 2,313 commits · 74 public repos in the DragonOS-Community org · licence label
"GPL-2.0". The website's own counters are stale (72 developers, 200,000+ LOC, 1,100+ PRs, 1,073 stars as of
2025-11-20) [DOC https://dragonos.org/].

**Commit / contributor metrics (commands: `git rev-list --count HEAD`, `git shortlog -sne HEAD`,
`git log --format='%cd' --date=format:'%Y-%m' HEAD | awk '{q=int((substr($0,6,2)-1)/3)+1; print substr($0,1,4)"-Q"q}' | sort | uniq -c`):**

- Commits: 2,313 total, 44 merge commits; 1,729 commit subjects end in `(#NNNN)` (squash-merged PRs); PR numbers
  reached #2744.
- Per year: 2022 = 654, 2023 = 225, 2024 = 257, 2025 = 369, 2026 (to 30 Nov) = 808.
- Distinct author identities: 129 by name+email, 104 by name (the repo has **no `.mailmap`**).
- **Bus factor = 1.** The founder authored 1,736 of 2,313 commits (75.1%) under eight identities
  (LoGin/fslongjin/login/longjin × 4 e-mail addresses). Next largest: 火花 82, a bot 40, linfeng 30, GnoCiYeH 25.
- Project-reported: "72 code contributors, 80+ participants" (2025-11-20) [CLAIM https://dragonos.org/archives/393].

| Quarter | Commits | | Quarter | Commits |
|---|---|---|---|---|
| 2022 Q1 | 124 | | 2024 Q4 | 56 |
| 2022 Q2 | 149 | | 2025 Q1 | 20 |
| 2022 Q3 | 271 | | 2025 Q2 | 64 |
| 2022 Q4 | 110 | | 2025 Q3 | 56 |
| 2023 Q1 | 50 | | 2025 Q4 | 229 |
| 2023 Q2 | 35 | | 2026 Q1 | 151 |
| 2023 Q3 | 55 | | 2026 Q2 | 100 |
| 2023 Q4 | 85 | | 2026 Q3 | 255 |
| 2024 Q1 | 92 | | 2026 Q4 (to 30 Nov) | 302 |
| 2024 Q2 | 72 | | | |
| 2024 Q3 | 37 | | | |

Read: a 2023–2025 trough (20–92/quarter) followed by an order-of-magnitude surge from 2025 Q4, driven by the
founder and (since 2026) heavy use of AI coding agents (see §2.12).

**Size by language (command: `git ls-files | grep -v '^docs/' | grep -E "\.rs$" | while read f; do wc -l < "$f"; done | awk '{s+=$1} END {print s}'`, repeated per extension):** Rust 728,365 lines in 2,063 files; C 3,339; headers 5,431; asm (.S) 2,126; Markdown 6,127 (outside docs/); Python 13,584; shell 9,540; TOML 4,721; Nix 1,364; JSON 4,495. GitHub's language panel was not rendered in the fetch.

**Size by top-level directory (Rust lines):** `kernel/src` 568,106 (1,592 files) · `kernel/crates` 140,136 (312 files) · `tools` 11,735 · `user` 7,439 · `build-scripts` 934 · `docs` 0 (263 Markdown files, 1,877 tracked files).

**`kernel/src` by subsystem (Rust lines):** filesystem 145,083 · net 92,026 · driver 82,348 · mm 55,738 ·
process 40,597 · arch 38,024 (x86_64/riscv64/loongarch64, incl. the 11,354-line VMX hypervisor) · libs 19,422 ·
ipc 18,565 · sched 10,760 · rcu 8,949 · time 8,864 · cgroup 8,475 · exception 7,897 · bpf 5,484 · debug 4,453 ·
security 3,870 · syscall 3,334 · virt 3,232 · tracepoint 1,670 · perf 2,370 · init 2,259 · smp 912.
Sub-breakdown: `filesystem/` = vfs 42,669, fuse 22,262, page_cache 20,857, procfs 13,688, ext4 glue 10,610, FAT
7,266, overlayfs 6,298, cgroup2 3,661, tmpfs 3,213, devfs/kernfs/sysfs/epoll/ramfs/fsnotify/inotify/devpts ≈ 9,700.
`net/` = socket 51,113, route 8,255, conntrack 7,372, nftables 7,173, syscall 3,133, rest ≈ 15,000. `driver/` =
net 19,757, tty 12,103, base 11,379, block 6,441, virtio 5,709, pci 5,208, video 5,112, disk 3,161, serial 2,312,
input 2,238, acpi 2,187, others ≈ 4,900. `mm/` = ucontext 13,301, allocator 8,319, page 6,711, syscall 2,586,
compaction 1,799, tlb 1,177, vmalloc 885, rest ≈ 20,300 (single files such as `page.rs` 4,659).

**Number of crates:** kernel workspace = 1 main crate + 32 package manifests under `kernel/crates/` (27
directories; incl. sub-crates `unified-init/macros`, `intertrait/macros`, `smoltcp/fuzz`, `another_ext4/{ext4_fuse,ext4_test}`).
Largest vendored: smoltcp 71,545 · another_ext4 41,327 · virtio-drivers 12,385 · rust-slabmalloc 2,400 · bitmap
2,267 · intertrait 1,696 · static-keys 1,428 · uprobe 736 · net-gso 672 · tpacket 641 · crc 641 · kprobe 624.
Build tooling: `build-scripts/` 3 crates (`kernel_build`, `gen_kallsyms`); `tools/dadk` 4 crates (GPL-2.0-only);
`tools/debugging/logmonitor`.

**Test inventory (commands: `rg -c '^\s*#\[test\]' <dir>` summed per file; `git ls-files 'kernel/**' | grep -E 'selftest|torture|_tests?\.rs$|test_support'`):**

| Layer | Count | Where / how it runs |
|---|---|---|
| Host unit tests in kernel/src | 824 `#[test]` in 127 files | `make -C kernel test` = `cargo test --workspace --exclude dragonos_kernel` (CI "kernel-static-test") |
| Host tests in vendored crates (excl. smoltcp) | 1,230 | same |
| smoltcp tests | 700 | CI "smoltcp" (fmt, clippy, test matrix, fuzz) |
| In-kernel self-tests | 102 files named `*selftest*`, `torture.rs`, `*_tests.rs`, `test_support.rs` | enabled by Cargo features `mm_selftest`, `sched_selftest`, `cred_selftest`, `kprobe_test`, `static_keys_test` ("disabled in ordinary kernels; enabled by dunitest CI") [CODE `kernel/Cargo.toml:28-35`] |
| In-guest tests ("dunitest") | 12 `#[test]`, 1,428 Rust lines, suites demo/fuse/normal | run inside DragonOS under QEMU (`make test-dunit`) |
| gVisor syscall tests | whitelist of ~150 test programs + per-program blocklists (`user/apps/tests/syscall/gvisor/`) | run inside DragonOS under QEMU (`make test-syscall`), results uploaded to the public dashboard |

**CI configuration (`.github/workflows/`, 16 files):** `test-x86.yml` (gVisor syscall tests in QEMU, 75 min
timeout, on push/PR to master/feat-*/fix-*) · `dunitest.yml` (in-guest tests, 50 min) · `makefile.yml` "Build
Check" (format check, `cargo test` on host, kernel build for x86_64/riscv64/loongarch64 — the build and format
jobs are `continue-on-error: true`) · `riscv64-smoke.yml` (RISC-V boot smoke) · `test-mm.yaml` (host MM tests,
slab valgrind stress) · `smoltcp.yml` · `nightly-build.yml` (nightly image, published) ·
`publish-dragonos-docker-image.yml` · `sync-to-cnb.yml` (mirror to cnb.cool) · `dadk.yml` · `docs.yml` /
`docs-multiversion.yml` · `claude-action.yml` ("Claude PR Action") and `claude-cr.yml` ("Claude Code Review",
AI review on `pull_request_target`) · `issue-checker.yml`.

**Measured compatibility (project's own dashboard, public API):** run #932 for `master@cf2dd5db`, 2026-11-30T08:24Z,
test type `gvisor`, status `passed`: **6,387 test cases recorded — 6,192 passed, 195 skipped, 0 failed** across
137 distinct test-suite name prefixes (TCP, Unix, UDP, raw-socket, pipe, mount, msync suites dominate). Command:
`curl -s https://ci-dashboard.dragonos.org/api/v1/test-runs/932 | grep -o '"status":"[a-z_]*"' | sort | uniq -c`.
The dashboard holds 932 runs since 2025-11-17. This is the project's self-measurement (QEMU on GitHub-hosted
runners); no third party has reproduced it that I could find.

## 2. Architecture

### 2.1 Kernel model & privilege structure (critical)

- **Monolithic, single address space, static link.** One crate `dragonos_kernel` (`crate-type = ["staticlib"]`,
  linked by `kernel/src/Makefile` into `kernel.elf`) with 25 top-level modules declared in `kernel/src/lib.rs`
  (24 unconditional + `virt` under `cfg(target_arch = "x86_64")`):
  `arch, libs, include, bpf, cgroup, debug, driver, exception, filesystem, init, ipc, misc, mm, net, perf, process,
  rcu, sched, security, smp, syscall, text_patch, time, tracepoint, virt`. No user-space servers, no loadable
  kernel modules: `sys_init_module` is an explicit stub ("在DragonOS中，我们并不支持内核模块加载" — returns
  EPERM without CAP_SYS_ADMIN, else EINVAL) [CODE `kernel/src/process/syscall/sys_init_module.rs:SysInitModule::handle`].
- **Privilege levels:** classic ring 0 / ring 3 (`USER_CS`/`USER_DS` set on execve) [CODE
  `kernel/src/arch/x86_64/process/syscall.rs:Syscall::arch_do_execve`]; kernel threads share the kernel address
  space; physical memory is linearly mapped at `PHYS_OFFSET + KERNEL_LINK_OFFSET` [CODE
  `kernel/src/mm/mod.rs:MemoryManagementArch`].
- **Layering = Linux's layering, re-expressed as Rust modules.** Top-level dirs mirror Linux kernel dirs
  (`mm/`, `net/`, `fs/`→`filesystem/`, `drivers/`→`driver/`, `kernel/`→`libs/`,`init/`, `ipc/`, `security/`,
  `init/`); sub-structure also mirrors it (`driver/base/{kobject,kset,class,subsys,device,platform}`,
  `exception/{irqdesc,irqdomain,irqchip,irqdata,softirq,tasklet,workqueue}`, `cgroup/{cpu,cpuset,memory,freezer}`,
  `net/{conntrack,nftables,route,neighbor}`). `initcall.rs` defines Linux's nine initcall levels
  (PURE, CORE, POSTCORE, ARCH, SUBSYS, FS, ROOTFS, DEVICE, LATE) [CODE `kernel/src/init/initcall.rs`].
- **Arch dispatch is compile-time:** `arch/mod.rs` does `#[cfg(target_arch = "x86_64")] pub use self::x86_64::*;`
  so generic code refers to `crate::arch::MMArch`, `CurrentIrqArch`, `CurrentSMPArch`, `CurrentSchedArch`,
  `KVMArch` type aliases/traits chosen by `cfg` [CODE `kernel/src/arch/mod.rs:6-19`]. Traits:
  `MemoryManagementArch` (mm/mod.rs:522), `InterruptArch` (exception/mod.rs:35), `Scheduler`/`SchedArch`
  (sched/mod.rs:257, 476), `SMPArch` (smp/mod.rs), `TraitPciArch`, `BootCallbacks` (init/boot.rs).
- **Rust `std` story:** `#![no_std]` + `extern crate alloc` + own global allocator (`KERNEL_ALLOCATOR`)
  [CODE `kernel/src/lib.rs:1-121`]. Built with `cargo +nightly-2026-02-24 -Zjson-target-spec
  -Zbuild-std=core,alloc,compiler_builtins -Zbuild-std-features=compiler-builtins-mem --target arch/<arch>/<arch>-unknown-none*.json`
  [CODE `kernel/Makefile:23-30, 60-63`; `kernel/rust-toolchain.toml`]. The "port" consists only of: three JSON
  target specs (`x86_64-unknown-none.json`: `code-model: kernel`, soft-float, `panic-strategy: abort`, PIE,
  rust-lld), five `.S` files on x86_64 (entry, AP boot, kexec relocate, VMX entry; one on riscv64, none on
  loongarch64), a `build.rs` that compiles them with `cc`, a bindgen step (only loongarch64 has a backend),
  and generators for `kallsyms` and version info
  [CODE `build-scripts/kernel_build/src/{lib.rs,cfiles/arch/x86_64.rs}`]. **No Rust toolchain fork and no custom
  `std`:** the org has no `rust` fork among 74 repos [DOC api.github.com]; the legacy `tools/init_rust_toolchain.sh`
  (writes an `x86_64-unknown-dragonos` target spec for Rust 1.66) and the org's `drstd` repo (by name a DragonOS
  Rust `std`, last push 2023-11, not inspected) are abandoned. The kernel opts into 17 unstable features in `lib.rs`
  (`allocator_api`, `arbitrary_self_types`, `const_trait_impl`, `core_intrinsics`, `c_variadic`, `negative_impls`,
  `sync_unsafe_cell`, `linkage`, `panic_can_unwind`, …). Unwinding is enabled (`-Cpanic=unwind`, `unwinding`
  crate) so syscalls are wrapped in `kernel_catch_unwind` [CODE `kernel/src/syscall/mod.rs:Syscall::catch_handle`].
  The crate needs `#![recursion_limit = "256"]` because "the kernel's object graph is one strongly-connected
  component" — a load-bearing comment in `lib.rs:20-31`.
- **Safety posture (self-reported):** "注重内存安全、并发安全" [DOC AGENTS.md]. Measured proxies (grep, rough):
  3,493 `unsafe` tokens, 183 `static mut`, 155 call sites of `force_mut()` (returns `&mut Self` from `&self` on
  `Arc`-shared scheduler/process objects, e.g. `sched/mod.rs:604,610`, `sched/fair.rs:196,644`), 747
  TODO/FIXME/`todo!()`/`unimplemented!()` tokens, 5 files `#[allow(static_mut_refs)]`, compiled with
  `-fno-stack-protector`. [INFERRED] Rust gives local memory safety, but the Linux-shaped shared-mutable object
  graph (PCB, run queues, device model) is mutated through interior-mutability escapes — this is the price of
  mirroring Linux rather than redesigning ownership.
- **Hardening present by grep:** SMEP (4 files), SMAP (6), PKU (`arch/x86_64/mm/pkru.rs`), kernel-stack guard
  pages behind the `kstack_protect` feature ("内核栈占用会*2"), double-fault IST stack. Absent by grep: KASLR
  (0 files), stack canaries, KASAN. A dedicated `exception/extable.rs` + "extable safe copy" design provides
  user-access fault recovery [DOC `docs/zh/kernel/memory_management/extable_safe_copy_design.md`].

### 2.2 Boot path

- **x86_64:** the kernel image embeds a Multiboot1 header, a Multiboot2 header (framebuffer tag 1440×900×32) and
  an ELF note carrying a **Xen PVH** entry (`__linux32_pvh_boot`) [CODE
  `kernel/src/arch/x86_64/asm/head.S:95-158`]. Real boot protocols: **Multiboot2** (GRUB, legacy BIOS or UEFI via
  GRUB) and **PVH** (QEMU `-kernel`, Xen). Three further entry types are decoded but spin forever
  (`Linux32 | Linux64 | Multiboot => loop { spin_loop(); }`) [CODE `kernel/src/arch/x86_64/init/boot.rs:39-52`].
  `head.S` builds temporary page tables, enters long mode and jumps to `kernel_main(mb2_info, mb2_magic,
  bsp_gdt_size, bsp_idt_size, boot_entry_type)` → `early_boot_init` → `start_kernel()` [CODE
  `kernel/src/arch/x86_64/init/mod.rs:kernel_main`]. Disk images are produced by `tools/write_disk_image.sh`
  (`--bios=legacy|uefi`) with GRUB installed by `tools/grub_auto_install.sh`; OVMF firmware is bundled under
  `tools/arch/*/efi/`.
- **`start_kernel` order** [CODE `kernel/src/init/init.rs:do_start_kernel`]: serial + framebuffer earlycon and
  printk → `early_setup_arch` (GDT/IDT/TSS/traps) → cmdline → **`mm_init`** → `init_intertrait` (builds the
  trait-cast tables) → syscall table → `vfs_init` → `driver_init` → `acpi_init` → `sched_init` → `process_init`
  → `rcu::init` → `cgroup2_init` → `early_smp_init` → `irq_init` → `prepare_cpus` → bottom halves →
  clocksource/timekeeping/timers → `kthread_init` → `setup_arch_post` (kvm-clock/HPET/ACPI-PM/TSC) → futex →
  `init_bpf_system` → static keys → `vmx_init()` (feature `kvm`).
- **RISC-V 64:** "opensbi → uboot → DragonStub → kernel", "使得DragonOS内核与具体的硬件板卡解耦" (same
  binary across boards) [DOC `docs/zh/kernel/boot/bootloader.md`]; QEMU runs `-machine virt -cpu sifive-u54`
  with U-Boot as `-kernel` payload [CODE `tools/run-qemu.sh:557-562, 978-989`]. **LoongArch64:** `-machine virt`.
- **Bootloader abstraction:** trait `BootCallbacks` (kernel cmdline, ACPI args, framebuffer, memory map,
  initramfs) implemented per bootloader (multiboot2, PVH, DragonStub, UEFI) and registered at boot [DOC
  bootloader.md; CODE `kernel/src/arch/riscv64/init/dragonstub.rs`]. **DragonStub** = a C "standalone EFI stub for
  the kernel, based on the Linux EFI stub" (GPLv2; the pinned submodule commit dates from 2024-01 and several of
  its callbacks are `unimplemented!()`/error-log stubs).
- **kexec + initramfs:** `init/kexec/`, `arch/*/kexec.rs`, `relocate_kernel_64.S`, feature `initram` with
  `INITRAM_PATH` (xz-compressed cpio). "x86 kexec+initram 完成闭环，可将DragonOS作为引导程序，启动Linux kernel"
  [CLAIM https://dragonos.org/archives/393].
- **QEMU reference config** [CODE `tools/run-qemu.sh`]: x86_64 `-machine q35`, `-cpu host` with KVM or
  `IvyBridge` with TCG, virtio-blk-pci (+ `pci-bridge`, `pcie-root-port`), virtio-rng, optional virtio-serial
  console, virtiofsd, vsock; kernel cmdline ` rw init=/bin/busybox init …`.

### 2.3 Execution model

- **Process/thread:** one `ProcessControlBlock` type for user threads and kernel threads (`process/task.rs`
  2,591 lines; `fork.rs` 1,530; `exec.rs` 1,017; `kthread.rs` 1,055; `exit.rs` 1,107). Linux process-groups,
  sessions, thread-groups, pidfd, `clone3`, ptrace (`process/ptrace/`, added 2026-08, PR #2198), rseq, POSIX
  timers, seccomp, usermodehelper ("call_usermodehelper"-like) [CODE `kernel/src/process/` file list].
- **Scheduler = port of Linux 6.6's EEVDF-era fair class + RT class** [CODE `kernel/src/sched/`]: per-CPU
  `CpuRunQueue` owning class subtrees (`fair.rs` 2,371, `realtime.rs` 555, `fifo_demo.rs` 993 — a per-CPU FIFO
  "smoke test" class behind feature `fifo_demo`, `idle.rs`); `Scheduler` trait with `enqueue/dequeue/yield_task/
  check_preempt_current/pick_next_task/tick/task_fork/put_prev_task` [CODE `sched/mod.rs:257-291`]. The fair
  class has `vruntime`, `vlag`, `deadline`, `pick_eevdf_entity` and an **AVL tree ordered by vruntime that
  augments subtree minimum deadline** ("按 vruntime 排序并维护子树最小 deadline 的 EEVDF timeline")
  [CODE `sched/fair_tree.rs:9-55`; `sched/fair.rs:361-396, 929`]. Also ported: PELT (`pelt.rs`, `pelt_list.rs`),
  CFS bandwidth (`cfs_bandwidth.rs`), task groups (`fair_group.rs`), load average, cputime, a `SchedFeature`
  bitflag set mirroring `sched_features` (`PLACE_LAG`, `RUN_TO_PARITY`, `BASE_SLICE`, `UTIL_EST`…)
  [CODE `sched/mod.rs:238-255, 1071-1096`]. CPU selection is simplified: `select_task_rq` = fork → idle CPU or
  least-loaded by `nr_running`; wake → first idle CPU in the allowed mask, else least-loaded [CODE
  `sched/mod.rs:133-236`]. No load balancing, no domains/topology levels, no EEVDF "lag" based placement beyond
  the feature flags; no periodic load balancing and no sched domains (`rg -i 'load_balance|sched_domain'
  kernel/src/sched` → 0 hits) — [INFERRED] fine for ≤16 vCPUs, a ceiling beyond that.
- **Tick:** `HZ = 250` tick-driven preemption [CODE `kernel/src/time/clocksource.rs:74`], `USER_HZ = 100`.
  `schedule()` **panics** if `preempt_count != 0` [DOC `docs/zh/kernel/sched/core.md`].
- **SMP:** `smp/cpu/mod.rs` (493 lines) manages present/possible/online sets and CPU hotplug states; AP boot via
  `apu_boot.S`; `kick_cpu()` (reschedule IPI) exists only on x86_64 (`kick_cpu_supported() = cfg!(x86_64)`)
  [CODE `kernel/src/smp/mod.rs:35-73`]. **Per-CPU variables are a `Vec<T>` indexed by CPU id with a hard cap
  `PerCpu::MAX_CPU_NUM = 16`** and unconditional `unsafe impl Sync/Send` [CODE `kernel/src/mm/percpu.rs:26-27,
  59-108`]; `PerCpu::init()` has no caller, so every `PerCpuVar` is allocated for 16 CPUs [INFERRED from
  `rg 'PerCpu::init\(\)'`].
- **Bottom halves:** softirq vectors, tasklets, workqueues, `softirqd` kthreads — Linux's model
  [CODE `kernel/src/exception/{softirq,tasklet,workqueue,softirqd}.rs`].
- **Kernel synchronisation primitives are home-grown:** `libs/{spinlock,mutex,rwlock,rwsem,semaphore,wait_queue,
completion}.rs`, with design docs for each (`docs/zh/kernel/locking/`, `sched/wait_queue.md` 899 lines).

### 2.4 Memory management

- **Physical allocator:** two-zone buddy allocator (zones `Dma32`, `Normal`; `MIN_ORDER = 12` (4 KiB) to
  `MAX_ORDER = 31` byte-orders), with `free_index`, `placement` map, reserve levels, watermarks, zone-pressure
  snapshots, compaction, "reporting" (free-page reporting to the hypervisor) and failure-reason diagnostics
  [CODE `kernel/src/mm/allocator/buddy.rs:28-120` + `buddy/{free_index,placement,recovery,reporting,compaction}.rs`
  — 4,607 lines]; `bump.rs` for early boot; `memblock.rs`; slab on top (`allocator/slab.rs`, vendored
  `rust-slabmalloc`); `kernel_allocator.rs` + `heap.rs` implement `GlobalAlloc`; `mmio_buddy.rs` for MMIO space.
- **Page tables:** generic code in `mm/page.rs` (4,659 lines) over `MemoryManagementArch` constants/flags
  (levels, entry shift, huge-page/global/NX bits, `entry_is_leaf()` so RISC-V encodes leaf-ness by permission
  bits) [CODE `mm/mod.rs:522-597`]; arch backends are thin (`arch/x86_64/mm/` 2,019 lines: barrier, bump, cache,
  fault, pkru). `PageMapper`/`PageFlusher` split kernel vs user mappers; `mmu_gather.rs` (Linux-style batched
  unmapping), `tlb.rs` + `lazy_mm_drop.rs` (lazy TLB / mm reuse), `kernel_mapper.rs`, `vmalloc/`, `early_ioremap`,
  `device_linear`, `dma.rs`, `cpu_buffer.rs`.
- **User address space:** `mm/ucontext/` (13,301 lines: `address_space.rs`, `vma.rs`, `mmap.rs`, `mremap.rs`,
  `mapper.rs`, `mappings.rs`, `limits.rs`, `stack.rs`, `uprobe/`, `oom_reap.rs`), demand paging, COW, rmap
  (`page_rmap.rs`), page migration/retirement (`page/{migration,retirement}.rs`), `madvise.rs`, `mincore.rs`.
- **Page cache & reclaim:** `filesystem/page_cache/` (15,606) + `page_cache.rs` (5,251), `page_lru.rs`,
  `readahead.rs`, `compaction.rs` + background compaction, `memory_availability.rs`, `memory_notify.rs`
  (notifier chain for memory pressure), `remote_access.rs`.
- **OOM:** `mm/oom.rs` (1,010) "全局状态机，缺页路径触发" (global state machine triggered from the fault path)
  + `oom_reaper.rs`, `oom_wait.rs`, `oom/denial.rs`, `oom/workspace.rs`, design doc `memory_management/oom_killer.md`
  (317 lines) [CODE; DOC].
- **Guest-memory features:** `balloon.rs` (virtio-balloon), page reporting, virtio-pmem, cgroup v2 memory
  controller with high/max limits, `high::handle_user_return()` throttling hooked into the syscall return path
  [CODE `kernel/src/arch/x86_64/syscall/mod.rs:104-112`; `cgroup/memory/*`].
- **Recent churn signals:** transactional page migration (#2467), "sparse virtual backing for large kernel heap
  allocations" (#2554), `mm_selftest` fault injection — MM was reworked throughout 2026 [CODE git log].

### 2.5 IPC & ABI (critical)

- **Syscall ABI = Linux x86_64 / riscv64 / loongarch64 syscall numbers.** `arch/x86_64/syscall/nr.rs` defines
  355 numbers (0 `read` … 452 `fchmodat2`, i.e. Linux ≤ 6.6), riscv64 and loongarch64 define 302 each
  [CODE `rg -c 'pub const SYS_'`]. Entry: `syscall`/`sysret` via LSTAR/FMASK (0x47700) plus an `int 0x80` gate;
  arguments from rdi, rsi, rdx, r10, r8, r9; return in rax as `-errno`; `rax` is pre-set to `-ENOSYS` on entry
  like Linux [CODE `kernel/src/arch/x86_64/syscall/mod.rs:syscall_handler, init_syscall_64`]. Dispatch:
  `Syscall::handle` runs ptrace syscall-stop, then **seccomp**, then a 512-entry table indexed by nr built at boot
  from link section `.syscall_table`, where every handler registers itself with
  `syscall_table_macros::declare_syscall!(SYS_XXX, HandlerType)` [CODE `kernel/src/syscall/table.rs:83-132`;
  `kernel/crates/syscall_table_macros/src/lib.rs`]. **281 `declare_syscall!` invocations** (+4 DragonOS-specific
  numbers 100000–100003: `put_string`, `sbrk`, `clock`, `sched`, marked for deletion) [CODE
  `rg -c 'declare_syscall!\('`; `syscall/mod.rs:27-31`]. Unregistered nr → logged `ENOSYS`. Handlers implement
  `trait Syscall { fn num_args(); fn handle(&self, args: &[usize], frame: &mut TrapFrame) -> Result<usize,
  SystemError>; fn entry_format() }` — a `&'static dyn Syscall` per call: **dynamic dispatch + an args array per
  syscall** [INFERRED: a small but real per-call indirect-call cost vs Linux's direct table]. 258 `sys_*.rs`
  files: filesystem 108, process 53, ipc 24, net 18, mm 17, time 16, sched 10, others 12.
- **How programs are built:** as ordinary **Linux** programs. User apps target `x86_64-unknown-linux-gnu`,
  `x86_64-unknown-linux-musl`, `riscv64gc-unknown-linux-{gnu,musl}`, `loongarch64-unknown-linux-gnu` with the
  host cross gcc as linker [CODE `user/apps/r_unitest/.cargo/config.toml`; `rg` of triples]. No custom libc: the
  default x86_64 rootfs is **Ubuntu 24.04** (`config/rootfs-manifests/ubuntu2404.toml`, base image
  `ubuntu:24.04`, ext4), with DADK packages of Ubuntu binaries (glibc, coreutils, util-linux, findutils, grep)
  [CODE `user/dadk/config/sets/{ubuntu2404,default}/`]; `default` manifest is a 2 GiB FAT32 image with busybox,
  musl 1.2.4, dropbear, etc. Dynamic linking is supported (ld.so from glibc). History: until 0.1.9 the project
  shipped a relibc fork and its own C libc; both were removed in PR #529 [DOC `docs/zh/community/ChangeLog/V0.1.x/V0.1.9.md:299`].
  [INFERRED] This was the single most consequential decision in the project: it removed libc/toolchain
  maintenance and made "runs MySQL/ClickHouse/Redis/Go/Python" plausible, at the cost of being permanently
  chained to glibc's kernel expectations.
- **IPC = the Linux set:** anonymous/FIFO pipes (`ipc/pipe/`), SysV semaphores with sem_undo (`ipc/sem*`),
  SysV shm (`ipc/shm.rs`), POSIX mqueue (`filesystem/mqueue.rs`), full POSIX signals (`ipc/signal*.rs`,
  `sighand.rs`, `signalfd.rs`, `signal_quota.rs`), futex incl. PI and robust lists (`libs/futex/`, selftests),
  Unix-domain sockets with credentials and cmsg (`net/socket/unix/`), netlink/rtnetlink, **virtio-vsock**
  guest↔host channel (`net/socket/vsock/`), eventfd/timerfd/epoll/inotify/fsnotify, pidfd. No novel IPC
  primitive; no async/message-passing core.
- **Other ABI surfaces:** procfs (13.7k lines), sysfs via kernfs/kobject, cgroup2 fs, devfs/devpts, `ioctl`
  layering, `ioctl`-style `/dev/kvm` UAPI (`arch/x86_64/vm/uapi.rs`), `ptrace` UAPI, eBPF UAPI (maps, prog,
  `bpf()` syscall).

### 2.6 Module & driver model (critical)

- **Driver model = Linux device model ported 1:1 in Rust:** `kobject`/`kset`/`kobj_type` with sysfs attributes
  (`driver/base/kobject.rs` 518, `kset.rs` 243), `class`/`subsys` (`class.rs`, `subsys.rs`), `bus` with
  `probe/remove/shutdown/suspend/resume/match_device` defaults (`device/bus.rs:104-178`), `Device` and `Driver`
  traits with common data + `attribute_groups` (`device/mod.rs:259-343`, `device/driver.rs:55`), device number
  allocation, `DeviceManager`/`BusManager`/`DriverManager`, platform bus with `CompatibleTable` (a `BTreeSet<&'static str>`
  of "compatible" strings, matched by set intersection) (`platform/mod.rs:37-102`). Comments cite Linux sources
  line-by-line (e.g. "参考： …/linux-6.1.9/drivers/base/platform.c#1511").
- **Trait-object casting via `intertrait`:** because the model stores `Arc<dyn KObject>` and must recover
  `Arc<dyn Device>`, every `Device` impl must be annotated `#[cast_to([sync] Device)]`; the code documents that
  omitting it "会导致资源泄露" (leaks resources and skips `release()`) [CODE `driver/base/device/mod.rs:250-259`].
  `intertrait` (fork of CodeChain's crate, 1,696 lines) builds a global cast table with `linkme` distributed
  slices; `init_intertrait()` runs at boot [CODE `init/init.rs:76`]. `VFS` uses the same idea (`CastFromSync`).
- **Registration without central tables:** `unified-init` (`#[unified_init(SLICE)]` on a `fn() -> Result<(),
  SystemError>` places it in a `linkme::distributed_slice`) — 54 uses, incl. `PLATFORM_DEVICE_INITIALIZER`
  [CODE `kernel/crates/unified-init`; `rg -c '#\[unified_init\('`].
- **Buses and controllers:** PCI/PCIe ECAM (`driver/pci/`, 5,208 lines, `TraitPciArch`), ACPI (`driver/acpi/`
  via forked `acpi-rs`/`aml`, with AML interpreter; PM timer, reboot), open-firmware device tree (`open_firmware/`,
  forked `fdt`), MSI (`arch/*/msi.rs`, `exception/msi.rs`), irqchip drivers (riscv PLIC/intc; x86 APIC in
  `arch/x86_64/driver/apic/{xapic,x2apic}`), HPET, TSC/kvm-clock/ACPI-PM clocksources with rating.
- **Device coverage (in-tree):** virtio (blk, net, console, fs/virtiofs, vsock, balloon, pmem, rng; PCI + MMIO
  transports; `driver/virtio/` 5,709 + vendored `virtio-drivers` 12,385), loop device, AHCI, e1000e NIC, PS/2
  keyboard/mouse + serio, 8250 serial, TTY/PTY/line disciplines/virtual terminal (12,103 lines), CMOS RTC,
  vesafb/framebuffer core/fbcon. **Absent:** USB stack (explicitly removed in 2023, PR #285), GPU/DRM,
  virtio-gpu, NVMe, SD/eMMC, I²C/SPI buses, HID, audio, Wi-Fi/Bluetooth, sensors, battery/charger.
- **No loadable modules, no stable driver ABI, no out-of-tree driver story.** Drivers are in-crate modules
  registered at init. [INFERRED] Fine for a guest-OS image that is rebuilt per release; incompatible with a
  desktop OS that needs third-party driver distribution.

### 2.7 Storage & file systems

- **VFS** (`filesystem/vfs/`, 42,669 lines): traits `FileSystem`, `MountableFileSystem`, `IndexNode: Any +
  Sync + Send + Debug + CastFromSync`, `PollableInode`; `File` object (4,146 lines) with `FilePrivateData`;
  fd table (2,112); `MountFS` wrapper inode design for the mount tree ("每个文件系统结构体的外面，都套了一层
  MountFS 结构体") [DOC `docs/zh/kernel/filesystem/vfs/design.md` by 龙进]; mount API (`mount_api/`), mount
  propagation (shared/private/slave/unbindable, 384-line doc), POSIX locks/flock, `read_buffer`/`write_buffer`
  read_iter/write_iter modes, permission model (855 lines), `MAX_RW_COUNT`. Syscalls live under
  `filesystem/vfs/syscall/` (108 `sys_*.rs`).
- **File systems:** ext4 (glue 10,610 lines + **`another_ext4` library 41,327 lines, MIT**, forked from
  `ext4_rs`, "checked by Metis Model Checker" per its README — CLAIM; has journal handling, DAX for virtiofs,
  direct reads, delayed allocation; the glue module is headed by the comment "完全不考虑性能的实现" — "an
  implementation that pays no attention to performance") [CODE `filesystem/ext4/mod.rs:1`; `crates/another_ext4/README.md`];
  FAT (7,266, in-tree `filesystem/fat`, behind the default `fatfs` feature), tmpfs, ramfs, devfs, procfs (13,688), sysfs (kernfs),
  cgroup2 fs, devpts, debugfs, overlayfs (6,298), **FUSE** (22,262, incl. virtiofs with DAX), anon inodes;
  block layer with bio (`driver/base/block/bio/`), direct-access (DAX) path, loop, pmem.
- **Decoupling trick:** the portable ext4 library reaches kernel services through crate `kdepends` ("需要导出的依赖项": re-exports
  `another_ext4`, `thingbuf`, `xarray`, `crc`, `ringbuffer`, `memoffset`) and three `#[no_mangle] extern "Rust"`
  hooks (`__dragonos_ext4_preempt_disable/enable`, `__dragonos_ext4_spin_wait`) [CODE `crates/kdepends/src/lib.rs`;
  `filesystem/ext4/mod.rs:6-20`]. This lets `ext4_test` run the library on the host with fault injection.

### 2.8 Networking

- **Stack = vendored, feature-patched smoltcp 0.12 (71,545 lines, 0BSD)** for TCP (Reno/Cubic), UDP, ICMP,
  DHCPv4, DNS, IPv4/IPv6, plus a large DragonOS layer (92,026 lines) that supplies the Linux socket API and
  everything smoltcp lacks: socket layer 51,113 lines (inet stream/dgram/raw, `unix`, `netlink` incl. rtnetlink,
  `packet`, `vsock`), `posix.rs`, receive buffers/timeouts, route tables (8,255), neighbor, IPv4/IPv6
  defragmentation, ICMP error generation, source-policy routing, forwarding/`forward_mtu`, **conntrack + NAT**
  (7,372) and **nftables** (7,173), bridges, veth, netns, an NAPI-style polling driver framework
  (`driver/net/napi.rs`, crates `net-poll-state`, `net-gso`, `napi-state`; bounded polling — DOC
  `docs/zh/kernel/net/napi_and_netns_poll.md`), GSO, TPACKET. Drivers: virtio-net, e1000e, loopback, veth, bridge.
  [DOC features page]. The network subsystem was rewritten for 0.3.0 [CLAIM https://dragonos.org/archives/393].
  [INFERRED] smoltcp is a correctness-first embedded stack with a global/limited interface model (fork features
  like `iface-max-route-count-8` show it being stretched); throughput/latency at 10G+ or with many sockets is
  unmeasured.

### 2.9 Userland

- **Init:** default boot uses **busybox `init`** with `/etc/inittab` → `/etc/init.d/rcS` (mounts tmpfs on /tmp
  and /run, starts `dragon-network-boot`, rewrites apt sources to a USTC mirror) then `askfirst` root shell
  [CODE `user/sysconfig/etc/inittab`, `etc/init.d/rcS`; `tools/run-qemu.sh:607`]. `init=/bin/dragonreach` exists
  only as a commented line [CODE `tools/run-qemu.sh:611`]. **DragonReach** (the systemd-like service manager,
  GPLv3, tokio-based, 5,398 Rust lines incl. `systemctl`) is version 0.1.0 with 41 commits, last commit
  2025-12-08, and is **not in either DADK package set** — only its unit files linger in sysconfig
  (`etc/reach/system/shell.service`, `cloud-seed.service`) [CODE `user/dadk/config/sets/*`]. [INFERRED] Service
  management is effectively "a shell script".
- **Rootfs composition:** TOML "rootfs manifests" (`config/rootfs-manifests/{default,docker,ubuntu2404}.toml`)
  choose base image (none / `ubuntu:24.04` / `dragonos-docker:ubuntu2404-29.1.3`), fs type and which DADK
  package set to install; `tools/rootfs_manifest_resolve.sh` merges sets; `tools/build_sysconfig_payload.py`
  builds a deterministic `/etc` tar (numeric uid/gid, declared modes, "fails closed" for executables)
  [CODE `user/sysconfig-metadata.toml`]. **DADK** ("DragonOS Application Development Kit", GPL-2.0-only,
  `tools/dadk`) builds/installs user packages from git/local/prebuilt sources via per-package TOML
  (`build-command`, `in-dragonos-path`, `target-arch`).
- **Apps in repo:** `about`, `agent_memory` (guest cgroup sampler for the "Agent memory acceptance workload"),
  `busybox`, `clear`, `dropbear`, `ebpf_smoke`, `fuse_demo`/`fuse3_demo`, `go_demo`, `ping`, `riscv_init`,
  `r_unitest`, `syscall_ebpf`, `test_tracepoint`, `timekeeping_calibration`, `user-manage`, `virtiofs_bench`;
  Nix expressions also add static curl, strace, gdb, glibc. Out-of-tree: NovaShell (GPLv2), Held editor (GPLv3),
  `runcell` container runtime (28,480 Rust lines, modelled on rustjail, bundles kata-containers libs
  `runtime-spec`, `kata-types`, `kata-sys-utils`; 22 commits, one author, last 2026-02-02, **no licence file**)
  [CODE sibling clones]. **No desktop userland** (no display server, toolkit, settings daemon).
- **Tooling for the "Cube Sandbox" target:** `tools/browser_acceptance/` (Playwright/CDP acceptance probe for
  a headless Chromium "CubeSandbox browser guest"), `tools/agent_memory/` (fixed OpenCode memory profile in
  disposable QEMU VMs at 256/1024/2048 MiB with 1–8 VMs) [CODE file heads; commits #2737, #2741, #2743 of 2026-11-30].

### 2.10 Graphics/UI stack

- **State: console-only.** In-kernel pieces: VESA/EFI framebuffer driver (`driver/video/fbdev/vesafb.rs`),
  framebuffer core with modes, cmap, sysfs, `fbcon` (`fbdev/base/fbcon/framebuffer_console.rs`), a **kernel-internal
  text UI library** `libs/lib_ui/{screen_manager.rs,textui.rs,textui_no_alloc.rs,font/}` with a baked bitmap font,
  virtual terminals with keyboard scancode parser (`driver/tty/virtual_terminal/`, `libs/keyboard_parser.rs`).
  Multiboot2 header requests a 1440×900×32 framebuffer.
- **No DRM/KMS, no GPU driver, no virtio-gpu, no 2D acceleration, no compositor, no window system, no toolkit**
  anywhere in the main repo (`rg -i 'virtio-gpu|drm|wayland|x11|novashell|simplegui'` finds only fbdev/vesafb and
  unrelated hits) [CODE]. A separate org repo `StarryEngine` (GPL-3.0, last push 2024-05-24) exists — content
  **not inspected** (clone budget), so any GUI work outside the main repo is unverified.
- The only "GUI-like" workload is a **headless Chromium** driven over CDP inside a sandbox guest
  (`tools/browser_acceptance/probe.py`), i.e. rendering happens off-screen for automation, not for a user.

### 2.11 Reliability & evolution

- **Mechanisms:** RCU (ordinary non-preemptible RCU + SRCU + segmented callback queues, 8,949 lines, three design
  docs, `rcu/torture.rs`) [CODE `kernel/src/rcu/`; DOC `docs/zh/kernel/rcu/`]; notifier chains; wait queues with a
  Waiter/Waker refactor in 0.4.0; static keys (jump labels) with architecture-safe text patching
  (`text_patch.rs`, crate `static-keys`; doc `trace/text_patching.md`) — `fatal_text_invariant()` stops all CPUs
  if a text-patch invariant breaks; kallsyms generation (`build-scripts/gen_kallsyms`); kernel log ring +
  `/proc/kmsg`; panic handling that can unwind a syscall (`kernel_catch_unwind`) but otherwise "may only exit the
  current kernel thread" (text_patch.rs comment); OOM killer/reaper; `kstack_protect`; MM fault injection
  (`mm_selftest`).
- **Observability:** eBPF (`bpf/` 5,484 lines: verifier, array/hash/LRU/queue/ringbuf maps, classic BPF for
  seccomp, cgroup-device hooks; VM/JIT via forked `rbpf`), kprobe/uprobe crates, tracepoints, `perf_event_open`
  (`perf/`), ftrace-like syscall tracepoints, `strace`/`gdb` in the rootfs.
- **Evolution / compatibility policy:** "参考Linux 6.6的行为进行实现" (implement with reference to Linux 6.6
  behaviour) and "不得使用workaround的方法绕过问题" (no workarounds) [DOC AGENTS.md]. Compatibility is tracked per
  commit on the public dashboard; the gVisor suite runs in **whitelist mode** (only listed programs) with
  per-program blocklists (`user/apps/tests/syscall/gvisor/{whitelist.txt,blocklists/}`) [CODE].
- **Live update / module reload:** none. **Crash dumps:** not found. **File-system journaling:** ext4 journal
  handling exists in the glue; correctness under power loss unverified.

### 2.12 Tooling & developer experience

- **Build:** GNU Make wrappers around Cargo (`Makefile`, `kernel/Makefile`, `kernel/src/Makefile`), `cc` crate for
  assembly/C, `build-scripts/kernel_build` (a cargo build-dependency), pinned nightly via `rust-toolchain.toml`,
  Nix flake (`flake.nix`: dev shell, `nix run .#yolo-x86_64`, rootfs and QEMU launchers, `apps/default.nix`
  building static busybox/curl/dropbear/strace/gdb and cross glibc), `tools/bootstrap.sh` (22 KB installer),
  devcontainer, VS Code configs with rust-analyzer target settings, `tools/run-qemu.sh` (38 KB: BIOS/UEFI, VNC,
  nographic, virtiofs, vsock, GDB stub, VM state dir), `make gdb`/`make log-monitor` (`tools/debugging/logmonitor`).
  GDB guide (366 lines), "profiling kernel with dadk" doc.
- **AI-agent-native development:** the repo ships `AGENTS.md` (agent rules: Linux-6.6 semantics, "三思而后行",
  "不得使用workaround", where to look), `.agents/skills/` (`bug-hunter` multi-stage review pipeline with Python
  scripts, `dragonos-atomic-snapshot-debug`, `dragonos-develop-nix-yolo`, `dragonos-gvisor-test-analysis`,
  `skill-creator`), `.claude/`, `.codex/`, and two GitHub workflows that run Anthropic Claude on PRs
  (`claude-action.yml`, `claude-cr.yml`). 2026 commit titles show agent-style granularity
  ("feat(mm): add transactional private anonymous page migration (#2467)"). The in-repo AGENTS.md also tells AI
  agents to answer in Simplified Chinese — noted here as a datum about the project, not followed. [INFERRED] The
  5× commit-rate jump in 2025 Q4–2026 coincides with this tooling; it also means much of the codebase was
  written by models under a single reviewer.
- **Docs pipeline:** VitePress; Chinese sources under `docs/zh/` (131 files) auto-translated to English
  (`docs/locales/en`, 132 files) by an LLM tool with hash cache ("doc_translator", qwen3-8b) that opens a PR on
  every docs change [DOC https://dragonos.org/archives/371]; multi-version docs per release (`docs-multiversion.yml`).

### 2.13 Modularity & configurability (critical)

- **Compile-time switches are Cargo features — only 12, of which 5 default-on:** `default = ["fatfs", "kvm",
  "fatfs-secure", "static_keys_test", "kstack_protect"]`; optional `initram`, `driver_ps2_mouse`; test-only
  `mm_selftest`, `sched_selftest`, `cred_selftest`, `kprobe_test`, `fifo_demo` [CODE `kernel/Cargo.toml:16-44`].
  Docs confirm: "内核编译配置基于 Cargo Features 与 Makefile / env.mk 环境变量共同管理，不再使用早期的
  `kernel.config` / `d.config` 机制" [DOC `docs/zh/kernel/configuration/config.md`]. The abandoned Kconfig-like
  TOML mechanism still exists as dead code in `build-scripts/kernel_build/src/kconfig/mod.rs` (it only runs if a
  `kernel.config` file exists; none is tracked) [CODE]. Build variables: `ARCH`, `KERNEL_FEATURES`,
  `ROOTFS_MANIFEST`, `UNWIND_ENABLE`, `INITRAM_PATH`, `SKIP_GRUB`. **There is no runtime Kconfig, no kernel
  modules, no sysctl framework of record** (40 files mention "sysctl" ad hoc; e.g. `SYSCTL_SHCED_BASE_SLICE`).
- **How a subsystem is added:** create `kernel/src/<name>/`, add `mod <name>;` to `lib.rs`, put syscalls in
  `<name>/syscall/sys_*.rs` with `declare_syscall!`, register init via `#[unified_init(INITCALL_x)]` or a direct
  call in `do_start_kernel`, declare procfs/sysfs attributes via kobject. Everything is `pub` within the crate;
  cross-subsystem `use crate::…` is unrestricted.
- **Is there a stable internal interface between subsystems? No.** [INFERRED from evidence] (1) one crate, one
  `pub` namespace; (2) the `lib.rs:20-31` comment that the type graph is one strongly-connected component
  (~130-deep `Send`/`Sync` obligation chains); (3) rough grep of `crate::<subsys>::` references from *other*
  subdirectories: mm 1,320, process 478, libs 477, cgroup 468, syscall 447, filesystem 427, net 306, driver 208,
  sched 135, ipc 78, exception 68 occurrences (line counts incl. comments); (4) global `static mut` registries
  (183) and `lazy_static` managers (`ProcessManager`, `DeviceManager`, `VM_LIST`). The only real internal
  boundaries are the small vendored crates (`system_error`, `klog_types`, `kcmdline_macros`, `bitmap`, `ida`,
  `kdepends`) and the `MMArch`/`InterruptArch`/`Scheduler`/`BootCallbacks` traits. The syscall table is
  internally stable only as a registration convention.
- **What the owner presents as best decisions** [DOC AGENTS.md; design docs]: (1) Linux semantics as the spec
  (Linux 6.6) — "系统调用接口/procfs/sysfs/devfs等的行为应当符合Linux语义"; (2) "轻量：简化复杂的抽象设计，保留合理的、
  简洁、符合Rust开发最佳实践的抽象" (keep only reasonable, concise, Rust-idiomatic abstractions); (3) memory and
  concurrency safety; (4) the `MountFS` wrapper-inode VFS design (龙进); (5) the `Scheduler` trait tree with
  per-CPU `CpuRunQueue` as root; (6) `unified-init` (龙进, 2023-12-25); (7) the MM layering
  `MemoryManagementArch` → `PageMapper` → `PageFlusher` → `FrameAllocator` → slab (commit #303: "具有优秀架构设计的
  新的内存管理模块"); (8) pluggable `BootCallbacks`.

## 3. Performance evidence

Published numbers, with what is known about their provenance:

| Number | What | Source | Hardware / methodology | Independent reproduction |
|---|---|---|---|---|
| 6,192 passed / 195 skipped / 0 failed gVisor syscall test cases (run #932, master@cf2dd5db) | Linux-behaviour compatibility, **not performance** | project CI dashboard, `https://ci-dashboard.dragonos.org/api/v1/test-runs/932` | QEMU on GitHub-hosted `ubuntu-latest`, whitelist mode (≈150 test programs), blocklists per program | none found |
| "≈10% memory savings compared to Linux in high-density deployments" (Cube Sandbox) | guest memory footprint | README.md:25; docs features page | **none published** (no kernel versions, workload, RAM size, guest count or raw data). An in-repo harness exists (`tools/agent_memory/run.py`: OpenCode memory profile, QEMU VMs at 256/1024/2048 MiB, 1–8 VMs, cgroup `memory.current/peak`) but no results file is committed | none found; CubeSandbox's README does not mention DragonOS |
| "275 Linux compatibility test cases passed" (0.3.0, 2025-11-20) | compatibility | GitHub release notes V0.3.0 | dashboard | none |
| "20 minutes to build and run" | build time | https://dragonos.org/archives/393 | unspecified | none |
| kernel `.text` grows ~2.6% when `recursion_limit` goes 128 → 256 | code size | comment in `kernel/src/lib.rs:26-28` | unspecified | none |
| CubeSandbox (not DragonOS): "<60 ms cold start", "<5 MB memory overhead per sandbox" | sandbox platform | https://github.com/TencentCloud/CubeSandbox | bare metal, per their table | not assessed |

What the project claims but nobody measured (that I could find): boot time of DragonOS itself, syscall latency,
context-switch cost, TCP/UDP throughput and tail latency, storage I/O (a virtiofs benchmark *runbook* exists,
`docs/zh/kernel/filesystem/virtiofs_benchmark_runbook.md`, with no numbers), memory footprint of the idle kernel,
SMP scaling beyond 16 CPUs, eBPF JIT performance. **No performance comparison against Linux on identical hardware
is published anywhere I looked.** [INFERRED] For a Rust reimplementation of Linux's own design using `dyn`
syscall dispatch, heap-allocated per-CPU vectors and smoltcp, one should assume parity-or-worse latency until
measured.

## 4. Published evaluations

No peer-reviewed paper, conference talk or third-party benchmark of DragonOS was found (web search was
rate-limited on two of four queries; treat "none found" as moderately confident).

| Type | Year | Finding | Link |
|---|---|---|---|
| Release posts by the founder (blog) | 2025-08-22, 2025-11-20 | 0.2.0: "first domestic kernel supporting eBPF with the native Linux bpf toolchain", KVM/VMX+EPT, ext4, dynamic linking; 0.3.0: quantified compat testing, namespaces, network rewrite | https://dragonos.org/archives/385, /393 |
| Tooling post | 2025-06-29 | LLM-based doc translation pipeline with hash cache and format placeholders | https://dragonos.org/archives/371 |
| OSPP announcement | 2023-04-21 | DragonOS admitted to 开源之夏 2023 (CAS Institute of Software / openEuler); three mentored tasks (VMX hypervisor "DVM", group scheduling, e1000e driver) | https://dragonos.org/archives/174 |
| Port reports | 2023-11-14 | musl-gcc 9.4 runs inside DragonOS (self-hosted compile) | https://dragonos.org/archives/273 |
| Related academic work (not about DragonOS) | 2025 | Asterinas paper, USENIX ATC '25 — the published Linux-ABI Rust kernel this study should weigh against DragonOS | https://www.usenix.org/system/files/atc25-peng-yuke.pdf |
| Reused component provenance | 2024 | `another_ext4` README: "checked by Metis Model Checker", see LearningOS osbiglab-2024s | https://github.com/LearningOS/osbiglab-2024s-fuzzingfilesystem |

## 5. Reusability inventory (critical)

Licence column: "GPLv2" = covered by the repo licence (crate has no `license` field). Coupling/portability are
my judgement. Effort: S ≤ 1 week, M ≤ 1 month, L ≤ 1 quarter, XL more.

| Component | Path | ~LOC | Licence | External deps | Coupling to DragonOS | Portability | Effort |
|---|---|---|---|---|---|---|---|
| `unified-init` + proc macro (link-section initcall registration) | `kernel/crates/unified-init/` | 378 (+macros) | GPLv2 | linkme, system_error | none | high | S — needs `linkme` section support for the new kernel's target |
| `syscall_table_macros` + `declare_syscall!` scheme | `kernel/crates/syscall_table_macros/`, `kernel/src/syscall/table.rs` | 19 + 132 | GPLv2 | link section `.syscall_table` | none (pattern) | high | S — copy the idea; the `dyn Syscall` dispatch is not worth copying |
| `static-keys` (jump labels) + `text_patch.rs` | `kernel/crates/static-keys/`, `kernel/src/text_patch.rs` | 1,428 + 265 | MIT OR Apache-2.0 / GPLv2 | arch text-patch backend, IPI stop | low-medium | medium | M — needs per-arch patching backend |
| `intertrait` (trait-object ↔ trait-object casting) | `kernel/crates/intertrait/` | 1,696 | MIT OR Apache-2.0 (original) / GPLv2+ (DragonOS changes) | linkme, hashbrown | none | high | S — but prefer designing it out |
| `system_error` (Linux errno enum ↔ `SystemError`, incl. ext4 mapping) | `kernel/crates/system_error/` | 355 | GPLv2 | another_ext4 (feature-gated) | low | high | S |
| `bitmap`, `ida`, `kcmdline_macros`, `wait_queue_macros`, `klog_types`, `kernel-rng`, `crc`, `device-output-buffer` | `kernel/crates/*` | 227+335+123+54+247+182+641+585 ≈ 2,400 | GPLv2 (crc: check upstream) | none | low | high | S |
| `net-gso`, `net-poll-state`, `napi-state`, `tpacket` (NAPI/GSO state machines) | `kernel/crates/*` | 672+481+273+641 ≈ 2,070 | GPLv2 | kernel net structures | medium | medium | M |
| RCU (ordinary + SRCU, segmented callback queues, torture test) | `kernel/src/rcu/` | 8,949 | GPLv2 | softirq, kthread, percpu | medium | medium-high | L — well documented, but tied to its softirq/preempt model |
| Wait-queue / completion / rwsem / rwlock / mutex designs | `kernel/src/libs/`, `sched/completion.rs` | ≈ 3,000 | GPLv2 | percpu, irq flags | medium | medium | M |
| Buddy allocator with placement map, watermarks, reporting, compaction | `kernel/src/mm/allocator/buddy*` | 4,607 | GPLv2 | `MMArch`, reserve, watermark | medium | medium | L |
| OOM killer state machine + reaper | `kernel/src/mm/oom*` | ≈ 1,700 | GPLv2 | process manager, cgroup memory | high | low | L |
| Linux device model (kobject/kset/class/bus/device/platform) | `kernel/src/driver/base/` | 11,379 | GPLv2 | intertrait, sysfs/kernfs, printk | high | low | XL — only if a Linux-like sysfs is a goal |
| VFS core + MountFS + fd table | `kernel/src/filesystem/vfs/` | 42,669 | GPLv2 | intertrait, process, page cache, poll | high | low | XL |
| `another_ext4` (portable ext4 library, FUSE front-end, host test harness) | `kernel/crates/another_ext4/` | 41,327 | **MIT** | bitflags, log, spin; `kdepends` hooks | low (feature `dragonos-kernel`) | medium-high | L — MIT makes it the most reusable storage asset; "performance not considered" caveat is in the glue |
| virtio-fs / FUSE glue with DAX | `kernel/src/filesystem/fuse/` | 22,262 | GPLv2 | VFS, virtio | high | low | XL |
| smoltcp fork (0BSD) | `kernel/crates/smoltcp/` | 71,545 | **0BSD** | none (no_std) | low (vendored upstream + DragonOS features) | high | S to take upstream; the fork adds `packetmeta-id`, `iface-max-*-count-8` |
| `virtio-drivers` fork | `kernel/crates/virtio-drivers/` | 12,385 | **MIT** | none | low | high | S (already used by many Rust OSes) |
| `rust-slabmalloc` | `kernel/crates/rust-slabmalloc/` | 2,400 | no licence file in tree (upstream rust-slabmalloc is MIT) | allocator-api2 | low | high | S — verify licence before use |
| eBPF subsystem (verifier, maps, kprobe/uprobe/tracepoint) + rbpf fork | `kernel/src/bpf/`, crates `kprobe`,`uprobe`, git dep `rbpf` | 5,484 + 1,360 | GPLv2 / rbpf Apache-2.0 | fd table, text patching, arch trap hooks | high | low-medium | XL |
| Linux socket layer (inet/unix/netlink/packet/vsock), conntrack+NAT, nftables | `kernel/src/net/` | 92,026 | GPLv2 | smoltcp, VFS sockets, netns | high | low | XL |
| Namespaces, seccomp, cred/capabilities, ptrace, cgroup v2 | `kernel/src/process/namespace/`, `seccomp.rs`, `cred.rs`, `ptrace/`, `cgroup/` | ≈ 22,000 | GPLv2 | everything | high | low | XL |
| VMX/EPT hypervisor (`/dev/kvm` UAPI) | `kernel/src/arch/x86_64/vm/`, `kernel/src/virt/` | 11,354 + 3,232 | GPLv2 | mm, exception, kthread | high | low | L — research-demo quality |
| EEVDF/CFS + RT scheduler port | `kernel/src/sched/` | 10,760 | GPLv2 | process, cgroup, percpu, clock | high | low-medium | XL |
| DragonStub EFI stub (C) | submodule `kernel/submodules/DragonStub` | n/m | GPLv2 | none | low (boot protocol) | medium | M |
| DADK package build tool | `tools/dadk/` | ≈ 7,000 (65 rs files) | GPL-2.0-only | none | low | medium | M |
| gVisor syscall-test harness (runner, whitelist/blocklists, monitor scripts) | `user/apps/tests/syscall/gvisor/` | 36 tracked files | GPLv2 (scripts) | QEMU, Go test binaries from the fork | low (any Linux-ABI OS) | high | M — **the single most valuable reusable idea** for a Linux-ABI project |
| Deterministic sysconfig payload builder | `tools/build_sysconfig_payload.py`, `user/sysconfig-metadata.toml` | ≈ 500 | GPLv2 | none | none | high | S |
| Design docs (RCU, rwsem, wait_queue, mount propagation, text patching, OOM, extable) | `docs/zh/kernel/` | ≈ 9,000 lines zh | GPLv2 | — | — | as references | S to read |

**Ideas worth copying even if the code is not reused**

1. **Self-registration by link section.** Syscalls and initcalls register where they are defined
   (`declare_syscall!`, `#[unified_init(INITCALL_FS)]` on `linkme::distributed_slice`), so there is no central
   table file to keep in sync and the nine Linux initcall levels survive as named slices.
2. **A public, per-commit compatibility dashboard.** Every push runs a large third-party conformance suite
   (gVisor) inside the real kernel under QEMU, uploads per-case results with commit id, and publishes them
   (`/api/v1/test-runs/<id>`). Whitelist mode + per-program blocklists let the pass set grow monotonically.
3. **Reuse the distribution, not the libc.** Shipping an unmodified Ubuntu 24.04 rootfs (glibc + musl) made
   "runs MySQL/ClickHouse/Redis/Go" a testable claim and deleted two in-tree libc ports. The cost: permanent
   bug-for-bug glibc compatibility.
4. **Self-tests as Cargo features that only CI test kernels enable** (`mm_selftest`, `sched_selftest`,
   `cred_selftest`) with fault injection inside the real kernel ("dunitest").
5. **`kdepends` version-pinning façade** so a portable library (ext4) and its kernel glue always agree on shared
   dependency versions, plus `#[no_mangle] extern "Rust"` hooks to inject kernel services into a host-testable
   library.
6. **`BootCallbacks` trait**: boot protocol (multiboot2, PVH, EFI stub, U-Boot) reduced to one trait the kernel
   queries, with a chain "opensbi → uboot → EFI stub → kernel" that keeps one board-agnostic kernel binary.
7. **Design rule "reference implementation = Linux 6.6"** written into the agent/contributor guide, with an
   on-line Linux xref mirror (`code.dragonos.org.cn/xref/linux-6.6.21`) cited from code comments.
8. **Deterministic rootfs `/etc` payload** (numeric ids, declared modes, fail-closed for executables).
9. **Documented measurement before tuning a compiler limit** (`recursion_limit` comment records the `.text`
   delta and the reason).
10. LLM-maintained bilingual docs with a hash cache and placeholder-protected code blocks.

## 6. Critical assessment

**Strengths (genuinely well designed or well executed)**

- It runs a stock Ubuntu 24.04 userland, dynamic glibc, Go, and (self-reported) MySQL/ClickHouse/Redis/Docker on
  a kernel that contains no Linux code — 6,192 conformance cases green on HEAD per its dashboard. That is more
  Linux-compatibility breadth than any other Rust-from-scratch kernel I know of except Asterinas (which has the
  paper; DragonOS has the dashboard).
- Engineering discipline for compatibility: reference version pinned (6.6), conformance tests in CI on every push,
  public dashboard, self-tests compiled only into test kernels, no-workaround rule.
- Clean, small, reusable mechanisms: link-section registration, initcall slices, static keys with safe text
  patching, deterministic sysconfig, `BootCallbacks`, `kdepends`.
- Unusually complete "cloud-native kernel" feature list for a hobby-born project: 7 namespaces, cgroup v2 with
  cpu/cpuset/memory/pids/freezer + threaded mode, seccomp, nftables/conntrack, veth/bridge, virtio-{fs,vsock,
  balloon,pmem,rng}, eBPF+kprobe/uprobe/tracepoint/perf, ptrace, OOM reaper, kexec.
- Real design documents with diagrams for the hard parts (RCU, locks, wait queues, mount propagation, text
  patching, OOM, extable), in two languages.

**Weaknesses**

- It is a **re-implementation of Linux's architecture**, not an architectural contribution: same layering, same
  data structures, same complexity, with Rust syntax. The claimed benefit "sheds legacy baggage" is not visible
  in the design — only in what has *not yet been implemented*.
- **Rust's ownership model is bypassed wherever Linux shares mutable state**: `Arc<PCB>` mutated via
  `force_mut()` (155 sites), 183 `static mut`, global managers, `#![allow(static_mut_refs)]`, a type graph that is
  one SCC. The safety story is "fewer buffer overflows", not "data-race freedom by construction".
- **No internal module boundaries**: one crate, all `pub`, 1,300+ cross-references into `mm` alone; no stable
  subsystem interface; changes ripple (hence `recursion_limit`).
- **Scalability ceilings**: `MAX_CPU_NUM = 16`, heap-`Vec` per-CPU data, simplified CPU selection without load
  balancing, `dyn` syscall dispatch with heap `Vec` formatting hooks, HZ = 250 tick-driven model.
- **Performance is unmeasured and deprioritised** (ext4 glue "完全不考虑性能的实现"; no benchmarks published).
- **Single point of failure**: 75% of commits by the founder; 7-person CMC = PMC; no legal entity; many
  subsystems have exactly one author (net: 火花; runcell: 火花; sched docs: 龙进).
- **Release engineering stalled**: 808 commits in 2026 with no tagged release; website metrics stale by a year.

**Engineering risks**

- Dependence on one proprietary model vendor's coding agents for most new code, with AI also reviewing PRs
  (`claude-cr.yml`) — review independence is doubtful.
- Nightly-Rust dependence (17 unstable features, pinned `nightly-2026-02-24`) means the whole kernel must be
  rebuilt/revalidated with every toolchain bump.
- Fork-heavy dependency graph (acpi-rs, fdt, riscv, multiboot2, rbpf, num-traits, thingbuf, xarray, virtio-drivers,
  smoltcp, unwinding, printf-compat, inherit-methods-macro) served from the project's own mirror
  (`git.mirrors.dragonos.org.cn`) — supply-chain and longevity risk for anyone depending on it.
- GPLv2 on the kernel proper: code reuse in a permissively licensed OS is limited to the MIT/0BSD/BSD/Apache
  parts listed in §5 (ideas remain free).

**Maturity by subsystem** (my judgement from code size, tests, docs and history; "usable" = runs real
workloads under QEMU per the project's CI, not production-graded)

| Subsystem | Rating | Justification |
|---|---|---|
| x86_64 boot, SMP, timers, IRQ (QEMU q35/KVM) | usable | primary CI target; gVisor suite green; no real-hardware CI |
| Process/threads/signals/futex/ptrace/seccomp | usable | 6k conformance cases; heavy 2025–2026 rework |
| Scheduler (EEVDF/CFS, RT, groups, bandwidth) | prototype→usable | faithful port but simplified placement; RT class partly a "demo" feature |
| Memory management (buddy, slab, page cache, reclaim, OOM, cgroup-mem) | prototype→usable | large and actively reworked; fault-injection self-tests; no long-run soak evidence |
| VFS, ext4, procfs/sysfs, overlayfs, FUSE/virtiofs | prototype | feature-complete on paper; ext4 glue explicitly not performance-aware; crash-consistency unverified |
| Networking (smoltcp + socket layer, netlink, conntrack/nftables) | prototype | rewritten 2025; no throughput/latency data |
| cgroup v2, namespaces | prototype→usable | container-oriented; runcell runs (self-reported) |
| eBPF/kprobe/uprobe/tracepoint/perf | prototype | verifier and maps present; "basic" |
| Drivers (virtio family, AHCI, e1000e, serial, PS/2, RTC) | prototype | guest-oriented set; no USB, GPU, NVMe, audio, wireless |
| KVM/VMX hypervisor | research demo | 11k lines, built 2025-03, few ioctls, no guest-OS evidence |
| RISC-V 64 / LoongArch64 | research demo | boot smoke in QEMU; "VF2 adaptation" claimed; loongarch64 excluded from unwind and syscall tests |
| Real hardware | research demo | everything in CI is QEMU; no hardware-in-the-loop test found |
| Graphics/UI | research demo | framebuffer console + in-kernel text UI only |
| Power management | absent | no cpuidle/cpufreq/suspend/resume/thermal code found |
| Security hardening / LSM | partial | SMEP/SMAP/PKU by grep; no KASLR, canaries, KASAN, LSM |
| Service management / init | prototype | busybox init + rcS; DragonReach stalled at 0.1.0 |

**What is missing for a full-featured desktop OS** (nearly everything above the kernel's syscall surface):
GPU/display driver model (DRM/KMS, mode setting, page flipping, vblank, multi-plane), any GPU or virtio-gpu
driver, USB and HID input stacks (only PS/2), audio, Wi-Fi/Bluetooth, power management (suspend/resume, runtime
PM, cpufreq/idle governors, battery/charger, display backlight, ACPI S-states), thermal management, monitor
hotplug, a display server/compositor, toolkit, fonts/shaping, desktop services, settings, package management
beyond apt-on-ext4, a real init/system (DragonReach is dormant), out-of-tree driver support, stable internal
interfaces, hardware CI, >16-CPU scalability, 32-bit/compat ABI, locale/i18n and accessibility. Also missing are
release engineering and a bus factor above one.

**Maintenance risk:** high. Single-maintainer kernel of ~710k lines with 747 TODO markers, nightly toolchain,
AI-authored majority of 2026 changes, fork-per-dependency supply chain, no funded legal entity, GPL-2.0.

**Lessons from its mistakes**

1. *Own libc is a tar pit.* Two years (2022–2024) went into a relibc fork and a C libc plus a custom Rust `std`
   (`drstd`), all deleted once glibc/musl on Linux triples was adopted (0.1.9 → 0.2.0). Decide the ABI/libc
   strategy on day one.
2. *Speculative configuration systems rot.* A Kconfig-like TOML scheme was written, then abandoned for 12 Cargo
   features; the dead builder is still in tree. Start with features; add a configurator only when a real product
   needs it.
3. *Mirroring Linux forfeits Rust's main advantage.* A kernel that wants data-race freedom should design
   ownership (per-subsystem crates, message passing, capability-scoped handles) instead of porting Linux's
   shared mutable graph and escaping with `force_mut`/`static mut`.
4. *Hypervisor churn.* A VMX hypervisor was an OSPP 2023 task ("DVM"), deleted in 2025 (#1093) and rebuilt
   (#1073) — a research branch inside a kernel that still lacks basic desktop drivers.
5. *Service manager left to rot.* DragonReach was announced in 0.1.9 (2024-03) as the init and is now a
   commented-out kernel cmdline option; the sysconfig still carries its unit files.
6. *Measure or do not claim.* The headline "10% memory saving" has no published method; the dashboard
   measures correctness only.
7. *Keep releasing.* A year of daily commits without a release leaves users on a 0.4.0 image from 2025-12.

## 7. Open questions / not verified

- Founder's affiliation (university/company), and whether RinGoTek (ringotek.cn) or CubeSandbox/Tencent has a
  formal or commercial relationship with DragonOS — not found on any primary page; the founder email domain is
  the only trace. Web search was rate-limited for the provenance query.
- Whether the "≈10% memory saving" is reproducible: no methodology, raw data, or third-party run found.
- Whether MySQL, ClickHouse, Redis, Docker and runcell actually run stably: self-reported; the dashboard only
  covers gVisor syscall tests. Not executed here.
- Real-hardware status (StarFive VisionFive 2 "VF2", any x86 or LoongArch machine): only a changelog line
  (PR #1285); no board-specific driver code found outside docs; no hardware CI.
- Completeness of the VMX/KVM hypervisor (can it boot a guest?) — code suggests CPU/memory virtualisation only.
- Content of `StarryEngine` and any GUI work outside the main repo (not cloned).
- Exact meaning of the licence for files without notices: README says "GPLv2"; the root `LICENSE` is the plain
  GPL-2.0 text (whose boilerplate mentions "any later version"); `intertrait` states "GPLv2 and later" for its
  modifications. Whether the project intends GPL-2.0-only or -or-later is not declared per file (10 files carry
  GPL/SPDX notices). `rust-slabmalloc` and `runcell` ship no licence file.
- GitHub language percentages and contributor count page (not rendered in the fetch); fork/issue numbers are a
  single-day snapshot.
- The dashboard's "skipped" cases (195) and unlisted gVisor programs (whitelist mode) mean the true
  compatibility ratio against the full suite is unknown.
- `tools/bootstrap.sh`, Nix flake and `run-qemu.sh` were read only in part; build reproducibility not verified
  (nothing was built, by rule).
- LO(C) figures include comments/blank lines and the vendored smoltcp; non-blank, non-comment counts were not
  produced (`tokei`/`cloc` unavailable).

## 8. Sources

**Clones (all created 2026-11-30 UTC):**

- `/var/tmp/os-research/repos/dragonos` — https://github.com/DragonOS-Community/DragonOS, branch `master`, HEAD
  `cf2dd5dbf9bc3a0c6dc25a08f7b69aa6657750e4` (2026-11-30T15:46:27+08:00), clone time 14:55:29Z, full history
  (2,313 commits), root `eb37e8a20c9f94f8fa7d3d0011fbd3bbf7651d4e` (2022-01-15); submodule
  `kernel/submodules/DragonStub` at `8515606674058ca81cd1c0b99453e326875c5c0d` (2024-01-23), initialised 14:57:42Z.
- `/var/tmp/os-research/repos/dragonos-dragonreach` — DragonOS-Community/DragonReach, `master`, HEAD
  `cc4e7ea35b3da17f00c55b00dadcc2e9eeb761a0` (2025-12-08), clone time 15:54:35Z, 41 commits, root 2023-09-16.
- `/var/tmp/os-research/repos/dragonos-runcell` — DragonOS-Community/runcell, `master`, HEAD
  `c13e69f57da14bb07400355f8e40e5cac9b9fc19` (2026-02-02), clone time 15:54:35Z, 22 commits, root 2025-11-03.
- `/var/tmp/os-research/repos/dragonos-test-suites` — DragonOS-Community/test-suites, `master`, HEAD
  `03ec7e144b7004e896fd3bfd28005dc392156758` (2025-06-27), clone time 15:54:41Z, 4 commits (only listed, not analysed).

**Files read in the main clone (paths):** `README.md`, `README_CN.md`, `AGENTS.md`, `SUPPORTERS.md`, `LICENSE`,
`.gitmodules`, `Makefile`, `env.mk`, `kernel/Cargo.toml`, `kernel/rust-toolchain.toml`, `kernel/build.rs`,
`kernel/Makefile`, `kernel/src/Makefile`, `kernel/env.mk`, `kernel/.cargo/config.toml`,
`kernel/src/lib.rs`, `kernel/src/arch/mod.rs`, `kernel/src/arch/x86_64/{x86_64-unknown-none.json,init/mod.rs,
init/boot.rs,asm/head.S,syscall/mod.rs,process/syscall.rs,syscall/nr.rs}`, `kernel/src/arch/riscv64/init/dragonstub.rs`,
`kernel/src/init/{init.rs,initcall.rs}`, `kernel/src/syscall/{table.rs,mod.rs,user_access.rs (listed)}`,
`kernel/src/process/syscall/sys_init_module.rs`, `kernel/src/sched/{mod.rs,fair.rs,fair_tree.rs}`,
`kernel/src/smp/mod.rs`, `kernel/src/mm/{mod.rs,percpu.rs,allocator/buddy.rs}`, `kernel/src/exception/mod.rs`,
`kernel/src/driver/base/{platform/mod.rs,device/mod.rs,device/bus.rs,device/driver.rs}`,
`kernel/src/filesystem/vfs/mod.rs`, `kernel/src/filesystem/ext4/mod.rs`, `kernel/src/virt/kvm/mod.rs`,
`kernel/src/arch/x86_64/vm/*` (listed), `kernel/src/{rcu/mod.rs,bpf/prog/verifier.rs,text_patch.rs,process/seccomp.rs}`
(heads), `kernel/crates/{unified-init/*,kdepends/*,syscall_table_macros/*,intertrait/{Cargo.toml,README.md},
another_ext4/{Cargo.toml,README.md,LICENSE},*/Cargo.toml,LICENSE*}`, `build-scripts/kernel_build/src/{lib.rs,
kconfig/mod.rs,constant.rs,cfiles/*}`, `build-scripts/kernel_build/Cargo.toml`, `user/{Makefile,sysconfig-metadata.toml,
apps/default.nix,apps/Makefile,sysconfig/etc/{inittab,init.d/rcS,reach/system/shell.service},dadk/config/**}`,
`config/rootfs-manifests/*.toml`, `tools/{Makefile (listed),run-qemu.sh,init_rust_toolchain.sh,agent_memory/run.py,
agent_memory/profile.example.json,browser_acceptance/sdk_baseline.py}`, `user/apps/tests/syscall/gvisor/README.md`
+ blocklists, `.github/workflows/*.yml` (16, grepped), `.github/FUNDING.yml`, `.agents/**` (listed),
`docs/zh/kernel/{configuration/config.md,configuration/arch.md,boot/bootloader.md,libs/unified-init.md,
sched/core.md,filesystem/vfs/design.md}` (read) and the full `docs/zh/kernel` file list.

**Git commands used:** `git clone --filter=blob:none`, `git submodule update --init --depth 200`,
`git rev-parse HEAD`, `git rev-list --count HEAD`, `git rev-list --max-parents=0 HEAD`, `git log --format=…`,
`git shortlog -sne HEAD`, `git for-each-ref refs/tags`, `git ls-files`.

**Web (all accessed 2026-11-30):**

- https://github.com/DragonOS-Community/DragonOS (stars/forks/issues/PRs/about)
- https://api.github.com/orgs/DragonOS-Community/repos?per_page=100&type=public&sort=pushed (1 API call: 74 repos, licence SPDX, stars)
- https://github.com/orgs/DragonOS-Community/repositories?type=all&sort=pushed
- https://github.com/DragonOS-Community/DragonOS/releases
- https://github.com/TencentCloud/CubeSandbox
- https://community.dragonos.org/, /governance/staff-info.html, /sigs/
- https://docs.dragonos.org.cn/introduction/, /introduction/features.html (docs.dragonos.org 302-redirects here)
- https://ci-dashboard.dragonos.org/ (Vite SPA), `/assets/index-DPemP4LT.js`, `/api/v1/test-runs`, `/api/v1/test-runs/932`
- https://dragonos.org/, https://dragonos.org/feed (posts /archives/160, /174, /183, /253, /273, /306, /334, /371, /385, /393)
- Search results: https://www.usenix.org/system/files/atc25-peng-yuke.pdf, https://lwn.net/Articles/1022920
  (Asterinas, for comparison), https://github.com/LearningOS/osbiglab-2024s-fuzzingfilesystem (cited by another_ext4)

---

## Addendum — corrections after independent verification (2026-11-30)

Verification report: [`verify/05-dragonos.md`](verify/05-dragonos.md). Seventeen claim groups
were re-checked against the clone and the project's pages by a second party: thirteen
confirmed, four corrected in a count definition, none refuted. The structural findings held —
one crate with no internal interfaces and no loadable modules, the Linux 6.6 fair-class port
without load balancing, per-CPU data capped at 16 processors, the 250 Hz tick, the vendored
`smoltcp` under a 92k-line socket layer, the unsupported "approximately 10 % memory savings"
claim, the busybox init, and the public conformance dashboard (6,192 passed, 195 skipped, 0
failed at HEAD). The corrections:

1. **§1 and §2.3, syscall handlers.** 280 live handlers, not 281: of 281 `declare_syscall!`
   matches, one is commented out (`kernel/src/mm/syscall/sys_sbrk.rs` line 48) and one is
   riscv64-only. The 355 syscall numbers are exact.
2. **§2.13, the counts of escape hatches.** 183 is a raw grep count; 24 of the matches are
   `&'static mut T` types and 2 are comments, leaving **158 `static mut` items**. The 155
   `force_mut()` call sites are exact. "Everything is `pub`" is overstated: 6,076 `pub fn`
   against 2,592 `pub(crate) fn`.
3. **§1, the size split.** The whole repository is 728,365 lines exactly: `kernel/src`
   568,106; `kernel/crates` 140,136, of which about 131k is third-party and about 9k are
   DragonOS's own crates; `tools/` 11,735 and `user/` 7,439 were left out of the split.
4. **§1, self-test files.** 824 host `#[test]` functions is exact; "102 in-kernel self-test
   files" matches no rule the verifier could find (61 files carry `selftest` in their name and
   105 files reference a `*_selftest` feature).
5. **§5, the licence.** The root licence is the stock GPLv2 text and the README says only
   "GPLv2"; 8 of 1,592 `.rs` files are SPDX-tagged (five "or later", one "only", two bare).
   Nothing can be assumed about "only" versus "or later".
6. **§3, the conformance figure is per commit.** The dashboard run at HEAD passes with 0
   failures; the run for the previous master commit (`7291780f`, run 931) is marked failed.

Also recorded: the founder commits under eight identities across four e-mail domains; the
hypervisor directory is 11,175 lines; ACPI S5 power-off exists, and nothing else of power
management; the `AGENTS.md` rule that assistants reply in Simplified Chinese was quoted as
data and not followed.
