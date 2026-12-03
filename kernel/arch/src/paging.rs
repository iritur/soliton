// SPDX-License-Identifier: Apache-2.0 OR MIT
//! x86-64 four-level page-table logic (PML4 → PDPT → PD → PT).
//!
//! Pure entry/flag/CR3 arithmetic only: no frame allocation and no hardware
//! writes. A frame allocator that owns real memory composes these types later
//! (roadmap 1.2); keeping the bit layouts and canonical-address math here makes
//! them host-unit-testable without hardware or allocation.

/// 4 KiB page size in bytes.
pub const PAGE_SIZE_4K: u64 = 0x1000;
/// 2 MiB (PD leaf) page size in bytes.
pub const PAGE_SIZE_2M: u64 = 0x20_0000;
/// 1 GiB (PDPT leaf) page size in bytes.
pub const PAGE_SIZE_1G: u64 = 0x4000_0000;
/// Entries per page table (x86-64 tables index 9 virtual-address bits).
pub const ENTRIES_PER_TABLE: usize = 512;
/// Bits a page-table entry reserves for its physical frame (`MAXPHYS <= 52`).
pub const FRAME_BITS: u32 = 52;
/// PCID width in CR3 bits 0..11.
pub const PCID_BITS: u32 = 12;
/// Largest representable PCID.
pub const MAX_PCID: u16 = (1 << PCID_BITS) - 1;

const FRAME_MASK_4K: u64 = ((1u64 << FRAME_BITS) - 1) & !0xfff;
const FRAME_MASK_2M: u64 = ((1u64 << FRAME_BITS) - 1) & !(PAGE_SIZE_2M - 1);
const FRAME_MASK_1G: u64 = ((1u64 << FRAME_BITS) - 1) & !(PAGE_SIZE_1G - 1);

/// Returns `true` when `vaddr` is canonical for 48-bit virtual addressing
/// (bits 63..48 are a sign extension of bit 47).
pub const fn is_canonical(vaddr: u64) -> bool {
    let high = vaddr >> 47;
    high == 0 || high == 0x1_ffff
}

/// Index of a 9-bit page-table level from a canonical virtual address.
const fn level_index(vaddr: u64, shift: u32) -> u16 {
    ((vaddr >> shift) & 0x1ff) as u16
}

/// Splits a canonical virtual address into its four table indexes and page offset.
///
/// Returns `None` when `vaddr` is non-canonical — hardware raises #GP on any
/// such address, so pure logic must refuse to compute indexes for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VaddrParts {
    /// PML4 index (bits 39..47).
    pub pml4: u16,
    /// PDPT index (bits 30..38).
    pub pdpt: u16,
    /// PD index (bits 21..29).
    pub pd: u16,
    /// PT index (bits 12..20).
    pub pt: u16,
    /// Intra-page byte offset (bits 0..11).
    pub offset: u64,
}

impl VaddrParts {
    /// Splits `vaddr` into table indexes plus 4 KiB page offset.
    pub const fn split_4k(vaddr: u64) -> Option<Self> {
        if !is_canonical(vaddr) {
            return None;
        }
        Some(Self {
            pml4: level_index(vaddr, 39),
            pdpt: level_index(vaddr, 30),
            pd: level_index(vaddr, 21),
            pt: level_index(vaddr, 12),
            offset: vaddr & (PAGE_SIZE_4K - 1),
        })
    }

    /// Splits `vaddr` when it resolves through a 2 MiB leaf: the PT index is
    /// folded into the in-page offset.
    pub const fn split_2m(vaddr: u64) -> Option<Self> {
        match Self::split_4k(vaddr) {
            Some(mut parts) => {
                parts.offset += (parts.pt as u64) * PAGE_SIZE_4K;
                parts.pt = 0;
                Some(parts)
            }
            None => None,
        }
    }

    /// Splits `vaddr` when it resolves through a 1 GiB leaf: PD and PT indexes
    /// fold into the in-page offset.
    pub const fn split_1g(vaddr: u64) -> Option<Self> {
        match Self::split_2m(vaddr) {
            Some(mut parts) => {
                parts.offset += (parts.pd as u64) * PAGE_SIZE_2M;
                parts.pd = 0;
                Some(parts)
            }
            None => None,
        }
    }

