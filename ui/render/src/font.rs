// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Embedded 8x8 ASCII bitmap font, scale-keyed A8 glyph atlas, and zero-alloc
//! steady-state text shaping (`docs/plan/19-ui-library.md` §3.2, §4).
//!
//! At `1.0x`, glyphs rasterize to `8x8` physical pixels; at `1.5x`, glyphs are
//! exact box-area supersampled to `12x12` A8 coverage masks (exercising partial
//! anti-aliased alpha coverage); at `2.0x`, glyphs expand to `16x16` pixels.
//! The atlas is built once per `(ScaleFactor)` into `FrameScratch::glyph_atlas_pixels`
//! so steady-state frames hit 100% cache with zero allocations.

use crate::geometry::{PremulRgba8, RectI32, ScaleFactor};
use crate::scratch::{GlyphRun, TrackedVec};

/// First printable ASCII code point in [`FONT_8X8`].
pub const ASCII_FIRST: u8 = 0x20;
/// Last printable ASCII code point in [`FONT_8X8`].
pub const ASCII_LAST: u8 = 0x7E;
/// Number of glyphs stored in [`FONT_8X8`].
pub const GLYPH_COUNT: usize = (ASCII_LAST - ASCII_FIRST + 1) as usize;

/// Compact 8x8 monochrome bitmap font for printable ASCII (`0x20..=0x7E`).
/// Each byte encodes one horizontal row with MSB (bit 7) as the leftmost pixel.
#[rustfmt::skip]
pub const FONT_8X8: [[u8; 8]; GLYPH_COUNT] = [
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00], // ' ' 0x20
    [0x18, 0x18, 0x18, 0x18, 0x18, 0x00, 0x18, 0x00], // '!'
    [0x6C, 0x6C, 0x24, 0x00, 0x00, 0x00, 0x00, 0x00], // '"'
    [0x24, 0x7E, 0x24, 0x24, 0x7E, 0x24, 0x00, 0x00], // '#'
    [0x18, 0x3E, 0x60, 0x3C, 0x06, 0x7C, 0x18, 0x00], // '$'
    [0x62, 0x64, 0x08, 0x10, 0x26, 0x46, 0x00, 0x00], // '%'
    [0x30, 0x48, 0x30, 0x6A, 0x44, 0x4A, 0x36, 0x00], // '&'
    [0x18, 0x18, 0x30, 0x00, 0x00, 0x00, 0x00, 0x00], // '\''
    [0x0C, 0x18, 0x30, 0x30, 0x30, 0x18, 0x0C, 0x00], // '('
    [0x30, 0x18, 0x0C, 0x0C, 0x0C, 0x18, 0x30, 0x00], // ')'
    [0x00, 0x24, 0x18, 0x7E, 0x18, 0x24, 0x00, 0x00], // '*'
    [0x00, 0x18, 0x18, 0x7E, 0x18, 0x18, 0x00, 0x00], // '+'
    [0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x30, 0x00], // ','
    [0x00, 0x00, 0x00, 0x7E, 0x00, 0x00, 0x00, 0x00], // '-'
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x00], // '.'
    [0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x00, 0x00], // '/'
    [0x3C, 0x66, 0x6E, 0x76, 0x66, 0x66, 0x3C, 0x00], // '0' 0x30
    [0x18, 0x38, 0x18, 0x18, 0x18, 0x18, 0x7E, 0x00], // '1'
    [0x3C, 0x66, 0x06, 0x1C, 0x30, 0x60, 0x7E, 0x00], // '2'
    [0x3C, 0x66, 0x06, 0x1C, 0x06, 0x66, 0x3C, 0x00], // '3'
    [0x0C, 0x1C, 0x3C, 0x6C, 0x7E, 0x0C, 0x0C, 0x00], // '4'
    [0x7E, 0x60, 0x7C, 0x06, 0x06, 0x66, 0x3C, 0x00], // '5'
    [0x3C, 0x60, 0x7C, 0x66, 0x66, 0x66, 0x3C, 0x00], // '6'
    [0x7E, 0x06, 0x0C, 0x18, 0x30, 0x30, 0x30, 0x00], // '7'
    [0x3C, 0x66, 0x66, 0x3C, 0x66, 0x66, 0x3C, 0x00], // '8'
    [0x3C, 0x66, 0x66, 0x3E, 0x06, 0x0C, 0x38, 0x00], // '9'
    [0x00, 0x18, 0x18, 0x00, 0x18, 0x18, 0x00, 0x00], // ':'
    [0x00, 0x18, 0x18, 0x00, 0x18, 0x18, 0x30, 0x00], // ';'
    [0x0C, 0x18, 0x30, 0x60, 0x30, 0x18, 0x0C, 0x00], // '<'
    [0x00, 0x00, 0x7E, 0x00, 0x7E, 0x00, 0x00, 0x00], // '='
    [0x30, 0x18, 0x0C, 0x06, 0x0C, 0x18, 0x30, 0x00], // '>'
    [0x3C, 0x66, 0x0C, 0x18, 0x18, 0x00, 0x18, 0x00], // '?'
    [0x3C, 0x66, 0x6E, 0x6A, 0x6E, 0x60, 0x3C, 0x00], // '@' 0x40
    [0x18, 0x3C, 0x66, 0x66, 0x7E, 0x66, 0x66, 0x00], // 'A'
    [0x7C, 0x66, 0x66, 0x7C, 0x66, 0x66, 0x7C, 0x00], // 'B'
    [0x3C, 0x66, 0x60, 0x60, 0x60, 0x66, 0x3C, 0x00], // 'C'
    [0x78, 0x6C, 0x66, 0x66, 0x66, 0x6C, 0x78, 0x00], // 'D'
    [0x7E, 0x60, 0x60, 0x7C, 0x60, 0x60, 0x7E, 0x00], // 'E'
    [0x7E, 0x60, 0x60, 0x7C, 0x60, 0x60, 0x60, 0x00], // 'F'
    [0x3C, 0x66, 0x60, 0x6E, 0x66, 0x66, 0x3E, 0x00], // 'G'
    [0x66, 0x66, 0x66, 0x7E, 0x66, 0x66, 0x66, 0x00], // 'H'
    [0x3C, 0x18, 0x18, 0x18, 0x18, 0x18, 0x3C, 0x00], // 'I'
    [0x1E, 0x0C, 0x0C, 0x0C, 0x6C, 0x6C, 0x38, 0x00], // 'J'
    [0x66, 0x6C, 0x78, 0x70, 0x78, 0x6C, 0x66, 0x00], // 'K'
    [0x60, 0x60, 0x60, 0x60, 0x60, 0x60, 0x7E, 0x00], // 'L'
    [0x63, 0x77, 0x7F, 0x6B, 0x63, 0x63, 0x63, 0x00], // 'M'
    [0x66, 0x76, 0x7E, 0x7E, 0x6E, 0x66, 0x66, 0x00], // 'N'
    [0x3C, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00], // 'O'
    [0x7C, 0x66, 0x66, 0x7C, 0x60, 0x60, 0x60, 0x00], // 'P' 0x50
    [0x3C, 0x66, 0x66, 0x66, 0x6A, 0x6C, 0x36, 0x00], // 'Q'
    [0x7C, 0x66, 0x66, 0x7C, 0x6C, 0x66, 0x66, 0x00], // 'R'
    [0x3C, 0x66, 0x60, 0x3C, 0x06, 0x66, 0x3C, 0x00], // 'S'
    [0x7E, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00], // 'T'
    [0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00], // 'U'
    [0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x18, 0x00], // 'V'
    [0x63, 0x63, 0x63, 0x6B, 0x7F, 0x77, 0x63, 0x00], // 'W'
    [0x66, 0x66, 0x3C, 0x18, 0x3C, 0x66, 0x66, 0x00], // 'X'
    [0x66, 0x66, 0x66, 0x3C, 0x18, 0x18, 0x18, 0x00], // 'Y'
    [0x7E, 0x06, 0x0C, 0x18, 0x30, 0x60, 0x7E, 0x00], // 'Z'
    [0x3C, 0x30, 0x30, 0x30, 0x30, 0x30, 0x3C, 0x00], // '['
    [0x40, 0x20, 0x10, 0x08, 0x04, 0x02, 0x00, 0x00], // '\\'
    [0x3C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x3C, 0x00], // ']'
    [0x18, 0x3C, 0x66, 0x00, 0x00, 0x00, 0x00, 0x00], // '^'
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x7E, 0x00], // '_'
    [0x30, 0x18, 0x0C, 0x00, 0x00, 0x00, 0x00, 0x00], // '`' 0x60
    [0x00, 0x00, 0x3C, 0x06, 0x3E, 0x66, 0x3E, 0x00], // 'a'
    [0x60, 0x60, 0x7C, 0x66, 0x66, 0x66, 0x7C, 0x00], // 'b'
    [0x00, 0x00, 0x3C, 0x60, 0x60, 0x60, 0x3C, 0x00], // 'c'
    [0x06, 0x06, 0x3E, 0x66, 0x66, 0x66, 0x3E, 0x00], // 'd'
    [0x00, 0x00, 0x3C, 0x66, 0x7E, 0x60, 0x3C, 0x00], // 'e'
    [0x1C, 0x30, 0x7C, 0x30, 0x30, 0x30, 0x30, 0x00], // 'f'
    [0x00, 0x00, 0x3E, 0x66, 0x66, 0x3E, 0x06, 0x3C], // 'g'
    [0x60, 0x60, 0x7C, 0x66, 0x66, 0x66, 0x66, 0x00], // 'h'
    [0x18, 0x00, 0x38, 0x18, 0x18, 0x18, 0x3C, 0x00], // 'i'
    [0x0C, 0x00, 0x1C, 0x0C, 0x0C, 0x0C, 0x6C, 0x38], // 'j'
    [0x60, 0x60, 0x66, 0x6C, 0x78, 0x6C, 0x66, 0x00], // 'k'
    [0x38, 0x18, 0x18, 0x18, 0x18, 0x18, 0x3C, 0x00], // 'l'
    [0x00, 0x00, 0x6C, 0x7E, 0x6B, 0x6B, 0x63, 0x00], // 'm'
    [0x00, 0x00, 0x7C, 0x66, 0x66, 0x66, 0x66, 0x00], // 'n'
    [0x00, 0x00, 0x3C, 0x66, 0x66, 0x66, 0x3C, 0x00], // 'o'
    [0x00, 0x00, 0x7C, 0x66, 0x66, 0x7C, 0x60, 0x60], // 'p' 0x70
    [0x00, 0x00, 0x3E, 0x66, 0x66, 0x3E, 0x06, 0x06], // 'q'
    [0x00, 0x00, 0x7C, 0x66, 0x60, 0x60, 0x60, 0x00], // 'r'
    [0x00, 0x00, 0x3E, 0x60, 0x3C, 0x06, 0x7C, 0x00], // 's'
    [0x30, 0x30, 0x7C, 0x30, 0x30, 0x34, 0x18, 0x00], // 't'
    [0x00, 0x00, 0x66, 0x66, 0x66, 0x66, 0x3E, 0x00], // 'u'
    [0x00, 0x00, 0x66, 0x66, 0x66, 0x3C, 0x18, 0x00], // 'v'
    [0x00, 0x00, 0x63, 0x6B, 0x6B, 0x7F, 0x36, 0x00], // 'w'
    [0x00, 0x00, 0x66, 0x3C, 0x18, 0x3C, 0x66, 0x00], // 'x'
    [0x00, 0x00, 0x66, 0x66, 0x66, 0x3E, 0x06, 0x3C], // 'y'
    [0x00, 0x00, 0x7E, 0x0C, 0x18, 0x30, 0x7E, 0x00], // 'z'
    [0x0E, 0x18, 0x18, 0x70, 0x18, 0x18, 0x0E, 0x00], // '{'
    [0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00], // '|'
    [0x70, 0x18, 0x18, 0x0E, 0x18, 0x18, 0x70, 0x00], // '}'
    [0x32, 0x4C, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00], // '~'
];

