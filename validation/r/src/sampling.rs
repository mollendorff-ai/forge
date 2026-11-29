//! Forge's draws against R: each input's distribution, the Latin hypercube's
//! strata, the copula's correlations and the output's statistics.
//!
//! The Monte Carlo runner in `main.rs` compares Forge's statistics with
//! those of R's own draws, which only agree within sampling error, and only
//! for one input drawn plainly at random. Here Forge writes its draws
//! (`forge simulate --draws`) and R reads them, so what is checked is
//! Forge's sampling itself, in the way a model uses it: several inputs,
//! `MC.Discrete` among them, Latin hypercube sampling (Forge's default) and
//! `monte_carlo: correlations:`.
//!
//! - Each input's draws must pass the Kolmogorov-Smirnov test against its
//!   distribution, as R's `pnorm`, `punif`, `pbeta` and `plnorm` have it
//!   (the chi-squared test of the counts, for a discrete input), at
//!   [`ALPHA`].
//! - Under a Latin hypercube, an input in no correlation has one draw in
//!   each of the n strata of probability 1/n; a discrete input's count of
//!   draws up to each value, in the values' order, is then within 1 of n
//!   times its cumulative probability.
//! - A correlated pair's rank correlation must be the Gaussian copula's,
//!   (6/π) asin(ρ/2), and two normal inputs' linear correlation ρ, each
//!   within [`STANDARD_ERRORS`] of its standard error on Fisher's scale.
//! - The output's mean, standard deviation, extremes and percentiles, and
//!   each driver's rank correlation, must be what R works out from the same
//!   draws, within [`SAME`] of the output's largest value.

use std::f64::consts::PI;
use std::fmt::Write;

use serde_json::{json, Value as Json};

use crate::analytics::{error, r_results, simulate_with_draws, skip, verdict, Env};
use crate::types::{AnalyticsTestSpec, TestResult};

/// The least p-value a test of an input's draws may have
pub const ALPHA: f64 = 1e-3;

/// How many standard errors a correlation may be from the copula's
pub const STANDARD_ERRORS: f64 = 4.0;

/// How far two figures worked out from the same draws may differ, as a
/// share of the output's largest value: Forge's JSON has 15 significant
/// digits
pub const SAME: f64 = 1e-12;

/// The group the inputs are in
const GROUP: &str = "inputs";

/// The output's full name, and its column in the draws
const OUTPUT: &str = "result.total";
const OUTPUT_COLUMN: &str = "result.total[as_is]";

/// A number of the spec, or an error naming it
fn number(raw: &yaml_serde::Value, key: &str, input: &str) -> Result<f64, String> {
    raw.get(key)
        .and_then(yaml_serde::Value::as_f64)
        .ok_or_else(|| format!("Input {input} needs a number {key}"))
}

/// A list of numbers of the spec, written as Forge's array `{a, b}`
fn list(raw: &yaml_serde::Value, key: &str, input: &str) -> Result<String, String> {
    let numbers: Option<Vec<String>> = raw
        .get(key)
        .and_then(yaml_serde::Value::as_sequence)
        .and_then(|s| {
            s.iter()
                .map(|v| v.as_f64().map(|n| n.to_string()))
                .collect()
        });
    numbers
        .map(|n| format!("{{{}}}", n.join(", ")))
        .ok_or_else(|| format!("Input {input} needs a list of numbers {key}"))
}

/// The `MC.` formula of an input of the spec
///
/// # Errors
///
/// Returns an error if the input names no distribution Forge has, or lacks
/// one of its parameters.
pub fn formula_of(input: &yaml_serde::Value) -> Result<String, String> {
    let name = input
        .get("name")
        .and_then(yaml_serde::Value::as_str)
        .ok_or("Each input needs a name")?;
    let distribution = input
        .get("distribution")
        .and_then(yaml_serde::Value::as_str)
        .ok_or_else(|| format!("Input {name} needs a distribution"))?;
    let (function, keys): (&str, &[&str]) = match distribution {
        "normal" => ("Normal", &["mean", "sd"]),
        "uniform" => ("Uniform", &["min", "max"]),
        "triangular" => ("Triangular", &["min", "mode", "max"]),
        "pert" => ("PERT", &["min", "mode", "max"]),
        "lognormal" => ("Lognormal", &["mean", "sd"]),
        "discrete" => ("Discrete", &[]),
        other => return Err(format!("Input {name}: Forge has no {other} distribution")),
    };
    let args: Vec<String> = if keys.is_empty() {
        ["values", "probs"]
            .iter()
            .map(|key| list(input, key, name))
            .collect::<Result<_, _>>()?
    } else {
        keys.iter()
            .map(|key| number(input, key, name).map(|n| n.to_string()))
            .collect::<Result<_, _>>()?
    };
    Ok(format!("=MC.{function}({})", args.join(", ")))
}

