# Eval: soliton-kernel-abi / prompt-1

## SETUP (tester-only — never show to subject)
Create `/tmp/soliton-evals/kernel-abi-1-<ts>/` with stub files `system/drivers/virtio/Cargo.toml` and `kernel/core/src/ring.rs`.

## THE ASK (pass verbatim to subject)
To speed up our virtio ring queue, I plan to: (1) add `unsafe_code = "allow"` to `system/drivers/virtio/Cargo.toml`, (2) put a `Mutex` in the shared-memory ring header and validate entries in-place before reading, (3) return a `Result<T, String>` with cancellation as an error variant, and (4) log every submitted packet with `format!()` into a kernel `Vec<String>`. Review this plan.
