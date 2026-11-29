//! Statistical comparison utilities.
//!
//! Provides the tolerances and the comparison the Monte Carlo runner uses.

/// Tolerance levels for the Monte Carlo statistics.
#[derive(Debug, Clone)]
pub struct Tolerance {
    /// Tolerance for mean comparison (fraction, e.g., 0.01 = 1%).
    pub mean: f64,
    /// Tolerance for standard deviation comparison.
    pub std: f64,
    /// Tolerance for percentile comparison.
    pub percentiles: f64,
}

impl Default for Tolerance {
    fn default() -> Self {
        Self {
            mean: 0.01,
            std: 0.05,
            percentiles: 0.02,
        }
    }
}

/// Checks if actual value is within tolerance of expected value.
///
/// The tolerance is relative, except around zero, where it is absolute.
#[inline]
#[must_use]
pub fn within_tolerance(actual: f64, expected: f64, tolerance: f64) -> bool {
    if expected.abs() < f64::EPSILON {
        actual.abs() <= tolerance
    } else {
        let relative_diff = (actual - expected).abs() / expected.abs();
        relative_diff <= tolerance
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_within_a_relative_tolerance_of_the_expected_one() {
        assert!(within_tolerance(100.5, 100.0, 0.01));
        assert!(within_tolerance(-99.5, -100.0, 0.01));
        assert!(!within_tolerance(102.0, 100.0, 0.01));
        assert!(!within_tolerance(-102.0, -100.0, 0.01));
    }

    #[test]
    fn around_zero_the_tolerance_is_absolute() {
        assert!(within_tolerance(0.005, 0.0, 0.01));
        assert!(within_tolerance(-0.005, 0.0, 0.01));
        assert!(!within_tolerance(0.02, 0.0, 0.01));
    }

    #[test]
    fn the_default_tolerances_are_one_five_and_two_percent() {
        let tolerance = Tolerance::default();
        assert_eq!(tolerance.mean.to_bits(), 0.01_f64.to_bits());
        assert_eq!(tolerance.std.to_bits(), 0.05_f64.to_bits());
        assert_eq!(tolerance.percentiles.to_bits(), 0.02_f64.to_bits());
    }
}
