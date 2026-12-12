//! The Monte Carlo specs: one input drawn at random by Forge, its statistics
//! compared with those of R's own draws of the same distribution.
//!
//! Forge and R use different generators, so the two only agree within
//! sampling error: the tolerances are the spec's, or 1% for the mean, 5% for
//! the standard deviation, and at least 10% (or half a standard deviation)
//! for the 5th, 50th and 95th percentiles.

use std::collections::HashMap;

use serde_json::Value as Json;

use crate::analytics::{forge_json_with, r_results, Env};
use crate::r_validator::RParams;
use crate::stats::{within_tolerance, Tolerance};
use crate::types::{AnalyticsTestSpec, TestResult};

/// The model that `forge simulate` runs: one scalar of `formula`, drawn
/// `iterations` times from `seed`.
fn monte_carlo_model(iterations: usize, seed: u64, formula: &str) -> String {
    format!(
        r#"_forge_version: "5.0.0"
monte_carlo:
  enabled: true
  iterations: {iterations}
  sampling: monte_carlo
  seed: {seed}
  outputs:
    - variable: test_output
      percentiles: [5, 10, 25, 50, 75, 90, 95]
scalars:
  test_output:
    value: null
    formula: "{formula}"
"#
    )
}

/// Statistics of a distribution's draws, from Forge or from R.
#[derive(Debug, PartialEq)]
struct Stats {
    mean: f64,
    std: f64,
    percentiles: HashMap<String, f64>,
}

/// The numbers of a JSON object, by key
fn numbers(object: Option<&Json>) -> impl Iterator<Item = (&String, f64)> {
    object
        .and_then(Json::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(key, value)| value.as_f64().map(|number| (key, number)))
}

/// Builds the `MC.` formula for a distribution and its parameters.
fn build_mc_formula(distribution: &str, params: &HashMap<String, f64>) -> Result<String, String> {
    let param = |name: &str| {
        params
            .get(name)
            .copied()
            .ok_or_else(|| format!("Missing '{name}' param"))
    };
    match distribution.to_lowercase().as_str() {
        "normal" => Ok(format!("=MC.Normal({}, {})", param("mean")?, param("sd")?)),
        "uniform" => Ok(format!("=MC.Uniform({}, {})", param("min")?, param("max")?)),
        "lognormal" => {
            // R takes the log-scale parameters, Forge the mean and standard
            // deviation of the lognormal itself:
            //   mean = exp(meanlog + sdlog^2 / 2)
            //   stdev = sqrt((exp(sdlog^2) - 1) * exp(2 meanlog + sdlog^2))
            let (meanlog, sdlog) = (param("meanlog")?, param("sdlog")?);
            let mean = (meanlog + sdlog * sdlog / 2.0).exp();
            let variance = (sdlog * sdlog).exp_m1() * sdlog.mul_add(sdlog, 2.0 * meanlog).exp();
            Ok(format!("=MC.Lognormal({mean}, {})", variance.sqrt()))
        },
        "triangular" => Ok(format!(
            "=MC.Triangular({}, {}, {})",
            param("min")?,
            param("mode")?,
            param("max")?
        )),
        // Forge's MC.PERT takes no shape: it uses 4
        "pert" => Ok(format!(
            "=MC.PERT({}, {}, {})",
            param("min")?,
            param("mode")?,
            param("max")?
        )),
        // R takes the rate, Forge the mean, its inverse (ADR-091)
        "exponential" => Ok(format!("=MC.Exponential({})", 1.0 / param("rate")?)),
        other => Err(format!("Unsupported distribution: {other}")),
    }
}

/// The statistics of `test_output` in the JSON that `forge simulate` wrote.
fn forge_stats(json: &Json) -> Result<Stats, String> {
    let output = json
        .pointer("/monte_carlo_results/outputs/test_output")
        .ok_or("Forge's output has no monte_carlo_results.outputs.test_output")?;
    let number = |key: &str| {
        output
            .get(key)
            .and_then(Json::as_f64)
            .ok_or_else(|| format!("Forge's test_output has no {key}"))
    };
    Ok(Stats {
        mean: number("mean")?,
        std: number("std_dev")?,
        // Forge names a percentile p5, p50, ...; R's validator, 5, 50, ...
        percentiles: numbers(output.get("percentiles"))
            .map(|(key, value)| (key.trim_start_matches('p').to_string(), value))
            .collect(),
    })
}

