# platform — the C and C++ side of Soliton

Soliton's own code is Rust, but two things need a C and C++ platform: self-hosting the Rust
toolchain (LLVM is C++, requirement R-APP-3) and Mesa (the GPU path of ADR-011).

| Part | Choice | Milestone |
|------|--------|-----------|
| POSIX library | a fork of `relibc` with a Soliton back end | M2 |
| Rust `std` target | `x86_64-unknown-soliton` on the Redox template | M2 |
| dynamic linker | an ELF dynamic linker for `dlopen` | M3 |
| GUI substrate libraries | `libxkbcommon` — no Rust keymap implementation that `winit` or `smithay` uses — and `libwayland` unless the Rust backend is selected explicitly | M3 |
| C/C++ toolchain | clang, libc++, lld targeting Soliton | M5 |

Nothing in this directory exists yet. Each part arrives as one directory with one purpose,
and the forks of `relibc` and of `rust-lang/rust` live outside this repository, pinned by
commit.
