> **Soliton research dossier — study 13 of 15.** Prepared 2026-11-30 by an automated researcher from primary sources; evidence classes are defined in [00-methodology.md](00-methodology.md) §3.3. Nothing was built or run. Two areas came back nearly empty — kernel and system footprint, and runtime footprint — because no source with a stated method could be reached; this is recorded rather than guessed. Independent verification: [verify/13-efficiency-memory.md](verify/13-efficiency-memory.md); any corrections are recorded in the addendum at the end of this file.

# E2 — Efficiency techniques for memory-management speed and memory footprint

Researcher E2 notes for the Soliton architecture study. Written 2026-11-30 (about 85 minutes of work).

Tag legend: **[PAPER url]** peer-reviewed or preprint, numbers quoted from the paper text (PDFs were read by
streaming them through `pdftotext`, never saved or executed); **[DOC url]** official documentation;
**[CODE path:symbol @commit]** read in a source tree, commit recorded; **[CLAIM url]** statement without
independent evidence (vendor README benchmarks are tagged CLAIM with the stated method);
**[INFERRED]** my reasoning, premises stated.

Reading order for the short of time: §1.1–1.5 (huge pages, TLB policy), §1.13–1.14 (allocators), §1.17–1.18
(fork, page sharing), §1.19 (compressed swap), §1.23 (KPTI, PKU), §2 (Linux baselines), §4 (gaps).

Groups in §1 by assigned area: Area 1 (VM mechanics) = §1.1–1.8 · Area 2 (physical memory) = §1.9–1.11 ·
Area 3 (allocators) = §1.12–1.16 · Area 4 (process memory) = §1.17–1.21 · Area 5 (footprint) = §1.22 ·
Area 6 (security) = §1.23 · Area 7 (copying) = §1.24 · Area 8 (runtime footprint) = §1.25.

---

## 0. Scope and method

Scope: techniques for memory-management **speed** and memory **footprint** across the eight assigned areas:
(1) x86-64 virtual-memory mechanics, (2) physical memory management, (3) allocators, (4) process memory,
(5) kernel/system footprint, (6) security versus speed, (7) copying/transformation costs, (8) user-space
runtime footprint. I/O paths and rendering are other researchers' areas and are not covered.

