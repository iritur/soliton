// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Deterministic distribution statistics for Soliton benchmark claims.
//!
//! Uses linear interpolation over sorted samples (R-7 / NumPy `linear`),
//! matching `tools/scripts/bench.py` so Rust and Python produce identical
//! quantiles on the same sample vector.

/// Full summary distribution recorded in every Soliton benchmark claim.
/// A summary average alone is never permitted without its distribution (ADR-019).
#[derive(Debug, Clone, PartialEq)]
pub struct Distribution {
    pub samples: usize,
    pub min: f64,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub max: f64,
    pub mean: f64,
    pub unit: String,
}

impl Distribution {
    /// Compute a full quantile distribution from non-empty finite samples.
    pub fn from_samples(samples: &[f64], unit: impl Into<String>) -> Result<Self, String> {
        if samples.is_empty() {
            return Err("cannot compute distribution from empty sample slice".into());
        }
        for (idx, &v) in samples.iter().enumerate() {
            if !v.is_finite() {
                return Err(format!("non-finite sample at index {idx}: {v}"));
            }
        }

        let mut sorted = samples.to_vec();
        sorted.sort_by(f64::total_cmp);

        let sum: f64 = sorted.iter().copied().sum();
        let mean = sum / (sorted.len() as f64);

        Ok(Self {
            samples: sorted.len(),
            min: sorted[0],
            p50: percentile_sorted(&sorted, 50.0),
            p95: percentile_sorted(&sorted, 95.0),
            p99: percentile_sorted(&sorted, 99.0),
            max: sorted[sorted.len() - 1],
            mean,
            unit: unit.into(),
        })
    }

    /// Zeroed placeholder used only for claims explicitly marked `not_run`.
    pub fn zero(unit: impl Into<String>) -> Self {
        Self {
            samples: 0,
            min: 0.0,
            p50: 0.0,
            p95: 0.0,
            p99: 0.0,
            max: 0.0,
            mean: 0.0,
            unit: unit.into(),
        }
    }
}

/// Linearly interpolated percentile `p` in `[0.0, 100.0]` on a non-empty sorted slice.
pub fn percentile_sorted(sorted: &[f64], p: f64) -> f64 {
    debug_assert!(!sorted.is_empty());
    let clamped = p.clamp(0.0, 100.0);
    if sorted.len() == 1 {
        return sorted[0];
    }
    let rank = (clamped / 100.0) * ((sorted.len() - 1) as f64);
    let lo = rank.floor() as usize;
    let hi = rank.ceil() as usize;
    let frac = rank - (lo as f64);
    sorted[lo] + frac * (sorted[hi] - sorted[lo])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_eq(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn computes_exact_quantiles_for_linear_sequence() {
        let data: Vec<f64> = (1..=101).map(f64::from).collect();
        let dist = Distribution::from_samples(&data, "ns").expect("valid samples");
        assert_eq!(dist.samples, 101);
        assert!(approx_eq(dist.min, 1.0));
        assert!(approx_eq(dist.p50, 51.0));
        assert!(approx_eq(dist.p95, 96.0));
        assert!(approx_eq(dist.p99, 100.0));
        assert!(approx_eq(dist.max, 101.0));
        assert!(approx_eq(dist.mean, 51.0));
        assert_eq!(dist.unit, "ns");
    }

    #[test]
    fn computes_interpolated_quantiles_on_unsorted_input() {
        let data = [40.0, 10.0, 30.0, 20.0];
        let dist = Distribution::from_samples(&data, "us").expect("valid samples");
        assert!(approx_eq(dist.min, 10.0));
        assert!(approx_eq(dist.p50, 25.0));
        assert!(approx_eq(dist.p95, 38.5));
        assert!(approx_eq(dist.p99, 39.7));
        assert!(approx_eq(dist.max, 40.0));
        assert!(approx_eq(dist.mean, 25.0));
    }

    #[test]
    fn handles_single_sample() {
        let dist = Distribution::from_samples(&[42.5], "ms").expect("single sample");
        assert_eq!(dist.samples, 1);
        assert!(approx_eq(dist.min, 42.5));
        assert!(approx_eq(dist.p50, 42.5));
        assert!(approx_eq(dist.p95, 42.5));
        assert!(approx_eq(dist.p99, 42.5));
        assert!(approx_eq(dist.max, 42.5));
        assert!(approx_eq(dist.mean, 42.5));
    }

    #[test]
    fn rejects_empty_and_non_finite_samples() {
        assert!(Distribution::from_samples(&[], "ns").is_err());
        assert!(Distribution::from_samples(&[1.0, f64::NAN, 3.0], "ns").is_err());
        assert!(Distribution::from_samples(&[1.0, f64::INFINITY], "ns").is_err());
    }
}
