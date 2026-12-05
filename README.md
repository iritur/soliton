# Soliton

A general-purpose desktop operating system written in Rust, designed from a measured study
of the Rust operating systems and kernels that came before it.

The name is the design goal. A *solitary wave* keeps its shape and its speed over long
distances because dispersion and non-linearity cancel exactly. Soliton exists to be fast and
stable at once: no kernel entry and no copy on a hot path, no ambient authority anywhere, and
every efficiency claim measured against Linux on the same hardware.

**Status: research and plan complete; code is stubs.** Start with [`docs/README.md`](docs/README.md).

## What makes it different

Marks, and what they mean here: **best-of-the-best** — nothing in the studied field
(`docs/research/`) does it as well, or at all — and **future-proof** — the choice keeps
paying as hardware and the software ecosystem move under it.

* **A small capability kernel.** Scheduling, address spaces, capabilities, IPC, interrupts,
  DMA — and nothing else. Everything else is a component that restarts. Authority is a
  capability, or it does not exist. **(future-proof)**
* **Isolation as a declared profile.** The same component runs fused into a trusted domain or
  alone in its own address space; which one is a measured choice. Nothing is loaded into the
  kernel after boot: parts switch on and off through kernel profiles and a component manager.
  **(best-of-the-best · future-proof)**
* **Rings for the hot path.** A frame, a packet and a block request in flight cross no
  boundary and copy no data. Indices, never pointers; an epoch in the header; no lock in
  shared memory. **(future-proof)**
* **Scenes, not pixels.** Applications submit retained scenes and the compositor rasterises
  once per frame for the whole desktop — so applications never need the GPU, one glyph cache
  serves the whole system, and GPU acceleration arrives by swapping one renderer, not
  rewriting every app. **(best-of-the-best · future-proof)**
* **Determinism by construction.** Kernel and system observe time, randomness and ordering
  only through `Env`; the same `(seed, commit)` reproduces the same run. **(future-proof)**
* **Efficiency is measured, and it gates.** Linux on the same machine — default and
  feature-matched — is the baseline of every budget; multicore tail latency and data-path
  throughput block merges until they are demonstrated. **(best-of-the-best)**
* **The apparatus is not optional.** Lints as policy with fixtures, mutation builds, negative
  boots, a claims registry, decisions with stated reversal conditions, and lockless per-CPU
  binary diagnostics that cost the hot path nothing. **(best-of-the-best · future-proof)**
* **Zero-blit generations.** Signed, content-addressed packages; upgrading and rolling back
  are the same cheap operation — no rebuild-to-rollback tax, no state to migrate.
  **(future-proof)**