Method:
- Primary documents first. Seven papers were read as text (Ingens OSDI'16, Dune OSDI'12, the mimalloc
  technical report, snmalloc ISMM'19, ERIM Security'19, EPK ATC'22) plus kernel.org documentation and
  vendor READMEs (zstd, lz4, xxHash, BLAKE3, mimalloc, snmalloc).
- Source trees were read, never built: a blobless, sparse clone of Linux (`mm/`, `arch/x86/mm/`,
  `Documentation/{mm,arch/x86,admin-guide/mm,admin-guide/hw-vuln}`, `include/linux`, `include/asm-generic`)
  at commit `fe6ff8d5d675c01793b9f051d16055dd4aa75244` (2026-11-29, "Linux 7.4-rc5"); `microsoft/mimalloc`
  at `bc44251a1198409399bca17e319914795e8903d1`; `microsoft/snmalloc` at
  `7cf6017b6481bf59c4a9a45033abb028025af70e`; `redox-os/kernel` at `8d5f77538b42d4468da5e821b373ac9df512e393`.
- Crate metadata (version, date, licence, downloads) was read from the `crates.io` JSON API on 2026-11-30 for
  three crates (`talc`, `mimalloc`, `buddy-alloc`).
- Limits that shaped the result: WebFetch cannot read PDFs, so PDFs were streamed to `pdftotext` and grepped;
  the web-search backend was rate-limited for roughly half the queries; several guessed URLs (USENIX HotOS'19
  fork paper, Retbleed paper, `sans-subtoken/talc`) returned 404 or HTML. Areas where no primary number could
  be obtained are listed in §5 rather than filled from memory.

---

## 1. Technique catalogue

Each entry: problem · mechanism · measured evidence (table) · realizations · contested aspects.

### 1.1 Large pages (2 MiB / 1 GiB) for TLB reach

**Problem.** With 4 KiB pages a last-level-TLB miss costs a page walk and large or poorly local working sets
miss constantly. On a workload designed to miss on nearly every access the walk cost 35.8 cycles on Linux
(Dune, below). In a virtualised setting the guest walk adds to the extended-page-table walk: SPEC 429.mcf
spent 47.5 % of execution time in page walks (24.2 % EPT + 23.3 % guest page table) versus 4.2 % without
the two-level translation [PAPER Ingens].

**Mechanism.** One TLB entry covers 2 MiB (PMD) or 1 GiB (PUD) instead of 4 KiB: reach per entry ×512 or
×262144, one walk covers 512 pages, page-table memory shrinks by the same factor (§1.6), and the number of
faults needed to populate a mapping drops proportionally.

| result | conditions | source |
|---|---|---|
| SVM in a VM 1.30× with synchronous promotion, 1.02× with asynchronous-only promotion ("turns a 30 % speedup into a 2 % speedup") | Ingens, 2× Xeon E5-2640 v3 2.60 GHz (Haswell), 64 GB | [PAPER https://www.usenix.org/conference/osdi16/technical-sessions/presentation/kwon] |
| speedups between 1.04× and 1.43× for Redis and 429.mcf depending on which of host/guest use huge pages (Table 6); "up to 53 %" when both host and guest use huge pages | same machine | [PAPER same] |
| Dune sandbox vs. native Linux "nearly identical (within 0.1 %)" once large pages were used in both; EPT walk penalty gone | Xeon E3-1230 v2, 3.3 GHz, SPEC2000 | [PAPER https://www.usenix.org/system/files/conference/osdi12/osdi12-final-117.pdf] |
| L2 sTLB = 1536 entries | Xeon Gold 6138 (Skylake-SP) | [PAPER https://www.usenix.org/system/files/atc22-gu-jinyu.pdf] |
| mTHP: "Page faults are significantly reduced (by a factor of e.g. 4, 8, 16, etc), but latency spikes are much less prominent" because less memory is cleared per fault | kernel doc | [DOC https://docs.kernel.org/admin-guide/mm/transhuge.html] |

**Cost (the reason this is contested).** Memory bloat and fault latency, quantified in §1.2: Redis in a VM
grew from 12.2 GB to 20.7 GB under Linux THP; MongoDB used 23 % more [PAPER Ingens]. The kernel document
itself warns: "An application may mmap a large region but only touch 1 byte of it, in that case a 2M page
might be allocated instead of a 4k page for no good" [DOC transhuge].

**Realizations.** Linux: THP, mTHP, khugepaged, hugetlbfs (`mm/huge_memory.c`, `mm/khugepaged.c` @fe6ff8d5d675);
FreeBSD superpages; Windows large pages; Ingens (research prototype, not merged upstream as such). Rust
realization of the *promotion policy*: none found (see §4 G1).

**Contested.** Benefit depends entirely on working-set size and TLB reach; on a desktop-sized heap (tens to
hundreds of MiB with a 1536–2048-entry L2 TLB) the 4 KiB reach is already 6–8 MiB, so the gain is real only
for large heaps, VMs and GPU/import buffers [INFERRED: 1536 entries × 4 KiB = 6 MiB, premises from EPK
hardware description]. Vendors of latency-sensitive software recommend disabling THP — not verified here.

### 1.2 Huge-page promotion policy: manage contiguity as a first-class resource (Ingens)

**Problem.** Greedy promotion (Linux-style "always") converts free contiguity into half-empty huge pages:
bloat, unfair allocation across processes/VMs ("VM2 is 24 % slower than VM3"), and synchronous compaction in
the fault path that hurts tail latency.

**Mechanism.** Per-region utilization bitmaps (512 bits per 2 MiB region) and accessed-bit history; promote
only when a region is at least 90 % utilized (so bloat is bounded by 1/0.9); demote instantly when the owner
frees enough of a region; sample access bits instead of scanning all pages; compact proactively in batches in
the background, never in the fault path.

| result | conditions | source |
|---|---|---|
| "reduction of memory bloat from 69 % to less than 1 %" (Redis 20.7 GB → 12.2 GB level); "Ingens bloats by just 0.8 %" | Redis in a VM, 2 million 8 KB keys then 70 % deleted | [PAPER Ingens, URL as §1.1] |
| Cloudstone throughput +18 %, 90th-percentile tail latency −41 % | web workload, fragmented memory | [PAPER same] |
| "slowdowns of Ingens on real workloads average 1 %"; prototype adds 0.7 % overhead | all workloads | [PAPER same] |
| access-bit tracking worst-case microbenchmark −29 %, reduced to 8 % with sampling-based scanning; background CPU: access-bit tracking 11.4 %, proactive compaction 1.3 % | worst case | [PAPER same] |
| KVM page sharing vs. huge pages: "Linux saves 9.2 % of memory but slows down the programs by 6.8–19 %"; Ingens saves 71.3 % of that saving with 1.5–2.6 % slowdown | three concurrent SVM VMs, 3 GB | [PAPER same] |
| compaction "begins to fail at 810 MB" of targeted free memory | same | [PAPER same] |

**Realizations.** Research only (Ingens). Linux ships pieces: `defrag` modes where `madvise` is the default and
`defer`/`defer+madvise` move compaction to background, mTHP sizes, `shrink_underused`, khugepaged with
`max_ptes_none` [DOC transhuge]. No Rust realization.

**Contested.** Utilization tracking needs hardware accessed bits plus scanning; prediction error "under 3 %"
but "random access patterns (e.g. Redis, MongoDB) can yield higher error" [PAPER Ingens].

### 1.3 Multi-size transparent huge pages (mTHP)

**Problem.** All-or-nothing 2 MiB granularity forces the bloat-versus-reach choice of §1.1.

**Mechanism.** Intermediate sizes (16 KiB … 1 MiB on x86-64) chosen per VMA size class; sysfs
`enabled = always|inherit|madvise|never` per size; default "PMD-sized hugepages have enabled="inherit" and all
other hugepage sizes have enabled="never"" [DOC transhuge]. Boot example from the doc:
`thp_anon=16K-64K:always;128K,512K:inherit;256K:madvise;1M-2M:never`.

| result | conditions | source |
|---|---|---|
| faults ÷4…÷512 with "much less prominent" latency spikes | kernel doc | [DOC https://docs.kernel.org/admin-guide/mm/transhuge.html] |

Independent measurements of mTHP gains were **not found** in this pass (search backend rate-limited). No
Rust realization (it is a kernel policy).

### 1.4 TLB invalidation policy: INVLPG versus full flush, batching, lazy mode

**Problem.** Every unmap/remap/protection change must invalidate stale TLB entries, on every CPU that may hold
them (shootdown IPIs).

**Mechanism.** (a) Per-page `INVLPG` below a threshold, full flush above it. (b) Batch all invalidations of one
unmap range into one IPI round (Linux `mmu_gather`; not read in this pass). (c) Lazy-TLB mode: kernel threads
run on the previously loaded user mm and flush at the next switch instead of by IPI. (d) Defer a flush of an
address space that is not currently loaded on this CPU until it is switched in.

| result | conditions | source |
|---|---|---|
| threshold `tlb_single_page_flush_ceiling = 33` pages; "Each single flush is about 100 ns, so this caps the maximum overhead at _about_ 3,000 ns"; 33 covers "at least 95 % of allocations" | Linux x86-64, comment in source | [CODE e2-linux/arch/x86/mm/tlb.c:init_flush_tlb_info, tlb_single_page_flush_ceiling @fe6ff8d5d675] |
| "There is essentially no 'right' point to choose"; "balancing the cycles you spend doing invlpg with the cycles that you spend refilling the TLB later"; "The larger the TLB, the more collateral damage we do with a full flush" | kernel doc, method verified on i5-3320M | [DOC https://docs.kernel.org/arch/x86/tlb.html] |
| skip IPIs to CPUs in lazy-TLB mode "If no page tables were freed"; must IPI them when page tables are freed | source | [CODE tlb.c:__flush_tlb_multi @fe6ff8d5d675] |
| user-PCID flush deferred: "We can delay this until the next time we switch to it" | source | [CODE tlb.c:invalidate_user_asid @fe6ff8d5d675] |

**Realizations.** Linux, FreeBSD, Windows all batch and threshold. In a new kernel this is pure design work.

**Contested.** The 100 ns figure is a code comment, not a cited measurement [CODE]. The threshold is
per-architecture tuning and hardware-dependent.

### 1.5 Address-space identifiers (PCID/ASID) and hardware-broadcast invalidation

**Problem.** A CR3 write without PCID flushes the whole TLB at every context switch and (with KPTI) at every
kernel entry/exit.

**Mechanism.** Tag TLB entries with a 12-bit ASID; switch address space without flush; recycle ASIDs with a
generation counter when the 4 k (2 k with KPTI) space is exhausted. Newer AMD parts add `INVLPGB`/`TLBSYNC`,
a broadcast invalidation that replaces the IPI.

| result | conditions | source |
|---|---|---|
| "x86 has 4k ASIDs (2k when compiled with KPTI), but the largest x86 systems have over 8k CPUs"; global ASIDs are given to processes "active on 4 or more CPUs simultaneously" with frequent flushes | Linux 7.4-rc5 | [CODE tlb.c:consider_global_asid @fe6ff8d5d675] |
| `INVLPGB` flushes are "kicked off asynchronously", followed by `TLBSYNC`; with PTI both the kernel and the user PCID must be flushed | source | [CODE tlb.c:broadcast_tlb_flush @fe6ff8d5d675] |
| with tagged TLB, "context switch time is 3× faster" than processes (sthreads) | Dune | [PAPER Dune, URL as §1.1] |
| without PCID "each syscall, interrupt or exception flushes the TLB"; with PCID the user-PCID flush is deferred to exit to userspace | PTI document | [CODE e2-linux/Documentation/arch/x86/pti.rst @fe6ff8d5d675] |

**Realizations.** Linux (PCID and INVLPGB paths read in `tlb.c` @fe6ff8d5d675); other general-purpose OSes
use ASIDs as well (from memory, not verified). No Rust kernel realization identified in this pass.

### 1.6 Page-table memory per gigabyte (arithmetic)

[INFERRED — pure arithmetic from the x86-64 4-level format: 512 entries of 8 bytes per 4 KiB table page]

| page size | leaf tables per GiB | page-table bytes per GiB mapped | fraction |
|---|---|---|---|
| 4 KiB | 512 PTE pages | 2 MiB + 4 KiB (one PMD page) ≈ 2.004 MiB | 0.199 % |
| 2 MiB | — | 4 KiB (one PMD page) + 8 B PUD slot | 0.0004 % |
| 1 GiB | — | 8 bytes | ~10⁻⁹ |

Consequences: (i) page tables cost 2 MiB per GiB of *populated* 4 KiB mapping, so a 4 GiB heap costs ~8 MiB
of tables; (ii) sparse mappings cost a full 4 KiB page per level per isolated region (three pages for one
lonely 4 KiB mapping: PUD, PMD, PTE); (iii) PTI adds "an additional 4k per process" (order-1 PGD) and a
2 MiB `cpu_entry_area` once per kernel [CODE Documentation/arch/x86/pti.rst @fe6ff8d5d675]. A 5-level
paging machine adds one more level per 512 GiB.

### 1.7 Cost of a page fault and of a trap (what the handler itself costs)

| result | conditions | source |
|---|---|---|
| page fault 2,687 cycles (≈ 0.81 µs at 3.3 GHz [INFERRED]) — "fault in a pre-zeroed memory page by the kernel" | Linux 3.2, Xeon E3-1230 v2 (Ivy Bridge) 3.3 GHz, 16 GB, frequency scaling disabled | [PAPER Dune] |
| SIGSEGV delivery for a page fault ("trap") 2,821 cycles; a hardware exception delivered to user mode 587 cycles (Dune) | same | [PAPER Dune] |
| `getpid` round trip 138 cycles; `syscall`+`sysret` "about 150 cycles" | Linux 3.2 / Linux-KVM 4.19.88, Xeon Gold 6138 at 2.0 GHz | [PAPER Dune] / [PAPER EPK] |
| page walk 35.8 cycles per last-level-TLB miss (86.4 with EPT in Dune) | random page-aligned walk over 2^16 pages, performance-counter cycles ÷ memory references | [PAPER Dune] |

Reading [INFERRED]: the round trip (trap, save state, dispatch, return) is about as expensive as the whole
fault; the mapping work is small when a frame is ready. A fault that must also clear a 2 MiB page costs
75–120 µs of pure zeroing at 17–28 GB/s per core (bandwidths in §1.24), i.e. 100× the 4 KiB fault — the
origin of THP latency spikes, before any compaction.

### 1.8 Skipping the page-table copy at fork for reconstructible mappings

**Problem.** `fork` copies every present PTE of the parent and write-protects it; cost grows with the parent's
resident memory.

**Mechanism.** Linux 7.4 does not copy PTEs for VMAs whose contents a later fault can rebuild (file-backed
shared/private-read-only mappings without anonymous rmap): "Fork becomes much lighter when there are big shared
or private readonly mappings. The tradeoff is that copy_page_range is more efficient than faulting."
[CODE e2-linux/mm/memory.c:vma_needs_copy, copy_page_range @fe6ff8d5d675]. Opt-in `VM_COPY_ON_FORK` keeps the
copy. No measurement of the gain is in the source comment — **not verified**.

### 1.9 Physical memory: buddy allocator plus per-CPU page lists with batched refills and frees (PCP)

**Problem.** A single zone lock on every 4 KiB page allocation/free does not scale and destroys cache locality
of freshly freed pages.

**Mechanism.** Buddy allocator per zone/NUMA node for coalescing; per-CPU lists in front of it; refill/free in
batches so the zone lock is taken once per `batch` pages.

| result | conditions | source |
|---|---|---|
| batch = min(~0.025 % of zone, 256 KiB), "striking a balance between allocation latency and zone lock contention"; clamped to 2ⁿ−1 because a power of two "can end up with … suboptimal cache aliasing properties" | Linux 7.4-rc5 source | [CODE e2-linux/mm/page_alloc.c:zone_batchsize @fe6ff8d5d675] |
| per-CPU high watermark = max(total_pages / (node CPUs + 1), 4 × batch), then adapted at run time (`high_min`, `high_max`, `alloc_factor`), kept below the per-CPU data-cache slice | source | [CODE page_alloc.c:6258-6269, 6410-6426 @fe6ff8d5d675] |

Measured benefit of PCP versus no-PCP on modern hardware: **not found in this pass** (the classic scaling
studies predate NUMA hardware). Redox's kernel has a plain buddy frame allocator with a bump fallback
[CODE e2-redox-kernel/rmm/src/allocator/frame/buddy.rs:296 lines, bump.rs:79 lines @8d5f77538b42], i.e. one
byte of usage metadata per 4 KiB page (0.024 %) and no per-CPU layer [INFERRED from `BuddyUsage(u8)`].

**Realizations.** Linux (code read); FreeBSD and Windows have per-CPU page caches as well (from memory, not
verified). Rust crates: `buddy-alloc` 0.6.0 (MIT, 2024-10-15,
553 k downloads, "for no-std Rust, used for embedded environments", repo `jjyr/buddy-alloc` — crates.io API),
Redox `rmm`. No Rust crate found that provides the per-CPU cache + batching layer for a many-core kernel.

### 1.10 NUMA placement and memory tiering

| statement | source |
|---|---|
| System default policy is "local allocation" (first touch) once the system is "up and running", interleave during boot; `MPOL_BIND` / `MPOL_PREFERRED` / `MPOL_INTERLEAVE` per task/VMA; page migration via `mbind()` since 2.6.16 | [CODE Documentation/admin-guide/mm/numa_memory_policy.rst @fe6ff8d5d675] |
| Tiers are ordered by an abstract distance ("adistance") derived from HMAT/CDT performance; `node_is_toptier()`; "For now we can have 4 faster memory tiers with smaller adistance"; demotion chooses a target from the next tier and uses CPU-PID hotness information for slow-tier folios | [CODE e2-linux/mm/memory-tiers.c @fe6ff8d5d675] |

Measured first-touch versus explicit-placement gains, automatic-balancing numbers, and CXL demotion/promotion
latencies: **not verified** (the tiering user document was not in the sparse checkout and the web copy 404'd).
No Rust realization known.

### 1.11 Hardware memory compression (CRAM / compressed CXL)

- An RFC "Private Memory Nodes (w/ Compressed RAM)" by Gregory Price (Meta), v4 of 27 patches posted
  2026-02-22, proposes `N_MEMORY_PRIVATE` nodes whose memory is buddy-managed but unreachable to normal
  allocation; pages arrive only through reclaim/demotion and are **write-protected on arrival**; a write faults
  and promotes the page to DRAM, so "writes can never cause runaway compression ratio loss". The stated core
  problem: "Compressed RAM has a serious design issue: Its capacity is a lie. A compression device reports
  more capacity than it physically has." The CRAM service is "~350 functional lines of code"; a relaxed
  read-only design would cost "32MB of DRAM per 1TB of CRAM". **No performance numbers** in the article.
  [CLAIM https://lwn.net/Articles/1059885]
- LPC 2026 talk (5 Oct 2026, same author): `mm/cram.c` "achieves near-native performance to DRAM under
  TAOBench and FIO benchmarks" — speaker's statement, slides not read. [CLAIM https://lpc.events/event/20/contributions/2424]
- Press/forum figures ("452× faster than zram") appear only in secondary posts and are **not verified**.

Applicability to a desktop OS today is low (devices are CXL-specific and rare); the *design* lesson is
portable: treat compressed memory as a tier that accepts only cold, read-mostly pages, and bound the
compression ratio by construction.

### 1.12 Kernel object allocators (slab / SLUB / magazine / TLSF)

**Problem.** Allocating kernel objects from the page allocator directly wastes memory (one page per object)
and time (zero reuse of warmed caches).

**Mechanism.** Caches per object size/type; slabs of one size class; per-CPU arrays so alloc/free are lockless
on the fast path (SLUB: "a slab allocator with low overhead percpu array caches and mostly lockless freeing of
objects to slabs in the slowpath" [CODE e2-linux/mm/slub.c header @fe6ff8d5d675]); magazines as stacked
per-CPU batches of objects (Solaris); TLSF: O(1) alloc/free with a two-level bitmap fit list, built for
hard real-time; small kernels: Redox's kernel heap is `linked_list_allocator = "0.9.0"` with
`KERNEL_HEAP_SIZE = 1 MiB` plus the `slab` crate for typed objects [CODE e2-redox-kernel/Cargo.toml,
src/allocator/mod.rs @8d5f77538b42].

Measured comparisons between slab/SLUB/magazine/TLSF on modern hardware: **not found in this pass** (the SLUB
and magazine papers are design papers; Bonwick 1994/2001 and Maszano 2004 were not fetched). SeL4's model
(no kernel heap: memory is handed out as untyped capabilities and retyped by user level) was not read here
(another researcher covers seL4).

### 1.13 User-space allocator: mimalloc — sharded page-local free lists, thread-free lists, deferred frees, eager purge

**Mechanism.** (1) One free list per mimalloc *page* (64 KiB of one size class) instead of one per size class,
so allocations close in time are close in memory; (2) a second free list per page for frees from other threads
(a single CAS, no lock); (3) maintenance deferred to a "generic" slow path invoked once per N allocations;
(4) a full-page list with a delayed-free signal so a cross-thread free into a full page is signalled once;
(5) when a page becomes empty its memory is reset/decommitted to the OS immediately; (6) no bump pointer.

| result | conditions | source |
|---|---|---|
| redis +7 % vs tcmalloc, +14 % vs jemalloc, "with similar peak memory" | 16-core AMD EPYC 7000 @2.5 GHz (r5a.4xlarge), 128 GB ECC; also 4-core Xeon W2123 @3.6 GHz | [PAPER https://www.microsoft.com/en-us/research/wp-content/uploads/2019/06/mimalloc-tr-v1.pdf] |
| cache-scratch "more than 18× faster than jemalloc and tcmalloc"; xmalloc-testN +48 % over next best (snmalloc); sh8benchN >36 %; sh6benchN >2.5× | same | [PAPER same] |
| replacing one global free list by per-slab sharded free lists in the Lean compiler: "performance improvements of over 25 %" on some benchmarks (large data structures, 1 GiB heap) | Lean compiler experiment | [PAPER same] |
| bump-pointer variant "consistently about 2 % worse" (two unpredictable conditionals in the fast path) | all benchmarks | [PAPER same] |
| without the delayed-free-once optimisation "xmalloc-test is 30 % slower" | xmalloc-testN | [PAPER same] |
| secure variant (guard page between every mimalloc page, randomised free-list init, XOR-encoded free lists): "on average about 3 % slower" in the 2019 report; README 2026: "usually around 10 % on average" | benchmark suite | [PAPER same] / [CODE e2-mimalloc/readme.md @bc44251a1198] |
| bounded space overhead "~0.2 % meta-data" | README | [CODE readme.md] |
| SPEC 2017: slightly slower than tcmalloc/jemalloc/snmalloc on omnetpp and xalancbmk | report | [PAPER same] |

**Realizations.** C: `microsoft/mimalloc` (MIT, v3 current, commit `bc44251a1198`, 2026-11-24). Rust: crate
`mimalloc` 0.1.52 (MIT, 2026-05-22, 83.8 M total downloads, 53 versions since 2019, repo
`purpleprotocol/mimalloc_rust`) — a C binding, not `no_std` [crates.io API]. No pure-Rust implementation of
this design was found.

**Contested.** The gains are largest on allocation-stress and cross-thread-free microbenchmarks; on real
programs they are 7–14 % (redis) and "a tad" on cfrac/espresso. SpecBench regressions exist (above).

### 1.14 User-space allocator: snmalloc — message-passing remote frees, 64 bits of metadata per slab

| result | conditions | source |
|---|---|---|
| "just 64-bits of meta-data are sufficient for each 64 KiB slab" (0.012 %), versus 512 bytes for a conventional bitmap | design paper | [PAPER e2-snmalloc/snmalloc.pdf @7cf6017b6481, ISMM '19] |
| local free "does not require any synchronising operations"; remote free "does not take any locks" and "enables 1000s of remote deallocations to be performed with only a single atomic operation"; "just two branches on the fast path for malloc (On Linux compiled with Clang)" | README | [CODE e2-snmalloc/README.md @7cf6017b6481] |
| remote deallocation routed through a temporal radix tree, k = 6 → 64 buckets; free lists kept in the free memory of the slabs | paper | [PAPER snmalloc.pdf] |

Benchmark numbers from the paper body were **not extracted** (only design statements were grepped); the
mimalloc report above lists snmalloc as the next-best on xmalloc-testN and one of only two allocators with no
severe underperformance case. Hardened variant exists (randomisation, out-of-band metadata, encoded
in-band metadata) [CODE README.md].

**Realizations.** C++ header-only (Microsoft, MIT). Rust: `snmalloc-rs` crate, MIT, in-tree at
`e2-snmalloc/snmalloc-rs/` [CODE snmalloc-rs/Cargo.toml @7cf6017b6481]; features include `build_cc` (cc instead
of cmake), `check`, `lto`, `notls`; version number not read.

### 1.15 Other allocators and the Rust crate landscape

- jemalloc / tcmalloc / glibc ptmalloc / harden_malloc: referenced as comparison baselines in the mimalloc
  report (above). harden_malloc's design (isolated size-class arenas, default 128-byte spacing, random
  placement, optional -32 KiB spacing) was **not read** in this pass.
- Rust crates, metadata read from the crates.io API on 2026-11-30:
  - `talc` 5.1.1 — MIT, updated 2026-09-09, 2.78 M downloads (1.19 M recent), "A fast and flexible allocator
    for no_std and WebAssembly", repo `github.com/SFBdragon/talc` (the old `sans-subtoken` URL is dead).
  - `buddy-alloc` 0.6.0 — MIT, 2024-10-15, 553 k downloads, embedded/no-std buddy allocator.
  - `mimalloc` 0.1.52 — MIT, C binding (above).
- `bumpalo` 3.20.4 — "A fast bump allocation arena for Rust", `no_std` by default, meant for "phase-oriented
  allocations", reset by moving the bump pointer back (mass deallocation "extremely fast"; `Drop` is not run
  unless values are wrapped) [DOC https://docs.rs/bumpalo]; licence not shown on that page (MIT OR Apache-2.0
  from memory).
- `lz4_flex` 0.14.2 — "Pure Rust, high performance implementation of LZ4 compression"; `safe-encode`/`safe-decode`
  on by default, `no-default-features` for "maximum performance"; for `no_std` "only the block format is
  supported" [DOC https://docs.rs/lz4_flex]; no speed numbers or licence on that page.
- `zstd` 0.14.5 — "Rust binding to the zstd library" (C libzstd); optional `rust-backend` feature on
  libzstd-rs-sys, marked "Experimental"; `thin` builds "a smaller C library, at some cost in speed and error
  reporting" [DOC https://docs.rs/zstd].
- `blake3` 1.8.8 — "The official Rust implementation of the BLAKE3 cryptographic hash function"; `rayon` and
  `mmap` features off by default [DOC https://docs.rs/blake3].
- Known only from memory (**not verified**): `typed-arena`, `esi-alloc` (TLSF), `slabmalloc` (slab design after
  snmalloc), `dlmalloc`, `hmalloc` (hardened), `charlotte` (embedded), `good_memory_allocator`, `kalloc`,
  `ruzstd`, `crc32fast`, `xxhash-rust`. Licences and maturity must be checked before use.

### 1.16 Per-thread heaps and arenas for steady-state processing

**Problem.** Contention and false sharing on a global heap; fragmentation from long-lived mixed workloads;
per-object free cost in frame-like workloads where a whole batch dies at once.

**Mechanism.** Heap per thread or per worker; a whole heap/arena freed in one operation (bump or arena
reset); first-class heaps for different object kinds (mimalloc v3: "true first-class heaps where one can
allocate in a heap from any thread"; "A heap can be destroyed at once instead of deallocating each object
separately") [CODE e2-mimalloc/readme.md @bc44251a1198]. snmalloc's local alloc/free with no synchronisation
(§1.14). Evidence: the xmalloc-testN and cache-scratch results in §1.13 (up to 18× over jemalloc/tcmalloc on
a false-sharing stress test). A comparable rule exists in the owner's Lumen project
instructions (ADR-010 Phase 5: "primitive stream and instance ring are fixed-capacity; a steady UI frame
allocates nothing") [CLAIM, project instructions, not measured here]; the GUI-stack researcher owns that
evidence.

### 1.17 Process creation: fork + copy-on-write versus spawn versus template cloning

| result | conditions | source |
|---|---|---|
| Dune sthreads (recycled from a pool, tagged TLB) "created 40× faster than processes and the context switch time is 3× faster"; earlier Wedge (no tagged TLB) 12× with no switch gain | Dune test machine | [PAPER Dune] |
| Linux 7.4 skips PTE copying at fork for reconstructible VMAs (mechanism only, no number) | source | [CODE mm/memory.c:vma_needs_copy @fe6ff8d5d675] |

Measured fork/exec/posix_spawn/Zygote costs on modern Linux: **not verified** (the HotOS'19 "A fork() in the
road" PDF URL failed; no other primary source was reached). What the source establishes is the mechanism:
fork must duplicate every present anonymous PTE and write-protect both copies, so its cost is proportional to
the parent's resident memory [INFERRED from `copy_page_range`]; a template process (Zygote-style fork of a
pre-initialised runtime) pays that once per spawn but shares all clean pages of the template.

### 1.18 Page sharing: same-page merging (KSM)

**Mechanism.** A daemon scans registered VMAs (`madvise(MADV_MERGEABLE)`), hashes pages, merges identical
anonymous pages into one write-protected copy (COW on write). "It only merges anonymous (private) pages,
never pagecache (file) pages." [DOC https://docs.kernel.org/admin-guide/mm/ksm.html]

| result | conditions | source |
|---|---|---|
| defaults `pages_to_scan` 100, `sleep_millisecs` 20 (≤ 5,000 pages/s ≈ 19.5 MiB/s upper bound [INFERRED]), `run` 0, `merge_across_nodes` 1, `use_zero_pages` 0; advisor: `advisor_max_cpu` 70 %, target scan time 200 s, 500–30,000 pages | kernel doc | [DOC same] |
| "KSM's scans may use a lot of processing power: some installations will disable KSM for that reason" | doc | [DOC same] |
| each scanned page needs an `rmap_item`; if `ksm_rmap_items / ksm_merging_pages` "exceeds 64 on 64-bit", the policy "should be dropped" (profit ≈ 0 or negative) | doc | [DOC same] |

Measured savings on desktop-like workloads (Difference Engine, etc.): **not verified** in this pass. No Rust
realization known. For Soliton: the capability to share identical pages is most valuable right after a
template fork (§1.17), where the sharing is known a priori and needs no scanner — COW fork already gives it.

### 1.19 Compressed swapping (zram / zswap)

**Mechanism.** Compress evicted pages into RAM (zram block device or zswap pool backed by zsmalloc);
same-filled pages stored as an 8-byte pattern; incompressible pages stored raw; optional writeback to a real
device; optional recompression of idle pages with a stronger algorithm.

| result | conditions | source |
|---|---|---|
| "There is little point creating a zram of greater than twice the size of memory since we expect a 2:1 compression ratio"; zram "uses about 0.1 % of the size of the disk when not in use" | kernel doc | [DOC https://docs.kernel.org/admin-guide/blockdev/zram.html] |
| algorithms lzo, lz4, lzo-rle, lz4hc, zstd, deflate; one primary + up to 3 secondary with `recompress type=idle/huge/huge_idle threshold=`; same pages "No memory is allocated"; `writeback_batch_size` default 32 | doc | [DOC same] |
| zswap: same-filled pages stored with "compressed length … zero"; pool grows on demand (zsmalloc); shrinker off by default; writeback disable per cgroup; incompressible pages risk "reclaim inefficiency" | doc | [DOC https://docs.kernel.org/admin-guide/mm/zswap.html] |
| zsmalloc: 255 size classes, similar classes merged, zspage chains sized per class to limit fragmentation | doc | [CODE Documentation/mm/zsmalloc.rst @fe6ff8d5d675] |
| Silesia corpus, i7-9700K, lzbench: lz4 ratio 2.113 at 780 MB/s compress / 5,060 MB/s decompress; zstd -1 ratio 2.896 at 510 / 1,550 MB/s; zstd --fast=4 ratio 2.146 at 665 / 2,050 MB/s | vendor READMEs | [CLAIM https://github.com/lz4/lz4] [CLAIM https://github.com/facebook/zstd] |

Derived [INFERRED from those speeds]: compressing one 4 KiB page costs ≈ 5.3 µs (lz4) or ≈ 8.2 µs (zstd -1);
decompressing one page ≈ 0.8 µs (lz4) or 2.7 µs (zstd); one core can compress ≈ 1.5 GB/s with lz4. A swap-in
from compressed memory is thus a few microseconds against ≈ 100 µs for a device read (device figure not
verified), i.e. compressed swap trades ~2× memory for CPU, not for latency. The kernel's own "2:1" expectation
is for whole-system page contents; page-cache-like text compresses closer to 3:1 (Silesia ratios above).

No Rust realization of a zram/zswap-like pager plus compressed-pool allocator was found (compression
libraries: §1.15).

### 1.20 User-space demand paging (pager APIs, userfaultfd)

**Mechanism.** Page faults on registered ranges become messages to a user-space manager, which supplies the
contents (file read, decompression, copy from a template, network fetch). Linux userfaultfd: "Userspace
creates a new userfaultfd, initializes it, and registers one or more region(s)"; "runtime load never takes
the mmap_lock for writing"; unprivileged use with `UFFD_USER_MODE_ONLY` traps user-mode faults only
[CODE Documentation/admin-guide/mm/userfaultfd.rst @fe6ff8d5d675]. Dune shows the lower bound of what a
trap-to-handler path can cost when the handler is in the same protection domain: hardware exception 587 cycles
versus 2,821 for a signal (§1.7). Fuchsia's pager documents were **not fetched** (other researcher has the
Fuchsia clone). Measured userfaultfd fault costs: **not verified**.

Realization status: known solution (Fuchsia pager, userfaultfd, Inferno/Oberon-style pagers, L4 pagers); no
Rust kernel-side pager framework was identified in this pass.

### 1.21 Fixed per-process overhead

Verified pieces: page-table top level 4 KiB (order-0 PGD) + 4 KiB more under PTI, per-process PMD/PUD pages
per used region, 2 MiB `cpu_entry_area` once per kernel [CODE Documentation/arch/x86/pti.rst @fe6ff8d5d675].
Not verified: kernel stack size (Linux x86-64 uses 16 KiB — from memory), `task_struct`, `mm_struct`, VMA
count per typical process, runtime thread stacks. → §5.

**Dynamic versus static linking (page sharing).** No measured footprint comparison was obtained in this pass.
[INFERRED] Each statically linked process carries its own copy of every library's text and read-only data; with
one shared build of a position-independent library, N users share one copy of the clean pages, so the saving is
(N − 1) × library text size, at the price of a dynamic loader, symbol resolution and position-independent code.
For Soliton's relibc-based system processes the open question is whether relibc is one shared object or linked
into every process; the number has to be measured (size of relibc and of the Rust runtime per process).
Checkpoint/restore and snapshot designs (CRIU and similar): **not verified**.

### 1.22 Kernel and system footprint

**No primary figure was obtained in this pass.** Weak secondary data only: a VM benchmark reports Alpine
Linux 3.18 at ~120 MB memory after boot (method unstated) [CLAIM, URL from search summary only]; Alpine's
wiki Requirements page gives minimum RAM per install type [not read]; forum posts report Linux Mint 21 desktops
at 6.9–8 GB after boot [CLAIM forum thread]. Binary sizes of seL4 / NOVA / L4 / Redox / Hermit / SerenityOS /
Haiku and what dominates desktop memory (page cache, GPU buffers, fonts, runtimes) were **not measured or
found** with a traceable method. What this pass *can* state from code: Redox kernel heap is a fixed 1 MiB
[CODE src/allocator/mod.rs @8d5f77538b42]; libDune was 5,898 SLOC (not a footprint figure) [PAPER Dune].

### 1.23 Security versus speed — KPTI, PKU, CET, canaries

| result | conditions | source |
|---|---|---|
| PTI memory: order-1 PGD (+4 KiB per process), 2 MiB `cpu_entry_area`; CR3 switches "on the order of a hundred cycles … at every entry and exit"; global pages lost: "The actual loss of performance is very small, however, never exceeding 1 %"; without PCID "each syscall, interrupt or exception flushes the TLB" | kernel document | [CODE e2-linux/Documentation/arch/x86/pti.rst @fe6ff8d5d675] |
| `WRPKRU` "11–260 cycles on current Intel CPUs"; ERIM overhead "0.07 % to 1.0 % per 100,000 switches/s on a 2.6 GHz CPU", "at most 4.8 % on the throughput of NGINX" | ERIM | [PAPER https://www.usenix.org/system/files/sec19-vahldiek-oberwagner_0.pdf] |
| alternatives: address-space switch ≈ 1 µs (≈ 10 % at 100 k switches/s); EPT+VMFUNC up to 14.4 %; MPX bounds checks up to 30 %; SFI up to 42 % on untrusted code | ERIM, related-work numbers | [PAPER same] |
| `WRPKRU` "takes only about 28 cycles"; average domain switch: EPK 97–162 cycles, VMFUNC-only 350–849, libmpk 184 (≤15 domains) → ~13,000 at ≥16 domains (key eviction through `pkey_mprotect`, "> 10,000 cycles"); `syscall`+`sysret` ≈ 150 cycles | EPK, Dell R640, Xeon Gold 6138 @2.0 GHz fixed, HT off, Linux/KVM 4.19.88 | [PAPER https://www.usenix.org/system/files/atc22-gu-jinyu.pdf] |
| end-to-end isolation overhead: libmpk 14.5–18.9 %, lwC 37.1 % (simulated), EPK "within 7 %" | EPK case studies (NGINX, B+-tree, …) | [PAPER same] |
| CET shadow stack: "x86-64 shadow stack implementations are more effective and outperform stack canaries when combined with a stack-protector-like layout" | abstract only; performance numbers not extracted | [CLAIM https://arxiv.org/abs/2412.16343] |

Not verified: Spectre v2 (retpoline/IBRS) and Retbleed (untrain/call-depth-tracking) mitigation costs — the
Retbleed PDF URL failed and the kernel hw-vuln documents in the sparse checkout state costs only
qualitatively ("comes with a performance cost", "does come at the cost of some performance depending on the
workload") [CODE Documentation/admin-guide/hw-vuln/spectre.rst, srso.rst @fe6ff8d5d675]. Zeroing on
allocation/free: cost is pure bandwidth (§1.26) — 4 KiB ≈ 0.15–0.25 µs per page per pass, so zeroing on
*free* doubles the bandwidth bill of page recycling [INFERRED]; no paper measuring it was sought.

**What design can recover instead of mitigating.** [INFERRED] (i) A small kernel with a narrow syscall
surface and no kernel mapping of user memory needs no KPTI-class split for *its own* data on Meltdown-affected
parts, and the PTI document's "+4 KiB per process and 100 cycles per entry" vanish on CPUs without the
shadow-stop / Meltdown-class faults (which is every part since ≈ 2019 on Intel and all AMD parts — not
verified here); (ii) if isolation between components is done with PKU domains in *user* space (ERIM/EPK
style, 28–260 cycles per switch) rather than by separate address spaces (≈ 1 µs), the configurable
isolation granularity becomes cheap: 100,000 switches/s cost under 1 % [PAPER ERIM]; (iii) type-safe Rust
removes the need for canaries and CFI *inside* a component, leaving hardware shadow stack as a cheap
defence-in-depth; (iv) per-thread/per-component heaps and out-of-band metadata (mimalloc, snmalloc) give
most of the hardening for ≈ 3–10 % (mimalloc secure mode) rather than an SFI-class 15–42 %.

### 1.24 Copying and transformation costs

All figures are vendor-published lzbench/SMHasher-style numbers on one core of a Core i7-9700K; treat as
[CLAIM] with the stated method.

| operation | result | conditions | source |
|---|---|---|---|
| memcpy (large, Silesia-sized buffers) | 17,100 MB/s copy (17,500 write) | lzbench v2.4.2, GCC 13.3, Ubuntu 24.04, single thread | [CLAIM https://github.com/lz4/lz4] |
| memcpy (RAM, reference) | 28.0 GB/s | xxHash bench, Clang 10 -O3, Ubuntu 20.04 | [CLAIM https://github.com/Cyan4973/xxHash] |
| lz4 compress / decompress | 780 / 5,060 MB/s at ratio 2.113; lz4 HC -9: 42 / 4,970 MB/s at ratio 2.721 | lzbench, Silesia | [CLAIM lz4 README] |
| zstd -1 | 510 / 1,550 MB/s at ratio 2.896; --fast=4: 665 / 2,050 at 2.146; zlib -1: 105 / 390 at 2.743; brotli -1: 290 / 425 at 2.883 | lzbench, Silesia, i7-9700K @4.9 GHz | [CLAIM https://github.com/facebook/zstd] |
| XXH3 (AVX2) | 59.4 GB/s large inputs; XXH128 57.9; XXH3 SSE2 31.5; XXH64 19.4; City64 22.0; XXH32 9.7; Murmur3 3.9; SipHash 3.0; FNV64 1.2; BLAKE2 1.1; SHA-1 0.8; MD5 0.6 | "They can only reach their full speed potential when input is already in CPU cache" | [CLAIM xxHash README] |
| BLAKE3 | no numeric table in the fetched README (chart for 16 KiB inputs on Cascade Lake-SP 8275CL; SIMD: SSE2/SSE4.1/AVX2/AVX-512) | — | [CLAIM https://github.com/BLAKE3-team/BLAKE3] |

Not measured in this pass: ERMS versus AVX versus non-temporal stores for hot/cold copies of each size;
CRC32C (PCLMULQDQ or `crc32` instruction) throughput; cache-hot copy bandwidth (L1/L2). When DMA or shared
memory removes a copy belongs to the I/O researcher; from the memory side the only statement supported here is
the bandwidth table: one copy of a 4 KiB page at 17–28 GB/s is 0.15–0.25 µs, so page-granular copies are
cheap compared with a fault (0.8 µs) but a 50 MB frame buffer costs ≈ 2–3 ms per copy per core [INFERRED].

### 1.25 User-space runtime footprint

**No measured figure was obtained.** Search returned benchmark suites (wasmi-benchmarks, Frank DENIS's
"Performance of WebAssembly runtimes in 2023") and a qualitative statement that Wasmi/Wasm3 instantiate
faster thanks to lazy compilation while JIT runtimes "pay upfront compilation cost" (Wasmi v0.32 blog), but no
RSS numbers for wasmtime/wasmi hello-world, the Rust `std` runtime, relibc, or a compositor process. The
verifiable statement from this pass is indirect: zstd's decompressor and dictionaries for small data, and
the fact that Rust's `std` + `alloc` bring in a general-purpose allocator that can be replaced by a global
allocator (the `talc`/`buddy-alloc` crates are `no_std`) [INFERRED]. The sizes must come from measurement on
Soliton itself.

---

## 2. Baseline numbers for a Linux comparison

| metric | best documented figure | hardware / kernel / method | source class |
|---|---|---|---|
| page fault (anonymous, pre-zeroed frame mapped by kernel) | 2,687 cycles ≈ 0.81 µs | Xeon E3-1230 v2 (Ivy Bridge) 3.3 GHz, 16 GB, Debian, Linux 3.2, freq scaling off | [PAPER Dune OSDI'12] |
| fault delivered as SIGSEGV to user ("trap") | 2,821 cycles | same | [PAPER Dune] |
| page walk (last-level TLB miss) | 35.8 cycles | same, random walk over 2^16 pages, perf counters | [PAPER Dune] |
| null syscall (`getpid`) | 138 cycles (Linux 3.2); "about 150 cycles" syscall+sysret (Linux-KVM 4.19.88) | as above / Xeon Gold 6138 @2.0 GHz | [PAPER Dune] [PAPER EPK] |
| single-page TLB flush (`INVLPG`) | "about 100 ns" (code comment; full flush used above 33 pages) | Linux x86-64, comment | [CODE tlb.c @fe6ff8d5d675] |
| context switch (one-way) | ~2–5 µs | "modern Linux", from OSDI'26 LiteSwitch slides **via search summary, not read** | [CLAIM, unverified] |
| CR3 switch under PTI | "on the order of a hundred cycles" per kernel entry and exit | kernel document | [CODE pti.rst @fe6ff8d5d675] |
| fork | mechanism verified (PTE copy per present anonymous page; skipped for reconstructible VMAs in 7.4); **no time figure verified** | — | [CODE memory.c] |
| exec, posix_spawn, process creation | **not verified** | — | — |
| relative cost of creating a recycled protection domain vs. a process | sthreads 40× faster to create, 3× faster to switch (VMX-based, tagged TLB) | Dune machine | [PAPER Dune] |
| mmap / munmap | **not verified** | — | — |
| memory at boot, minimal installation | ~120 MB (Alpine 3.18 in a VM; method unstated) | secondary benchmark page | [CLAIM, weak] |
| per-process overhead | +4 KiB PGD under PTI; 2 MiB `cpu_entry_area` per kernel; 2 MiB of page tables per GiB of 4 KiB mapping (arithmetic) | kernel document + §1.6 | [CODE pti.rst] [INFERRED] |
| isolation switch via PKU (`WRPKRU`) | 11–260 cycles (ERIM); ~28 cycles, 97–162 cycles average EPK domain switch | Intel server parts, 2019 / 2022 | [PAPER ERIM] [PAPER EPK] |
| compressed page costs | lz4: 5.3 µs compress, 0.8 µs decompress per 4 KiB; zstd -1: 8.2 / 2.7 µs [INFERRED from README speeds] | i7-9700K, single core | [CLAIM → INFERRED] |

---

## 3. Applicability to Soliton

"Small capability kernel with user-space components" is the premise. Verdicts are mine [INFERRED].

| technique | verdict | why |
|---|---|---|
| 1.1/1.3 large & multi-size pages | **yes** | Pure page-table policy; a greenfield kernel can map 2 MiB regions from day one and use mTHP-style sizes without legacy ABI. |
| 1.2 utilization-aware promotion (Ingens) | **with changes** | Needs accessed-bit sampling, per-region utilization tracking and a contiguity-aware frame allocator; in Soliton the natural owner is the user-space memory component, which requires a cheap "clear accessed bit over range" primitive from the kernel. |
| 1.4 TLB invalidation policy | **yes** | Threshold + batching + lazy mode are kernel-internal. |
| 1.5 PCID/global ASID/INVLPGB | **yes** | x86-64 mechanics; INVLPGB support removes most IPI shootdowns on new AMD parts. |
| 1.6 page-table memory | **yes** | Falls out of 1.1. |
| 1.8 skip PTE copy at fork | **with changes** | Only relevant if Soliton keeps a fork-like primitive; with spawn-first process creation it is unnecessary. |
| 1.9 buddy + per-CPU page lists | **yes** | The frame allocator is the kernel's or the memory component's core; the per-CPU layer matters from ~4 cores up. |
| 1.10 NUMA / tiering | **with changes (later)** | Single-socket desktops need first-touch only; tiering can be a second-tier feature built on the demotion hook. |
| 1.11 hardware compression | **no (now)** | No device class on desktops yet; keep the "private node" idea in reserve. |
| 1.12 kernel object caches | **yes** | Small kernel ⇒ few object types ⇒ a handful of typed caches (or arena-per-subsystem) suffices. |
| 1.13/1.14 mimalloc/snmalloc designs | **yes, in user space** | System processes are Rust programs with `liballoc`-style heaps; both designs are reproducible in safe Rust. |
| 1.16 per-thread heaps / arenas | **yes** | Matches the compositor's fixed-capacity rings; zero-allocation steady state is the same idea taken to its limit. |
| 1.17 spawn-first, template cloning | **with changes** | Needs a fast "create address space from template" path; a COW-fork of a template is the cheapest correct realization. |
| 1.18 KSM | **no (initially)** | Scanner CPU cost and COW-latency risk; for template processes, COW fork already shares clean pages. |
| 1.19 compressed swap | **yes** | Big footprint lever for small-RAM machines; needs a Rust compressed-page pool. |
| 1.20 user-space pager | **yes** | Native fit for a capability kernel: faults become messages on a capability endpoint. |
| 1.23 KPTI | **with changes** | Needed only on Meltdown-affected CPUs; a tiny kernel mapped nowhere in user page tables costs the documented +4 KiB and ~100 cycles per entry — keep it switchable. |
| 1.23 PKU isolation | **yes** | 28–260 cycles per switch makes fine-grained component isolation affordable; combine with per-component heaps. |
| 1.23 CET shadow stack | **yes** | Low cost, defence in depth inside Rust components; canaries/CFI unnecessary in safe Rust. |
| 1.24 copy / compress / hash | **yes** | Use measured libraries; prefer AVX2-level hashing (XXH3 ≈ 59 GB/s) and lz4-class compression for paging paths. |

---

## 4. Realization gaps

Ranked by (expected benefit × confidence) ÷ effort. "Benefit" quotes the evidence of §1.

### G1 — Utilization-aware huge-page promotion with bounded bloat (rank 1)

Evidence: memory bloat 69 % → 0.8 % while keeping up to +18 % throughput and −41 % p90 tail latency, for ≈ 1 %
overhead [PAPER Ingens]. Confidence high (peer-reviewed, server workloads), transfer to desktop heaps medium.
No realization exists in any general-purpose OS as shipped (Linux ships only coarse knobs) and none in Rust.
**Proposal.** Soliton's user-space memory component keeps, per 2 MiB-aligned region, a 512-bit utilization
bitmap and a short accessed-bit history sampled at a fixed cadence. The frame allocator is contiguity-aware
(a buddy over regions with a reserved contiguity budget per memory budget). Promotion happens (a) at mapping
time for anonymous arenas ≥ 2 MiB that are marked "dense" by the allocator (§G2), (b) when a region reaches
90 % utilization, (c) in the background by a single promotion thread; demotion is immediate on utilization
drop. Compaction is only ever proactive and batched; the fault path never compacts, so there are no THP-style
latency spikes. Bloat is bounded by construction at ≈ 11 % of promoted memory.

### G2 — A pure-Rust mimalloc/snmalloc-class allocator whose slab layout cooperates with the promoter (rank 2)

Evidence: mimalloc +7–14 % on redis, 18× on false-sharing stress, < 0.2 % metadata; snmalloc 64 bits per
64 KiB slab [PAPER both]. Both realizations are C/C++; the Rust crates bind them (need a C/C++ toolchain,
not `no_std`). The un-realized part is *cooperation*: today the OS must scan page tables and compact to find
contiguity; an allocator that allocates its slabs from 2 MiB chunks and returns a chunk when it is empty
gives the promoter exact, free utilization information without any scanning.
**Proposal.** Rust crate `soliton-heap`: per-thread heaps; 64 KiB slabs, one size class per slab, all slabs of a
heap carved from 2 MiB-aligned chunks obtained from the frame server; page-local free lists plus a
thread-free list (mimalloc), remote frees as lock-free message batches (snmalloc); eager return of empty
chunks; chunk-level live-byte counters exported to the promoter. Target properties from the evidence: no lock
on the local fast path, one CAS per remote free, bounded fragmentation, and zero page-table scanning for
promotion decisions.

### G3 — Compressed paging in Rust: pager + compressed-page pool (rank 3)

Evidence: ~2:1 expected on mixed pages, 2.9:1 with zstd -1 on compressible data; 5–8 µs per page compress,
1–3 µs decompress [CLAIM → INFERRED]. Confidence medium-high (mechanism standard, numbers vendor). Linux's
zram/zswap and zsmalloc have no Rust counterpart that was found.
**Proposal.** A user-space "swap server": evicted pages are compressed with lz4 (fast path) and re-compressed
with zstd when idle; stored in a zsmalloc-style pool (size classes over chains of pages, same-filled pages
stored as a pattern); incompressible pages stored raw and written back first. The pager (§1.20) serves
swap-ins. A pool target size (e.g. 25 % of RAM) bounds the CPU and memory cost.

### G4 — Frame allocator with per-CPU caches and batched frees, written for a many-core desktop (rank 4)

Evidence: mechanism only (source comments give the tuning rationale); measured PCP gains on modern hardware
were not found — confidence medium, benefit moderate, effort small. Redox's `rmm` has a plain buddy with a
bump fallback [CODE e2-redox-kernel/rmm/src/allocator/frame/buddy.rs @8d5f77538b42].
**Proposal.** Buddy over regions + per-CPU lists with `batch ≈ min(0.025 % of node, 64 pages)`, `high ≈ 4 × batch`,
frees drained in batches, lists kept below the per-CPU L1/L2 slice; plus a "contiguity reserve" that refuses
to break the last N 2 MiB-aligned regions for small allocations.

### G5 — Pager-based demand paging as the universal lazy-materialization path (rank 5)

Evidence: trap-to-handler cost floor 587 cycles when no privilege switch is needed [PAPER Dune]; userfaultfd
and Fuchsia pager show the design works at scale [CODE/DOC]. Confidence high on mechanism, medium on benefit
for a desktop (depends on how much is demand-loaded). Effort high (it is core kernel/user protocol).
**Proposal.** One pager protocol per memory object capability (supply, copy from another object, zero-fill,
evict); used for program loading, shared template pages, compressed swap, and file-backed mappings alike.

### G6 — Template process + COW fork with measured spawn path (rank 6)

Evidence: 40× creation speed-up is for VMX-based recycled threads, not fork; fork cost proportional to
resident set is inferred from source. Confidence medium, benefit medium (app launch latency and shared
runtime pages), effort medium. **Proposal.** A zygote-style "runtime image" process (relibc + Rust runtime +
common libraries already relocated); new system processes are COW forks that then drop capabilities. Measure
fork versus exec on the real kernel before committing.

### G7 — Post-fork same-page merging without a scanner (rank 7)

Evidence weak in this pass (KSM savings on desktop-like workloads not verified). **Proposal.** After a
template fork the parent and child *already* share clean pages; restrict merging to the known-duplicated
set (relocated pages that differ only by a base address are not mergeable anyway). Probably not worth
building; listed for completeness.

### G8 — Memory tiering / demotion to CXL or compressed memory (rank 8)

Evidence: no numbers obtained. Desktop relevance low today. Defer; design the demotion hook so a tier can be
added later.

---

## 5. Not verified

1. TLB sizes/reach of current Intel/AMD cores beyond the one verified L2 sTLB figure (1536 entries on
   Skylake-SP); page-walk-cache behaviour.
2. Measured cost of `mmap`/`munmap`, `fork`, `exec`, `posix_spawn`, and context switch on a current Linux
   (the HotOS'19 fork paper and LiteSwitch slides were not read; the "2–5 µs" context-switch figure is a
   search summary).
3. Measured benefit of per-CPU page lists and of deferred versus eager shootdown on modern hardware; the
   `mmu_gather` batching code was not read.
4. mTHP performance measurements; Navarro et al. 2002 superpages; Ayers et al. ASPLOS'18 (Go GC huge pages).
5. Any measured NUMA first-touch/migration, CXL tiering demotion/promotion, or hardware-compression number.
6. SLUB versus slab versus magazine versus TLSF on modern hardware (classic papers not fetched).
7. snmalloc paper benchmark tables (only design statements extracted); jemalloc/tcmalloc/glibc/harden_malloc
   first-party numbers not read.
8. Licences and maturity of crates other than `talc`, `mimalloc`, `buddy-alloc`, `snmalloc-rs` (licence read);
   for `bumpalo`, `lz4_flex`, `zstd`, `blake3` only version and README facts were read from docs.rs;
   `typed-arena`, `esi-alloc`, `slabmalloc`, `dlmalloc`, `linked_list_allocator`, `hmalloc`, `charlotte`,
   `ruzstd`, `crc32fast`, `xxhash-rust` were not checked at all; nor were the speeds of the Rust
   compression/hashing crates against the C figures of §1.24.
9. KSM savings and CPU cost on real workloads; zram/zswap ratios measured on desktop-like workloads.
10. userfaultfd fault cost; Fuchsia pager design documents; checkpoint/restore designs (CRIU, snapshot).
11. Spectre-v2/Retbleed/SRSO mitigation costs (PDF failed); CET shadow-stack overhead numbers (only the
    abstract of arXiv 2412.16343 was read); canary overhead; cost of zeroing on alloc/free (no paper sought).
12. Image sizes and resident sizes of seL4, NOVA, L4, Redox, Hermit, SerenityOS, Haiku, minimal Linux (no
    traceable figure found); what dominates memory on a modern desktop; published idle-memory figures with a
    stated method.
13. ERMS/AVX/non-temporal copy bandwidths for hot and cold copies; CRC32C; BLAKE3 numbers; cache-hot copy.
14. RSS of wasmtime/wasmi, of the Rust `std` runtime, of relibc, of a compositor process.
15. Whether Rust's `std` uses `posix_spawn` when no pre-exec hook is set (from memory it does; not read).
16. Linux x86-64 kernel stack size (16 KiB, from memory).
17. Whether THP is still recommended against by database vendors (from memory only).

---

## 6. Sources

Papers (PDF text read):
- Kwon, Yu, Peter, Rossbach, Witchel, "Coordinated and Efficient Huge Page Management with Ingens", OSDI '16,
  pp. 705–721 — https://www.usenix.org/conference/osdi16/technical-sessions/presentation/kwon ;
  PDF https://files.usenix.org/s3fs-public/cdn/osdi16-kwon.pdf
- Belay, Bittau, Mashtizadeh, Terei, Mazières, Kozyrakis, "Dune: Safe User-level Access to Privileged CPU
  Features", OSDI '12, pp. 335–348 — https://www.usenix.org/system/files/conference/osdi12/osdi12-final-117.pdf
- Leijen, Zorn, de Moura, "mimalloc: Free List Sharding in Action", MSR-TR-2019-18 —
  https://www.microsoft.com/en-us/research/publication/mimalloc-free-list-sharding-in-action/ ;
  PDF https://www.microsoft.com/en-us/research/wp-content/uploads/2019/06/mimalloc-tr-v1.pdf
- Liétar, Wintersteiger, Chisnall, "snmalloc: A Message Passing Allocator", ISMM '19 —
  /var/tmp/os-research/repos/e2-snmalloc/snmalloc.pdf (in clone at 7cf6017b6481)
- Vahldiek-Oberwagner et al., "ERIM: Secure, Efficient In-process Isolation with Memory Protection Keys",
  USENIX Security '19 — https://www.usenix.org/system/files/sec19-vahldiek-oberwagner_0.pdf
- Gu et al., "EPK: Scalable and Efficient Memory Protection Keys", USENIX ATC '22 —
  https://www.usenix.org/system/files/atc22-gu-jinyu.pdf

Documentation:
- https://docs.kernel.org/arch/x86/tlb.html
- https://docs.kernel.org/admin-guide/mm/transhuge.html
- https://docs.kernel.org/admin-guide/mm/ksm.html
- https://docs.kernel.org/admin-guide/mm/zswap.html
- https://docs.kernel.org/admin-guide/blockdev/zram.html
- https://docs.rs/bumpalo ; https://docs.rs/lz4_flex ; https://docs.rs/zstd ; https://docs.rs/blake3 (README facts)
- (local, Linux @fe6ff8d5d675) Documentation/arch/x86/pti.rst, Documentation/admin-guide/mm/numa_memory_policy.rst,
  Documentation/mm/zsmalloc.rst, Documentation/admin-guide/mm/userfaultfd.rst, Documentation/admin-guide/hw-vuln/spectre.rst, srso.rst

Code (clones under /var/tmp/os-research/repos/):
- e2-linux — torvalds/linux @ fe6ff8d5d675c01793b9f051d16055dd4aa75244 (Linux 7.4-rc5, 2026-11-29): arch/x86/mm/tlb.c,
  mm/page_alloc.c, mm/memory.c, mm/slub.c, mm/memory-tiers.c
- e2-mimalloc — microsoft/mimalloc @ bc44251a1198409399bca17e319914795e8903d1 (2026-11-24): readme.md
- e2-snmalloc — microsoft/snmalloc @ 7cf6017b6481bf59c4a9a45033abb028025af70e (2026-11-29): README.md,
  snmalloc-rs/Cargo.toml, snmalloc-rs/README.md, snmalloc.pdf
- e2-redox-kernel — redox-os/kernel @ 8d5f77538b42d4468da5e821b373ac9df512e393 (kernel 0.5.12, 2026-11-27): rmm/src/allocator/frame/buddy.rs,
  bump.rs, src/allocator/linked_list.rs, src/allocator/mod.rs, Cargo.toml
- crates.io API (2026-11-30): https://crates.io/api/v1/crates/talc, …/mimalloc, …/buddy-alloc

Claims / secondary:
- https://github.com/facebook/zstd ; https://github.com/lz4/lz4 ; https://github.com/Cyan4973/xxHash ;
  https://github.com/BLAKE3-team/BLAKE3 (vendor benchmark tables)
- https://lwn.net/Articles/1059885 (CRAM / private memory nodes); https://lpc.events/event/20/contributions/2424
- https://arxiv.org/abs/2412.16343 (shadow stack vs canaries; abstract only)
- Search summaries only (not read): https://www.usenix.org/system/files/osdi26_slides-li_nanqinqin.pdf (LiteSwitch),
  https://www.usenix.org/system/files/atc19-park-soyeon.pdf (libmpk), https://taesoo.kim/pubs/2023/park:mpkfacts.pdf,
  https://bytecodealliance.org/articles/wasmtime-10-performance, https://wasmi-labs.github.io/blog/posts/wasmi-v0.32,
  https://00f.net/2023/01/04/webassembly-benchmark-2023, https://wiki.alpinelinux.org/wiki/Requirements,
  https://prova.fundacaocefetminas.org.br/best-linux-for-virtual-machine (Alpine ~120 MB), https://forums.linuxmint.com/viewtopic.php?t=383361

Failed lookups (404 / HTML / not a PDF): microsoft.com …/mimalloc-free-list-shuffling-in-action, usenix.org …/osdi16/…/presentation/pan
and …/pan_wenchao, usenix.org …/hotos19/presentation/baumann and /system/files/conference/hotos19/hotos19-paper-baumann.pdf,
usenix.org …/sec22-wiktor.pdf and …/sec22-wiktor-khoury.pdf, docs.kernel.org/admin-guide/mm/memory-tiers.html and
/admin-guide/hw-vuln/meltdown.html, github.com/sans-subtoken/talc (moved to SFBdragon/talc), crates.io/crates/talc (JS-only page),
raw.githubusercontent.com/rust-lang/rust/master/library/std/src/sys/pal/unix/process/process_unix.rs (404; the
question whether Rust `std` prefers `posix_spawn` is left unverified).

---

## Addendum — corrections after independent verification (2026-11-30)

Verification report: [`verify/13-efficiency-memory.md`](verify/13-efficiency-memory.md).
Fifteen claim groups were re-checked against the papers, the Linux tree at 7.4-rc5, the
allocator repositories and the vendor READMEs by a second party. The copied figures match
their sources: Ingens's 69 % against 0.8 % bloat and its 18 % and 41 % gains, the synchronous
1.30× against the asynchronous 1.02×, Linux's 33-page single-flush ceiling and its "about
100 ns" comment, the lazy-TLB skip, the ASID counts, `INVLPGB`, the protection-key costs
(ERIM's 11–260 cycles; EPK's 28 and 97–162), KPTI's 4 KiB and "never exceeding 1 %", the
compression and hashing rates on a stated i7-9700K, and Dune's 2,687 / 2,821 / 138 cycles.
The corrections:

1. **G2, a pure-Rust allocator of that class does exist — refuted in part.** `rusty_alloc`
   2.6.0 (MIT, a self-described remake of mimalloc v2.4.5) and `rallocator` 0.4.0 (MIT,
   Microsoft's oxidizer project, with owner-return) are pure Rust; their maturity was not
   assessed. `talc` 5.1.1 and `buddy-alloc` 0.6.0 are pure Rust as well. `harden_malloc` has
   C bindings only. What remains true is that none of these cooperates with a huge-page
   promoter, and that the mimalloc and snmalloc crates bind C and C++.
2. **§1.23, the cost of an address-space switch.** "About 1 µs" was ERIM's paraphrase of
   Litton et al. (OSDI 2016), whose Table 2 gives 2.01 µs for a lightweight context, 4.25 µs
   for a process and 4.12 µs for a kernel thread. ERIM's own Skylake measurement is 6,050
   cycles; EPK puts a bare CR3 write at 226 cycles. A protection-key switch at 28–260 cycles
   is therefore 25–400× cheaper than a process switch, and roughly 8–10× cheaper than the bare
   CR3 write.
3. **§1.9, Redox's frame allocator — refuted.** Its per-page `PageInfo` is 16 bytes (an atomic
   reference count and an atomic next pointer; `src/memory/mod.rs` lines 651–678), about
   0.39 % of memory — not one byte. It is a buddy allocator, as stated.
4. **§1.6, page-table arithmetic.** The 2 MiB per GiB is the leaf level only; 12 KiB of upper
   levels are added either way, so 2 MiB pages save 512× at the leaf and about 171× in total.
5. **§1.3, the "4× to 512×" quotation.** Assembled from two sentences: the multi-size
   document says faults drop "by a factor of e.g. 4, 8, 16"; the 512 figure belongs to
   PMD-sized transparent huge pages alone.
6. **§1.13 and §1.24, provenance and small slips.** The mimalloc redis figures (7 % and 14 %)
   are in the technical report's abstract; the README carries charts, not a table, and now
   measures on a Ryzen 9 5950X. The secure variant's costs are as stated. The 18× result and
   the 2019 hardware rest on search snippets of the report. Per 4 KiB page, decompression is
   0.81–2.64 µs, not 1–3 µs; both per-page figures are lower bounds derived from whole-stream
   rates. `zswap`'s documentation states no ratio; `zram`'s states 2:1. The 2026 Linux
   Plumber's Conference talk "A Compressed RAM Service" is about hardware-compressed RAM
   (`mm/cram.c`), unlike zswap and zram. The 35.8-cycle page walk is a 2012 measurement.
   Ingens's overhead is 0.7 % on average.
7. **§2, baselines.** A context switch on current Linux: 2.10 µs on average and 2.42 µs at p99
   for a process switch (Vessel, SOSP 2024, Table 1 — a Xeon Gold 6430, kernel 5.16.15,
   mitigations disabled). The Ingens hardware (two Xeon E5-2640 v3, 64 GB) could not be
   confirmed from the paper text itself.
