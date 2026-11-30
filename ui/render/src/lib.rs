//! The command stream and its back ends.
//!
//! Owns: the `CommandStream` trait (record, validate, replay), the `vello_cpu`
//! back end, the Vello-on-`wgpu` back end, the glyph atlas, and damage regions.
//!
//! Must not: know what a widget is, allocate on a steady-state frame, or let a
//! back end leak into a caller. One widget code base renders on both back ends
//! and produces the same pixels (R-UI-1).
//! Status: stub — M3 (`docs/plan/21-roadmap.md`).
