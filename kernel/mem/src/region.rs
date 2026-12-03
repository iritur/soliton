// SPDX-License-Identifier: Apache-2.0 OR MIT
//! The firmware region map: physical memory as the firmware reported it, planned
//! into per-NUMA-node frame spans the buddy allocator can be built over (ADR-008).
//!
//! Pure logic over the description — no parsing of firmware tables lives here
//! (that is `sol-arch`'s boot job); this module only validates, rounds and routes.
//! Every refusal is a deterministic 8-byte `SolError` (ADR-026).

use sol_abi::{ARGUMENT_INVALID_FIELD, INTERNAL_CORRUPT_STATE, SolError};

/// Page frame size this allocator works in. A huge-page policy may promote or
/// demote around it later (ADR-008), but the buddy's currency is always 4 KiB.
pub const FRAME_BYTES: u64 = 4096;
/// `log2(FRAME_BYTES)` — kept beside `FRAME_BYTES` so shifts read as units.
pub const FRAME_SHIFT: u32 = 12;

/// A NUMA node identifier, as the firmware numbered it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NodeId(pub u8);

/// How the firmware classifies a physical region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionKind {
    /// Usable for frames right now.
    Available,
    /// Usable after the reclaimer has drained it; excluded from the initial plan.
    Reclaimable,
    /// Firmware/hardware-owned; never handed out.
    Reserved,
}

/// One firmware memory-map entry: `[base, base + len)` in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionEntry {
    /// Physical byte address of the region start; must be frame-aligned.
    pub base: u64,
    /// Region length in bytes; rounded down to whole frames.
    pub len: u64,
    /// Firmware classification.
    pub kind: RegionKind,
    /// NUMA node the region belongs to.
    pub node: NodeId,
}

/// A validated, frame-rounded span of frames a buddy can be built over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeSpan {
    /// NUMA node the span belongs to.
    pub node: NodeId,
    /// First frame number of the span.
    pub base_frame: u64,
    /// Span length in whole frames (`>= 1`).
    pub frames: u64,
}

/// A half-open run of frames `[base, base + frames)` — the currency of memory
/// objects and owning handles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameRange {
    /// First frame number.
    pub base: u64,
    /// Number of frames (`>= 1` for a valid range).
    pub frames: u64,
}

impl FrameRange {
    /// Validate: at least one frame and no overflow of the end frame.
    pub const fn new(base: u64, frames: u64) -> Result<Self, SolError> {
        if frames == 0 || base > u64::MAX - frames {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(base as u32));
        }
        Ok(Self { base, frames })
    }

    /// First frame past the end.
    #[must_use]
    pub const fn end(self) -> u64 {
        self.base + self.frames
    }

    /// Last frame number, inclusive.
    #[must_use]
    pub const fn last(self) -> u64 {
        self.base + self.frames - 1
    }

    /// Whether `frame` lies inside the range.
    #[must_use]
    pub const fn contains(self, frame: u64) -> bool {
        frame >= self.base && frame < self.end()
    }

    /// Whether the two ranges share at least one frame.
    #[must_use]
    pub const fn overlaps(self, other: Self) -> bool {
        self.base < other.end() && other.base < self.end()
    }
}

impl NodeSpan {
    /// Last frame number of the span (inclusive).
    #[must_use]
    pub const fn end_frame(self) -> u64 {
        self.base_frame + self.frames - 1
    }

    /// Whether `frame` lies inside the span.
    #[must_use]
    pub const fn contains(self, frame: u64) -> bool {
        frame >= self.base_frame && frame <= self.end_frame()
    }
}

/// A bounded, insertion-ordered collection of firmware region entries.
///
/// Insertion order is preserved so that every derived plan — and therefore every
/// allocation — is deterministic for the same firmware report (invariant I6).
#[derive(Clone, Copy)]
pub struct RegionMap<const MAX: usize = 16> {
    entries: [Option<RegionEntry>; MAX],
    len: usize,
}