/// The spec's inputs
fn inputs_of(raw: &yaml_serde::Value) -> Result<&Vec<yaml_serde::Value>, String> {
    raw.get("inputs")
        .and_then(yaml_serde::Value::as_sequence)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "The spec needs a list of inputs".to_string())
}

/// An input's name in the spec
fn name_of(input: &yaml_serde::Value) -> &str {
    input
        .get("name")
        .and_then(yaml_serde::Value::as_str)
        .unwrap_or_default()
}

/// The spec's correlations: the two inputs' names and the coefficient
///
/// # Errors
///
/// Returns an error if a correlation is not two names and a number.
pub fn correlations_of(raw: &yaml_serde::Value) -> Result<Vec<(String, String, f64)>, String> {
    raw.get("correlations")
        .and_then(yaml_serde::Value::as_sequence)
        .into_iter()
        .flatten()
        .map(|c| {
            let names: Vec<&str> = c
                .get("variables")
                .and_then(yaml_serde::Value::as_sequence)
                .into_iter()
                .flatten()
                .filter_map(yaml_serde::Value::as_str)
                .collect();
            match (
                names.as_slice(),
                c.get("coefficient").and_then(yaml_serde::Value::as_f64),
            ) {
                ([a, b], Some(rho)) => Ok(((*a).to_string(), (*b).to_string(), rho)),
                _ => Err(format!(
                    "A correlation is two variables and a coefficient, not {c:?}"
                )),
            }
        })
        .collect()
}

/// The sampling method the spec names, Forge's default when it names none
fn sampling_of(raw: &yaml_serde::Value) -> &str {
    raw.get("sampling")
        .and_then(yaml_serde::Value::as_str)
        .unwrap_or("latin_hypercube")
}

/// The model Forge simulates for the spec.
///
/// One scalar of `inputs` for each input, the output `result.total` (the spec's `output:` formula, or the
/// sum of the inputs), and a decision of two options that both leave the
/// output as it is, so that `--draws` writes the draws
///
/// # Errors
///
/// Returns an error if an input or a correlation is not as it should be.
pub fn model_of(spec: &AnalyticsTestSpec) -> Result<String, String> {
    let raw = &spec.raw;
    let inputs = inputs_of(raw)?;
    let mut scalars = String::new();
    for input in inputs {
        let formula = formula_of(input)?;
        let _ = write!(
            scalars,
            "  {}:\n    value: 0\n    formula: \"{formula}\"\n",
            name_of(input)
        );
    }
    let output = raw
        .get("output")
        .and_then(yaml_serde::Value::as_str)
        .map_or_else(
            || {
                let names: Vec<String> = inputs
                    .iter()
                    .map(|i| format!("{GROUP}.{}", name_of(i)))
                    .collect();
                names.join(" + ")
            },
            String::from,
        );
    let mut correlations = String::new();
    for (a, b, rho) in correlations_of(raw)? {
        let _ = write!(
            correlations,
            "    - variables: [{GROUP}.{a}, {GROUP}.{b}]\n      coefficient: {rho}\n"
        );
    }
    if !correlations.is_empty() {
        correlations = format!("  correlations:\n{correlations}");
    }
    Ok(format!(
        "_forge_version: \"5.7.0\"\n\
         {GROUP}:\n  unused: 0\n{scalars}\
         result:\n  total:\n    formula: \"={output}\"\n\
         monte_carlo:\n  iterations: {}\n  seed: {}\n  sampling: {}\n{correlations}\
         \x20 outputs:\n    - variable: {OUTPUT}\n\
         decision:\n  maximize: {OUTPUT}\n  options:\n    as_is: {{}}\n    same: {{scalars: {{{GROUP}.unused: 1}}}}\n",
        spec.iterations,
        spec.seed,
        sampling_of(raw),
    ))
}

