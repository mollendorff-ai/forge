//! The bootstrap runner: `forge bootstrap` against R's boot package.

use serde_json::{json, Value as Json};

use super::{
    check_opt, error, forge_json, json_f64, r_results, tolerance, verdict, yaml_f64_list, Env,
};
use crate::types::{AnalyticsTestSpec, TestResult};

pub(super) fn run(spec: &AnalyticsTestSpec, env: &Env) -> TestResult {
    let method = spec
        .raw
        .get("method")
        .and_then(|m| m.as_str())
        .unwrap_or("percentile");
    let Some(data) = spec.raw.get("data").and_then(yaml_f64_list) else {
        return error(spec, "Spec has no numeric 'data' list".to_string());
    };
    let statistic = spec
        .raw
        .get("statistic")
        .and_then(|s| s.as_str())
        .unwrap_or("mean");
    let levels = spec
        .raw
        .get("confidence_levels")
        .and_then(yaml_f64_list)
        .unwrap_or_else(|| vec![0.95]);
    // Only with `statistic: percentile`: which percentile, 0 to 100
    let percentile = spec
        .raw
        .get("percentile_value")
        .and_then(yaml_serde::Value::as_f64);

    let join = |values: &[f64]| {
        values
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let model = format!(
        "_forge_version: \"5.0.0\"\n\nbootstrap:\n  iterations: {}\n  seed: {}\n  confidence_levels: [{}]\n  data: [{}]\n  statistic: {}\n  method: {}\n",
        spec.iterations,
        spec.seed,
        join(&levels),
        join(&data),
        statistic,
        method
    ) + &percentile.map_or_else(String::new, |p| format!("  percentile_value: {p}\n"));
    let forge = match forge_json(env, "bootstrap", &model) {
        Ok(j) => j,
        Err(e) => return error(spec, e),
    };

    let mut r_params = json!({
        "data": data,
        "statistic": statistic,
        "method": method,
        "confidence_levels": levels,
        "seed": spec.seed,
        "iterations": spec.iterations,
    });
    if let Some(p) = percentile {
        r_params["percentile_value"] = json!(p);
    }
    let r = match r_results(env, "bootstrap_validator.R", &r_params) {
        Ok(r) => r,
        Err(e) => return error(spec, e),
    };

    compare(spec, &forge, &r, &levels)
}

fn compare(spec: &AnalyticsTestSpec, forge: &Json, r: &Json, levels: &[f64]) -> TestResult {
    let mut problems = Vec::new();
    let pairs = [
        (
            "original_estimate",
            "original_estimate",
            "original_estimate",
            1e-9,
        ),
        (
            "mean",
            "bootstrap_mean",
            "mean",
            tolerance(spec, "mean", 0.02),
        ),
        (
            "std",
            "bootstrap_std_error",
            "std",
            tolerance(spec, "std", 0.10),
        ),
    ];
    for (label, forge_key, r_key, tol) in pairs {
        let values = (json_f64(forge, forge_key), json_f64(r, r_key));
        check_opt(&mut problems, label, values, tol, " missing");
    }

    // Interval bounds: the tolerance is a fraction of R's interval width, so a
    // bound near zero is not judged by a relative difference of tiny numbers.
    let ci_tol = tolerance(spec, "ci_bounds", 0.10);
    let forge_cis = forge
        .get("confidence_intervals")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    for level in levels {
        let r_ci = r
            .get("confidence_intervals")
            .and_then(|c| c.get(level.to_string()));
        let f_ci = forge_cis
            .iter()
            .find(|c| json_f64(c, "level").is_some_and(|l| (l - level).abs() < 1e-9));
        let (Some(r_ci), Some(f_ci)) = (r_ci, f_ci) else {
            problems.push(format!("interval at {level} missing"));
            continue;
        };
        let (Some(rl), Some(ru), Some(fl), Some(fu)) = (
            json_f64(r_ci, "lower"),
            json_f64(r_ci, "upper"),
            json_f64(f_ci, "lower"),
            json_f64(f_ci, "upper"),
        ) else {
            problems.push(format!("interval at {level} incomplete"));
            continue;
        };
        let allowed = ci_tol * (ru - rl).abs();
        for (label, f, rv) in [("lower", fl, rl), ("upper", fu, ru)] {
            if (f - rv).abs() > allowed {
                problems.push(format!(
                    "{level} {label}: forge={f:.6}, R={rv:.6}, allowed difference {allowed:.6}"
                ));
            }
        }
    }

    verdict(
        spec,
        &problems,
        "Forge matches R's boot package within tolerance",
    )
}

#[cfg(test)]
mod tests {
    use super::super::rig::{outcome, records_and_writes, spec, Rig};
    use super::*;

    const FORGE: &str = r#"{"original_estimate": 3.0, "bootstrap_mean": 3.01, "bootstrap_std_error": 0.5, "confidence_intervals": [{"level": 0.9, "lower": 0.0, "upper": 9.0}, {"level": 0.95, "lower": 2.0, "upper": 4.0}]}"#;
    const R: &str = r#"{"original_estimate": 3.0, "mean": 3.0, "std": 0.5, "confidence_intervals": {"0.95": {"lower": 2.05, "upper": 3.95}}}"#;
    const SPEC: &str = "{data: [1, 2, 3], iterations: 50, seed: 7}";

    /// A rig whose Forge writes `forge` and whose R answers `r`.
    fn rig_of(forge: &str, r: &str) -> Rig {
        let rig = Rig::new(&records_and_writes(forge));
        rig.validator(
            "bootstrap_validator.R",
            &format!(
                "echo \"$2\" > \"$RIG/params\"\n{}",
                super::super::rig::r_answer(r)
            ),
        );
        rig
    }

    fn run_with(rig: &Rig, body: &str) -> (&'static str, String) {
        let result = run(&spec("bootstrap_validator.R", body), &rig.env(false));
        let (kind, text) = outcome(&result);
        (kind, text.to_string())
    }

    #[test]
    fn a_bootstrap_that_matches_r_passes_and_both_are_given_the_spec() {
        let rig = rig_of(FORGE, R);
        assert_eq!(
            run_with(&rig, SPEC),
            (
                "pass",
                "Forge matches R's boot package within tolerance".to_string()
            )
        );
        assert_eq!(
            rig.seen("model"),
            "_forge_version: \"5.0.0\"\n\nbootstrap:\n  iterations: 50\n  seed: 7\n  confidence_levels: [0.95]\n  data: [1, 2, 3]\n  statistic: mean\n  method: percentile\n"
        );
        assert!(rig.seen("args").starts_with("bootstrap "));
        let params: Json = serde_json::from_str(&rig.seen("params")).unwrap_or_default();
        assert_eq!(
            params,
            json!({"data": [1.0, 2.0, 3.0], "statistic": "mean", "method": "percentile",
                   "confidence_levels": [0.95], "seed": 7, "iterations": 50})
        );
    }

    #[test]
    fn the_statistic_the_method_and_the_levels_come_from_the_spec() {
        let rig = rig_of(FORGE, R);
        let body = "{data: [1.5], iterations: 5, statistic: median, method: bca, confidence_levels: [0.9, 0.95]}";
        run_with(&rig, body);
        assert_eq!(
            rig.seen("model"),
            "_forge_version: \"5.0.0\"\n\nbootstrap:\n  iterations: 5\n  seed: 42\n  confidence_levels: [0.9, 0.95]\n  data: [1.5]\n  statistic: median\n  method: bca\n"
        );
    }

    #[test]
    fn a_percentile_statistic_gives_both_its_percentile() {
        let rig = rig_of(FORGE, R);
        run_with(
            &rig,
            "{data: [1, 2], iterations: 5, statistic: percentile, percentile_value: 85}",
        );
        assert!(
            rig.seen("model").ends_with(
                "  statistic: percentile\n  method: percentile\n  percentile_value: 85\n"
            ),
            "{}",
            rig.seen("model")
        );
        let params: Json = serde_json::from_str(&rig.seen("params")).unwrap_or_default();
        assert_eq!(params["percentile_value"], json!(85.0));
    }

    #[test]
    fn what_differs_from_r_beyond_the_tolerance_is_listed() {
        let forge = r#"{"original_estimate": 3.1, "bootstrap_mean": 3.5, "bootstrap_std_error": 0.9, "confidence_intervals": [{"level": 0.95, "lower": 1.0, "upper": 4.0}]}"#;
        let rig = rig_of(forge, R);
        assert_eq!(
            run_with(&rig, SPEC),
            (
                "fail",
                "original_estimate: forge=3.100000, R=3.000000, tolerance=0.0%; mean: forge=3.500000, R=3.000000, tolerance=2.0%; std: forge=0.900000, R=0.500000, tolerance=10.0%; 0.95 lower: forge=1.000000, R=2.050000, allowed difference 0.190000".to_string()
            )
        );
    }

    #[test]
    fn a_tolerance_in_the_spec_widens_the_comparison() {
        let forge = r#"{"original_estimate": 3.0, "bootstrap_mean": 3.5, "bootstrap_std_error": 0.9, "confidence_intervals": [{"level": 0.95, "lower": 1.0, "upper": 4.5}]}"#;
        let rig = rig_of(forge, R);
        let body = "{data: [1, 2], tolerance: {mean: 0.2, std: 1.0, ci_bounds: 1.0}}";
        assert_eq!(
            run_with(&rig, body),
            (
                "pass",
                "Forge matches R's boot package within tolerance".to_string()
            )
        );
        let tight = "{data: [1, 2], tolerance: {mean: 0.2, std: 1.0, ci_bounds: 0.1}}";
        assert_eq!(
            run_with(&rig, tight),
            (
                "fail",
                "0.95 lower: forge=1.000000, R=2.050000, allowed difference 0.190000; 0.95 upper: forge=4.500000, R=3.950000, allowed difference 0.190000".to_string()
            )
        );
    }

    #[test]
    fn missing_numbers_and_intervals_are_problems() {
        let empty = rig_of("{}", "{}");
        assert_eq!(
            run_with(&empty, SPEC),
            (
                "fail",
                "original_estimate missing; mean missing; std missing; interval at 0.95 missing"
                    .to_string()
            )
        );
        drop(empty);
        let one_sided = r#"{"confidence_intervals": [{"level": 0.95, "lower": 1.0}]}"#;
        let rig = rig_of(one_sided, R);
        assert_eq!(
            run_with(&rig, SPEC),
            (
                "fail",
                "original_estimate missing; mean missing; std missing; interval at 0.95 incomplete"
                    .to_string()
            )
        );
    }

    #[test]
    fn a_spec_without_data_or_a_failing_forge_or_r_is_an_error() {
        let rig = rig_of(FORGE, R);
        assert_eq!(
            run_with(&rig, "{iterations: 5}"),
            ("error", "Spec has no numeric 'data' list".to_string())
        );
        assert_eq!(
            run_with(&rig, "{data: [a]}"),
            ("error", "Spec has no numeric 'data' list".to_string())
        );
        drop(rig);
        let broken = Rig::new("echo no >&2; exit 1");
        assert_eq!(
            run_with(&broken, SPEC),
            ("error", "forge bootstrap failed: no\n".to_string())
        );
        drop(broken);
        let no_r = Rig::new(&records_and_writes(FORGE));
        let (kind, text) = run_with(&no_r, SPEC);
        assert_eq!(kind, "error");
        assert!(
            text.starts_with("R validator failed: R validator not found: "),
            "{text}"
        );
    }
}
