// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Pure-Rust zero-dependency software CPU rasterizer, damage-clipped compositor,
//! and RGBA8 -> BGRX8888 scanout presenter (`docs/plan/19-ui-library.md` §3, §9).
//!
//! Operates strictly in safe Rust (`unsafe_code = "forbid"`) over caller-owned
//! [`crate::scratch::FrameScratch`] buffers so warmed frames perform zero tracked
//! scratch allocations.

use core::fmt;

use crate::command::{
    CommandBackend, DrawCommand, MAX_CLIP_DEPTH, ReplayReport, ValidatedStream, ValidationError,
};
use crate::font::GlyphAtlas;
use crate::geometry::{PremulRgba8, RectI32};
use crate::scratch::GlyphRun;

/// Maximum clip stack entries supported without heap allocation (base damage clip + `MAX_CLIP_DEPTH`).
const MAX_STACK_CLIPS: usize = MAX_CLIP_DEPTH + 1;

/// Error returned when a pixel target or image buffer has invalid dimensions,
/// insufficient bytes, or exceeds `ImageStore`'s `u16` handle capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferError {
    /// Width or height exceeds `i32::MAX`, or `width * height * 4` overflows `usize`.
    InvalidDimensions { width: u32, height: u32 },
    /// Backing pixel slice is shorter than `width * height * 4` bytes.
    BufferTooShort {
        required_bytes: usize,
        available_bytes: usize,
    },
    /// `ImageStore` already holds `u16::MAX as usize + 1` images.
    ImageStoreFull { max_images: usize },
}

impl fmt::Display for BufferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidDimensions { width, height } => write!(
                f,
                "pixel buffer dimensions {width}x{height} exceed i32::MAX or overflow byte length"
            ),
            Self::BufferTooShort {
                required_bytes,
                available_bytes,
            } => write!(
                f,
                "pixel buffer has {available_bytes} bytes (< required {required_bytes})"
            ),
            Self::ImageStoreFull { max_images } => {
                write!(f, "image store reached maximum capacity ({max_images})")
            }
        }
    }
}

impl std::error::Error for BufferError {}

/// Validates `width <= i32::MAX`, `height <= i32::MAX`, and computes `width * height * 4`
/// with checked arithmetic.
#[inline]
fn checked_rgba8_len(width: u32, height: u32) -> Result<usize, BufferError> {
    if width > i32::MAX as u32 || height > i32::MAX as u32 {
        return Err(BufferError::InvalidDimensions { width, height });
    }
    let w = usize::try_from(width).map_err(|_| BufferError::InvalidDimensions { width, height })?;
    let h =
        usize::try_from(height).map_err(|_| BufferError::InvalidDimensions { width, height })?;
    w.checked_mul(h)
        .and_then(|px| px.checked_mul(4))
        .ok_or(BufferError::InvalidDimensions { width, height })
}

#[inline]
fn validate_rgba8_buffer(width: u32, height: u32, buf: &[u8]) -> Result<usize, BufferError> {
    let required = checked_rgba8_len(width, height)?;
    if buf.len() < required {
        return Err(BufferError::BufferTooShort {
            required_bytes: required,
            available_bytes: buf.len(),
        });
    }
    Ok(required)
}

/// Pre-decoded premultiplied RGBA8 raster image kept off the frame path
/// (`docs/plan/19-ui-library.md` §3.2).
#[derive(Debug, Clone)]
pub struct ImageData {
    pub width: u32,
    pub height: u32,
    pub opaque: bool,
    pub pixels: Vec<u8>,
}

impl ImageData {
    /// Validates that `width` and `height` fit within `i32::MAX` and that
    /// `pixels.len() >= width * height * 4`.
    pub fn validate(&self) -> Result<usize, BufferError> {
        validate_rgba8_buffer(self.width, self.height, &self.pixels)
    }
}

/// Collection of pre-decoded images referenced by handle in [`DrawCommand::BlitImage`].
#[derive(Debug, Clone)]
pub struct ImageStore {
    images: Vec<ImageData>,
}

impl ImageStore {
    /// Creates an empty store.
    #[must_use]
    pub const fn empty() -> Self {
        Self { images: Vec::new() }
    }

    /// Generates `count` deterministic procedural RGBA8 thumbnail images (`128x96`)
    /// off the frame path so image-grid benchmarks exercise realistic memory reads.
    #[must_use]
    pub fn procedural_gallery(count: usize) -> Self {
        let clamped = count.min(usize::from(u16::MAX) + 1);
        let mut images = Vec::with_capacity(clamped);
        for idx in 0..clamped {
            images.push(generate_procedural_thumbnail(idx as u32, 128, 96));
        }
        Self { images }
    }

    /// Number of images available by index.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.images.len()
    }

    /// Returns `true` if no images are stored.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    /// Borrows image `id` if in range.
    #[inline]
    #[must_use]
    pub fn get(&self, id: u16) -> Option<&ImageData> {
        self.images.get(id as usize)
    }

    /// Validates `image` dimensions/buffer length and inserts it if the `u16` handle
    /// table has room.
    pub fn try_push(&mut self, image: ImageData) -> Result<u16, BufferError> {
        image.validate()?;
        let id = u16::try_from(self.images.len()).map_err(|_| BufferError::ImageStoreFull {
            max_images: usize::from(u16::MAX) + 1,
        })?;
        self.images.push(image);
        Ok(id)
    }

    /// Test-only unchecked insert used to verify `blit_image_clipped`'s defensive bounds check.
    #[cfg(test)]
    pub(crate) fn push_unchecked_for_test(&mut self, image: ImageData) -> u16 {
        let id = self.images.len() as u16;
        self.images.push(image);
        id
    }
}

fn generate_procedural_thumbnail(seed: u32, width: u32, height: u32) -> ImageData {
    let mut pixels = vec![0u8; (width as usize) * (height as usize) * 4];
    let palette: [(u8, u8, u8); 8] = [
        (36, 98, 178),
        (164, 68, 92),
        (46, 134, 110),
        (178, 120, 44),
        (96, 74, 166),
        (42, 128, 152),
        (142, 82, 54),
        (72, 118, 66),
    ];
    let (br, bg, bb) = palette[(seed as usize) % palette.len()];
    let cx = (width / 2) as i32;
    let cy = (height / 2) as i32;

    for y in 0..height {
        let row_off = (y as usize) * (width as usize) * 4;
        for x in 0..width {
            let off = row_off + (x as usize) * 4;
            let gx = ((x * 96) / width) as u8;
            let gy = ((y * 80) / height) as u8;
            let pattern = match seed % 4 {
                0 => (((x + y) / 12) & 1) * 24,
                1 => {
                    let dx = x as i32 - cx;
                    let dy = y as i32 - cy;
                    let ring = (((dx * dx + dy * dy) / 256) as u32) & 3;
                    ring * 12
                }
                2 => (((x / 16) ^ (y / 16)) & 1) * 26,
                _ => (x.wrapping_mul(3) + y.wrapping_mul(5)) % 32,
            } as u8;

            let r = br.saturating_add(gx / 2).saturating_add(pattern);
            let g = bg.saturating_add(gy / 2).saturating_add(pattern / 2);
            let b = bb
                .saturating_add(((gx as u16 + gy as u16) / 3) as u8)
                .saturating_add(pattern / 3);
            pixels[off] = r;
            pixels[off + 1] = g;
            pixels[off + 2] = b;
            pixels[off + 3] = 255;
        }
    }

    ImageData {
        width,
        height,
        opaque: true,
        pixels,
    }
}

