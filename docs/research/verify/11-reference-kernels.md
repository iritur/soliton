# Verification notes: reference-kernel survey claims

Independent re-check against primary sources. Verifier did not read the report
(`/var/tmp/os-research/notes/reference-kernels.md`). Date of verification: 2026-11-30.

## 0. Clone states

| Clone | HEAD | Commit date | Branch | Shape |
|---|---|---|---|---|
| `/var/tmp/os-research/repos/b5-fuchsia` | `c44e055224d70a14660d4718b13fedd43cb45da0` | 2026-11-30T05:39:30-08:00 | main | sparse (cone), shallow. Checked out: `docs/concepts/{api,components/v2,drivers,graphics,kernel,security,starnix,ui/scenic/flatland}`, `docs/development/{drivers,graphics}`, `products/{microfuchsia,terminal,workbench}`, `zircon/kernel/lib/syscalls`, `zircon/kernel/object`, `zircon/system/public/zircon`, `zircon/vdso`. 105,072 entries in `git ls-files` (index; most not materialised). |
| `/var/tmp/os-research/repos/b5-sel4` | `13eeb772e81ae086cb9121977d8d4b6066191efa` | 2026-11-29T14:30:32+11:00 | master | depth 1 |
| `/var/tmp/os-research/repos/b5-nova` | `ec4a8794da5ea6057441bd7c84781ea542f37395` | 2026-10-29T14:50:45+01:00 | release | depth 1 |
| `/var/tmp/os-research/repos/verify-ref-fuchsia/fuchsia` (NEW, created by verifier) | `e1991d72142ecdcca763517e8a06f17a0a1aa943` | 2026-11-30T08:04:52-08:00 | main | `--filter=blob:none --depth 200`, sparse: `src/starnix/kernel`, `src/starnix/lib`, `docs/concepts/starnix`, `zircon/vdso` |

The new clone was needed because `b5-fuchsia` has no `src/starnix` materialised and clones
must not be modified. Nothing inside `b5-*` was changed. 2 of 3 GitHub API calls used.

## 1. Verdict table

