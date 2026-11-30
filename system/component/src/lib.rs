//! The component SDK.
//!
//! Owns: the compiled manifest record, the lifecycle calls a component makes
//! (publish an endpoint on its place, declare quiescence, retire), the typed
//! state tree, version negotiation, and the bootstrap protocol that hands a new
//! component its handles.
//!
//! Must not: start or stop anything — that is `soliton-boot` — or hold state on
//! a component's behalf. A place survives its occupant; restart is a new spawn.
//! Status: stub — M1 (`docs/plan/21-roadmap.md`).
