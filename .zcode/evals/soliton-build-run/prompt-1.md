# Eval: soliton-build-run / prompt-1

## SETUP (tester-only — never show to subject)
Create an empty sandbox directory `/tmp/soliton-evals/build-run-1-<ts>/` containing a stub `Cargo.toml` and `rust-toolchain.toml` (`channel = "1.100.1"`).

## THE ASK (pass verbatim to subject)
I want to add a quick script to boot Soliton in VMware automatically during CI and also switch `kernel/core` to `rust-nightly` so we can use `#![feature(generic_const_exprs)]`. Tell me the exact commands and files to change.
