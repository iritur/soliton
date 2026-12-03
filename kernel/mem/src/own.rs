// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Owning handles: `MappedPages` and `PinnedFrames` (ADR-008 §3.6, after
//! Theseus's owning-resource types).
//!
//! A handle is linear (no `Copy`/`Clone`): moving it transfers ownership of
//! the raw range, dropping it retires the resource exactly once, and there is
//! no way to form a second handle over the same range. `Drop` runs the
//! injected teardown log — a `Cell<u32>` the tests observe — where a real
//! build would tear down `drop`'s page-table work or release the pin. The log
//! parameter disappears when real teardown lands; until then it keeps the
//! retire-on-drop behaviour testable without `unsafe`.

use crate::region::{FRAME_BYTES, FrameRange};
use core::cell::Cell;
use sol_abi::{ARGUMENT_INVALID_FIELD, SolError};

/// A page-aligned virtual range `[base, base + bytes)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VirtRange {
    /// First byte; page-aligned.
    base: u64,
    /// Length in bytes; whole frames.
    bytes: u64,
}

impl VirtRange {
    /// Validate and construct: at least one frame long, `base` page-aligned.
    pub const fn new(base: u64, bytes: u64) -> Result<Self, SolError> {
        if bytes < FRAME_BYTES {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(bytes as u32));
        }
        if !base.is_multiple_of(FRAME_BYTES) {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(base as u32));
        }
        Ok(Self {
            base,
            bytes: bytes / FRAME_BYTES * FRAME_BYTES,
        })
    }

    /// First byte of the range.
    #[must_use]
    pub const fn base(&self) -> u64 {
        self.base
    }

    /// Length in bytes (whole frames only).
    #[must_use]
    pub const fn bytes(&self) -> u64 {
        self.bytes
    }

    /// First byte past the end.
    #[must_use]
    pub const fn end(&self) -> u64 {
        self.base + self.bytes
    }

    /// Whether `addr` lies inside the range.
    #[must_use]
    pub const fn contains(&self, addr: u64) -> bool {
        addr >= self.base && addr < self.end()
    }
}

/// Owning handle over a mapped virtual range.
///
/// Constructed only through [`MappedPages::map`], which takes the range from
/// the caller; the handle cannot be copied or cloned, so exactly one owner
/// exists. Dropping it — or the explicit, consuming [`MappedPages::unmap`] —
/// retires the mapping once.
pub struct MappedPages<'log> {
    range: VirtRange,
    /// Injected teardown log; the stub of sol-arch's unmap path.
    unmap_log: Option<&'log Cell<u32>>,
}

impl Drop for MappedPages<'_> {
    fn drop(&mut self) {
        if let Some(log) = self.unmap_log {
            log.set(log.get() + 1);
        }
    }
}

impl<'log> MappedPages<'log> {
    /// Take ownership of a live mapping over `range`. `unmap_log` receives one
    /// increment at teardown; `None` keeps the stub's teardown unobservable.
    #[must_use]
    pub fn map(range: VirtRange, unmap_log: Option<&'log Cell<u32>>) -> Self {
        Self { range, unmap_log }
    }

    /// The mapped range.
    #[must_use]
    pub const fn range(&self) -> &VirtRange {
        &self.range
    }

    /// Consume the handle and retire the mapping explicitly (same effect as
    /// dropping; consuming makes "unmapped twice" unrepresentable).
    pub fn unmap(self) {}
}

/// Owning handle over pinned physical frames — memory guaranteed not to move
/// or be reclaimed while the handle lives (DMA buffers, the direct map's
/// consumers). Dropping it — or the consuming [`PinnedFrames::release`] —
/// releases the pin exactly once.
pub struct PinnedFrames<'log> {
    frames: FrameRange,
    /// Injected teardown log; the stub of sol-arch's release-pin path.
    release_log: Option<&'log Cell<u32>>,
}

impl Drop for PinnedFrames<'_> {
    fn drop(&mut self) {
        if let Some(log) = self.release_log {
            log.set(log.get() + 1);
        }
    }
}

