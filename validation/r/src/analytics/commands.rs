//! The runner of `forge scenarios`, `forge variance` and `forge break-even`
//! against R: a probability-weighted mean, the percent a figure moved from its
//! budget, and the roots `uniroot()` finds.

use std::fmt::Write;
use std::fs;

use serde_json::Value as Json;

use super::{
    check, check_opt, error, json_f64, r_results, run_forge, run_forge_output, to_json, tolerance,
    verdict, yaml_f64, Env,
};
use crate::types::{AnalyticsTestSpec, TestResult};

/// The numbers of a mapping in the spec, by name.
fn numbers(value: Option<&yaml_serde::Value>) -> Vec<(String, f64)> {
    value
        .and_then(yaml_serde::Value::as_mapping)
        .into_iter()
        .flatten()
        .filter_map(|(k, v)| Some((k.as_str()?.to_string(), yaml_f64(v)?)))
        .collect()
}

/// The `assumptions` group of a model that has these values.
fn assumptions_of(values: Option<&yaml_serde::Value>) -> String {
    let mut text = "assumptions:\n".to_string();
    for (name, value) in numbers(values) {
        let _ = write!(text, "  {name}:\n    value: {value}\n    formula: null\n");
    }
    text
}

/// The `scenarios` group of a model: each scenario's probability and the
/// values it sets.
fn scenarios_of(spec: &AnalyticsTestSpec) -> Result<String, String> {
    let list = spec
        .raw
        .get("scenarios")
        .and_then(yaml_serde::Value::as_sequence);
    let Some(list) = list else {
        return Ok(String::new());
    };
    let mut text = "\nscenarios:\n".to_string();
    for s in list {
        let (Some(name), Some(probability)) = (
            s.get("name").and_then(yaml_serde::Value::as_str),
            s.get("probability").and_then(yaml_f64),
        ) else {
            return Err("A scenario needs a name and a probability".to_string());
        };
        let _ = write!(
            text,
            "  {name}:\n    probability: {probability}\n    scalars:\n"
        );
        for (scalar, value) in numbers(s.get("values")) {
            let _ = writeln!(text, "      {scalar}: {value}");
        }
    }
    Ok(text)
}

/// The model of a scenarios or break-even spec: its `values` as the
/// assumptions, its `formula` as the output `outputs.result`, its scenarios.
fn model_of(spec: &AnalyticsTestSpec) -> Result<String, String> {
    let formula = spec
        .raw
        .get("formula")
        .and_then(yaml_serde::Value::as_str)
        .ok_or("Spec has no 'formula'")?;
    Ok(format!(
        "_forge_version: \"5.0.0\"\n\n{}{}\noutputs:\n  result:\n    value: null\n    formula: \"{formula}\"\n",
        assumptions_of(spec.raw.get("values")),
        scenarios_of(spec)?,
    ))
}

/// A temporary folder with these files in it, each a name and its text.
fn stage(files: &[(&str, String)]) -> Result<tempfile::TempDir, String> {
    tempfile::tempdir()
        .and_then(|dir| {
            files
                .iter()
                .try_for_each(|(name, text)| fs::write(dir.path().join(name), text))
                .map(|()| dir)
        })
        .map_err(|e| format!("Failed to write the models in a temp dir: {e}"))
}

pub(super) fn run(spec: &AnalyticsTestSpec, env: &Env) -> TestResult {
    let command = spec
        .raw
        .get("command")
        .and_then(yaml_serde::Value::as_str)
        .unwrap_or_default();
    let r_params = to_json(&spec.raw);
    let result = match command {
        "scenarios" => scenarios(spec, env, &r_params),
        "variance" => variance(spec, env, &r_params),
        "break_even" => break_even(spec, env, &r_params),
        other => Err(format!(
            "Unknown command '{other}': scenarios, variance or break_even"
        )),
    };
    match result {
        Ok(problems) => verdict(spec, &problems, "Forge matches the R reference"),
        Err(e) => error(spec, e),
    }
}