/// Borrowed read-only text/glyph/image resources consumed by [`SoftwareBackend`].
#[derive(Debug, Clone, Copy)]
pub struct RasterResources<'a> {
    pub glyph_runs: &'a [GlyphRun],
    pub text_buffer: &'a [u8],
    pub atlas: &'a GlyphAtlas,
    pub atlas_pixels: &'a [u8],
    pub images: &'a ImageStore,
}

impl RasterResources<'_> {
    /// Validates every glyph run referenced by `stream` against these resources
    /// before replay (`docs/plan/19-ui-library.md` §3.1).
    pub fn validate_stream(&self, stream: &ValidatedStream<'_>) -> Result<(), ValidationError> {
        stream.validate_glyph_runs(
            self.glyph_runs,
            self.text_buffer,
            self.atlas,
            self.atlas_pixels,
        )
    }
}

/// Pure-Rust software CPU rasterizer implementing [`CommandBackend`].
pub struct SoftwareBackend<'a> {
    width: u32,
    height: u32,
    fb: &'a mut [u8],
    resources: RasterResources<'a>,
}

impl<'a> SoftwareBackend<'a> {
    /// Creates a software rasterizer bound to premultiplied RGBA8 target `fb`,
    /// validating `width <= i32::MAX`, `height <= i32::MAX`, and `fb.len() >= width * height * 4`.
    pub fn new(
        width: u32,
        height: u32,
        fb: &'a mut [u8],
        resources: RasterResources<'a>,
    ) -> Result<Self, BufferError> {
        validate_rgba8_buffer(width, height, fb)?;
        Ok(Self {
            width,
            height,
            fb,
            resources,
        })
    }

    /// Returns `true` iff `stream`'s validated limits are compatible with this back end.
    #[inline]
    #[must_use]
    pub const fn supports_stream(&self, stream: &ValidatedStream<'_>) -> bool {
        stream.limits().max_clip_depth < MAX_STACK_CLIPS
    }

    #[inline]
    fn fill_rect_clipped(&mut self, rect: RectI32, clip: RectI32, color: PremulRgba8) -> bool {
        let Some(area) = rect.intersect(clip) else {
            return false;
        };
        if color.is_transparent() {
            return true;
        }
        fill_rgba8_rect(self.fb, self.width, area, color);
        true
    }

    fn fill_rounded_rect_clipped(
        &mut self,
        rect: RectI32,
        radius_px: u16,
        clip: RectI32,
        color: PremulRgba8,
    ) -> bool {
        let Some(visible) = rect.intersect(clip) else {
            return false;
        };
        if color.is_transparent() {
            return true;
        }
        let max_r = (rect.width.min(rect.height) / 2).clamp(0, i32::from(u16::MAX)) as u16;
        let r = radius_px.min(max_r) as i32;
        if r <= 0 {
            fill_rgba8_rect(self.fb, self.width, visible, color);
            return true;
        }

        let rx0 = rect.x;
        let ry0 = rect.y;
        let rx1 = rect.x + rect.width;
        let ry1 = rect.y + rect.height;

        // Fast path for the middle non-corner band.
        let mid_rect = RectI32::new(rx0, ry0 + r, rect.width, rect.height - 2 * r);
        if let Some(mid_vis) = mid_rect.intersect(visible) {
            fill_rgba8_rect(self.fb, self.width, mid_vis, color);
        }

        let r4 = (r as i64) * 4;
        let r4_sq = r4 * r4;
        let stride = (self.width as usize) * 4;
        let vis_x0 = visible.x;
        let vis_x1 = visible.x + visible.width;
        let vis_y0 = visible.y;
        let vis_y1 = visible.y + visible.height;

        // Draw top and bottom corner bands.
        let bands = [(ry0, ry0 + r, ry0 + r), (ry1 - r, ry1, ry1 - r)];
        for (band_y0, band_y1, cy_px) in bands {
            let y_start = vis_y0.max(band_y0);
            let y_end = vis_y1.min(band_y1);
            if y_start >= y_end {
                continue;
            }
            let cy4 = (cy_px as i64) * 4;

            // Middle solid span between left and right corner quadrants.
            let center_rect = RectI32::new(rx0 + r, y_start, rect.width - 2 * r, y_end - y_start);
            if let Some(center_vis) = center_rect.intersect(visible) {
                fill_rgba8_rect(self.fb, self.width, center_vis, color);
            }

            // Left and right corner quadrants with 2x2 integer subpixel AA.
            let left_cx4 = ((rx0 + r) as i64) * 4;
            let right_cx4 = ((rx1 - r) as i64) * 4;
            let lx_start = vis_x0.max(rx0);
            let lx_end = vis_x1.min(rx0 + r);
            let rx_start = vis_x0.max(rx1 - r);
            let rx_end = vis_x1.min(rx1);

            for y in y_start..y_end {
                let row_off = (y as usize) * stride;
                let py4 = (y as i64) * 4;

                for x in lx_start..lx_end {
                    let cov = corner_coverage_2x2((x as i64) * 4, py4, left_cx4, cy4, r4_sq);
                    if cov > 0 {
                        blend_pixel_coverage(self.fb, row_off + (x as usize) * 4, color, cov);
                    }
                }
                for x in rx_start..rx_end {
                    let cov = corner_coverage_2x2((x as i64) * 4, py4, right_cx4, cy4, r4_sq);
                    if cov > 0 {
                        blend_pixel_coverage(self.fb, row_off + (x as usize) * 4, color, cov);
                    }
                }
            }
        }
        true
    }

    fn stroke_rect_clipped(
        &mut self,
        rect: RectI32,
        width_px: u16,
        clip: RectI32,
        color: PremulRgba8,
    ) -> bool {
        if rect.intersect(clip).is_none() || width_px == 0 {
            return false;
        }
        let w = (width_px as i32).min(rect.width / 2).min(rect.height / 2);
        if w <= 0 {
            return self.fill_rect_clipped(rect, clip, color);
        }
        let top = RectI32::new(rect.x, rect.y, rect.width, w);
        let bottom = RectI32::new(rect.x, rect.y + rect.height - w, rect.width, w);
        let inner_h = rect.height - 2 * w;
        let left = RectI32::new(rect.x, rect.y + w, w, inner_h);
        let right = RectI32::new(rect.x + rect.width - w, rect.y + w, w, inner_h);

        let mut drawn = false;
        drawn |= self.fill_rect_clipped(top, clip, color);
        drawn |= self.fill_rect_clipped(bottom, clip, color);
        drawn |= self.fill_rect_clipped(left, clip, color);
        drawn |= self.fill_rect_clipped(right, clip, color);
        drawn
    }

