// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Bounds-checked linear UEFI GOP framebuffer text console.
//!
//! Operates on any `&mut [u8]` backing slice (zero `unsafe` in this module),
//! supporting arbitrary width, height, pitch, bpp (16/24/32), and RGB channel
//! shift/mask layouts so rendering is fully host-testable.

use crate::font::{self, GLYPH_HEIGHT, GLYPH_WIDTH};
use crate::limine::Framebuffer;
use core::fmt;

/// 24-bit RGB color triplet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// Default Soliton early-boot console background (deep slate).
pub const DEFAULT_BG: Rgb = Rgb::new(0x10, 0x14, 0x18);
/// Default Soliton early-boot console foreground (warm off-white).
pub const DEFAULT_FG: Rgb = Rgb::new(0xf0, 0xf4, 0xf8);

/// Linear RGB pixel encoding described by Limine's GOP framebuffer descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelFormat {
    pub bpp: u16,
    pub red_mask_size: u8,
    pub red_mask_shift: u8,
    pub green_mask_size: u8,
    pub green_mask_shift: u8,
    pub blue_mask_size: u8,
    pub blue_mask_shift: u8,
}

impl PixelFormat {
    /// Extracts the RGB channel layout from a Limine [`Framebuffer`].
    pub const fn from_limine(fb: &Framebuffer) -> Self {
        Self {
            bpp: fb.bpp,
            red_mask_size: fb.red_mask_size,
            red_mask_shift: fb.red_mask_shift,
            green_mask_size: fb.green_mask_size,
            green_mask_shift: fb.green_mask_shift,
            blue_mask_size: fb.blue_mask_size,
            blue_mask_shift: fb.blue_mask_shift,
        }
    }

    /// Returns the pixel stride in bytes for supported byte-aligned depths.
    pub const fn bytes_per_pixel(&self) -> Option<usize> {
        match self.bpp {
            16 => Some(2),
            24 => Some(3),
            32 => Some(4),
            _ => None,
        }
    }

    /// Packs an 8-bit-per-channel [`Rgb`] color into the framebuffer's channel
    /// mask/shift bit layout without risking shift overflow on malformed inputs.
    pub const fn pack(&self, color: Rgb) -> u32 {
        pack_channel(color.r, self.red_mask_size, self.red_mask_shift)
            | pack_channel(color.g, self.green_mask_size, self.green_mask_shift)
            | pack_channel(color.b, self.blue_mask_size, self.blue_mask_shift)
    }
}

const fn pack_channel(val: u8, size: u8, shift: u8) -> u32 {
    if size == 0 || shift >= 32 {
        return 0;
    }
    let scaled: u32 = if size >= 8 {
        let extra = size - 8;
        if extra >= 24 {
            (val as u32) << 24
        } else {
            (val as u32) << extra
        }
    } else {
        (val as u32) >> (8 - size)
    };
    let mask: u32 = if size >= 32 {
        u32::MAX
    } else {
        (1u32 << size) - 1
    };
    (scaled & mask) << shift
}

/// Validated geometry and pixel format for a linear GOP framebuffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FramebufferInfo {
    pub width: usize,
    pub height: usize,
    pub pitch: usize,
    pub format: PixelFormat,
}

impl FramebufferInfo {
    /// Builds a [`FramebufferInfo`] from a Limine descriptor if it uses direct
    /// RGB pixels with a supported depth and consistent pitch.
    pub fn from_limine(fb: &Framebuffer) -> Option<Self> {
        if !fb.is_rgb() {
            return None;
        }
        let format = PixelFormat::from_limine(fb);
        let bpp_bytes = format.bytes_per_pixel()?;
        let width = usize::try_from(fb.width).ok()?;
        let height = usize::try_from(fb.height).ok()?;
        let pitch = usize::try_from(fb.pitch).ok()?;
        let min_pitch = width.checked_mul(bpp_bytes)?;
        if pitch < min_pitch {
            return None;
        }
        fb.byte_len()?;
        Some(Self {
            width,
            height,
            pitch,
            format,
        })
    }
}

/// Bounds-checked text console rendering onto a linear RGB framebuffer slice.
pub struct FramebufferConsole<'a> {
    buf: &'a mut [u8],
    info: FramebufferInfo,
    fg: Rgb,
    bg: Rgb,
    scale: usize,
    margin_x: usize,
    margin_y: usize,
    cursor_col: usize,
    cursor_row: usize,
}

impl<'a> FramebufferConsole<'a> {
    /// Creates a console at 1× scale with zero margins and default colors.
    pub fn new(buf: &'a mut [u8], info: FramebufferInfo) -> Self {
        Self {
            buf,
            info,
            fg: DEFAULT_FG,
            bg: DEFAULT_BG,
            scale: 1,
            margin_x: 0,
            margin_y: 0,
            cursor_col: 0,
            cursor_row: 0,
        }
    }