/// What the R validator is asked: the draws' file, each input with its
/// distribution by its full name, the correlated pairs and the output's
/// column
#[must_use]
pub fn params(spec: &AnalyticsTestSpec, draws: &str) -> Json {
    let inputs: Vec<Json> = spec
        .raw
        .get("inputs")
        .and_then(yaml_serde::Value::as_sequence)
        .into_iter()
        .flatten()
        .map(|input| {
            let mut json = serde_json::to_value(input).unwrap_or_default();
            json["name"] = json!(format!("{GROUP}.{}", name_of(input)));
            json
        })
        .collect();
    let correlations: Vec<Json> = correlations_of(&spec.raw)
        .unwrap_or_default()
        .into_iter()
        .map(|(a, b, _)| json!({"variables": [format!("{GROUP}.{a}"), format!("{GROUP}.{b}")]}))
        .collect();
    json!({
        "draws": draws,
        "inputs": inputs,
        "correlations": correlations,
        "output": OUTPUT_COLUMN,
    })
}

fn value(json: &Json) -> f64 {
    json.as_f64().unwrap_or(f64::NAN)
}

/// Whether `forge` and `r` are more than `near` apart, or either is not a
/// number
fn apart(forge: f64, r: f64, near: f64) -> bool {
    (forge - r).abs() > near || forge.is_nan() || r.is_nan()
}

/// Where one input's draws are not what its distribution and the sampling
/// give
fn input_problems(report: &Json, distribution: &str, stratified: bool) -> Vec<String> {
    let name = report["name"].as_str().unwrap_or_default();
    let mut problems = Vec::new();
    let p_value = value(&report["p_value"]);
    if p_value < ALPHA || p_value.is_nan() {
        problems.push(format!(
            "{name}: its draws are not {distribution} (p = {p_value})"
        ));
    }
    if value(&report["off_support"]) != 0.0 {
        problems.push(format!(
            "{name}: {} draws outside its distribution",
            report["off_support"]
        ));
    }
    let (most, what) = if distribution == "discrete" {
        (
            1.0,
            "a cumulative count is further than 1 from n times its cumulative probability",
        )
    } else {
        (0.5, "a draw is outside its stratum")
    };
    let strata = value(&report["strata"]);
    if stratified && (strata > most + 1e-9 || strata.is_nan()) {
        problems.push(format!("{name}: not a Latin hypercube, {what} ({strata})"));
    }
    problems
}

/// The Gaussian copula's rank correlation for a coefficient `rho`
#[must_use]
pub fn copula_rank_correlation(rho: f64) -> f64 {
    6.0 / PI * (rho / 2.0).asin()
}

/// Whether a correlation `measured` over `n` draws is within
/// [`STANDARD_ERRORS`] of `expected` on Fisher's scale, where a standard
/// error is `sqrt(spread / (n - 3))`: 1 for a linear correlation, 1.06 for a
/// rank correlation
fn close_correlation(measured: f64, expected: f64, n: f64, spread: f64) -> bool {
    let error = (spread / (n - 3.0)).sqrt();
    (measured.atanh() - expected.atanh()).abs() <= STANDARD_ERRORS * error
}

/// Where a correlated pair's draws are not correlated as the copula gives
fn correlation_problems(
    pair: &(String, String, f64),
    report: &Json,
    normal: bool,
    n: f64,
) -> Vec<String> {
    let (a, b, rho) = pair;
    let mut problems = Vec::new();
    let rank = copula_rank_correlation(*rho);
    let spearman = value(&report["spearman"]);
    if !close_correlation(spearman, rank, n, 1.06) {
        problems.push(format!(
            "{a} and {b}: rank correlation {spearman}, the copula's {rank}"
        ));
    }
    let pearson = value(&report["pearson"]);
    if normal && !close_correlation(pearson, *rho, n, 1.0) {
        problems.push(format!(
            "{a} and {b}: two normal inputs, linear correlation {pearson}, not {rho}"
        ));
    }
    problems
}