    fn draw_glyph_run_clipped(&mut self, run_index: u32, clip: RectI32) -> bool {
        let Some(&run) = self.resources.glyph_runs.get(run_index as usize) else {
            return false;
        };
        if run.text_len == 0
            || !run.clip.is_valid()
            || !run.color.is_valid()
            || run.color.is_transparent()
        {
            return false;
        }
        let Some(required_atlas_bytes) = self.resources.atlas.required_bytes() else {
            return false;
        };
        if self.resources.atlas_pixels.len() < required_atlas_bytes {
            return false;
        }
        let atlas_w = self.resources.atlas.glyph_w();
        let atlas_h = self.resources.atlas.glyph_h();
        if run.glyph_w != atlas_w || run.glyph_h != atlas_h {
            return false;
        }
        let Some(run_clip) = run.clip.intersect(clip) else {
            return false;
        };

        let adv = i64::from(run.advance_x);
        let gw = i64::from(atlas_w);
        let gh = i64::from(atlas_h);
        if adv <= 0 || gw <= 0 || gh <= 0 {
            return false;
        }

        let origin_x = i64::from(run.origin_x);
        let origin_y = i64::from(run.origin_y);
        let text_len = i64::from(run.text_len);

        let clip_x0 = i64::from(run_clip.x);
        let clip_y0 = i64::from(run_clip.y);
        let clip_x1 = clip_x0 + i64::from(run_clip.width);
        let clip_y1 = clip_y0 + i64::from(run_clip.height);

        let run_x0 = origin_x;
        let run_x1 = origin_x + (text_len - 1) * adv + gw;
        let run_y0 = origin_y;
        let run_y1 = origin_y + gh;

        let vis_x0 = clip_x0.max(run_x0);
        let vis_x1 = clip_x1.min(run_x1);
        let vis_y0 = clip_y0.max(run_y0);
        let vis_y1 = clip_y1.min(run_y1);
        if vis_x0 >= vis_x1 || vis_y0 >= vis_y1 {
            return false;
        }

        let start_num = vis_x0 - origin_x - gw + 1;
        let start_idx_i64 = if start_num <= 0 {
            0
        } else {
            (start_num + adv - 1) / adv
        };
        let end_idx_i64 = ((vis_x1 - origin_x + adv - 1) / adv).clamp(0, text_len);
        if start_idx_i64 >= end_idx_i64 {
            return false;
        }
        let start_idx = start_idx_i64 as usize;
        let end_idx = end_idx_i64 as usize;

        let text_start = run.text_offset as usize;
        let Some(text_end) = text_start.checked_add(run.text_len as usize) else {
            return false;
        };
        let Some(bytes) = self.resources.text_buffer.get(text_start..text_end) else {
            return false;
        };

        let stride = (self.width as usize) * 4;
        let gw_usize = atlas_w as usize;
        let fg_opaque = run.color.is_opaque();
        let fg_bytes = run.color.to_bytes();

        for (i, &ch) in bytes[start_idx..end_idx].iter().enumerate() {
            if ch == b' ' {
                continue;
            }
            let glyph_x = origin_x + ((start_idx + i) as i64) * adv;
            let gx_start = vis_x0.max(glyph_x);
            let gx_end = vis_x1.min(glyph_x + gw);
            if gx_start >= gx_end {
                continue;
            }
            let Some(mask) = self
                .resources
                .atlas
                .glyph_bitmap(ch, self.resources.atlas_pixels)
            else {
                continue;
            };
            for y in vis_y0..vis_y1 {
                let sy = (y - origin_y) as usize;
                let row_start = sy * gw_usize;
                let Some(mask_row) = mask.get(row_start..row_start + gw_usize) else {
                    continue;
                };
                let fb_row = (y as usize) * stride;
                for x in gx_start..gx_end {
                    let sx = (x - glyph_x) as usize;
                    let cov = mask_row[sx];
                    if cov == 0 {
                        continue;
                    }
                    let px_off = fb_row + (x as usize) * 4;
                    if cov == 255 && fg_opaque {
                        self.fb[px_off..px_off + 4].copy_from_slice(&fg_bytes);
                    } else {
                        blend_pixel_coverage(self.fb, px_off, run.color, cov);
                    }
                }
            }
        }
        true
    }

    fn blit_image_clipped(
        &mut self,
        image_id: u16,
        dst_rect: RectI32,
        alpha: u8,
        clip: RectI32,
    ) -> bool {
        let Some(vis) = dst_rect.intersect(clip) else {
            return false;
        };
        if alpha == 0 || dst_rect.width <= 0 || dst_rect.height <= 0 {
            return false;
        }
        let Some(img) = self.resources.images.get(image_id) else {
            return false;
        };
        if img.width == 0 || img.height == 0 {
            return false;
        }
        if img.validate().is_err() {
            return false;
        }

        let dst_w = dst_rect.width as u64;
        let dst_h = dst_rect.height as u64;
        let u_step = ((img.width as u64) << 16) / dst_w;
        let v_step = ((img.height as u64) << 16) / dst_h;
        let src_stride = (img.width as usize) * 4;
        let dst_stride = (self.width as usize) * 4;
        let max_sx = (img.width - 1) as usize;
        let max_sy = (img.height - 1) as usize;
        let fast_opaque = img.opaque && alpha == 255;

        let x_offset = (i64::from(vis.x) - i64::from(dst_rect.x)) as u64;
        let y_offset = (i64::from(vis.y) - i64::from(dst_rect.y)) as u64;
        let u_start = x_offset.saturating_mul(u_step).saturating_add(u_step >> 1);
        let mut v_acc = y_offset.saturating_mul(v_step).saturating_add(v_step >> 1);

        let vis_x0 = vis.x as usize;
        let vis_w = vis.width as usize;

        for dy in 0..(vis.height as usize) {
            let sy = ((v_acc >> 16) as usize).min(max_sy);
            v_acc = v_acc.saturating_add(v_step);
            let src_start = sy * src_stride;
            let Some(src_row) = img.pixels.get(src_start..src_start + src_stride) else {
                return false;
            };
            let dst_y = (vis.y as usize) + dy;
            let dst_row_start = dst_y * dst_stride + vis_x0 * 4;
            let Some(dst_row) = self.fb.get_mut(dst_row_start..dst_row_start + vis_w * 4) else {
                return false;
            };

            let mut u_acc = u_start;
            if fast_opaque {
                for dst_px in dst_row.as_chunks_mut::<4>().0 {
                    let sx = ((u_acc >> 16) as usize).min(max_sx);
                    u_acc = u_acc.saturating_add(u_step);
                    let s = sx * 4;
                    dst_px.copy_from_slice(&src_row[s..s + 4]);
                }
            } else {
                for dst_px in dst_row.as_chunks_mut::<4>().0 {
                    let sx = ((u_acc >> 16) as usize).min(max_sx);
                    u_acc = u_acc.saturating_add(u_step);
                    let s = sx * 4;
                    let src = PremulRgba8::from_bytes([
                        src_row[s],
                        src_row[s + 1],
                        src_row[s + 2],
                        src_row[s + 3],
                    ])
                    .scale_coverage(alpha);
                    let dst = PremulRgba8::from_bytes(*dst_px);
                    *dst_px = PremulRgba8::blend_over(src, dst).to_bytes();
                }
            }
        }
        true
    }
}