    /// Joins the parts back into the original virtual address.
    pub const fn join(&self) -> u64 {
        ((self.pml4 as u64) << 39)
            | ((self.pdpt as u64) << 30)
            | ((self.pd as u64) << 21)
            | ((self.pt as u64) << 12)
            | self.offset
    }
}

/// One x86-64 page-table entry (PML4E/PDPTE/PDE/PTE share this bit layout).
///
/// `HUGE` (bit 7) means "page size" in PDPT/PD slots and is the PAT-select bit
/// in PT slots; callers treat it as *huge-page* only at PDPT/PD levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pte(u64);

impl Pte {
    /// Present bit (bit 0).
    pub const PRESENT: u64 = 1 << 0;
    /// Supervisor-writable bit (bit 1).
    pub const WRITABLE: u64 = 1 << 1;
    /// User-mode accessible bit (bit 2).
    pub const USER: u64 = 1 << 2;
    /// Write-through caching hint (bit 3).
    pub const WRITE_THROUGH: u64 = 1 << 3;
    /// Uncacheable hint (bit 4).
    pub const CACHE_DISABLE: u64 = 1 << 4;
    /// Hardware-set accessed bit (bit 5).
    pub const ACCESSED: u64 = 1 << 5;
    /// Hardware-set dirty bit (bit 6; leaf entries only).
    pub const DIRTY: u64 = 1 << 6;
    /// Page-size/huge bit (bit 7) — leaf selector in PDPT/PD slots.
    pub const HUGE: u64 = 1 << 7;
    /// Global bit (bit 8; leaves only, requires CR4.PGE).
    pub const GLOBAL: u64 = 1 << 8;
    /// No-execute bit (bit 63; requires IA32_EFER.NXE = 1).
    pub const NO_EXECUTE: u64 = 1 << 63;

    /// Builds an entry from raw bits (host-test seam).
    pub const fn from_bits(bits: u64) -> Self {
        Self(bits)
    }

    /// Returns the raw bits.
    pub const fn bits(&self) -> u64 {
        self.0
    }

    /// The empty (not-present) entry stored by clearing a mapping.
    pub const fn none() -> Self {
        Self(0)
    }

    /// A pointer to the next-level page table at `frame` (4 KiB aligned).
    ///
    /// Returns `None` when `frame` is not 4 KiB aligned — a misaligned table
    /// pointer would silently truncate address bits.
    pub const fn table(frame: u64, flags: u64) -> Option<Self> {
        if frame & (PAGE_SIZE_4K - 1) != 0 {
            return None;
        }
        // Table pointers must not claim the leaf-only DIRTY bit; the hardware
        // ignores it but keeping it out enforces leaf/table discrimination.
        Some(Self(
            (frame & FRAME_MASK_4K) | flags & !Self::DIRTY | Self::PRESENT,
        ))
    }

    /// A 4 KiB leaf entry mapping `frame`.
    pub const fn leaf_4k(frame: u64, flags: u64) -> Option<Self> {
        if frame & (PAGE_SIZE_4K - 1) != 0 {
            return None;
        }
        Some(Self((frame & FRAME_MASK_4K) | flags | Self::PRESENT))
    }

    /// A 2 MiB leaf entry mapping `frame`.
    pub const fn leaf_2m(frame: u64, flags: u64) -> Option<Self> {
        if frame & (PAGE_SIZE_2M - 1) != 0 {
            return None;
        }
        Some(Self(
            (frame & FRAME_MASK_2M) | flags | Self::HUGE | Self::PRESENT,
        ))
    }

    /// A 1 GiB leaf entry mapping `frame` (PDPT slot only).
    pub const fn leaf_1g(frame: u64, flags: u64) -> Option<Self> {
        if frame & (PAGE_SIZE_1G - 1) != 0 {
            return None;
        }
        Some(Self(
            (frame & FRAME_MASK_1G) | flags | Self::HUGE | Self::PRESENT,
        ))
    }

