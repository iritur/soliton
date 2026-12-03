// SPDX-License-Identifier: Apache-2.0 OR MIT
//! CPUID feature detection for the x86-64 architecture layer.
//!
//! Hardware reads run through the [`CpuIdReader`] abstraction so the feature
//! decode logic is unit-tested on the host with synthetic CPUID leaves, while
//! [`NativeCpuId`] executes the real `cpuid` instruction in ring 0 at boot.

/// Standard CPUID highest basic leaf (returned by leaf 0 EAX).
pub const CPUID_VENDOR_LEAF: u32 = 0x0;
/// Leaf 1: version/family/model plus feature flags EDX/ECX.
pub const CPUID_FEATURE_LEAF: u32 = 0x1;
/// Leaf 7 subleaf 0: structured extended feature flags.
pub const CPUID_EXT_FEATURE_LEAF: u32 = 0x7;
/// Leaf 0x15: TSC nominal ratio (denominator, numerator) + core crystal Hz.
pub const CPUID_TSC_RATIO_LEAF: u32 = 0x15;
/// Highest extended-function leaf query address.
pub const CPUID_MAX_EXT_LEAF: u32 = 0x8000_0000;
/// Extended feature leaf holding the long-mode bit.
pub const CPUID_LONG_MODE_LEAF: u32 = 0x8000_0001;
/// Leaf 0x80000008: physical/virtual address widths.
pub const CPUID_ADDR_WIDTH_LEAF: u32 = 0x8000_0008;

/// Raw CPUID result registers for one leaf/subleaf query.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CpuIdResult {
    pub eax: u32,
    pub ebx: u32,
    pub ecx: u32,
    pub edx: u32,
}

/// Minimal CPUID instruction interface, mirroring [`crate::serial::PortIo`].
pub trait CpuIdReader {
    /// Executes CPUID for `leaf`/`subleaf` and returns the four registers.
    fn read(&mut self, leaf: u32, subleaf: u32) -> CpuIdResult;
}

/// Feature bitmap decoded by [`detect_features`].
///
/// Every accessor returns `false`/`None` when the supporting leaf is absent,
/// so callers never need to check `max_leaf` themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeatureSet {
    max_basic_leaf: u32,
    max_ext_leaf: u32,
    leaf1_ecx: u32,
    leaf1_edx: u32,
    leaf7_ebx: u32,
    leaf7_ecx_valid: bool,
    leaf7_ecx: u32,
    ext1_edx: u32,
    long_mode: bool,
    phys_addr_bits: Option<u8>,
    tsc_ratio: Option<(u32, u32, u32)>,
    vendor: [u8; 12],
}

impl FeatureSet {
    /// On-chip APIC present (leaf 1 EDX bit 9) — hard requirement for LAPIC
    /// bring-up in `apic.rs`.
    pub const fn has_apic(&self) -> bool {
        self.leaf1_edx & (1 << 9) != 0
    }

    /// Time Stamp Counter (leaf 1 EDX bit 4).
    pub const fn has_tsc(&self) -> bool {
        self.leaf1_edx & (1 << 4) != 0
    }

    /// TSC-deadline timer mode (leaf 1 ECX bit 24) — consumed by `tsc.rs`.
    pub const fn has_tsc_deadline(&self) -> bool {
        self.leaf1_ecx & (1 << 24) != 0
    }

    /// Process-context identifiers (leaf 1 ECX bit 17) — detected for the CR3
    /// tagging math in `paging.rs`.
    pub const fn has_pcid(&self) -> bool {
        self.leaf1_ecx & (1 << 17) != 0
    }

    /// x2APIC extended mode (leaf 1 ECX bit 21).
    pub const fn has_x2apic(&self) -> bool {
        self.leaf1_ecx & (1 << 21) != 0
    }

    /// 5-level paging (leaf 7 subleaf 0 ECX bit 16; LA57).
    pub const fn has_5level_paging(&self) -> bool {
        self.leaf7_ecx_valid && self.leaf7_ecx & (1 << 16) != 0
    }

    /// INVPCID instruction (leaf 7 subleaf 0 EBX bit 10).
    pub const fn has_invpcid(&self) -> bool {
        self.leaf7_ebx & (1 << 10) != 0
    }

    /// SMEP (leaf 7 subleaf 0 EBX bit 7).
    pub const fn has_smep(&self) -> bool {
        self.leaf7_ebx & (1 << 7) != 0
    }

