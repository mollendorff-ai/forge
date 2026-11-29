//! The real options runner: `forge real-options` against R's option prices.

use serde_json::json;

use super::{
    check, error, forge_json, json_f64, r_results, skip, tolerance, verdict, yaml_f64, Env,
};
use crate::types::{AnalyticsTestSpec, TestResult};

/// The number of binomial steps a spec asks for (`n`): a whole number, 100 when
/// the spec gives none.
fn binomial_steps(raw: &yaml_serde::Value) -> Result<usize, String> {
    raw.get("n").map_or(Ok(100), |n| {
        n.as_u64()
            .and_then(|steps| usize::try_from(steps).ok())
            .ok_or_else(|| "n must be a whole number of steps".to_string())
    })
}

/// Forge values a "defer" option as a call and an "abandon" option as a put,
/// both American (binomial) or European (Black-Scholes). The spec's plain
/// call and put are mapped onto those two.
pub(super) fn run(spec: &AnalyticsTestSpec, env: &Env) -> TestResult {
    let num = |key: &str| spec.raw.get(key).and_then(yaml_f64);
    let text = |key: &str| spec.raw.get(key).and_then(|v| v.as_str());
    let (Some(spot), Some(strike)) = (num("S"), num("K")) else {
        return error(spec, "Spec needs S and K".to_string());
    };
    let rate = num("r").unwrap_or(0.05);
    let sigma = num("sigma").unwrap_or(0.3);
    let horizon = num("T").unwrap_or(1.0);
    let dividend = num("q").unwrap_or(0.0);
    let method = text("model").unwrap_or("black_scholes");
    let kind = text("option_type").unwrap_or("call");
    let american = spec
        .raw
        .get("american")
        .and_then(yaml_serde::Value::as_bool)
        .unwrap_or(false);
    let steps = match binomial_steps(&spec.raw) {
        Ok(steps) => steps,
        Err(message) => return error(spec, message),
    };

    let defer = format!(
        "    - type: defer\n      name: \"option\"\n      max_deferral: {horizon}\n      exercise_cost: {strike}\n"
    );
    let abandon =
        format!("    - type: abandon\n      name: \"option\"\n      salvage_value: {strike}\n");
    let option = match (method, kind) {
        ("black_scholes", "call") => defer,
        ("black_scholes", "put") => abandon,
        ("binomial", "call") if american || dividend == 0.0 => defer,
        ("binomial", "put") if american => abandon,
        _ => {
            return skip(
                spec,
                "Forge values these options as American; a European put, or a European call with a dividend yield, cannot be expressed",
            )
        },
    };
    let steps_line = if method == "binomial" {
        format!("  binomial_steps: {steps}\n")
    } else {
        String::new()
    };
    let model = format!(
        "_forge_version: \"5.0.0\"\n\nreal_options:\n  name: \"{name}\"\n  method: {method}\n  underlying:\n    current_value: {spot}\n    volatility: {sigma}\n    risk_free_rate: {rate}\n    time_horizon: {horizon}\n    dividend_yield: {dividend}\n{steps_line}  options:\n{option}",
        name = spec.name
    );
    let forge = match forge_json(env, "real-options", &model) {
        Ok(j) => j,
        Err(e) => return error(spec, format!("{e}\nmodel:\n{model}")),
    };
    let Some(forge_value) = forge
        .get("options")
        .and_then(|o| o.get("option"))
        .and_then(|o| json_f64(o, "value"))
    else {
        return error(spec, "Forge output has no option value".to_string());
    };

    let tol = tolerance(spec, "price", 0.001);
    let mut problems = Vec::new();
    let source = if env.expected_only {
        let expected = spec
            .raw
            .get("r_expected")
            .and_then(|e| e.get("price"))
            .and_then(yaml_f64);
        let Some(expected) = expected else {
            return error(spec, "Spec has no expected price".to_string());
        };
        check(&mut problems, "price", forge_value, expected, tol);
        "spec's expected values, R not run"
    } else {
        let params = json!({
            "option_type": kind, "model": method, "S": spot, "K": strike, "r": rate,
            "sigma": sigma, "T": horizon, "q": dividend, "n": steps, "american": true,
        });
        let r_out = match r_results(env, "real_options_validator.R", &params) {
            Ok(r) => r,
            Err(e) => return error(spec, e),
        };
        let Some(r_price) = json_f64(&r_out, "price") else {
            return error(spec, "R returned no price".to_string());
        };
        check(&mut problems, "price", forge_value, r_price, tol);
        // derivmkts, when installed, prices the same option independently.
        if let Some(d) = json_f64(&r_out, "price_derivmkts") {
            check(&mut problems, "price vs derivmkts", forge_value, d, tol);
        }
        "R"
    };
    verdict(spec, &problems, &format!("Forge matches the {source}"))
}