/// Where `forge scenarios` differs from R: each scenario's output, the
/// weighted mean, the chance of a positive output and the range.
fn scenarios(spec: &AnalyticsTestSpec, env: &Env, r_params: &Json) -> Result<Vec<String>, String> {
    let forge = super::forge_json(env, "scenarios", &model_of(spec)?)?;
    let r = r_results(env, "commands_validator.R", r_params)?;
    let tol = tolerance(spec, "value", 1e-9);
    let mut problems = Vec::new();
    let key = "outputs.result";
    let r_outputs = r.get("outputs").and_then(Json::as_object);
    for s in forge
        .get("scenarios")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
    {
        let name = s.get("name").and_then(Json::as_str).unwrap_or_default();
        let values = (
            s.get("outputs").and_then(|o| json_f64(o, key)),
            r_outputs.and_then(|o| o.get(name)).and_then(Json::as_f64),
        );
        check_opt(
            &mut problems,
            &format!("{name} output"),
            values,
            tol,
            ": missing",
        );
    }
    let forge_of = |section: &str| forge.get(section).and_then(|s| json_f64(s, key));
    let range = forge
        .get("ranges")
        .and_then(|s| s.get(key))
        .and_then(Json::as_array);
    for (label, forge_value, r_key) in [
        ("expected value", forge_of("expected_values"), "expected"),
        (
            "chance of a positive output",
            forge_of("probability_positive"),
            "probability_positive",
        ),
        (
            "lowest output",
            range.and_then(|r| r.first()).and_then(Json::as_f64),
            "low",
        ),
        (
            "highest output",
            range.and_then(|r| r.get(1)).and_then(Json::as_f64),
            "high",
        ),
    ] {
        let values = (forge_value, json_f64(&r, r_key));
        check_opt(&mut problems, label, values, tol, ": missing");
    }
    Ok(problems)
}

/// Where `forge variance` differs from R: each line's variance, percent and
/// whether it exceeds the threshold, and how many do.
fn variance(spec: &AnalyticsTestSpec, env: &Env, r_params: &Json) -> Result<Vec<String>, String> {
    let group = |key| {
        format!(
            "_forge_version: \"5.0.0\"\n\n{}",
            assumptions_of(spec.raw.get(key))
        )
    };
    let dir = stage(&[
        ("budget.yaml", group("budget")),
        ("actual.yaml", group("actual")),
    ])?;
    let out = dir.path().join("out.yaml");
    let threshold = spec
        .raw
        .get("threshold")
        .and_then(yaml_f64)
        .ok_or("Spec has no 'threshold'")?
        .to_string();
    run_forge(
        env.forge,
        &[
            "variance".as_ref(),
            dir.path().join("budget.yaml").as_os_str(),
            dir.path().join("actual.yaml").as_os_str(),
            "--threshold".as_ref(),
            threshold.as_ref(),
            "-o".as_ref(),
            out.as_os_str(),
        ],
    )?;
    let text = fs::read_to_string(&out).map_err(|e| format!("Cannot read forge output: {e}"))?;
    let forge: Json =
        yaml_serde::from_str(&text).map_err(|e| format!("Cannot parse forge output: {e}"))?;
    let r = r_results(env, "commands_validator.R", r_params)?;
    let tol = tolerance(spec, "value", 1e-9);
    let mut problems = Vec::new();
    for (name, row) in r
        .get("rows")
        .and_then(Json::as_object)
        .into_iter()
        .flatten()
    {
        let line = forge
            .get("variances")
            .and_then(|v| v.get(format!("assumptions.{name}")));
        let Some(line) = line else {
            problems.push(format!("{name}: missing from forge output"));
            continue;
        };
        for key in ["variance", "variance_pct"] {
            check_opt(
                &mut problems,
                &format!("{name} {key}"),
                (json_f64(line, key), json_f64(row, key)),
                tol,
                ": missing",
            );
        }
        let exceeds = |j: &Json| j.get("exceeds_threshold").and_then(Json::as_bool);
        if exceeds(line) != exceeds(row) {
            problems.push(format!(
                "{name} exceeds_threshold: forge={:?}, R={:?}",
                exceeds(line),
                exceeds(row)
            ));
        }
    }
    let count = |j: &Json, a: &str, b: &str| j.get(a).and_then(|m| json_f64(m, b));
    check_opt(
        &mut problems,
        "alert count",
        (
            count(&forge, "metadata", "alert_count"),
            json_f64(&r, "alert_count"),
        ),
        tol,
        ": missing",
    );
    Ok(problems)
}

