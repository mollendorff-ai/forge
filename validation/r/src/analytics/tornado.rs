//! The tornado runner: `forge tornado` against R's one-at-a-time swings.

use std::fmt::Write;

use serde_json::{json, Value as Json};

use super::{
    check_opt, error, forge_json, json_f64, model_expression, model_term, r_results, skip, to_json,
    tolerance, verdict, yaml_f64, Env,
};
use crate::types::{AnalyticsTestSpec, TestResult};

/// The name of the input a bar is for, without its section (`assumptions.`).
fn short_name(bar: &Json) -> Option<&str> {
    bar.get("input_name")
        .and_then(Json::as_str)
        .and_then(|n| n.rsplit('.').next())
}

/// Where Forge's tornado differs from R's: each bar's swing and outputs, and
/// the ranking wherever R's swings clearly differ.
fn problems_of(forge: &Json, r: &Json, tol: f64) -> Vec<String> {
    let mut problems = Vec::new();
    let bars = forge
        .get("bars")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    let r_vars = r
        .get("variables")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    for rv in &r_vars {
        let Some(name) = rv.get("name").and_then(Json::as_str) else {
            continue;
        };
        let Some(bar) = bars.iter().find(|b| short_name(b) == Some(name)) else {
            problems.push(format!("{name}: missing from forge output"));
            continue;
        };
        for (label, forge_key, r_key) in [
            ("swing", "abs_swing", "swing"),
            ("output_at_low", "output_at_low", "output_at_low"),
            ("output_at_high", "output_at_high", "output_at_high"),
        ] {
            let values = (json_f64(bar, forge_key), json_f64(rv, r_key));
            check_opt(
                &mut problems,
                &format!("{name} {label}"),
                values,
                tol,
                ": missing",
            );
        }
    }
    // Ranking: wherever R's swings clearly differ, Forge must order them the same way.
    let swings: Vec<(&str, f64)> = r_vars
        .iter()
        .filter_map(|v| Some((v.get("name")?.as_str()?, json_f64(v, "swing")?)))
        .collect();
    let position = |name: &str| bars.iter().position(|b| short_name(b) == Some(name));
    for (i, (na, sa)) in swings.iter().enumerate() {
        for (nb, sb) in &swings[i + 1..] {
            let reversed = position(na)
                .zip(position(nb))
                .is_some_and(|(pa, pb)| pa > pb);
            if *sa > sb.mul_add(1.0 + tol, 1e-12) && reversed {
                problems.push(format!("ranking: {na} should rank above {nb}"));
            }
        }
    }
    problems
}

pub(super) fn run(spec: &AnalyticsTestSpec, env: &Env) -> TestResult {
    let model_kind = spec
        .raw
        .get("model")
        .and_then(|m| m.as_str())
        .unwrap_or("linear");
    let Some(variables) = spec.raw.get("variables").and_then(|v| v.as_sequence()) else {
        return error(spec, "Spec has no 'variables' list".to_string());
    };
    let coefficients = spec.raw.get("coefficients");
    let has_flat_range = variables
        .iter()
        .any(|v| v.get("low").and_then(yaml_f64) == v.get("high").and_then(yaml_f64));
    if has_flat_range {
        return skip(spec, "Forge rejects an input whose low equals its high");
    }
    let coef = |name: &str| coefficients.and_then(|c| c.get(name)).and_then(yaml_f64);

    let mut assumptions = String::new();
    let mut inputs = String::new();
    let mut terms = Vec::new();
    for v in variables {
        let (Some(name), Some(low), Some(high), Some(base)) = (
            v.get("name").and_then(|n| n.as_str()),
            v.get("low").and_then(yaml_f64),
            v.get("high").and_then(yaml_f64),
            v.get("base").and_then(yaml_f64),
        ) else {
            return error(spec, "Variable needs name, low, high and base".to_string());
        };
        let _ = write!(
            assumptions,
            "  {name}:\n    value: {base}\n    formula: null\n"
        );
        let _ = write!(
            inputs,
            "    - name: {name}\n      low: {low}\n      high: {high}\n"
        );
        if let Some(c) = coef(name) {
            terms.push(model_term(model_kind, name, c));
        }
    }
    let model = format!(
        "_forge_version: \"5.0.0\"\n\ntornado:\n  output: result.total\n  inputs:\n{inputs}\nassumptions:\n{assumptions}\nresult:\n  total:\n    value: null\n    formula: \"={}\"\n",
        model_expression(model_kind, &terms)
    );

    let forge = match forge_json(env, "tornado", &model) {
        Ok(j) => j,
        Err(e) => return error(spec, e),
    };
    let r_params = json!({
        "base_value": spec.raw.get("base_value").map_or(Json::Null, to_json),
        "variables": variables.iter().map(to_json).collect::<Vec<_>>(),
        "model": model_kind,
        "coefficients": coefficients.map_or(Json::Null, to_json),
    });
    let r = match r_results(env, "tornado_validator.R", &r_params) {
        Ok(r) => r,
        Err(e) => return error(spec, e),
    };

    let tol = tolerance(spec, "swing", 0.001);
    let problems = problems_of(&forge, &r, tol);
    verdict(spec, &problems, "Forge tornado matches the R reference")
}

