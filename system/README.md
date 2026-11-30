# system — components: the runtime they share, drivers, services, and the platform layer

Everything here runs unprivileged, is built from a manifest, and is supervised by `boot`.
Each driver and each service is one crate with one `manifest.toml` next to it.

| Directory   | Holds                                                                   |
|-------------|-------------------------------------------------------------------------|
| `runtime`   | the user-space half of the kernel interface; every component depends on it |
| `component` | the component SDK: manifest, lifecycle, state tree, version negotiation  |
| `heap`      | the user-space heap; its chunk counters feed huge-page promotion            |
| `drivers`   | one crate per driver; each declares the devices it binds                 |
| `services`  | one crate per service; together with drivers they form the system domains |
| `platform`  | the C and C++ side: the POSIX library back end, the dynamic linker, the SDK |

Isolation is declared in a manifest, never inferred: `frame`, `fused`, `isolated` or
`sandboxed` (`docs/plan/17-architecture.md` §4.2). A new driver or service is added by
adding one directory here — no edit anywhere else (R-MOD-3); `cargo xtask` checks that.