/// The root `forge break-even` printed for `vary`: the number in brackets
/// after `vary = ` in its text, or, where the root is its two decimals
/// exactly and has no bracket, the figure itself.
fn root_printed(text: &str, vary: &str) -> Option<f64> {
    let prefix = format!("{vary} = ");
    let after = text
        .lines()
        .find_map(|l| l.trim_start().strip_prefix(&prefix))?;
    let figure = after
        .split_once('(')
        .and_then(|(_, rest)| rest.split_once(')'))
        .map_or_else(
            || after.split_whitespace().next().unwrap_or_default(),
            |(inside, _)| inside,
        );
    figure.parse().ok()
}

/// Where `forge break-even` differs from R: the root it found must be one of
/// the roots R's `uniroot()` finds, one in each interval of the spec.
fn break_even(spec: &AnalyticsTestSpec, env: &Env, r_params: &Json) -> Result<Vec<String>, String> {
    let vary = spec
        .raw
        .get("vary")
        .and_then(yaml_serde::Value::as_str)
        .ok_or("Spec has no 'vary'")?;
    let dir = stage(&[("model.yaml", model_of(spec)?)])?;
    let model = dir.path().join("model.yaml");
    let mut args: Vec<std::ffi::OsString> = vec![
        "break-even".into(),
        model.into(),
        "--output-var".into(),
        "outputs.result".into(),
        "--vary".into(),
        vary.into(),
    ];
    for flag in ["min", "max"] {
        if let Some(bound) = spec.raw.get(flag).and_then(yaml_f64) {
            args.push(format!("--{flag}").into());
            args.push(bound.to_string().into());
        }
    }
    let output = run_forge_output(
        env.forge,
        &args.iter().map(AsRef::as_ref).collect::<Vec<_>>(),
    )?;
    let printed = String::from_utf8_lossy(&output.stdout);
    let root = root_printed(&printed, vary)
        .ok_or_else(|| format!("Cannot find the root in forge's output: {printed}"))?;
    let r = r_results(env, "commands_validator.R", r_params)?;
    let tol = tolerance(spec, "value", 1e-4);
    let roots: Vec<f64> = r
        .get("roots")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter_map(Json::as_f64)
        .collect();
    let mut problems = Vec::new();
    let closest = roots
        .iter()
        .copied()
        .min_by(|a, b| (a - root).abs().total_cmp(&(b - root).abs()));
    match closest {
        Some(r_root) => check(&mut problems, "root", root, r_root, tol),
        None => problems.push("R found no root".to_string()),
    }
    Ok(problems)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::rig::{outcome, r_answer, spec, Rig};
    use super::*;
    use crate::testing::serial;

    /// Forge's `scenarios` output for profit 400 (0.5), 1400 (0.3), -100 (0.2).
    const SCENARIOS_OUT: &str = r#"{"scenarios": [{"name": "base", "outputs": {"outputs.result": 400.0}}, {"name": "bull", "outputs": {"outputs.result": 1400.0}}, {"name": "bear", "outputs": {"outputs.result": -100.0}}], "expected_values": {"outputs.result": 600.0}, "probability_positive": {"outputs.result": 0.8}, "ranges": {"outputs.result": [-100.0, 1400.0]}}"#;
    const SCENARIOS_R: &str = r#"{"outputs": {"base": 400, "bull": 1400, "bear": -100}, "expected": 600, "probability_positive": 0.8, "low": -100, "high": 1400}"#;
    const SCENARIOS: &str = "{command: scenarios, values: {price: 10, units: 100, cost: 600}, formula: \"=assumptions.price * assumptions.units - assumptions.cost\", r_expr: \"price * units - cost\", scenarios: [{name: base, probability: 0.5, values: {price: 10}}, {name: bull, probability: 0.3, values: {price: 20}}, {name: bear, probability: 0.2, values: {price: 5}}]}";

    const VARIANCE_OUT: &str = "metadata: {alert_count: 1}\nvariances:\n  assumptions.sales: {variance: 125, variance_pct: 12.5, exceeds_threshold: true}\n  assumptions.rent: {variance: -10, variance_pct: -2, exceeds_threshold: false}\n";
    const VARIANCE_R: &str = r#"{"rows": {"sales": {"variance": 125, "variance_pct": 12.5, "exceeds_threshold": true}, "rent": {"variance": -10, "variance_pct": -2, "exceeds_threshold": false}}, "alert_count": 1}"#;
    const VARIANCE: &str = "{command: variance, threshold: 10, budget: {sales: 1000, rent: 500, skipped: x}, actual: {sales: 1125, rent: 490}}";

    const BREAK_EVEN: &str = "{command: break_even, values: {price: 8, units: 100, cost: 900}, formula: \"=assumptions.price * (100 - assumptions.price) - assumptions.cost\", r_expr: \"price * (100 - price) - cost\", vary: price, min: 0, max: 50, intervals: [[0, 50]]}";

    /// A rig whose Forge writes `out` where `$out_arg` says, after recording
    /// its command line and the files it was given.
    fn rig_writing(out: &str, out_arg: &str) -> Rig {
        Rig::new(&format!(
            "echo \"$@\" > \"$RIG/args\"\ncp \"$2\" \"$RIG/first\"\ncp \"$3\" \"$RIG/second\" 2>/dev/null\ncat > \"${out_arg}\" <<'EOF'\n{out}\nEOF"
        ))
    }

    fn run_with(rig: &Rig, validator: &str, body: &str) -> (&'static str, String) {
        let result = run(&spec(validator, body), &rig.env(false));
        let (kind, text) = outcome(&result);
        (kind, text.to_string())
    }

    const PASS: (&str, &str) = ("pass", "Forge matches the R reference");

    #[test]
    fn scenarios_are_modelled_run_and_compared() {
        let rig = rig_writing(SCENARIOS_OUT, "4");
        rig.validator(
            "commands_validator.R",
            &format!("echo \"$2\" > \"$RIG/params\"\n{}", r_answer(SCENARIOS_R)),
        );
        let (kind, text) = run_with(&rig, "commands_validator.R", SCENARIOS);
        assert_eq!((kind, text.as_str()), PASS);
        assert_eq!(
            rig.seen("first"),
            "_forge_version: \"5.0.0\"\n\nassumptions:\n  price:\n    value: 10\n    formula: null\n  units:\n    value: 100\n    formula: null\n  cost:\n    value: 600\n    formula: null\n\nscenarios:\n  base:\n    probability: 0.5\n    scalars:\n      price: 10\n  bull:\n    probability: 0.3\n    scalars:\n      price: 20\n  bear:\n    probability: 0.2\n    scalars:\n      price: 5\n\noutputs:\n  result:\n    value: null\n    formula: \"=assumptions.price * assumptions.units - assumptions.cost\"\n"
        );
        assert!(rig.seen("args").starts_with("scenarios "));
        let params: Json = serde_json::from_str(&rig.seen("params")).unwrap_or_default();
        assert_eq!(params["command"], json!("scenarios"));
        assert_eq!(params["r_expr"], json!("price * units - cost"));
        assert_eq!(params["scenarios"][1]["probability"], json!(0.3));
    }

    #[test]
    fn a_figure_that_differs_from_r_is_named() {
        let forge = SCENARIOS_OUT
            .replace("1400.0}}", "1500.0}}")
            .replace("600.0", "650.0")
            .replace("0.8", "0.5")
            .replace("[-100.0, 1400.0]", "[-90.0, 1500.0]");
        let rig = rig_writing(&forge, "4");
        rig.answer("commands_validator.R", SCENARIOS_R);
        let (kind, text) = run_with(&rig, "commands_validator.R", SCENARIOS);
        assert_eq!(kind, "fail");
        for named in [
            "bull output: forge=1500.000000, R=1400.000000",
            "expected value: forge=650.000000, R=600.000000",
            "chance of a positive output: forge=0.500000, R=0.800000",
            "lowest output: forge=-90.000000, R=-100.000000",
            "highest output: forge=1500.000000, R=1400.000000",
        ] {
            assert!(text.contains(named), "{named} not in {text}");
        }
    }

    #[test]
    fn a_figure_forge_or_r_does_not_give_is_missing() {
        let rig = rig_writing("{\"scenarios\": [{\"name\": \"base\"}, {}]}", "4");
        rig.answer("commands_validator.R", "{}");
        let (kind, text) = run_with(&rig, "commands_validator.R", SCENARIOS);
        assert_eq!(kind, "fail");
        assert_eq!(
            text,
            "base output: missing;  output: missing; expected value: missing; chance of a positive output: missing; lowest output: missing; highest output: missing"
        );
    }

    #[test]
    fn a_spec_that_cannot_be_modelled_is_an_error() {
        let rig = Rig::new("exit 0");
        let run = |body: &str| run_with(&rig, "commands_validator.R", body);
        assert_eq!(
            run("{command: scenarios}"),
            ("error", "Spec has no 'formula'".to_string())
        );
        assert_eq!(
            run("{command: scenarios, formula: \"=1\", scenarios: [{name: a}]}"),
            (
                "error",
                "A scenario needs a name and a probability".to_string()
            )
        );
        assert_eq!(
            run("{command: variance, budget: {a: 1}, actual: {a: 1}}"),
            ("error", "Spec has no 'threshold'".to_string())
        );
        assert_eq!(
            run("{command: break_even, formula: \"=1\"}"),
            ("error", "Spec has no 'vary'".to_string())
        );
        assert_eq!(
            run("{command: other}"),
            (
                "error",
                "Unknown command 'other': scenarios, variance or break_even".to_string()
            )
        );
        assert_eq!(
            run("{seed: 1}"),
            (
                "error",
                "Unknown command '': scenarios, variance or break_even".to_string()
            )
        );
    }

    #[test]
    fn a_forge_or_r_that_fails_is_an_error() {
        let rig = Rig::new("echo broken >&2; exit 2");
        for body in [SCENARIOS, VARIANCE, BREAK_EVEN] {
            let (kind, text) = run_with(&rig, "commands_validator.R", body);
            assert_eq!(kind, "error");
            assert!(text.starts_with("forge "), "{text}");
        }
        drop(rig);
        let rig = rig_writing(SCENARIOS_OUT, "4");
        rig.validator("commands_validator.R", "exit 1");
        assert_eq!(run_with(&rig, "commands_validator.R", SCENARIOS).0, "error");
    }

    #[test]
    fn a_variance_is_run_on_two_models_and_compared() {
        let rig = rig_writing(VARIANCE_OUT, "7");
        rig.answer("commands_validator.R", VARIANCE_R);
        let (kind, text) = run_with(&rig, "commands_validator.R", VARIANCE);
        assert_eq!((kind, text.as_str()), PASS);
        assert_eq!(
            rig.seen("first"),
            "_forge_version: \"5.0.0\"\n\nassumptions:\n  sales:\n    value: 1000\n    formula: null\n  rent:\n    value: 500\n    formula: null\n"
        );
        assert_eq!(
            rig.seen("second"),
            "_forge_version: \"5.0.0\"\n\nassumptions:\n  sales:\n    value: 1125\n    formula: null\n  rent:\n    value: 490\n    formula: null\n"
        );
        let args = rig.seen("args");
        assert!(args.starts_with("variance "), "{args}");
        assert!(args.contains("budget.yaml") && args.contains("actual.yaml"));
        assert!(args.contains(" --threshold 10 -o "), "{args}");
    }

    #[test]
    fn a_variance_that_differs_from_r_is_named() {
        let forge = VARIANCE_OUT
            .replace("variance: 125", "variance: 100")
            .replace("12.5", "10")
            .replace("exceeds_threshold: false", "exceeds_threshold: true")
            .replace("alert_count: 1", "alert_count: 2")
            .replace(
                "  assumptions.rent: {variance: -10, variance_pct: -2, exceeds_threshold: true}\n",
                "",
            );
        let rig = rig_writing(&forge, "7");
        rig.answer("commands_validator.R", VARIANCE_R);
        let (kind, text) = run_with(&rig, "commands_validator.R", VARIANCE);
        assert_eq!(kind, "fail");
        assert_eq!(
            text,
            "rent: missing from forge output; sales variance: forge=100.000000, R=125.000000, tolerance=0.0%; sales variance_pct: forge=10.000000, R=12.500000, tolerance=0.0%; alert count: forge=2.000000, R=1.000000, tolerance=0.0%"
        );
        drop(rig);
        let flipped = VARIANCE_OUT.replace("exceeds_threshold: false", "exceeds_threshold: true");
        let rig = rig_writing(&flipped, "7");
        rig.answer("commands_validator.R", VARIANCE_R);
        assert_eq!(
            run_with(&rig, "commands_validator.R", VARIANCE).1,
            "rent exceeds_threshold: forge=Some(true), R=Some(false)"
        );
    }

    #[test]
    fn what_r_or_the_staging_cannot_do_is_an_error_for_each_command() {
        let rig = rig_writing(VARIANCE_OUT, "7");
        let (kind, text) = run_with(&rig, "commands_validator.R", VARIANCE);
        assert_eq!(kind, "error");
        assert!(text.starts_with("R validator failed: "), "{text}");
        let rig_text = "echo '   price = 10.00 (10.0)'";
        drop(rig);
        let rig = Rig::new(rig_text);
        let (kind, text) = run_with(&rig, "commands_validator.R", BREAK_EVEN);
        assert_eq!(kind, "error");
        assert!(text.starts_with("R validator failed: "), "{text}");
        let no_formula = "{command: break_even, vary: price}";
        assert_eq!(
            run_with(&rig, "commands_validator.R", no_formula),
            ("error", "Spec has no 'formula'".to_string())
        );
        let before = std::env::temp_dir();
        std::env::set_var("TMPDIR", "/nonexistent/forge-e2e-r");
        let staged = [VARIANCE, BREAK_EVEN].map(|b| run_with(&rig, "commands_validator.R", b));
        std::env::set_var("TMPDIR", before);
        for (kind, text) in staged {
            assert_eq!(kind, "error");
            assert!(
                text.starts_with("Failed to write the models in a temp dir: "),
                "{text}"
            );
        }
    }

    #[test]
    fn a_variance_forge_wrote_badly_is_an_error() {
        let rig = Rig::new("exit 0");
        rig.answer("commands_validator.R", VARIANCE_R);
        let (kind, text) = run_with(&rig, "commands_validator.R", VARIANCE);
        assert_eq!(kind, "error");
        assert!(text.starts_with("Cannot read forge output: "), "{text}");
        drop(rig);
        let rig = rig_writing("a: [", "7");
        rig.answer("commands_validator.R", VARIANCE_R);
        let (kind, text) = run_with(&rig, "commands_validator.R", VARIANCE);
        assert_eq!(kind, "error");
        assert!(text.starts_with("Cannot parse forge output: "), "{text}");
    }

    #[test]
    fn a_break_even_is_compared_with_the_nearest_root_of_r() {
        let rig = Rig::new(
            "echo \"$@\" > \"$RIG/args\"\ncp \"$2\" \"$RIG/first\"\necho '   price = 10.00 (10.00000012) -> profit = 0'",
        );
        rig.answer("commands_validator.R", "{\"roots\": [90, 10]}");
        let (kind, text) = run_with(&rig, "commands_validator.R", BREAK_EVEN);
        assert_eq!((kind, text.as_str()), PASS);
        let args = rig.seen("args");
        assert!(args.starts_with("break-even "), "{args}");
        assert!(
            args.ends_with(" --output-var outputs.result --vary price --min 0 --max 50\n"),
            "{args}"
        );
        assert!(rig
            .seen("first")
            .ends_with("outputs:\n  result:\n    value: null\n    formula: \"=assumptions.price * (100 - assumptions.price) - assumptions.cost\"\n"));
    }

    #[test]
    fn a_break_even_far_from_every_root_of_r_fails() {
        let rig = Rig::new("echo '   price = 11.00 (11.0)'");
        rig.answer("commands_validator.R", "{\"roots\": [90, 10]}");
        let (kind, text) = run_with(&rig, "commands_validator.R", BREAK_EVEN);
        assert_eq!(kind, "fail");
        assert_eq!(text, "root: forge=11.000000, R=10.000000, tolerance=0.0%");
        drop(rig);
        let rig = Rig::new("echo '   price = 11.00 (11.0)'");
        rig.answer("commands_validator.R", "{\"roots\": []}");
        assert_eq!(
            run_with(&rig, "commands_validator.R", BREAK_EVEN),
            ("fail", "R found no root".to_string())
        );
    }

    #[test]
    fn a_break_even_without_bounds_gets_none_and_one_forge_does_not_print_is_an_error() {
        let rig = Rig::new("echo \"$@\" > \"$RIG/args\"\necho 'no root here'");
        rig.answer("commands_validator.R", "{\"roots\": [1]}");
        let body = "{command: break_even, vary: x, formula: \"=1\", intervals: [[0, 1]]}";
        let (kind, text) = run_with(&rig, "commands_validator.R", body);
        assert_eq!(kind, "error");
        assert_eq!(
            text,
            "Cannot find the root in forge's output: no root here\n"
        );
        assert!(rig.seen("args").ends_with(" --vary x\n"));
    }

    #[test]
    fn the_root_is_the_number_in_brackets_on_the_line_of_the_input() {
        let text = "Solution found in 29 iterations:\n   price = 6.00 (5.99999969024211) -> profit = -0.000031\n   units = 3.00 (3.5)\n";
        assert_eq!(root_printed(text, "price"), Some(5.999_999_690_242_11));
        assert_eq!(root_printed(text, "units"), Some(3.5));
        assert_eq!(root_printed(text, "cost"), None);
        // An exact root has no bracket: its two decimals are the root
        assert_eq!(
            root_printed("   price = 50.00 \u{2192} profit = 0", "price"),
            Some(50.0)
        );
        assert_eq!(root_printed("price = 6.00", "price"), Some(6.0));
        assert_eq!(root_printed("price = x", "price"), None);
        assert_eq!(root_printed("price = ", "price"), None);
        assert_eq!(root_printed("price = 6.00 (x)", "price"), None);
        assert_eq!(root_printed("price = 6.00 (7.0", "price"), Some(6.0));
    }

    #[test]
    fn what_is_not_a_number_is_left_out_of_a_model_and_staging_can_fail() {
        let values = raw("{a: 1, b: x, 2: 3}");
        assert_eq!(numbers(Some(&values)), [("a".to_string(), 1.0)]);
        assert_eq!(numbers(None), Vec::<(String, f64)>::new());
        assert_eq!(assumptions_of(None), "assumptions:\n");
        let _serial = serial();
        let before = std::env::temp_dir();
        std::env::set_var("TMPDIR", "/nonexistent/forge-e2e-r");
        let staged = stage(&[("a", String::new())]).map(|_| ());
        std::env::set_var("TMPDIR", before);
        assert!(staged.is_err_and(|e| e.starts_with("Failed to write the models in a temp dir: ")));
    }

    fn raw(text: &str) -> yaml_serde::Value {
        yaml_serde::from_str(text).unwrap_or_default()
    }
}
