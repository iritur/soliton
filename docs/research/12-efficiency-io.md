> **Soliton research dossier — study 12 of 15.** Prepared 2026-11-30 by an automated researcher from primary sources; evidence classes are defined in [00-methodology.md](00-methodology.md) §3.3. Nothing was built or run. The web-search backend was rate-limited for most of this survey's run; §5 lists what could not be reached, and the figures in §1 that were read through automated extraction are marked for spot-checking. Independent verification: [verify/12-efficiency-io.md](verify/12-efficiency-io.md); any corrections are recorded in the addendum at the end of this file.

# Efficiency techniques for I/O and IPC — evidence dossier for Soliton

Researcher E1 (I/O and IPC efficiency techniques). Date of all fetches and clone reads: 2026-11-30.
Nothing here was measured by me. Every number keeps its source tag.

Tag legend: **[PAPER url]** peer-reviewed paper or preprint · **[DOC url]** official documentation ·
**[CODE path:symbol @commit]** read in a source tree · **[CLAIM url]** statement without independent
evidence · **[INFERRED]** my reasoning with its premises · **[UNVERIFIED]** recalled from memory,
could not be re-fetched today — do not cite in the roadmap without checking.

Evidence-grade notes used below:
- "fetched-full" = I retrieved the full text (or an automated extraction of it) today.
- "fetched-abstract" = only the abstract page was retrievable.
- "code" = read directly in a clone at the recorded commit.

## 0. Scope and method

**What I looked for.** The eight assigned areas: asynchronous I/O interfaces, zero-copy data paths,
kernel bypass and user-space stacks, interrupts and polling, the storage path, file-system interface
costs, IPC fast paths, and the cross-cutting dependence on scheduler and memory.

**What I did.**
- Cloned (blob-less, no checkout, read-only) into `/var/tmp/os-research/repos/e1-*`:
  Linux `fe6ff8d5d675c01793b9f051d16055dd4aa75244` (2026-11-29), seL4
  `13eeb772e81ae086cb9121977d8d4b6066191efa` (2026-11-29), redox-os/kernel
  `8d5f77538b42d4468da5e821b373ac9df512e393` (2026-11-27, history deepened to 1208 commits),
  redox-os/redox `550159880a5b2e8b4cc72925f932c48d2ee7918e` (2026-11-30), freebsd-src
  `371926987733adeef1135a23adce574f27a0e56b` (2026-11-30). The Fuchsia clone failed
  (GitHub asked for credentials); Fuchsia is covered from documentation only.
- Fetched primary documents: Axboe's io_uring article, three arXiv papers (one in full text), the
  seL4 benchmark page, kernel.org docs, fuchsia.dev reference pages, the Moby seccomp profile.

**What I could not get (plainly).**
- WebSearch was rate-limited on every attempt (HTTP 429), and its one "answer" was unreliable (it
  invented authors for a paper), so nothing was taken from it. The second fetcher also hit a rate
  limit late in the session.
