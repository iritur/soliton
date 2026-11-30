//! Text.
//!
//! Owns: shaping and line layout through Parley, font discovery and fallback,
//! the layout and glyph caches keyed by text, properties and scale, caret and
//! selection geometry, and the input-method composition state.
//!
//! Must not: rasterise glyphs (that is `sol-render`), or lay out anything that
//! is not text. Layout is cached: shaping is never repeated for unchanged text.
//! Status: stub — M3 (`docs/plan/21-roadmap.md`).
