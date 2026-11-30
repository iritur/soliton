//! The user-space half of the kernel interface.
//!
//! Owns: typed handles, channels, ports, events, memory objects, rings with
//! registered buffers, threads, the asynchronous executor, and `Env` — the only
//! way a component observes time, randomness or ordering.
//!
//! Must not: contain policy, or know that components exist (that is
//! `sol-component`). Above a ring it offers an ordinary blocking and
//! asynchronous API; nobody writes against a ring directly.
//! Status: stub — M1 (`docs/plan/21-roadmap.md`).
