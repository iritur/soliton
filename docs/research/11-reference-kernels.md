> **Soliton research dossier — study 11 of 15.** Prepared 2026-11-30 by an automated researcher from primary sources; evidence classes are defined in [00-methodology.md](00-methodology.md) §3.3. Nothing was built or run. Independent verification: [verify/11-reference-kernels.md](verify/11-reference-kernels.md); any corrections are recorded in the addendum at the end of this file.

# Reference kernels and the native ABI — research notes (researcher B5)

Status: COMPLETE. Written incrementally on 2026-11-30, 14:24Z to 15:35Z (UTC), about 70 minutes.
See section 5 for what is missing.

Evidence tags: [CODE path:symbol] read in source at the commit listed in section 6.1; [DOC url]
official documentation; [PAPER url] peer-reviewed paper or preprint; [CLAIM url] a statement
without independent evidence (vendor claim, search-index summary, Wikipedia); [INFERRED] my own
reasoning. Performance numbers always carry hardware and methodology.

## 0. Scope and method

Scope: the mature reference systems a greenfield x86_64/UEFI kernel with a new native ABI should
learn from, plus a synthesis sketch of the native interface (section 4). Systems: Zircon/Fuchsia,
seL4, NOVA + Genode, QNX Neutrino, Linux io_uring + Windows IOCP, MINIX 3 and the
driver-reliability measurements, the L4 performance tradition, and four compositing/frame-pacing
precedents. Redox appears only as a cross-reference.

Method as executed:
- Three read-only clones, each into its own new directory (section 6.1): seL4 (kernel), Fuchsia
  (sparse partial clone of `zircon/`, `docs/`, `products/`), NOVA (microhypervisor plus its
  interface specification PDF). Nothing was built or executed; source was read with rg, Read, wc
  and find only. Counting notes: syscall/invocation counts are counts of declarations in the
  IDL/XML/header files, not of runtime paths; line counts are `wc -l` over the globs stated.
- Web: WebFetch of official pages (fuchsia.dev concepts and reference pages, sel4.systems,
  genode.org, source.android.com, wayland.freedesktop.org, learn.microsoft.com, docs.docker.com,
  lwn.net, arxiv.org, minix3.org, qnx.software, en.wikipedia.org) plus WebSearch. The shared
  search backend was rate-limited repeatedly (HTTP 429). ACM DL and the Semantic Scholar API
  return 403 to WebFetch and PDFs are not accepted, so several classic papers (Liedtke 1995,
  Haertig 1997, Chou 2001, Ostrand 1992/2002, Herder 2006) could NOT be opened. They are reported
  from search-index summaries or recollection and are tagged as such. Zero GitHub REST API calls.
- WebFetch returns a small model's extraction of a page. Quotes are "as extracted"; numbers that
  matter were cross-checked against source in a clone where a clone existed.

Global caveats:
1. Numbers from different hardware or methodologies are not compared below unless stated and
   marked [INFERRED].