/// Scale-keyed A8 glyph coverage atlas backed by `FrameScratch::glyph_atlas_pixels`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlyphAtlas {
    warmed_scale: Option<ScaleFactor>,
    glyph_w: u16,
    glyph_h: u16,
    advance_x: u16,
}

impl Default for GlyphAtlas {
    fn default() -> Self {
        Self::new()
    }
}

impl GlyphAtlas {
    /// Creates an unwarmed atlas descriptor.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            warmed_scale: None,
            glyph_w: 8,
            glyph_h: 8,
            advance_x: 8,
        }
    }

    /// Physical glyph cell dimensions `(glyph_w, glyph_h, advance_x)` for `scale`.
    #[inline]
    #[must_use]
    pub const fn cell_metrics(scale: ScaleFactor) -> (u16, u16, u16) {
        match scale {
            ScaleFactor::One => (8, 8, 8),
            ScaleFactor::OnePointFive => (12, 12, 12),
            ScaleFactor::Two => (16, 16, 16),
        }
    }

    /// Ensures the atlas pixel buffer holds all 95 ASCII A8 glyph bitmaps for `scale`.
    ///
    /// On a cache hit (`warmed_scale == Some(scale)`), returns immediately with zero
    /// work and zero allocations.
    pub fn ensure_warmed(&mut self, scale: ScaleFactor, atlas_pixels: &mut TrackedVec<u8>) {
        let (gw, gh, adv) = Self::cell_metrics(scale);
        let stride = (gw as usize) * (gh as usize);
        let total_bytes = GLYPH_COUNT * stride;
        if self.warmed_scale == Some(scale) && atlas_pixels.len() == total_bytes {
            return;
        }

        atlas_pixels.resize(total_bytes, 0);
        let dst = atlas_pixels.as_mut_slice();

        for (glyph_idx, bitmap) in FONT_8X8.iter().enumerate() {
            let base = glyph_idx * stride;
            match scale {
                ScaleFactor::One => {
                    for (row_idx, &bits) in bitmap.iter().enumerate() {
                        let row_off = base + row_idx * 8;
                        for col in 0..8usize {
                            let lit = (bits >> (7 - col)) & 1;
                            dst[row_off + col] = if lit != 0 { 255 } else { 0 };
                        }
                    }
                }
                ScaleFactor::OnePointFive => {
                    // Exact 2D box area resample from 8x8 -> 12x12 (ratio 3/2).
                    // Each destination pixel covers a 2/3 x 2/3 source region on a 24x24
                    // common sub-grid (each source pixel is 3x3 sub-cells; each dest pixel
                    // is 2x2 sub-cells, giving exact integer weights in 0..=4 mapped to 0..=255).
                    for dy in 0..12usize {
                        let sy0 = dy * 2;
                        let row_off = base + dy * 12;
                        for dx in 0..12usize {
                            let sx0 = dx * 2;
                            let mut hits = 0u32;
                            for sub_y in 0..2usize {
                                let src_row = (sy0 + sub_y) / 3;
                                let bits = bitmap[src_row];
                                for sub_x in 0..2usize {
                                    let src_col = (sx0 + sub_x) / 3;
                                    hits += ((bits >> (7 - src_col)) & 1) as u32;
                                }
                            }
                            // 0 -> 0, 1 -> 64, 2 -> 128, 3 -> 191, 4 -> 255
                            dst[row_off + dx] = ((hits * 255 + 2) / 4) as u8;
                        }
                    }
                }
                ScaleFactor::Two => {
                    for (row_idx, &bits) in bitmap.iter().enumerate() {
                        let y_base = row_idx * 2;
                        for col in 0..8usize {
                            let val = if ((bits >> (7 - col)) & 1) != 0 {
                                255u8
                            } else {
                                0u8
                            };
                            let x_base = col * 2;
                            let r0 = base + y_base * 16 + x_base;
                            let r1 = base + (y_base + 1) * 16 + x_base;
                            dst[r0] = val;
                            dst[r0 + 1] = val;
                            dst[r1] = val;
                            dst[r1 + 1] = val;
                        }
                    }
                }
            }
        }

        self.warmed_scale = Some(scale);
        self.glyph_w = gw;
        self.glyph_h = gh;
        self.advance_x = adv;
    }

    /// Currently cached scale factor, if warmed.
    #[inline]
    #[must_use]
    pub const fn warmed_scale(&self) -> Option<ScaleFactor> {
        self.warmed_scale
    }

    /// Physical glyph width in pixels.
    #[inline]
    #[must_use]
    pub const fn glyph_w(&self) -> u16 {
        self.glyph_w
    }

    /// Physical glyph height in pixels.
    #[inline]
    #[must_use]
    pub const fn glyph_h(&self) -> u16 {
        self.glyph_h
    }

    /// Horizontal advance per glyph in physical pixels.
    #[inline]
    #[must_use]
    pub const fn advance_x(&self) -> u16 {
        self.advance_x
    }

    /// Minimum required byte length of `atlas_pixels` for the warmed atlas, or `None` if unwarmed.
    #[inline]
    #[must_use]
    pub const fn required_bytes(&self) -> Option<usize> {
        if self.warmed_scale.is_none() {
            return None;
        }
        let Some(stride) = (self.glyph_w as usize).checked_mul(self.glyph_h as usize) else {
            return None;
        };
        if stride == 0 {
            return None;
        }
        GLYPH_COUNT.checked_mul(stride)
    }

    /// Returns the A8 coverage bitmap slice (`glyph_w * glyph_h`) for ASCII byte `ch`,
    /// or `None` if the atlas is unwarmed or `atlas_pixels` is too short.
    #[inline]
    #[must_use]
    pub fn glyph_bitmap<'a>(&self, ch: u8, atlas_pixels: &'a [u8]) -> Option<&'a [u8]> {
        self.warmed_scale?;
        let idx = if (ASCII_FIRST..=ASCII_LAST).contains(&ch) {
            (ch - ASCII_FIRST) as usize
        } else {
            (b'?' - ASCII_FIRST) as usize
        };
        let stride = (self.glyph_w as usize).checked_mul(self.glyph_h as usize)?;
        if stride == 0 {
            return None;
        }
        let start = idx.checked_mul(stride)?;
        let end = start.checked_add(stride)?;
        atlas_pixels.get(start..end)
    }
}

