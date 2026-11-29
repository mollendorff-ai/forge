//! The sensitivity runner: `forge sensitivity` against R's tables.

use std::ffi::OsStr;
use std::fmt::Write;

use serde_json::{json, Value as Json};

use super::{
    check, error, model_expression, model_term, r_results, run_forge_output, skip, stage_model,
    string_list, to_json, tolerance, verdict, yaml_f64, Env,
};
use crate::types::{AnalyticsTestSpec, TestResult};

/// Builds a Forge model with one assumption per variable and a single output formula.
fn model_of(spec: &AnalyticsTestSpec) -> Option<String> {
    let model_kind = spec
        .raw
        .get("model")
        .and_then(|m| m.as_str())
        .unwrap_or("linear");
    let base = spec.raw.get("base_values")?.as_mapping()?;
    let coefficients = spec.raw.get("coefficients");
    let mut assumptions = String::new();
    let mut terms = Vec::new();
    for (name, value) in base {
        let name = name.as_str()?;
        let value = yaml_f64(value)?;
        let _ = write!(
            assumptions,
            "  {name}:\n    value: {value}\n    formula: null\n"
        );
        if let Some(c) = coefficients.and_then(|c| c.get(name)).and_then(yaml_f64) {
            terms.push(model_term(model_kind, name, c));
        }
    }
    Some(format!(
        "_forge_version: \"5.0.0\"\n\nassumptions:\n{assumptions}\nresult:\n  total:\n    value: null\n    formula: \"={}\"\n",
        model_expression(model_kind, &terms)
    ))
}

/// Range "start,end,step" for `steps` evenly spaced points from low to high,
/// or `None` for a range of a single point, which Forge does not take.
fn range_arg(spec: &AnalyticsTestSpec, var: &str) -> Result<Option<String>, String> {
    let r = spec
        .raw
        .get("range")
        .and_then(|r| r.get(var))
        .ok_or_else(|| format!("No range for {var}"))?;
    let (Some(low), Some(high), Some(steps)) = (
        r.get("low").and_then(yaml_f64),
        r.get("high").and_then(yaml_f64),
        r.get("steps").and_then(yaml_f64),
    ) else {
        return Err(format!("Range for {var} needs low, high and steps"));
    };
    if steps < 2.0 || (high - low).abs() < f64::EPSILON {
        return Ok(None);
    }
    Ok(Some(format!(
        "{low},{high},{}",
        (high - low) / (steps - 1.0)
    )))
}

/// The rows of a sensitivity result in JSON: `[input, output]` for one
/// variable, `[row value, outputs...]` for two. A point Forge could not
/// calculate is NaN, which no reference value matches.
fn rows_of_json(json: &Json) -> Result<Vec<Vec<f64>>, String> {
    let data = json.get("data").ok_or("no data in the sensitivity JSON")?;
    let number = |v: &Json| v.as_f64().unwrap_or(f64::NAN);
    if let Some(entries) = data.pointer("/OneVar/entries").and_then(Json::as_array) {
        return Ok(entries
            .iter()
            .map(|e| vec![number(&e["input"]), number(&e["output"])])
            .collect());
    }
    let two = data
        .get("TwoVar")
        .ok_or("neither OneVar nor TwoVar in the JSON")?;
    let row_values = two["row_values"].as_array().ok_or("no row_values")?;
    let matrix = two["matrix"].as_array().ok_or("no matrix")?;
    Ok(row_values
        .iter()
        .zip(matrix)
        .map(|(row_value, cells)| {
            let mut row = vec![number(row_value)];
            row.extend(cells.as_array().into_iter().flatten().map(number));
            row
        })
        .collect())
}

