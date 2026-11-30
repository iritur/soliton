# The frame — the only code permitted to use `unsafe`

The kernel does scheduling, address spaces, capabilities, IPC, interrupts and DMA — and
nothing else. Every other part of the system is a component under `system/`, `ui/` or `apps/`.

| Crate  | Owns                                                                                                      | Must not                                              |
|--------|-----------------------------------------------------------------------------------------------------------|-------------------------------------------------------|
| `abi`  | wire types, rights, structured errors, the compiled manifest record, the `sol_syscall!` declaration       | depend on any other crate; allocate; contain behaviour |
| `arch` | x86-64: boot entry, paging and TLB strategy, interrupt entry, APIC and MSI-X, SMP bring-up, timers, IOMMU  | know about any kernel object; make a policy decision  |
| `core` | objects, the handle table, capability derivation and revocation, channels, ports, futex, threads, processes, jobs, rings and doorbells | contain policy — scheduling and memory live in `sched` and `mem` |
| `sched`| run queues, the `Policy` trait, EEVDF, real-time admission                                                 | touch hardware directly                               |
| `mem`  | frames, memory objects, address regions, copy-on-write, the pager protocol, per-component accounts          | touch hardware directly — paging belongs to `arch`   |

`profiles/` holds one declarative file per kernel profile (`minimal`, `desktop`, `debug`).
`cargo xtask profile` turns a profile into Cargo features and refuses an inconsistent set.

The kernel loads no code after boot (ADR-002). A new crate here needs an argument in
`docs/plan/18-decisions.md`, not only a reason. Only `arch`, `core` and `mem` opt back into
`unsafe`; `abi` and `sched` inherit the workspace-wide `forbid`.
