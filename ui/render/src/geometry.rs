// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Core rendering geometry, scale mapping, premultiplied RGBA8 colour maths,
//! and damage-rectangle coalescing (`docs/plan/19-ui-library.md` §3.2–3.3).

use crate::scratch::TrackedVec;

/// Exact division by 255 with round-to-nearest for `v in 0..=65_025` (`255 * 255`).
///
/// Uses the shift-add identity `((v + 128) + ((v + 128) >> 8)) >> 8`, avoiding
/// integer division on hot pixel loops.
#[inline]
#[must_use]
pub const fn div255_round(v: u32) -> u8 {
    let t = v + 128;
    ((t + (t >> 8)) >> 8) as u8
}

/// Supported display scale factors for M0.3 benchmarks and scale-aware mapping.
///
/// Stored as exact rationals (`1/1`, `3/2`, `2/1`) so logical-to-physical
/// coordinate snapping is bit-for-bit deterministic without float drift.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScaleFactor {
    /// 1.0x logical-to-physical scale.
    One,
    /// 1.5x fractional HiDPI scale.
    OnePointFive,
    /// 2.0x integer HiDPI scale.
    Two,
}

impl ScaleFactor {
    /// All scale factors swept by the M0.3 host benchmark matrix.
    pub const ALL: [Self; 3] = [Self::One, Self::OnePointFive, Self::Two];

    /// Rational numerator and denominator `(num, den)`.
    #[inline]
    #[must_use]
    pub const fn ratio(self) -> (u32, u32) {
        match self {
            Self::One => (1, 1),
            Self::OnePointFive => (3, 2),
            Self::Two => (2, 1),
        }
    }

    /// Floating-point scale factor.
    #[inline]
    #[must_use]
    pub const fn as_f32(self) -> f32 {
        match self {
            Self::One => 1.0,
            Self::OnePointFive => 1.5,
            Self::Two => 2.0,
        }
    }

    /// Stable human-readable label for tables and logs.
    #[inline]
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::One => "1.0x",
            Self::OnePointFive => "1.5x",
            Self::Two => "2.0x",
        }
    }

    /// Maps a single logical coordinate to physical pixels with deterministic rounding.
    #[inline]
    #[must_use]
    pub const fn scale_coord(self, logical: i32) -> i32 {
        let (num, den) = self.ratio();
        let num = num as i64;
        let den = den as i64;
        let v = logical as i64;
        let scaled = if v >= 0 {
            (v * num + den / 2) / den
        } else {
            (v * num - den / 2) / den
        };
        if scaled > i32::MAX as i64 {
            i32::MAX
        } else if scaled < i32::MIN as i64 {
            i32::MIN
        } else {
            scaled as i32
        }
    }

    /// Maps a non-negative logical length (at least 1 px if `logical > 0`) to physical pixels.
    #[inline]
    #[must_use]
    pub const fn scale_len(self, logical: u16) -> u16 {
        if logical == 0 {
            return 0;
        }
        let (num, den) = self.ratio();
        let scaled = ((logical as u32) * num + den / 2) / den;
        if scaled == 0 {
            1
        } else if scaled > u16::MAX as u32 {
            u16::MAX
        } else {
            scaled as u16
        }
    }

    /// Maps a logical rectangle to physical pixel coordinates using endpoint snapping.
    ///
    /// Endpoint snapping (`scale(x + w) - scale(x)`) prevents 1-pixel gaps or
    /// overlaps between adjacent logical widgets at fractional scales such as 1.5x.
    #[inline]
    #[must_use]
    pub const fn to_physical_rect(self, logical: RectI32) -> RectI32 {
        let x0 = self.scale_coord(logical.x);
        let y0 = self.scale_coord(logical.y);
        let x1 = self.scale_coord(logical.x.saturating_add(logical.width));
        let y1 = self.scale_coord(logical.y.saturating_add(logical.height));
        RectI32::new(x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0))
    }

    /// Logical viewport dimensions `(logical_w, logical_h)` for a physical output.
    #[inline]
    #[must_use]
    pub const fn logical_viewport(self, phys_w: u32, phys_h: u32) -> (i32, i32) {
        let (num, den) = self.ratio();
        let num = num as u64;
        let den = den as u64;
        let lw = ((phys_w as u64) * den).div_ceil(num);
        let lh = ((phys_h as u64) * den).div_ceil(num);
        let lw_i32 = if lw > i32::MAX as u64 {
            i32::MAX
        } else {
            lw as i32
        };
        let lh_i32 = if lh > i32::MAX as u64 {
            i32::MAX
        } else {
            lh as i32
        };
        (lw_i32, lh_i32)
    }
}