#[cfg(test)]
mod tests {
    use super::super::rig::{outcome, r_answer, records_and_writes, spec, Rig};
    use super::*;

    const FORGE: &str = r#"{"bars": [{"input_name": "assumptions.a", "abs_swing": 10.0, "output_at_low": 0.0, "output_at_high": 10.0}, {"input_name": "b", "abs_swing": 2.0, "output_at_low": 1.0, "output_at_high": 3.0}]}"#;
    const R: &str = r#"{"variables": [{"name": "a", "swing": 10.0, "output_at_low": 0.0, "output_at_high": 10.0}, {"name": "b", "swing": 2.0, "output_at_low": 1.0, "output_at_high": 3.0}]}"#;
    const SPEC: &str = "{base_value: 3, coefficients: {a: 1, b: 2}, variables: [{name: a, low: 0, high: 10, base: 5}, {name: b, low: 1, high: 2, base: 1.5}]}";

    fn rig_of(forge: &str, r: &str) -> Rig {
        let rig = Rig::new(&records_and_writes(forge));
        rig.validator(
            "tornado_validator.R",
            &format!("echo \"$2\" > \"$RIG/params\"\n{}", r_answer(r)),
        );
        rig
    }

    fn run_with(rig: &Rig, body: &str) -> (&'static str, String) {
        let result = run(&spec("tornado_validator.R", body), &rig.env(false));
        let (kind, text) = outcome(&result);
        (kind, text.to_string())
    }

    #[test]
    fn a_linear_tornado_is_modelled_run_and_compared() {
        let rig = rig_of(FORGE, R);
        assert_eq!(
            run_with(&rig, SPEC),
            ("pass", "Forge tornado matches the R reference".to_string())
        );
        assert_eq!(
            rig.seen("model"),
            "_forge_version: \"5.0.0\"\n\ntornado:\n  output: result.total\n  inputs:\n    - name: a\n      low: 0\n      high: 10\n    - name: b\n      low: 1\n      high: 2\n\nassumptions:\n  a:\n    value: 5\n    formula: null\n  b:\n    value: 1.5\n    formula: null\n\nresult:\n  total:\n    value: null\n    formula: \"=(assumptions.a * (1)) + (assumptions.b * (2))\"\n"
        );
        assert!(rig.seen("args").starts_with("tornado "));
        let params: Json = serde_json::from_str(&rig.seen("params")).unwrap_or_default();
        assert_eq!(
            params,
            json!({
                "base_value": 3, "model": "linear", "coefficients": {"a": 1, "b": 2},
                "variables": [{"name": "a", "low": 0, "high": 10, "base": 5},
                              {"name": "b", "low": 1, "high": 2, "base": 1.5}]
            })
        );
    }

    #[test]
    fn a_multiplicative_tornado_multiplies_and_leaves_out_inputs_without_a_coefficient() {
        let rig = rig_of(FORGE, R);
        let body = "{model: multiplicative, coefficients: {a: 0.5}, variables: [{name: a, low: 1, high: 4, base: 2}, {name: b, low: 1, high: 2, base: 1}]}";
        run_with(&rig, body);
        assert!(
            rig.seen("model")
                .ends_with("formula: \"=(assumptions.a ^ (0.5))\"\n"),
            "{}",
            rig.seen("model")
        );
        let params: Json = serde_json::from_str(&rig.seen("params")).unwrap_or_default();
        assert_eq!(params["model"], "multiplicative");
        assert_eq!(params["base_value"], Json::Null);
    }

    #[test]
    fn a_tornado_without_coefficients_has_an_empty_formula() {
        let rig = rig_of(FORGE, R);
        let body = "{variables: [{name: a, low: 1, high: 4, base: 2}]}";
        run_with(&rig, body);
        assert!(rig.seen("model").ends_with("formula: \"=\"\n"));
        let params: Json = serde_json::from_str(&rig.seen("params")).unwrap_or_default();
        assert_eq!(params["coefficients"], Json::Null);
    }