    /// Sets integer glyph scaling factor (clamped to at least 1).
    pub fn with_scale(mut self, scale: usize) -> Self {
        self.scale = scale.max(1);
        self
    }

    /// Sets left and top pixel margins.
    pub fn with_margins(mut self, x: usize, y: usize) -> Self {
        self.margin_x = x;
        self.margin_y = y;
        self
    }

    /// Overrides foreground and background colors.
    pub fn with_colors(mut self, fg: Rgb, bg: Rgb) -> Self {
        self.fg = fg;
        self.bg = bg;
        self
    }

    /// Returns framebuffer geometry and pixel format.
    pub const fn info(&self) -> FramebufferInfo {
        self.info
    }

    /// Returns the character cell width in pixels (`8 * scale`).
    pub const fn cell_width(&self) -> usize {
        GLYPH_WIDTH * self.scale
    }

    /// Returns the character cell height in pixels (`(8 + 2) * scale`).
    pub const fn cell_height(&self) -> usize {
        (GLYPH_HEIGHT + 2) * self.scale
    }

    /// Returns the number of full character columns that fit inside the viewport.
    pub const fn cols(&self) -> usize {
        let usable = self.info.width.saturating_sub(self.margin_x);
        match usable.checked_div(self.cell_width()) {
            Some(v) => v,
            None => 0,
        }
    }

    /// Returns the number of full character rows that fit inside the viewport.
    pub const fn rows(&self) -> usize {
        let usable = self.info.height.saturating_sub(self.margin_y);
        match usable.checked_div(self.cell_height()) {
            Some(v) => v,
            None => 0,
        }
    }

    /// Writes a single pixel at `(x, y)` if in bounds and within `self.buf`.
    /// Returns `false` and performs no write when clipped.
    pub fn put_pixel(&mut self, x: usize, y: usize, color: Rgb) -> bool {
        if x >= self.info.width || y >= self.info.height {
            return false;
        }
        let Some(bpp_bytes) = self.info.format.bytes_per_pixel() else {
            return false;
        };
        let Some(row_off) = y.checked_mul(self.info.pitch) else {
            return false;
        };
        let Some(px_off) = x.checked_mul(bpp_bytes) else {
            return false;
        };
        let Some(offset) = row_off.checked_add(px_off) else {
            return false;
        };
        let Some(end) = offset.checked_add(bpp_bytes) else {
            return false;
        };
        if end > self.buf.len() {
            return false;
        }
        let packed = self.info.format.pack(color).to_le_bytes();
        self.buf[offset..end].copy_from_slice(&packed[..bpp_bytes]);
        true
    }

    /// Fills the entire visible framebuffer area (`0..width` × `0..height`)
    /// with the background color while leaving inter-scanline pitch padding untouched.
    pub fn clear(&mut self) {
        if let Some(bpp_bytes) = self.info.format.bytes_per_pixel()
            && let Some(row_bytes) = self.info.width.checked_mul(bpp_bytes)
        {
            let packed = self.info.format.pack(self.bg).to_le_bytes();
            let px = &packed[..bpp_bytes];
            for y in 0..self.info.height {
                let Some(row_start) = y.checked_mul(self.info.pitch) else {
                    break;
                };
                if row_start >= self.buf.len() {
                    break;
                }
                let row_end = row_start.saturating_add(row_bytes).min(self.buf.len());
                for chunk in self.buf[row_start..row_end].chunks_exact_mut(bpp_bytes) {
                    chunk.copy_from_slice(px);
                }
            }
        }
        self.cursor_col = 0;
        self.cursor_row = 0;
    }

    /// Draws `ch` at pixel origin `(px, py)` scaled by `self.scale`, clipping
    /// any out-of-bounds pixels cleanly.
    pub fn draw_glyph(&mut self, px: usize, py: usize, ch: char) {
        let bitmap = font::glyph(ch);
        let scale = self.scale;
        for gy in 0..GLYPH_HEIGHT {
            for gx in 0..GLYPH_WIDTH {
                let color = if font::pixel_on(bitmap, gx, gy) {
                    self.fg
                } else {
                    self.bg
                };
                for sy in 0..scale {
                    let Some(y) = py.checked_add(gy * scale + sy) else {
                        continue;
                    };
                    for sx in 0..scale {
                        let Some(x) = px.checked_add(gx * scale + sx) else {
                            continue;
                        };
                        let _ = self.put_pixel(x, y, color);
                    }
                }
            }
        }
    }

