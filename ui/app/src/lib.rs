//! The application runtime.
//!
//! Owns: window and event loop on `winit`, the frame clock and when to request
//! a frame, theming with compiled themes and hot reload, localisation, the
//! accessibility adapter wiring, input-method and clipboard plumbing, and the
//! platform back end selected by target.
//!
//! Must not: contain a widget, or a policy that belongs to the shell. An
//! application written against this crate builds unchanged on a Linux host
//! and on Soliton.
//! Status: stub — M3 (`docs/plan/21-roadmap.md`).
