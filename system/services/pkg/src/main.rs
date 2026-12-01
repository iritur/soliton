//! Packages and generations (ADR-023).
//!
//! Owns: solving package and `R-MOD-4` versioned-interface graphs (`resolvo`)
//! over signed binary `.solidx` indexes, streaming Ed25519 + BLAKE3 verified
//! `.solpkg` FastCDC/Seekable-Zstd chunks into the content-addressed store,
//! running sandboxed network-free transaction hooks (manifest `Record`, licence
//! / IOMMU / device-binding checks, `wasmtime` AOT precompilation), composing
//! canonical `.solgen` generations, flipping the zero-blit `Pager` generation
//! pointer atomically, diff-restarting changed non-kernel components live,
//! rolling back by selection, and mark-and-sweep GC.
//!
//! Must not: blit full filesystem hardlink forests, modify a generation in
//! place, or reboot the machine — a reboot is needed only when the kernel
//! differs, and that decision belongs to `boot`.
//! Status: stub — M4 (`docs/plan/21-roadmap.md`).

fn main() {
    eprintln!("soliton pkg: stub (M4) — see docs/plan/21-roadmap.md");
}
