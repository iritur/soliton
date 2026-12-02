# Soliton Linux Baselines (M0.2)

This directory holds reproducible host Linux baseline claim suites captured per
`docs/plan/16-principles-and-requirements.md` §5, R-EFF-1, ADR-019, and ADR-022.

## Committed baseline files

- `linux-default.toml` — stock host Linux configuration (`affinity=0-3`, buffered
  I/O, default loopback TCP, plus full read-only snapshot of kernel sysctls and
  hardware identity).
- `linux-feature-matched.toml` — non-root reproducible parity profile on the same
  host (`os.sched_setaffinity` pinned to `0-1`, `fsync`/`O_SYNC` + `O_DIRECT` I/O probes,
  single-flow `TCP_NODELAY` loopback `iperf3`, and explicit read-only recording of
  unchangeable root-only kernel parameters such as CPU governor, mitigations, and
  transparent huge pages).

Every claim records a full distribution (`samples`, `min`, `p50`, `p95`, `p99`,
`max`, `mean`, `unit`), machine identity, tuning metadata, and a one-command
reproduction string.

## Commands

```
# Re-capture both host Linux baselines
python3 -I tools/scripts/bench.py --baseline linux --config default
python3 -I tools/scripts/bench.py --baseline linux --config feature-matched

# Compare two claim suites (refuses cross-machine wall_time; permits cross-machine count)
python3 -I tools/scripts/bench.py --compare tools/bench/baselines/linux-default.toml tools/bench/baselines/linux-feature-matched.toml

# Deterministic instruction & allocation count gate (host-portable, ADR-019 / ADR-024)
python3 -I tools/scripts/bench.py --count-gate

# Built-in positive & negative fixture self-tests
python3 -I tools/scripts/bench.py --selftest
```

## Declared M0 gaps (ADR-020)

1. **`gungraun` Rust crate macro integration deferred until external deps unlock.**
   M0 keeps zero external Cargo dependencies (`Cargo.lock` unchanged). Host
   instruction-count and real heap-allocation gating runs `valgrind --tool=callgrind`
   and `valgrind --tool=dhat` directly against `soliton-bench det-workload` via
   `tools/scripts/bench.py --count-gate` alongside pure-Rust deterministic operation
   and byte-count assertions, while `gungraun-runner` is already installed on the
   development host for seamless activation once workspace external dependencies are
   enabled.
2. **Reference VM dual Linux baselines deferred until a Linux guest image is provisioned.**
   The baselines committed here are captured on the named Linux host machine. Dual
   `linux-default` and `linux-feature-matched` baselines inside the QEMU/KVM
   Reference VM (`docs/plan/16-principles-and-requirements.md` §5) will be added once
   a reference Linux guest image is provisioned in the VM harness.
