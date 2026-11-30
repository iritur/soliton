//! Layout.
//!
//! Owns: the style-to-Taffy mapping, text measurement wired from `sol-text`,
//! dirty flags, and incremental relayout — a one-label change touches under
//! 5 % of the tree (R-UI-4).
//!
//! Must not: store widget state, or compute anything a widget needs to draw
//! beyond its rectangle and baseline.
//! Status: stub — M3 (`docs/plan/21-roadmap.md`).