#[cfg(test)]
mod tests {
    use serde_json::Value as Json;

    use super::super::rig::{outcome, r_answer, records_and_writes, spec, Rig};
    use super::*;

    const FORGE: &str = r#"{"options": {"option": {"value": 10.45}}}"#;
    const R: &str = r#"{"price": 10.45, "price_derivmkts": 10.4501}"#;
    const SPEC: &str = "S: 100, K: 100, r: 0.05, sigma: 0.2, T: 1, q: 0.0, model: black_scholes, option_type: call";

    fn rig_of(forge: &str, r: &str) -> Rig {
        let rig = Rig::new(&records_and_writes(forge));
        rig.validator(
            "real_options_validator.R",
            &format!("echo \"$2\" > \"$RIG/params\"\n{}", r_answer(r)),
        );
        rig
    }

    fn run_with(rig: &Rig, expected_only: bool, body: &str) -> (&'static str, String) {
        let result = run(
            &spec("real_options_validator.R", body),
            &rig.env(expected_only),
        );
        let (kind, text) = outcome(&result);
        (kind, text.to_string())
    }

    fn raw(text: &str) -> yaml_serde::Value {
        yaml_serde::from_str(text).unwrap_or_default()
    }

    #[test]
    fn binomial_steps_default_to_100_and_must_be_whole_numbers() {
        assert_eq!(binomial_steps(&raw("S: 100")), Ok(100));
        assert_eq!(binomial_steps(&raw("n: 500")), Ok(500));
        let refused = Err("n must be a whole number of steps".to_string());
        assert_eq!(binomial_steps(&raw("n: 100.5")), refused);
        assert_eq!(binomial_steps(&raw("n: -3")), refused);
        assert_eq!(binomial_steps(&raw("n: many")), refused);
    }

    #[test]
    fn a_call_is_a_defer_option_priced_and_compared_with_r() {
        let rig = rig_of(FORGE, R);
        assert_eq!(
            run_with(&rig, false, &format!("{{{SPEC}}}")),
            ("pass", "Forge matches the R".to_string())
        );
        assert_eq!(
            rig.seen("model"),
            "_forge_version: \"5.0.0\"\n\nreal_options:\n  name: \"t\"\n  method: black_scholes\n  underlying:\n    current_value: 100\n    volatility: 0.2\n    risk_free_rate: 0.05\n    time_horizon: 1\n    dividend_yield: 0\n  options:\n    - type: defer\n      name: \"option\"\n      max_deferral: 1\n      exercise_cost: 100\n"
        );
        assert!(rig.seen("args").starts_with("real-options "));
        let params: Json = serde_json::from_str(&rig.seen("params")).unwrap_or_default();
        assert_eq!(
            params,
            serde_json::json!({
                "option_type": "call", "model": "black_scholes", "S": 100.0, "K": 100.0,
                "r": 0.05, "sigma": 0.2, "T": 1.0, "q": 0.0, "n": 100, "american": true
            })
        );
    }

    #[test]
    fn a_spec_with_only_a_spot_and_a_strike_uses_the_defaults() {
        let rig = rig_of(FORGE, R);
        assert_eq!(run_with(&rig, false, "{S: 90, K: 95}").0, "pass");
        assert_eq!(
            rig.seen("model"),
            "_forge_version: \"5.0.0\"\n\nreal_options:\n  name: \"t\"\n  method: black_scholes\n  underlying:\n    current_value: 90\n    volatility: 0.3\n    risk_free_rate: 0.05\n    time_horizon: 1\n    dividend_yield: 0\n  options:\n    - type: defer\n      name: \"option\"\n      max_deferral: 1\n      exercise_cost: 95\n"
        );
    }

    #[test]
    fn each_option_forge_can_value_is_mapped_and_the_rest_are_skipped() {
        let rig = rig_of(FORGE, R);
        let skipped = (
            "skip",
            "Forge values these options as American; a European put, or a European call with a dividend yield, cannot be expressed".to_string(),
        );
        let cases = [
            ("model: black_scholes, option_type: put", Some("abandon")),
            ("model: binomial, option_type: call", Some("defer")),
            (
                "model: binomial, option_type: call, q: 0.02, american: true",
                Some("defer"),
            ),
            (
                "model: binomial, option_type: put, american: true",
                Some("abandon"),
            ),
            ("model: binomial, option_type: call, q: 0.02", None),
            ("model: binomial, option_type: put", None),
            ("model: trinomial", None),
        ];
        for (body, mapped) in cases {
            let got = run_with(&rig, false, &format!("{{S: 100, K: 90, {body}}}"));
            match mapped {
                Some(kind) => {
                    assert_eq!(got.0, "pass", "{body}: {got:?}");
                    assert!(
                        rig.seen("model").contains(&format!("- type: {kind}\n")),
                        "{body}"
                    );
                },
                None => assert_eq!(got, skipped, "{body}"),
            }
        }
    }