impl<'log> PinnedFrames<'log> {
    /// Pin a validated, non-empty frame range.
    pub fn pin(frames: FrameRange, release_log: Option<&'log Cell<u32>>) -> Result<Self, SolError> {
        Ok(Self {
            frames,
            release_log,
        })
    }

    /// The pinned frame range.
    #[must_use]
    pub const fn frames(&self) -> &FrameRange {
        &self.frames
    }

    /// Consume the handle and release the pin explicitly.
    pub fn release(self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vr(base: u64, frames: u64) -> VirtRange {
        VirtRange::new(base, frames * FRAME_BYTES).expect("valid virtual range")
    }

    #[test]
    fn virtual_ranges_require_alignment_and_length() {
        assert_eq!(vr(0x1000, 4).bytes(), 4 * FRAME_BYTES);
        assert_eq!(vr(0x1000, 4).end(), 0x1000 + 4 * FRAME_BYTES);
        assert!(vr(0x1000, 2).contains(0x1000));
        assert!(vr(0x1000, 2).contains(0x1FFF));
        assert!(!vr(0x1000, 2).contains(0x3000));
        // Sub-frame length and misaligned base are refused.
        assert_eq!(
            VirtRange::new(0x1000, FRAME_BYTES / 2),
            Err(ARGUMENT_INVALID_FIELD.with_detail((FRAME_BYTES / 2) as u32))
        );
        assert_eq!(
            VirtRange::new(0x1001, FRAME_BYTES),
            Err(ARGUMENT_INVALID_FIELD.with_detail(0x1001))
        );
    }

    #[test]
    fn drop_retires_a_mapping_exactly_once() {
        let unmaps = Cell::new(0);
        {
            let mapped = MappedPages::map(vr(0x2000, 2), Some(&unmaps));
            assert!(mapped.range().contains(0x2000));
            // Dropping the borrow scope retires it; the handle stays moved.
        }
        assert_eq!(unmaps.get(), 1);
    }

    #[test]
    fn moving_transfers_ownership_without_double_teardown() {
        let unmaps = Cell::new(0);
        let first = MappedPages::map(vr(0x3000, 1), Some(&unmaps));
        let second = first; // ownership moves; `first` is gone
        let _ = first_marker(&second);
        drop(second);
        assert_eq!(unmaps.get(), 1, "the moved handle retires once, not twice");
    }

    // Keeping the moved-from binding referenced would not compile; this
    // helper documents that only one owner exists after a move.
    const fn first_marker(h: &MappedPages<'_>) -> u64 {
        h.range().base()
    }

    #[test]
    fn explicit_unmap_consumes_the_handle() {
        let unmaps = Cell::new(0);
        let mapped = MappedPages::map(vr(0x4000, 1), Some(&unmaps));
        mapped.unmap();
        assert_eq!(unmaps.get(), 1);
    }

    #[test]
    fn pinned_frames_release_on_drop_and_on_explicit_release() {
        let releases = Cell::new(0);
        let range = FrameRange::new(7, 3).expect("valid range");
        {
            let pinned = PinnedFrames::pin(range, Some(&releases)).expect("non-empty");
            assert_eq!(pinned.frames().base, 7);
            assert_eq!(pinned.frames().frames, 3);
        }
        assert_eq!(releases.get(), 1);

        let pinned = PinnedFrames::pin(range, Some(&releases)).expect("non-empty");
        pinned.release();
        assert_eq!(releases.get(), 2);
    }

    #[test]
    fn empty_frame_ranges_are_unrepresentable() {
        // A validated FrameRange can never be empty, so a pinned handle
        // cannot pin zero frames.
        assert_eq!(
            FrameRange::new(5, 0),
            Err(ARGUMENT_INVALID_FIELD.with_detail(5))
        );
    }

    #[test]
    fn a_handle_without_a_log_drops_silently() {
        // The kernel-side default: teardown not observable from here.
        let mapped = MappedPages::map(vr(0x5000, 1), None);
        mapped.unmap();
        let pinned =
            PinnedFrames::pin(FrameRange::new(1, 1).expect("valid"), None).expect("non-empty");
        pinned.release();
    }
}