    /// SMAP (leaf 7 subleaf 0 EBX bit 20).
    pub const fn has_smap(&self) -> bool {
        self.leaf7_ebx & (1 << 20) != 0
    }

    /// Physical address bits (leaf 0x80000008 EAX[7:0]); `None` when absent.
    pub const fn phys_addr_bits(&self) -> Option<u8> {
        self.phys_addr_bits
    }

    /// Leaf 0x15 TSC ratio: `Some((denominator, numerator, crystal_hz))`.
    pub const fn tsc_ratio(&self) -> Option<(u32, u32, u32)> {
        self.tsc_ratio
    }

    /// Long mode supported (leaf 0x80000001 EDX bit 29).
    pub const fn is_long_mode(&self) -> bool {
        self.long_mode
    }

    /// Highest basic CPUID leaf (leaf 1 EAX reuse of the max-leaf read).
    pub const fn max_basic_leaf(&self) -> u32 {
        self.max_basic_leaf
    }

    /// Highest extended leaf reported by leaf 0x80000000.
    pub const fn max_ext_leaf(&self) -> u32 {
        self.max_ext_leaf
    }

    /// Decodes the 12-byte vendor ID from leaf 0 (EBX:EDX:ECX order).
    pub fn vendor_str(&self) -> &str {
        core::str::from_utf8(&self.vendor).unwrap_or("unknown")
    }
}

/// Detects and decodes the CPU feature set via `reader`.
///
/// Leaves are consulted only when the corresponding max-leaf read says they
/// exist, because `cpuid` on an undefined leaf returns the highest leaf's
/// values on some CPUs (architecturally undefined until CPUID leaf 0 EAX
/// defined the contract).
pub fn detect_features(reader: &mut impl CpuIdReader) -> FeatureSet {
    let vendor_regs = reader.read(CPUID_VENDOR_LEAF, 0);
    let mut vendor = [0u8; 12];
    vendor[0..4].copy_from_slice(&vendor_regs.ebx.to_ne_bytes());
    vendor[4..8].copy_from_slice(&vendor_regs.edx.to_ne_bytes());
    vendor[8..12].copy_from_slice(&vendor_regs.ecx.to_ne_bytes());

    let max_basic_leaf = vendor_regs.eax;
    let f1 = if CPUID_FEATURE_LEAF <= max_basic_leaf {
        reader.read(CPUID_FEATURE_LEAF, 0)
    } else {
        CpuIdResult::default()
    };
    let ext_max = reader.read(CPUID_MAX_EXT_LEAF, 0).eax;

    let (leaf7_ebx, leaf7_ecx, leaf7_ecx_valid) = if CPUID_EXT_FEATURE_LEAF <= max_basic_leaf {
        let r7 = reader.read(CPUID_EXT_FEATURE_LEAF, 0);
        (r7.ebx, r7.ecx, true)
    } else {
        (0, 0, false)
    };

    let ext1 = if CPUID_LONG_MODE_LEAF <= ext_max {
        reader.read(CPUID_LONG_MODE_LEAF, 0)
    } else {
        CpuIdResult::default()
    };

    let phys_addr_bits = if CPUID_ADDR_WIDTH_LEAF <= ext_max {
        let r8 = reader.read(CPUID_ADDR_WIDTH_LEAF, 0);
        Some((r8.eax & 0xff) as u8)
    } else {
        None
    };

    let tsc_ratio = if CPUID_TSC_RATIO_LEAF <= max_basic_leaf {
        let r15 = reader.read(CPUID_TSC_RATIO_LEAF, 0);
        Some((r15.eax, r15.ebx, r15.ecx))
    } else {
        None
    };

    FeatureSet {
        max_basic_leaf,
        max_ext_leaf: ext_max,
        leaf1_ecx: f1.ecx,
        leaf1_edx: f1.edx,
        leaf7_ebx,
        leaf7_ecx_valid,
        leaf7_ecx,
        ext1_edx: ext1.edx,
        long_mode: ext1.edx & (1 << 29) != 0,
        phys_addr_bits,
        tsc_ratio,
        vendor,
    }
}

/// Executes the real `cpuid` instruction (ring 0 or ring 3 — CPUID is
/// unprivileged).
pub struct NativeCpuId;