- usenix.org returned 404 for every URL I tried (FAST'20 "To FUSE or Not to FUSE", NSDI pages), so
  the FUSE numbers and the IX / mTCP / Arrakis abstracts are unverified.
- ACM DL returned 403 (SYSTOR'24 "Understanding Modern Storage APIs"; CHEOPS'23 storage-stacks
  paper — I also failed to locate their arXiv IDs, so no numbers from either).
- No fuchsia.googlesource.com source was read; the netstack3 repository pages returned 404
  (the project appears to have moved — location and licence unverified).
- Therefore **no measured numbers were obtained** for: Windows IOCP, FreeBSD io_uring, Zircon
  channel/port/FIFO costs, Fuchsia pager and blobfs, DPDK/SPDK/netmap/IX/mTCP/Seastar (the
  AF_XDP document has no numbers), virtio packed rings / mergeable buffers, NVMe SGL/PRP details,
  Btrfs/ZFS/RedoxFS copy-on-write costs, ext4-versus-XFS journaling, NOVA, zoned storage, Plan 9
  name lookup, dentry-cache/open costs, futex costs, DMA copy/compression engines, RSS/MSI-X
  steering, and Linux syscall / context-switch costs. Sections for these say so.

---

## 1. Technique catalogue

### 1.1 Asynchronous I/O interfaces

#### T1. Shared-memory submission/completion rings (the io_uring design)
- **Problem.** Synchronous I/O costs one syscall per operation; Linux AIO needed at least two
  syscalls per I/O and copied 64 + 8 bytes per submission and 32 bytes per completion.
  [PAPER https://kernel.dk/io_uring.pdf, fetched-full, v0.4 2019-10-15]
- **Mechanism.** Two single-producer/single-consumer rings mapped into the application (SQ and CQ),
  synchronised by memory ordering instead of locks; SQEs are 64 bytes, CQEs 16 bytes; completion
  data is never copied by the kernel. [PAPER same]
- **Measured evidence.**

| Result | Conditions | Source class |
|---|---|---|
| 1.7M 4 KiB IOPS per core with polling; ~1.2M IOPS without polling; AIO cliff at 608K | Random 4 KiB reads, author's "test box" (model not named in the text); author states the values "don't carry a lot of absolute meaning" | [PAPER kernel.dk/io_uring.pdf] |
| 12M (laptop) to 20M (test box) noop commands/s — i.e. 83 ns and 50 ns per command including submission and completion [INFERRED: 1 / rate] | io_uring NOP; bound by the number of `io_uring_enter` calls, otherwise memory bound | [PAPER same] + [INFERRED] |

- **Realizations.** Linux `io_uring/` (C, GPL-2.0) [CODE io_uring/io_uring.c @fe6ff8d5d675]. Rust
  client libraries for the Linux interface exist (io_uring, glommio, tokio-uring, monoio — licences
  not verified today); none is a kernel-side implementation. Redox has a ring-shaped *protocol*
  without shared-memory rings (T10).
- **Contested.** Not the mechanism; the benefit is contested for workloads that are latency-bound
  or cached (T6, T26).

#### T2. One crossing for submit-and-wait, and batching
- **Problem.** N submissions + M waits = N+M crossings.
- **Mechanism.** `io_uring_enter(to_submit, min_complete)` does both; batches amortise the fixed
  per-crossing cost. [PAPER kernel.dk/io_uring.pdf]
- **Measured evidence.**

| Result | Conditions | Source class |
|---|---|---|
| Batch of ~16 cuts CPU cycles per operation "by roughly 5–6×" versus single submission | AMD EPYC 9654P (96c, SMT off), 768 GiB, Linux 6.15, 8× Kioxia CM7-R PCIe 5.0 NVMe | [PAPER https://arxiv.org/abs/2512.04859, fetched-full] |
| CPU model by rdtsc: single read 10,200 cycles, batched read 5,400, batched write 5,700 cycles; device latency 70 µs (read), 12 µs (write) | Same host | [PAPER same] |
| Naive io_uring gives only 1.06× over libaio; designed around it 2.05× | YCSB-like update workload, 1 GiB buffer pool | [PAPER same] |

- **Realizations.** Linux io_uring; Redox `kcall` writes N CQEs and reads N SQEs in one syscall
  [CODE src/scheme/mod.rs:UserScheme::kcall @8d5f77538b].
- **Contested.** Large batches raise latency — see T25.

#### T3. Registered ("fixed") files and buffers
- **Problem.** Per-I/O file-reference atomics, and per-I/O page pinning for direct I/O. Axboe:
  "Due to the atomic nature of this file reference, this can be a noticeable slowdown for high
  IOPS workloads"; for buffers "the kernel must map the application pages into the kernel … This
  can be a costly operation." [PAPER kernel.dk/io_uring.pdf]
- **Mechanism.** Pre-register a file table and pinned buffer regions; SQEs refer to indices.
  Linux pins with `pin_user_pages_fast(…, FOLL_WRITE | FOLL_LONGTERM, …)`
  [CODE io_uring/memmap.c:io_pin_pages @fe6ff8d5d675].
- **Measured evidence.**

| Result | Conditions | Source class |
|---|---|---|
| +11% throughput when adding registered buffers (216k → 238k tx/s, single thread) | EPYC 9654P, 8× CM7-R | [PAPER arxiv.org/abs/2512.04859] |
| +4–6% in PostgreSQL 18 from fixed buffers | cold 32 GiB scan, direct I/O, 1–8 workers | [PAPER same] |
| Zero-copy send: up to 3.5× fewer cycles/byte with registered buffers | ConnectX-7 400 Gbit/s | [PAPER same] |
| Registered file descriptors: "marginal gains" | network shuffle | [PAPER same] |

- **Contested.** Benefit is workload-specific (double-digit percent in the best case, single
  digits elsewhere); registration itself costs pinning and long-term pinning interacts with
  memory management (cross-cutting, §1.8).

#### T4. Polling modes: SQPOLL, IOPOLL, hybrid polling, deferred task run
- **Problem.** Syscalls on the submission side; interrupts and kernel-worker offload on the
  completion side.
- **Mechanism.** `IORING_SETUP_SQPOLL` (a kernel thread polls the SQ ring; the application makes
  no syscall while the thread is awake — Axboe: "we can effectively perform IO without performing
  a single system call"; idle sleep default 1 s, `IORING_SQ_NEED_WAKEUP` flag), `IORING_SETUP_IOPOLL`
  (completions reaped by polling the driver), `IORING_SETUP_HYBRID_IOPOLL`,
  `IORING_SETUP_COOP_TASKRUN`, `IORING_SETUP_DEFER_TASKRUN`, `IORING_SETUP_SINGLE_ISSUER`
  [PAPER kernel.dk/io_uring.pdf] [CODE include/uapi/linux/io_uring.h @fe6ff8d5d675].
- **Measured evidence.**

| Result | Conditions | Source class |
|---|---|---|
| +21% with IOPoll (300k → 376k tx/s); +32% with SQPoll (→ 546k tx/s), "effectively dedicating a core" | EPYC 9654P, single thread, stepwise build-up | [PAPER arxiv.org/abs/2512.04859] |
| IOPoll "performs slightly worse than the interrupt-driven baseline" and SQPoll gives no benefit | compute-bound TPC-C, same host | [PAPER same] |
| SQPoll helps latency without NAPI busy-poll but "loses advantage once NAPI is on" | 8-byte ping-pong, ConnectX-7 | [PAPER same] |
| PostgreSQL 18: +7.5% from IOPoll; 11–15% with shared SQPoll thread | cold scan, ext4 | [PAPER same] |
| Offloaded work falls back to an io_worker: ~7.3 µs overhead per NOP offloaded | same host | [PAPER same] |

- **Contested.** Costs a core; no gain when the workload is not I/O-bound; fsync is blocking and is
  offloaded to a worker (not allowed on IOPOLL rings). Axboe noted in 2019 that SQPOLL setup was a
  privileged operation. Power was not measured in any source I retrieved.

#### T5. Provided-buffer rings and multishot receive
- **Problem.** The receiver must allocate a destination before it knows the datagram size.
- **Mechanism.** The application posts buffers into a ring (`IORING_REGISTER_PBUF_RING`,
  `io_buffer_list.buf_ring`), the kernel picks one per arrival; multishot receive returns one CQE
  per datagram without resubmission. [CODE io_uring/kbuf.h @fe6ff8d5d675]
- **Measured evidence.** "Multishot receive best for small messages, zero-copy recv best above
  ~1 KiB, single-shot recv best for ≥13 KiB" (ConnectX-7). [PAPER arxiv.org/abs/2512.04859]
- **Contested.** No isolated measurement of provided buffers alone in the sources I retrieved.

#### T6. Inline completion for cache hits
- **Problem.** A user-space thread pool must bounce every request ("at least two context
  switches") even when the data is already cached. [PAPER kernel.dk/io_uring.pdf]
- **Mechanism.** Non-blocking operations are served inline in the submission call; the CQE is
  already waiting when `io_uring_enter` returns. [PAPER same]
- **Measured evidence.** "Synchronous baseline (Posix or io_uring): 16.5k tx/s both — io_uring
  alone does not help when latency-bound"; Oracle: "Synchronous read paths — the dominant I/O in
  OLTP — show no improvement and even increased CPU usage for very large I/O sizes."
  [PAPER arxiv.org/abs/2512.04859] [PAPER https://arxiv.org/abs/2609.22781, fetched-abstract]
- **Lesson.** The synchronous path must stay first-class; an async interface is a gain only when
  the workload can keep several operations in flight.

#### T7. Windows I/O completion ports — no evidence obtained
The mechanism (overlapped requests complete into a port; threads dequeue batches of completions)
is described in Microsoft documentation, which I did not retrieve. No measured number was
obtained. Listed in §5.

#### T8. FreeBSD io_uring — not in main as of 2026-11-30
- `git ls-tree` of freebsd-src main @371926987733 shows no io_uring header or library: the only
  matches are an OpenZFS test named `io_uring.ksh` and unrelated LLVM files. [CODE]
- man.freebsd.org (15.1-RELEASE): "Sorry, no results found for `io_uring_setup(2)'".
- `git ls-remote --heads` on the GitHub mirror shows no io_uring branch.
- Conclusion: the port exists, if at all, in a review or fork I could not locate. No numbers.

#### T9. Fuchsia ports and FIFOs — documentation only
- Port: "Ports allow threads to wait for packets to be delivered from various events"; syscalls
  `zx_port_create`, `zx_port_queue`, `zx_port_wait`, `zx_object_wait_async`
  [DOC https://fuchsia.dev/fuchsia-src/reference/kernel_objects/port].
- FIFO: "read and write operations are more efficient than sockets or channels", "intended to be
  the control plane for shared memory transports", with "severe restrictions on the size of
  elements and buffers" [DOC https://fuchsia.dev/fuchsia-src/reference/kernel_objects/fifo].
- Both pages carry "TODO" descriptions; no sizes, costs or measurements.

#### T10. Redox "ring buffers" work of 2026 (schemev2, `kcall`, direct switch)
- **Problem.** Every I/O on Redox crosses to a user-space scheme (driver or file system); the old
  interface did one `read`/`write` syscall per request in each direction.
- **Mechanism (as read in code).**
  - A 64-byte `Sqe` (opcode, flags, tag, six `u64` args, caller) and a 16-byte `Cqe` (opcode in
    bits 2:0, tag, `u64` result) [CODE syscall/src/schemev2.rs @8d5f77538b]. `syscall/` was vendored
    into the kernel on 2026-08-30 (commit 570cdea).
  - `UserScheme::kcall` performs one syscall that writes N CQEs and then reads N SQEs ("Allows
    simultaneous write of CQEs and read of SQEs") [CODE src/scheme/mod.rs @8d5f77538b].
  - The queue is a `WaitQueue<Sqe>` copied through the syscall payload
    [CODE src/scheme/user.rs:UserInner @8d5f77538b] — a batched-copy ring, **not** an mmap'd
    shared-memory ring.
  - Direct switch: when a caller blocks on a scheme, the kernel switches straight to the scheme's
    thread (`context::switch::direct_switch_to`) instead of going through the run queue; default
    enabled (`DEF_ALLOW_DIRECT_SWITCH = true`), opt-in introduced 2026-08-26 (bcbac2f). The code
    comment claims it "does improve performance in macro-benchmarks (often ~5%)".
    [CODE src/scheme/user.rs:150-175 @8d5f77538b]
  - Zero-copy buffer hand-off: `capture_user` maps "a readable structure to the scheme's
    userspace"; a `ProvideMmap` CQE lets a file system hand out a mapping instead of data.
    [CODE same]
- **Measured evidence.** None published that I found. The "~5%" figure is a developer's comment in
  the source, not a benchmark report. **[CLAIM — code comment]**
- **Contested.** The same comment notes direct switching "may interfere with the scheduler
  heuristics" (timeslice donation, EEVDF ordering); later commits fix a direct-switch deadlock
  (e7f1d42, 2026-11-18) and run-queue reinsertion (00648f0, 2026-09-13).

#### T11. seL4 IPC fast path
- **Problem.** Cross-address-space IPC in a microkernel is on every I/O path.
- **Mechanism.** `fastpath_call` takes a short path only when: no extra caps, message fits in
  registers, no pending fault, the endpoint has a receiver waiting, the destination's page-table
  root and ASID are valid, and priority allows direct switch; it then switches address space and
  thread in one step (`switchToThread_fp`) without touching the scheduler. Anything else falls to
  the slow path. [CODE src/fastpath/fastpath.c:fastpath_call, fastpath_reply_recv @13eeb772e81a]
  [CODE include/arch/x86/arch/64/mode/fastpath/fastpath.h:switchToThread_fp]
- **Measured evidence** (sel4bench, FASTPATH=TRUE, mean (std dev) cycles; client FPU enabled,
  server disabled; different address spaces, same core)
  [DOC https://sel4.systems/performance.html, generated 2026-11-30 from sel4bench-manifest 760f217b]:

| Platform | Clock | IPC call | IPC reply | Notify | IRQ invoke |
|---|---|---|---|---|---|
| x86_64 i7-4770 (Haswell) | 3.4 GHz | 782 (9) = 230 ns | 644 (10) = 189 ns | 1550 (14) = 456 ns | 1744 (50) = 513 ns |
| x86_64 i7-6700 (Skylake, "without meltdown mitigation") | 3.4 GHz | 742 (22) = 218 ns | 597 (3) = 176 ns | 753 (4) = 221 ns | 1695 (59) = 498 ns |
| Armv8a A57 (Jetson TX1) | 1.9 GHz | 419 (0) = 221 ns | 431 (0) = 227 ns | 1064 (14) = 560 ns | 881 (4) = 464 ns |
| Armv7a A9 (i.MX6) | 1.0 GHz | 373 (3) = 373 ns | 353 (3) = 353 ns | 942 (12) = 942 ns | 733 (20) = 733 ns |
| RV64IMAC U54 (HiFive Unleashed) | 1.5 GHz | 706 (37) = 471 ns | 762 (110) = 508 ns | 1193 (5) = 795 ns | 995 (92) = 663 ns |

  Nanosecond values are my division by the clock [INFERRED]. Round trip (call + reply) on Haswell
  is 1,426 cycles ≈ 419 ns [INFERRED]. "IRQ invoke" is invoking a user-level interrupt handler in
  a different address space — the cost a user-space driver pays per interrupt.
- **Contested.** Not the numbers; whether a general-purpose OS keeps I/O on the fast path
  (large messages, caps, faults all fall off it).

### 1.2 Zero-copy data paths

#### T12. AF_XDP: UMEM plus four rings
- **Problem.** Packet copies between driver, kernel stack and application.
- **Mechanism.** A user-allocated region of equal-sized chunks ("can only be 2K or 4K at the
  moment"), registered once; FILL, COMPLETION, RX and TX rings, all single-producer/single-consumer
  and mmap'd; "RX and TX can share the same UMEM so that a packet does not have to be copied
  between RX and TX"; `XDP_USE_NEED_WAKEUP` lets user space skip the syscall unless the kernel set
  the flag — "We recommend that you always enable this mode as it usually leads to better
  performance". Zero-copy requires driver support; `XDP_SHARED_UMEM` shares memory between
  processes. [DOC https://docs.kernel.org/networking/af_xdp.html]
- **Measured evidence.** None in the document. Linux also has an io_uring zero-copy receive path
  (`IO_URING_ZCRX`, default y; `io_uring/zcrx.c`, area shared with user space through
  `IORING_REGISTER_ZCRX_IFQ`) [CODE io_uring/Kconfig, io_uring/zcrx.c @fe6ff8d5d675], measured
  only as part of the shuffle result in T14.
- **Contested.** None found; the benefit for small control traffic is nil.

#### T13. MSG_ZEROCOPY (copy-on-write transmit)
- **Mechanism.** Pages are pinned for the send; completion arrives on the socket error queue
  (origin `SO_EE_ORIGIN_ZEROCOPY`) and may be coalesced. "MSG_ZEROCOPY is generally only effective
  at writes over around 10 KB"; it "replaces per byte copy cost with page accounting and completion
  notification overhead"; limited by optmem and the locked-page rlimit.
  [DOC https://docs.kernel.org/networking/msg_zerocopy.html]
- **Measured evidence.** "Zero-copy send is worse below ~1 KiB, wins above (up to 3.5× fewer
  cycles/byte with registered buffers)" on ConnectX-7. [PAPER arxiv.org/abs/2512.04859]
- **Contested.** The two thresholds differ (10 KB versus ~1 KiB) — both are workload- and
  hardware-dependent; a general-purpose OS needs a size threshold, not a blanket rule.

#### T14. Zero-copy end to end: measured upper bound
- Shuffle: baseline io_uring "caps at ~30 GiB/s per node (below 400 Gbit/s) — memory-bound, not
  I/O-bound"; zero-copy send + receive "saturates full bidirectional 400 Gbit/s with only 16
  workers"; zero-copy "halves effective bandwidth consumption (≈2×)"; with 64-byte tuples zero-copy
  receive adds nothing. 6-node cluster, ConnectX-7, EPYC 9654P. [PAPER arxiv.org/abs/2512.04859]
- Epoll comparison: without zero-copy epoll is "only marginally slower than io_uring" (1 MiB
  chunks); with zero-copy io_uring reaches up to 2.5×. [PAPER same]

#### T15. File-system page hand-off instead of copying
- **Mechanism.** FUSE passthrough: the daemon registers a backing file descriptor; on open it
  returns `FOPEN_PASSTHROUGH` and the kernel executes read/write, splice and mmap "directly … on
  an underlying 'backing file'", bypassing the daemon. [DOC Documentation/filesystems/fuse/fuse-passthrough.rst @fe6ff8d5d675]
- Redox: buffers of the caller are mapped into the scheme's address space (`capture_user`) and a
  file system can answer with a mapping (`CqeOpcode::ProvideMmap … base_addr, page_count`).
  [CODE src/scheme/user.rs @8d5f77538b]
- Fuchsia's pager and blobfs: not retrieved (§5).
- **Measured evidence.** None obtained (the FUSE paper was unreachable).

#### T16. Device-side descriptors — not evidenced
virtio packed rings, mergeable buffers, NVMe PRP/SGL: mechanisms known from their specifications,
which I did not fetch; no numbers. Only this code fact was read: the Linux NVMe driver exposes
`write_queues` and `poll_queues` ("Number of queues to use for polled IO") and computes an IRQ
affinity set per queue [CODE drivers/nvme/host/pci.c @fe6ff8d5d675].

### 1.3 Kernel bypass and user-space I/O stacks

#### T17. NVMe passthrough (`IORING_OP_URING_CMD`)
- **Mechanism.** The application issues native NVMe commands through io_uring, skipping the block
  layer. `io_uring/uring_cmd.c` [CODE @fe6ff8d5d675].
- **Measured evidence.** +20% (238k → 300k tx/s) adding passthrough; with IOPoll "3.4–3.5× gains"
  over io_uring in scale-up (random 4 KiB, ring per thread), saturating 8 SSDs with 6 cores
  (18 cores without); ~90 GiB/s reads and ~50 GiB/s writes from one core; "passthrough
  unsupported above 512 KiB". [PAPER arxiv.org/abs/2512.04859]
- **Meaning for Soliton [INFERRED].** Linux pays one kernel crossing for this; a user-space driver
  in Soliton needs none. The measured gain is the *lower bound* of what removing the block layer
  is worth, and it is what a user-space driver must match.

#### T18. DPDK, SPDK, netmap, IX, Arrakis, mTCP, Seastar
No primary number retrieved (USENIX 404, ACM 403). Their designs are in §5 as unverified.

#### T19. Rust network stacks
- **smoltcp**: `smoltcp` 0.14.0, licence **0BSD**, "A TCP/IP stack designed for bare-metal,
  real-time systems without a heap"; features include TCP (CUBIC/RENO), UDP, raw sockets, IPv4
  and IPv6, DHCPv4, DNS, IPsec AH/ESP, `medium-ethernet`, `phy-tuntap_interface`,
  `phy-raw_socket`, `async`. [DOC https://raw.githubusercontent.com/smoltcp-rs/smoltcp/main/Cargo.toml]
  No throughput number was obtained.
- **netstack3**: could not be reached (404 on GitHub and raw Cargo.toml). Licence, location and
  performance unverified (my recollection of BSD-3-Clause is **[UNVERIFIED]**).
- Their throughput relative to a kernel stack: not verified.

### 1.4 Interrupts and polling

#### T20. NAPI, busy polling, io_uring NAPI ("DeferTR + NAPI")
- **Mechanism.** After an interrupt the device is polled for a budget instead of being
  interrupted per packet; user-space busy polling is also supported ("The device may also be
  polled for events via NAPI without receiving interrupts first"). [DOC Documentation/networking/napi.rst @fe6ff8d5d675]
  io_uring keeps a per-ring NAPI id hash (`io_uring/napi.c`, `CONFIG_NET_RX_BUSY_POLL`)
  [CODE @fe6ff8d5d675].
- **Measured evidence.** 8-byte ping-pong latency ranking: "DeferTR + NAPI best"; "cross-chiplet
  NIC queue adds 14% (UDP) / 21% (TCP) latency without NAPI, <1% with NAPI"; "DPDK reference
  lower bound: 7 µs"; `RECVSEND_POLL_FIRST` cuts CPU cycles up to 1.5×. [PAPER arxiv.org/abs/2512.04859]
- **Contested.** Busy polling costs a core; adaptive schemes (sleep after a short poll) exist in
  the tree (`IORING_SETUP_HYBRID_IOPOLL`) but I obtained no measurement for them.

#### T21. Polled storage completions versus interrupts
Covered by T4: +21% throughput from IOPoll on an I/O-bound single thread; no benefit when
compute-bound. Latency distribution under polling was not in the retrieved text.

#### T22. Per-core queue steering
NVMe: per-queue IRQ affinity and separate read/write/poll queue sets
[CODE drivers/nvme/host/pci.c:nvme_calc_irq_sets, nvme_setup_irqs @fe6ff8d5d675]. The measured
cross-chiplet penalty (+14%/+21% latency without NAPI) is in T20. RSS and MSI-X details: unverified.

#### T23. User-level interrupts (Intel User Interrupts)
In the Linux tree @fe6ff8d5d675 a case-insensitive `git grep` for "uintr" under `arch/x86` and
`include` finds one file, the CPUID leaf definition
[CODE arch/x86/include/asm/cpuid/leaf_types.h]. [INFERRED, from that grep limited to those two
directories] mainline Linux has no User-Interrupt support at that commit; I checked no other
operating system, so "no general-purpose OS uses them" is not established.

#### T24. Shared virtual addressing (PASID/ENQCMD)
`ENQCMD`/`IA32_PASID` appear as CPU features, MSRs, an instruction wrapper and a fault handler
[CODE arch/x86/Kconfig.cpufeatures, arch/x86/include/asm/special_insns.h, arch/x86/kernel/traps.c],
with `drivers/iommu/iommu-sva.c` present. No usage measurement obtained.

#### T25. Batching versus latency (measured trade-off)
| Result | Conditions | Source class |
|---|---|---|
| Mean SSD latency: 11.51 µs (batch 1), 24.22 (8), 60.62 (32), 116.40 (64), 200.85 (128), 317.51 µs (256); σ up to ±33.88 µs; "latency spikes up to 200 µs" even below saturation | 8 workers, fixed 1.5 MIOPS, CM7-R | [PAPER arxiv.org/abs/2512.04859] |

### 1.5 The storage path

#### T26. Durability: fsync, O_SYNC, linked write+fsync
- "O_SYNC more than twice as slow as write+fsync"; linking write+fsync in io_uring "gives no gain
  over sequential app-issued calls"; fsync is blocking and offloaded to an io_worker, "not allowed
  on IOPoll rings"; "Enterprise SSDs with PLP: no fsync needed; passthrough+IOPoll reduces latency
  ~1 µs". [PAPER arxiv.org/abs/2512.04859]
- Oracle: "write path alone shows 29% lower CPU per write and 34% higher throughput"; TPC-C
  "identical throughput while reducing server CPU utilization by 1.2 percentage points"; TPC-H
  "CPU per query drops by 8.5% (geometric mean)". Hardware not stated in the abstract.
  [PAPER https://arxiv.org/abs/2609.22781, fetched-abstract]

#### T27. NUMA placement of I/O work
"Not pinning fsync worker to local chiplet adds ~5% latency" (EPYC 9654P).
[PAPER arxiv.org/abs/2512.04859]; NIC queue placement in T20.

#### T28. I/O schedulers, buffered versus direct, copy-on-write file systems, journaling, NOVA, content-addressed images, zoned storage
No measured evidence obtained (§0, §5). One design datum from Axboe: buffered I/O that does not
block is served inline [PAPER kernel.dk/io_uring.pdf].

#### T29. io_uring security history
- Linux ships a kill switch whose documentation says: "Prevents all processes from creating new
  io_uring instances. Enabling this shrinks the kernel's attack surface" (`kernel.io_uring_disabled`
  = 0/1/2; 1 disables it for unprivileged processes not in `io_uring_group`).
  [DOC Documentation/admin-guide/sysctl/kernel.rst @fe6ff8d5d675] [CODE io_uring/io_uring.c @fe6ff8d5d675]
- Moby's default seccomp profile is default-deny (`"defaultAction": "SCMP_ACT_ERRNO"`,
  `"defaultErrnoRet": 1`) and does not list `io_uring_setup`, `io_uring_enter` or
  `io_uring_register`, so containers under it get EPERM. [DOC https://raw.githubusercontent.com/moby/profiles/main/seccomp/default.json]
  I did not verify the PR that caused this, nor the policies of containerd, podman/crun or gVisor.
- "…Presents two previously unknown io_uring vulnerabilities, one developed into a full local
  privilege escalation chain on a hardened kernel" (2026-09). [PAPER https://arxiv.org/abs/2609.37608, fetched-abstract]
- Why it is a large attack surface [INFERRED, from the design]: one subsystem exposes file,
  socket, epoll, futex, fs and passthrough operations through shared memory that the kernel reads
  without validation cost, with kernel-side threads (SQPOLL) acting with the submitter's
  credentials (`security_uring_override_creds(req->creds)` [CODE io_uring/io_uring.c:1991]) and
  with long-term pinned user pages.

### 1.6 File-system interface costs

#### T30. User-space file-system overhead and its mitigation
- Overhead: the FAST'20 paper's slowdown range is **[UNVERIFIED]** (page unreachable).
- Mitigation in monolithic kernels: FUSE passthrough (T15) [DOC/CODE as cited].
- In Redox every file operation is an IPC to a user-space scheme; the mitigations in the tree are
  batching (`kcall`), direct switch, buffer mapping and `ProvideMmap` (T10, T15) [CODE].
- Plan 9 name-to-handle lookup, Fuchsia `fuchsia.io`, dentry cache and open costs: no numbers
  obtained. Redox routes opens by scheme root and `kopenat`
  [CODE src/scheme/event.rs:EventScheme @8d5f77538b]; no cost data.

### 1.7 IPC fast paths

- **T31 seL4 fast path** — T11: 742–782 cycles per call on two x86_64 desktop CPUs, 597–644 per
  reply [DOC sel4.systems/performance.html].
- **T32 Direct switch (scheduler bypass)** — Redox, T10: realized, claimed ~5% in a code comment,
  no published benchmark.
- **T33 Batched bidirectional call** — Redox `kcall` (one syscall, two directions), io_uring
  submit-and-wait (T2).
- **T34 Zircon channels, FIFOs, ports** — T9: documentation only; channel byte copy costs and
  handle-transfer costs unverified.
- **T35 futex** — Linux now has `io_uring/futex.c` [CODE @fe6ff8d5d675]; no cost figures obtained.
- **Same-core versus cross-core, cache effects, wakeup latency** — no isolated measurement
  retrieved; the seL4 figures are same-core, and the Skylake notify figure (753 vs 1550 cycles on
  Haswell) shows the cost of a Meltdown-mitigation configuration differing by 2× for the same
  operation [INFERRED from the two rows].

### 1.8 Cross-cutting

- **T36 Memory bandwidth is the ceiling.** The shuffle baseline was "memory-bound, not
  I/O-bound" at ~30 GiB/s per node; zero-copy halved bandwidth use and reached the link rate
  [PAPER arxiv.org/abs/2512.04859]. Implication: each copy removed is worth more than each
  syscall removed once batched.
- **T37 Huge pages and TLB.** AF_XDP lets user space allocate UMEM with "huge pages"
  [DOC af_xdp.html]; no TLB measurement obtained. Long-term pinned buffers interact with
  compaction and NUMA balancing [INFERRED — not measured in my sources].
- **T38 Scheduler interaction.** Direct switch bypasses scheduler bookkeeping and can distort
  timeslices [CODE comment, Redox]; polled rings dedicate a core; SQPoll helps only without NAPI
  busy polling; deferred task running (`DEFER_TASKRUN`) moves completion work to the submitter.
  [PAPER arxiv.org/abs/2512.04859]

---

## 2. Baseline numbers for a Linux comparison

Only figures I retrieved today are listed. Rows I could not fill are marked "not obtained".

| Operation | Figure | Hardware / method | Source |
|---|---|---|---|
| Null io_uring command (submit + complete) | 50 ns/op (20M/s) to 83 ns/op (12M/s) | Axboe's test box / laptop; bound by `io_uring_enter` count | [PAPER kernel.dk/io_uring.pdf] |
| 4 KiB random read, buffered-or-direct sync vs io_uring | "16.5k tx/s both — io_uring alone does not help when latency-bound" | EPYC 9654P, 8× Kioxia CM7-R, single thread, ~70% misses | [PAPER arxiv.org/abs/2512.04859] |
| CPU cost per 4 KiB read (the paper's rdtsc cost model; whether it includes the wait for the device is not stated in my extraction) | 10,200 cycles single, 5,400 batched (≈ 2.8–4.3 µs at 2.4–3.7 GHz [INFERRED]) | same | [PAPER same] |
| Device latency | read 70 µs, write 12 µs | same | [PAPER same] |
| 4 KiB random read peak per core | 1.7M IOPS io_uring+poll; 1.2M io_uring; 608K AIO | NVMe, model not named; fio | [PAPER kernel.dk/io_uring.pdf] |
| 4 KiB scale-up with passthrough + poll | 8 SSDs saturated with 6 cores; ~90 GiB/s read, ~50 GiB/s write from one core | EPYC 9654P, CM7-R | [PAPER arxiv.org/abs/2512.04859] |
| Sync read, io_uring versus pread | no gain; higher CPU for very large sizes | Oracle 26ai (hardware not in abstract) | [PAPER arxiv.org/abs/2609.22781] |
| Write path | −29% CPU per write, +34% throughput with io_uring | Oracle 26ai | [PAPER same] |
| fsync / O_SYNC | O_SYNC > 2× slower than write + fsync | EPYC 9654P, CM7-R | [PAPER arxiv.org/abs/2512.04859] |
| Network shuffle | ~30 GiB/s per node (copies) → 400 Gbit/s bidirectional with zero-copy, 16 workers | ConnectX-7, 6 nodes | [PAPER same] |
| Ping-pong latency | DPDK reference lower bound 7 µs; DeferTR+NAPI best among io_uring modes | ConnectX-7 | [PAPER same] |
| epoll versus io_uring | epoll "only marginally slower" with 1 MiB chunks; io_uring up to 2.5× with zero-copy; 1.10× naive, 2.31× designed | same | [PAPER same] |
| Plain syscall (getpid), read/write 4 KiB and 1 MiB, open, context switch, TCP/UDP throughput and latency, NVMe IOPS with the in-tree driver | not obtained | — | — |
| IPC reference (not Linux) | call 782 / 742 cycles, reply 644 / 597 cycles, IRQ invoke 1744 / 1695 cycles | seL4 on i7-4770 / i7-6700 at 3.4 GHz | [DOC sel4.systems/performance.html] |

---

## 3. Applicability to Soliton

| Technique | Fit | Why |
|---|---|---|
| T1 shared-memory SQ/CQ rings | **Yes** | The kernel maps two SPSC rings per I/O endpoint; capability check happens once at ring creation, not per entry. This is the design Linux proved and Redox has not yet reached. |
| T2 submit-and-wait, batching | **Yes** | Required as the fallback path when a ring needs a kernel crossing; Redox `kcall` is the model for a two-direction batch. |
| T3 registered files / buffers | **With changes** | "Files" become capability-table indices (cheap, natural). Pinned buffers conflict with a capability kernel that may revoke or move memory: prefer registered *regions* the kernel cannot revoke while in use, with explicit release. |
| T4 SQPOLL | **No** | A kernel thread burning a core to avoid crossings has no purpose when the driver itself is a user-space process: the driver polls its own ring. IOPOLL-style "completions visible without a wake" is **yes** (CQ tail update plus a need-wakeup flag). |
| T5 provided-buffer rings | **Yes** | Ownership transfer of frame regions between NIC driver and stack, same idea as AF_XDP FILL/COMPLETION rings. |
| T6 inline completion | **Yes** | A page-cache hit must complete in the caller's own submission call. |
| T7 IOCP | Unknown | No evidence obtained. |
| T8 FreeBSD io_uring | n/a | Not in main. |
| T9 Fuchsia ports / FIFOs | **With changes** | "Wait on many" is needed (a port-like object per thread); data-carrying FIFOs should be replaced by shared-memory rings. |
| T10 Redox schemev2 / direct switch | **Yes, as a starting point** | Closest existing Rust realization of kernel-to-user-driver I/O rings; needs mmap'd rings instead of copied queues. |
| T11 seL4 fast path | **Yes** | The IPC fast path is the kernel's core service: register message, direct switch, no scheduler. Target ≈ 700–800 cycles per call on a desktop x86_64 core (the seL4 bar). |
| T12 AF_XDP UMEM | **Yes** | Becomes the standard NIC-to-stack interface because the stack is a user-space component. |
| T13 copy-on-write transmit | **With changes** | Page-grant frames with a completion returned to the sender; a size threshold below which copying is cheaper (measured thresholds: ~1 KiB and ~10 KB). |
| T14 zero-copy end to end | **Yes** | The largest single gain measured (2–2.5×; halves memory bandwidth). |
| T15 page hand-off from file systems | **Yes** | A file system answers a read with mapped frames (Redox `ProvideMmap` shape) instead of copying through IPC. |
| T17 NVMe passthrough | **Yes, by construction** | User-space driver; the block layer disappears; `kcall`-style batch and polled completions apply directly. |
| T19 smoltcp | **Reusable** | 0BSD, no heap, broad feature list [DOC]. Its throughput is unmeasured in my sources; from its "bare-metal, real-time" design goal I [INFERRED] expect it to be weaker than a kernel stack at 100 Gbit/s — measure before relying on it. netstack3 unverified. |
| T20/T21 adaptive polling | **With changes** | Needs a cheap interrupt-to-driver wake (seL4 IRQ invoke: ~1,700 cycles) and a busy-poll-then-sleep policy in the driver; the NAPI result (busy poll erases SQPoll's advantage) favours polling in the driver over a kernel thread. |
| T22 queue steering | **Yes** | Per-core queue pairs in the user-space NVMe driver, MSI-X affinity set through the kernel; keep driver thread, queue and buffers on one NUMA node (+5% latency otherwise). |
| T23 User Interrupts | **No (now)** | No mainline kernel support found; hardware is Intel-only. |
| T24 PASID/ENQCMD | **Later** | Useful only with devices that support shared virtual addressing; kernel must program the IOMMU. |
| T25 batching policy | **Yes** | Batch size is a latency knob: size 16 gives 5–6× lower CPU per op but 24 µs versus 11.5 µs mean latency at high load. Make it adaptive per ring. |
| T26 durability | **Yes** | Write-then-fsync as two operations, never O_SYNC; with power-loss-protected SSDs, flush is unnecessary. |
| T29 security lesson | **Yes** | Keep the ring opcode set small (submit, complete, register, notify); do not give ring entries file descriptors or credentials; no kernel-side thread acts with caller credentials. |

---

## 4. Realization gaps

Ranked by (expected benefit × confidence) ÷ effort. "Rust reuse" states what exists today.

**G1. Kernel-side shared-memory I/O rings with capability indices (T1 + T2 + T3-files).**
Evidence: Linux (1.7M IOPS per core; 20M noop/s); io_uring's design is 100% applicable, but no
Rust kernel implements it — Redox's schemev2 copies SQEs through a syscall queue
[CODE src/scheme/user.rs @8d5f77538b], and the Rust io_uring libraries are Linux clients.
*Proposal:* a `uring` kernel object = two mmap'd SPSC rings (64-byte SQE, 16/32-byte CQE) plus a
small registered table whose entries are capabilities; SQEs name table indices. One syscall
(`enter(submit, min_complete, flags)`) that both drains the SQ ring and sleeps. Rings of drivers
are the same object with the roles reversed. Benchmark target: under 100 ns per NOP end to end on
one core. Benefit: high · Confidence: high · Effort: medium.

**G2. Frame-region ownership transfer for network and storage buffers (T5 + T12 + T13 + T14).**
Evidence: 400 Gbit/s with 16 workers and half the memory bandwidth; thresholds ~1 KiB / ~10 KB.
No Rust crate implements the kernel/driver side (AF_XDP and zcrx are C).
*Proposal:* a kernel "frame arena" object: physically contiguous or huge-page-backed, registered
once, split into fixed-size frames; FILL/COMPLETION rings move frame indices between driver,
stack and application; a frame handed to an application is a revoke-protected mapping. Copy when
the payload is below a measured threshold. Benefit: high · Confidence: high · Effort: medium-high.

**G3. IPC fast path with direct switch in Rust, measured in cycles (T11 + T32).**
Evidence: seL4 742–782 cycles per call, 597–644 per reply [DOC]; Redox direct switch exists with
only a code-comment figure. Among the trees I examined, no Rust kernel publishes cycle-level IPC
numbers (other Rust kernels are covered by other researchers — not checked by me).
*Proposal:* implement the seL4 conditions (register message, waiting receiver, valid roots,
priority order) as a direct switch that bypasses the scheduler, and ship a sel4bench-style
harness in the repository as a regression test. Benefit: high (it is on every I/O path) ·
Confidence: high (the design is proven) · Effort: medium.

**G4. User-space NVMe driver with per-core queue pairs and polled completions (T17 + T21 + T22).**
Evidence: passthrough + poll is worth +20% / +21% over io_uring in Linux, and 3.4–3.5× in
scale-up. A Rust user-space NVMe driver of production quality: not identified (unverified).
*Proposal:* one submission/completion queue pair per core, mapped into the driver, doorbells
written by the driver, completions consumed by polling when the queue is busy and by interrupt
when idle; the driver publishes completions into G1 rings so the stack never enters the kernel.
Benefit: high · Confidence: medium-high · Effort: high.

**G5. Adaptive interrupt/poll policy with cheap interrupt delivery (T20).**
Evidence: busy polling removes the benefit of kernel-side poll threads and erases cross-NUMA
queue penalties (14–21% → <1%); an IRQ invoke costs ~1,700 cycles in seL4.
*Proposal:* the kernel exposes per-MSI-X "interrupt objects" that a driver thread waits on with a
timeout; drivers run poll-then-sleep with a tunable busy window (as NAPI and hybrid polling do).
Measure power before making busy polling the default — no power data was found.
Benefit: medium-high · Confidence: medium · Effort: medium.

**G6. File systems answering reads with mapped frames (T15).**
Evidence: FUSE passthrough exists precisely because per-request IPC copying is expensive; Redox
has `ProvideMmap` and `capture_user`. No general-purpose Rust OS has this as the default read
path with measurements. *Proposal:* the read reply carries a frame capability; the kernel maps it
into the reader (copy-on-write for writable mappings); page cache lives in the file system, not
the kernel. Benefit: high for microkernel structure · Confidence: medium · Effort: high.

**G7. Public benchmark suite for I/O and IPC in the repository.**
Evidence: seL4's published per-platform cycle table is the reason its fast path can be trusted;
the io_uring literature shows gains vanish in latency-bound and cached workloads.
*Proposal:* sel4bench-style IPC, ring NOP, pipe, page-grant, NVMe and network micro-benchmarks
run on every change, with results committed. Benefit: enables the no-degradation rule ·
Confidence: high · Effort: low.

---

## 5. Not verified

1. "To FUSE or Not to FUSE" (USENIX FAST 2020) — slowdown range, breakdown: usenix.org returned 404.
2. "Understanding Modern Storage APIs" (SYSTOR 2024) and the CHEOPS 2023 storage-stacks paper —
   ACM DL 403; arXiv IDs not located. No numbers used.
3. Windows IOCP — no documentation or measurement retrieved.
4. FreeBSD io_uring — not in main @371926987733 and no man page on 15.1-RELEASE; the location of
   the port (review, fork) was not found.
5. Fuchsia: pager, blobfs (on-demand paging and decompression), channel costs, port internals.
   The source was not cloned (GitHub credential prompt).
6. netstack3 — repository location, licence, performance. All attempts returned 404.
7. DPDK, SPDK, netmap, IX, Arrakis, mTCP, Seastar numbers — no primary source retrieved.
8. virtio packed rings and mergeable buffers; NVMe PRP/SGL — no specification or measurement read.
9. Btrfs / ZFS / RedoxFS copy-on-write costs; ext4 versus XFS journaling; NOVA; zoned storage (ZNS).
10. Plan 9 name-to-handle lookup; `fuchsia.io` costs; dentry-cache and open costs.
11. futex costs; same-core versus cross-core IPC; cache effects; wakeup latency distributions.
12. DMA copy/compression engines (Intel DSA and similar); "what hardware offers that mainstream
    systems leave unused" — only the UINTR and PASID code facts in T23/T24.
13. Linux baseline figures: syscall, 4 KiB / 1 MiB read-write, open, context switch, TCP/UDP
    throughput and latency, in-tree NVMe IOPS. Section 2 has no rows for them.
14. The numbers extracted from arXiv 2512.04859 came through an automated extraction of the HTML
   full text; spot-check each against the PDF before quoting it in the roadmap. The Oracle paper
   and the SLUB paper were read at abstract level only.
15. io_uring CVE list and the exact container-runtime history (which PR, which runtimes): only the
   present state (kill switch, Moby default-deny profile) was verified.
16. Licences of Rust io_uring client libraries; the Redox kernel licence was not read
   (the kernel tree has a `LICENSE` file; contents not checked).
17. Power consumption of any polling mode — no source retrieved measured it.
18. The XDP paper (CoNEXT 2018) — the repository README lists hardware (Xeon E5-1650 v4, two
   Mellanox ConnectX-5 Ex 100G) but no numbers; its forwarding-rate figure is **[UNVERIFIED]**.

---

## 6. Sources

**Papers / preprints**
- Jens Axboe, "Efficient IO with io_uring", v0.4, 2019-10-15 — https://kernel.dk/io_uring.pdf
- M. Jasny, M. El-Hindi, T. Ziegler, V. Leis, C. Binnig, "High-Performance DBMSs with io_uring:
  When and How to use it", arXiv:2512.04859v3 — https://arxiv.org/abs/2512.04859 ,
  https://arxiv.org/html/2512.04859
- R. Chowdhury, A. Shah, M. Susairaj, A. Agrawal, "io_uring in Oracle Database: A Hybrid Storage
  I/O Architecture at Production Scale", arXiv:2609.22781v1 — https://arxiv.org/abs/2609.22781
- H.-Y. Yang, Y.-T. Lin, "Harvest Season for SLUB: From io_uring vulnerability to Novel
  Sheaf-Based Exploitation Techniques", arXiv:2609.37608v1 — https://arxiv.org/abs/2609.37608
- R. Chowdhury, "uringscope: Portable, Low-Overhead Observability for io_uring",
  arXiv:2606.15137v2 (abstract seen; overhead 0.7–9.9% of throughput on device-bound NVMe) —
  https://arxiv.org/abs/2606.15137
- XDP paper repository (hardware only) — https://github.com/tohojo/xdp-paper
- arXiv API queries used — https://export.arxiv.org/api/query?search_query=ti:io_uring ,
  …search_query=all:io_uring+AND+all:libaio

**Documentation**
- seL4 benchmark results — https://sel4.systems/performance.html (generated 2026-11-30,
  sel4bench-manifest 760f217b)
- AF_XDP — https://docs.kernel.org/networking/af_xdp.html
- MSG_ZEROCOPY — https://docs.kernel.org/networking/msg_zerocopy.html
- Fuchsia port — https://fuchsia.dev/fuchsia-src/reference/kernel_objects/port
- Fuchsia FIFO — https://fuchsia.dev/fuchsia-src/reference/kernel_objects/fifo
- Moby seccomp default profile —
  https://raw.githubusercontent.com/moby/profiles/main/seccomp/default.json
- smoltcp manifest — https://raw.githubusercontent.com/smoltcp-rs/smoltcp/main/Cargo.toml
- FreeBSD man page search (no result) —
  https://man.freebsd.org/cgi/man.cgi?query=io_uring_setup&sektion=2&format=html

**Code (all under `/var/tmp/os-research/repos/`)**
- `e1-linux` @ fe6ff8d5d675c01793b9f051d16055dd4aa75244: read in part — `io_uring/io_uring.c`
  (lines 124–146 and greps), `io_uring/Kconfig`, `io_uring/kbuf.h` (lines 1–80),
  `io_uring/napi.c` (lines 1–60), `io_uring/zcrx.c` (header only),
  `io_uring/memmap.c` (greps), `io_uring/register.c` (grep), `include/uapi/linux/io_uring.h`
  (greps), `Documentation/admin-guide/sysctl/kernel.rst` (io_uring section),
  `Documentation/networking/{af_xdp,napi}.rst` (first 40–75 lines),
  `Documentation/filesystems/fuse/fuse-passthrough.rst` (first 30 lines),
  `drivers/nvme/host/pci.c` (greps); listed or grep-hit only — `io_uring/kbuf.c`,
  `io_uring/uring_cmd.c`, `io_uring/futex.c`, `Documentation/networking/msg_zerocopy.rst`
  (read from docs.kernel.org instead), `drivers/iommu/iommu-sva.c`,
  `arch/x86/include/asm/cpuid/leaf_types.h`, `arch/x86/include/asm/special_insns.h`,
  `arch/x86/kernel/traps.c`
- `e1-sel4` @ 13eeb772e81ae086cb9121977d8d4b6066191efa: read — `src/fastpath/fastpath.c`
  (lines 1–140, plus symbol grep), `include/arch/x86/arch/64/mode/fastpath/fastpath.h`
  (symbol grep); listed only — `src/kernel/thread.c`, `src/benchmark/benchmark_track.c`
- `e1-redox-kernel` @ 8d5f77538b42d4468da5e821b373ac9df512e393 (1208 commits of history):
  `syscall/src/schemev2.rs`, `src/scheme/mod.rs`, `src/scheme/user.rs`, `src/event.rs`,
  `src/scheme/event.rs`; commits 570cdea (2026-08-30), bcbac2f (2026-08-26), 00648f0 (2026-09-13),
  a3596de (2026-11-08), 8f0e965 (2026-11-14), e7f1d42 (2026-11-18)
- `e1-redox` @ 550159880a5b2e8b4cc72925f932c48d2ee7918e: top-level tree only
- `e1-freebsd` @ 371926987733adeef1135a23adce574f27a0e56b: tree listing for `io_uring`
  (no implementation); `https://github.com/freebsd/freebsd-src.git` branch list

**Failed fetches (for the record)**: usenix.org (FAST'20 tarasov pages and PDF, three variants),
dl.acm.org/doi/10.1145/3605783.3614218 (403), github.com/google/netstack3 and its raw Cargo.toml
(404), reviews.freebsd.org search (404), fuchsia.dev blobfs page (404), arXiv id 2307.07995
(unrelated paper — my recollection of the id was wrong and it was discarded).

---

## Addendum — corrections after independent verification (2026-11-30)

Verification report: [`verify/12-efficiency-io.md`](verify/12-efficiency-io.md). Twelve claim
groups were re-checked against primary sources by a second party. Every figure traced to a
source matched verbatim: the six seL4 cycle counts, all ten figures of the PVLDB paper
(arXiv:2512.04859 — "High-Performance DBMSs with io_uring: When and How to use it", Jasny,
El-Hindi, Ziegler, Leis, Binnig, PVLDB 19(9), 2026), the Oracle paper's 29 % and 34 %, the
Redox 64- and 16-byte entries and the ~5 % comment, and the 10 KB threshold. The defects are
in attribution and in negative or "default" statements:

1. **§1.1, the batching ratio.** The paper's prose does say "roughly 5–6×", but its own Table 1
   shows 10,200 cycles for a single read against 5,400 batched — **1.9×**. Quote 1.9×. The
   latency figures (11.51 µs at batch 1, 24.22 µs at 8, 317.51 µs at 256, at a fixed
   1.5 million operations per second) are *write* latency with eight workers.
2. **§1.2, memory bandwidth.** "Halved" is per unit of network throughput: zero-copy
   configurations "typically show equal or higher absolute memory bandwidth".
3. **§1.5, attribution.** "`O_SYNC` is more than twice as slow as write plus fsync" and
   "linking a write and fsync in io_uring offers no improvement" are in the PVLDB paper
   (§3.6), not in the Oracle study.
4. **§1.4 and T29, the seccomp profile.** Moby's profile is `seccomp/default.json` in
   `github.com/moby/profiles`; it names no io_uring rule — it is an allowlist with a default
   action of `SCMP_ACT_ERRNO`, so io_uring falls through to `EPERM`. Linux also has
   `kernel.io_uring_disabled` (0, 1 for unprivileged processes, 2 for all).
5. **§1.1, Redox's lineage.** Commit `8d5f77538b` is the clone's head ("x86/idt: setup backup
   stack for secondary CPUs"), not the ring-buffer commit. The ring buffers are
   `bcbac2f7545c` (2026-08-26, "Allow opt-in direct switching, donating timeslice") and
   `3a02e6b4930` (2026-09-05, "Allow simultaneous write of CQEs and read of SQEs"). The ~5 %
   gain from direct switching is an author's estimate in a code comment carrying a
   "TODO: measure".
6. **§1.2 and §3, what exists.** `netstack3` exists: it is Fuchsia's third network stack
   (`src/connectivity/network/netstack3`), packaged on crates.io by a third party (0.1.0,
   2026-08-13, BSD-2-Clause). Zero-copy receive (`IO_URING_ZCRX`) is compiled in but never
   used by default: it needs explicit registration and `IORING_OP_RECV_ZC`.
7. **§1.7, seL4.** Quote the non-MCS rows of the performance page (generated 2026-11-30):
   the scheduling-context rows on the same page are 1–3 % slower for a call and a reply and
   13–18 % slower for an interrupt invoke. The `fastpath_call` condition is confirmed in
   `src/fastpath/fastpath.c`: a message of at most four registers, no extra capabilities, and
   a receiver already waiting — then a switch with no scheduler call.
