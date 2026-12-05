// SPDX-License-Identifier: Apache-2.0 OR MIT
fn main() {
    // `cfg(kani)` is set only by `cargo kani` (T4 proofs in kani_proofs.rs);
    // registering it here lets the normal build's check-cfg treat it as known.
    println!("cargo::rustc-check-cfg=cfg(kani)");
}