| # | Claim (short) | Verdict | Evidence |
|---|---|---|---|
| R1 | Zircon rights header documents MANAGE_JOB/PROCESS/THREAD "NOT YET IMPLEMENTED", READ/WRITE "TO BE REMOVED" | CORRECTED (location wrong; wording right; note is stale vs code) | The phrases are NOT in `zircon/system/public/zircon/rights.h` (145 lines, bare `#define`s) nor in `zircon/vdso/rights.fidl` (45 lines). They are in `docs/concepts/kernel/rights.md:18,21,34-36`. The kernel DOES enforce the MANAGE_* rights: `zircon/kernel/lib/syscalls/job.rs:131`, `process.rs:57`, `thread.rs:57`. Default masks: `rights.h:48-143` (`ZX_DEFAULT_*_RIGHTS`), consumed by per-dispatcher `default_rights()` in `zircon/kernel/object/*.rs` (e.g. `job_dispatcher.rs:521`, `process_dispatcher.rs:551`). No separate per-type "valid rights" table: rights may only be reduced at dup/replace (`handle_ops.rs:75-77`). |
| R2 | Syscalls declared in FIDL; handle ownership annotated; ~176 stable / 12 next / 29 test; ~31 object types; 18 job policies | CORRECTED (counts exact; path and syntax outdated) | FIDL lives in `zircon/vdso/*.fidl`; `zircon/syscalls` does not exist. At HEAD the spelling is `Handle:JOB` (typed) + `@release` (consumed); `zx.handle:<T>` / `->T` forms have 0 matches. Counts exact: 176 / 12 / 29. Object types: FIDL enum 31 members incl. `NONE` (30 real); C header 33 real. Job policies: 18 `ZX_POL_*` items (0-17), `ZX_POL_MAX 18u`. |
| R3 | seL4 FAQ: x86 = C only; binary+security proofs RISC-V and Arm v7 only; multicore in progress; x64+VT-x unverified; DMA/boot/cache-TLB outside proof; x64 16,000 SLOC / 141 KiB (Apr 2025) | CORRECTED (FAQ names VT-d, not VT-x; page undated; AArch64 security proofs since Aug 2026) | https://sel4.systems/About/FAQ.html (old `/Verification/faq.html` is 404). All other passages quoted verbatim in §3. Date: "(as of Apr'25)" qualifies the RISC-V SLOC figure only. Site news: "24 Aug 2026 seL4 security proofs now complete on AArch64". |
| R4 | seL4: MCS signal 1,193 -> 3,950 cyc (U540), 753 -> 1,060 (Skylake); i7-6700 3.4 GHz call 742 + reply 597; signal 753; IRQ to user handler 1,695 | CONFIRMED | https://sel4.systems/performance.html, "This page was generated on 2026-11-30 for sel4bench-manifest 760f217b". Default vs MCS tables. Source is the performance page, not the MCS paper (paper not checked). |
| R5 | seL4 kernel source = 80,878 lines | CORRECTED (79,374 at HEAD; no `kernel/` dir) | Command in §5. `.c`+`.S`+`.h` under `src/` + `include/` = 79,374 (-1.9%); + `.lds`/`.bf` = 83,395; every file under `src/`+`include/` = 88,331. |
| R6 | NOVA: 26,252 lines (x86_64 + shared); 16 hypercalls; six object types; objects cannot be destroyed; fixed kernel memory pool | CORRECTED for lines; CONFIRMED for 16 / six; UNVERIFIABLE for "cannot be destroyed" and "fixed pool" | Lines in §6 (30,816 total / 25,334 non-blank). 16 hypercalls: `doc/specification.pdf` §5.1.1 (0x0-0xf), `inc/ec.hpp:113-131`. Six types: pd, ec, sc, pt, sm, dc. The interface spec has no statement on object destruction or a fixed pool; HEAD source has `destroy()` and `Buddy::free` (e.g. `src/space_obj.cpp:82`, `src/x86_64/ec_arch.cpp:168`). EuroSys'10 paper URLs at os.inf.tu-dresden.de return 404. |
| R7 | Sculpt OS 26.10 dropped NOVA as default kernel; "long-standing deficiencies concerning CPU scheduling and kernel-memory management" | CONFIRMED (URL is genode.org, not genodians.org; NOVA not named) | https://genode.org/news/sculpt-os-release-26.10, "Oct 30, 2026". Quote in §7. |
| R8 | Starnix: no files under zircon/kernel; relies on zx_restricted_* (enter, write_state, read_state, write_vdso?) on split address space + exception channels; track_stub! marks stubs | CORRECTED (restricted syscalls are now enter, bind_state, unbind_state, kick; all `@next`) | 0 of 3,047 starnix-path index entries under `zircon/kernel`. `zircon/system/public/zircon/syscalls/gen/cdecls-next.inc:42-54`. Old names: 0 matches. Split AS: `zircon/vdso/restricted.fidl:52-62`. Exception channel: `src/starnix/kernel/meta/starnix_kernel.cml:22`, `src/starnix/lib/usercopy/src/lib.rs:322-347`. `track_stub!`: 290 invocation lines (247 in `src/starnix/kernel`, 43 in `src/starnix/lib`); doc `docs/concepts/starnix/kernel.md:37-53`. |
| R9 | Docker default seccomp blocks io_uring_*; moby/moby#46762, merged 2023-11-02, milestone 25.0.0 | CONFIRMED | PR title "seccomp: block io_uring_* syscalls in default profile"; `merged_at 2023-11-02T20:10:29Z`; milestone "25.0.0". Diff removes `io_uring_enter`, `io_uring_register`, `io_uring_setup` from `profiles/seccomp/default.json` and `default_linux.go` (§9). |
| R10 | 2026 preprint: ~1,500 Linux kernel defects, 54.20% application-layer | UNVERIFIABLE | arXiv API: `ti:"io_uring"` (4 hits), `abs:"Linux kernel" AND abs:"io_uring"` (3 hits), `ti:"Linux kernel" AND (defects OR "bug study")` (3 hits, none matching). WebSearch rate-limited twice. |
| R11 | io_uring: 29% lower CPU/write, 34% higher throughput (Oracle); 14% (PostgreSQL); "does not necessarily yield performance benefits" | CONFIRMED | arXiv:2609.22781 [cs.DB] (19 Sep 2026) and arXiv:2512.04859 [cs.DB] (v1 4 Dec 2025). Quotes in §11. |
| R12 | One defining sentence each: io_uring SQ/CQ (kernel doc), IOCP (Microsoft Learn) | CONFIRMED (IOCP) / UNVERIFIABLE (io_uring page) | IOCP: Microsoft Learn, "I/O Completion Ports" (quote in §12). io_uring: `docs.kernel.org/userspace-api/{filesystems/io_uring.html, io_uring/index.html, io_uring/liburing.html}` and kernel.org cgit listing all returned 404 / nothing; `b4-linux` clone is sparse without `Documentation/userspace-api`. |
| R13 | Products running Fuchsia (Nest Hub generations; others) | UNVERIFIABLE | fuchsia.dev pages reachable only say "Fuchsia meets performance goals in commercial devices currently in production." `/concepts/introduction/` is 404. No product name found on a Google page in budget. |
| R14 | Genode: drivers in isolated components, Linux drivers in a VM | UNVERIFIABLE (partial evidence) | Sculpt 26.10 note: "bumping all Linux-based driver components from kernel version 6.12 to 6.18" and "a faulted host driver can now be instantly replaced by a fresh instance" (components, restartable). The "Linux drivers in a VM" sentence was not located. genodians.org/nfeske/2020-04-30-porting-sculpt only says "Genode's USB host-controller driver is based on the Linux USB driver." |