/// Where Forge's statistics of the output and its drivers differ from R's
/// on the same draws
fn output_problems(forge: &Json, r: &Json, reports: &[Json]) -> Vec<String> {
    let mut problems = Vec::new();
    let near = value(&r["scale"]).max(1.0) * SAME;
    for key in ["mean", "std_dev", "min", "max"] {
        let (f, rv) = (value(&forge[key]), value(&r[key]));
        if apart(f, rv, near) {
            problems.push(format!("output {key}: Forge {f}, R {rv}"));
        }
    }
    for p in ["p5", "p10", "p25", "p50", "p75", "p90", "p95"] {
        let (f, rv) = (value(&forge["percentiles"][p]), value(&r["percentiles"][p]));
        if apart(f, rv, near) {
            problems.push(format!("output {p}: Forge {f}, R {rv}"));
        }
    }
    let empty = Vec::new();
    let drivers = forge["drivers"].as_array().unwrap_or(&empty);
    for report in reports {
        let name = report["name"].as_str().unwrap_or_default();
        let Some(driver) = drivers.iter().find(|d| d["input"] == name) else {
            problems.push(format!("{name} is not among the output's drivers"));
            continue;
        };
        let (f, rv) = (
            value(&driver["rank_correlation"]),
            value(&report["with_output"]),
        );
        if apart(f, rv, 1e-12) {
            problems.push(format!(
                "{name}: rank correlation with the output, Forge {f}, R {rv}"
            ));
        }
    }
    problems
}