/// The statistics in R's results: `mean`, `std` (or `sd`) and `percentiles`.
fn r_stats(results: &Json) -> Option<Stats> {
    Some(Stats {
        mean: results.get("mean").and_then(Json::as_f64)?,
        std: results
            .get("std")
            .or_else(|| results.get("sd"))
            .and_then(Json::as_f64)?,
        percentiles: numbers(results.get("percentiles"))
            .map(|(key, value)| (key.clone(), value))
            .collect(),
    })
}

/// Compares Forge's statistics with R's, as a pass or a failure.
fn compare(name: &str, forge: &Stats, r: &Stats, tolerance: &Tolerance) -> TestResult {
    let fail = |reason: String| TestResult::Fail {
        name: name.to_string(),
        reason,
    };
    let mismatch = |what: &str, forge: f64, r: f64, tolerance: f64| {
        let diff_pct = (forge - r).abs() / r.abs() * 100.0;
        fail(format!(
            "{what} mismatch: forge={forge:.4}, R={r:.4} (diff={diff_pct:.2}%, tol={:.1}%)",
            tolerance * 100.0
        ))
    };
    if !within_tolerance(forge.mean, r.mean, tolerance.mean) {
        return mismatch("Mean", forge.mean, r.mean, tolerance.mean);
    }
    if !within_tolerance(forge.std, r.std, tolerance.std) {
        return mismatch("Std", forge.std, r.std, tolerance.std);
    }

    // The 5th, 50th and 95th percentiles. Different generators give
    // different streams from the same seed, and a percentile varies more
    // than the mean and the standard deviation do, so a percentile passes
    // within 10% (or the tolerance, if larger) or within half a standard
    // deviation of R's.
    let allowed = tolerance.percentiles.max(0.10);
    let absolute = r.std * 0.5;
    for percentile in ["5", "50", "95"] {
        let (Some(&f), Some(&r_value)) = (
            forge.percentiles.get(percentile),
            r.percentiles.get(percentile),
        ) else {
            continue;
        };
        let abs_diff = (f - r_value).abs();
        let rel_diff = if r_value.abs() > f64::EPSILON {
            abs_diff / r_value.abs()
        } else {
            abs_diff
        };
        if rel_diff > allowed && abs_diff > absolute {
            return fail(format!(
                "P{percentile} mismatch: forge={f:.4}, R={r_value:.4} (diff={:.2}%, tol={:.1}%)",
                rel_diff * 100.0,
                allowed * 100.0
            ));
        }
    }

    TestResult::Pass {
        name: name.to_string(),
        details: format!(
            "mean={:.2} std={:.2} (within tolerance)",
            forge.mean, forge.std
        ),
    }
}

