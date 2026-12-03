// SPDX-License-Identifier: Apache-2.0 OR MIT
//! TSC reading and TSC-deadline timer math.
//!
//! Calibration and deadline conversion are pure functions over tick counts
//! (unit-tested on the host); [`read_tsc`] and [`NativeTscSource`] execute the
//! real `rdtsc` in ring 0 at boot and later timer setup.

/// IA32_TSC_DEADLINE MSR (target tick written in TSC-deadline mode).
pub const IA32_TSC_DEADLINE_MSR: u32 = 0x6E0;

/// Frequency derived from a TSC delta over a reference duration.
///
/// Returns `None` when `elapsed_ns == 0` or `tsc_end < tsc_start` — a
/// non-monotonic or zero-length sample carries no frequency information.
pub fn calibrate_hz(tsc_start: u64, tsc_end: u64, elapsed_ns: u64) -> Option<u64> {
    if elapsed_ns == 0 || tsc_end < tsc_start {
        return None;
    }
    let delta = u128::from(tsc_end - tsc_start);
    let hz = delta * 1_000_000_000u128 / u128::from(elapsed_ns);
    u64::try_from(hz).ok()
}

/// Converts a delay in nanoseconds to TSC ticks at `freq_hz`.
///
/// Returns `None` when `freq_hz == 0` or the result exceeds `u64::MAX` ticks.
pub fn ns_to_ticks(freq_hz: u64, delay_ns: u64) -> Option<u64> {
    if freq_hz == 0 {
        return None;
    }
    let ticks = u128::from(delay_ns) * u128::from(freq_hz) / 1_000_000_000;
    u64::try_from(ticks).ok()
}

/// Absolute TSC deadline reached `delay_ns` from `now`.
///
/// Returns `None` when the conversion or the final add overflows `u64`.
pub fn deadline_from_now(now: u64, freq_hz: u64, delay_ns: u64) -> Option<u64> {
    let delta = ns_to_ticks(freq_hz, delay_ns)?;
    now.checked_add(delta)
}

/// LAPIC timer initial-count for a desired period at a known input frequency.
///
/// In non-TSC-deadline mode the LAPIC timer counts down from this value at
/// `input_hz` (after its divide-down); returns `None` when the period needs
/// zero or more than the 32-bit initial-count register can hold.
pub fn lapic_initial_count(input_hz: u64, period_ns: u64) -> Option<u32> {
    if input_hz == 0 {
        return None;
    }
    let ticks = u128::from(period_ns) * u128::from(input_hz) / 1_000_000_000;
    if ticks == 0 || ticks > u128::from(u32::MAX) {
        return None;
    }
    Some(ticks as u32)
}

/// TSC frequency from CPUID leaf 0x15: crystal Hz × numerator / denominator.
///
/// Returns `None` for a zero crystal or denominator (leaf present but not
/// enumerated) and on u64 overflow.
pub fn tsc_freq_from_ratio(crystal_hz: u32, numerator: u32, denominator: u32) -> Option<u64> {
    if crystal_hz == 0 || denominator == 0 {
        return None;
    }
    let hz = u128::from(crystal_hz) * u128::from(numerator) / u128::from(denominator);
    u64::try_from(hz).ok()
}

/// TSC frequency derived from CPUID leaf 0x15 on `features`.
///
/// Unpacks [`crate::cpuid::FeatureSet::tsc_ratio`]'s `(denominator, numerator,
/// crystal_hz)` register order into [`tsc_freq_from_ratio`] so callers cannot
/// swap the positional `u32` arguments.
pub fn tsc_freq_from_features(features: &crate::cpuid::FeatureSet) -> Option<u64> {
    let (denom, numer, crystal) = features.tsc_ratio()?;
    tsc_freq_from_ratio(crystal, numer, denom)
}

