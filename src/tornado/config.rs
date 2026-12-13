//! Tornado Diagram Configuration
//!
//! Handles parsing and validation of sensitivity analysis definitions.

use serde::{Deserialize, Serialize};

/// Configuration for an input variable range
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputRange {
    /// Variable name
    pub name: String,
    /// Low value for sensitivity
    pub low: f64,
    /// High value for sensitivity
    pub high: f64,
    /// Base value (optional, uses model default if not specified)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<f64>,
}

impl InputRange {
    /// Create a new input range
    #[must_use]
    pub fn new(name: &str, low: f64, high: f64) -> Self {
        Self {
            name: name.to_string(),
            low,
            high,
            base: None,
        }
    }

    /// Set the base value
    #[must_use]
    pub const fn with_base(mut self, base: f64) -> Self {
        self.base = Some(base);
        self
    }

    /// Validate the range
    ///
    /// # Errors
    ///
    /// Returns an error if low >= high or base is outside the range.
    pub fn validate(&self) -> Result<(), String> {
        if self.low >= self.high {
            return Err(format!(
                "Input '{}': low ({}) must be less than high ({})",
                self.name, self.low, self.high
            ));
        }
        if let Some(base) = self.base {
            if base < self.low || base > self.high {
                return Err(format!(
                    "Input '{}': base ({}) must be between low ({}) and high ({})",
                    self.name, base, self.low, self.high
                ));
            }
        }
        Ok(())
    }

    /// Get the base value, defaulting to midpoint if not specified
    #[must_use]
    pub fn base_value(&self) -> f64 {
        self.base
            .unwrap_or_else(|| f64::midpoint(self.low, self.high))
    }
}

/// Configuration for tornado diagram
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TornadoConfig {
    /// Output variable to analyze
    pub output: String,
    /// Input variables with ranges
    #[serde(default)]
    pub inputs: Vec<InputRange>,
    /// Points calculated for each input: 2, its low and its high, the only
    /// number accepted (E-UNUSED-ANALYSIS-KEYS)
    #[serde(default = "default_steps")]
    pub steps: usize,
}

const fn default_steps() -> usize {
    2
}

impl TornadoConfig {
    /// Create a new configuration
    #[must_use]
    pub fn new(output: &str) -> Self {
        Self {
            output: output.to_string(),
            inputs: Vec::new(),
            steps: 2,
        }
    }

    /// Add an input variable
    #[must_use]
    pub fn with_input(mut self, input: InputRange) -> Self {
        self.inputs.push(input);
        self
    }

    /// Set the number of steps
    #[must_use]
    pub const fn with_steps(mut self, steps: usize) -> Self {
        self.steps = steps;
        self
    }

    /// Validate the configuration
    ///
    /// # Errors
    ///
    /// Returns an error if no output or inputs are specified, or steps is not 2.
    pub fn validate(&self) -> Result<(), String> {
        if self.output.is_empty() {
            return Err("Output variable must be specified".to_string());
        }

        if self.inputs.is_empty() {
            return Err("At least one input variable must be specified".to_string());
        }

        if self.steps != 2 {
            return Err(format!(
                "steps: {} is not used: a tornado calculates each input at its low and its \
                 high only, so steps is 2 or left out. To see the output at points between \
                 them, use forge sensitivity --vary <input> --range <low>,<high>,<step>",
                self.steps
            ));
        }

        for input in &self.inputs {
            input.validate()?;
        }

        Ok(())
    }
}

#[cfg(test)]
// Financial math: exact float comparison validated against Excel/Gnumeric/R
mod config_tests {
    use super::*;

    #[test]
    fn test_config_validation() {
        let config = TornadoConfig::new("npv")
            .with_input(InputRange::new("revenue_growth", 0.02, 0.08))
            .with_input(InputRange::new("discount_rate", 0.08, 0.12));

        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_empty_output_rejected() {
        let config = TornadoConfig::new("").with_input(InputRange::new("x", 0.0, 1.0));

        assert!(config.validate().is_err());
    }

    #[test]
    fn test_no_inputs_rejected() {
        let config = TornadoConfig::new("output");
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_invalid_range_rejected() {
        let config = TornadoConfig::new("output").with_input(InputRange::new("x", 1.0, 0.0)); // Low > high

        assert!(config.validate().is_err());
    }

    #[test]
    fn test_base_value() {
        let input = InputRange::new("x", 0.0, 10.0);
        assert_exact!(input.base_value(), 5.0);

        let input_with_base = InputRange::new("x", 0.0, 10.0).with_base(3.0);
        assert_exact!(input_with_base.base_value(), 3.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A base outside the range, and too few steps, are refused with the
    /// numbers given; `with_steps` sets them.
    #[test]
    fn a_base_outside_its_range_and_too_few_steps_are_refused() {
        let mut input = InputRange::new("x", 1.0, 3.0);
        input.base = Some(5.0);
        assert_eq!(
            input.validate().unwrap_err(),
            "Input 'x': base (5) must be between low (1) and high (3)"
        );
        input.base = Some(0.5);
        assert_eq!(
            input.validate().unwrap_err(),
            "Input 'x': base (0.5) must be between low (1) and high (3)"
        );
        let config = TornadoConfig::new("y")
            .with_input(InputRange::new("x", 1.0, 3.0))
            .with_steps(1);
        assert_eq!(config.steps, 1);
        assert!(config
            .validate()
            .unwrap_err()
            .starts_with("steps: 1 is not used"));
    }

    /// E-UNUSED-ANALYSIS-KEYS: a tornado calculates each input at its low and
    /// its high only, and `steps` was checked and then not read (steps:
    /// 100000000 answered at once). Only 2, what the tornado does, is accepted
    #[test]
    fn steps_other_than_two_are_refused_as_they_do_nothing() {
        let read = |steps: &str| {
            yaml_serde::from_str::<TornadoConfig>(&format!(
                "output: y\ninputs: [{{name: x, low: 1, high: 3}}]\n{steps}"
            ))
            .map_err(|e| e.to_string())
            .and_then(|config| config.validate())
        };
        assert_eq!(read(""), Ok(()));
        assert_eq!(read("steps: 2\n"), Ok(()));
        // A count that is no count is refused when read
        assert!(read("steps: -1\n").is_err());
        for steps in [0, 1, 3, 5, 10, 100_000_000] {
            let message = read(&format!("steps: {steps}\n")).unwrap_err();
            assert!(
                message.starts_with(&format!("steps: {steps} is not used"))
                    && message.contains("forge sensitivity"),
                "{message}"
            );
        }
    }
}