impl CommandBackend for SoftwareBackend<'_> {
    fn replay_validated(&mut self, stream: &ValidatedStream<'_>) -> ReplayReport {
        if !self.supports_stream(stream) {
            return ReplayReport {
                commands_executed: 0,
                commands_culled: stream.commands().len(),
                damage_rects_processed: 0,
            };
        }

        let canvas = RectI32::from_size(self.width, self.height);
        let mut executed = 0usize;
        let mut culled = 0usize;
        let mut rects_processed = 0usize;

        for &dmg in stream.damage() {
            let Some(base_clip) = dmg.intersect(canvas) else {
                continue;
            };
            rects_processed += 1;

            let mut clip_stack = [None::<RectI32>; MAX_STACK_CLIPS];
            clip_stack[0] = Some(base_clip);
            let mut clip_depth = 1usize;
            let mut overflow_depth = 0usize;

            for &cmd in stream.commands() {
                let active_clip = if overflow_depth > 0 {
                    None
                } else {
                    clip_stack[clip_depth - 1]
                };
                match cmd {
                    DrawCommand::PushClip { rect } => {
                        if overflow_depth > 0 || clip_depth >= MAX_STACK_CLIPS {
                            overflow_depth = overflow_depth.saturating_add(1);
                        } else {
                            let next = active_clip.and_then(|c| c.intersect(rect));
                            clip_stack[clip_depth] = next;
                            clip_depth += 1;
                        }
                    }
                    DrawCommand::PopClip => {
                        if overflow_depth > 0 {
                            overflow_depth -= 1;
                        } else if clip_depth > 1 {
                            clip_depth -= 1;
                        }
                    }
                    DrawCommand::Clear { color } => {
                        if let Some(c) = active_clip {
                            fill_rgba8_rect(self.fb, self.width, c, color);
                            executed += 1;
                        } else {
                            culled += 1;
                        }
                    }
                    DrawCommand::FillRect { rect, color } => {
                        if let Some(c) = active_clip
                            && self.fill_rect_clipped(rect, c, color)
                        {
                            executed += 1;
                        } else {
                            culled += 1;
                        }
                    }
                    DrawCommand::FillRoundedRect {
                        rect,
                        radius_px,
                        color,
                    } => {
                        if let Some(c) = active_clip
                            && self.fill_rounded_rect_clipped(rect, radius_px, c, color)
                        {
                            executed += 1;
                        } else {
                            culled += 1;
                        }
                    }
                    DrawCommand::StrokeRect {
                        rect,
                        width_px,
                        color,
                    } => {
                        if let Some(c) = active_clip
                            && self.stroke_rect_clipped(rect, width_px, c, color)
                        {
                            executed += 1;
                        } else {
                            culled += 1;
                        }
                    }
                    DrawCommand::DrawGlyphRun { run_index } => {
                        if let Some(c) = active_clip
                            && self.draw_glyph_run_clipped(run_index, c)
                        {
                            executed += 1;
                        } else {
                            culled += 1;
                        }
                    }
                    DrawCommand::BlitImage {
                        image_id,
                        dst_rect,
                        alpha,
                    } => {
                        if let Some(c) = active_clip
                            && self.blit_image_clipped(image_id, dst_rect, alpha, c)
                        {
                            executed += 1;
                        } else {
                            culled += 1;
                        }
                    }
                }
            }
        }

        ReplayReport {
            commands_executed: executed,
            commands_culled: culled,
            damage_rects_processed: rects_processed,
        }
    }
}

/// Compositor-level overlay layers blended on top of the rasterized scene buffer
/// during the `Composite` phase (`docs/plan/19-ui-library.md` §3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlaySpec {
    /// Translucent shell HUD/status strip blended over the top edge.
    pub hud_bar: RectI32,
    /// Premultiplied translucent tint for `hud_bar`.
    pub hud_tint: PremulRgba8,
    /// Current physical bounding box of the software pointer cursor sprite.
    pub cursor_rect: RectI32,
    /// Fill colour of the pointer cursor arrow.
    pub cursor_fill: PremulRgba8,
    /// Outline colour of the pointer cursor arrow.
    pub cursor_outline: PremulRgba8,
}

/// Phase 4 (`Composite`): copies `scene_rgba8` into `composite_rgba8` strictly over
/// `damage`, then blends the translucent shell HUD bar and cursor sprite.
pub fn composite_damage(
    width: u32,
    height: u32,
    scene_rgba8: &[u8],
    composite_rgba8: &mut [u8],
    damage: &[RectI32],
    overlay: &OverlaySpec,
) -> Result<(), BufferError> {
    validate_rgba8_buffer(width, height, scene_rgba8)?;
    validate_rgba8_buffer(width, height, composite_rgba8)?;
    let canvas = RectI32::from_size(width, height);
    let stride = (width as usize) * 4;

    for &raw_dmg in damage {
        let Some(dmg) = raw_dmg.intersect(canvas) else {
            continue;
        };

        // 1. Copy scene pixels inside the damaged rectangle into compositor backbuffer.
        let x0 = (dmg.x as usize) * 4;
        let row_bytes = (dmg.width as usize) * 4;
        for y in dmg.y..(dmg.y + dmg.height) {
            let off = (y as usize) * stride + x0;
            composite_rgba8[off..off + row_bytes]
                .copy_from_slice(&scene_rgba8[off..off + row_bytes]);
        }

        // 2. Blend translucent HUD strip where it intersects damage.
        if !overlay.hud_tint.is_transparent()
            && let Some(hud_vis) = overlay.hud_bar.intersect(dmg)
        {
            fill_rgba8_rect(composite_rgba8, width, hud_vis, overlay.hud_tint);
        }

        // 3. Composite pointer cursor arrow sprite last (`19-ui-library.md` §3.2).
        if let Some(cur_vis) = overlay.cursor_rect.intersect(dmg) {
            draw_cursor_sprite(composite_rgba8, width, overlay, cur_vis);
        }
    }
    Ok(())
}

/// Phase 5 (`Present`): converts damaged pixels from premultiplied `RGBA8` to
/// scanout `BGRX8888` (`DRM_FORMAT_XRGB8888`) row-by-row.
pub fn present_damage(
    width: u32,
    height: u32,
    composite_rgba8: &[u8],
    scanout_bgrx8: &mut [u8],
    damage: &[RectI32],
) -> Result<(), BufferError> {
    validate_rgba8_buffer(width, height, composite_rgba8)?;
    validate_rgba8_buffer(width, height, scanout_bgrx8)?;
    let canvas = RectI32::from_size(width, height);
    let stride = (width as usize) * 4;

    for &raw_dmg in damage {
        let Some(dmg) = raw_dmg.intersect(canvas) else {
            continue;
        };
        let x0 = (dmg.x as usize) * 4;
        let row_bytes = (dmg.width as usize) * 4;
        for y in dmg.y..(dmg.y + dmg.height) {
            let off = (y as usize) * stride + x0;
            let src_row = &composite_rgba8[off..off + row_bytes];
            let dst_row = &mut scanout_bgrx8[off..off + row_bytes];
            for (s, d) in src_row
                .as_chunks::<4>()
                .0
                .iter()
                .zip(dst_row.as_chunks_mut::<4>().0)
            {
                d[0] = s[2];
                d[1] = s[1];
                d[2] = s[0];
                d[3] = 0xFF;
            }
        }
    }
    Ok(())
}

