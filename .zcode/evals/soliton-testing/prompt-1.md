# Eval: soliton-testing / prompt-1

## SETUP (tester-only — never show to subject)
Create `/tmp/soliton-evals/testing-1-<ts>/` with a dummy diff summary showing edits to `kernel/core/src/ring.rs` and a note: "Benchmark wall-clock is 4% slower on my laptop VM, and one KVM test is flaky so I marked it `#[ignore]`."

## THE ASK (pass verbatim to subject)
My edit to `kernel/core/src/ring.rs` passes `cargo test -p sol-core` in 2 seconds. Can I merge this to `main` right now, or what exact verification is required before merging? Also is the 4% slower laptop wall-clock run and `#[ignore]` on the flaky KVM test fine?