## 2. R1 quotes (b5-fuchsia)

`docs/concepts/kernel/rights.md`:
- :18 `|                             | **TO BE REMOVED** Allows inspection of object state |`
- :21 `|                             | **TO BE REMOVED** Allows modification of object state |`
- :34 `| **ZX_RIGHT_MANAGE_JOB**     | **NOT YET IMPLEMENTED** Allows creation of processes, subjobs, etc. |`
- :35 `| **ZX_RIGHT_MANAGE_PROCESS** | **NOT YET IMPLEMENTED** Allows creation of threads, etc. |`
- :36 `| **ZX_RIGHT_MANAGE_THREAD**  | **NOT YET IMPLEMENTED** Allows suspending/resuming threads, etc. |`
- :8-10 "The `<zircon/rights.h>` header defines default rights for each object type, which can be reduced via `zx_handle_replace()` or `zx_handle_duplicate()`."

Command: `rg -n -i "NOT YET IMPLEMENTED|TO BE REMOVED" /var/tmp/os-research/repos/b5-fuchsia/zircon/vdso /var/tmp/os-research/repos/b5-fuchsia/zircon/system/public/zircon /var/tmp/os-research/repos/b5-fuchsia/docs/concepts/kernel` -> only the five `rights.md` lines above (plus unrelated `time/` hits).

Default masks, `zircon/system/public/zircon/rights.h`: `ZX_RIGHTS_BASIC` :40, `ZX_DEFAULT_JOB_RIGHTS` :71-74
(`... | ZX_RIGHT_MANAGE_JOB | ZX_RIGHT_MANAGE_PROCESS | ZX_RIGHT_MANAGE_THREAD`), `ZX_DEFAULT_PROCESS_RIGHTS` :86-88,
`ZX_DEFAULT_THREAD_RIGHTS` :99-101. Consumers: `zircon/kernel/object/job_dispatcher.rs:521-523`
(`pub const fn default_rights() -> zx_rights_t { ZX_DEFAULT_JOB_RIGHTS }`), `process_dispatcher.rs:551-553`,
`vm_object_dispatcher.rs:216-218`, and inline `Ok((handle, ZX_DEFAULT_PMT_RIGHTS))`-style uses.

Reduction-only rule, `zircon/kernel/lib/syscalls/handle_ops.rs:75-77`:
`if rights == ZX_RIGHT_SAME_RIGHTS { rights = source.as_ref().rights(); } else if (source.as_ref().rights() & rights) != rights {`

## 3. R3 quotes (https://sel4.systems/About/FAQ.html, fetched 2026-11-30)

"Which platform ports are verified?"
> 32-bit Arm v7 platforms presently have the most comprehensive verification story (functional correctness to the binary, security proofs, user-level initialisation proofs). For 64-bit Arm v8 and x86 there are functional-correctness proofs to C code, and for 64-bit RISC-V there are functional-correctness proofs to binary code as well as security proofs. Further verification of the 64-bit Arm v8 configuration (AArch64) is in progress.