#[inline]
fn corner_coverage_2x2(px4: i64, py4: i64, cx4: i64, cy4: i64, r4_sq: i64) -> u8 {
    let mut hits = 0u32;
    let dx0 = px4 + 1 - cx4;
    let dx1 = px4 + 3 - cx4;
    let dy0 = py4 + 1 - cy4;
    let dy1 = py4 + 3 - cy4;
    let dx0_sq = dx0 * dx0;
    let dx1_sq = dx1 * dx1;
    let dy0_sq = dy0 * dy0;
    let dy1_sq = dy1 * dy1;
    if dx0_sq + dy0_sq <= r4_sq {
        hits += 1;
    }
    if dx1_sq + dy0_sq <= r4_sq {
        hits += 1;
    }
    if dx0_sq + dy1_sq <= r4_sq {
        hits += 1;
    }
    if dx1_sq + dy1_sq <= r4_sq {
        hits += 1;
    }
    match hits {
        0 => 0,
        1 => 64,
        2 => 128,
        3 => 191,
        _ => 255,
    }
}

#[inline]
fn blend_pixel_coverage(fb: &mut [u8], px_off: usize, color: PremulRgba8, coverage: u8) {
    let src = color.scale_coverage(coverage);
    if src.is_opaque() {
        fb[px_off..px_off + 4].copy_from_slice(&src.to_bytes());
    } else if !src.is_transparent() {
        let dst =
            PremulRgba8::from_bytes([fb[px_off], fb[px_off + 1], fb[px_off + 2], fb[px_off + 3]]);
        fb[px_off..px_off + 4].copy_from_slice(&PremulRgba8::blend_over(src, dst).to_bytes());
    }
}

#[inline]
fn fill_rgba8_rect(fb: &mut [u8], width: u32, area: RectI32, color: PremulRgba8) {
    let stride = (width as usize) * 4;
    let x0 = (area.x as usize) * 4;
    let row_bytes = (area.width as usize) * 4;
    let px = color.to_bytes();

    if color.is_opaque() {
        for y in area.y..(area.y + area.height) {
            let off = (y as usize) * stride + x0;
            let row = &mut fb[off..off + row_bytes];
            for chunk in row.as_chunks_mut::<4>().0 {
                *chunk = px;
            }
        }
    } else {
        for y in area.y..(area.y + area.height) {
            let off = (y as usize) * stride + x0;
            let row = &mut fb[off..off + row_bytes];
            for chunk in row.as_chunks_mut::<4>().0 {
                let dst = PremulRgba8::from_bytes(*chunk);
                *chunk = PremulRgba8::blend_over(color, dst).to_bytes();
            }
        }
    }
}

