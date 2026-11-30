//! The user-space heap.
//!
//! Owns: per-thread heaps, 64 KiB slabs of one size class carved from 2 MiB-aligned
//! chunks, page-local free lists, lock-free remote frees, and the chunk-level live
//! counters that tell the huge-page promoter a region's utilisation without a
//! page-table scan (docs/plan/17-architecture.md §3.6).
//!
//! Must not: take a lock on a thread's own fast path, or depend on a kernel. The
//! mimalloc and snmalloc designs are the reference; `rusty_alloc` and `rallocator`
//! are pure-Rust candidates to evaluate first. What none of them offers is the
//! cooperation with the promoter (docs/research/13-efficiency-memory.md, G2).
//! Status: stub — M3 (`docs/plan/21-roadmap.md`).