/// Where Forge's two-way table differs from R's grid.
fn two_way_problems(rows: &[Vec<f64>], data: &Json, tol: f64) -> Vec<String> {
    let mut problems = Vec::new();
    let grid: Vec<Vec<f64>> = data
        .get("grid")
        .and_then(Json::as_array)
        .map(|g| {
            g.iter()
                .map(|row| {
                    row.as_array()
                        .map(|r| r.iter().filter_map(Json::as_f64).collect())
                        .unwrap_or_default()
                })
                .collect()
        })
        .unwrap_or_default();
    // Rows of the table: [row_value, out, out, ...]
    let body: Vec<&Vec<f64>> = rows
        .iter()
        .filter(|r| r.len() == grid.first().map_or(0, Vec::len) + 1)
        .collect();
    if body.len() != grid.len() {
        problems.push(format!(
            "grid has {} rows in forge, {} in R",
            body.len(),
            grid.len()
        ));
    }
    for (i, (f_row, r_row)) in body.iter().zip(&grid).enumerate() {
        for (j, (f, rv)) in f_row[1..].iter().zip(r_row).enumerate() {
            check(&mut problems, &format!("grid[{i}][{j}]"), *f, *rv, tol);
        }
    }
    problems
}

/// Where Forge's one-way table differs from R's outputs.
fn one_way_problems(rows: &[Vec<f64>], data: &Json, tol: f64) -> Vec<String> {
    let mut problems = Vec::new();
    let r_values: Vec<f64> = data
        .get("outputs")
        .and_then(Json::as_array)
        .map(|a| a.iter().filter_map(Json::as_f64).collect())
        .unwrap_or_default();
    let body: Vec<&Vec<f64>> = rows.iter().filter(|r| r.len() == 2).collect();
    if body.len() != r_values.len() {
        problems.push(format!(
            "{} points in forge, {} in R",
            body.len(),
            r_values.len()
        ));
    }
    for (i, (f_row, rv)) in body.iter().zip(&r_values).enumerate() {
        check(&mut problems, &format!("output[{i}]"), f_row[1], *rv, tol);
    }
    problems
}

/// The rows of Forge's sensitivity result for a model and the arguments that
/// say what to vary.
fn forge_rows(env: &Env, model: &str, args: &[String]) -> Result<Vec<Vec<f64>>, String> {
    let dir = stage_model(model)?;
    let path = dir.path().join("model.yaml");
    let mut all: Vec<&OsStr> = vec!["sensitivity".as_ref(), path.as_os_str()];
    all.extend(args.iter().map(|a| a.as_ref() as &OsStr));
    let output = run_forge_output(env.forge, &all)?;
    let json: Json = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("forge sensitivity --format json is not JSON: {e}"))?;
    rows_of_json(&json)
}

pub(super) fn run(spec: &AnalyticsTestSpec, env: &Env) -> TestResult {
    let kind = spec
        .raw
        .get("analysis_type")
        .and_then(|k| k.as_str())
        .unwrap_or("one_way");
    if kind == "elasticity" {
        return skip(spec, "Forge has no elasticity command");
    }
    let vary = string_list(spec.raw.get("vary"));
    let Some(model) = model_of(spec) else {
        return error(spec, "Spec has no usable base_values".to_string());
    };
    let Some(first) = vary.first() else {
        return error(spec, "Spec has no 'vary' list".to_string());
    };
    let range1 = match range_arg(spec, first) {
        Ok(Some(r)) => r,
        Ok(None) => return skip(spec, "Forge needs at least two points in a range"),
        Err(e) => return error(spec, e),
    };

    let mut args: Vec<String> = vec![
        "--vary".into(),
        format!("assumptions.{first}"),
        "--range".into(),
        range1,
        "--output".into(),
        "result.total".into(),
        "--format".into(),
        "json".into(),
    ];
    if kind == "two_way" {
        let Some(second) = vary.get(1) else {
            return error(spec, "two_way needs two variables".to_string());
        };
        let range2 = match range_arg(spec, second) {
            Ok(Some(r)) => r,
            Ok(None) => return error(spec, "single-point ranges".to_string()),
            Err(e) => return error(spec, e),
        };
        args.extend([
            "--vary2".into(),
            format!("assumptions.{second}"),
            "--range2".into(),
            range2,
        ]);
    }
    let rows = match forge_rows(env, &model, &args) {
        Ok(rows) => rows,
        Err(e) => return error(spec, e),
    };

    let r_params = json!({
        "analysis_type": kind,
        "base_values": spec.raw.get("base_values").map_or(Json::Null, to_json),
        "vary": vary,
        "range": spec.raw.get("range").map_or(Json::Null, to_json),
        "model": spec.raw.get("model").map_or(Json::Null, to_json),
        "coefficients": spec.raw.get("coefficients").map_or(Json::Null, to_json),
    });
    let r = match r_results(env, "sensitivity_validator.R", &r_params) {
        Ok(r) => r,
        Err(e) => return error(spec, e),
    };
    let data = r.get("data").cloned().unwrap_or(Json::Null);
    let tol = tolerance(spec, "output", 0.001);
    let problems = if kind == "two_way" {
        two_way_problems(&rows, &data, tol)
    } else {
        one_way_problems(&rows, &data, tol)
    };
    verdict(
        spec,
        &problems,
        "Forge sensitivity table matches the R reference",
    )
}