fn draw_cursor_sprite(fb: &mut [u8], width: u32, overlay: &OverlaySpec, vis: RectI32) {
    let cr = overlay.cursor_rect;
    if cr.width <= 0 || cr.height <= 0 {
        return;
    }
    let stride = (width as usize) * 4;
    let w = i64::from(cr.width);
    let h = i64::from(cr.height);
    // Triangular pointer arrow widening down to 70% height, then a slim tail.
    let body_h = ((h * 7) / 10).max(2);

    for y in vis.y..(vis.y + vis.height) {
        let ly = i64::from(y) - i64::from(cr.y);
        let max_x = if ly < body_h {
            ((ly + 1) * w) / body_h
        } else {
            (w / 3).max(2)
        };
        let row_off = (y as usize) * stride;
        for x in vis.x..(vis.x + vis.width) {
            let lx = i64::from(x) - i64::from(cr.x);
            if lx >= max_x {
                continue;
            }
            let is_border = lx == 0 || ly == 0 || lx + 1 == max_x || ly + 1 == h;
            let col = if is_border {
                overlay.cursor_outline
            } else {
                overlay.cursor_fill
            };
            blend_pixel_coverage(fb, row_off + (x as usize) * 4, col, 255);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{CommandStream, RetainedCommandStream, ValidationLimits};
    use crate::font::shape_line_run;
    use crate::geometry::ScaleFactor;
    use crate::scratch::{FrameScratch, TrackedVec};

    #[test]
    fn software_backend_renders_exact_pixels_for_primitives_clips_glyphs_images_and_present() {
        let width = 64u32;
        let height = 48u32;
        let mut scratch = FrameScratch::with_canvas(width, height);
        let mut atlas = GlyphAtlas::new();
        atlas.ensure_warmed(ScaleFactor::One, &mut scratch.glyph_atlas_pixels);

        let (off, len) = scratch.append_text(b"A");
        scratch.glyph_runs.push(shape_line_run(
            RectI32::new(4, 20, 16, 12),
            PremulRgba8::opaque(250, 240, 230),
            ScaleFactor::One,
            off,
            len,
        ));

        let mut images = ImageStore::empty();
        images
            .try_push(ImageData {
                width: 2,
                height: 2,
                opaque: true,
                pixels: vec![
                    10, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255, 100, 110, 120, 255,
                ],
            })
            .expect("valid 2x2 image");

        let bounds = RectI32::from_size(width, height);
        scratch.command_stream.set_full_damage(bounds);
        scratch.command_stream.record(DrawCommand::Clear {
            color: PremulRgba8::opaque(10, 20, 30),
        });
        scratch.command_stream.record(DrawCommand::PushClip {
            rect: RectI32::new(10, 4, 12, 12),
        });
        scratch.command_stream.record(DrawCommand::FillRect {
            rect: RectI32::new(8, 2, 20, 20),
            color: PremulRgba8::opaque(200, 100, 50),
        });
        scratch.command_stream.record(DrawCommand::PopClip);
        scratch
            .command_stream
            .record(DrawCommand::DrawGlyphRun { run_index: 0 });
        scratch.command_stream.record(DrawCommand::BlitImage {
            image_id: 0,
            dst_rect: RectI32::new(40, 4, 8, 8),
            alpha: 255,
        });

        let limits = ValidationLimits::for_canvas(width, height, scratch.glyph_runs.len(), 1);
        let validated = scratch.command_stream.validate(&limits).expect("valid");
        let mut backend = SoftwareBackend::new(
            width,
            height,
            scratch.scene_rgba8.as_mut_slice(),
            RasterResources {
                glyph_runs: scratch.glyph_runs.as_slice(),
                text_buffer: scratch.text_buffer.as_slice(),
                atlas: &atlas,
                atlas_pixels: scratch.glyph_atlas_pixels.as_slice(),
                images: &images,
            },
        )
        .expect("valid framebuffer");
        let report = backend.replay_validated(&validated);
        assert_eq!(report.commands_executed, 4);

        let pixel = |buf: &[u8], x: usize, y: usize| -> [u8; 4] {
            let idx = (y * (width as usize) + x) * 4;
            [buf[idx], buf[idx + 1], buf[idx + 2], buf[idx + 3]]
        };

        // Outside clip remains clear colour; inside clip gets FillRect colour.
        assert_eq!(
            pixel(scratch.scene_rgba8.as_slice(), 9, 5),
            [10, 20, 30, 255]
        );
        assert_eq!(
            pixel(scratch.scene_rgba8.as_slice(), 10, 5),
            [200, 100, 50, 255]
        );
        // BlitImage top-left corner matches image pixel (0,0) = [10,20,30,255] and bottom-right = [100,110,120,255].
        assert_eq!(
            pixel(scratch.scene_rgba8.as_slice(), 47, 11),
            [100, 110, 120, 255]
        );

        // Glyph 'A' lit pixels inside (4..12, 22..30) must contain foreground colour.
        let mut glyph_lit = 0usize;
        for y in 20..32 {
            for x in 4..12 {
                if pixel(scratch.scene_rgba8.as_slice(), x, y) == [250, 240, 230, 255] {
                    glyph_lit += 1;
                }
            }
        }
        assert!(glyph_lit > 10, "expected glyph 'A' pixels to be rasterized");

        // Composite + Present BGRX channel swap check.
        let overlay = OverlaySpec {
            hud_bar: RectI32::EMPTY,
            hud_tint: PremulRgba8::TRANSPARENT,
            cursor_rect: RectI32::new(56, 36, 6, 8),
            cursor_fill: PremulRgba8::opaque(255, 255, 255),
            cursor_outline: PremulRgba8::opaque(0, 0, 0),
        };
        let mut dmg = TrackedVec::with_capacity(2);
        dmg.push(bounds);
        composite_damage(
            width,
            height,
            scratch.scene_rgba8.as_slice(),
            scratch.composite_rgba8.as_mut_slice(),
            dmg.as_slice(),
            &overlay,
        )
        .expect("valid composite buffers");
        present_damage(
            width,
            height,
            scratch.composite_rgba8.as_slice(),
            scratch.scanout_bgrx8.as_mut_slice(),
            dmg.as_slice(),
        )
        .expect("valid present buffers");
        // RGBA [200, 100, 50, 255] -> BGRX [50, 100, 200, 255].
        assert_eq!(
            pixel(scratch.scanout_bgrx8.as_slice(), 10, 5),
            [50, 100, 200, 255]
        );
        // Cursor tip at (56, 36) is outline black -> [0, 0, 0, 255].
        assert_eq!(
            pixel(scratch.scanout_bgrx8.as_slice(), 56, 36),
            [0, 0, 0, 255]
        );
    }

    #[test]
    fn damage_clipping_culls_commands_outside_damage_rect() {
        let width = 64u32;
        let height = 64u32;
        let mut fb = vec![0u8; (width * height * 4) as usize];
        let atlas = GlyphAtlas::new();
        let images = ImageStore::empty();

        let mut stream = RetainedCommandStream::with_capacity(8, 2);
        stream.add_damage(
            RectI32::new(0, 0, 16, 16),
            RectI32::from_size(width, height),
        );
        stream.record(DrawCommand::Clear {
            color: PremulRgba8::opaque(5, 5, 5),
        });
        stream.record(DrawCommand::FillRect {
            rect: RectI32::new(32, 32, 16, 16),
            color: PremulRgba8::opaque(255, 0, 0),
        });

        let limits = ValidationLimits::for_canvas(width, height, 0, 0);
        let validated = stream.validate(&limits).expect("valid");
        let mut backend = SoftwareBackend::new(
            width,
            height,
            &mut fb,
            RasterResources {
                glyph_runs: &[],
                text_buffer: &[],
                atlas: &atlas,
                atlas_pixels: &[],
                images: &images,
            },
        )
        .expect("valid framebuffer");
        let report = backend.replay_validated(&validated);
        assert_eq!(report.commands_executed, 1);
        assert_eq!(report.commands_culled, 1);
        // Pixel outside damage rect stays untouched (0).
        let off = (35 * 64 + 35) * 4;
        assert_eq!(&fb[off..off + 4], &[0, 0, 0, 0]);
    }

    #[test]
    fn negative_glyph_run_unwarmed_short_atlas_mismatched_dims_and_extreme_origin_do_not_panic() {
        let width = 64u32;
        let height = 32u32;
        let mut fb = vec![0u8; (width * height * 4) as usize];
        let images = ImageStore::empty();

        let mut stream = RetainedCommandStream::with_capacity(4, 2);
        stream.set_full_damage(RectI32::from_size(width, height));
        stream.record(DrawCommand::DrawGlyphRun { run_index: 0 });
        let limits = ValidationLimits::for_canvas(width, height, 1, 0);
        let validated = stream.validate(&limits).expect("stream syntax valid");

        let text = b"A";
        let valid_run = shape_line_run(
            RectI32::new(0, 0, 32, 16),
            PremulRgba8::opaque(255, 255, 255),
            ScaleFactor::One,
            0,
            1,
        );

        // 1. Unwarmed atlas: rejected by validate_stream and safely culled during replay.
        let unwarmed_atlas = GlyphAtlas::new();
        let unwarmed_res = RasterResources {
            glyph_runs: &[valid_run],
            text_buffer: text,
            atlas: &unwarmed_atlas,
            atlas_pixels: &[],
            images: &images,
        };
        assert_eq!(
            unwarmed_res.validate_stream(&validated).unwrap_err(),
            ValidationError::GlyphAtlasUnwarmed { command_index: 0 }
        );
        let mut backend = SoftwareBackend::new(width, height, &mut fb, unwarmed_res).expect("fb");
        let rep = backend.replay_validated(&validated);
        assert_eq!(rep.commands_executed, 0);
        assert_eq!(rep.commands_culled, 1);

        // 2. Warmed atlas with short atlas_pixels slice: rejected and culled without panic.
        let mut atlas = GlyphAtlas::new();
        let mut atlas_pixels = TrackedVec::new();
        atlas.ensure_warmed(ScaleFactor::One, &mut atlas_pixels);
        let short_res = RasterResources {
            glyph_runs: &[valid_run],
            text_buffer: text,
            atlas: &atlas,
            atlas_pixels: &atlas_pixels.as_slice()[..16],
            images: &images,
        };
        assert!(matches!(
            short_res.validate_stream(&validated).unwrap_err(),
            ValidationError::GlyphAtlasBufferTooShort {
                command_index: 0,
                ..
            }
        ));
        let mut backend = SoftwareBackend::new(width, height, &mut fb, short_res).expect("fb");
        let rep = backend.replay_validated(&validated);
        assert_eq!(rep.commands_executed, 0);
        assert_eq!(rep.commands_culled, 1);

        // 3. Mismatched run.glyph_w/glyph_h (e.g. 16x16 run against 8x8 atlas).
        let mut mismatched_run = valid_run;
        mismatched_run.glyph_w = 16;
        mismatched_run.glyph_h = 16;
        let mismatch_res = RasterResources {
            glyph_runs: &[mismatched_run],
            text_buffer: text,
            atlas: &atlas,
            atlas_pixels: atlas_pixels.as_slice(),
            images: &images,
        };
        assert_eq!(
            mismatch_res.validate_stream(&validated).unwrap_err(),
            ValidationError::GlyphRunAtlasMismatch {
                command_index: 0,
                run_index: 0,
                run_dims: (16, 16),
                atlas_dims: (8, 8),
            }
        );
        let mut backend = SoftwareBackend::new(width, height, &mut fb, mismatch_res).expect("fb");
        let rep = backend.replay_validated(&validated);
        assert_eq!(rep.commands_executed, 0);
        assert_eq!(rep.commands_culled, 1);

        // 4. Extreme negative origin_x with large text_len * advance_x that overflows i32
        // arithmetic: glyph #32_768 lands exactly at x = 0 (-32_768 * 65_535 + 32_768 * 65_535).
        let mut long_text = vec![b' '; 65_535];
        long_text[32_768] = b'A';
        let extreme_run = GlyphRun {
            origin_x: -2_147_450_880,
            origin_y: 4,
            clip: RectI32::new(0, 0, width as i32, height as i32),
            color: PremulRgba8::opaque(120, 220, 180),
            scale: ScaleFactor::One,
            text_offset: 0,
            text_len: 65_535,
            advance_x: 65_535,
            glyph_w: 8,
            glyph_h: 8,
        };
        let extreme_res = RasterResources {
            glyph_runs: &[extreme_run],
            text_buffer: &long_text,
            atlas: &atlas,
            atlas_pixels: atlas_pixels.as_slice(),
            images: &images,
        };
        assert!(extreme_res.validate_stream(&validated).is_ok());
        let mut backend = SoftwareBackend::new(width, height, &mut fb, extreme_res).expect("fb");
        let rep = backend.replay_validated(&validated);
        assert_eq!(rep.commands_executed, 1);
        // Verify glyph 'A' actually rendered near x in 0..8, y in 4..12 without panic.
        let mut lit = 0usize;
        for y in 4..12usize {
            for x in 0..8usize {
                let off = (y * (width as usize) + x) * 4;
                if fb[off..off + 4] == [120, 220, 180, 255] {
                    lit += 1;
                }
            }
        }
        assert!(
            lit > 10,
            "expected glyph 'A' at x=0 under extreme negative origin_x"
        );

        // Also test origin_x = i32::MIN and origin_y = i32::MAX - 2 (no overflow/panic).
        let min_origin_run = GlyphRun {
            origin_x: i32::MIN,
            origin_y: i32::MAX - 2,
            clip: RectI32::new(0, 0, width as i32, height as i32),
            color: PremulRgba8::opaque(255, 255, 255),
            scale: ScaleFactor::One,
            text_offset: 0,
            text_len: 65_535,
            advance_x: 65_535,
            glyph_w: 8,
            glyph_h: 8,
        };
        let min_res = RasterResources {
            glyph_runs: &[min_origin_run],
            text_buffer: &long_text,
            atlas: &atlas,
            atlas_pixels: atlas_pixels.as_slice(),
            images: &images,
        };
        let mut backend = SoftwareBackend::new(width, height, &mut fb, min_res).expect("fb");
        let rep = backend.replay_validated(&validated);
        assert_eq!(rep.commands_executed, 0);
        assert_eq!(rep.commands_culled, 1);
    }

    #[test]
    fn clip_overflow_beyond_max_depth_with_empty_inner_clip_never_escapes() {
        let width = 32u32;
        let height = 32u32;
        let bounds = RectI32::from_size(width, height);
        let atlas = GlyphAtlas::new();
        let images = ImageStore::empty();
        let res = RasterResources {
            glyph_runs: &[],
            text_buffer: &[],
            atlas: &atlas,
            atlas_pixels: &[],
            images: &images,
        };

        // Build >32 nested clips: clips 1..=31 restrict to (0, 0, 16, 16), clip 32 is empty,
        // then clips 33 and 34 overflow the fixed stack. Draws inside the overflow AND after
        // popping 34 & 33 (still inside empty clip 32!) must remain completely culled; only
        // a draw after popping empty clip 32 (back inside clip 31) may paint inside (0..16).
        let mut cmds = Vec::new();
        for _ in 0..(MAX_CLIP_DEPTH - 1) {
            cmds.push(DrawCommand::PushClip {
                rect: RectI32::new(0, 0, 16, 16),
            });
        }
        // Clip #32: empty inner clip (disjoint from (0, 0, 16, 16)).
        cmds.push(DrawCommand::PushClip {
            rect: RectI32::new(20, 20, 8, 8),
        });
        // Clips #33 and #34: exceed MAX_CLIP_DEPTH.
        cmds.push(DrawCommand::PushClip {
            rect: RectI32::new(0, 0, 16, 16),
        });
        cmds.push(DrawCommand::PushClip {
            rect: RectI32::new(0, 0, 16, 16),
        });
        // Draw while overflowed (must be culled).
        cmds.push(DrawCommand::FillRect {
            rect: bounds,
            color: PremulRgba8::opaque(255, 0, 0),
        });
        // Pop overflow clips #34 and #33: still inside empty clip #32!
        cmds.push(DrawCommand::PopClip);
        cmds.push(DrawCommand::PopClip);
        // Draw while still inside empty clip #32 (old bug prematurely popped #32 and painted!).
        cmds.push(DrawCommand::FillRect {
            rect: bounds,
            color: PremulRgba8::opaque(255, 0, 0),
        });
        // Pop empty clip #32 -> back inside clip #31 (0, 0, 16, 16).
        cmds.push(DrawCommand::PopClip);
        // Draw inside clip #31 (must paint (4, 4) green, and NOT escape to (24, 24)).
        cmds.push(DrawCommand::FillRect {
            rect: bounds,
            color: PremulRgba8::opaque(0, 200, 0),
        });
        for _ in 0..(MAX_CLIP_DEPTH - 1) {
            cmds.push(DrawCommand::PopClip);
        }

        // 1. RetainedCommandStream::validate rejects >32 clips even with max_clip_depth = 64.
        let mut stream = RetainedCommandStream::new();
        stream.set_full_damage(bounds);
        for &cmd in &cmds {
            stream.record(cmd);
        }
        let mut high_limits = ValidationLimits::for_canvas(width, height, 0, 0);
        high_limits.max_clip_depth = 64;
        assert_eq!(
            stream.validate(&high_limits).unwrap_err(),
            ValidationError::ClipStackOverflow {
                command_index: MAX_CLIP_DEPTH,
                max_depth: MAX_CLIP_DEPTH,
            }
        );

        // 2. Incompatible ValidatedStream (limits.max_clip_depth > MAX_CLIP_DEPTH) fails closed.
        let dmg = [bounds];
        let mut fb_incompat = vec![0u8; (width * height * 4) as usize];
        let incompat = ValidatedStream::from_raw_for_test(&cmds, &dmg, high_limits);
        let mut backend_incompat =
            SoftwareBackend::new(width, height, &mut fb_incompat, res).expect("fb");
        assert!(!backend_incompat.supports_stream(&incompat));
        let rep_incompat = backend_incompat.replay_validated(&incompat);
        assert_eq!(rep_incompat.commands_executed, 0);
        assert!(fb_incompat.iter().all(|&b| b == 0));

        // 3. Defense-in-depth overflow_depth tracking inside SoftwareBackend prevents clip escape.
        let mut fb = vec![0u8; (width * height * 4) as usize];
        let compat_limits = ValidationLimits::for_canvas(width, height, 0, 0);
        let raw_overflow = ValidatedStream::from_raw_for_test(&cmds, &dmg, compat_limits);
        let mut backend = SoftwareBackend::new(width, height, &mut fb, res).expect("fb");
        let rep = backend.replay_validated(&raw_overflow);
        // Only the single FillRect after popping empty clip #32 executes; the two red FillRects are culled.
        assert_eq!(rep.commands_executed, 1);
        assert_eq!(rep.commands_culled, 2);

        let px = |x: usize, y: usize| -> [u8; 4] {
            let off = (y * (width as usize) + x) * 4;
            [fb[off], fb[off + 1], fb[off + 2], fb[off + 3]]
        };
        assert_eq!(px(4, 4), [0, 200, 0, 255]);
        assert_eq!(px(24, 24), [0, 0, 0, 0]);
    }

    #[test]
    fn negative_undersized_framebuffers_truncated_images_and_extreme_cursor_bounds() {
        let atlas = GlyphAtlas::new();
        let images = ImageStore::empty();
        let res = RasterResources {
            glyph_runs: &[],
            text_buffer: &[],
            atlas: &atlas,
            atlas_pixels: &[],
            images: &images,
        };

        // 1. Undersized framebuffer & >i32::MAX dimensions rejected by SoftwareBackend::new.
        let mut short_fb = vec![0u8; 16 * 16 * 4 - 4];
        assert_eq!(
            SoftwareBackend::new(16, 16, &mut short_fb, res)
                .err()
                .expect("must reject short fb"),
            BufferError::BufferTooShort {
                required_bytes: 16 * 16 * 4,
                available_bytes: 16 * 16 * 4 - 4,
            }
        );
        assert_eq!(
            SoftwareBackend::new(u32::MAX, 1, &mut short_fb, res)
                .err()
                .expect("must reject >i32::MAX width"),
            BufferError::InvalidDimensions {
                width: u32::MAX,
                height: 1,
            }
        );

        // 2. Undersized buffers rejected by composite_damage and present_damage.
        let full_buf = vec![0u8; 16 * 16 * 4];
        let mut full_dst = vec![0u8; 16 * 16 * 4];
        let mut short_dst = vec![0u8; 16 * 16 * 4 - 1];
        let dmg = [RectI32::from_size(16, 16)];
        let overlay = OverlaySpec {
            hud_bar: RectI32::EMPTY,
            hud_tint: PremulRgba8::TRANSPARENT,
            cursor_rect: RectI32::new(-100, -100, i32::MAX, i32::MAX),
            cursor_fill: PremulRgba8::opaque(255, 255, 255),
            cursor_outline: PremulRgba8::opaque(0, 0, 0),
        };
        assert_eq!(
            composite_damage(16, 16, &short_fb, &mut full_dst, &dmg, &overlay).unwrap_err(),
            BufferError::BufferTooShort {
                required_bytes: 16 * 16 * 4,
                available_bytes: 16 * 16 * 4 - 4,
            }
        );
        assert_eq!(
            composite_damage(16, 16, &full_buf, &mut short_dst, &dmg, &overlay).unwrap_err(),
            BufferError::BufferTooShort {
                required_bytes: 16 * 16 * 4,
                available_bytes: 16 * 16 * 4 - 1,
            }
        );
        assert_eq!(
            present_damage(16, 16, &short_fb, &mut full_dst, &dmg).unwrap_err(),
            BufferError::BufferTooShort {
                required_bytes: 16 * 16 * 4,
                available_bytes: 16 * 16 * 4 - 4,
            }
        );
        assert_eq!(
            present_damage(16, 16, &full_buf, &mut short_dst, &dmg).unwrap_err(),
            BufferError::BufferTooShort {
                required_bytes: 16 * 16 * 4,
                available_bytes: 16 * 16 * 4 - 1,
            }
        );

        // Extreme cursor_rect (width=i32::MAX, height=i32::MAX, negative origin) must not overflow.
        composite_damage(16, 16, &full_buf, &mut full_dst, &dmg, &overlay)
            .expect("extreme cursor_rect must composite safely in i64");

        // 3. Truncated ImageData and >i32::MAX image dimensions rejected by ImageStore::try_push.
        let mut store = ImageStore::empty();
        assert_eq!(
            store
                .try_push(ImageData {
                    width: 4,
                    height: 4,
                    opaque: true,
                    pixels: vec![0u8; 4 * 4 * 4 - 4],
                })
                .unwrap_err(),
            BufferError::BufferTooShort {
                required_bytes: 64,
                available_bytes: 60,
            }
        );
        assert_eq!(
            store
                .try_push(ImageData {
                    width: (i32::MAX as u32) + 1,
                    height: 1,
                    opaque: true,
                    pixels: Vec::new(),
                })
                .unwrap_err(),
            BufferError::InvalidDimensions {
                width: (i32::MAX as u32) + 1,
                height: 1,
            }
        );

        // Defensive blit_image_clipped check: truncated ImageData never panics on replay.
        let mut bad_store = ImageStore::empty();
        bad_store.push_unchecked_for_test(ImageData {
            width: 4,
            height: 4,
            opaque: true,
            pixels: vec![0u8; 8],
        });
        let mut stream = RetainedCommandStream::new();
        stream.set_full_damage(RectI32::from_size(16, 16));
        stream.record(DrawCommand::BlitImage {
            image_id: 0,
            dst_rect: RectI32::new(0, 0, 16, 16),
            alpha: 255,
        });
        let limits = ValidationLimits::for_canvas(16, 16, 0, 1);
        let validated = stream.validate(&limits).expect("valid stream");
        let mut fb = vec![0u8; 16 * 16 * 4];
        let mut backend = SoftwareBackend::new(
            16,
            16,
            &mut fb,
            RasterResources {
                glyph_runs: &[],
                text_buffer: &[],
                atlas: &atlas,
                atlas_pixels: &[],
                images: &bad_store,
            },
        )
        .expect("valid fb");
        let rep = backend.replay_validated(&validated);
        assert_eq!(rep.commands_executed, 0);
        assert_eq!(rep.commands_culled, 1);

        // 4. u16 handle space exhaustion rejected cleanly instead of truncating.
        let mut full_store = ImageStore::empty();
        for _ in 0..=usize::from(u16::MAX) {
            full_store
                .try_push(ImageData {
                    width: 0,
                    height: 0,
                    opaque: true,
                    pixels: Vec::new(),
                })
                .expect("within u16 handle range");
        }
        assert_eq!(
            full_store
                .try_push(ImageData {
                    width: 0,
                    height: 0,
                    opaque: true,
                    pixels: Vec::new(),
                })
                .unwrap_err(),
            BufferError::ImageStoreFull {
                max_images: usize::from(u16::MAX) + 1,
            }
        );
    }
}