/// Runs a Monte Carlo spec: Forge simulates the distribution, R draws it
/// again, and the two are compared.
#[must_use]
pub fn run(spec: &AnalyticsTestSpec, env: &Env) -> TestResult {
    let error = |error: String| TestResult::Error {
        name: spec.name.clone(),
        error,
    };
    let skip = |reason: String| TestResult::Skip {
        name: spec.name.clone(),
        reason,
    };
    let Some(distribution) = &spec.distribution else {
        return skip("No distribution specified (not a Monte Carlo test)".to_string());
    };
    let formula = match build_mc_formula(distribution, &spec.params) {
        Ok(formula) => formula,
        Err(e) => return skip(format!("Cannot build formula: {e}")),
    };

    let model = monte_carlo_model(spec.iterations, spec.seed, &formula);
    let seed = ["--seed".to_string(), spec.seed.to_string()];
    let forge = match forge_json_with(env, "simulate", &model, &seed).and_then(|j| forge_stats(&j))
    {
        Ok(stats) => stats,
        Err(e) => return error(format!("Forge failed: {e}")),
    };

    let params = RParams {
        distribution: Some(distribution.clone()),
        params: spec.params.clone(),
        seed: spec.seed,
        iterations: spec.iterations,
    };
    let validator = spec
        .r_validator
        .as_deref()
        .unwrap_or("monte_carlo_validator.R");
    let r = match r_results(env, validator, &params.to_json()) {
        Ok(results) => match r_stats(&results) {
            Some(stats) => stats,
            None => return error("Failed to parse R statistics".to_string()),
        },
        Err(e) => return error(e),
    };

    let tolerance = spec
        .tolerance
        .as_ref()
        .map_or_else(Tolerance::default, |t| {
            let default = Tolerance::default();
            Tolerance {
                mean: t.mean.unwrap_or(default.mean),
                std: t.std.unwrap_or(default.std),
                percentiles: t.percentiles.unwrap_or(default.percentiles),
            }
        });
    compare(&spec.name, &forge, &r, &tolerance)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::r_validator::RConfig;
    use crate::testing::{script, serial};
    use crate::types::load_analytics_tests;
    use std::path::{Path, PathBuf};

    fn params(pairs: &[(&str, f64)]) -> HashMap<String, f64> {
        pairs.iter().map(|(k, v)| ((*k).to_string(), *v)).collect()
    }

    fn stats(mean: f64, std: f64, percentiles: &[(&str, f64)]) -> Stats {
        Stats {
            mean,
            std,
            percentiles: params(percentiles),
        }
    }

    #[test]
    fn the_monte_carlo_model_names_its_draws_seed_and_formula() {
        let model = monte_carlo_model(2000, 7, "=MC.Normal(10, 2)");
        assert!(model.starts_with("_forge_version: \"5.0.0\"\nmonte_carlo:\n  enabled: true\n"));
        assert!(model.contains("  iterations: 2000\n  sampling: monte_carlo\n  seed: 7\n"));
        assert!(model.ends_with("    formula: \"=MC.Normal(10, 2)\"\n"));
    }

    #[test]
    fn each_distribution_is_its_mc_formula() {
        let formula = |name: &str, pairs: &[(&str, f64)]| build_mc_formula(name, &params(pairs));
        let ok = |text: &str| Ok(text.to_string());
        assert_eq!(
            formula("normal", &[("mean", 10.0), ("sd", 2.5)]),
            ok("=MC.Normal(10, 2.5)")
        );
        assert_eq!(
            formula("Uniform", &[("min", -1.0), ("max", 4.0)]),
            ok("=MC.Uniform(-1, 4)")
        );
        assert_eq!(
            formula("triangular", &[("min", 1.0), ("mode", 2.0), ("max", 6.0)]),
            ok("=MC.Triangular(1, 2, 6)")
        );
        assert_eq!(
            formula("PERT", &[("min", 1.0), ("mode", 2.0), ("max", 6.0)]),
            ok("=MC.PERT(1, 2, 6)")
        );
        // R's log-scale parameters, as the mean and standard deviation Forge takes
        assert_eq!(
            formula("lognormal", &[("meanlog", 0.0), ("sdlog", 1.0)]),
            ok("=MC.Lognormal(1.6487212707001282, 2.1611974158950877)")
        );
        assert_eq!(
            formula("lognormal", &[("meanlog", 0.0), ("sdlog", 0.0)]),
            ok("=MC.Lognormal(1, 0)")
        );
        // The specs' rates 0.1 and 0.5 are means of 1/0.1 = 10 and 1/0.5 = 2
        assert_eq!(
            formula("exponential", &[("rate", 0.1)]),
            ok("=MC.Exponential(10)")
        );
        assert_eq!(
            formula("exponential", &[("rate", 0.5)]),
            ok("=MC.Exponential(2)")
        );
    }

    #[test]
    fn a_distribution_that_forge_lacks_or_a_missing_parameter_is_said() {
        let formula = |name: &str, pairs: &[(&str, f64)]| build_mc_formula(name, &params(pairs));
        let err = |text: &str| Err(text.to_string());
        assert_eq!(
            formula("weibull", &[]),
            err("Unsupported distribution: weibull")
        );
        // Each parameter, left out in turn, is named
        for (name, all) in [
            ("normal", &["mean", "sd"][..]),
            ("uniform", &["min", "max"][..]),
            ("lognormal", &["meanlog", "sdlog"][..]),
            ("triangular", &["min", "mode", "max"][..]),
            ("pert", &["min", "mode", "max"][..]),
            ("exponential", &["rate"][..]),
        ] {
            for left_out in all {
                let given: Vec<(&str, f64)> = all
                    .iter()
                    .filter(|p| *p != left_out)
                    .map(|p| (*p, 1.0))
                    .collect();
                assert_eq!(
                    formula(name, &given),
                    Err(format!("Missing '{left_out}' param")),
                    "{name} without {left_out}"
                );
            }
        }
    }

    #[test]
    fn forges_statistics_are_read_from_its_simulation() {
        let json = serde_json::json!({"monte_carlo_results": {"outputs": {"test_output": {
            "mean": 10.0, "std_dev": 2.0,
            "percentiles": {"p5": 6.5, "p50": 10.0, "other": "not a number"},
        }}}});
        assert_eq!(
            forge_stats(&json),
            Ok(stats(10.0, 2.0, &[("5", 6.5), ("50", 10.0)]))
        );
        let bare = serde_json::json!({"monte_carlo_results": {"outputs": {"test_output": {
            "mean": 1.0, "std_dev": 0.5}}}});
        assert_eq!(forge_stats(&bare), Ok(stats(1.0, 0.5, &[])));
    }

    #[test]
    fn a_simulation_without_the_statistics_is_said() {
        let output = |inner: &str| {
            serde_json::from_str::<Json>(&format!(
                r#"{{"monte_carlo_results": {{"outputs": {{"test_output": {inner}}}}}}}"#
            ))
            .unwrap()
        };
        assert_eq!(
            forge_stats(&serde_json::json!({})),
            Err("Forge's output has no monte_carlo_results.outputs.test_output".to_string())
        );
        assert_eq!(
            forge_stats(&output(r#"{"std_dev": 1}"#)),
            Err("Forge's test_output has no mean".to_string())
        );
        assert_eq!(
            forge_stats(&output(r#"{"mean": 1}"#)),
            Err("Forge's test_output has no std_dev".to_string())
        );
    }

    #[test]
    fn rs_statistics_are_read_with_std_or_sd() {
        let long = serde_json::json!({"mean": 3.0, "std": 1.0, "percentiles": {"5": 1.0}});
        assert_eq!(r_stats(&long), Some(stats(3.0, 1.0, &[("5", 1.0)])));
        let short = serde_json::json!({"mean": 3.0, "sd": 1.5});
        assert_eq!(r_stats(&short), Some(stats(3.0, 1.5, &[])));
        assert_eq!(r_stats(&serde_json::json!({"std": 1.0})), None);
        assert_eq!(r_stats(&serde_json::json!({"mean": 1.0})), None);
        assert_eq!(r_stats(&Json::Null), None);
    }

    fn compared(forge: &Stats, r: &Stats) -> TestResult {
        compare("t", forge, r, &Tolerance::default())
    }

    fn reason(result: &TestResult) -> Option<&str> {
        if let TestResult::Fail { reason, .. } = result {
            Some(reason)
        } else {
            None
        }
    }

    /// The message of an error result
    fn error_of(result: Option<TestResult>) -> Option<String> {
        if let Some(TestResult::Error { error, .. }) = result {
            Some(error)
        } else {
            None
        }
    }

    #[test]
    fn statistics_within_the_tolerances_pass() {
        let r = stats(100.0, 10.0, &[("5", 83.0), ("50", 100.0), ("95", 117.0)]);
        let forge = stats(100.5, 10.2, &[("5", 82.0), ("50", 101.0), ("95", 118.0)]);
        assert_eq!(
            compared(&forge, &r),
            TestResult::Pass {
                name: "t".to_string(),
                details: "mean=100.50 std=10.20 (within tolerance)".to_string()
            }
        );
        assert_eq!(reason(&compared(&forge, &r)), None);
        assert_eq!(error_of(Some(compared(&forge, &r))), None);
    }

    #[test]
    fn a_mean_or_a_standard_deviation_out_of_tolerance_fails() {
        let r = stats(100.0, 10.0, &[]);
        assert_eq!(
            reason(&compared(&stats(103.0, 10.0, &[]), &r)),
            Some("Mean mismatch: forge=103.0000, R=100.0000 (diff=3.00%, tol=1.0%)")
        );
        assert_eq!(
            reason(&compared(&stats(100.0, 12.0, &[]), &r)),
            Some("Std mismatch: forge=12.0000, R=10.0000 (diff=20.00%, tol=5.0%)")
        );
    }

    #[test]
    fn a_percentile_fails_only_beyond_ten_percent_and_half_a_standard_deviation() {
        let r = stats(100.0, 10.0, &[("5", 80.0), ("50", 100.0), ("95", 120.0)]);
        // 15 away is 12.5%, and more than half of 10
        let far = stats(100.0, 10.0, &[("95", 135.0)]);
        assert_eq!(
            reason(&compared(&far, &r)),
            Some("P95 mismatch: forge=135.0000, R=120.0000 (diff=12.50%, tol=10.0%)")
        );
        // 40% away, but less than half a standard deviation
        let small = stats(1.0, 10.0, &[("5", 1.4)]);
        let near_zero = stats(1.0, 10.0, &[("5", 1.0)]);
        assert!(compared(&small, &near_zero).is_pass());
        // The tolerance of the spec, when it is more than 10%
        let loose = Tolerance {
            percentiles: 0.3,
            ..Tolerance::default()
        };
        assert!(compare("t", &far, &r, &loose).is_pass());
    }

    #[test]
    fn a_percentile_only_one_side_has_is_not_compared() {
        let r = stats(100.0, 10.0, &[("5", 80.0)]);
        let forge = stats(100.0, 10.0, &[("95", 999.0)]);
        assert!(compared(&forge, &r).is_pass());
        assert!(compared(&r, &forge).is_pass());
    }

    #[test]
    fn a_percentile_of_zero_is_compared_by_the_difference() {
        let r = stats(0.0, 1.0, &[("50", 0.0)]);
        let forge = stats(0.0, 1.0, &[("50", 0.6)]);
        assert_eq!(
            reason(&compared(&forge, &r)),
            Some("P50 mismatch: forge=0.6000, R=0.0000 (diff=60.00%, tol=10.0%)")
        );
    }

    const FORGE_JSON: &str = r#"{"monte_carlo_results":{"outputs":{"test_output":{"mean":10.1,"std_dev":2.0,"percentiles":{"p5":6.8,"p50":10.1,"p95":13.4}}}}}"#;
    const R_JSON: &str = r#"{"validator":"v","success":true,"results":{"mean":10.0,"std":2.0,"percentiles":{"5":6.7,"50":10.0,"95":13.3}}}"#;

    /// Specs from the text of a file, which names the validator
    fn specs(text: &str) -> Vec<AnalyticsTestSpec> {
        let specs = load_analytics_tests(&format!("tests:\n{text}")).unwrap_or_default();
        specs
    }

    /// A Forge that writes `written` where `-o` says, and exits with `code`
    fn fake_forge(dir: &Path, written: &str, code: i32) -> PathBuf {
        script(
            dir,
            "forge",
            &format!("printf '%s' '{written}' > \"$4\"\necho said >&2\nexit {code}"),
        )
    }

    /// An Rscript that runs each validator, a shell script, with `sh`; the
    /// validator `name` prints `answer`
    fn fake_r(dir: &Path, name: &str, answer: &str) -> RConfig {
        std::fs::write(dir.join(name), format!("printf '%s' '{answer}'\n")).unwrap();
        RConfig {
            rscript_bin: script(dir, "Rscript", "exec sh \"$@\""),
            validators_dir: dir.to_path_buf(),
            timeout: std::time::Duration::from_secs(30),
        }
    }

    fn result_of(spec_text: &str, forge: &Path, r: &RConfig) -> Option<TestResult> {
        let env = Env {
            forge,
            r,
            expected_only: false,
        };
        specs(spec_text).first().map(|spec| run(spec, &env))
    }

    const NORMAL: &str = "  t:\n    distribution: normal\n    params: {mean: 10, sd: 2}\n    seed: 5\n    iterations: 100\n";

    #[test]
    fn a_spec_whose_statistics_agree_passes() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let forge = fake_forge(dir.path(), FORGE_JSON, 0);
        let r = fake_r(dir.path(), "monte_carlo_validator.R", R_JSON);
        assert_eq!(
            result_of(NORMAL, &forge, &r),
            Some(TestResult::Pass {
                name: "t".to_string(),
                details: "mean=10.10 std=2.00 (within tolerance)".to_string()
            })
        );
    }

    #[test]
    fn a_spec_names_its_validator_and_its_own_tolerances() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let forge = fake_forge(dir.path(), FORGE_JSON, 0);
        let r = fake_r(dir.path(), "own.R", R_JSON);
        let text = format!("{NORMAL}    r_validator: own.R\n    tolerance: {{mean: 0.001}}\n");
        let result = result_of(&text, &forge, &r);
        assert_eq!(
            result.as_ref().and_then(reason),
            Some("Mean mismatch: forge=10.1000, R=10.0000 (diff=1.00%, tol=0.1%)")
        );
    }

    #[test]
    fn a_spec_that_is_not_a_monte_carlo_one_or_cannot_be_built_is_skipped() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let forge = fake_forge(dir.path(), FORGE_JSON, 0);
        let r = fake_r(dir.path(), "monte_carlo_validator.R", R_JSON);
        let skipped = |reason: &str| {
            Some(TestResult::Skip {
                name: "t".to_string(),
                reason: reason.to_string(),
            })
        };
        assert_eq!(
            result_of("  t:\n    seed: 1\n", &forge, &r),
            skipped("No distribution specified (not a Monte Carlo test)")
        );
        assert_eq!(
            result_of("  t:\n    distribution: exponential\n", &forge, &r),
            skipped("Cannot build formula: Missing 'rate' param")
        );
    }

    #[test]
    fn a_forge_that_fails_or_answers_oddly_is_an_error() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let r = fake_r(dir.path(), "monte_carlo_validator.R", R_JSON);
        let error = |forge: &Path| error_of(result_of(NORMAL, forge, &r));
        let failing = fake_forge(dir.path(), "", 3);
        assert_eq!(
            error(&failing),
            Some("Forge failed: forge simulate failed: said\n".to_string())
        );
        let bare = script(dir.path(), "bare", "exit 0");
        assert_eq!(
            error(&bare).map(|e| e.starts_with("Forge failed: Cannot read forge output")),
            Some(true)
        );
        let empty = tempfile::tempdir().unwrap();
        let no_stats = fake_forge(empty.path(), "{}", 0);
        assert_eq!(
            error(&no_stats),
            Some(
                "Forge failed: Forge's output has no monte_carlo_results.outputs.test_output"
                    .to_string()
            )
        );
    }

    #[test]
    fn an_r_that_fails_or_answers_oddly_is_an_error() {
        let _serial = serial();
        let dir = tempfile::tempdir().unwrap();
        let forge = fake_forge(dir.path(), FORGE_JSON, 0);
        let error = |answer: &str| {
            let r = fake_r(dir.path(), "monte_carlo_validator.R", answer);
            error_of(result_of(NORMAL, &forge, &r))
        };
        assert_eq!(
            error(r#"{"validator":"v","success":false,"error":"no package"}"#),
            Some("R returned error: no package".to_string())
        );
        assert_eq!(
            error(r#"{"validator":"v","success":true,"results":{"std":1}}"#),
            Some("Failed to parse R statistics".to_string())
        );
        assert_eq!(
            error("nonsense").map(|e| e.starts_with("R validator failed:")),
            Some(true)
        );
    }
}