2. Vendor-published numbers (seL4's benchmark page, QNX's, Genode's) have no independent
   reproduction that I could find; seL4 says so itself on its performance page.
3. "Status 2026" facts are as of the pages fetched on 2026-11-30.

## 1. Landscape table

| System | Origin | First release | Kernel model | Interface style | Isolation unit | Driver model | Async I/O model | Licence | Status 2026 |
|---|---|---|---|---|---|---|---|---|---|
| Zircon / Fuchsia | Google | Source public August 2016; first product launch 25 May 2021 [CLAIM Wikipedia] | Object kernel with handle tables; jobs as resource tree | 176 stable + 12 "next" + 29 test-only syscalls, declared in FIDL and wrapped by a vDSO [CODE] | Process (address space + handle table) inside a job tree; components in realms | User-space drivers in per-process driver hosts; optional co-location; in-process driver runtime | Ports with one-shot observers, signal bitmasks, buffered channels; overload is a policy exception, not an error [DOC] | BSD-style (LICENSE in tree) | Active. Products at HEAD: bringup, core, minimal, terminal, workbench, microfuchsia, zedboot [CODE]; no `workstation` product directory [CODE] |
| seL4 | NICTA / Data61 / Trustworthy Systems; seL4 Foundation | Functional-correctness proof completed 2009 [DOC proofs.html] | Verified capability microkernel | 8 API syscalls (master config) or 11 (MCS) plus 87 object invocations on x86_64 [CODE] | CSpace + VSpace reached from TCBs; no process object | None in kernel; userland frameworks (sDDF, CAmkES, Microkit) | Notification objects; MCS adds scheduling contexts | GPL-2.0-only kernel, BSD-2-Clause libsel4 [CODE SPDX headers] | Active; release 17.0.0 announced 30 Oct 2026 [DOC proofs.html]; mass-produced in a NIO vehicle [DOC use.html] |
| NOVA microhypervisor | Udo Steinberg (TU Dresden, Intel, FireEye, BlueRock) | Copyright line starts 2006-2011 [CODE syscall.hpp] | Capability microhypervisor | 16 hypercalls [CODE inc/syscall.hpp] | Protection Domain = object space + host/guest/DMA/PIO/MSR spaces [DOC specification.pdf] | None in kernel; unmodified guest OSes in VMs, host user-mode drivers | Semaphores (also interrupt endpoints); synchronous portals | GPL-2.0 [CODE syscall.hpp] | Active (commit 2026-10-29); README: "experimental and not feature complete" [CODE README.md] |
| Genode | Genode Labs | Framework started 2008 [INFERRED from memory, not checked] | OS framework over several kernels | Parent/child sessions; quotas traded per session [DOC genode.org] | Component in a recursive tree; parent is the resource broker | Drivers are components; Linux drivers reused inside VMs [DOC] | Signals (post-based, asynchronous); synchronous RPC | Not verified (licence page not fetched) | Active; Sculpt OS 26.10 (30 Oct 2026) defaults to Genode's own microkernel [DOC news] |
| QNX Neutrino | QNX Software Systems; Harman 2004; RIM/BlackBerry 2010 [CLAIM Wikipedia] | Neutrino line 2000 [INFERRED from memory] | Message-passing microkernel RTOS | Send/receive/reply over channels and connections, pulses, events [CLAIM Wikipedia] | Process; drivers are user processes | User space; resource-manager framework (primary doc not fetched) | Message passing is the mechanism; pulses for small notifications | Proprietary; non-commercial licence since 2025-01-06 [CLAIM Wikipedia] | Active; SDP 8.0.5 June 2026 [CLAIM Wikipedia]; "a division of BlackBerry Limited" [DOC qnx.software] |
| Linux io_uring | Jens Axboe / Linux community | Linux 5.1, 2019 [INFERRED from memory] | Facility inside a monolithic kernel | Two shared-memory rings plus `io_uring_enter` [DOC LWN] | n/a | n/a | SQ/CQ rings, SQPOLL, registered buffers and files [DOC LWN] | GPL-2.0 | Active; blocked by Docker's default seccomp profile [DOC] |
| Windows IOCP | Microsoft | Windows NT 3.1, 1993 [INFERRED from memory] | Facility inside a hybrid kernel | Port object plus overlapped I/O [DOC Microsoft Learn] | Process; port not sharable between processes [DOC] | n/a | Completion packets dequeued by a thread pool; concurrency value [DOC] | Proprietary | Active; doc dated 2025-07-18 [DOC] |
| MINIX 3 | Vrije Universiteit Amsterdam | 2005 [INFERRED from memory] | Message-passing microkernel | IPC between user-space servers [DOC minix3.org] | Process; servers and drivers in user mode [DOC minix3.org] | User space with a reincarnation server (primary paper not opened) | Not verified | Not verified from a licence file | Low activity; site links release notes 3.3.0 [DOC minix3.org] |
| L4 family | GMD Germany, Jochen Liedtke | 1995 (DOI 10.1145/224056.224075; bibliographic data from a search index only) | Second-generation microkernel | IPC and mappings; small syscall set | Thread + address space | None in kernel | Asynchronous notifications | Various | Historical reference; seL4 is its descendant |
| Redox OS (cross-reference only) | Redox project | n/a | Scheme-based kernel in Rust | Resources addressed through schemes; `KernelScheme` trait at `src/scheme/mod.rs:579` [CODE b1-redox-kernel @ 8d5f77538b42d4468da5e821b373ac9df512e393] | Process | User-space schemes | n/a (another researcher) | Not verified | Active; covered in depth by another researcher |

## 2. Reference architectures

### 2.1 Zircon / Fuchsia

Snapshot: Fuchsia commit `c44e055224d70a14660d4718b13fedd43cb45da0` (2026-11-30T05:39:30-08:00),
branch `main`. Paths are relative to that tree; in-tree docs are the source of the published
fuchsia.dev pages.

**Resource and object model.** Zircon is an object kernel: everything a program can name is a
kernel object reached through a handle. The kernel-side handle has three logical fields: "A
reference to a kernel object", "The rights to the kernel object", "The process it is bound to
(or if it's bound to the kernel)" [DOC docs/concepts/kernel/handles.md]. A handle is bound to one
process or "in-transit" inside a message; in user mode it is a 32-bit number with the low two
bits set, meaningful only in that process [DOC handles.md]. The object catalogue read from the
kernel's dispatcher headers is about 31 types (channel, socket, stream, fifo, event, event_pair,
counter, port, timer, clock, job, process, thread, profile, suspend_token, exception, vm_object,
vm_address_region, pager, io_buffer, io_buffer_shared_region, bus_transaction_initiator,
pinned_memory_token, iommu, msi, interrupt, resource, guest, vcpu, log, sampler)
[CODE zircon/kernel/object/include/object/*_dispatcher.h]. Futexes are a contextless fast
primitive combined with user-space atomics [DOC fuchsia.dev/fuchsia-src/concepts/kernel/concepts].
The job tree is the resource container: "Processes are owned by Jobs, which define various
resource limitations. Jobs are owned by parent Jobs, all the way up to the Root Job", and
"Without a Job Handle, it is not possible for a Thread within a Process to create another Process
or another Job" [DOC concepts page]. There are 18 job policies (the `ZX_POL_*` names in
zircon/system/public/zircon/syscalls/policy.h, excluding the six `ZX_POL_ACTION_*` values, the
two `ZX_POL_OVERRIDE_*` flags and `ZX_POL_MAX`) [CODE], for example
`ZX_POL_NEW_CHANNEL` gates channel creation [DOC zircon/vdso/channel.fidl].

**Capability and rights model.** Rights are a `uint32` bitmask stored on the handle
[CODE zircon/system/public/zircon/rights.h]. Attenuation is structural: `zx_handle_duplicate` is
"the only one syscall that can make a copy of a handle" and `zx_handle_replace` "creates an
equivalent handle (possibly with fewer rights), invalidating the original" [DOC handles.md].
Delegation happens only by moving a handle into a channel or socket message (`zx_channel_write`,
`zx_channel_call`; received by `zx_channel_read`, `zx_channel_call`) or through the single
bootstrap handle of `zx_process_start` [DOC handles.md]. Each object type has a default-rights
macro; `ZX_DEFAULT_CHANNEL_RIGHTS` = basic rights minus DUPLICATE plus READ, WRITE, SIGNAL,
SIGNAL_PEER [CODE rights.h]. The vocabulary is still moving, which is the lesson: the header now
defines 26 right bits, three (`ZX_RIGHT_MANAGE_JOB`, `_MANAGE_PROCESS`, `_MANAGE_THREAD`) are
documented "NOT YET IMPLEMENTED", and READ/WRITE still carry "TO BE REMOVED: Allows inspection of
object state" [DOC docs/concepts/kernel/rights.md]. Generic bits (READ, WRITE) mean different
things per type, which is why type-specific MANAGE_* rights are being added. Invalid-handle use
can be turned into an exception with the `ZX_POL_BAD_HANDLE` policy [DOC handles.md].

**IPC design and its costs.** Channels are datagram transports bounded by
`ZX_CHANNEL_MAX_MSG_BYTES 65536`, `ZX_CHANNEL_MAX_MSG_HANDLES 64`, `ZX_CHANNEL_MAX_MSG_IOVECS
8192` [CODE zircon/system/public/zircon/types.h]. The API is asynchronous with kernel buffering,
and overload is deliberately not an error code: "for asynchronous systems that (in very rare
occasions) return error codes such as 'try again', the application handling code is rarely
correct ... the simple treatment of retry in a loop converts an asynchronous service into a
synchronous service, leading to livelocks and deadlocks" [DOC docs/concepts/kernel/ipc_limits.md].
The limits are per object and "not disclosed in the form of constants to applications" [DOC
ipc_limits.md]. Wake-ups are unified behind a `uint32` signal bitmask per object with eight user
signals [DOC docs/concepts/kernel/signals.md]. `zx_object_wait_one/many` block directly;
`zx_object_wait_async` binds a handle to a port. That binding is one-shot: "Once a packet has been
enqueued the asynchronous waiting ends. No further packets will be enqueued"; observers "are not
deduplicated in any way"; `ZX_WAIT_ASYNC_EDGE` selects edge semantics; timestamps can be captured;
too many observers raises `ZX_EXCP_POLICY_CODE_PORT_TOO_MANY_OBSERVERS` [CODE
zircon/vdso/object.fidl]. FIDL is the protocol layer: "the design considerations are more akin to
network protocols than to object systems"; resource types that hold handles are move-only; "All
handles should specify rights"; access control is at protocol granularity [DOC
fuchsia.dev/fuchsia-src/concepts/api/fidl.md].

**The syscall surface as an engineered artefact.** Syscalls are declared in FIDL
(`zircon/vdso/*.fidl`, `@transport("Syscall")`) and zither generates the C declarations and the
vDSO [DOC docs/concepts/kernel/life_of_a_syscall.md]. The declarations carry handle-ownership
annotations: `use_handle` for a borrowed handle, `acquire_handle` for an out-parameter,
`release_handle` for handles consumed by the call [CODE
zircon/system/public/zircon/syscalls/gen/cdecls.inc]. The wrapper returns acquired handles to the
caller and raises `ZX_EXCP_POLICY_CODE_HANDLE_LEAK` if an out-copy fails [DOC life_of_a_syscall.md].
Counting generated declarations gives 176 stable, 29 test-only and 12 "next" (API level HEAD
only) syscalls [CODE cdecls.inc, testonly-cdecls.inc, cdecls-next.inc; `rg -c
'^_ZX_SYSCALL_DECL\('`]. The published reference page lists about 186 [DOC
fuchsia.dev/fuchsia-src/reference/syscalls].

**Memory model.** VMOs are paged, resizable, cloneable objects (14 syscalls: children, physical
and contiguous VMOs, cache policy, commit/decommit through `zx_vmo_op_range`,
`zx_vmo_replace_as_executable`); seven pager syscalls implement user-space demand paging
(`pager_create_vmo`, `pager_supply_pages`, `pager_op_range`, dirty-range queries); VMARs (8
syscalls) gate subdivision with `ZX_RIGHT_OP_CHILDREN`; DMA memory goes through
BTI/PMT/IOMMU (`bti_create`, `bti_pin`, `pmt_unpin`, `iommu_create`) with MSI objects
[DOC reference/syscalls; CODE rights.h]. The `zx_iob_*` family (4 syscalls) is the newer
shared-buffer primitive.

**Scheduling.** "The Zircon scheduler is a hybrid scheduler that supports both Fair and Deadline
scheduling disciplines. It runs independently on each logical CPU, managing its own set of run
queues" (augmented WAVL trees); deadline threads "always take precedence over eligible fair"
threads, and demand above 100% yields "stochastic deadline misses" [DOC
docs/concepts/kernel/kernel_scheduling.md].

**Driver model and fault isolation.** "In Fuchsia, drivers are user-space components" [DOC
fuchsia.dev/fuchsia-src/concepts/drivers/README.md]. "Every driver lives in a driver host ...
Each driver host is a process, meaning it has its own address space and manages its own set of
threads." Co-location is opt-in ("they share the same address space"), and an in-process driver
runtime, "modeled after the Zircon kernel", with channel- and port-like primitives, lets
co-located drivers communicate without entering the kernel [DOC
docs/concepts/drivers/driver_framework.md]. The same page admits the framework "aims to provide
a stable ABI ... (However, Fuchsia's driver framework is constantly evolving and has not achieved
ABI stability yet.)" [DOC driver_framework.md]. Entities: driver manager, driver index, driver
host, driver runtime, FIDL interface [DOC driver_framework.md].

**Userland structure and sandboxing.** Everything above the kernel is a component: "When a
program is initially created, it does not have the ability to do anything -- not even to allocate
memory." [DOC docs/concepts/components/v2/introduction.md]. Capabilities are routed by the
component framework into a per-component namespace discovered through `fuchsia.io.Directory`;
"Resolvers and runners are themselves capabilities" [DOC introduction.md].

**Starnix: the Linux ABI as a separable user-space tier.** No Starnix code lives in the kernel:
`git ls-tree -r HEAD | rg 'zircon/kernel/.*starnix'` returns 0 files; sources are under
`src/starnix/` [CODE]. "The Starnix kernel implements the Linux Userspace API (UAPI) on
Fuchsia" and "maintains bug-for-bug compatibility with the Linux kernel" [DOC
docs/concepts/starnix/kernel.md]. It runs as "a collection of Fuchsia processes within a job. There
is one Fuchsia process for every Linux address space ... plus one additional initial Fuchsia
process" [DOC kernel.md]. Each process's address space is split: "The top half is a shared
address space and the bottom half is a private address space"; `starnix_kernel` lives in the top
half, the Linux program in the bottom [DOC docs/concepts/starnix/syscalls.md]. On a Linux syscall,
"Zircon inspects the thread and sees that the thread is in restricted mode, instead of handling
the syscall itself, Zircon immediately jumps back to Starnix", which reads the saved register
state from a "sidecar" VMO and dispatches [DOC syscalls.md]. The kernel primitives this needs
are the four `zx_restricted_*` syscalls, all still in the "next" set [CODE cdecls-next.inc].
Unimplemented semantics are tracked by a `track_stub!` macro with an internal dashboard [DOC
kernel.md]. User pointers are wrapped in a `UserAddress` type to prevent accidental dereferencing
[DOC kernel.md]. No Starnix performance numbers were found.

**What is proven at scale, and what was paid.** Fuchsia ships on consumer devices,
according to Wikipedia (secondary; its citations are press reports): it "publicly debuted as a
Google-hosted Git repository in August 2016"; "its official product launch was in 2021 on the
first-generation Google Nest Hub, replacing its original Linux-based Cast OS" (infobox: 25 May
2021); "In May 2023, Google began rolling out a Fuchsia-based update to the second-generation
Google Nest Hub."; and "In January 2023, Google announced layoffs across the company with 16%
of Fuchsia employees being impacted." [CLAIM https://en.wikipedia.org/wiki/Fuchsia_(operating_system)].
A search summary also named the Nest Hub Max with 2026 firmware notes; Wikipedia does not, and
fuchsia.dev's home page makes no product statement [DOC fuchsia.dev], so the Max is unverified.
In-tree, the developer product is `workbench`; no `workstation` product exists at HEAD [CODE
products/]. Costs visible in the source: a rights vocabulary under repair, about 31 object types
and 176 syscalls after ten years, 18 policy knobs, and a driver ABI that is not stable [CODE;
DOC rights.md, driver_framework.md]. No Zircon IPC latency numbers were found in the
documentation read.

### 2.2 seL4

Snapshot: seL4 commit `13eeb772e81ae086cb9121977d8d4b6066191efa` (2026-11-29T14:30:32+11:00),
branch `master`. The latest release announced on the project site is 17.0.0 (news item dated
30 Oct 2026) [DOC https://sel4.systems/Verification/proofs.html]; the rust-sel4 README names
seL4 17.0.0 and Microkit 2.4.0 as compatible versions [DOC https://github.com/seL4/rust-sel4].

**Resource and object model.** seL4 is a pure capability kernel: all authority is a capability
in a CSpace and every kernel operation is an invocation on one. Memory is handed out as
*Untyped* objects that user level retypes: `UntypedRetype` "creates num_objects of the requested
type. Creates num_objects capabilities to the new objects starting at node_offset in the CNode
specified by root, node_index, and node_depth" [CODE
libsel4/include/interfaces/object-api.xml, method UntypedRetype]. The kernel object types on
x86_64, read from the interface definition files, are: Untyped, TCB, CNode, IRQControl,
IRQHandler, DomainSet, and (MCS kernel only) SchedControl and SchedContext [CODE
libsel4/include/interfaces/object-api.xml]; X86 PageDirectory, PageTable, IOPageTable, Page,
ASIDControl, ASIDPool, IOPortControl, IOPort, VCPU and the EPT page-table objects [CODE
libsel4/arch_include/x86/interfaces/object-api-arch.xml]; X86 PDPT and VCPU [CODE
libsel4/sel4_arch_include/x86_64/interfaces/object-api-sel4-arch.xml]. Endpoints and
Notifications have no methods; they exist only as IPC targets. These files contain 47, 36 and 4
method declarations, **87 object invocations in total** [CODE, count of `<method id=` tags].

**The syscall surface.** The official API list has **8 syscalls on the master configuration**
(Call, ReplyRecv, Send, NBSend, Recv, Reply, Yield, NBRecv) **and 11 on the MCS configuration**
(adding NBSendRecv, NBSendWait, Wait, NBWait) [CODE libsel4/include/api/syscall.xml].
Everything else that looks like a syscall is conditional and deliberately kept out of the API
list: `VMEnter` "needs to not appear in the 'API' syscall list so that the check of 'is this a
valid syscall' can remain a simple range check" [CODE syscall.xml]; `SetTLSBase`, the debug and
benchmark entries are likewise config-gated [CODE syscall.xml]. Dispatch is one function,
`exception_t handleSyscall(syscall_t syscall)` [CODE include/api/syscall.h:32]; arguments come
from message registers and then the IPC buffer (`getSyscallArg`) [CODE include/api/syscall.h:38].
Size as measured in the clone: 80,878 lines over `src/` and `include/` (`*.c`, `*.h`, `*.S`),
which covers every architecture and configuration [CODE wc]. The verified subsets are far
smaller: "the verified 64-bit RISC-V kernel is about 10,000 SLOC (as of Apr'25)", "The verified
AArch32 version is 12,100 SLOC (13,500 SLOC with hypervisor support)", "the AArch64 version
12,600 SLOC with hypervisor support, and the verified configuration of x64 is 16,000 SLOC"; binary
size "about 66 KiB for the default RISC-V 64-bit single-core verified configuration", "141 KiB
for AArch32, 162 KiB for AArch64, and 141 KiB for x64" [DOC https://sel4.systems/About/FAQ.html].

**What exactly is verified, per architecture.** "For 64-bit Arm v8 and x86 there are
functional-correctness proofs to C code, and for 64-bit RISC-V there are functional-correctness
proofs to binary code as well as security proofs." "32-bit Arm v7 platforms presently have the
most comprehensive verification story" [DOC FAQ]. For the new OS's target, x86_64, that means
C-level functional correctness only: no binary-correctness proof and no security proof are
claimed there [INFERRED from the FAQ wording; the per-configuration proof matrix was not opened].
Multicore is not verified: "Verification of the multicore kernel is in progress for static
multikernel configurations" [DOC FAQ]. The proofs page says defects were found in "mature
unverified configurations of the kernel (e.g. multicore SMP, or x64 VT-x virtualisation
extensions)" and in "hardware assumptions, compiler assumptions, unverified boot code" [DOC
proofs.html]. The stated assumptions: "about 340 lines of ARM assembly ... For the proof, we
assume this code is correct"; the proof "leaves out about 1,200 lines of the code base" (boot);
it "abstracts from cache consistency, cache colouring and TLB ... management"; "we assume that
the CPU and MMU are the only devices that access memory directly" (DMA outside the proof); the
confidentiality proof "does not cover timing channels" [DOC
https://sel4.systems/Verification/assumptions.html].

**IPC design and measured cost.** IPC is synchronous over endpoints with badges; Notifications
are the asynchronous signal object. The project's own benchmark page (sel4bench-manifest
`760f217b`, page generated 2026-11-30) reports cycles as mean (standard deviation); fastpath
enabled; client has the FPU enabled and the server disabled; Skylake "without meltdown
mitigation" [DOC https://sel4.systems/performance.html].

| Kernel | CPU / clock | IPC call | IPC reply | Notify | IRQ invoke |
|---|---|---|---|---|---|
| default | Cortex-A9, i.MX6 Sabre, 1.0 GHz | 373 (3) | 353 (3) | 942 (12) | 733 (20) |
| default | i7-4770 Haswell, 3.4 GHz | 782 (9) | 644 (10) | 1550 (14) | 1744 (50) |
| default | i7-6700 Skylake, 3.4 GHz | 742 (22) | 597 (3) | 753 (4) | 1695 (59) |
| default | Cortex-A57, Jetson TX1, 1.9 GHz | 419 (0) | 431 (0) | 1064 (14) | 881 (4) |
| default | U54-MC, SiFive U540, 1.5 GHz | 706 (37) | 762 (110) | 1193 (5) | 995 (92) |
| MCS | Cortex-A9, i.MX6 Sabre, 1.0 GHz | 350 (16) | 389 (7) | 1323 (19) | 971 (15) |
| MCS | i7-4770 Haswell, 3.4 GHz | 793 (2) | 663 (2) | 1771 (20) | 1976 (50) |
| MCS | i7-6700 Skylake, 3.4 GHz | 767 (30) | 657 (3) | 1060 (10) | 1996 (66) |
| MCS | Cortex-A57, Jetson TX1, 1.9 GHz | 434 (0) | 450 (0) | 1134 (6) | 1026 (2) |
| MCS | U54-MC, SiFive U540, 1.5 GHz | 735 (53) | 830 (45) | 3950 (80) | 3607 (129) |

A cross-address-space call plus reply on Skylake is 1,339 cycles, about 0.39 microseconds at
3.4 GHz [INFERRED, sum of the two published figures]. The page's own framing: "While independent
performance comparisons are scarce, the few available studies corroborate our claims"; it claims
seL4 "outperforms any microkernels by a factor of 2 to 10 times on key benchmarks", and the FAQ
says "we have not seen performance data from another microkernel that are within a factor of two
of seL4's" [CLAIM, performance.html and FAQ]. These are vendor figures; I found no independent
reproduction. One honest datum on the price of temporal isolation is in the table: on the U540
the MCS kernel's Notify costs 3950 cycles against 1193 for the default kernel [DOC
performance.html].

**The proof's track record.** "no functional correctness defects in verified code since the
functional correctness proof completed in 2009", over "more than 15 years of tests, use, and
deployment" of about 10,000 lines [DOC proofs.html]. Functional correctness "implies, for free,
the absence of whole classes of common programming errors such as buffer overflows, memory
leaks" [DOC https://sel4.systems/Verification/].

**Memory model.** Untyped memory is retyped by user level into frames, page tables, CNodes,
TCBs or other kernel objects [CODE object-api.xml]; the kernel itself does not manage a heap
[INFERRED from the untyped model; the kernel-memory section of the manual was not read].

**Scheduling.** On the default kernel, fixed-priority preemptive scheduling driven by TCB
priority and MCP parameters; the MCS kernel separates a thread from its Scheduling Context, which
carries budget and period, so that time is an explicit, delegable capability [DOC
docs.sel4.systems/projects/mcs/ was not reachable; INFERRED from the MCS syscall and object
names in CODE].

**Driver model and userland.** The kernel has no drivers. Frameworks sit on top: Microkit, "a
small set of simple abstractions that ease the design and implementation of statically structured
systems on seL4", distributed as an SDK [DOC https://docs.sel4.systems/projects/microkit/], "In
active development", MCS-only; CAmkES, "component architecture for microkernel-based embedded
systems" with generated glue code, now "Eventually to be replaced by Microkit, but still
supported"; sDDF, "A verifiable seL4 device driver framework"; LionsOS; Pancake, a language with
a verified compiler for drivers [DOC https://sel4.systems/tools.html;
https://docs.sel4.systems/projects/camkes/]. Rust support is the rust-sel4 repository:
"Comprehensive support, including async, for using the Rust programming language on top of seL4
directly or in Microkit" [DOC tools.html]. Its README lists `sel4` ("Straightforward, pure-Rust
bindings to the seL4 API"), `sel4-sys` ("generated from the libsel4 headers and interface
definition files"), `sel4-config`, `sel4-platform-info`, `sel4-sync`, `sel4-logging`,
`sel4-shared-memory`, `sel4-async-*` under an "experimental" path, `sel4-root-task` (TLS,
unwinding, a global allocator), `sel4-microkit`, `sel4-capdl-initializer` and
`sel4-kernel-loader`; the crates "are not yet hosted on crates.io" [DOC
https://github.com/seL4/rust-sel4]. The repository page shows these entries under `crates/`:
`sel4` (with `sys` and `config` sub-crates), `sel4-platform-info`, `sel4-sync`, `sel4-logging`,
`sel4-shared-memory`, `experimental/sel4-async`, `sel4-root-task`, `sel4-microkit`,
`sel4-capdl-initializer`, `sel4-kernel-loader`, and an example root task; the page does not
expand the directory [DOC https://github.com/seL4/rust-sel4]. The crate names `sel4-runtime`,
`sel4-impc`, `sel4-panicking`, `sel4-alloc` and `sel4-initialize-tls`, which the assignment
asked about, appear neither on that page nor among the repositories of the seL4 organisation
shown for the search term "sel4" (page 1 of 2; `rust-sel4` is described there as "Rust support
for seL4 userspace", with `rust-root-task-demo`, `rust-microkit-demo` and
`rust-microkit-http-server-demo` as demonstrations) [DOC https://github.com/orgs/seL4/repositories?q=sel4].
Whether they exist on the second page of repositories or inside `crates/` was not checked
(section 5).

**What is proven at scale, and what was paid for.** "NIO mass-produces the ONVO L60 vehicle,
featuring their seL4-based SkyOS-M operating system." [DOC https://sel4.systems/use.html]. Also
listed: MEP's SureVoice voice control system for air-traffic and maritime controllers, Kry10's
KOS, and the DARPA HACMS demonstrations; Neutrality's Atoll hypervisor is at development stage
[DOC use.html]. The costs visible in the evidence: verification is per configuration, so the two
things a general-purpose OS needs most, SMP and (on x86_64) VT-x, are unverified; the proof is
C-level on x86_64; and the kernel provides no process, no dynamic memory management and no
drivers, so every system is a static composition built by a framework [INFERRED].

### 2.3 NOVA microhypervisor and Genode

NOVA snapshot: commit `ec4a8794da5ea6057441bd7c84781ea542f37395` (2026-10-29T14:50:45+01:00),
branch `release`, cloned 2026-11-30T14:38:51Z. The repository ships the "NOVA Microhypervisor
Interface Specification" dated October 29, 2026 [DOC doc/specification.pdf]; pages 1-16 were read.
The README: "The NOVA microhypervisor combines microkernel and hypervisor functionality and
provides an extremely small trusted computing base for user applications and virtual machines
running on top of it. The microhypervisor implements a capability-based authorization model and
provides basic mechanisms for virtualization, spatial and temporal separation, scheduling,
communication, and management of platform resources." and, in bold, "This code is experimental and
not feature complete. If it breaks, you get to keep both pieces." [CODE README.md]. Copyright
line: 2009-2011 TU Dresden, 2012-2013 Intel, 2014 FireEye, 2019-2026 BlueRock Security
[CODE inc/syscall.hpp]; GPL version 2 [CODE inc/syscall.hpp].

**Resource and object model (NOVA).** "The microhypervisor is the only component executing in
privileged host/kernel mode." "Each legacy guest operating system runs in its own virtual-machine
environment in guest mode and is therefore isolated from the other components." "Providing this
functionality outside the microhypervisor in the VMMs reduces the size of the trusted computing
base significantly for all components that do not require virtualization support." [DOC
specification.pdf, section 1]. Six kernel object types [DOC specification.pdf, section 2]:
- *Protection Domain*: "a unit of protection and spatial isolation". Each PD has one Object Space
  (its capability space) and one Host Space, and may have several Guest, DMA, PIO and MSR Spaces.
  Memory capabilities are page-granular and the virtual address is the index: `SEL_HST = HVA >>
  12`, `SEL_DMA = DVA >> 12`; a slot holds a Null Capability or a Memory Capability "that refers
  to a 4 KiB page frame in physical memory with associated access permissions". A PIO port number
  is used directly as the selector into the PIO Space.
- *Execution Context*: "an abstraction for an activity within a PD", "permanently bound to one
  CPU". Host ECs come in two kinds: "Local Threads - these may have PTs (but no SCs) bound to
  it" and "Global Threads - these may have an SC (but no PTs) bound to it". A Guest EC is a
  virtual CPU and has no UTCB.
- *Scheduling Context*: "a unit of prioritization and temporal isolation", "permanently bound to
  one CPU" and "permanently bound to the EC for which it was created". "Donation allows another
  EC to consume the budget of the SC for the duration of the donation." Its state is the bound
  EC, a Class Of Service, a Priority ("numerically higher priorities always preempt numerically
  lower priorities") and a Budget ("time after which the SC can be preempted by an SC with the
  same priority").
- *Portal*: "a dedicated entry point into the PD for which the portal was created", permanently
  bound to its EC; holds the bound EC, a Message Transfer Descriptor, an entry instruction
  pointer and a portal identifier.
- *Semaphore*: "a means to synchronize execution and interrupt delivery by selectively blocking
  and unblocking Execution Contexts (ECs)".
- *Device Context*: "management information for a hardware device": PCI topology, "Reference to
  the component that performs DMA translation for the device, such as IOMMU or SMMU", and the
  MSI-translation component (IOMMU or GITS).
The specification also uses an explicit information-flow notation per parameter: "~ ... The
microhypervisor cannot ensure that the value does not leak information across protection domain
boundaries" against "* ... The microhypervisor ensures that the value does not leak information"
[DOC specification.pdf, Notation].

**Capability and rights model.** Capabilities are selectors into the PD's object space; access to
every object type is controlled by a capability of that type (`CAP_PD`, `CAP_EC`, `CAP_SC`,
`CAP_PT`, `CAP_SM`, `CAP_DC`), and memory, DMA, PIO and MSR access are themselves capabilities in
per-PD spaces [DOC specification.pdf, sections 2 and 4.1]. Memory is delegated by mapping a page
capability into another PD's space through `ctrl_pd` (`src`/`dst` selectors, order, permission
mask) [CODE inc/syscall.hpp, struct Sys_ctrl_pd]. Interrupts are bound with `assign_int` (SM, DC,
vector, CPU, MSI address/data) and devices with `assign_dev` (DC, old and new DMA space)
[CODE inc/syscall.hpp].

**IPC design.** Sixteen hypercalls, read from the syscall interface and matching the
specification's table of contents: `ipc_call`, `ipc_reply`; `create_pd`, `create_ec`, `create_sc`,
`create_pt`, `create_sm`, `create_dc`; `ctrl_pd`, `ctrl_ec`, `ctrl_sc`, `ctrl_pt`, `ctrl_sm`,
`ctrl_hw`; `assign_dev`, `assign_int` [CODE inc/syscall.hpp; DOC specification.pdf, chapters 5.2
to 5.5]. IPC is synchronous through portals: a local EC (an entrypoint) runs only when called; a
global EC has time but cannot be called. Source size as measured: 43,092 lines over `src/` and
`inc/` (`*.cpp`, `*.hpp`, `*.S`) for both architectures, of which 26,252 remain when the aarch64
tree is excluded [CODE wc]. No measured NOVA IPC cost was obtained (section 5).

**How Genode maps onto NOVA.** "Both NOVA and Genode use the term 'capability'. However, the term
does not have the same meaning in both contexts." "A Genode signal context capability corresponds
to a NOVA semaphore, all other Genode capabilities correspond to NOVA portals." Delegation is
"passing its corresponding portal or semaphore selector as IDC argument". "A global EC can be
equipped with CPU time by associating it with an SC. It can perform IDC calls but it cannot
receive IDC calls." "A regular Genode thread is a global EC. A Genode entrypoint is a local EC."
and "the scheduling parameters (SC) are passed along IDC call chains" [DOC Genode Foundations
26.05, "Execution on the NOVA microhypervisor (base-nova)"]. "NOVA represents each interrupt as
a semaphore created by the kernel." Limitations listed there: "NOVA does not support the
destruction of kernel objects. I.e., PDs and ECs can be created but not destroyed." "The kernel
memory pool has a fixed size, which cannot be changed at runtime." Originally "synchronous
inter-component communication via IDC calls is possible only between ECs that both reside on the
same CPU"; Genode added inter-CPU calls with a temporary EC and SC on the target CPU [DOC
base-nova page].

**Genode's own design.** Processes form a recursive tree: "child processes are created out of
the resources of their respective parents"; "The parent-child interface is the same at each
hierarchy level"; "each parent in Genode's process tree trades resources among its children".
"Genode does not rely on globally visible names or IDs", avoiding "file names, process IDs,
thread IDs, device nodes, or port numbers". The trusted computing base is per application, with
a signing application given as an example "of less than 50,000 LOC" [DOC
https://genode.org/documentation/general-overview/index]. Resource trading, the mechanism that
makes the recursion accountable [DOC Genode Foundations 26.05, "Resource trading"]: "Each PD
session corresponds to a bank account." "Transfers are permitted only between a PD session and
its reference PD session." "Genode solves this problem by letting clients pay for server-side
allocations." The session quota "is returned to the client when the session is closed"; a client
can "upgrad[e] the session quota of an existing session"; a server that keeps resources is a
policy matter for its parent ("punishing the server (e.g., killing the component)").

**Driver model and fault isolation.** "A device driver translates a device interface to a Genode
session interface." It reaches hardware "via sessions to the low-level core services IO_MEM,
IO_PORT, and IRQ". "A device driver should not attempt to multiplex a hardware device." "A device
driver should be largely void of built-in policy." On DMA: "A malicious driver could misuse the
device to read and manipulate all parts of the physical memory, including the kernel." "When
executed on the NOVA kernel, Genode subjects all DMA transactions to the IOMMU, if present."
"Direct memory access (DMA) of devices looks like the Achilles heel of component-based operating
systems." and "In practice most driver-related problems stem from issues like memory leaks,
synchronization problems, deadlocks" [DOC Genode Foundations 26.05, "Device drivers"]. Linux
drivers are reused by running them inside a VM: "the guest OS may be used as a runtime that
executes the device driver", which "bears the risk of subverting the isolation between
components" [DOC same page]; "baby Tux" denotes an original Linux driver running in a
device-driver environment [DOC general overview].

**Status 2026, and what it says about capability kernels for general-purpose use.** "Sculpt OS
26.10 uses Genode's custom microkernel by default", the first version "based on Genode's custom
microkernel instead of relying on a 3rd-party kernel", which "solves long-standing deficiencies
concerning CPU scheduling and kernel-memory management"; it offers "VirtualBox 7 instead of
version 6", bumps "all Linux-based driver" components "from kernel 6.12 to 6.18", completes the
transition from XML to the HID format, makes the USB host controller "startable, removable,
and re-startable", and ships images "for PC hardware, the PinePhone, and the MNT Reform laptop"
(released 30 Oct 2026, after 26.04 on 30 Apr 2026) [DOC https://genode.org/news/sculpt-os-release-26.10;
https://genode.org/]. In other words, the most complete general-purpose system built on a
capability microkernel moved off NOVA because of scheduling and kernel-memory management
[INFERRED from the quoted release note].

**What is proven at scale, and what was paid for.** Proven: a production desktop OS (Sculpt) on
PC, phone and laptop hardware with per-device driver isolation, Linux drivers in VMs and IOMMU-
constrained DMA [DOC]. Paid for: kernel objects that cannot be destroyed and a fixed kernel
memory pool (NOVA) [DOC]; single-CPU IPC in the original design [DOC]; and, per Genode's own
release note, scheduling and kernel-memory management that were deficient [DOC]. NOVA's
"extremely small TCB" is about 26k lines on x86_64 by my count, not a verified 10k-line kernel
[CODE; INFERRED comparison with seL4's figures].

### 2.4 QNX Neutrino

Evidence quality warning: the official QNX System Architecture guide could not be reached in
this session (the documentation site is script-rendered; guessed chapter URLs returned 404 or an
index page; the product URL `www.qnx.com/content/qnx/en/products/neutrino-rtos.html` redirected
to `blackberry.qnx.com` and then to `qnx.software`), and the search backend was rate-limited.
The verified statements below come from QNX's home page and from Wikipedia; the design
description in the second half is from my memory of QNX's public documentation and is tagged
[MEMORY, unverified]. Treat that half as a map for what to read, not as evidence.

**Verified status.** "QNX®, a division of BlackBerry Limited, provides the trusted foundation
that software-defined and physical AI systems depend on" [DOC https://qnx.software/]. "275+"
"Million vehicles" and "30,000 non-commercial QNX Everywhere licenses" [DOC qnx.software]. Per
Wikipedia (page last edited 22 November 2026) [CLAIM https://en.wikipedia.org/wiki/QNX]: the
kernel "contains only CPU scheduling, interprocess communication, interrupt redirection and
timers."; "There are no device drivers in the kernel."; "QNX interprocess communication consists
of sending a message from one process to another and waiting for a reply."; "Message handling is
prioritized by thread priority". Certifications listed there: "Automotive
Safety Integrity Level D, the most onerous safety level defined by ISO 26262"; "Systematic
Capability level C and Safety Integrity Level 3 defined by IEC 61508."; "Class C of IEC 62304";
"ISO/SAE 21434:2021". Licence: "Proprietary"; "In January 2024, BlackBerry introduced QNX
Everywhere"; "On January 6, 2025, QNX made its software development platform available for
non-commercial use."; "In December 2023, QNX released QNX SDP 8.0 which is powered by a next
generation microkernel"; SDP 8.0.5 on 25 June 2026. History: "On April 9, 2010, Research In
Motion ... announced they would acquire QNX Software Systems from Harman International
Industries." and "On the same day, QNX source code access was restricted from the public and
hobbyists." [CLAIM Wikipedia].

**Resource and object model [MEMORY, unverified].** The kernel exports few primitives: threads,
processes (an address space plus a channel namespace), channels, connections, pulses, events,
interrupt hooks, clocks and the adaptive-partitioning scheduler. There is no kernel I/O object
table: a "file descriptor" is a connection ID that the process manager and resource managers give
POSIX meaning to in user space.

**IPC design [MEMORY, unverified].** Message passing is the only inter-process mechanism. A
server creates a channel with `ChannelCreate`; a client attaches to it with `ConnectAttach` and
gets a connection ID; `MsgSend` copies the request directly from the sender's address space into
the receiver's and blocks; the server blocks in `MsgReceive`, does its work and calls
`MsgReply`, which copies the reply back and unblocks the client. There is no kernel buffering:
the copy happens at the rendezvous, so a server that never receives applies back-pressure to its
clients for free. Messages are queued on the channel in order of the sending thread's priority,
and a server thread inherits the priority of the message it is handling, which is what makes
priority inheritance a property of the IPC rather than of a lock library. Pulses are a tiny
fixed-size message type that is queued ahead of ordinary messages and ordered by priority; they
are the asynchronous notification used for timers, signals and interrupt completion. Events
(`SIGEV_*`) are the general delivery mechanism by which an interrupt service routine or the
kernel tells a thread to do something: raise a signal, send a pulse, unblock a syscall, or
return from `InterruptWait`. An ISR runs in the address space of the process that registered it
and returns an event rather than doing work. Adaptive partitioning gives groups of threads a
guaranteed share of CPU while letting them use idle time.

**Capability and rights model [MEMORY, unverified].** None in the capability-system sense: a
connection is a name resolved through a global path namespace, and access control is by user ID
and the rules of the resource manager. The security boundary is the process plus the file-
permission model, not an unforgeable reference.

**Driver model and fault isolation [MEMORY, unverified].** Every driver is a user process that
registers a path prefix through the resource-manager library (`resmgr_attach`) and serves
`io_*` messages through a dispatch loop; a generic `iofunc` layer supplies POSIX semantics for
common messages. Because a blocked client is blocked in `MsgSend`, a crashed driver leaves
clients blocked until the name is re-registered or their connection is unblocked, which is why
the model is coupled with a restart and reconnect discipline in the higher frameworks. QNX
Hypervisor and the Advanced Virtualization Framework run guest operating systems beside the
host for legacy software [INFERRED from product names on the documentation index seen].

**Scheduling [MEMORY, unverified].** Fixed-priority preemptive with priority inheritance through
message handling, plus adaptive partitioning for CPU guarantees. This priority-ordered IPC is
the property that matters for a UI-first OS: the priority of the work follows the priority of the
request [INFERRED].

**Measured latency.** None verified. QNX's marketing has long published microsecond-level
context-switch and interrupt-latency figures, but I obtained no primary number with hardware and
methodology, so none is reported here (section 5).

**Why it is used in safety-critical systems [INFERRED from the verified certification list].**
Three properties, each visible in the verified quotes: a kernel small enough to certify ("only
CPU scheduling, interprocess communication, interrupt redirection and timers"), with drivers out
of the kernel; a deterministic communication model where priority is preserved end to end; and
the commercial certification artefacts (ISO 26262 ASIL D, IEC 61508, IEC 62304 Class C). The cost
of that route is the licence: proprietary, source restricted since 2010, non-commercial use only
since 2025 [CLAIM Wikipedia].

**What this reference is worth to a greenfield project.** QNX is the existence proof that a
message-passing microkernel with user-space drivers can carry certified, high-volume embedded
products for decades (275 million vehicles per the vendor [DOC]). It is not a reference for a
capability design, and it is not a reference for source availability.

### 2.5 Linux io_uring and Windows I/O completion ports

**io_uring's queue model.** Two ring buffers, a submission queue (SQ) and a completion queue
(CQ), are shared between kernel and user space; the submission entries "are kept in an array
that's mapped into both user and kernel space", separate from the ring because operations "may
well complete in an order" different from submission. The application writes entries, advances
the tail, and calls `io_uring_enter` with "the number of entries in the ring that the kernel
should submit at this time"; "Completion events will find their way into the completion queue as
operations are executed", so completions are consumed without a syscall. Registered files
(`IORING_REGISTER_FILES`) and registered buffers (`IORING_OP_READ_FIXED`, `WRITE_FIXED`) keep
state mapped across operations, at the price that buffer registration "is essentially locking
memory into RAM". With `SQPOLL` a kernel thread "will occasionally poll the submission queue and
automatically submit any requests found there", so "I/O will happen with no further system
calls" until one second of idleness, after which `IORING_SQ_NEED_WAKEUP` is set [DOC
https://lwn.net/Articles/776703/, 15 January 2019]. The original article records that the author
had claimed large efficiency gains "but no benchmark results have been included yet", and a
commenter's warning that moving complex interfaces onto a ring does not remove "security holes
because the interface has too many edges to test exhaustively" [DOC LWN].

**Measured costs (independent preprints; different hardware and workloads, so not comparable
with each other).**
- Oracle Database in production (arXiv:2609.22781, submitted 19 September 2026, 21 pages,
  preprint): with io_uring for asynchronous batched I/O while keeping pread/pwrite for
  synchronous I/O, TPC-C throughput matched the baseline while "reducing server CPU utilization
  by 1.2 percentage points"; TPC-H "CPU per query drops by 8.5% (geometric mean)"; the write
  path in isolation shows "29% lower CPU per write and 34% higher throughput"; synchronous reads
  "show no improvement and even increased CPU usage for very large I/O sizes" [PAPER
  https://arxiv.org/abs/2609.22781]. Hardware details are in the paper body, which was not
  read. No independent reproduction known.
- Database systems study (arXiv:2512.04859, submitted 4 December 2025, revised July 2026,
  preprint): "naively replacing traditional I/O interfaces with io_uring does not necessarily
  yield performance benefits"; following their guidelines gave "a performance improvement of 14%"
  in a PostgreSQL case study [PAPER https://arxiv.org/abs/2512.04859].
- Adoption study (arXiv:2411.16254, 25 November 2024, preprint, German Aerospace Center and LMU):
  "Despite the significant performance potential the adoption of modern async I/O APIs in I/O
  heavy applications is low"; libuv, Seastar and Tokio "have only limited experimental support";
  "widely used libraries, such as libc and libc++, do not support novel I/O APIs such as io_uring
  at all"; "the majority of large, commercial DBMSs still rely on blocking I/O APIs". Their
  microbenchmark (1M 4 KiB sequential reads, direct I/O, SQ and I/O polling) ran on a Ryzen 3900X
  with a Samsung 990 Pro under Linux 6.8; the numeric results are in figures that were not
  extracted [PAPER https://arxiv.org/html/2411.16254v1].
- No paper was opened that gives a clean "syscall cost versus io_uring" number in cycles; see
  section 5.

**Security track record.** Docker's default seccomp profile blocks `io_uring_enter`,
`io_uring_register` and `io_uring_setup`, each annotated "Blocked due to security
vulnerabilities that can be exploited to break out of containers.", referencing moby/moby#46762;
the profile as a whole "disables around 44 system calls out of 300+" [DOC
https://docs.docker.com/engine/security/seccomp/]. The change is moby/moby pull request 46762,
"seccomp: block io_uring_* syscalls in default profile", merged 2 November 2023 with milestone
25.0.0. Its description says "Security experts generally believe io_uring to be unsafe." and
states that Google ChromeOS, Android and all Google production servers disable io_uring, citing a
Google security blog post of June 2023 and a Black Hat US 2023 presentation on io_uring exploits;
it also notes the syscalls had been allowed earlier in moby/moby#39415 [CLAIM
https://github.com/moby/moby/pull/46762, a statement in a pull request; the cited blog post was
not opened]. Search-index summaries (no page opened) add that containerd's `RuntimeDefault`
profile blocks the same calls [CLAIM, moby issue 47532 and a Hacker News thread]; the
syscall-filter argument is that operations issued through shared rings bypass per-syscall seccomp
allowlists and are invisible to syscall-based monitoring, with documented abuse for malware
evasion (Sysdig) and a container-hardening recommendation to block it (Datadog) [CLAIM];
CVE-2025-40364 is named as an example [CLAIM]. No CVE count was verified.
The design-level lesson does not depend on the exact CVE count: a submission ring is a *batching
channel around the syscall audit point*, and it grew to cover files, sockets and other
subsystems, so its attack surface is the union of all of them [INFERRED].

**Windows IOCP's model.** "When an asynchronous I/O operation on one of these file handles
completes, an I/O completion packet is queued in first-in-first-out (FIFO) order to the
associated I/O completion port", though "while the packets are queued in FIFO order they may be
dequeued in a different order". Threads blocked on a port are released in LIFO order and take the
oldest packet. The "concurrency value" "limits the number of runnable threads associated with
the completion port"; "The best overall maximum value to pick for the concurrency value is the
number of CPUs on the computer". `PostQueuedCompletionStatus` lets a process enqueue its own
packets, so the port doubles as an event queue. The port "is associated with the process that
created it and is not sharable between processes", and a thread is associated with at most one
port [DOC https://learn.microsoft.com/en-us/windows/win32/fileio/i-o-completion-ports,
document date 2025-07-18]. Overlapped I/O is started by passing an `OVERLAPPED` structure to
`ReadFile`, `WSARecv`, `DeviceIoControl` and the like [DOC same].

**The design difference that matters.** io_uring puts the *submission* path in shared memory, so
submission costs no syscall and the kernel learns of new work by polling a ring; IOCP keeps
submission as an ordinary system call and puts only *completion* into a kernel-managed queue tied
to a thread pool with a runnable-thread cap. io_uring is therefore faster at high rates and
harder to mediate; IOCP is slower per submission and trivially auditable per operation
[INFERRED]. IOCP's concurrency value also encodes a scheduling decision (how many callbacks may
run at once) that io_uring leaves to the application.

**What is proven at scale, and what was paid for.** io_uring is proven at production scale for
batched asynchronous storage I/O [PAPER arXiv:2609.22781]. It was paid for in security
credibility: the default container profile of the most widely used container engine denies it
[DOC Docker]. IOCP has carried Windows servers for three decades and is still the recommended
primitive for "hundreds/thousands of concurrent connections" [DOC Microsoft Learn].

### 2.6 MINIX 3 and the driver-reliability measurements

**MINIX 3's design, as far as verified.** "MINIX 3 is a free, open-source, operating system
designed to be highly reliable, flexible, and secure." "It is based on a tiny microkernel running
in kernel mode with the rest of the operating system running as a number of isolated, protected,
processes in user mode." "It runs on x86 and ARM CPUs, is compatible with NetBSD, and runs
thousands of NetBSD packages." The download link points at release notes "releasenotes-3.3.0";
the home page shows no dates [DOC https://www.minix3.org/]. The reincarnation-server mechanism
and the fault-injection experiments could not be checked against the papers this session
(section 5); the description that follows is from memory and is tagged.

**Mechanism [MEMORY, unverified].** Every server and driver is a separate user process with
limited privileges. A *reincarnation server* keeps a table of system services, pings them with
heartbeat messages, and when a driver crashes or fails to answer within its interval it kills and
restarts it from a clean copy, re-publishes its endpoint so clients' message targets stay valid,
and lets the restarted driver recover state through an upcall to the device manager or file
system. Drivers are declared restartable or not; a driver that fails repeatedly inside a time
window is left for dead instead of restarting forever. A blocked client is detected and unblocked
by the reincarnation server so that it does not wait forever on a dead driver.

**What its authors measured [MEMORY, unverified; no primary page opened].** The commonly cited
figure is that the large majority (on the order of 97 percent) of faults injected into device
drivers had no user-visible effect because the driver was restarted; the canonical papers are
Herder, Bos, Gras, Homburg and Tanenbaum, "MINIX 3: A Highly Reliable, Self-Repairing Operating
System" (ACM SIGOPS Operating Systems Review, 2007) and Herder's 2007 thesis on robustness and
fault tolerance in MINIX 3. A search assistant repeated the 97 percent figure but with a garbled
citation, so it is reported here as recollection only. One further data point from memory, also
unverified: Intel's management engine ran MINIX 3 as the basis of its "NSM" applications processor.

**The driver-reliability measurements.**
- Chou, Yang, Chelf, Hallem and Engler, "An empirical study of operating system errors" (SOSP
  2001, DOI 10.1145/502059.502042; not opened). Finding, as cited by a 2026 preprint: "Chou et
  al. analyzed Linux kernel snapshots and found that driver error rates are three to seven times
  higher than other kernel components" [PAPER https://arxiv.org/html/2608.20643v1, citing]; a
  search index returned the same paper's sentence as "We found that device drivers have error
  rates up to three to seven times higher than the rest of the kernel", for Linux and OpenBSD
  studied with a static compiler-based checker [CLAIM, search index]. Method: static analysis of
  specific error patterns, which counts *potential* errors of the checked classes, not field
  failures.
- Ostrand and Weyuker, "The Distribution of Faults in a Large Legacy Software System" (1992) and
  Ostrand and Weyuker, "The Distribution of Faults in a Large Industrial Software System"
  (ISSTA 2002). Only bibliographic data was obtained, from a search index: the 2002 paper covers
  13 releases of an AT&T inventory system; fault densities "in the range of 2 to 75 bugs in every
  1000 lines" are attributed to this line of work, with device drivers named as high-density
  components [CLAIM, search index]. The driver-specific percentages the assignment refers to were
  not obtained; these papers are about fault concentration in a small share of modules, and the
  widely repeated form ("most faults in a few percent of the files") was not verified here.
- Modern data, Zuo, Li and Jiang (Tianjin University), "Toward Understanding Operating System
  Defects", arXiv:2608.20643, 21 August 2026 [PAPER preprint]. 1,500 defects, 500 each from
  Android, Linux (Ubuntu and Launchpad) and HarmonyOS (Gitee), collected 2023.04 to 2025.12 from
  initial pools of 1,750, 32,249 and 712, labelled by hand on five dimensions. Layer
  distribution: for HarmonyOS "the Kernel Layer has the largest share at 71.80%", for Linux "the
  Application Layer contains more than half of all defects, reaching 54.20%", for Android the
  top layer is System Service at 38.80%. It cites Rastogi et al. for the finding that "drivers
  remain the most regression-prone subsystem in the Linux kernel". It reports no driver-versus-
  core breakdown of its own and does not mention Rust. A separate search-index item reports that
  44.0% of the concurrency bugs in one ICSE 2026 study reside in drivers [CLAIM].
- Reading of the evidence [INFERRED]: the 2001 result is about error *density* found by static
  analysis of C code; the 2026 study shows that in a full open-source OS distribution most
  reported defects sit above the kernel. Both can be true: drivers are the worst part of the
  kernel, and the kernel is not where most defects of a platform are. The 2026 paper's HarmonyOS
  figure (71.80% kernel layer) is a reminder that a young kernel has a very different defect
  profile from a 30-year-old one.

**What MINIX 3 is worth as a reference.** The idea that survives is policy-free fault
containment: a driver in its own address space, plus one supervisor that restarts it, converts a
class of kernel panics into a service interruption. The price, documented in later L4 and seL4
work on drivers, is that IPC per interrupt and per DMA descriptor has to be cheap enough that the
isolation is affordable at device rates [INFERRED]. MINIX 3 itself never became a general-purpose
system (its userland is NetBSD's), and its production legacy is the management-engine use, not a
desktop.

### 2.7 The L4 family's performance and minimality results; verified-kernel virtualisation

Evidence quality warning: none of the primary papers could be opened this session (ACM DL
returns 403; PDFs are rejected by WebFetch; the Semantic Scholar API returns 403). The
bibliographic facts below come from a search index, the numbers are seL4's own current figures
(seL4 is the L4 descendant and the only member with maintained published benchmarks), and the
historical numbers are recollection, tagged.

**Primary sources located but not opened.** Liedtke, "On µ-Kernel Construction", SOSP 1995,
DOI 10.1145/224056.224075. Haertig, Hohmuth, Liedtke, Schoenberg and Wolter, "The Performance of
µ-Kernel-Based Systems", SOSP 1997 (PDF at pdos.csail.mit.edu/6.828/2026/readings/
microkernel.pdf). Liedtke, "µ-Kernels Must And Can Be Small", 1996 (PDF at os.itec.kit.edu).
Elphinstone and Heiser, "From L3 to seL4: What Have We Learnt in 20 Years of L4 Microkernels?",
SOSP 2013 (PDF at sigops.org). [CLAIM, search index]

**Minimality evidence that was verified.**
- Sizes measured in the clones: seL4 kernel 80,878 lines over all architectures and
  configurations [CODE wc]; NOVA 43,092 lines for both architectures, 26,252 without aarch64
  [CODE wc]. Zircon's kernel size was not measured (blobless partial clone).
- Sizes from official pages: seL4's verified configurations are 10,000 SLOC (RISC-V 64) to
  16,000 SLOC (x64), binaries 66 KiB to 162 KiB [DOC https://sel4.systems/About/FAQ.html];
  "a typical microkernel of the L4 family is implemented in less than 20,000 lines of code" [DOC
  https://genode.org/documentation/general-overview/index]; Genode gives a signing application a
  TCB "of less than 50,000 LOC" [DOC same].
- Interface sizes: seL4 has 8 or 11 syscalls plus 87 invocations [CODE syscall.xml, object
  API files]; NOVA has 16 hypercalls and six object types [CODE inc/syscall.hpp; DOC
  specification.pdf]; Zircon has 176 stable syscalls and about 31 object types [CODE].
- What the small kernels leave out, and what that costs their users: no process abstraction, no
  dynamic memory management in the kernel (NOVA objects cannot be destroyed and the kernel
  memory pool is fixed [DOC base-nova page]), no drivers, no file systems; systems are static
  compositions [DOC tools.html; INFERRED].

**Performance results that were verified (seL4, the L4 descendant).** Cross-address-space IPC
call 742 cycles and reply 597 cycles on an i7-6700 at 3.4 GHz (round trip 1,339 cycles, about
0.39 microseconds), Notify 753 cycles, user-level IRQ invoke 1,695 cycles, fastpath build,
sel4bench, vendor-published, no independent reproduction found [DOC
https://sel4.systems/performance.html; table in section 2.2]. The project's stated design goal
was proof "without sacrificing more than 10% in performance compared to the fastest kernels at
the time", and it claims seL4 "outperforms any microkernels by a factor of 2 to 10 times on key
benchmarks" [CLAIM, performance.html]. On the significance of IPC cost the page says the
overheads "are on the order of normal function calls in monolithic systems" [DOC
performance.html], and "While independent performance comparisons are scarce, the few available
studies corroborate our claims" [DOC performance.html].

**The historical results, from memory [MEMORY, unverified].** Liedtke's 1995 argument was that
the poor reputation of first-generation µ-kernels (Mach) was a consequence of design, not of the
kernel/user boundary: by reducing the kernel to threads, address spaces and IPC, and by
implementing IPC as a short register-optimised path that avoided touching the cache, an IPC went
from tens of microseconds to about one or two on the hardware of the day, and his kernel was a
few thousand lines of assembly. His 1997 paper with Haertig and colleagues measured L4Linux, a
Linux server running on L4, at within a few percent of native Linux on the same hardware, which
was the evidence that a µ-kernel-based system need not be slow. His 1996 paper "µ-Kernels must
and can be small" argued that each feature moved into the kernel multiplies the attack surface
and the verification effort. None of those numbers should be used without opening the papers.

**The "a slow syscall is not the problem" argument, as it applies here [INFERRED].** The
verified seL4 numbers give the scale: a full cross-address-space RPC costs about 1,300 cycles on
a 2015 desktop CPU, and a signal about 750 [DOC performance.html]. That is roughly the cost of a
cache-miss-dominated function call chain. If the primitive is that cheap, total system
performance is governed by *how many* crossings a design needs per operation, by how much data is
copied, and by scheduling and cache effects, not by the unit cost of the boundary. This is why
Zircon's buffered, asynchronous channels and Linux's io_uring rings exist: they change the number
of crossings, not the cost of one. The corollary for a greenfield kernel is that optimising the
syscall entry is not where the wins are; keeping the fast paths of the few hot primitives
(send, wait, signal, completion) short and cache-friendly is.

**Verified-kernel performance as a hypervisor (seL4 versus Linux/KVM).** Not verified. No
head-to-head benchmark with hardware and methodology was found; a search returned only a 2022
position paper (arXiv:2210.04328, "seL4 Microkernel for virtualization use-cases") and generic
Xen/KVM comparisons. Moreover seL4's x64 VT-x configuration is explicitly listed among the
"unverified configurations" in which defects were found [DOC proofs.html], so "verified
hypervisor" is not a claim that holds on x86_64 today [INFERRED from the proofs page].

**What the L4 tradition proves, and what it does not.** Proven: a kernel with 8 to 11 syscalls
can deliver IPC at a few hundred cycles and has been formally verified for fifteen years on
selected configurations, and it is shipped in a production vehicle [DOC proofs.html, use.html].
Not proven: that such a kernel is a base for a general-purpose system with dynamic processes,
SMP scheduling, hot-pluggable drivers and a GUI. The systems that tried (Genode on NOVA) report
having had to fix scheduling and kernel memory management by writing their own kernel [DOC
genode.org news]. The cost side that is documented: temporal isolation (MCS) raised a signal on
the SiFive U540 from 1,193 to 3,950 cycles [DOC performance.html].

### 2.8 Compositing and frame-pacing precedents (Flatland, SurfaceFlinger, Core Animation, Wayland)

**Fuchsia: Flatland and Scenic** [CODE docs/concepts/ui/scenic/flatland/index.md at commit
c44e0552; published as fuchsia.dev's Flatland documentation]. "Flatland is Scenic's 2D
composition API. Flatland offers functionality for Fuchsia's graphics clients to construct their
scene graph and submit to Scenic. Scenic then composes these into a united scene graph that is
presented on the display." Its four stated properties: "2D API for composition of buffer content",
"Retained mode", "Global scene graph, content distributed between components", "Focus on
efficiency and control". Why it replaced the 3D API: "Fuchsia's current customers are
fundamentally 2D products. This led to a mismatch between Scenic's 3D scene representation and
the 2D representation experienced by the user. Fuchsia decided that Gfx API is no longer suitable
for the demands being placed on Scenic, both from a product standpoint and from a performance
standpoint." [CODE flatland/index.md]. Design: "Flatland clients create content with rectangular
layers that are positioned in X/Y. They submit their contents with the goal of reaching the
display in a future vsync. Each Flatland client's content is submitted to Scenic independently."
"Scenic may pass these graphical layers directly to the display. If not, Scenic may use Vulkan to
render this graphical content to a single layer that is submitted to the display." Stated
decisions: "Flatland API usage is structured as commands that are enqueued on the server,
followed by a commit call (Present()). As a departure from GFX, it does not offer a command union
pattern or client-side enqueueing."; "Flatland is stateful. Clients can make incremental changes
to their scene graph between Present() calls."; "Flatland aims to delegate composition work to
Video Display Controller (VDC) hardware where possible. Doing this lowers Scenic's GPU usage and
makes HW available to the rest of the system."; "Flatland aims to offer deterministic CPU cost to
the clients. There is one deadline-scheduled render thread. Each Flatland session runs on their
own dispatchers, which prevents them from affecting each other's submissions."; "Image
allocations are enforced to be done through Scenic's Allocator protocol ... No copies are made
when transferring Image resources." A client reaching the display requires attaching to the
global View Tree: "Connecting to Flatland protocol does not mean the submitted content can reach
display." Protocols: Flatland (scene), ViewBoundProtocols (input), ParentViewportWatcher and
ChildViewWatcher (geometry and view handshake in both directions) [CODE flatland/index.md]. What
it gets right [INFERRED]: a retained scene owned by the compositor, so a client that has nothing
to change costs nothing; overlay-first composition, which removes the GPU from the steady-state
path; per-session dispatchers and a single render deadline, which bounds the cost of one
misbehaving client; and buffer collection through an allocator with zero copies. Cost: the
command stream is server-enqueued over FIDL, one call per command.

**Android: SurfaceFlinger, BufferQueue and the transaction pipeline** [DOC
https://source.android.com/docs/core/graphics/architecture;
https://source.android.com/docs/core/graphics/surfaceflinger-windowmanager;
https://source.android.com/docs/core/graphics/arch-bq-gralloc]. "SurfaceFlinger accepts buffers
of data from multiple sources, composites them, and sends them to the display." "The Hardware
Composer HAL (HWC) determines the most efficient way to composite buffers with the available
hardware." A BufferQueue "connects something that generates buffers of graphical data" to a
consumer; buffer count and size are "determined jointly by the producer and the consumer", which
"allocates buffers as it needs them"; the producer calls `dequeueBuffer()` and `queueBuffer()`,
the consumer `acquireBuffer()` and `releaseBuffer()` [DOC architecture; arch-bq-gralloc]. Frame
latching: "Though apps can submit buffers at any time, SurfaceFlinger only wakes up to accept
buffers between display refreshes"; "When SurfaceFlinger receives the VSync signal, it walks
through its list of layers looking for new buffers."; "If it finds a new buffer, SurfaceFlinger
acquires the buffer; if not, it continues to use the previously acquired buffer."; "SurfaceFlinger
must always display something, so it hangs on to one buffer." Transactions: "A layer is a
combination of a surface, which contains the BufferQueue, and a SurfaceControl instance";
`ASurfaceControl` "combines a surface and a SurfaceControl instance into one transaction package
that SurfaceFlinger receives"; `ASurfaceTransaction` lets the client "edit a layer's descriptive
properties, such as geometry". Feedback: callbacks pass "ASurfaceTransactionStats containing
information, such as latch time, acquire times". Power: "Many hardware overlays don't support
rotation (and even if they do, it costs processing power); the solution is to transform the
buffer" (pre-rotation) [DOC surfaceflinger-windowmanager]. What it gets right [INFERRED]: the
compositor is a vsync-latched state machine that only wakes between refreshes and re-uses the
last frame for free; updates are *transactions* (buffer plus geometry) so a frame is atomic; the
hardware composer decides per frame what to overlay; and the system reports latch and acquire
times back, which is the data a frame pacer needs. Not verified here: the classic three-buffer
default, the vsync phase offsets for app and SurfaceFlinger, and the frame-timeline jank
taxonomy (those pages returned 404; section 5).

**Wayland** [DOC http://wayland.freedesktop.org/docs/book/Protocol.html]. "The Wayland protocol
is an asynchronous object oriented protocol. All requests are method invocations on some
object."; "A message sent by a client to the server is called request. A message from the server
to a client is called event."; "State is broadcast on connect, events are sent out when state
changes. Clients must listen for these changes and cache the state."; "There is no need (or
mechanism) to query server state."; "Each object has a unique ID. The IDs are allocated by the
entity creating the object (either client or server)." Surfaces: "Clients don't know the global
position of their surfaces, and cannot access other clients' surfaces."; "Once the client has
finished writing pixels, it 'commits' the buffer; this permits the compositor to access the
buffer and read the pixels." Input: "Pointer events are delivered in surface-local coordinates.";
"The compositor maintains an implicit grab when a button is pressed." What it gets right
[INFERRED]: a minimal, push-only protocol with no global coordinates, so the compositor has full
freedom over placement and composition, and clients render everything themselves into shared
buffers. What it leaves out: frame pacing and presentation timing are not in the core protocol
described on that page, so latency and smoothness depend entirely on each compositor, and a
client's commit waits for the compositor's next repaint (a one-frame latch by default)
[INFERRED]. The security section of that documentation is still a stub ("mostly about access to
underlying buffers") [DOC].

**Apple's Core Animation render server [partly verified].** Apple's developer documentation
page did not render for WebFetch. Notes taken from Apple's WWDC 2014 session 419 ("Advanced
Graphics and Animations for iOS Apps") state: "Once the animation is committed, we give it to
the render server that will render each frame appropriately (without the need for inter-process
[communication per frame])." [CLAIM https://wwdcnotes.com/documentation/wwdc14-419-advanced-graphics-and-animations-for-ios-apps,
third-party notes]. From memory, unverified: the client builds a retained layer tree; at the end
of each run-loop pass an implicit transaction commits a serialised copy of the changed layer
state to an out-of-process render server (`backboardd` on iOS, `WindowServer` on macOS); the
server decodes images, rasterises and composites, and runs animations itself so that they stay
smooth while the client thread is busy. `CADisplayLink` is the vsync-locked timer. What this gets
right, if the description is right [INFERRED]: animations driven by the compositor's clock rather
than by client callbacks, which decouples visual smoothness from application responsiveness, and
a commit that is one inter-process message rather than one per frame.

**Comparison for a UI-first OS [INFERRED from the above].**

| Property | Flatland | SurfaceFlinger | Wayland | Core Animation (memory) |
|---|---|---|---|---|
| Scene ownership | retained, server-side | per-layer state, transactional updates | immediate-mode buffers, compositor keeps state | retained layer tree, server-side |
| When the compositor runs | one deadline-scheduled render thread | on vsync, between refreshes | compositor's choice | server render loop |
| Hardware overlays | primary path ("VDC") | HWC decides per frame | compositor's choice | not known |
| Atomic update unit | Present() | transaction | surface commit | transaction |
| Feedback for pacing | Parent/ChildViewportWatcher | latch and acquire times | not in core protocol | display link |
| Buffer handoff | allocator, no copies | BufferQueue, allocated as needed | wl_buffer commit | not known |

The common denominator of all four is a *retained compositor state plus a commit boundary*: a
frame is the unit of atomicity, and the compositor is the only writer to the display. The two
features that most affect input latency are (1) submitting for a named future vsync with the
compositor latching once per refresh and (2) telling the client when its frame actually latched.
Flatland and SurfaceFlinger have both in their core; Wayland leaves both to the compositor.

## 3. Lessons for a greenfield Rust kernel

Everything in this section is [INFERRED] from the evidence in section 2 unless a tag says
otherwise.

### 3.1 The irreducible primitive set, as observed

Every system examined converges on the same handful of concepts, however it names them:

| Concept | Zircon | seL4 | NOVA | Genode | Linux / Windows |
|---|---|---|---|---|---|
| Unforgeable reference with attenuable authority | handle + rights | capability in a CSpace | capability selector | capability (portal/semaphore) | fd / HANDLE (no attenuation) |
| Reference-carrying message endpoint | channel | endpoint | portal | session / entrypoint | socket, pipe (no references) |
| Asynchronous wake-up | signals + port | notification | semaphore | signal | eventfd, IOCP |
| Execution and container | thread, process, job | TCB (no process object) | EC, PD | thread, PD session | thread, process |
| Time as a thing you can own | profile, clock | SchedContext (MCS) | SC | CPU session quota | nice, priority |
| Shareable memory + mapping | VMO, VMAR | frame caps, VSpace | memory caps in spaces | dataspace, region map | mmap, section |
| Device access | resource, interrupt, BTI, PMT | IRQHandler caps, IOMMU | DC, DMA space, `assign_int` | IO_MEM, IO_PORT, IRQ | ioperm, uio |

Two concepts are universal: *a reference that cannot be forged and can only be weakened* and
*a message that can carry such references*. Systems that lack the second (POSIX) need a
different special mechanism for every transferable resource (`SCM_RIGHTS`, `fd` numbering,
`dup2`), which is where most of their complexity comes from.

### 3.2 What each system got wrong or paid dearly for

- **Zircon.** A generic rights vocabulary that is being repaired in public: three rights "NOT
  YET IMPLEMENTED", READ and WRITE still marked "TO BE REMOVED" for state inspection and
  modification [DOC rights.md]. A surface that grew with the product: 176 stable syscalls, 31
  object types, 18 job policies [CODE]. A driver framework that "has not achieved ABI stability
  yet" [DOC driver_framework.md]. Overload as an exception rather than an error, a defensible
  choice that moves the failure from the sender to the crash handler [DOC ipc_limits.md]. Handle
  values are reused after close, and the documentation has to warn about races between a close and
  a use [DOC handles.md]. A 3D scene API had to be replaced by a 2D one for performance [CODE
  flatland/index.md].
- **seL4.** Verification is per configuration: on x86_64 only C-level functional correctness, no
  SMP, and VT-x listed among the configurations in which defects were found [DOC FAQ; proofs
  page]. The proof assumes away DMA, boot code, about 340 lines of assembly and all cache and TLB
  management [DOC assumptions.html]. Temporal isolation costs: on the SiFive U540 a Notify went
  from 1,193 to 3,950 cycles with MCS [DOC performance.html]. The kernel has no process, driver
  or memory-management story, so its userlands are static compositions, and the older framework
  is being retired in favour of a simpler one [DOC tools.html].
- **NOVA.** Kernel objects cannot be destroyed and the kernel memory pool is fixed [DOC
  base-nova page]. IPC originally only within one CPU [DOC base-nova page]. After years as the
  kernel of the most complete capability-based desktop, Genode moved Sculpt to its own kernel to
  fix "CPU scheduling and kernel-memory management" [DOC genode.org news].
- **Genode.** DMA without an IOMMU is "the Achilles heel of component-based operating systems"
  [DOC Device drivers]. Running Linux drivers in a VM "bears the risk of subverting the isolation
  between components" [DOC same]. In practice "most driver-related problems stem from issues like
  memory leaks, synchronization problems, deadlocks", which process isolation alone does not fix
  [DOC same]. Resource accounting needs a discipline (session quotas, upgrades) that every
  service must follow [DOC Resource trading].
- **QNX.** A priority-ordered blocking-send model makes the priority discipline of every client
  a system property, and the product is proprietary with source access restricted since 2010
  [CLAIM Wikipedia; design from MEMORY].
- **io_uring.** A batching channel around the syscall audit point: blocked by Docker's default
  seccomp profile for container-escape risk [DOC Docker]. Performance gains are not automatic:
  "naively replacing traditional I/O interfaces with io_uring does not necessarily yield
  performance benefits" [PAPER arXiv:2512.04859], and adoption is low because the API pushes
  scheduling and buffer management into every application [PAPER arXiv:2411.16254].
- **IOCP.** Submission remains one system call per operation, and the port "is not sharable
  between processes" [DOC Microsoft Learn], so it is not a delegation mechanism.
- **MINIX 3.** Restarting a driver is the easy half; the hard half is state recovery and
  unblocking clients [MEMORY]. Its defect data comes from a static checker on 2001-era kernels
  [CLAIM], and the modern distribution-level study finds most defects above the kernel [PAPER
  arXiv:2608.20643].
- **L4 tradition.** Minimality was never shown to compose into a general-purpose system; the
  descendant that ships in products is embedded [DOC use.html].

### 3.3 Measured costs of the main design choices

| Choice | Cost | Source, hardware, method | Independently reproduced? |
|---|---|---|---|
| Cross-address-space synchronous RPC (call + reply) | 1,339 cycles (about 0.39 microseconds at 3.4 GHz); 850 cycles on Cortex-A57 at 1.9 GHz | [DOC] seL4 default kernel, i7-6700 and Jetson TX1, sel4bench, fastpath; sum of two published figures [INFERRED] | No reproduction found; project says comparisons are "scarce" |
| Asynchronous signal across address spaces | 753 cycles (Skylake), 1,550 (Haswell), 942 (Cortex-A9 at 1 GHz) | [DOC] seL4 Notify, same method | No |
| Interrupt delivery to a user handler in another address space | 1,695 cycles (Skylake), 881 (Cortex-A57), 995 (U540) | [DOC] seL4 IRQ invoke | No |
| Temporal isolation (scheduling contexts) | Notify 1,193 to 3,950 cycles on U540 (+231%); on Skylake 753 to 1,060 (+41%), IRQ invoke 1,695 to 1,996 (+18%), call 742 to 767 (+3%) | [DOC] seL4 default versus MCS, same machines; percentages are my arithmetic [INFERRED] | No |
| Verified kernel binary | 141 KiB on x64; 16,000 verified SLOC | [DOC] seL4 FAQ, Apr 2025 figures | n/a |
| Verified kernel source, all architectures | 80,878 lines | [CODE] wc over seL4 `src/` and `include/` | n/a |
| Capability microhypervisor source | 26,252 lines (x86_64 plus shared), 43,092 with aarch64 | [CODE] wc over NOVA `src/` and `inc/` | n/a |
| Batched asynchronous storage I/O instead of synchronous | 29% lower CPU per write and 34% higher throughput on the write path; 1.2 percentage points less CPU on TPC-C at equal throughput; 8.5% less CPU per TPC-H query; no gain for synchronous reads | [PAPER] Oracle Database, arXiv:2609.22781, preprint; hardware in body, not read | No |
| Guidelines-based io_uring adoption | 14% improvement in a PostgreSQL case study | [PAPER] arXiv:2512.04859, preprint | No |
| Interface size as a maintenance surface | seL4 8 or 11 syscalls + 87 invocations; NOVA 16 hypercalls; Zircon 176 + 12 + 29 | [CODE] counts of declarations | n/a |

The seL4 numbers are from one vendor, one benchmark suite and several machines; they should be
treated as the current best estimate of L4-family IPC cost, not as independent confirmation.

### 3.4 Lessons specific to a Rust implementation

- Define the ABI once, in an IDL, and generate the kernel dispatcher and the user-side bindings
  from it. Both references do this: Zircon's syscalls are FIDL declarations from which zither
  generates C declarations and the vDSO [DOC life_of_a_syscall.md]; seL4's libsel4 headers are
  generated by `tools/syscall_header_gen.py` from `syscall.xml` and the object API XML files
  [CODE libsel4/CMakeLists.txt; tools/syscall_header_gen.py]. A Rust kernel can make the IDL the
  single source of the syscall enum, the argument structs and the documentation.
- Make handle ownership part of the signature. Zircon annotates every handle parameter as
  `use_handle`, `acquire_handle` or `release_handle` and the wrapper closes leaked handles and
  raises a policy exception [CODE cdecls.inc; DOC life_of_a_syscall.md]. In Rust this maps to
  `&Handle` (borrowed), `Handle` by value (consumed), and `&mut Handle` (produced), so the
  compiler can enforce what Zircon enforces by annotation.
- Newtype user pointers. Starnix uses a `UserAddress` type "instead of Rust pointers for userspace
  memory to prevent accidental dereferencing" [DOC starnix/kernel.md]. The same applies inside a
  kernel: user pointers should be a type that dereferences only through a checked copy routine.
- Instrument the unimplemented. Starnix's `track_stub!` macro records each unimplemented path
  with a bug link [DOC starnix/kernel.md]; the same pattern would tell a new kernel's developers
  which POSIX-adjacent paths are actually exercised.
- Do not expect a crates.io ecosystem for verified kernels yet: the rust-sel4 crates "are not yet
  hosted on crates.io" [DOC rust-sel4 README].

## 4. Synthesis sketch of a native ABI

This section is a design sketch [INFERRED] built from the evidence above; it is not a
specification and nothing in it was measured. Names are placeholders.

### 4.1 Design rules

1. **Every resource is an object reached only through a handle.** A handle is a process-local
   64-bit value of which part is a generation counter, so a closed and reused slot cannot be
   confused with the old object (Zircon documents that race for 32-bit values [DOC handles.md]).
2. **The ABI is declarative.** Object types, methods, arguments, rights and handle-ownership
   annotations live in an IDL from which the kernel dispatch table, the user bindings and the
   documentation are generated (precedent: FIDL and zither, seL4's XML).
3. **Rights are method masks, not generic verbs.** Each object type has a 32-bit set of
   permitted methods; a handle carries a subset plus two meta-rights (DUPLICATE, TRANSFER) and
   INSPECT. This avoids the generic READ and WRITE problem that Zircon is now unwinding [DOC
   rights.md]. Attenuation is a pure operation: `duplicate(handle, mask)` returns a new handle
   with the intersection of rights; no operation can add a right.
4. **No ambient authority and no global names.** A new process starts with exactly the handles
   placed in its bootstrap message (Fuchsia: not even the ability "to allocate memory" [DOC
   introduction.md]; Genode: no "globally visible names or IDs" [DOC general overview]).
5. **Control by copy, bulk by shared memory.** Messages are short and bounded; large data is a
   memory object passed in the message. Queues are finite and senders get back-pressure
   (blocking with a deadline), never an unbounded kernel buffer and never an undocumented limit.
6. **One wake-up primitive.** Every asynchronous event in the system is delivered as a record on
   an await queue: message arrival, signal change, I/O completion, timer expiry, exception,
   child exit, interrupt.
7. **Time is explicit.** Every blocking call takes a deadline in system time; every thread has
   a scheduling class; the scheduler has an admission-controlled deadline class for the
   compositor (Zircon's hybrid fair plus deadline scheduler is the model [DOC
   kernel_scheduling.md]).
8. **The kernel has no policy about files, names, users or windows.** Those are protocols
   between processes.

### 4.2 Object types

| Object | Purpose | Sources borrowed from |
|---|---|---|
| `Process` | address space + handle table; owns threads | Zircon process, NOVA PD |
| `Job` | tree of processes and jobs carrying limits and policy; the kill and accounting unit | Zircon job [DOC concepts page] |
| `Thread` | execution context with a register state, a scheduling class, and an optional second register state for a foreign ABI (section 4.5) | Zircon thread; NOVA EC; Starnix restricted mode |
| `Channel` | unidirectional, bounded queue of messages (bounded bytes plus handles); pairs form a bidirectional link | Zircon channel, seL4 endpoint, NOVA portal |
| `Event` | single-bit state object with user signal bits; pairs can signal the peer | Zircon event and event_pair |
| `AwaitQueue` | wake-up multiplexer: observers post completion records; blocking `await` | Zircon port, IOCP |
| `Timer` | one-shot or periodic deadline that posts to an await queue | Zircon timer |
| `Memory` | byte range, paged or physical, resizable within limits, with copy-on-write snapshot children | Zircon VMO and children |
| `AddressSpace` and `Region` | mapping target; a region is a delegable sub-range of an address space with its own rights | Zircon VMAR; NOVA spaces |
| `PinnedRange` | a range of a Memory object pinned for DMA inside a device domain | Zircon PMT and BTI |
| `DeviceDomain` | IOMMU context for one device or function; the only object through which a device may DMA | Zircon BTI and IOMMU; NOVA DC |
| `Interrupt` | one interrupt source: wait masks, acknowledge unmasks | Zircon interrupt; NOVA semaphore; seL4 IRQHandler |
| `IoRing` | shared-memory submission and completion rings for bulk asynchronous I/O on handles the process already holds | io_uring, IOCP |
| `Clock` | monotonic system time (read from a vDSO-style user page, no syscall) and optional synthetic clocks | Zircon clock and vDSO; NOVA STC read with RDTSC [DOC specification.pdf] |
| `Exception` and `Profile` | fault and debug channel to a process or thread; immutable scheduling parameters that a thread can be given | Zircon exception, profile |
| `Resource` | root-level grant to create physical mappings, interrupts or device domains for a hardware range; held only by the device manager | Zircon resource |

That is 18 object types, against Zircon's about 31 [CODE]. Deliberately absent: sockets,
streams, FIFOs, pagers, debug logs, counters, samplers, suspend tokens, guests and VCPUs. Each of
those is either a user-space protocol over channels and memory, or a later addition behind the
same rules.

### 4.3 Operations (the irreducible set)

- Handles: `duplicate`, `close`. Delegation is `send`.
- Channels: `create_pair`, `send` (non-blocking, fails when full), `recv` (deadline), `call`
  (send and wait for a reply on a per-thread reply slot), `reply` (to a reply token).
- Events: `create`, `signal`, `signal_peer`, `reset`.
- Await: `create_queue`, `arm` (observer: handle, signal mask, level or edge, key), `cancel`,
  `await` (deadline), `post` (application-defined record, as `PostQueuedCompletionStatus`).
- Threads and processes: `process_create` (job, inherited handles policy), `process_start`
  (bootstrap message), `thread_create`, `thread_start`, `thread_exit`, `thread_read_state`,
  `thread_write_state` (debugger and foreign-ABI use), `profile_apply`.
- Jobs: `job_create`, `job_set_limits`, `job_kill`.
- Memory: `memory_create` (paged, physical, from resource), `memory_create_snapshot`,
  `memory_read`, `memory_write`, `map` (region, offset, protections), `unmap`, `protect`,
  `region_create` (child region with rights), `pin` (memory, range, device domain).
- Devices: `device_domain_create`, `interrupt_create` (resource), `interrupt_wait`,
  `interrupt_ack`, `assign_interrupt` (interrupt to a device domain and CPU, the MSI case),
  `assign_device` (device function to a domain).
- I/O rings: `ring_create`, `ring_register_buffers`, `ring_enter` (submit n, wait for m
  completions).
- Time: `timer_arm`, `clock_read` (usually via the user page), `nanosleep` (derived).
- Exceptions: `channel_create_exception_channel` on process or thread.
- System: `system_info` (page size, CPU count, features).

A rough count is 50 to 55 operations. That is more than seL4 or NOVA and about a third of
Zircon's surface; the difference from Zircon is the refusal of type-specific convenience calls
and of an in-kernel pager, sockets and streams.

### 4.4 Async model, memory sharing, scheduling, device access

**Async.** An `AwaitQueue` receives fixed-size completion records `{key, handle, signals, status,
timestamp, payload[2]}`. Observers can be one-shot (cheap, Zircon's default), or persistent
level-triggered (no re-arm syscall per event, which is the cost of one-shot observers on hot
paths [INFERRED]), or edge-triggered. Observers on the same (queue, handle, key) replace each
other by default, closing the duplication that Zircon documents [CODE object.fidl]. Bulk I/O
goes through an `IoRing`: submission entries name a handle, an operation and an index into
registered buffers; the kernel checks the handle's rights per entry. The difference from io_uring
is that a ring cannot introduce a new namespace of files or a second path to operations that are
otherwise mediated; it is a transport for operations on capabilities [INFERRED, from the Docker
block and the monitoring concern in section 2.5]. A polled ring (a kernel or user thread that
polls the submission tail) is an option on the ring, off by default.

**Memory sharing.** `Memory` objects are passed as handles and mapped by the receiver into a
region it controls; protections are a property of the mapping, not of the object, and EXECUTE is
a separate right from MAP (Zircon's separation [DOC rights.md]). Copy-on-write snapshots give
cheap immutable hand-off (a client can snapshot a buffer for the compositor). Physical memory
objects need a `Resource`. A user-space file page cache can be built later with a pager hook; it
is left out of the first ABI because Zircon needed seven syscalls for it [DOC syscalls page].

**Thread, job and process model.** A process is created empty, with a handle table seeded only
through `process_start`. Threads are created suspended with a register state and an optional
stack handle. The job tree is the only place where limits live (memory, handle count, process
count, CPU share), and `job_kill` is the one operation that reclaims a whole application
[Fuchsia's rationale for jobs: DOC concepts page]. Scheduling: fair class by default, deadline
class (budget and period) with admission control for compositor and audio threads; a synchronous
`call` propagates the caller's priority to the server thread for the duration of the call, as in
QNX and in NOVA's scheduling-context donation [DOC base-nova page; QNX from MEMORY]. The
thread/scheduling-context split of NOVA and seL4 MCS is not adopted initially: its measured cost
on the seL4 page is +41% for a signal on Skylake and +231% on the U540, and it can be added later
behind `profile_apply` if temporal isolation is required.

**Device access and interrupt/DMA binding.** The device manager holds the root `Resource` and
gives each driver process exactly: one or more mapped physical `Memory` objects for its BARs, one
`Interrupt` per vector, and one `DeviceDomain` per function it owns. Interrupt flow: `interrupt_wait`
blocks and masks the line, `interrupt_ack` unmasks (Zircon's wait and acknowledge pair; Genode's
ack-driven unmask [DOC base-nova page]). DMA: the driver pins ranges of a `Memory` inside its
`DeviceDomain` and gets a `PinnedRange` carrying the device-visible address; every device in a
domain is subject to translation when an IOMMU exists, and a driver without a domain cannot
build DMA-capable memory (Genode's "Achilles heel" quote is the reason [DOC Device drivers]).
MSI configuration is done by `assign_interrupt` with the address and data of the device domain
(NOVA's `assign_int` carries `msi_addr` and `msi_data` [CODE inc/syscall.hpp]). Drivers are
ordinary processes in a driver job; a driver crash kills its clients' pending operations (they
receive an error completion) and the device manager can restart it, which is the Fuchsia driver
host and MINIX reincarnation model without any kernel support beyond job kill and handle
invalidations.

### 4.5 What is deliberately omitted compared with POSIX, and where the Linux tier attaches

Omitted from the kernel: a global path namespace; integer file descriptors as the universal
currency (handles are capabilities, and "open" is a protocol to a file server); `fork` (processes
are created empty and seeded, which is what Fuchsia, seL4 and NOVA all do); POSIX signal numbers
(events, exceptions and job control replace them); `ioctl` (typed protocol messages on a
channel); user and group IDs (capabilities replace them; a policy server can implement accounts);
kernel-side file locking, page cache and filesystems (user-space servers); sockets and network
protocol state as kernel object types (a network server with rings and shared memory); futexes
(events and await queues first; a futex-like word can be added if measurements demand it).

Kept from the Unix tradition because every program needs them: a uniform error-code convention,
blocking calls with deadlines, a thread-pointer register (seL4 has `SetTLSBase` as a conditional
syscall [CODE syscall.xml]), and a user-mode readable clock page.

**Where the Linux compatibility tier attaches.** Starnix shows the shape [DOC
docs/concepts/starnix/syscalls.md]:
1. A thread can carry a second, "restricted" register state bound through a sidecar memory
   object; `restricted_enter` runs it until a syscall, exception or kick, where control returns
   to the registered handler in the same thread [CODE cdecls-next.inc; DOC syscalls.md]. In this
   sketch that is `thread_start` with a foreign ABI tag plus `thread_read_state` and
   `thread_write_state`; the trap handler redirects syscalls of such threads to the thread's
   handler instead of the native dispatch table. The cost is two control transfers per foreign
   syscall [INFERRED]; it buys a kernel that contains no Linux code.
2. The compat kernel lives in a shared upper half of each guest process's address space, with
   the guest in the private lower half, so that it can read guest memory with ordinary loads
   through its own mapping [DOC syscalls.md]. The native ABI needs `map` of one `Memory` into
   many processes and per-thread permission to touch only the private half.
3. Exceptions in guest code go to an exception channel owned by the compat kernel
   (`channel_create_exception_channel` in Zircon's list [DOC syscalls page]).
4. Devices and files are native channels from the device manager and file server, translated by
   the compat kernel into the guest's device numbers and path space (Starnix modules register
   `DeviceOps` and `FileSystemOps` [DOC starnix/kernel.md]).
5. Progress is tracked by instrumentation of unimplemented paths (`track_stub!`), so the tier's
   completeness is measurable [DOC starnix/kernel.md].

The alternative, an in-kernel Linux syscall table, saves the two transfers per syscall at the
price of putting the Linux ABI inside the kernel's trusted base; Asterinas and the other
compatibility projects are covered by other researchers, and no measurement of the two
approaches was obtained here (section 5).

## 5. Not verified

Listed so the synthesis does not mistake them for findings.

1. **Fuchsia in production.** Nest Hub first and second generation are per Wikipedia
   (secondary source, citing press reports); the Nest Hub Max and the 2026 firmware notes come
   only from a search-engine summary that returned no link. No Google page listing Fuchsia
   devices was opened; fuchsia.dev's home page and the clone make no product statement.
2. **The Fuchsia workstation effort.** Verified only that no `workstation` product directory
   exists at HEAD and that `products/workbench`, `products/terminal` and `products/microfuchsia`
   do [CODE]. What `workbench` contains and how usable it is was not examined.
3. **Zircon performance.** No IPC or syscall latency number was found in the documentation read.
4. **seL4 proof matrix.** The per-configuration list of proofs was not opened; the x86_64
   statement (C-level functional correctness only) is inferred from the FAQ wording. The MCS
   documentation page returned 404. The rust-sel4 crates `sel4-runtime`, `sel4-impc`,
   `sel4-panicking`, `sel4-alloc` and `sel4-initialize-tls` were not on the README, the
   repository page or the first page of the organisation's repository list; the second page of
   that list and the inside of `crates/` were not checked. Microkit's protection-domain model
   and CAmkES connectors and proofs were not obtained (overview pages only).
5. **NOVA.** The EuroSys 2010 paper was not opened (403). The numeric hypercall dispatch was not
   confirmed in source (there is no `src/x86_64/syscall.cpp` in this tree; the 16 names come from
   `inc/syscall.hpp` and agree with the specification's table of contents). No IPC cost was
   obtained. Which NOVA line Genode used before Sculpt 26.10 was not checked.
6. **Genode.** The licence was not read. The release note does not name "Genode's custom
   microkernel" or say whether NOVA remains available. Only three book pages and the overview
   were read.
7. **QNX.** The System Architecture guide was not reached, so message passing, pulses, events
   and the resource-manager framework are described from memory. No latency figure was
   obtained. Certifications, licence terms and version dates come from Wikipedia; ownership and
   the vehicle count from qnx.software.
8. **io_uring.** No clean per-syscall cost in cycles versus rings was obtained; Axboe's design
   paper (kernel.dk/io_uring.pdf) is a PDF and was not readable. The Docker block (merge date,
   milestone, rationale) is verified from the pull request, but the Google security blog post it
   cites was not opened, so the statements about ChromeOS, Android and Google servers remain the
   pull request author's claim. The containerd profile and the CVE examples come from search
   summaries. The Oracle paper's hardware was not read; the figures of arXiv:2411.16254 were not
   extracted.
9. **MINIX 3.** The reincarnation server, the fault-injection results and the "97 percent"
   figure are from memory; the papers were not opened. The Intel management-engine use is from
   memory. The licence text was not seen.
10. **Driver-defect literature.** Chou et al. 2001 is quoted through a 2026 preprint's citation
    and a search index, not from the paper. For Ostrand and Weyuker only bibliographic data was
    obtained; the driver-specific percentages were not. The ICSE 2026 concurrency-bug study
    (44.0% in drivers) is from a search index.
11. **L4 history.** Liedtke 1995 and 1996 and Haertig et al. 1997 were not opened; their numbers
    are from memory. The exact source of the "slow syscall is not the problem" formulation was
    not identified.
12. **Verified-kernel virtualisation.** No seL4-versus-KVM benchmark was found.
13. **Compositing.** Android's triple-buffer default, vsync phase offsets and frame-timeline
    pages returned 404 (four URL guesses). Apple's developer documentation did not render, so
    the Core Animation render server rests on one quotation from third-party notes of a WWDC
    2014 session plus recollection. Flatland's scheduling and presentation-time parameters were
    not read. Wayland's presentation-time and frame-callback protocols were not read. No
    measured input-latency figure was obtained for any system.
14. **Redox.** Only the location of the `KernelScheme` trait was read in another researcher's
    clone; the base `Scheme` trait was not located by my search.
15. **Landscape table.** Several "first release" years are from memory and marked so.
16. **Extraction fidelity.** WebFetch quotations are a small model's extraction of a page;
    wording and punctuation may differ slightly from the original. Numbers were cross-checked
    against cloned source where a clone existed.

## 6. Sources

### 6.1 Repository snapshots

| Repository | Path | Commit | Commit date | Default branch | Cloned (UTC) |
|---|---|---|---|---|---|
| seL4 (kernel) | /var/tmp/os-research/repos/b5-sel4 | `13eeb772e81ae086cb9121977d8d4b6066191efa` | 2026-11-29T14:30:32+11:00 | `master` (`git symbolic-ref HEAD` = refs/heads/master) | 2026-11-30T14:24:30Z, depth 1 |
| Fuchsia (Zircon, docs, products) | /var/tmp/os-research/repos/b5-fuchsia | `c44e055224d70a14660d4718b13fedd43cb45da0` | 2026-11-30T05:39:30-08:00 | `main` (refs/remotes/origin/HEAD = refs/remotes/origin/main) | 2026-11-30T14:24:39Z, depth 1, `--filter=blob:none --sparse` |
| NOVA microhypervisor | /var/tmp/os-research/repos/b5-nova | `ec4a8794da5ea6057441bd7c84781ea542f37395` | 2026-10-29T14:50:45+01:00 | `release` (refs/heads/release) | 2026-11-30T14:38:51Z, depth 1 |
| Redox kernel (read-only cross-reference; another researcher's clone) | /var/tmp/os-research/repos/b1-redox-kernel | `8d5f77538b42d4468da5e821b373ac9df512e393` | 2026-11-27T07:02:43-07:00 | not recorded | not my clone |

Fuchsia sparse-checkout paths: `zircon/system/public/zircon`, `zircon/kernel/lib/syscalls`,
`zircon/kernel/object/include/object`, `zircon/vdso`, `docs/concepts/kernel`,
`docs/concepts/starnix`, `docs/concepts/components/v2`, `docs/concepts/drivers`,
`docs/concepts/security`, `docs/concepts/ui/scenic/flatland`,
`docs/development/drivers`, `docs/development/graphics/sysmem/concepts`,
`products/workbench`, `products/terminal`, `products/microfuchsia`.

Files read in the clones (relative to the commit above):
- seL4: `libsel4/include/api/syscall.xml`; `include/api/syscall.h`;
  `libsel4/include/interfaces/object-api.xml`; `libsel4/arch_include/x86/interfaces/object-api-arch.xml`;
  `libsel4/sel4_arch_include/x86_64/interfaces/object-api-sel4-arch.xml`; `libsel4/CMakeLists.txt`
  (grep); `libsel4/sel4_arch_include/x86_64/sel4/sel4_arch/syscalls.h` (grep); `tools/syscall_header_gen.py`
  (name only); `src/` and `include/` line count.
- Fuchsia: `zircon/system/public/zircon/rights.h`, `types.h` (grep), `syscalls.h`,
  `syscalls-next.h` (head), `syscalls/gen/{cdecls,testonly-cdecls,cdecls-next}.inc` (counts and
  `channel_write`, `vmo_create` declarations); `zircon/vdso/{channel,object,port,policy,vmo,types}.fidl`;
  `zircon/kernel/object/include/object/*_dispatcher.h` (names);
  `docs/concepts/kernel/{handles,rights,signals,ipc_limits,kernel_invariants}.md` (read) and
  `{concepts,kernel_scheduling,life_of_a_syscall}.md` (grep); `docs/concepts/starnix/{kernel,syscalls}.md`;
  `docs/concepts/components/v2/introduction.md`; `docs/concepts/drivers/driver_framework.md`;
  `docs/development/drivers/dfv2-overview.md`; `docs/concepts/ui/scenic/flatland/index.md`;
  `products/` tree listing.
- NOVA: `README.md`; `inc/syscall.hpp`; `doc/specification.pdf` pages 1-16; line counts of
  `src/` and `inc/`.

### 6.2 Documentation and web pages (fetched 2026-11-30)

Fuchsia and Zircon:
- https://fuchsia.dev/fuchsia-src/concepts/kernel/concepts
- https://fuchsia.dev/fuchsia-src/reference/syscalls
- https://fuchsia.dev/fuchsia-src/concepts/api/fidl.md
- https://fuchsia.dev/fuchsia-src/reference/kernel_objects/port.md (stub page)
- https://fuchsia.dev/fuchsia-src/concepts/drivers/README.md
- https://fuchsia.dev/ (home page)
- https://en.wikipedia.org/wiki/Fuchsia_(operating_system) (secondary source)

seL4:
- https://sel4.systems/ (navigation)
- https://sel4.systems/About/ ; https://sel4.systems/About/FAQ.html ; https://sel4.systems/About/whitepaper.html
- https://sel4.systems/Verification/ ; https://sel4.systems/Verification/proofs.html ; https://sel4.systems/Verification/assumptions.html
- https://sel4.systems/performance.html (sel4bench-manifest `760f217b`)
- https://sel4.systems/use.html ; https://sel4.systems/tools.html
- https://docs.sel4.systems/projects/camkes/ ; https://docs.sel4.systems/projects/microkit/
- https://github.com/seL4/rust-sel4 ; https://github.com/orgs/seL4/repositories?q=sel4 (repository list, page 1 of 2)

NOVA and Genode:
- NOVA Microhypervisor Interface Specification, October 29, 2026, `doc/specification.pdf` in the clone
- https://genode.org/ ; https://genode.org/news/sculpt-os-release-26.10
- https://genode.org/documentation/general-overview/index
- https://genode.org/documentation/genode-foundations/26.05/index.html
- https://genode.org/documentation/genode-foundations/26.05/architecture/Resource_trading.html
- https://genode.org/documentation/genode-foundations/26.05/components/Device_drivers.html
- https://genode.org/documentation/genode-foundations/26.05/under_the_hood/Execution_on_the_NOVA_microhypervisor_(base-nova).html

QNX:
- https://qnx.software/ (reached by redirect from www.qnx.com/content/qnx/en/products/neutrino-rtos.html via blackberry.qnx.com)
- https://en.wikipedia.org/wiki/QNX (secondary source)

Asynchronous I/O:
- https://lwn.net/Articles/776703/ (15 January 2019)
- https://docs.docker.com/engine/security/seccomp/ ; https://github.com/moby/moby/pull/46762
- https://learn.microsoft.com/en-us/windows/win32/fileio/i-o-completion-ports
- https://arxiv.org/abs/2609.22781 ; https://arxiv.org/abs/2512.04859 ; https://arxiv.org/html/2411.16254v1

Drivers and reliability:
- https://www.minix3.org/
- https://arxiv.org/html/2608.20643v1
- Referenced only through search indexes: https://dl.acm.org/doi/10.1145/502059.502042 (Chou et al. 2001);
  https://dl.acm.org/doi/pdf/10.1145/566171.566181 (Ostrand and Weyuker 2002);
  https://sishuaigong.github.io/pdf/icse26-concurrencybugstudy.pdf

L4 and seL4 virtualisation (located, not opened):
- https://dl.acm.org/doi/10.1145/224056.224075 (Liedtke 1995)
- https://pdos.csail.mit.edu/6.828/2026/readings/microkernel.pdf (Haertig et al. 1997)
- https://os.itec.kit.edu/downloads/publ_1996_liedtke_ukernels-must-be-small.pdf
- https://sigops.org/s/comferences/sosp/2013/papers/p133-elphinstone.pdf (Elphinstone and Heiser 2013)
- https://arxiv.org/html/2210.04328v2 (seL4 virtualisation position paper)
- https://dl.acm.org/doi/10.1145/1755913.1755946 (NOVA, EuroSys 2010; 403)

Compositing:
- Flatland: `docs/concepts/ui/scenic/flatland/index.md` in the Fuchsia clone
- https://source.android.com/docs/core/graphics/architecture
- https://source.android.com/docs/core/graphics/surfaceflinger-windowmanager

---

## Addendum — corrections after independent verification (2026-11-30)

Verification report: [`verify/11-reference-kernels.md`](verify/11-reference-kernels.md).
Fourteen claims were re-checked by a second party: five confirmed as stated, five right in
substance and wrong in a detail, four unverifiable within the budget, none refuted. Exact were
Zircon's syscall counts (176, 12, 29), the seL4 performance figures, the Sculpt OS 26.10
release note, Docker's io_uring seccomp change and both io_uring papers. The corrections:

1. **§2.1, Zircon rights.** The phrases "NOT YET IMPLEMENTED" and "TO BE REMOVED" are in the
   documentation (`docs/concepts/kernel/rights.md`), not in the rights header, and the first is
   stale: `job.rs`, `process.rs` and `thread.rs` enforce `MANAGE_JOB`, `MANAGE_PROCESS` and
   `MANAGE_THREAD`. Each object type has a `ZX_DEFAULT_<TYPE>_RIGHTS` mask, used by the
   per-dispatcher `default_rights()`, and rights can only be reduced at duplication or
   replacement (`handle_ops.rs`). The design conclusion of §3.1 — rights as per-type masks —
   stands, and is observed practice rather than a pending repair.
2. **§2.1, syscall declarations.** The FIDL files are under `zircon/vdso/`, not
   `zircon/syscalls`; handle ownership is written `Handle:JOB` with an `@release` annotation
   for consumed handles (the `zx.handle:<T>` and `->T` spellings have no matches at HEAD). The
   object-type enum has 31 members including `NONE`.
3. **§2.2, seL4.** The FAQ is at `https://sel4.systems/About/FAQ.html`; the unverified x86
   configuration it names is "VT-d extension support", not VT-x. The site announced on
   2026-08-24 that "seL4 security proofs now complete on AArch64". The source is 79,374 lines
   of C, assembly and headers under `src/` and `include/` (88,331 counting every file), not
   80,878.
4. **§2.3, NOVA.** 30,816 lines for x86-64 plus shared code (26,252 is not reproducible).
   Sixteen hypercalls and six object types are confirmed. "Objects cannot be destroyed" and
   "a fixed kernel memory pool" could not be sourced: the specification says neither, and the
   tree has `destroy()` and a buddy free — do not rely on those two statements.
5. **§2.5, Starnix.** Confirmed that nothing of Starnix is under `zircon/kernel` (3,047
   entries elsewhere). The restricted-mode syscalls have been renamed and redesigned:
   `zx_restricted_enter`, `zx_restricted_bind_state`, `zx_restricted_unbind_state` and
   `zx_restricted_kick`, all still `@next`; thread state now lives in a VMO bound to the
   thread rather than being copied in and out. `track_stub!` has 290 invocations. A future
   Linux-ABI personality should study the VMO-backed design, not the older copy-in/copy-out
   one.
6. **Not verified.** The 2026 defect-distribution preprint (1,500 defects, 54.20 %
   application-layer); the io_uring kernel-documentation page (every candidate returned 404);
   Fuchsia's product names; a primary sentence for Linux drivers in a VM under Genode.
- https://source.android.com/docs/core/graphics/arch-bq-gralloc
- http://wayland.freedesktop.org/docs/book/Protocol.html (redirect target of the old `docs/html/ch04.html`)
- https://wwdcnotes.com/documentation/wwdc14-419-advanced-graphics-and-animations-for-ios-apps (third-party notes of an Apple session)
- https://developer.apple.com/documentation/quartzcore (did not render)

Pages that returned 404 or no content: sel4.systems/About/Performance.html, sel4.systems/Performance/,
sel4.systems/FAQ/, sel4.systems/Info/Docs/seL4-whitepaper.pdf, docs.sel4.systems/projects/mcs/,
genode.org/products/sculpt/, genode.org/projects/genode/, source.android.com frame-timing and
bufferqueue pages (three URL guesses), QNX documentation (two URL guesses), ACM DL and the
Semantic Scholar API (403).

