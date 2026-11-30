# Soliton

A general-purpose desktop operating system written in Rust, designed from a measured study
of the Rust operating systems and kernels that came before it.

The name is the design goal. A *solitary wave* keeps its shape and its speed over long
distances because dispersion and non-linearity cancel exactly. Soliton exists to be fast and
stable at once: no kernel entry and no copy on a hot path, no ambient authority anywhere, and
every efficiency claim measured against Linux on the same hardware.

**Status: research and plan complete; code is stubs.** Start with [`docs/README.md`](docs/README.md).

## What makes it different

* **A small capability kernel.** Scheduling, address spaces, capabilities, IPC, interrupts,
  DMA — and nothing else. Everything else is a component that restarts.
* **Isolation as a declared profile.** The same component runs fused into a trusted domain or
  alone in its own address space; which one is a measured choice. Nothing is loaded into the
  kernel after boot: parts switch on and off through kernel profiles and a component manager.
* **Rings for the hot path.** A frame, a packet and a block request in flight cross no
  boundary and copy no data.
* **Scenes, not pixels.** Applications submit retained scenes and the compositor rasterises
  once per frame for the whole desktop — so applications never need the GPU.

## Layout

```
README.md  AGENTS.md  Cargo.toml  rust-toolchain.toml  .gitignore  LICENSE-APACHE  LICENSE-MIT

kernel/     the frame — the only code permitted to use `unsafe`
system/     the runtime, drivers, services and the platform layer
ui/         the UI framework, the compositor, the shell
apps/       applications
tools/      build orchestration, simulation, measurement
docs/       research, plan, decisions
```

Each crate's stub states what it owns, what it must not do, and in which milestone it
arrives. `AGENTS.md` is the one page to read before changing anything.

## Licence

`MIT OR Apache-2.0`, at your option (see `LICENSE-MIT` and `LICENSE-APACHE`).
