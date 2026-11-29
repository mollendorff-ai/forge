//! Common types for forge-e2e-r.
//!
//! Defines test specifications and results for R validation.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Analytics test specification.
#[derive(Debug, Clone, Deserialize)]
pub struct AnalyticsTestSpec {
    /// Test name (populated from `HashMap` key).
    #[serde(default)]
    pub name: String,
    /// Distribution type (for Monte Carlo).
    pub distribution: Option<String>,
    /// Parameters for the distribution/analysis.
    #[serde(default)]
    pub params: HashMap<String, f64>,
    /// Random seed for reproducibility.
    #[serde(default = "default_seed")]
    pub seed: u64,
    /// Number of iterations.
    #[serde(default = "default_iterations")]
    pub iterations: usize,
    /// R validator script to use.
    pub r_validator: Option<String>,
    /// Expected results from R.
    pub r_expected: Option<RExpected>,
    /// Tolerance levels.
    pub tolerance: Option<ToleranceSpec>,
    /// The whole test entry as written in the YAML file. Category runners
    /// (bootstrap, tornado, ...) read their own fields from here.
    #[serde(skip)]
    pub raw: yaml_serde::Value,
}

const fn default_seed() -> u64 {
    42
}

const fn default_iterations() -> usize {
    10_000
}

/// Expected values from R.
#[derive(Debug, Clone, Deserialize)]
pub struct RExpected {
    pub mean: Option<f64>,
    pub std: Option<f64>,
    #[serde(default)]
    pub percentiles: HashMap<String, f64>,
}

/// Tolerance specification from YAML.
#[derive(Debug, Clone, Deserialize)]
pub struct ToleranceSpec {
    pub mean: Option<f64>,
    pub std: Option<f64>,
    pub percentiles: Option<f64>,
}

/// Result of running a test.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum TestResult {
    /// Test passed.
    Pass { name: String, details: String },
    /// Test failed.
    Fail { name: String, reason: String },
    /// Test errored.
    Error { name: String, error: String },
    /// Test was skipped.
    Skip { name: String, reason: String },
}

impl TestResult {
    #[must_use]
    pub const fn is_pass(&self) -> bool {
        matches!(self, Self::Pass { .. })
    }

    #[must_use]
    pub const fn is_fail(&self) -> bool {
        matches!(self, Self::Fail { .. })
    }

    /// Returns `true` if the test could not be run (missing R package,
    /// Forge crash, unparseable output). An error is not a pass.
    #[must_use]
    pub const fn is_error(&self) -> bool {
        matches!(self, Self::Error { .. })
    }

    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Pass { name, .. }
            | Self::Fail { name, .. }
            | Self::Error { name, .. }
            | Self::Skip { name, .. } => name,
        }
    }
}

/// Analytics test file structure.
#[derive(Debug, Deserialize)]
pub struct AnalyticsTestFile {
    /// R validator for this file.
    #[serde(rename = "_r_validator")]
    pub r_validator: Option<String>,

    /// Tests in this file.
    #[serde(default)]
    pub tests: HashMap<String, AnalyticsTestSpec>,
}

/// Loads analytics test specs from a YAML file.
///
/// # Errors
///
/// Returns an error if the YAML content cannot be parsed.
pub fn load_analytics_tests(content: &str) -> anyhow::Result<Vec<AnalyticsTestSpec>> {
    let document: yaml_serde::Value = yaml_serde::from_str(content)?;
    let file: AnalyticsTestFile = yaml_serde::from_value(document.clone())?;
    let mut tests = Vec::new();

    for (name, mut spec) in file.tests {
        spec.raw = document
            .get("tests")
            .and_then(|t| t.get(name.as_str()))
            .cloned()
            .unwrap_or(yaml_serde::Value::Null);
        spec.name = name;
        if spec.r_validator.is_none() {
            spec.r_validator.clone_from(&file.r_validator);
        }
        tests.push(spec);
    }

    Ok(tests)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_analytics_test() {
        let yaml = r#"
_r_validator: "monte_carlo_validator.R"
tests:
  test_normal:
    distribution: normal
    params:
      mean: 100
      sd: 15
    seed: 42
    iterations: 10000
"#;
        let tests = load_analytics_tests(yaml).unwrap();
        assert_eq!(tests.len(), 1);
        assert_eq!(tests[0].distribution, Some("normal".to_string()));
    }

    #[test]
    fn a_spec_has_its_name_defaults_and_the_text_it_was_read_from() {
        let yaml = r#"
_r_validator: "file_validator.R"
tests:
  plain:
    distribution: normal
  own:
    r_validator: "own_validator.R"
    seed: 7
    iterations: 50
    params: {mean: 1.5}
    r_expected:
      mean: 1.5
      std: 2
      percentiles: {p5: -1.0}
    tolerance: {mean: 0.1, std: 0.2, percentiles: 0.3}
"#;
        let mut tests = load_analytics_tests(yaml).unwrap();
        tests.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(tests.len(), 2);
        let (own, plain) = (&tests[0], &tests[1]);
        assert_eq!(plain.name, "plain");
        assert_eq!(plain.r_validator.as_deref(), Some("file_validator.R"));
        assert_eq!((plain.seed, plain.iterations), (42, 10_000));
        assert!(plain.params.is_empty() && plain.r_expected.is_none() && plain.tolerance.is_none());
        assert_eq!(
            plain.raw.get("distribution").and_then(|d| d.as_str()),
            Some("normal")
        );
        assert_eq!(own.r_validator.as_deref(), Some("own_validator.R"));
        assert_eq!((own.seed, own.iterations), (7, 50));
        assert_eq!(own.params.get("mean"), Some(&1.5));
        let expected = own.r_expected.as_ref().unwrap();
        assert_eq!((expected.mean, expected.std), (Some(1.5), Some(2.0)));
        assert_eq!(expected.percentiles.get("p5"), Some(&-1.0));
        let tolerance = own.tolerance.as_ref().unwrap();
        assert_eq!(
            (tolerance.mean, tolerance.std, tolerance.percentiles),
            (Some(0.1), Some(0.2), Some(0.3))
        );
    }

    #[test]
    fn a_file_that_is_not_a_list_of_tests_is_an_error() {
        assert!(load_analytics_tests("tests: [1, 2]").is_err());
        assert!(load_analytics_tests("tests: {a: {seed: x}}").is_err());
        assert!(load_analytics_tests("a: [").is_err());
        assert!(load_analytics_tests("a: 1").unwrap().is_empty());
    }

    #[test]
    fn each_result_says_what_it_is_and_whose_it_is() {
        let results = [
            TestResult::Pass {
                name: "p".to_string(),
                details: "d".to_string(),
            },
            TestResult::Fail {
                name: "f".to_string(),
                reason: "r".to_string(),
            },
            TestResult::Error {
                name: "e".to_string(),
                error: "x".to_string(),
            },
            TestResult::Skip {
                name: "s".to_string(),
                reason: "r".to_string(),
            },
        ];
        let kinds: Vec<(bool, bool, bool)> = results
            .iter()
            .map(|r| (r.is_pass(), r.is_fail(), r.is_error()))
            .collect();
        assert_eq!(
            kinds,
            [
                (true, false, false),
                (false, true, false),
                (false, false, true),
                (false, false, false)
            ]
        );
        let names: Vec<&str> = results.iter().map(TestResult::name).collect();
        assert_eq!(names, ["p", "f", "e", "s"]);
        assert_eq!(
            serde_json::to_value(&results[3]).unwrap(),
            serde_json::json!({"status": "skip", "name": "s", "reason": "r"})
        );
    }
}