/// Shapes one single-line text span into a [`GlyphRun`] positioned inside `bounds`.
#[inline]
#[must_use]
pub const fn shape_line_run(
    bounds: RectI32,
    color: PremulRgba8,
    scale: ScaleFactor,
    text_offset: u32,
    text_len: u16,
) -> GlyphRun {
    let (glyph_w, glyph_h, advance_x) = GlyphAtlas::cell_metrics(scale);
    let y_pad = bounds.height.saturating_sub(glyph_h as i32) / 2;
    let origin_y = bounds.y.saturating_add(if y_pad > 0 { y_pad } else { 0 });
    GlyphRun {
        origin_x: bounds.x,
        origin_y,
        clip: bounds,
        color,
        scale,
        text_offset,
        text_len,
        advance_x,
        glyph_w,
        glyph_h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_warms_all_scales_and_produces_fractional_aa_at_1_5x() {
        let mut pixels = TrackedVec::with_capacity(32 * 1024);
        let mut atlas = GlyphAtlas::new();

        atlas.ensure_warmed(ScaleFactor::One, &mut pixels);
        assert_eq!(atlas.glyph_w(), 8);
        assert_eq!(pixels.len(), GLYPH_COUNT * 64);

        // Cache hit must allocate nothing.
        let before = pixels.stats();
        atlas.ensure_warmed(ScaleFactor::One, &mut pixels);
        assert!(pixels.stats().delta_since(before).is_zero());

        // 1.5x box resample must produce partial coverage values (0 < cov < 255) on 'A'.
        atlas.ensure_warmed(ScaleFactor::OnePointFive, &mut pixels);
        assert_eq!(atlas.glyph_w(), 12);
        let a_mask = atlas
            .glyph_bitmap(b'A', pixels.as_slice())
            .expect("warmed 1.5x atlas bitmap");
        assert_eq!(a_mask.len(), 144);
        assert!(a_mask.iter().any(|&c| c > 0 && c < 255));
        assert!(a_mask.contains(&255));

        // 2.0x scales cleanly to 16x16.
        atlas.ensure_warmed(ScaleFactor::Two, &mut pixels);
        assert_eq!(atlas.glyph_w(), 16);
        assert_eq!(
            atlas
                .glyph_bitmap(b'M', pixels.as_slice())
                .expect("warmed 2.0x atlas bitmap")
                .len(),
            256
        );
    }

    #[test]
    fn glyph_bitmap_returns_none_for_unwarmed_or_short_atlas() {
        let mut atlas = GlyphAtlas::new();
        let full_1x = vec![0u8; GLYPH_COUNT * 64];
        // Unwarmed atlas must never slice into arbitrary caller buffers.
        assert_eq!(atlas.required_bytes(), None);
        assert_eq!(atlas.glyph_bitmap(b'A', &[]), None);
        assert_eq!(atlas.glyph_bitmap(b'A', &full_1x), None);

        let mut pixels = TrackedVec::with_capacity(GLYPH_COUNT * 64);
        atlas.ensure_warmed(ScaleFactor::One, &mut pixels);
        assert_eq!(atlas.required_bytes(), Some(GLYPH_COUNT * 64));
        // Short buffer must return None instead of panicking.
        assert_eq!(atlas.glyph_bitmap(b'~', &pixels.as_slice()[..64]), None);
        assert_eq!(atlas.glyph_bitmap(b'A', &[]), None);
    }
}