impl<const MAX: usize> Default for RegionMap<MAX> {
    fn default() -> Self {
        Self {
            entries: [None; MAX],
            len: 0,
        }
    }
}

impl<const MAX: usize> RegionMap<MAX> {
    /// An empty map.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: [None; MAX],
            len: 0,
        }
    }

    /// Number of accepted entries.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether no entry has been accepted.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The accepted entries, in insertion order.
    #[must_use]
    pub fn entries(&self) -> &[Option<RegionEntry>] {
        &self.entries[..self.len]
    }

    /// Validate and append one firmware entry.
    ///
    /// Refusals (all deterministic, ADR-026):
    /// - zero length, byte-misaligned base, or `base + len` overflowing the
    ///   physical address space → `ARGUMENT_INVALID_FIELD` (detail: the offending
    ///   low 32 bits of `base`);
    /// - a byte range overlapping any earlier entry → `INTERNAL_CORRUPT_STATE`
    ///   (detail: the earlier entry's base low 32 bits) — the firmware described
    ///   the same physical memory twice, which no downstream policy can resolve.
    pub fn add(&mut self, entry: RegionEntry) -> Result<(), SolError> {
        let detail = entry.base as u32;
        if entry.len == 0 {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(0));
        }
        if !entry.base.is_multiple_of(FRAME_BYTES) {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(detail));
        }
        let frame_len = entry.len / FRAME_BYTES;
        if frame_len == 0 {
            // A sub-frame tail is unusable: refusing beats silently dropping it.
            return Err(ARGUMENT_INVALID_FIELD.with_detail(entry.len as u32));
        }
        let end = entry
            .base
            .checked_add(entry.len)
            .ok_or(ARGUMENT_INVALID_FIELD.with_detail(detail))?;
        for prev in self.entries[..self.len].iter().flatten() {
            let prev_end = prev.base + prev.len;
            if entry.base < prev_end && prev.base < end {
                return Err(INTERNAL_CORRUPT_STATE.with_detail(prev.base as u32));
            }
        }
        let slot = self
            .entries
            .get_mut(self.len)
            .ok_or(ARGUMENT_INVALID_FIELD.with_detail(MAX as u32))?;
        *slot = Some(entry);
        self.len += 1;
        Ok(())
    }

    /// Plan the map into frame spans a buddy allocator can be built over.
    ///
    /// `Available` and `Reclaimable` regions are usable (the reclaimer drains the
    /// latter before any of its frames is handed out — the buddy only records the
    /// span here); `Reserved` regions are excluded. Entries keep insertion order.
    #[must_use]
    pub fn plan(&self) -> RegionPlan<MAX> {
        let mut spans: [Option<NodeSpan>; MAX] = [None; MAX];
        let mut len = 0;
        for entry in self.entries[..self.len].iter().flatten() {
            let usable = matches!(entry.kind, RegionKind::Available | RegionKind::Reclaimable);
            if !usable {
                continue;
            }
            let frames = entry.len / FRAME_BYTES;
            spans[len] = Some(NodeSpan {
                node: entry.node,
                base_frame: entry.base / FRAME_BYTES,
                frames,
            });
            len += 1;
        }
        RegionPlan { spans, len }
    }
}

/// The frame spans derived from a [`RegionMap`], in insertion order.
#[derive(Clone, Copy)]
pub struct RegionPlan<const MAX: usize = 16> {
    spans: [Option<NodeSpan>; MAX],
    len: usize,
}