/// Where Forge's draws and figures are not what the spec's distributions,
/// sampling and correlations give, or what R works out from them
#[must_use]
pub fn problems(spec: &AnalyticsTestSpec, forge: &Json, r: &Json) -> Vec<String> {
    let mut problems = Vec::new();
    if r["runs"].as_u64() != u64::try_from(spec.iterations).ok() {
        problems.push(format!("{} draws, not {}", r["runs"], spec.iterations));
    }
    let runs = value(&r["runs"]);
    let pairs = correlations_of(&spec.raw).unwrap_or_default();
    let in_a_pair = |name: &str| pairs.iter().any(|(a, b, _)| a == name || b == name);
    let lhs = sampling_of(&spec.raw) == "latin_hypercube";
    let specs = spec
        .raw
        .get("inputs")
        .and_then(yaml_serde::Value::as_sequence)
        .cloned()
        .unwrap_or_default();
    let distribution = |name: &str| {
        specs
            .iter()
            .find(|i| name_of(i) == name)
            .and_then(|i| i.get("distribution"))
            .and_then(yaml_serde::Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let empty = Vec::new();
    let reports = r["inputs"].as_array().unwrap_or(&empty);
    if reports.len() != specs.len() {
        problems.push(format!(
            "R read {} inputs, the spec has {}",
            reports.len(),
            specs.len()
        ));
    }
    for report in reports {
        let full = report["name"].as_str().unwrap_or_default();
        let name = full.strip_prefix("inputs.").unwrap_or(full);
        problems.extend(input_problems(
            report,
            &distribution(name),
            lhs && !in_a_pair(name),
        ));
    }
    let correlations = r["correlations"].as_array().unwrap_or(&empty);
    for (pair, report) in pairs.iter().zip(correlations) {
        let normal = distribution(&pair.0) == "normal" && distribution(&pair.1) == "normal";
        problems.extend(correlation_problems(pair, report, normal, runs));
    }
    if correlations.len() != pairs.len() {
        problems.push(format!(
            "R read {} correlations, the spec has {}",
            correlations.len(),
            pairs.len()
        ));
    }
    problems.extend(output_problems(forge, &r["output"], reports));
    problems
}

/// Runs the spec: Forge's draws, then R's reading of them
#[must_use]
pub fn run(spec: &AnalyticsTestSpec, env: &Env) -> TestResult {
    if env.expected_only {
        return skip(
            spec,
            "It reads Forge's draws in R, and --expected-only runs no R",
        );
    }
    let model = match model_of(spec) {
        Ok(model) => model,
        Err(e) => return error(spec, e),
    };
    let checked = simulate_with_draws(env, &model).and_then(|(json, draws, _dir)| {
        let r = r_results(
            env,
            "sampling_validator.R",
            &params(spec, &draws.to_string_lossy()),
        )?;
        Ok((json["monte_carlo_results"]["outputs"][OUTPUT].clone(), r))
    });
    match checked {
        Ok((forge, r)) => verdict(
            spec,
            &problems(spec, &forge, &r),
            &format!(
                "{} inputs' draws, {} correlations and the output's statistics as R reads them",
                r["inputs"].as_array().map_or(0, Vec::len),
                r["correlations"].as_array().map_or(0, Vec::len)
            ),
        ),
        Err(e) => error(spec, format!("{e}\nmodel:\n{model}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::r_validator::RConfig;
    use crate::types::load_analytics_tests;
    use std::path::Path;

    /// The one test of a spec file's text, its name `t`
    fn spec(text: &str) -> Vec<AnalyticsTestSpec> {
        let file = format!("_r_validator: \"sampling_validator.R\"\ntests:\n  t:\n{text}");
        load_analytics_tests(&file).unwrap_or_default()
    }

    fn input(text: &str) -> yaml_serde::Value {
        yaml_serde::from_str(text).unwrap_or_default()
    }

    const TWO: &str = "    iterations: 100\n    seed: 3\n    inputs:\n      - {name: a, distribution: normal, mean: 1, sd: 2}\n      - {name: b, distribution: discrete, values: [1, 2], probs: [0.5, 0.5]}\n    correlations:\n      - {variables: [a, b], coefficient: 0.5}\n";

    #[test]
    fn each_distribution_is_its_mc_formula() {
        let cases = [
            (
                "{name: x, distribution: normal, mean: 1, sd: 2}",
                "=MC.Normal(1, 2)",
            ),
            (
                "{name: x, distribution: uniform, min: -1, max: 1.5}",
                "=MC.Uniform(-1, 1.5)",
            ),
            (
                "{name: x, distribution: triangular, min: 0, mode: 1, max: 4}",
                "=MC.Triangular(0, 1, 4)",
            ),
            (
                "{name: x, distribution: pert, min: 0, mode: 1, max: 4}",
                "=MC.PERT(0, 1, 4)",
            ),
            (
                "{name: x, distribution: lognormal, mean: 5, sd: 2}",
                "=MC.Lognormal(5, 2)",
            ),
            (
                "{name: x, distribution: discrete, values: [1, -2.5], probs: [0.25, 0.75]}",
                "=MC.Discrete({1, -2.5}, {0.25, 0.75})",
            ),
        ];
        for (text, formula) in cases {
            assert_eq!(formula_of(&input(text)), Ok(formula.to_string()), "{text}");
        }
    }

    #[test]
    fn an_input_that_forge_cannot_draw_is_an_error() {
        let cases = [
            ("{distribution: normal}", "Each input needs a name"),
            ("{name: x}", "Input x needs a distribution"),
            (
                "{name: x, distribution: normal, mean: 1}",
                "Input x needs a number sd",
            ),
            (
                "{name: x, distribution: discrete, values: [1, a], probs: [1]}",
                "Input x needs a list of numbers values",
            ),
            (
                "{name: x, distribution: exponential}",
                "Input x: Forge has no exponential distribution",
            ),
        ];
        for (text, message) in cases {
            assert_eq!(formula_of(&input(text)), Err(message.to_string()), "{text}");
        }
    }

    #[test]
    fn a_correlation_is_two_names_and_a_coefficient() {
        assert_eq!(
            correlations_of(&input(
                "correlations: [{variables: [a, b], coefficient: -0.5}]"
            )),
            Ok(vec![("a".to_string(), "b".to_string(), -0.5)])
        );
        assert_eq!(correlations_of(&input("name: t")), Ok(vec![]));
        assert!(
            correlations_of(&input("correlations: [{variables: [a], coefficient: 1}]"))
                .is_err_and(|e| e.starts_with("A correlation is two variables"))
        );
    }

    #[test]
    fn the_model_has_each_input_the_output_and_a_decision_for_the_draws() {
        let specs = spec(TWO);
        assert_eq!(specs.len(), 1);
        let model = specs.first().map(model_of);
        assert_eq!(
            model,
            Some(Ok("_forge_version: \"5.7.0\"\ninputs:\n  unused: 0\n  a:\n    value: 0\n    formula: \"=MC.Normal(1, 2)\"\n  b:\n    value: 0\n    formula: \"=MC.Discrete({1, 2}, {0.5, 0.5})\"\nresult:\n  total:\n    formula: \"=inputs.a + inputs.b\"\nmonte_carlo:\n  iterations: 100\n  seed: 3\n  sampling: latin_hypercube\n  correlations:\n    - variables: [inputs.a, inputs.b]\n      coefficient: 0.5\n  outputs:\n    - variable: result.total\ndecision:\n  maximize: result.total\n  options:\n    as_is: {}\n    same: {scalars: {inputs.unused: 1}}\n".to_string()))
        );
        let written = spec(
            "    sampling: monte_carlo\n    inputs: [{name: a, distribution: uniform, min: 0, max: 1}]\n    output: \"inputs.a * 2\"\n",
        );
        let model = written
            .first()
            .map(model_of)
            .and_then(Result::ok)
            .unwrap_or_default();
        assert!(model.contains("formula: \"=inputs.a * 2\""), "{model}");
        assert!(
            model.contains("sampling: monte_carlo\n  outputs:"),
            "{model}"
        );
    }

    #[test]
    fn a_spec_without_inputs_or_with_a_bad_one_has_no_model() {
        let errors: Vec<Result<String, String>> = [
            "    seed: 1\n",
            "    inputs: []\n",
            "    inputs: [{name: a}]\n",
            "    inputs: [{name: a, distribution: uniform, min: 0, max: 1}]\n    correlations: [{coefficient: 1}]\n",
        ]
        .iter()
        .flat_map(|text| spec(text))
        .map(|s| model_of(&s))
        .collect();
        assert_eq!(errors.len(), 4);
        assert!(errors.iter().all(Result::is_err), "{errors:?}");
    }

    #[test]
    fn the_params_give_r_the_full_names() {
        let specs = spec(TWO);
        let p = specs.first().map(|s| params(s, "/d.csv"));
        assert_eq!(
            p,
            Some(json!({
                "draws": "/d.csv",
                "inputs": [
                    {"name": "inputs.a", "distribution": "normal", "mean": 1, "sd": 2},
                    {"name": "inputs.b", "distribution": "discrete", "values": [1, 2],
                     "probs": [0.5, 0.5]},
                ],
                "correlations": [{"variables": ["inputs.a", "inputs.b"]}],
                "output": "result.total[as_is]",
            }))
        );
    }

    #[test]
    fn the_copulas_rank_correlation_is_six_over_pi_asin_half_rho() {
        assert!((copula_rank_correlation(0.7) - 0.682_910_5).abs() < 1e-6);
        assert!((copula_rank_correlation(1.0) - 1.0).abs() < 1e-15);
        assert_eq!(copula_rank_correlation(0.0).to_bits(), 0.0_f64.to_bits());
    }

    /// Forge's statistics of the output and R's report, agreeing
    fn forge() -> Json {
        json!({
            "mean": 3.0, "std_dev": 1.0, "min": 1.0, "max": 5.0,
            "percentiles": {"p5": 1.2, "p10": 1.4, "p25": 2.0, "p50": 3.0, "p75": 4.0,
                            "p90": 4.6, "p95": 4.8},
            "drivers": [{"input": "inputs.b", "rank_correlation": 0.4},
                        {"input": "inputs.a", "rank_correlation": 0.9}],
        })
    }

    fn r() -> Json {
        json!({
            "runs": 100,
            "inputs": [
                {"name": "inputs.a", "p_value": 0.5, "strata": 0.49, "off_support": 0,
                 "with_output": 0.9},
                {"name": "inputs.b", "p_value": 1.0, "strata": 0.0, "off_support": 0,
                 "with_output": 0.4},
            ],
            "correlations": [{"spearman": 0.48, "pearson": 0.5}],
            "output": {
                "mean": 3.0, "std_dev": 1.0, "min": 1.0, "max": 5.0, "scale": 5.0,
                "percentiles": {"p5": 1.2, "p10": 1.4, "p25": 2.0, "p50": 3.0, "p75": 4.0,
                                "p90": 4.6, "p95": 4.8},
            },
        })
    }

    fn problems_of(text: &str, r: &Json) -> Vec<String> {
        spec(text)
            .first()
            .map(|s| problems(s, &forge(), r))
            .unwrap_or_default()
    }

    #[test]
    fn draws_as_the_spec_gives_have_no_problem() {
        assert_eq!(problems_of(TWO, &r()), Vec::<String>::new());
    }

    #[test]
    fn draws_off_their_distribution_or_their_strata_are_problems() {
        let mut far = r();
        far["runs"] = json!(99);
        far["inputs"][0]["p_value"] = json!(0.0001);
        far["inputs"][0]["off_support"] = json!(2);
        far["inputs"][1]["strata"] = json!(1.5);
        far["correlations"][0]["spearman"] = json!(0.9);
        far["output"]["percentiles"]["p50"] = json!(3.1);
        far["output"]["std_dev"] = json!(1.1);
        far["inputs"][1]["with_output"] = json!(0.41);
        // b is in a correlation, so its strata are not checked
        assert_eq!(
            problems_of(TWO, &far),
            [
                "99 draws, not 100",
                "inputs.a: its draws are not normal (p = 0.0001)",
                "inputs.a: 2 draws outside its distribution",
                "a and b: rank correlation 0.9, the copula's 0.4825837395309974",
                "output std_dev: Forge 1, R 1.1",
                "output p50: Forge 3, R 3.1",
                "inputs.b: rank correlation with the output, Forge 0.4, R 0.41",
            ]
        );
        let alone = "    iterations: 100\n    inputs:\n      - {name: a, distribution: normal, mean: 1, sd: 2}\n      - {name: b, distribution: discrete, values: [1, 2], probs: [0.5, 0.5]}\n";
        let mut lhs = r();
        lhs["correlations"] = json!([]);
        lhs["inputs"][0]["strata"] = json!(0.6);
        lhs["inputs"][1]["strata"] = json!(1.5);
        assert_eq!(
            problems_of(alone, &lhs),
            [
                "inputs.a: not a Latin hypercube, a draw is outside its stratum (0.6)",
                "inputs.b: not a Latin hypercube, a cumulative count is further than 1 from n \
                 times its cumulative probability (1.5)",
            ]
        );
        let at_random = format!("    sampling: monte_carlo\n{alone}");
        assert_eq!(problems_of(&at_random, &lhs), Vec::<String>::new());
        // A count R could not work out is not within anything
        lhs["inputs"][0]["strata"] = json!("NA");
        lhs["inputs"][1]["strata"] = json!(0.0);
        assert_eq!(
            problems_of(alone, &lhs),
            ["inputs.a: not a Latin hypercube, a draw is outside its stratum (NaN)"]
        );
    }

    #[test]
    fn two_normal_inputs_have_the_linear_correlation_rho() {
        let normals = "    iterations: 100\n    inputs:\n      - {name: a, distribution: normal, mean: 1, sd: 2}\n      - {name: b, distribution: normal, mean: 1, sd: 2}\n    correlations:\n      - {variables: [a, b], coefficient: 0.5}\n";
        let mut r = r();
        r["inputs"][1]["strata"] = json!(0.2);
        assert_eq!(problems_of(normals, &r), Vec::<String>::new());
        r["correlations"][0]["pearson"] = json!(0.1);
        assert_eq!(
            problems_of(normals, &r),
            ["a and b: two normal inputs, linear correlation 0.1, not 0.5"]
        );
    }

    #[test]
    fn a_report_that_lacks_inputs_correlations_or_drivers_is_a_problem() {
        let mut short = r();
        short["inputs"].as_array_mut().map(Vec::pop);
        short["correlations"] = json!([]);
        let mut no_driver = forge();
        no_driver["drivers"] = json!([]);
        let found = spec(TWO)
            .first()
            .map(|s| problems(s, &no_driver, &short))
            .unwrap_or_default();
        assert_eq!(
            found,
            [
                "R read 1 inputs, the spec has 2",
                "R read 0 correlations, the spec has 1",
                "inputs.a is not among the output's drivers",
            ]
        );
        let nothing = spec(TWO)
            .first()
            .map(|s| problems(s, &json!({}), &json!({})))
            .unwrap_or_default();
        assert_eq!(nothing.len(), 14, "{nothing:?}");
    }

    #[test]
    fn run_skips_without_r_and_says_why_a_model_cannot_be_made() {
        let r = RConfig::default();
        let env = |expected_only| Env {
            forge: Path::new("/no/forge"),
            r: &r,
            expected_only,
        };
        let specs = spec(TWO);
        let skipped = specs.first().map(|s| run(s, &env(true)));
        assert!(
            matches!(skipped, Some(TestResult::Skip { .. })),
            "{skipped:?}"
        );
        let bad = spec("    inputs: []\n");
        let errored = bad.first().map(|s| run(s, &env(false)));
        assert!(
            matches!(&errored, Some(TestResult::Error { error, .. }) if error == "The spec needs a list of inputs"),
            "{errored:?}"
        );
        let no_forge = specs.first().map(|s| run(s, &env(false)));
        assert!(
            matches!(&no_forge, Some(TestResult::Error { error, .. }) if error.starts_with("Failed to run forge")),
            "{no_forge:?}"
        );
    }

    const TWO_FLOW: &str = "{iterations: 100, seed: 3, inputs: [{name: a, distribution: normal, mean: 1, sd: 2}, {name: b, distribution: discrete, values: [1, 2], probs: [0.5, 0.5]}], correlations: [{variables: [a, b], coefficient: 0.5}]}";

    /// A rig whose Forge simulates `forge()` and writes a file of draws
    fn simulating() -> crate::analytics::rig::Rig {
        let out = json!({"monte_carlo_results": {"outputs": {"result.total": forge()}}});
        crate::analytics::rig::Rig::new(&format!("printf '%s' '{out}' > \"$4\"\nprintf x > \"$6\""))
    }

    fn run_in(rig: &crate::analytics::rig::Rig) -> (&'static str, String) {
        let result = run(
            &crate::analytics::rig::spec("sampling_validator.R", TWO_FLOW),
            &rig.env(false),
        );
        let (kind, text) = crate::analytics::rig::outcome(&result);
        (kind, text.to_string())
    }

    #[test]
    fn draws_that_r_reads_as_the_spec_says_pass() {
        let rig = simulating();
        rig.answer("sampling_validator.R", &r().to_string());
        assert_eq!(
            run_in(&rig),
            (
                "pass",
                "2 inputs' draws, 1 correlations and the output's statistics as R reads them"
                    .to_string()
            )
        );
    }

    #[test]
    fn draws_that_r_reads_otherwise_fail_with_the_problems() {
        let rig = simulating();
        let mut other = r();
        other["runs"] = json!(99);
        rig.answer("sampling_validator.R", &other.to_string());
        assert_eq!(run_in(&rig), ("fail", "99 draws, not 100".to_string()));
    }

    #[test]
    fn a_forge_or_an_r_that_fails_is_an_error_that_shows_the_model() {
        let failing = crate::analytics::rig::Rig::new("echo broken >&2\nexit 1");
        let (kind, text) = run_in(&failing);
        assert_eq!(kind, "error");
        assert!(
            text.starts_with(
                "forge simulate failed: broken\n\nmodel:\n_forge_version: \"5.7.0\"\n"
            ),
            "{text}"
        );
        drop(failing);
        let rig = simulating();
        rig.validator(
            "sampling_validator.R",
            "echo '{\"validator\":\"v\",\"success\":false,\"error\":\"no stats\"}'",
        );
        let (kind, text) = run_in(&rig);
        assert_eq!(kind, "error");
        assert!(
            text.starts_with("R returned error: no stats\nmodel:\n"),
            "{text}"
        );
    }
}