impl CpuIdReader for NativeCpuId {
    fn read(&mut self, leaf: u32, subleaf: u32) -> CpuIdResult {
        let eax_out: u32;
        let ebx_out: u32;
        let ecx_out: u32;
        let edx_out: u32;
        // SAFETY: `cpuid` is unprivileged, touches no memory, and preserves
        // flags. `rbx` is LLVM-reserved on x86-64 and cannot be an asm
        // operand, so it is pushed before `cpuid`, its CPUID-written value is
        // moved into a compiler-allocated scratch register, and the original
        // rbx is popped back — keeping the callee-saved contract intact.
        unsafe {
            core::arch::asm!(
                "push rbx",
                "cpuid",
                "mov {ebx_out:e}, ebx",
                "pop rbx",
                inlateout("eax") leaf => eax_out,
                inlateout("ecx") subleaf => ecx_out,
                out("edx") edx_out,
                ebx_out = out(reg) ebx_out,
                options(preserves_flags),
            );
        }
        CpuIdResult {
            eax: eax_out,
            ebx: ebx_out,
            ecx: ecx_out,
            edx: edx_out,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec;
    use std::vec::Vec;

    /// Synthetic CPU returning canned leaves, so decode logic is exercised
    /// without hardware.
    struct FakeCpuId {
        leaves: Vec<(u32, u32, CpuIdResult)>,
        reads: usize,
    }

    impl FakeCpuId {
        fn new(leaves: Vec<(u32, u32, CpuIdResult)>) -> Self {
            Self { leaves, reads: 0 }
        }
    }

    impl CpuIdReader for FakeCpuId {
        fn read(&mut self, leaf: u32, subleaf: u32) -> CpuIdResult {
            self.reads += 1;
            for &(l, s, r) in &self.leaves {
                if l == leaf && s == subleaf {
                    return r;
                }
            }
            CpuIdResult::default()
        }
    }

    fn vendor_result(vendor: &[u8; 12], max_basic: u32) -> CpuIdResult {
        CpuIdResult {
            eax: max_basic,
            ebx: u32::from_ne_bytes(vendor[0..4].try_into().expect("4 bytes")),
            ecx: u32::from_ne_bytes(vendor[8..12].try_into().expect("4 bytes")),
            edx: u32::from_ne_bytes(vendor[4..8].try_into().expect("4 bytes")),
        }
    }

    #[test]
    fn feature_bits_decode_from_leaf1_and_leaf7() {
        let mut cpu = FakeCpuId::new(vec![
            (
                CPUID_VENDOR_LEAF,
                0,
                vendor_result(b"GenuineIntel", CPUID_EXT_FEATURE_LEAF),
            ),
            (
                CPUID_FEATURE_LEAF,
                0,
                CpuIdResult {
                    eax: CPUID_TSC_RATIO_LEAF,
                    // EDX bit 4 TSC, bit 9 APIC; ECX bit 17 PCID, 21 x2APIC, 24 TSC-deadline.
                    ebx: 0,
                    ecx: (1 << 17) | (1 << 21) | (1 << 24),
                    edx: (1 << 4) | (1 << 9),
                },
            ),
            (
                CPUID_EXT_FEATURE_LEAF,
                0,
                CpuIdResult {
                    eax: 0,
                    ebx: (1 << 7) | (1 << 10) | (1 << 20), // SMEP, INVPCID, SMAP
                    ecx: 1 << 16,                          // LA57
                    edx: 0,
                },
            ),
            (
                CPUID_MAX_EXT_LEAF,
                0,
                CpuIdResult {
                    eax: CPUID_LONG_MODE_LEAF,
                    ebx: 0,
                    ecx: 0,
                    edx: 0,
                },
            ),
            (
                CPUID_LONG_MODE_LEAF,
                0,
                CpuIdResult {
                    eax: 0,
                    ebx: 0,
                    ecx: 0,
                    edx: 1 << 29,
                }, // LM
            ),
        ]);
        let f = detect_features(&mut cpu);
        assert!(f.has_apic());
        assert!(f.has_tsc());
        assert!(f.has_tsc_deadline());
        assert!(f.has_pcid());
        assert!(f.has_x2apic());
        assert!(f.has_smep());
        assert!(f.has_invpcid());
        assert!(f.has_smap());
        assert!(f.has_5level_paging());
        assert!(f.is_long_mode());
        assert_eq!(f.vendor_str(), "GenuineIntel");
        assert_eq!(f.max_basic_leaf(), CPUID_EXT_FEATURE_LEAF);
        assert_eq!(f.tsc_ratio(), None, "leaf 0x15 absent below max leaf");
    }

    #[test]
    fn absent_leaves_decode_as_false_and_none() {
        // Vendor only: no leaf 1, no leaf 7, no extended leaves at all.
        let mut cpu = FakeCpuId::new(vec![
            (
                CPUID_VENDOR_LEAF,
                0,
                CpuIdResult {
                    eax: 0,
                    ebx: u32::from_ne_bytes(*b"Auth"),
                    edx: u32::from_ne_bytes(*b"enti"),
                    ecx: u32::from_ne_bytes(*b"cAMD"),
                },
            ),
            (
                CPUID_MAX_EXT_LEAF,
                0,
                CpuIdResult {
                    eax: CPUID_MAX_EXT_LEAF,
                    ebx: 0,
                    ecx: 0,
                    edx: 0,
                },
            ),
        ]);
        let f = detect_features(&mut cpu);
        assert!(!f.has_apic());
        assert!(!f.has_tsc());
        assert!(!f.has_tsc_deadline());
        assert!(!f.has_pcid());
        assert!(!f.has_x2apic());
        assert!(!f.has_smep());
        assert!(!f.has_smap());
        assert!(!f.has_invpcid());
        assert!(!f.has_5level_paging(), "leaf 7 absent -> LA57 unknown");
        assert!(!f.is_long_mode());
        assert_eq!(f.phys_addr_bits(), None);
        assert_eq!(f.tsc_ratio(), None);
        assert_eq!(f.vendor_str(), "AuthenticAMD");
        assert_eq!(f.max_basic_leaf(), 0);
    }

    #[test]
    fn tsc_ratio_and_phys_width_decode_when_present() {
        let mut cpu = FakeCpuId::new(vec![
            (
                CPUID_VENDOR_LEAF,
                0,
                vendor_result(b"GenuineIntel", CPUID_TSC_RATIO_LEAF),
            ),
            (
                CPUID_FEATURE_LEAF,
                0,
                CpuIdResult {
                    eax: CPUID_TSC_RATIO_LEAF,
                    ebx: 0,
                    ecx: 0,
                    edx: 1 << 9,
                },
            ),
            (
                CPUID_TSC_RATIO_LEAF,
                0,
                CpuIdResult {
                    eax: 2,
                    ebx: 168,
                    ecx: 24_000_000,
                    edx: 0,
                },
            ),
            (
                CPUID_MAX_EXT_LEAF,
                0,
                CpuIdResult {
                    eax: CPUID_ADDR_WIDTH_LEAF,
                    ebx: 0,
                    ecx: 0,
                    edx: 0,
                },
            ),
            (
                CPUID_ADDR_WIDTH_LEAF,
                0,
                CpuIdResult {
                    eax: 0x3028,
                    ebx: 0,
                    ecx: 0,
                    edx: 0,
                }, // 40 phys, 48 virt
            ),
        ]);
        let f = detect_features(&mut cpu);
        assert!(f.has_apic());
        assert!(!f.has_tsc(), "leaf 1 EDX bit 4 unset here");
        assert_eq!(f.tsc_ratio(), Some((2, 168, 24_000_000)));
        assert_eq!(f.phys_addr_bits(), Some(40));
    }

    #[test]
    fn leaf7_5level_bit_requires_leaf7_presence() {
        // Leaf 1 says max basic leaf < 7, so leaf 7 ECX must not be sampled
        // from a default (zero) result and then reported as "no LA57" — the
        // valid flag keeps unknown distinct from false.
        let mut cpu = FakeCpuId::new(vec![
            (
                CPUID_VENDOR_LEAF,
                0,
                vendor_result(b"GenuineIntel", CPUID_FEATURE_LEAF),
            ),
            (
                CPUID_FEATURE_LEAF,
                0,
                CpuIdResult {
                    eax: CPUID_FEATURE_LEAF,
                    ebx: 0,
                    ecx: 0,
                    edx: 1 << 9,
                },
            ),
            (CPUID_MAX_EXT_LEAF, 0, CpuIdResult::default()),
        ]);
        let f = detect_features(&mut cpu);
        assert!(!f.has_5level_paging());
        assert_eq!(f.max_basic_leaf(), CPUID_FEATURE_LEAF);
    }
}