impl<const MAX: usize> RegionPlan<MAX> {
    /// An empty plan.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            spans: [None; MAX],
            len: 0,
        }
    }

    /// Number of usable spans.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether the plan has no usable span (nothing can ever be allocated).
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The usable spans, in insertion order.
    #[must_use]
    pub fn spans(&self) -> &[Option<NodeSpan>] {
        &self.spans[..self.len]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;

    fn entry(base: u64, len: u64, kind: RegionKind, node: u8) -> RegionEntry {
        RegionEntry {
            base,
            len,
            kind,
            node: NodeId(node),
        }
    }

    #[test]
    fn plan_rounds_and_routes_by_node() {
        let mut map = RegionMap::<8>::new();
        // 1 GiB available on node 0, 512 MiB reclaimable on node 1, a reserved hole.
        map.add(entry(0, GIB, RegionKind::Available, 0)).unwrap();
        map.add(entry(GIB, GIB / 2, RegionKind::Reclaimable, 1))
            .unwrap();
        map.add(entry(2 * GIB, 64 * 1024, RegionKind::Reserved, 0))
            .unwrap();
        let plan = map.plan();
        assert_eq!(plan.len(), 2);
        let mut spans = plan.spans().iter().flatten();
        assert_eq!(
            spans.next(),
            Some(&NodeSpan {
                node: NodeId(0),
                base_frame: 0,
                frames: GIB / FRAME_BYTES
            })
        );
        assert_eq!(
            spans.next(),
            Some(&NodeSpan {
                node: NodeId(1),
                base_frame: GIB / FRAME_BYTES,
                frames: GIB / 2 / FRAME_BYTES
            })
        );
        assert_eq!(spans.next(), None);
    }

    #[test]
    fn misaligned_or_empty_entries_are_refused() {
        let mut map = RegionMap::<4>::new();
        assert_eq!(
            map.add(entry(0, 0, RegionKind::Available, 0)),
            Err(ARGUMENT_INVALID_FIELD.with_detail(0))
        );
        // 4097 bytes: base misaligned by one byte.
        assert_eq!(
            map.add(entry(4097, FRAME_BYTES, RegionKind::Available, 0)),
            Err(ARGUMENT_INVALID_FIELD.with_detail(4097u32))
        );
        // 4096 bytes at an aligned base is fine; 100 bytes is not.
        map.add(entry(0, FRAME_BYTES, RegionKind::Available, 0))
            .unwrap();
        assert_eq!(
            map.add(entry(FRAME_BYTES, 100, RegionKind::Available, 0)),
            Err(ARGUMENT_INVALID_FIELD.with_detail(100u32))
        );
    }

    #[test]
    fn overflowing_entries_are_refused() {
        let mut map = RegionMap::<4>::new();
        assert_eq!(
            map.add(entry(
                u64::MAX - FRAME_BYTES / 2,
                GIB,
                RegionKind::Available,
                0
            )),
            Err(ARGUMENT_INVALID_FIELD.with_detail((u64::MAX - FRAME_BYTES / 2) as u32))
        );
    }

    #[test]
    fn overlapping_descriptions_are_corrupt_state() {
        let mut map = RegionMap::<4>::new();
        map.add(entry(0, 64 * FRAME_BYTES, RegionKind::Available, 0))
            .unwrap();
        // Fully inside the first region.
        assert_eq!(
            map.add(entry(FRAME_BYTES, FRAME_BYTES, RegionKind::Available, 0)),
            Err(INTERNAL_CORRUPT_STATE.with_detail(0))
        );
        // Touching but not overlapping is fine.
        map.add(entry(
            64 * FRAME_BYTES,
            FRAME_BYTES,
            RegionKind::Available,
            1,
        ))
        .unwrap();
        assert_eq!(map.len(), 2);
    }

    #[test]
    fn capacity_overflow_is_a_deterministic_refusal() {
        let mut map = RegionMap::<1>::new();
        map.add(entry(0, FRAME_BYTES, RegionKind::Available, 0))
            .unwrap();
        assert_eq!(
            map.add(entry(FRAME_BYTES, FRAME_BYTES, RegionKind::Available, 0)),
            Err(ARGUMENT_INVALID_FIELD.with_detail(1u32))
        );
    }

    #[test]
    fn frame_helpers_bound_the_span() {
        let span = NodeSpan {
            node: NodeId(2),
            base_frame: 10,
            frames: 4,
        };
        assert!(span.contains(10) && span.contains(13) && !span.contains(14) && !span.contains(9));
        assert_eq!(span.end_frame(), 13);
    }
}
