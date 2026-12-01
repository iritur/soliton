# tools — scripting, workspace tooling, simulation, measurement

Tools depend on nothing in the workspace and nothing in the workspace depends on them. They
are where written policy becomes an executable check (ADR-020, ADR-024, ADR-025; full
playbook in `docs/plan/22-dev-workflow.md`).

| Directory | Language | Owns                                                                                       | Milestone |
|-----------|----------|--------------------------------------------------------------------------------------------|-----------|
| `scripts` | Python 3 | **100 % of dev scripting** (`python3 -I`, zero `.sh`): T0–T5 `verify.py` diff classifier, QMP `vm.py` + `wedge-probe`, GDB pretty-printers, UEFI/ESP image assembly, agent hooks, non-AST repo lints (`lint_no_shell.py`), benchmark stats, fuzz triage, `Labgrid` HIL | M0 |
| `xtask`   | Rust     | thin compiled Rust (≤ ~3k LOC, modular): kernel profiles + nightly `-Zbuild-std`, `manifest.toml` → `sol-abi` compiler, `syn` AST policy lints, ELF `size` gate (`minimal ≤ 2 MiB`) | M0 |
| `sim`     | Rust     | deterministic component, RedoxFS power-cut and `kSTEP`-style EEVDF simulator: seeded sweeps, corpus, mutation | M1 |
| `bench`   | Rust     | micro/macro benchmark runners (`gungraun` counts + wall-clock) and the claims registry against dual Linux baselines | M0 |

Planned, not yet present: `forge` (M2 — hermetic TOML-recipe package builder using adapted
rootless Linux namespaces at M2–M4 and native Soliton sandboxes at M5, ADR-023).

`deny.toml` for `cargo deny`, `no_skip.txt` for guest tests, and the CI workflow definitions
belong here too, once they exist. Zero shell scripts (`*.sh`, `shell=True`, `os.system`) are
permitted anywhere in the repository. A policy that is not checked mechanically is listed
honestly as a review item in `AGENTS.md`, never as mechanised.