#[cfg(test)]
mod tests {
    use super::super::rig::{outcome, r_answer, spec, Rig};
    use super::*;

    const ONE: &str = r#"{"data": {"OneVar": {"entries": [{"input": 1, "output": 5}, {"input": 2, "output": 8}, {"input": 3, "output": 11}]}}}"#;
    const TWO: &str = r#"{"data": {"TwoVar": {"row_values": [1, 2], "matrix": [[5, 6], [8, 9]]}}}"#;
    const R_ONE: &str = r#"{"data": {"outputs": [5, 8, 11]}}"#;
    const R_TWO: &str = r#"{"data": {"grid": [[5, 6], [8, 9]]}}"#;
    const BASE: &str = "base_values: {a: 1, b: 2}, coefficients: {a: 3, b: 1}, vary: [a, b], range: {a: {low: 1, high: 3, steps: 3}, b: {low: 0, high: 1, steps: 2}}";

    /// A rig whose Forge prints `forge` and whose R answers `r`.
    fn rig_of(forge: &str, r: &str) -> Rig {
        let rig = Rig::new(&format!(
            "echo \"$@\" > \"$RIG/args\"\ncp \"$2\" \"$RIG/model\"\ncat <<'EOF'\n{forge}\nEOF"
        ));
        rig.validator(
            "sensitivity_validator.R",
            &format!("echo \"$2\" > \"$RIG/params\"\n{}", r_answer(r)),
        );
        rig
    }

    fn run_with(rig: &Rig, body: &str) -> (&'static str, String) {
        let result = run(&spec("sensitivity_validator.R", body), &rig.env(false));
        let (kind, text) = outcome(&result);
        (kind, text.to_string())
    }

    fn pass() -> (&'static str, String) {
        (
            "pass",
            "Forge sensitivity table matches the R reference".to_string(),
        )
    }

    #[test]
    fn a_one_way_table_is_asked_for_and_compared() {
        let rig = rig_of(ONE, R_ONE);
        let body = format!("{{analysis_type: one_way, {BASE}}}");
        assert_eq!(run_with(&rig, &body), pass());
        assert_eq!(
            rig.seen("model"),
            "_forge_version: \"5.0.0\"\n\nassumptions:\n  a:\n    value: 1\n    formula: null\n  b:\n    value: 2\n    formula: null\n\nresult:\n  total:\n    value: null\n    formula: \"=(assumptions.a * (3)) + (assumptions.b * (1))\"\n"
        );
        let args = rig.seen("args");
        assert!(args.starts_with("sensitivity /"), "{args}");
        assert!(
            args.ends_with("/model.yaml --vary assumptions.a --range 1,3,1 --output result.total --format json\n"),
            "{args}"
        );
        let params: Json = serde_json::from_str(&rig.seen("params")).unwrap_or_default();
        assert_eq!(params["analysis_type"], "one_way");
        assert_eq!(params["vary"], json!(["a", "b"]));
        assert_eq!(params["model"], Json::Null);
        assert_eq!(params["coefficients"], json!({"a": 3, "b": 1}));
        assert_eq!(params["base_values"], json!({"a": 1, "b": 2}));
        assert_eq!(
            params["range"]["b"],
            json!({"low": 0, "high": 1, "steps": 2})
        );
    }