/// Axis-aligned integer pixel rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct RectI32 {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl RectI32 {
    /// Empty rectangle at origin.
    pub const EMPTY: Self = Self {
        x: 0,
        y: 0,
        width: 0,
        height: 0,
    };

    /// Constructs a new rectangle.
    #[inline]
    #[must_use]
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Constructs a canvas-bounds rectangle `(0, 0, width, height)`, clamping dimensions
    /// above `i32::MAX` so values never sign-wrap negative.
    #[inline]
    #[must_use]
    pub const fn from_size(width: u32, height: u32) -> Self {
        let w = if width > i32::MAX as u32 {
            i32::MAX
        } else {
            width as i32
        };
        let h = if height > i32::MAX as u32 {
            i32::MAX
        } else {
            height as i32
        };
        Self {
            x: 0,
            y: 0,
            width: w,
            height: h,
        }
    }

    /// Fallibly constructs `(0, 0, width, height)`, returning `None` if either dimension
    /// exceeds `i32::MAX`.
    #[inline]
    #[must_use]
    pub const fn try_from_size(width: u32, height: u32) -> Option<Self> {
        if width > i32::MAX as u32 || height > i32::MAX as u32 {
            None
        } else {
            Some(Self {
                x: 0,
                y: 0,
                width: width as i32,
                height: height as i32,
            })
        }
    }

    /// Returns `true` if dimensions are non-negative and `x + width` / `y + height` do not overflow.
    #[inline]
    #[must_use]
    pub const fn is_valid(self) -> bool {
        self.width >= 0
            && self.height >= 0
            && self.x.checked_add(self.width).is_some()
            && self.y.checked_add(self.height).is_some()
    }

    /// Returns `true` when the rectangle covers zero pixels.
    #[inline]
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Right edge `x + width`, or `None` on overflow.
    #[inline]
    #[must_use]
    pub const fn right(self) -> Option<i32> {
        self.x.checked_add(self.width)
    }

    /// Bottom edge `y + height`, or `None` on overflow.
    #[inline]
    #[must_use]
    pub const fn bottom(self) -> Option<i32> {
        self.y.checked_add(self.height)
    }

    /// Covered pixel area, returning 0 for empty/invalid negative extents.
    #[inline]
    #[must_use]
    pub const fn area(self) -> u64 {
        if self.is_empty() {
            0
        } else {
            (self.width as u64) * (self.height as u64)
        }
    }

    /// Returns the intersection of two valid rectangles, or `None` if disjoint/empty.
    #[inline]
    #[must_use]
    pub const fn intersect(self, other: Self) -> Option<Self> {
        if self.is_empty() || other.is_empty() {
            return None;
        }
        let (Some(sr), Some(sb), Some(or), Some(ob)) =
            (self.right(), self.bottom(), other.right(), other.bottom())
        else {
            return None;
        };
        let x0 = if self.x > other.x { self.x } else { other.x };
        let y0 = if self.y > other.y { self.y } else { other.y };
        let x1 = if sr < or { sr } else { or };
        let y1 = if sb < ob { sb } else { ob };
        if x1 <= x0 || y1 <= y0 {
            None
        } else {
            Some(Self::new(x0, y0, x1 - x0, y1 - y0))
        }
    }

    /// Returns the bounding union of two rectangles.
    #[inline]
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        let sr = self.x.saturating_add(self.width);
        let sb = self.y.saturating_add(self.height);
        let or = other.x.saturating_add(other.width);
        let ob = other.y.saturating_add(other.height);
        let x0 = if self.x < other.x { self.x } else { other.x };
        let y0 = if self.y < other.y { self.y } else { other.y };
        let x1 = if sr > or { sr } else { or };
        let y1 = if sb > ob { sb } else { ob };
        Self::new(x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0))
    }

    /// Returns `true` if `self` fully contains `other`.
    #[inline]
    #[must_use]
    pub const fn contains_rect(self, other: Self) -> bool {
        if other.is_empty() {
            return true;
        }
        if self.is_empty() {
            return false;
        }
        let (Some(sr), Some(sb), Some(or), Some(ob)) =
            (self.right(), self.bottom(), other.right(), other.bottom())
        else {
            return false;
        };
        self.x <= other.x && self.y <= other.y && sr >= or && sb >= ob
    }
}