    #[test]
    fn what_cannot_be_modelled_is_skipped_or_an_error() {
        let rig = rig_of(FORGE, R);
        assert_eq!(
            run_with(&rig, "{coefficients: {a: 1}}"),
            ("error", "Spec has no 'variables' list".to_string())
        );
        assert_eq!(
            run_with(&rig, "{variables: [{name: a, low: 3, high: 3, base: 3}]}"),
            (
                "skip",
                "Forge rejects an input whose low equals its high".to_string()
            )
        );
        assert_eq!(
            run_with(&rig, "{variables: [{name: a, low: 1, high: 2}]}"),
            (
                "error",
                "Variable needs name, low, high and base".to_string()
            )
        );
    }

    #[test]
    fn a_failing_forge_or_r_is_an_error() {
        let broken = Rig::new("echo no >&2; exit 1");
        assert_eq!(
            run_with(&broken, SPEC),
            ("error", "forge tornado failed: no\n".to_string())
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

    #[test]
    fn a_swing_outside_the_tolerance_fails_the_run() {
        let forge = r#"{"bars": [{"input_name": "assumptions.a", "abs_swing": 11.0, "output_at_low": 0.0, "output_at_high": 11.0}, {"input_name": "b", "abs_swing": 2.0, "output_at_low": 1.0, "output_at_high": 3.0}]}"#;
        let rig = rig_of(forge, R);
        assert_eq!(
            run_with(&rig, SPEC),
            (
                "fail",
                "a swing: forge=11.000000, R=10.000000, tolerance=0.1%; a output_at_high: forge=11.000000, R=10.000000, tolerance=0.1%".to_string()
            )
        );
        let wide = "{tolerance: {swing: 0.2}, coefficients: {a: 1}, variables: [{name: a, low: 0, high: 10, base: 5}]}";
        assert_eq!(
            run_with(&rig, wide),
            ("pass", "Forge tornado matches the R reference".to_string())
        );
    }

    fn problems(forge: &str, r: &str) -> Vec<String> {
        let forge: Json = serde_json::from_str(forge).unwrap_or_default();
        let r: Json = serde_json::from_str(r).unwrap_or_default();
        problems_of(&forge, &r, 0.001)
    }

    #[test]
    fn a_bar_or_number_forge_lacks_is_a_problem() {
        let r = r#"{"variables": [{"name": "a", "swing": 4.0, "output_at_low": 1.0}, {"name": "c", "swing": 1.0}, {"swing": 3.0}, {"name": 5, "swing": 2.0}, {"name": "e"}]}"#;
        let forge = r#"{"bars": [{"abs_swing": 4.0}, {"input_name": "x.a", "abs_swing": 4.0, "output_at_high": 2.0}]}"#;
        assert_eq!(
            problems(forge, r),
            [
                "a output_at_low: missing",
                "a output_at_high: missing",
                "c: missing from forge output",
                "e: missing from forge output"
            ]
        );
        assert_eq!(problems("{}", "{}"), Vec::<String>::new());
    }

    #[test]
    fn swings_that_clearly_differ_must_rank_the_same_way() {
        let r = r#"{"variables": [{"name": "a", "swing": 10.0, "output_at_low": 0.0, "output_at_high": 10.0}, {"name": "b", "swing": 5.0, "output_at_low": 0.0, "output_at_high": 5.0}, {"name": "c", "swing": 5.0, "output_at_low": 0.0, "output_at_high": 5.0}, {"name": "d", "swing": 1.0}]}"#;
        let bar = |name: &str, swing: f64| {
            format!(
                r#"{{"input_name": "assumptions.{name}", "abs_swing": {swing}, "output_at_low": 0.0, "output_at_high": {swing}}}"#
            )
        };
        // b and c tie, so either order is fine; R has no outputs for d, and a is
        // last although it swings most.
        let forge = format!(
            r#"{{"bars": [{}, {}, {}, {}]}}"#,
            bar("c", 5.0),
            bar("b", 5.0),
            bar("a", 10.0),
            bar("d", 1.0)
        );
        assert_eq!(
            problems(&forge, r),
            [
                "d output_at_low: missing",
                "d output_at_high: missing",
                "ranking: a should rank above b",
                "ranking: a should rank above c"
            ]
        );
    }
}