    /// Advances the console cursor and renders `ch`, handling `\r`, `\n`,
    /// line wrapping, and bottom-edge clipping without panicking.
    pub fn write_char(&mut self, ch: char) {
        match ch {
            '\r' => {
                self.cursor_col = 0;
            }
            '\n' => {
                self.cursor_col = 0;
                self.cursor_row = self.cursor_row.saturating_add(1);
            }
            other => {
                let cols = self.cols();
                let rows = self.rows();
                if cols == 0 || rows == 0 {
                    return;
                }
                if self.cursor_col >= cols {
                    self.cursor_col = 0;
                    self.cursor_row = self.cursor_row.saturating_add(1);
                }
                if self.cursor_row >= rows {
                    return;
                }
                let px = self
                    .margin_x
                    .saturating_add(self.cursor_col.saturating_mul(self.cell_width()));
                let py = self
                    .margin_y
                    .saturating_add(self.cursor_row.saturating_mul(self.cell_height()));
                self.draw_glyph(px, py, other);
                self.cursor_col += 1;
            }
        }
    }
}

impl fmt::Write for FramebufferConsole<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for ch in s.chars() {
            self.write_char(ch);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::fmt::Write as _;

    const BGRX_32: PixelFormat = PixelFormat {
        bpp: 32,
        red_mask_size: 8,
        red_mask_shift: 16,
        green_mask_size: 8,
        green_mask_shift: 8,
        blue_mask_size: 8,
        blue_mask_shift: 0,
    };

    const RGBX_32: PixelFormat = PixelFormat {
        bpp: 32,
        red_mask_size: 8,
        red_mask_shift: 0,
        green_mask_size: 8,
        green_mask_shift: 8,
        blue_mask_size: 8,
        blue_mask_shift: 16,
    };

    const RGB_565: PixelFormat = PixelFormat {
        bpp: 16,
        red_mask_size: 5,
        red_mask_shift: 11,
        green_mask_size: 6,
        green_mask_shift: 5,
        blue_mask_size: 5,
        blue_mask_shift: 0,
    };

    const RGB_24: PixelFormat = PixelFormat {
        bpp: 24,
        red_mask_size: 8,
        red_mask_shift: 16,
        green_mask_size: 8,
        green_mask_shift: 8,
        blue_mask_size: 8,
        blue_mask_shift: 0,
    };

    #[test]
    fn pack_rgb_handles_bgrx32_rgbx32_rgb24_and_rgb565_layouts() {
        let color = Rgb::new(0x12, 0x34, 0x56);
        assert_eq!(BGRX_32.pack(color), 0x0012_3456);
        assert_eq!(RGBX_32.pack(color), 0x0056_3412);
        assert_eq!(RGB_24.pack(color), 0x0012_3456);

        // White in RGB565: R=31<<11 | G=63<<5 | B=31 = 0xFFFF.
        assert_eq!(RGB_565.pack(Rgb::new(0xff, 0xff, 0xff)), 0xffff);
        // Pure red in RGB565: 0xF800; pure green: 0x07E0; pure blue: 0x001F.
        assert_eq!(RGB_565.pack(Rgb::new(0xff, 0x00, 0x00)), 0xf800);
        assert_eq!(RGB_565.pack(Rgb::new(0x00, 0xff, 0x00)), 0x07e0);
        assert_eq!(RGB_565.pack(Rgb::new(0x00, 0x00, 0xff)), 0x001f);

        // Degenerate shifts/sizes must not panic or overflow.
        let malformed = PixelFormat {
            bpp: 32,
            red_mask_size: 0,
            red_mask_shift: 40,
            green_mask_size: 32,
            green_mask_shift: 0,
            blue_mask_size: 8,
            blue_mask_shift: 32,
        };
        let _ = malformed.pack(color);
        assert_eq!(PixelFormat { bpp: 8, ..BGRX_32 }.bytes_per_pixel(), None);
    }