    #[test]
    fn a_binomial_option_is_given_its_steps() {
        let rig = rig_of(FORGE, R);
        run_with(&rig, false, "{S: 100, K: 90, model: binomial, n: 250}");
        assert!(rig
            .seen("model")
            .contains("  binomial_steps: 250\n  options:"));
        let params: Json = serde_json::from_str(&rig.seen("params")).unwrap_or_default();
        assert_eq!(params["n"], 250);
        run_with(&rig, false, "{S: 100, K: 90}");
        assert!(!rig.seen("model").contains("binomial_steps"));
    }

    #[test]
    fn a_spec_that_cannot_be_priced_is_an_error() {
        let rig = rig_of(FORGE, R);
        assert_eq!(
            run_with(&rig, false, "{S: 100}"),
            ("error", "Spec needs S and K".to_string())
        );
        assert_eq!(
            run_with(&rig, false, "{S: 100, K: 90, n: 1.5}"),
            ("error", "n must be a whole number of steps".to_string())
        );
        drop(rig);
        let no_price = rig_of(r#"{"options": {}}"#, R);
        assert_eq!(
            run_with(&no_price, false, "{S: 100, K: 90}"),
            ("error", "Forge output has no option value".to_string())
        );
        drop(no_price);
        let broken = Rig::new("echo no >&2; exit 1");
        let (kind, text) = run_with(&broken, false, "{S: 100, K: 90}");
        assert_eq!(kind, "error");
        assert!(
            text.starts_with("forge real-options failed: no\n\nmodel:\n_forge_version: "),
            "{text}"
        );
    }

    #[test]
    fn the_prices_of_forge_r_and_derivmkts_must_agree() {
        let rig = rig_of(FORGE, r#"{"price": 11.0, "price_derivmkts": 12.0}"#);
        assert_eq!(
            run_with(&rig, false, "{S: 100, K: 90}"),
            (
                "fail",
                "price: forge=10.450000, R=11.000000, tolerance=0.1%; price vs derivmkts: forge=10.450000, R=12.000000, tolerance=0.1%".to_string()
            )
        );
        assert_eq!(
            run_with(&rig, false, "{S: 100, K: 90, tolerance: {price: 0.06}}"),
            (
                "fail",
                "price vs derivmkts: forge=10.450000, R=12.000000, tolerance=6.0%".to_string()
            )
        );
        drop(rig);
        let alone = rig_of(FORGE, r#"{"price": 10.45}"#);
        assert_eq!(run_with(&alone, false, "{S: 100, K: 90}").0, "pass");
    }

    #[test]
    fn r_that_fails_or_gives_no_price_is_an_error() {
        let rig = rig_of(FORGE, "{}");
        assert_eq!(
            run_with(&rig, false, "{S: 100, K: 90}"),
            ("error", "R returned no price".to_string())
        );
        drop(rig);
        let no_r = Rig::new(&records_and_writes(FORGE));
        let (kind, text) = run_with(&no_r, false, "{S: 100, K: 90}");
        assert_eq!(kind, "error");
        assert!(
            text.starts_with("R validator failed: R validator not found: "),
            "{text}"
        );
    }

    #[test]
    fn the_expected_price_stands_in_for_r_when_it_is_not_run() {
        let rig = Rig::new(&records_and_writes(FORGE));
        let same = "{S: 100, K: 90, r_expected: {price: 10.45}}";
        assert_eq!(
            run_with(&rig, true, same),
            (
                "pass",
                "Forge matches the spec's expected values, R not run".to_string()
            )
        );
        let other = "{S: 100, K: 90, r_expected: {price: 12}}";
        assert_eq!(
            run_with(&rig, true, other),
            (
                "fail",
                "price: forge=10.450000, R=12.000000, tolerance=0.1%".to_string()
            )
        );
        assert_eq!(
            run_with(&rig, true, "{S: 100, K: 90}"),
            ("error", "Spec has no expected price".to_string())
        );
    }
}