    /// Returns `true` when the entry is present.
    pub const fn is_present(&self) -> bool {
        self.0 & Self::PRESENT != 0
    }

    /// Returns `true` when the entry selects a huge (2 MiB/1 GiB) leaf.
    pub const fn is_huge(&self) -> bool {
        self.0 & Self::HUGE != 0
    }

    /// Returns `true` when the entry denies execution (NX).
    pub const fn is_no_execute(&self) -> bool {
        self.0 & Self::NO_EXECUTE != 0
    }

    /// Returns the flag bits (everything except the physical frame field).
    pub const fn flags(&self) -> u64 {
        self.0 & !FRAME_MASK_4K
    }

    /// Returns the physical frame base for a 4 KiB/table entry (bits 12..51).
    pub const fn frame_4k(&self) -> u64 {
        self.0 & FRAME_MASK_4K
    }

    /// Returns the physical page base for a 2 MiB leaf (bits 21..51).
    pub const fn frame_2m(&self) -> u64 {
        self.0 & FRAME_MASK_2M
    }

    /// Returns the physical page base for a 1 GiB leaf (bits 30..51).
    pub const fn frame_1g(&self) -> u64 {
        self.0 & FRAME_MASK_1G
    }

    /// Returns the physical page base matching this entry's leaf size.
    pub const fn page_base(&self) -> u64 {
        if self.is_huge() {
            // A 1 GiB leaf never sets bits 21..29 (alignment enforced at
            // construction), so the 2 MiB mask already covers both huge sizes.
            self.frame_2m()
        } else {
            self.frame_4k()
        }
    }
}

/// A PCID (process context identifier) for CR3 tagging and INVPCID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pcid(u16);

impl Pcid {
    /// Validates `id` against the 12-bit PCID field.
    pub const fn new(id: u16) -> Option<Self> {
        if id > MAX_PCID {
            return None;
        }
        Some(Self(id))
    }

    /// Returns the raw identifier.
    pub const fn id(&self) -> u16 {
        self.0
    }
}

/// The `CR3` control-register value: page-table base, optional PCID tag, and
/// the PCID-flush control bit.
///
/// Layout: bits 0..11 PCID, bits 12..51 frame, bit 63 "do not flush PCID
/// caches on this CR3 write" (`PCID_NOFLUSH`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cr3(u64);

impl Cr3 {
    /// CR3 bit 63: preserve cached translations for this PCID on the write.
    pub const PCID_NOFLUSH: u64 = 1 << 63;

    /// Packs `frame` (4 KiB aligned page-table root) with an optional PCID.
    pub const fn new(frame: u64, pcid: Option<Pcid>) -> Option<Self> {
        if frame & (PAGE_SIZE_4K - 1) != 0 {
            return None;
        }
        let tag = match pcid {
            Some(p) => p.0 as u64,
            None => 0,
        };
        Some(Self(tag | (frame & FRAME_MASK_4K)))
    }

    /// Sets the `PCID_NOFLUSH` control bit (bit 63).
    pub const fn with_no_flush(mut self) -> Self {
        self.0 |= Self::PCID_NOFLUSH;
        self
    }

    /// Returns the raw CR3 value to load.
    pub const fn bits(&self) -> u64 {
        self.0
    }

    /// Returns the page-table root frame (bits 12..51).
    pub const fn frame(&self) -> u64 {
        self.0 & FRAME_MASK_4K
    }

    /// Returns the tagged PCID, if any.
    pub const fn pcid(&self) -> Option<Pcid> {
        let id = (self.0 & ((1 << PCID_BITS) - 1)) as u16;
        if id == 0 {
            // Zero is the "no PCID" representation used at construction.
            None
        } else {
            Pcid::new(id)
        }
    }