/// Premultiplied 8-bit RGBA colour (`r <= a`, `g <= a`, `b <= a`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PremulRgba8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl PremulRgba8 {
    /// Fully transparent black.
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };

    /// Constructs an opaque colour (`a = 255`).
    #[inline]
    #[must_use]
    pub const fn opaque(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Constructs a premultiplied colour from straight (unassociated) RGBA channels.
    #[inline]
    #[must_use]
    pub const fn from_straight(r: u8, g: u8, b: u8, a: u8) -> Self {
        if a == 255 {
            Self { r, g, b, a }
        } else if a == 0 {
            Self::TRANSPARENT
        } else {
            let a32 = a as u32;
            Self {
                r: div255_round(r as u32 * a32),
                g: div255_round(g as u32 * a32),
                b: div255_round(b as u32 * a32),
                a,
            }
        }
    }

    /// Returns `true` iff premultiplied invariants (`r, g, b <= a`) hold.
    #[inline]
    #[must_use]
    pub const fn is_valid(self) -> bool {
        self.r <= self.a && self.g <= self.a && self.b <= self.a
    }

    /// Returns `true` when alpha is fully opaque (`255`).
    #[inline]
    #[must_use]
    pub const fn is_opaque(self) -> bool {
        self.a == 255
    }

    /// Returns `true` when alpha is fully transparent (`0`).
    #[inline]
    #[must_use]
    pub const fn is_transparent(self) -> bool {
        self.a == 0
    }

    /// Scales a premultiplied colour by an 8-bit coverage/alpha factor (`0..=255`).
    #[inline]
    #[must_use]
    pub const fn scale_coverage(self, coverage: u8) -> Self {
        if coverage == 255 {
            self
        } else if coverage == 0 {
            Self::TRANSPARENT
        } else {
            let c = coverage as u32;
            Self {
                r: div255_round(self.r as u32 * c),
                g: div255_round(self.g as u32 * c),
                b: div255_round(self.b as u32 * c),
                a: div255_round(self.a as u32 * c),
            }
        }
    }

    /// Porter-Duff `SrcOver` composition in premultiplied RGBA8 space.
    #[inline]
    #[must_use]
    pub const fn blend_over(src: Self, dst: Self) -> Self {
        if src.a == 0 {
            return dst;
        }
        if src.a == 255 {
            return src;
        }
        let inv_a = (255 - src.a) as u32;
        let r = src.r.saturating_add(div255_round(dst.r as u32 * inv_a));
        let g = src.g.saturating_add(div255_round(dst.g as u32 * inv_a));
        let b = src.b.saturating_add(div255_round(dst.b as u32 * inv_a));
        let a = src.a.saturating_add(div255_round(dst.a as u32 * inv_a));
        Self { r, g, b, a }
    }

    /// Packs channels in `[r, g, b, a]` byte order.
    #[inline]
    #[must_use]
    pub const fn to_bytes(self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a]
    }

    /// Unpacks channels from `[r, g, b, a]` byte order.
    #[inline]
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 4]) -> Self {
        Self {
            r: bytes[0],
            g: bytes[1],
            b: bytes[2],
            a: bytes[3],
        }
    }

    /// Converts to scanout `BGRX8888` (`DRM_FORMAT_XRGB8888` little-endian) byte order.
    #[inline]
    #[must_use]
    pub const fn to_bgrx_bytes(self) -> [u8; 4] {
        [self.b, self.g, self.r, 0xFF]
    }
}

