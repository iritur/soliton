# tools — build orchestration, simulation, measurement

Tools depend on nothing in the workspace and nothing in the workspace depends on them. They
are where written policy becomes an executable check (ADR-020).

| Crate    | Owns                                                                                   | Milestone |
|----------|----------------------------------------------------------------------------------------|-----------|
| `xtask`  | `cargo xtask verify` (lint → test → boot, cheapest first), kernel profiles, every policy lint, the claims lints | M0 |
| `sim`    | the deterministic component simulator: seeded scenarios, sweeps, the corpus of findings, mutation | M1 |
| `bench`  | the benchmark harness and the claims registry — every number against Linux on the same machine | M0 |

`deny.toml` for `cargo deny` and the CI workflow definitions belong here too, once they
exist. A policy that is not checked by one of these three is listed honestly as a review
item in `AGENTS.md`, never as mechanised.