    #[test]
    fn clear_and_draw_glyph_respects_padded_pitch_and_pixel_bits() {
        // 16×10 framebuffer with 8 extra padding bytes per scanline.
        let width = 16;
        let height = 10;
        let pitch = width * 4 + 8;
        let sentinel = 0xa5u8;
        let mut buf = std::vec![sentinel; height * pitch];

        let info = FramebufferInfo {
            width,
            height,
            pitch,
            format: BGRX_32,
        };
        let fg = Rgb::new(0xff, 0x80, 0x20);
        let bg = Rgb::new(0x01, 0x02, 0x03);
        let mut con = FramebufferConsole::new(&mut buf, info).with_colors(fg, bg);
        con.clear();
        write!(con, "M0").unwrap();

        let fg_bytes = BGRX_32.pack(fg).to_le_bytes();
        let bg_bytes = BGRX_32.pack(bg).to_le_bytes();

        // Verify 'M' pixel (1, 0) is lit and (0, 0) is background.
        assert_eq!(&buf[0..4], &bg_bytes);
        assert_eq!(&buf[4..8], &fg_bytes);

        // Verify '0' starts at x=8; row 0 of '0' is 0x3c (x=10..13 lit).
        let zero_lit_off = 10 * 4;
        assert_eq!(&buf[zero_lit_off..zero_lit_off + 4], &fg_bytes);

        // Every scanline's trailing padding bytes must remain untouched.
        for y in 0..height {
            let pad_start = y * pitch + width * 4;
            assert!(
                buf[pad_start..pad_start + 8].iter().all(|&b| b == sentinel),
                "scanline {y} padding corrupted"
            );
        }
    }

    #[test]
    fn clipped_rendering_and_undersized_buffer_never_panic_or_overflow() {
        // Truncated backing slice smaller than `height * pitch`.
        let info = FramebufferInfo {
            width: 16,
            height: 20,
            pitch: 16 * 4,
            format: BGRX_32,
        };
        let mut short_buf = std::vec![0u8; 4 * info.pitch]; // only 4 rows backed
        let mut con = FramebufferConsole::new(&mut short_buf, info);
        assert!(con.put_pixel(0, 0, Rgb::new(1, 2, 3)));
        assert!(!con.put_pixel(0, 4, Rgb::new(1, 2, 3))); // past short_buf
        assert!(!con.put_pixel(16, 0, Rgb::new(1, 2, 3))); // past width
        assert!(!con.put_pixel(0, 20, Rgb::new(1, 2, 3))); // past height

        // Partially off-screen glyph draw must clip cleanly without panicking.
        con.draw_glyph(12, 2, 'M');
        // Multi-line overflow past viewport rows must clip cleanly.
        write!(con, "line1\nline2\nline3\nM0 ok").unwrap();
    }

    #[test]
    fn console_renders_in_16bpp_and_24bpp_with_newlines_and_wrapping() {
        // 16×20 in RGB565 (2 cols × 2 rows at 1x scale, cell_h=10).
        let info16 = FramebufferInfo {
            width: 16,
            height: 20,
            pitch: 16 * 2,
            format: RGB_565,
        };
        let mut buf16 = std::vec![0u8; info16.height * info16.pitch];
        let fg = Rgb::new(0xff, 0xff, 0xff);
        let bg = Rgb::new(0x00, 0x00, 0x00);
        let mut con16 = FramebufferConsole::new(&mut buf16, info16).with_colors(fg, bg);
        con16.clear();
        // Write "AB" (fills row 0) + "M" (wraps to row 1 at y=10, x=0).
        write!(con16, "ABM").unwrap();
        let row1_lit = 10 * info16.pitch + 2; // (x=1, y=10) is lit in 'M'
        assert_eq!(&buf16[row1_lit..row1_lit + 2], &0xffffu16.to_le_bytes());

        // 8×20 in 24bpp RGB, test explicit '\n' placing 'M' on row 1 (y=10).
        let info24 = FramebufferInfo {
            width: 8,
            height: 20,
            pitch: 8 * 3,
            format: RGB_24,
        };
        let mut buf24 = std::vec![0u8; info24.height * info24.pitch];
        let fg24 = Rgb::new(0x11, 0x22, 0x33);
        let mut con24 = FramebufferConsole::new(&mut buf24, info24).with_colors(fg24, bg);
        con24.clear();
        write!(con24, "\nM").unwrap();
        let row1_lit24 = 10 * info24.pitch + 3; // (x=1, y=10)
        assert_eq!(&buf24[row1_lit24..row1_lit24 + 3], &[0x33, 0x22, 0x11]);
    }

    #[test]
    fn from_limine_rejects_byte_len_above_isize_max() {
        let fb = Framebuffer {
            address: core::ptr::without_provenance_mut(0xffff_8000_0000_0000),
            width: 1,
            height: (isize::MAX as u64 / 4) + 1,
            pitch: 4,
            bpp: 32,
            memory_model: crate::limine::LIMINE_FRAMEBUFFER_RGB,
            red_mask_size: 8,
            red_mask_shift: 16,
            green_mask_size: 8,
            green_mask_shift: 8,
            blue_mask_size: 8,
            blue_mask_shift: 0,
            unused: [0; 7],
            edid_size: 0,
            edid: core::ptr::null(),
        };
        assert_eq!(FramebufferInfo::from_limine(&fb), None);
    }
}