/// Inserts a damage rectangle into `rects`, clamping to `bounds` and coalescing
/// any pair whose bounding union is at most 150% of the sum of their areas
/// (`docs/plan/19-ui-library.md` §3.2 — avoids naive bounding-box screen blow-up).
pub fn coalesce_damage_into(rects: &mut TrackedVec<RectI32>, incoming: RectI32, bounds: RectI32) {
    let Some(mut candidate) = incoming.intersect(bounds) else {
        return;
    };

    // Iteratively absorb contained rects or merge pairs meeting the <= 150% rule.
    loop {
        let mut merged_idx: Option<usize> = None;
        for (idx, existing) in rects.as_slice().iter().enumerate() {
            if existing.contains_rect(candidate) {
                return;
            }
            if candidate.contains_rect(*existing) {
                merged_idx = Some(idx);
                break;
            }
            let combined = existing.union(candidate);
            let combined_area = combined.area();
            let sum_parts = existing.area().saturating_add(candidate.area());
            // union <= 1.5 * (area_a + area_b)  <==>  2 * union <= 3 * (area_a + area_b)
            if combined_area.saturating_mul(2) <= sum_parts.saturating_mul(3) {
                candidate = combined;
                merged_idx = Some(idx);
                break;
            }
        }
        if let Some(idx) = merged_idx {
            rects.swap_remove(idx);
        } else {
            break;
        }
    }

    rects.push(candidate);
}