    /// Returns `true` when the no-flush control bit is set.
    pub const fn is_no_flush(&self) -> bool {
        self.0 & Self::PCID_NOFLUSH != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::size_of;

    #[test]
    fn canonical_addresses_follow_bit47_sign_extension() {
        assert!(is_canonical(0));
        assert!(is_canonical(0x0000_7fff_ffff_ffff));
        assert!(!is_canonical(0x0000_8000_0000_0000));
        assert!(!is_canonical(0x1234_5678_9abc_def0));
        assert!(is_canonical(0xffff_8000_0000_0000));
        assert!(is_canonical(u64::MAX));
        // The kernel's higher-half base is canonical.
        assert!(is_canonical(0xffff_ffff_8000_0000));
    }

    #[test]
    fn vaddr_split_matches_x86_64_bit_fields() {
        // Hand-computed canonical address (bits 63..48 all zero) with 4 KiB
        // granularity.
        let v = 0x0000_1234_5678_9abc_u64;
        let parts = VaddrParts::split_4k(v).expect("canonical");
        assert_eq!(parts.pml4 as u64, 36);
        assert_eq!(parts.pdpt as u64, 209);
        assert_eq!(parts.pd as u64, 179);
        assert_eq!(parts.pt as u64, 393);
        assert_eq!(parts.offset, 0xabc);
        assert_eq!(parts.join(), v);

        // Higher-half kernel address exercises sign-extended high half: the
        // M0 link base 0xffff_ffff_8000_0000 walks PML4[511] → PDPT[510]
        // (the classic kernel-half slots).
        let k = 0xffff_ffff_8000_0000_u64;
        let kp = VaddrParts::split_4k(k).expect("kernel base is canonical");
        assert_eq!(kp.pml4 as u64, 511);
        assert_eq!(kp.pdpt as u64, 510);
        assert_eq!(kp.pd, 0);
        assert_eq!(kp.pt, 0);
        // join() reconstructs bits 0..47 only — the canonical sign-extension
        // (bits 48..63) is carried by the address, not by the indexes.
        assert_eq!(kp.join(), k & ((1 << 48) - 1));

        // The last canonical byte uses the very last slot of every level.
        let top = VaddrParts::split_4k(u64::MAX).expect("u64::MAX is canonical");
        assert_eq!(top.pml4 as u64, 0x1ff);
        assert_eq!(top.pdpt as u64, 0x1ff);
        assert_eq!(top.pd as u64, 0x1ff);
        assert_eq!(top.pt as u64, 0x1ff);
        assert_eq!(top.offset, 0xfff);
    }

    #[test]
    fn vaddr_split_rejects_non_canonical() {
        assert!(VaddrParts::split_4k(0x0000_8000_0000_0001).is_none());
        assert!(VaddrParts::split_2m(0xdead_0000_0000_0000).is_none());
        assert!(VaddrParts::split_1g(0x4000_0000_0000_0000).is_none());
    }

    #[test]
    fn huge_splits_fold_lower_indexes_into_offset() {
        let v = 0x0000_4321_fff8_fffd_u64;
        let p2 = VaddrParts::split_2m(v).expect("canonical");
        assert_eq!(p2.pt, 0);
        assert_eq!(p2.offset, v & (PAGE_SIZE_2M - 1));
        assert_eq!(p2.join(), v);

        let p1 = VaddrParts::split_1g(v).expect("canonical");
        assert_eq!(p1.pt, 0);
        assert_eq!(p1.pd, 0);
        assert_eq!(p1.offset, v & (PAGE_SIZE_1G - 1));
        assert_eq!(p1.join(), v);
    }

    #[test]
    fn pte_leaf_constructors_align_frames_and_set_bits() {
        let f = Pte::leaf_4k(0x1234_5000, Pte::WRITABLE | Pte::USER).expect("aligned");
        assert!(f.is_present());
        assert!(!f.is_huge());
        assert_eq!(f.frame_4k(), 0x1234_5000);
        assert_eq!(f.page_base(), 0x1234_5000);
        assert_eq!(f.flags(), Pte::PRESENT | Pte::WRITABLE | Pte::USER);

        let h = Pte::leaf_2m(0x1234_0000_0000, Pte::NO_EXECUTE).expect("aligned");
        assert!(h.is_huge());
        assert!(h.is_no_execute());
        assert_eq!(h.frame_2m(), 0x1234_0000_0000);
        assert_eq!(h.page_base(), 0x1234_0000_0000);

        let g = Pte::leaf_1g(0x1000_0000_0000, Pte::GLOBAL).expect("aligned");
        assert!(g.is_huge());
        assert_eq!(g.frame_1g(), 0x1000_0000_0000);
        assert_eq!(g.page_base(), 0x1000_0000_0000);
    }

    #[test]
    fn pte_leaf_constructors_reject_misaligned_frames() {
        assert!(Pte::leaf_4k(0x1234_5004, 0).is_none());
        assert!(Pte::leaf_4k(0x1234, 0).is_none());
        assert!(Pte::leaf_2m(0x1234_0010_0000, 0).is_none());
        assert!(Pte::leaf_1g(0x1000_1000_0000, 0).is_none());
        // Sub-bit-51 fields only: bits above MAXPHYS are dropped, not rejected.
        let truncated = Pte::leaf_4k(1 << 52, 0).expect("4k aligned");
        assert_eq!(truncated.frame_4k(), 0);
    }

    #[test]
    fn pte_table_pointers_exclude_leaf_only_bits() {
        let t = Pte::table(0x9000, Pte::DIRTY | Pte::WRITABLE).expect("aligned");
        assert!(t.is_present());
        assert!(!t.is_huge());
        assert_eq!(t.frame_4k(), 0x9000);
        assert_eq!(t.flags() & Pte::DIRTY, 0, "DIRTY is leaf-only");
        assert_eq!(t.flags() & Pte::WRITABLE, Pte::WRITABLE);
        assert!(Pte::table(0x9001, 0).is_none());
    }

    #[test]
    fn pte_bit_layout_matches_intel_sdm_vol3_table_4_6() {
        // Byte-exact encoding: present | rw | user | a | d | nx at fixed bits.
        let raw = Pte::PRESENT
            | Pte::WRITABLE
            | Pte::USER
            | Pte::ACCESSED
            | Pte::DIRTY
            | Pte::NO_EXECUTE
            | 0x0000_0001_2345_6000;
        let pte = Pte::from_bits(raw);
        assert_eq!(size_of::<Pte>(), size_of::<u64>());
        assert!(pte.is_present() && !pte.is_huge() && pte.is_no_execute());
        assert_eq!(pte.page_base(), 0x0000_0001_2345_6000);
        assert_eq!(Pte::none().bits(), 0);
        assert!(!Pte::none().is_present());
    }

    #[test]
    fn cr3_packs_frame_pcid_and_noflush_bit() {
        let root = 0x000f_e000;
        let plain = Cr3::new(root, None).expect("aligned root");
        assert_eq!(plain.bits(), root);
        assert_eq!(plain.frame(), root);
        assert!(plain.pcid().is_none());
        assert!(!plain.is_no_flush());

        let pcid = Cr3::new(root, Pcid::new(0xabc)).expect("pcid fits 12 bits");
        assert_eq!(pcid.bits(), root | 0xabc);
        assert_eq!(pcid.pcid().expect("tagged").id(), 0xabc);
        assert_eq!(pcid.frame(), root);

        let keep = pcid.with_no_flush();
        assert_eq!(keep.bits(), root | 0xabc | Cr3::PCID_NOFLUSH);
        assert!(keep.is_no_flush());
        assert_eq!(keep.frame(), root, "bit 63 is not part of the frame field");
    }

    #[test]
    fn cr3_and_pcid_reject_out_of_range_values() {
        assert!(
            Cr3::new(0xf004, None).is_none(),
            "root must be 4 KiB aligned"
        );
        assert!(Cr3::new(0xf000, None).is_some(), "aligned root accepted");
        assert!(Pcid::new(MAX_PCID).is_some());
        assert!(Pcid::new(MAX_PCID + 1).is_none());
        assert!(Pcid::new(u16::MAX).is_none());
        assert_eq!(MAX_PCID, 4095);
    }

    #[test]
    fn page_sizes_are_exact_powers_of_two() {
        assert_eq!(PAGE_SIZE_4K, 4096);
        assert_eq!(PAGE_SIZE_2M, 512 * PAGE_SIZE_4K);
        assert_eq!(PAGE_SIZE_1G, 512 * PAGE_SIZE_2M);
        assert_eq!(ENTRIES_PER_TABLE, 512);
    }
}
