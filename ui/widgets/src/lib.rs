//! The retained widget engine and the standard widget set.
//!
//! Owns: the retained tree, the passes every frame runs in a fixed order —
//! event, update, layout, compose, paint, accessibility — fine-grained
//! reactivity, the focus and event routes, and the widgets themselves.
//!
//! Must not: talk to a window, a platform or the compositor (that is
//! `sol-app`), draw pixels, or allocate on a steady-state frame (R-UI-2).
//! Modelled on Masonry's architecture, owned here (ADR-012).
//! Status: stub — M3 (`docs/plan/21-roadmap.md`).