/// Computes the exact pixel count of the union of `rects` without double-counting overlaps.
///
/// Uses fixed stack arrays (zero heap allocations) for up to 64 rectangles, which
/// covers every normal damage list on steady-state frames.
#[must_use]
pub fn exact_union_area(rects: &[RectI32]) -> u64 {
    if rects.is_empty() {
        return 0;
    }
    if rects.len() == 1 {
        return rects[0].area();
    }

    const STACK_MAX_RECTS: usize = 64;
    if rects.len() <= STACK_MAX_RECTS {
        let mut xs = [0i32; STACK_MAX_RECTS * 2];
        let mut x_len = 0usize;
        for r in rects {
            if r.is_empty() {
                continue;
            }
            if let Some(right) = r.right() {
                xs[x_len] = r.x;
                xs[x_len + 1] = right;
                x_len += 2;
            }
        }
        if x_len < 2 {
            return 0;
        }
        let xs_slice = &mut xs[..x_len];
        xs_slice.sort_unstable();
        let mut uniq_x = 1usize;
        for i in 1..x_len {
            if xs_slice[i] != xs_slice[uniq_x - 1] {
                xs_slice[uniq_x] = xs_slice[i];
                uniq_x += 1;
            }
        }

        let mut total = 0u64;
        let mut ys = [(0i32, 0i32); STACK_MAX_RECTS];
        for xi in 0..uniq_x.saturating_sub(1) {
            let x0 = xs_slice[xi];
            let x1 = xs_slice[xi + 1];
            let dx = (x1 as i64 - x0 as i64) as u64;
            if dx == 0 {
                continue;
            }
            let mut y_count = 0usize;
            for r in rects {
                if r.is_empty() {
                    continue;
                }
                if let (Some(rr), Some(rb)) = (r.right(), r.bottom())
                    && r.x <= x0
                    && rr >= x1
                {
                    ys[y_count] = (r.y, rb);
                    y_count += 1;
                }
            }
            if y_count == 0 {
                continue;
            }
            let y_slice = &mut ys[..y_count];
            y_slice.sort_unstable();
            let mut cur_y0 = y_slice[0].0;
            let mut cur_y1 = y_slice[0].1;
            let mut covered_y = 0u64;
            for &(ny0, ny1) in &y_slice[1..] {
                if ny0 <= cur_y1 {
                    if ny1 > cur_y1 {
                        cur_y1 = ny1;
                    }
                } else {
                    covered_y += (cur_y1 as i64 - cur_y0 as i64) as u64;
                    cur_y0 = ny0;
                    cur_y1 = ny1;
                }
            }
            covered_y += (cur_y1 as i64 - cur_y0 as i64) as u64;
            total = total.saturating_add(dx.saturating_mul(covered_y));
        }
        return total;
    }

    // Fallback for unusually large uncoalesced lists (not used in steady-state frames).
    let mut xs = Vec::with_capacity(rects.len() * 2);
    for r in rects {
        if !r.is_empty()
            && let Some(right) = r.right()
        {
            xs.push(r.x);
            xs.push(right);
        }
    }
    xs.sort_unstable();
    xs.dedup();
    let mut total = 0u64;
    let mut ys = Vec::with_capacity(rects.len());
    for pair in xs.windows(2) {
        let (x0, x1) = (pair[0], pair[1]);
        let dx = (x1 as i64 - x0 as i64) as u64;
        ys.clear();
        for r in rects {
            if !r.is_empty()
                && let (Some(rr), Some(rb)) = (r.right(), r.bottom())
                && r.x <= x0
                && rr >= x1
            {
                ys.push((r.y, rb));
            }
        }
        if ys.is_empty() {
            continue;
        }
        ys.sort_unstable();
        let mut cur_y0 = ys[0].0;
        let mut cur_y1 = ys[0].1;
        let mut covered_y = 0u64;
        for &(ny0, ny1) in &ys[1..] {
            if ny0 <= cur_y1 {
                cur_y1 = cur_y1.max(ny1);
            } else {
                covered_y += (cur_y1 as i64 - cur_y0 as i64) as u64;
                cur_y0 = ny0;
                cur_y1 = ny1;
            }
        }
        covered_y += (cur_y1 as i64 - cur_y0 as i64) as u64;
        total = total.saturating_add(dx.saturating_mul(covered_y));
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn div255_round_matches_exact_formula_for_all_byte_products() {
        for a in 0u32..=255 {
            for b in 0u32..=255 {
                let prod = a * b;
                let expected = ((prod + 127) / 255) as u8;
                assert_eq!(div255_round(prod), expected, "mismatch for {a}*{b}={prod}");
            }
        }
    }

    #[test]
    fn endpoint_snapping_tiles_without_gaps_at_fractional_scale() {
        let scale = ScaleFactor::OnePointFive;
        let left = RectI32::new(0, 0, 101, 33);
        let right = RectI32::new(101, 0, 101, 33);
        let p_left = scale.to_physical_rect(left);
        let p_right = scale.to_physical_rect(right);
        assert_eq!(p_left.right(), Some(p_right.x));
        assert_eq!(p_left.width + p_right.width, scale.scale_coord(202));
    }

    #[test]
    fn damage_coalescing_keeps_distant_rects_separate_and_merges_close_ones() {
        let bounds = RectI32::from_size(1920, 1080);
        let mut rects = TrackedVec::with_capacity(8);

        // Two distant small rects (e.g. cursor in top-left and clock in bottom-right)
        // must NOT coalesce into a full-screen bounding box.
        coalesce_damage_into(&mut rects, RectI32::new(10, 10, 32, 32), bounds);
        coalesce_damage_into(&mut rects, RectI32::new(1800, 1020, 80, 32), bounds);
        assert_eq!(rects.len(), 2);

        // An adjacent rect whose union is <= 150% of parts MUST coalesce.
        coalesce_damage_into(&mut rects, RectI32::new(42, 10, 32, 32), bounds);
        assert_eq!(rects.len(), 2);
        assert!(rects.as_slice().contains(&RectI32::new(10, 10, 64, 32)));
    }

    #[test]
    fn exact_union_area_deduplicates_overlaps() {
        let a = RectI32::new(0, 0, 100, 100); // 10_000
        let b = RectI32::new(50, 50, 100, 100); // 10_000, overlap 50*50 = 2_500
        assert_eq!(exact_union_area(&[a, b]), 17_500);

        let nested = RectI32::new(10, 10, 20, 20);
        assert_eq!(exact_union_area(&[a, nested]), 10_000);
    }

    #[test]
    fn premul_blend_over_respects_alpha_bounds() {
        let bg = PremulRgba8::opaque(40, 80, 120);
        let fg = PremulRgba8::from_straight(200, 100, 50, 128);
        assert!(fg.is_valid());
        let out = PremulRgba8::blend_over(fg, bg);
        assert!(out.is_valid());
        assert_eq!(out.a, 255);
        assert!(out.r > bg.r && out.r < 200);
    }

    #[test]
    fn from_size_and_logical_viewport_never_overflow_or_wrap_negative() {
        let clamped = RectI32::from_size(u32::MAX, (i32::MAX as u32) + 1);
        assert!(clamped.is_valid());
        assert_eq!(clamped.width, i32::MAX);
        assert_eq!(clamped.height, i32::MAX);

        assert_eq!(RectI32::try_from_size(u32::MAX, 100), None);
        assert_eq!(RectI32::try_from_size(100, (i32::MAX as u32) + 1), None);
        assert_eq!(
            RectI32::try_from_size(1920, 1080),
            Some(RectI32::new(0, 0, 1920, 1080))
        );

        for scale in ScaleFactor::ALL {
            let (lw, lh) = scale.logical_viewport(u32::MAX, u32::MAX);
            assert!(lw > 0 && lh > 0, "scale {scale:?} wrapped negative");
            assert_eq!(lw, i32::MAX);
            assert_eq!(lh, i32::MAX);
        }
    }
}