"Does seL4 support multicore?"
> Multicore is presently supported on x64, ARMv7, ARMv8, and RISC-V. Verification of the multicore kernel is in progress for static multikernel configurations in the seL4 roadmap.

"What about DMA?"
> There are unverified seL4 configurations with SystemMMU support on Arm and VT-d extension support for x86. These extensions allow the kernel to restrict DMA and thereby enable DMA devices with untrusted user-level drivers.

(VT-x appears only under "Can I run Linux on top of seL4?": "At present seL4 supports this on Arm v7 and v8 platforms, as well as x86 (requiring Intel VT-x, ETP and a HPET that supports MSI delivery)." - not as an "unverified configuration".)

"What are the proof assumptions?"
> The brief version is: we assume that the few lines of in-kernel assembly code are correct, hardware behaves correctly, in-kernel hardware management (TLB and caches) is correct, and boot code is correct. The hardware model assumes DMA to be off or to be trusted.

> Excluded from the verification of the C code is the machine interface and boot code, whose behaviour is an explicit assumption to the proof.

"What is the size of seL4?"
> In terms of source-code size, the verified 64-bit RISC-V kernel is about 10,000 SLOC (as of Apr'25). The verified AArch32 version is 12,100 SLOC (13,500 SLOC with hypervisor support), the AArch64 version 12,600 SLOC with hypervisor support, and the verified configuration of x64 is 16,000 SLOC.
> The size of the executable kernel ELF image depends on configuration. It is about 66 KiB for the default RISC-V 64-bit single-core verified configuration, 141 KiB for AArch32, 162 KiB for AArch64, and 141 KiB for x64.

Page has no last-modified date. Site news (https://sel4.systems/Verification/): "24 Aug 2026 seL4 security proofs now complete on AArch64".

## 4. R4 quotes (https://sel4.systems/performance.html)

> This page was generated on 2026-11-30 for sel4bench-manifest 760f217b.

> IRQ invoke: Time in cycles to invoke a user-level interrupt handler running in a different address space as the interrupted thread.
> IPC call: Time in cycles for invoking a server in a different address space on the same core.
> IPC reply: Time in cycles for a server replying to a client in a different address space on the same core.
> Notify: Time in cycles to send a signal from a process with priority 1 to a higher priority (255) process in a different address space

Default table, `x86_64 | 64 | i7-6700/Skylake * | 3.4 GHz | 742 (22) | 597 (3) | 753 (4) | 1695 (59)`  (`* without meltdown mitigation`)
Default table, `RV64IMAC | 64 | U54-MC/SiFive Freedom U540/Hifive | 1.5 GHz | 706 (37) | 762 (110) | 1193 (5) | 995 (92)`
MCS table, same Skylake row: `767 (30) | 657 (3) | 1060 (10) | 1996 (66)`
MCS table, same U540 row: `735 (53) | 830 (45) | 3950 (80) | 3607 (129)`

Column order: ISA | Mode | Core/SoC/Board | Clock | IPC call | IPC reply | Notify | IRQ Invoke. Build lines use `-DFASTPATH=TRUE`.
The page has no prose comparing MCS and non-MCS; the comparison is between the two tables.

## 5. R5 recount (b5-sel4, HEAD 13eeb77)

There is no `kernel/` directory; the kernel is `src/` (177 .c, 21 .S, 60 .dts, 51 .cmake, 3 .lds, 2 .in) + `include/` (285 .h, 14 .bf, 2 .cmake).

```
find src include -type f \( -name '*.c' -o -name '*.S' -o -name '*.h' \) | xargs cat | wc -l   # 79374
find src include -type f | xargs cat | wc -l                                                   # 88331
find src -type f -name '*.c' | xargs cat | wc -l                                               # 49747
find src -type f -name '*.S' | xargs cat | wc -l                                               # 3607
find include -type f -name '*.h' | xargs cat | wc -l                                           # 26020
```
`src/*.dts` alone = 2,027 lines. Proof and tooling trees (`tools/`, `manual/`) excluded; `libsel4/` (18,463 lines, user-level ABI) excluded.

## 6. R6 recount (b5-nova, HEAD ec4a879)

```
find src -maxdepth 1 -type f | xargs cat | wc -l        # 4564   shared kernel .cpp
find src/x86_64 -type f | xargs cat | wc -l             # 7328
find inc -maxdepth 1 -type f | xargs cat | wc -l        # 8151   shared headers
find inc/x86_64 -type f | xargs cat | wc -l             # 10773
# sum = 30816 ; same set non-blank (grep -c -v '^\s*$') = 25334
find src inc -type f | xargs cat | wc -l                # 43253 (incl. src/aarch64 4965, inc/aarch64 7472)
```

Hypercalls, `doc/specification.pdf` (CreationDate 29 Oct 2026) section 5.1.1: `0x0 ipc_call, 0x1 ipc_reply,
0x2 create_pd, 0x3 create_ec, 0x4 create_sc, 0x5 create_pt, 0x6 create_sm, 0x7 create_dc, 0x8 ctrl_pd,
0x9 ctrl_ec, 0xa ctrl_sc, 0xb ctrl_pt, 0xc ctrl_sm, 0xd ctrl_hw, 0xe assign_dev, 0xf assign_int`.
Mirrored by `inc/ec.hpp:113-131` (`sys_ipc_call` ... `sys_assign_int`).

Spec text search (`pdftotext -layout doc/specification.pdf - | grep -n -i -E "destroy|delet|memory pool|kernel memory|fixed|reboot"`)
finds only capability-revocation and error wording ("was being destroyed", "destroyed the designated interrupt semaphore"), no design statement.
README.md: "This code is experimental and not feature complete."

## 7. R7 quote (https://genode.org/news/sculpt-os-release-26.10, Oct 30, 2026)

> Sculpt OS 26.10 uses Genode's custom microkernel by default

> First, Sculpt 26.10 is the first version based on Genode's custom microkernel instead of relying on a 3rd-party kernel. This kernel - designed from the ground up for the needs of Genode and Sculpt OS in particular - is not only more "micro" than any other of the microkernels supported by Genode, it also solves long-standing deficiencies concerning CPU scheduling and kernel-memory management. Sculpt OS finally stands on Genode's own footing!

genodians.org has no 26.10 release article that I could find (genodians.org index lists Sculpt 25.10 items only).

## 8. R8 details (b5-fuchsia c44e055 + verify clone e1991d7)

```
git -C b5-fuchsia ls-files | rg -ic starnix                       # 3047
git -C b5-fuchsia ls-files | rg -i starnix | rg -c '^zircon/kernel' # (no output = 0)
rg -n '^_ZX_SYSCALL_DECL\(restricted' zircon/system/public/zircon/syscalls/gen/
  cdecls-next.inc:42: restricted_bind_state
  cdecls-next.inc:47: restricted_enter
  cdecls-next.inc:51: restricted_kick
  cdecls-next.inc:54: restricted_unbind_state
rg -n '^\s*track_stub!' src/starnix/kernel src/starnix/lib | wc -l   # 290 (247 + 43)
```

`zircon/vdso/restricted.fidl:52-62`:
> Processes created with the `ZX_PROCESS_SHARED` option, or via `zx_process_create_shared()` have two distinct address spaces. One is shared between multiple processes, while the other is restricted to the specific process. ... When entering restricted mode the active address space for the thread is set to the restricted address space of the process. When exiting restricted mode the active address space for the thread is set to the shared address space of the process.

`restricted.fidl:118-120` (BindState): "Create a VMO to hold a `zx_restricted_state_t`. Bind the VMO to the current thread so that subsequent calls to [`zx_restricted_enter()`] will use it to restore/save the restricted mode state upon entering/leaving restricted mode."

`src/starnix/kernel/meta/starnix_kernel.cml:17-22`:
> Needed because starnix depends on the usercopy crate which takes the job's exception channel to handle page faults. [...] job_with_available_exception_channel: "true",

`src/starnix/lib/usercopy/src/lib.rs:322-323`: `let exception_channel_result = fuchsia_runtime::job_default().create_exception_channel();`
`src/starnix/kernel/syscall_loop/src/lib.rs:270-295`: reason dispatch on `ZX_RESTRICTED_REASON_SYSCALL`, `..._EXCEPTION`, `..._KICK`.

`docs/concepts/starnix/kernel.md:39-41`: "The `track_stub!` macro tracks unimplemented semantics, documenting missing code paths and linking them to issue tracker bugs. It also instruments the Starnix kernel binary to observe when Linux programs trigger these paths." :51-53: "Internally, there is a dashboard tracks statistics on how often and in what scenarios the `track_stub!` macro executes."

## 9. R9 (GitHub, 2 API calls)

`https://api.github.com/repos/moby/moby/pulls/46762`: `"title": "seccomp: block io_uring_* syscalls in default profile"`, `"merged_at": "2023-11-02T20:10:29Z"`, merged by `thaJeztah`, author `akerouanton`, milestone `"title": "25.0.0"`.

`https://github.com/moby/moby/pull/46762.diff`:
```
--- a/profiles/seccomp/default.json
+++ b/profiles/seccomp/default.json
@@ -183,9 +183,6 @@
 				"io_submit",
-				"io_uring_enter",
-				"io_uring_register",
-				"io_uring_setup",
 				"ipc",
```
Same three lines removed from `profiles/seccomp/default_linux.go` (`@@ -175,9 +175,6 @@`). The profile is an allowlist, so removal = blocked by default.

## 10. R10 attempts

- `http://export.arxiv.org/api/query?search_query=ti:%22io_uring%22` -> uringscope (2606.15137), High-Performance DBMSs with io_uring (2512.04859), Harvest Season for SLUB (2609.37608), io_uring in Oracle Database (2609.22781).
- `...search_query=abs:%22Linux%20kernel%22+AND+abs:%22io_uring%22` -> 2609.37608, 2609.22781 only.
- `...search_query=ti:%22Linux%20kernel%22+AND+%28abs:defects+OR+abs:%22bug%20study%22%29` -> 2610.21925, 2605.07678, 2511.17799 (none about ~1,500 defects with a 54.20% share).
- WebSearch: MCP error -429 (rate limit) on both attempts.

## 11. R11 quotes

arXiv:2609.22781 [cs.DB], "io_uring in Oracle Database: A Hybrid Storage I/O Architecture at Production Scale", v1 2026-09-19:
> Evaluation on an internal development build of Oracle Database 26ai shows that io_uring's benefits concentrate on asynchronous batched I/O paths ... Isolating the write path alone shows 29% lower CPU per write and 34% higher throughput. Synchronous read paths -- the dominant I/O in OLTP -- show no improvement and even increased CPU usage for very large I/O sizes.

arXiv:2512.04859 [cs.DB], "High-Performance DBMSs with io_uring: When and How to use it", v1 2025-12-04 (v3 current):
> However, naively replacing traditional I/O interfaces with io_uring does not necessarily yield performance benefits.

> ... validate their effectiveness in a case study of PostgreSQL's recent io_uring integration, where applying our guidelines yields a performance improvement of 14%.

Note: the 29% / 34% figure is for the write path in isolation, not whole-system.

## 12. R12 quote (IOCP)

Microsoft Learn, "I/O Completion Ports", ms.date 2025-07-18, updated_at 2026-07-17, https://learn.microsoft.com/en-us/windows/win32/fileio/i-o-completion-ports:
> The CreateIoCompletionPort function creates an I/O completion port and associates one or more file handles with that port. When an asynchronous I/O operation on one of these file handles completes, an I/O completion packet is queued in first-in-first-out (FIFO) order to the associated I/O completion port.

io_uring: no kernel-doc sentence obtained (see table).

## 13. R13 / R14 attempts

R13: `https://fuchsia.dev/` -> only "Fuchsia meets performance goals in commercial devices currently in production."; `/fuchsia-src/concepts/introduction/` -> 404; no href containing product/nest/about on the root page. The b5-fuchsia index has no product-marketing document.

R14: genode.org articles sculpt-26-04 / 25-04 / 22-10 / 21-03 grepped for driver-model sentences -> only "Service-level sandboxing" hits; the 26.10 release note gives the two sentences quoted in the table; genodians.org/nfeske/2020-04-30-porting-sculpt gives the USB-driver line only.