/// Source of TSC readings, mirroring the `CpuIdReader`/`PortIo` seams.
pub trait TscSource {
    /// Returns the current 64-bit TSC value.
    fn now(&mut self) -> u64;
}

/// Reads the TSC via `rdtsc` (ring 0).
#[must_use]
pub fn read_tsc() -> u64 {
    let lo: u32;
    let hi: u32;
    // SAFETY: `rdtsc` needs no memory operands and no stack; the 64-bit
    // counter value arrives split across eax:edx.
    unsafe {
        core::arch::asm!(
            "rdtsc",
            out("eax") lo,
            out("edx") hi,
            options(nomem, nostack, preserves_flags),
        );
    }
    (u64::from(hi) << 32) | u64::from(lo)
}

/// [`TscSource`] over the real counter.
pub struct NativeTscSource;

impl TscSource for NativeTscSource {
    fn now(&mut self) -> u64 {
        read_tsc()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calibrate_hz_3ghz_from_one_second_sample() {
        assert_eq!(
            calibrate_hz(0, 3_000_000_000, 1_000_000_000),
            Some(3_000_000_000)
        );
        // Offset start: only the delta counts.
        assert_eq!(
            calibrate_hz(1_000, 1_000 + 3_000_000_000, 1_000_000_000),
            Some(3_000_000_000)
        );
        assert_eq!(calibrate_hz(1_000, 1_001, 1_000_000_000), Some(1));
    }

    #[test]
    fn calibrate_hz_truncates_and_handles_large_deltas() {
        // 21_000_000 ticks over 7 ms is exactly 3 GHz.
        assert_eq!(calibrate_hz(0, 21_000_000, 7_000_000), Some(3_000_000_000));
        // Truncation: 1 tick over 2 ns rounds down to 500 MHz.
        assert_eq!(calibrate_hz(5, 6, 2), Some(500_000_000));
        // u128 intermediate: a 2^63-tick delta must not overflow.
        let big = calibrate_hz(0, 1_u64 << 63, 1_000_000_000);
        assert_eq!(big, Some(9_223_372_036_854_775_808));
    }

    #[test]
    fn calibrate_rejects_zero_window_and_backwards_samples() {
        assert_eq!(calibrate_hz(10, 10, 0), None, "zero elapsed window");
        assert_eq!(calibrate_hz(10, 9, 1_000), None, "non-monotonic sample");
        // A zero delta over a real window is 0 Hz, not an error.
        assert_eq!(calibrate_hz(10, 10, 1_000_000_000), Some(0));
    }

    #[test]
    fn ns_to_ticks_converts_and_rejects_zero_freq_and_overflow() {
        assert_eq!(
            ns_to_ticks(3_000_000_000, 1_000_000_000),
            Some(3_000_000_000)
        );
        assert_eq!(ns_to_ticks(3_000_000_000, 1), Some(3));
        assert_eq!(ns_to_ticks(0, 1_000), None);
        // 1e19 ns at 1e19 Hz yields 1e29 ticks — beyond u64.
        assert_eq!(
            ns_to_ticks(10_000_000_000_000_000_000, 10_000_000_000_000_000_000),
            None
        );
    }

    #[test]
    fn deadline_from_now_saturates_only_at_true_overflow() {
        assert_eq!(deadline_from_now(1_000, 3_000_000_000, 1), Some(1_003));
        assert_eq!(deadline_from_now(1_000, 0, 1), None);
        assert_eq!(
            deadline_from_now(u64::MAX - 2, 1_000_000_000, 20),
            None,
            "deadline overflow"
        );
        assert_eq!(
            deadline_from_now(u64::MAX - 10, 1_000_000_000, 10),
            Some(u64::MAX)
        );
    }

    #[test]
    fn lapic_initial_count_bounds_to_32_bits() {
        // 10 ms at 10 MHz: 100_000 ticks.
        assert_eq!(lapic_initial_count(10_000_000, 10_000_000), Some(100_000));
        // Period too long for the 32-bit initial count.
        assert_eq!(lapic_initial_count(10_000_000, u64::MAX / 2), None);
        // Too short: zero ticks carries no deadline.
        assert_eq!(lapic_initial_count(1_000, 100), None);
        assert_eq!(lapic_initial_count(0, 1_000_000), None);
    }

    #[test]
    fn tsc_freq_from_ratio_matches_cpuid_leaf_0x15_semantics() {
        // 24 MHz crystal × 168/2 = 2.016 GHz (a real Intel client ratio).
        assert_eq!(tsc_freq_from_ratio(24_000_000, 168, 2), Some(2_016_000_000));
        // Zero crystal or denominator means "not enumerated", not zero.
        assert_eq!(tsc_freq_from_ratio(0, 168, 2), None);
        assert_eq!(tsc_freq_from_ratio(24_000_000, 168, 0), None);
        // Zero numerator is a legitimate (if odd) zero frequency.
        assert_eq!(tsc_freq_from_ratio(24_000_000, 0, 1), Some(0));
    }

    #[test]
    fn tsc_freq_from_features_unpacks_leaf_0x15_register_order() {
        use crate::cpuid::{
            CPUID_TSC_RATIO_LEAF, CPUID_VENDOR_LEAF, CpuIdReader, CpuIdResult, detect_features,
        };

        struct Leaf15Cpu {
            max_basic: u32,
            leaf15: CpuIdResult,
        }

        impl CpuIdReader for Leaf15Cpu {
            fn read(&mut self, leaf: u32, _subleaf: u32) -> CpuIdResult {
                match leaf {
                    CPUID_VENDOR_LEAF => CpuIdResult {
                        eax: self.max_basic,
                        ..CpuIdResult::default()
                    },
                    CPUID_TSC_RATIO_LEAF => self.leaf15,
                    _ => CpuIdResult::default(),
                }
            }
        }

        // EAX = denominator (2), EBX = numerator (168), ECX = crystal Hz (24 MHz).
        // Swapping into (numer, denom, crystal) would silently yield 0 Hz instead of 2.016 GHz.
        let mut intel = Leaf15Cpu {
            max_basic: CPUID_TSC_RATIO_LEAF,
            leaf15: CpuIdResult {
                eax: 2,
                ebx: 168,
                ecx: 24_000_000,
                edx: 0,
            },
        };
        let features = detect_features(&mut intel);
        assert_eq!(tsc_freq_from_features(&features), Some(2_016_000_000));

        // Unenumerated crystal (ECX == 0) or denominator (EAX == 0) -> None.
        let mut no_crystal = Leaf15Cpu {
            max_basic: CPUID_TSC_RATIO_LEAF,
            leaf15: CpuIdResult {
                eax: 2,
                ebx: 168,
                ecx: 0,
                edx: 0,
            },
        };
        assert_eq!(
            tsc_freq_from_features(&detect_features(&mut no_crystal)),
            None
        );

        let mut no_denom = Leaf15Cpu {
            max_basic: CPUID_TSC_RATIO_LEAF,
            leaf15: CpuIdResult {
                eax: 0,
                ebx: 168,
                ecx: 24_000_000,
                edx: 0,
            },
        };
        assert_eq!(
            tsc_freq_from_features(&detect_features(&mut no_denom)),
            None
        );

        // Leaf 0x15 absent below max basic leaf -> None.
        let mut no_leaf = Leaf15Cpu {
            max_basic: 1,
            leaf15: CpuIdResult {
                eax: 2,
                ebx: 168,
                ecx: 24_000_000,
                edx: 0,
            },
        };
        assert_eq!(tsc_freq_from_features(&detect_features(&mut no_leaf)), None);
    }

    #[test]
    fn deadline_msr_constant_is_0x6e0() {
        assert_eq!(IA32_TSC_DEADLINE_MSR, 0x6E0);
    }
}
