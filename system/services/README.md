# services — one crate and one manifest per service

A service is a component like a driver: a manifest, a place, a restart policy and a typed
state tree. Services and drivers are fused into **domains** where a boundary would cost too
much — the default topology is in `docs/plan/17-architecture.md` §4.2, and it is a measured
choice, not a doctrine.

| Crate      | Domain     | Owns                                                                  | Milestone |
|------------|------------|-----------------------------------------------------------------------|-----------|
| `boot`     | —          | the first process: component manager and root of the supervision tree | M1        |
| `devmgr`   | platform   | binds devices to the drivers whose manifests declare them             | M1        |
| `storage`  | storage    | block service, the file system, the content-addressed system image    | M2        |
| `net`      | network    | socket service and the TCP/IP stack                                   | M2        |
| `pkg`      | storage    | `.solpkg`/`.solidx`/`resolvo` packages, zero-blit generations, rollback (ADR-023) | M4        |
| `logs`     | isolated   | drains per-CPU `sol-diag` binary rings into FXT journals (ADR-026)    | M3        |

The graphics service is `ui/compositor`, because it depends on the UI layer and nothing
under `system/` may depend upward. Planned, not yet present: `platform` (ACPI tables, power),
`input`, `audio`, `policy` (the powerbox), `crash`.
