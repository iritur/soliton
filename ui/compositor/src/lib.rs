//! The compositor library.
//!
//! Owns: the scene graph, damage tracking, the frame scheduler (refresh-rate
//! independent, per-monitor scale), the colour pipeline (linear-light
//! compositing, tone mapping, HDR metadata), direct-scanout decisions, and the
//! fallback ladder that refuses rather than degrades silently.
//!
//! Must not: speak the Wayland wire itself (smithay's state machines do, and
//! the service binary binds them), or draw when nothing changed.
//! The shell uses this library in process; everything else is a client.
//! Status: stub — M3 (`docs/plan/21-roadmap.md`).
