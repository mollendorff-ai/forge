//! Bootstrap Resampling Configuration
//!
//! Handles parsing and validation of bootstrap configuration.

use serde::{Deserialize, Serialize};

/// Statistic to compute from bootstrap samples
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BootstrapStatistic {
    /// Sample mean
    #[default]
    Mean,
    /// Sample median
    Median,
    /// Sample standard deviation
    Std,
    /// Sample variance
    Var,
    /// Specific percentile (requires additional parameter)
    Percentile,
    /// Sample minimum
    Min,
    /// Sample maximum
    Max,
}

/// How confidence intervals are built from the bootstrap distribution
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BootstrapMethod {
    /// Percentiles of the bootstrap distribution
    #[default]
    Percentile,
    /// Basic (reverse percentile) interval: `2 * estimate - upper percentile`, `2 * estimate - lower percentile`
    Basic,
    /// Bias-corrected and accelerated interval
    Bca,
}

/// Configuration for bootstrap resampling
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BootstrapConfig {
    /// Number of bootstrap iterations
    #[serde(default = "default_iterations")]
    pub iterations: usize,
    /// Confidence levels for intervals (e.g., 0.90, 0.95, 0.99)
    #[serde(default = "default_confidence_levels")]
    pub confidence_levels: Vec<f64>,
    /// Random seed for reproducibility
    pub seed: Option<u64>,
    /// Historical data to resample from
    #[serde(default)]
    pub data: Vec<f64>,
    /// Statistic to compute
    #[serde(default)]
    pub statistic: BootstrapStatistic,
    /// Percentile value, 0 to 100: needed with the `Percentile` statistic,
    /// and not used with another
    #[serde(default)]
    pub percentile_value: Option<f64>,
    /// Interval method: `percentile` (default), `basic` or `bca`
    #[serde(default)]
    pub method: BootstrapMethod,
}

const fn default_iterations() -> usize {
    10000
}

fn default_confidence_levels() -> Vec<f64> {
    vec![0.90, 0.95, 0.99]
}

impl Default for BootstrapConfig {
    fn default() -> Self {
        Self {
            iterations: 10000,
            confidence_levels: vec![0.90, 0.95, 0.99],
            seed: None,
            data: Vec::new(),
            statistic: BootstrapStatistic::Mean,
            percentile_value: None,
            method: BootstrapMethod::Percentile,
        }
    }
}

impl BootstrapConfig {
    /// Create a new configuration
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the data
    #[must_use]
    pub fn with_data(mut self, data: Vec<f64>) -> Self {
        self.data = data;
        self
    }

    /// Set the number of iterations
    #[must_use]
    pub const fn with_iterations(mut self, iterations: usize) -> Self {
        self.iterations = iterations;
        self
    }

    /// Set confidence levels
    #[must_use]
    pub fn with_confidence_levels(mut self, levels: Vec<f64>) -> Self {
        self.confidence_levels = levels;
        self
    }

    /// Set the seed
    #[must_use]
    pub const fn with_seed(mut self, seed: u64) -> Self {
        self.seed = Some(seed);
        self
    }

    /// Set the interval method
    #[must_use]
    pub const fn with_method(mut self, method: BootstrapMethod) -> Self {
        self.method = method;
        self
    }

    /// Set the statistic
    #[must_use]
    pub const fn with_statistic(mut self, stat: BootstrapStatistic) -> Self {
        self.statistic = stat;
        self
    }

    /// Set percentile value
    #[must_use]
    pub const fn with_percentile(mut self, percentile: f64) -> Self {
        self.statistic = BootstrapStatistic::Percentile;
        self.percentile_value = Some(percentile);
        self
    }

    /// Validate configuration
    ///
    /// # Errors
    ///
    /// Returns an error if data is empty or has fewer than 2 observations,
    /// iterations is zero, confidence levels are missing or out of range,
    /// or percentile value is missing or out of range with the `Percentile`
    /// statistic, or given with another statistic.
    pub fn validate(&self) -> Result<(), String> {
        if self.data.is_empty() {
            return Err("Data cannot be empty".to_string());
        }

        if self.data.len() < 2 {
            return Err("Data must have at least 2 observations".to_string());
        }

        if self.iterations == 0 {
            return Err("Iterations must be positive".to_string());
        }

        if self.confidence_levels.is_empty() {
            return Err("At least one confidence level required".to_string());
        }

        for level in &self.confidence_levels {
            if *level <= 0.0 || *level >= 1.0 {
                return Err(format!("Confidence level {level} must be between 0 and 1"));
            }
        }

        match (self.statistic, self.percentile_value) {
            (BootstrapStatistic::Percentile, None) => {
                return Err(
                    "statistic: percentile needs a percentile_value, from 0 to 100".to_string(),
                );
            },
            (BootstrapStatistic::Percentile, Some(p)) if !(0.0..=100.0).contains(&p) => {
                return Err(format!("Percentile {p} must be between 0 and 100"));
            },
            (BootstrapStatistic::Percentile, Some(_)) | (_, None) => {},
            (statistic, Some(_)) => {
                return Err(format!(
                    "percentile_value is only used with statistic: percentile, not {}",
                    format!("{statistic:?}").to_lowercase()
                ));
            },
        }

        Ok(())
    }
}

#[cfg(test)]
mod config_tests {
    use super::*;

    #[test]
    fn test_config_validation() {
        let config = BootstrapConfig::new()
            .with_data(vec![1.0, 2.0, 3.0, 4.0, 5.0])
            .with_iterations(1000);

        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_empty_data_rejected() {
        let config = BootstrapConfig::new();
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_single_observation_rejected() {
        let config = BootstrapConfig::new().with_data(vec![1.0]);
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_invalid_confidence_rejected() {
        let config = BootstrapConfig::new()
            .with_data(vec![1.0, 2.0, 3.0])
            .with_confidence_levels(vec![1.5]); // Invalid

        assert!(config.validate().is_err());
    }

    /// No level at all is refused, with the reason.
    #[test]
    fn no_confidence_level_is_refused() {
        let config = BootstrapConfig::new()
            .with_data(vec![1.0, 2.0, 3.0])
            .with_confidence_levels(vec![]);
        assert_eq!(
            config.validate().unwrap_err(),
            "At least one confidence level required"
        );
    }

    #[test]
    fn test_invalid_percentile_rejected() {
        let config = BootstrapConfig::new()
            .with_data(vec![1.0, 2.0, 3.0])
            .with_percentile(150.0); // Invalid

        assert!(config.validate().is_err());
    }

    /// A percentile of 0 and one of 100 are the minimum and the maximum, and
    /// one that is not a number or lies outside them is refused
    /// (E-BOOTSTRAP-PERCENTILE-ENDS).
    #[test]
    fn the_ends_of_the_percentile_range_are_valid() {
        let config = BootstrapConfig::new().with_data(vec![1.0, 2.0, 3.0]);
        assert!(config.clone().with_percentile(0.0).validate().is_ok());
        assert!(config.clone().with_percentile(100.0).validate().is_ok());
        for bad in [-0.1, 100.1, f64::NAN] {
            assert!(config.clone().with_percentile(bad).validate().is_err());
        }
    }
}