    #[test]
    fn a_two_way_table_varies_both_inputs() {
        let rig = rig_of(TWO, R_TWO);
        let body = format!("{{analysis_type: two_way, model: multiplicative, {BASE}}}");
        assert_eq!(run_with(&rig, &body), pass());
        assert!(rig
            .seen("model")
            .ends_with("formula: \"=(assumptions.a ^ (3)) * (assumptions.b ^ (1))\"\n"));
        assert!(
            rig.seen("args")
                .ends_with("--format json --vary2 assumptions.b --range2 0,1,1\n"),
            "{}",
            rig.seen("args")
        );
    }

    #[test]
    fn a_table_that_differs_from_r_fails() {
        let rig = rig_of(ONE, r#"{"data": {"outputs": [5, 9]}}"#);
        assert_eq!(
            run_with(&rig, &format!("{{{BASE}}}")),
            (
                "fail",
                "3 points in forge, 2 in R; output[1]: forge=8.000000, R=9.000000, tolerance=0.1%"
                    .to_string()
            )
        );
        drop(rig);
        let rig = rig_of(TWO, r#"{"data": {"grid": [[5, 7]]}}"#);
        let body = format!("{{analysis_type: two_way, tolerance: {{output: 0.01}}, {BASE}}}");
        assert_eq!(
            run_with(&rig, &body),
            (
                "fail",
                "grid has 2 rows in forge, 1 in R; grid[0][1]: forge=6.000000, R=7.000000, tolerance=1.0%"
                    .to_string()
            )
        );
    }

    #[test]
    fn what_forge_cannot_do_or_the_spec_lacks_is_a_skip_or_an_error() {
        let rig = rig_of(ONE, R_ONE);
        let cases = [
            (
                "{analysis_type: elasticity}",
                ("skip", "Forge has no elasticity command"),
            ),
            (
                "{vary: [a]}",
                ("error", "Spec has no usable base_values"),
            ),
            (
                "{base_values: [1], vary: [a]}",
                ("error", "Spec has no usable base_values"),
            ),
            (
                "{base_values: {a: x}, vary: [a]}",
                ("error", "Spec has no usable base_values"),
            ),
            (
                "{base_values: {1: 2}, vary: [a]}",
                ("error", "Spec has no usable base_values"),
            ),
            (
                "{base_values: {a: 1}}",
                ("error", "Spec has no 'vary' list"),
            ),
            (
                "{base_values: {a: 1}, vary: [a]}",
                ("error", "No range for a"),
            ),
            (
                "{base_values: {a: 1}, vary: [a], range: {a: {low: 1}}}",
                ("error", "Range for a needs low, high and steps"),
            ),
            (
                "{base_values: {a: 1}, vary: [a], range: {a: {low: 1, high: 2, steps: 1}}}",
                ("skip", "Forge needs at least two points in a range"),
            ),
            (
                "{base_values: {a: 1}, vary: [a], range: {a: {low: 2, high: 2, steps: 5}}}",
                ("skip", "Forge needs at least two points in a range"),
            ),
            (
                "{analysis_type: two_way, base_values: {a: 1}, vary: [a], range: {a: {low: 1, high: 2, steps: 2}}}",
                ("error", "two_way needs two variables"),
            ),
            (
                "{analysis_type: two_way, base_values: {a: 1}, vary: [a, b], range: {a: {low: 1, high: 2, steps: 2}}}",
                ("error", "No range for b"),
            ),
            (
                "{analysis_type: two_way, base_values: {a: 1}, vary: [a, b], range: {a: {low: 1, high: 2, steps: 2}, b: {low: 1, high: 2, steps: 1}}}",
                ("error", "single-point ranges"),
            ),
        ];
        for (body, (kind, text)) in cases {
            assert_eq!(run_with(&rig, body), (kind, text.to_string()), "{body}");
        }
    }

    #[test]
    fn a_failing_forge_or_r_is_an_error() {
        let body = format!("{{{BASE}}}");
        let broken = Rig::new("echo no >&2; exit 1");
        assert_eq!(
            run_with(&broken, &body),
            ("error", "forge sensitivity failed: no\n".to_string())
        );
        drop(broken);
        let not_json = Rig::new("echo table");
        let (kind, text) = run_with(&not_json, &body);
        assert_eq!(kind, "error");
        assert!(
            text.starts_with("forge sensitivity --format json is not JSON: "),
            "{text}"
        );
        drop(not_json);
        let no_r = Rig::new("echo '{\"data\": {\"OneVar\": {\"entries\": []}}}'");
        let (kind, text) = run_with(&no_r, &body);
        assert_eq!(kind, "error");
        assert!(
            text.starts_with("R validator failed: R validator not found: "),
            "{text}"
        );
    }

    #[test]
    fn a_model_that_cannot_be_staged_is_an_error() {
        let rig = rig_of(ONE, R_ONE);
        let before = std::env::temp_dir();
        std::env::set_var("TMPDIR", "/nonexistent/forge-e2e-r");
        let rows = forge_rows(&rig.env(false), "m", &[]);
        std::env::set_var("TMPDIR", before);
        assert!(rows.is_err_and(|e| e.starts_with("Failed to write the model in a temp dir: ")));
    }

    #[test]
    fn the_rows_are_read_from_the_json_of_either_table() {
        let json = |text: &str| serde_json::from_str::<Json>(text).unwrap_or_default();
        assert_eq!(
            rows_of_json(&json(ONE)),
            Ok(vec![vec![1.0, 5.0], vec![2.0, 8.0], vec![3.0, 11.0]])
        );
        assert_eq!(
            rows_of_json(&json(TWO)),
            Ok(vec![vec![1.0, 5.0, 6.0], vec![2.0, 8.0, 9.0]])
        );
        let rows = rows_of_json(&json(
            r#"{"data": {"OneVar": {"entries": [{"input": 1, "output": null}]}}}"#,
        ));
        assert_eq!(rows.as_ref().map(Vec::len), Ok(1));
        assert!(rows.is_ok_and(|r| r[0][0].to_bits() == 1.0_f64.to_bits() && r[0][1].is_nan()));
        let ragged = rows_of_json(&json(
            r#"{"data": {"TwoVar": {"row_values": [1, 2], "matrix": [[5, null], 7]}}}"#,
        ));
        assert_eq!(ragged.as_ref().map(Vec::len), Ok(2));
        assert!(ragged.is_ok_and(|r| r[0][2].is_nan() && r[1].len() == 1));
    }

    #[test]
    fn a_json_that_is_not_a_sensitivity_table_is_refused() {
        let refused = |text: &str| rows_of_json(&serde_json::from_str(text).unwrap_or_default());
        assert_eq!(
            refused("{}"),
            Err("no data in the sensitivity JSON".to_string())
        );
        assert_eq!(
            refused(r#"{"data": {}}"#),
            Err("neither OneVar nor TwoVar in the JSON".to_string())
        );
        assert_eq!(
            refused(r#"{"data": {"TwoVar": {"matrix": []}}}"#),
            Err("no row_values".to_string())
        );
        assert_eq!(
            refused(r#"{"data": {"TwoVar": {"row_values": []}}}"#),
            Err("no matrix".to_string())
        );
    }

    #[test]
    fn rows_of_the_wrong_width_are_not_counted_as_the_table() {
        let json = |text: &str| serde_json::from_str::<Json>(text).unwrap_or_default();
        let rows = vec![vec![1.0, 2.0], vec![1.0, 2.0, 3.0], vec![5.0, 6.0, 7.0]];
        assert_eq!(
            two_way_problems(&rows, &json(r#"{"grid": [[2, 3]]}"#), 0.001),
            ["grid has 2 rows in forge, 1 in R"]
        );
        assert_eq!(
            two_way_problems(&rows, &json("{}"), 0.001),
            Vec::<String>::new()
        );
    }
}
