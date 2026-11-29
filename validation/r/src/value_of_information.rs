//! The value of information (ADR-083) against R, on Forge's own draws.
//!
//! Forge simulates a model with a `decision:` and writes its figures (`-o`)
//! and its draws (`--draws`). R reads the draws and works the figures out
//! again: the EVPI with `voi::evpi`, each input's value by Forge's method
//! written again in R, and each by `voi::evppi(method = "gam")`.
//!
//! The first two are the same arithmetic, so they must agree to the
//! rounding: R's `mean` adds in extended precision and Forge's JSON has 15
//! significant digits, so they are compared within [`SAME`] of the largest
//! objective a draw has. The GAM is another estimator, so each input's
//! estimate must be within three of its standard errors of it.

use std::fs;
use std::path::Path;

use serde_json::{json, Value as Json};

use crate::analytics::{error, r_results, simulate_with_draws, skip, verdict, Env};
use crate::types::{AnalyticsTestSpec, TestResult};

/// How far two figures worked out the same way may differ, as a share of
/// the largest objective a draw has
pub const SAME: f64 = 1e-11;

/// How many of Forge's standard errors an input's estimate may be from the
/// GAM's (ADR-083, decision 8)
pub const STANDARD_ERRORS: f64 = 3.0;

/// The model a spec gives, from files of the repository.
///
/// The file `example:`, from the repository's root, with each `replace:`
/// pair applied and the file `append_file:` added on a line of its own. The
/// models are files, not text in the spec, so that their formulas are read
/// as formulas wherever the repository's YAML is.
///
/// # Errors
///
/// Returns an error if the spec has no example, or a file cannot be read.
pub fn model_of(raw: &yaml_serde::Value, root: &Path) -> Result<String, String> {
    let read = |file: &str| {
        fs::read_to_string(root.join(file)).map_err(|e| format!("Cannot read {file}: {e}"))
    };
    let example = raw
        .get("example")
        .and_then(yaml_serde::Value::as_str)
        .ok_or("The spec needs an example:")?;
    let mut text = read(example)?;
    for pair in raw
        .get("replace")
        .and_then(yaml_serde::Value::as_sequence)
        .into_iter()
        .flatten()
    {
        let from = pair.get(0).and_then(yaml_serde::Value::as_str);
        let to = pair.get(1).and_then(yaml_serde::Value::as_str);
        let (Some(from), Some(to)) = (from, to) else {
            return Err(format!("A replace: entry is two texts, not {pair:?}"));
        };
        if !text.contains(from) {
            return Err(format!("{example} has no '{from}' to replace"));
        }
        text = text.replace(from, to);
    }
    if let Some(file) = raw.get("append_file").and_then(yaml_serde::Value::as_str) {
        text = format!("{}\n{}", text.trim_end_matches('\n'), read(file)?);
    }
    Ok(text)
}

/// What the R validator is asked, from Forge's decision: the draws' file,
/// the objective, the options and the inputs Forge valued
#[must_use]
pub fn params(decision: &Json, draws: &Path) -> Json {
    let names = |list: &Json, key: &str| -> Vec<Json> {
        list.as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| item.get(key).cloned())
            .collect()
    };
    json!({
        "draws": draws.to_string_lossy(),
        "objective": decision["objective"],
        "minimize": decision["goal"] == "minimize",
        "options": names(&decision["options"], "name"),
        "inputs": names(&decision["inputs"]["values"], "input"),
    })
}

fn number(value: &Json) -> f64 {
    value.as_f64().unwrap_or(f64::NAN)
}

/// A line saying how `forge` and `r` differ, when they are more than `near`
/// apart or either is not a number
fn apart(label: &str, forge: &Json, r: &Json, near: f64) -> Option<String> {
    let (f, r) = (number(forge), number(r));
    ((f - r).abs() > near || f.is_nan() || r.is_nan())
        .then(|| format!("{label}: Forge {f}, R {r}, apart by more than {near:.1e}"))
}

/// Where Forge's decision and R's figures disagree, each said in a line
#[must_use]
pub fn problems(decision: &Json, r: &Json) -> Vec<String> {
    let mut problems = Vec::new();
    let near = number(&r["scale"]).max(1.0) * SAME;
    problems.extend(apart("runs", &decision["runs"], &r["runs"], near));
    problems.extend(apart(
        "EVPI (voi::evpi)",
        &decision["evpi"]["value"],
        &r["evpi"],
        near,
    ));
    let empty = Vec::new();
    let forge_inputs = decision["inputs"]["values"].as_array().unwrap_or(&empty);
    let r_inputs = r["inputs"].as_array().unwrap_or(&empty);
    if forge_inputs.len() != r_inputs.len() {
        problems.push(format!(
            "Forge valued {} inputs and R {}",
            forge_inputs.len(),
            r_inputs.len()
        ));
    }
    for (forge, r) in forge_inputs.iter().zip(r_inputs) {
        let name = forge["input"].as_str().unwrap_or_default();
        if forge["input"] != r["input"] {
            problems.push(format!("Forge's {name} is R's {}", r["input"]));
            continue;
        }
        for key in ["grouped_by", "groups"] {
            if forge[key] != r[key] {
                problems.push(format!(
                    "{name}: {key} {} in Forge, {} in R",
                    forge[key], r[key]
                ));
            }
        }
        for key in ["estimate", "standard_error"] {
            problems.extend(apart(&format!("{name} {key}"), &forge[key], &r[key], near));
        }
        let (estimate, error, gam) = (
            number(&forge["estimate"]),
            number(&forge["standard_error"]),
            number(&r["gam"]),
        );
        let within = STANDARD_ERRORS.mul_add(error, near);
        if (estimate - gam).abs() > within || gam.is_nan() {
            problems.push(format!(
                "{name}: Forge {estimate} and voi's GAM {gam} are more than three standard \
                 errors ({error}) apart"
            ));
        }
    }
    problems
}

/// Where Forge's lists of inputs differ from the spec's: `inputs` (those
/// valued, largest first), `not_read` and `not_checked`, each when the spec
/// gives it
#[must_use]
pub fn listed_problems(raw: &yaml_serde::Value, decision: &Json) -> Vec<String> {
    let mut problems = Vec::new();
    for (key, forge) in [
        ("inputs", decision["inputs"]["values"].clone()),
        ("not_read", decision["inputs"]["not_read"].clone()),
        ("not_checked", decision["inputs"]["not_checked"].clone()),
    ] {
        let Some(expected) = raw.get(key) else {
            continue;
        };
        let expected = serde_json::to_value(expected).unwrap_or_default();
        let forge: Vec<Json> = forge
            .as_array()
            .into_iter()
            .flatten()
            .map(|item| item.get("input").cloned().unwrap_or_else(|| item.clone()))
            .collect();
        if Json::Array(forge.clone()) != expected {
            problems.push(format!("{key}: Forge has {forge:?}, the spec {expected}"));
        }
    }
    problems
}

/// Runs the spec: Forge's figures and draws, then R's on those draws
#[must_use]
pub fn run(spec: &AnalyticsTestSpec, env: &Env) -> TestResult {
    if env.expected_only {
        return skip(spec, "It needs R's voi, and --expected-only runs no R");
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let model = match model_of(&spec.raw, &root) {
        Ok(model) => model,
        Err(e) => return error(spec, e),
    };
    let decided = simulate_with_draws(env, &model).and_then(|(json, draws, _dir)| {
        let decision = json["monte_carlo_results"]["decision"].clone();
        let r = r_results(
            env,
            "value_of_information_validator.R",
            &params(&decision, &draws),
        )?;
        Ok((decision, r))
    });
    match decided {
        Ok((decision, r)) => verdict(
            spec,
            &[
                listed_problems(&spec.raw, &decision),
                problems(&decision, &r),
            ]
            .concat(),
            &format!(
                "EVPI {} and {} inputs' values as R has them",
                decision["evpi"]["value"],
                decision["inputs"]["values"].as_array().map_or(0, Vec::len)
            ),
        ),
        Err(e) => error(spec, format!("{e}\nmodel:\n{model}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(text: &str) -> yaml_serde::Value {
        yaml_serde::from_str(text).unwrap()
    }

    #[test]
    fn a_model_is_written_out_or_an_example_changed() {
        let _serial = crate::testing::serial();
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("m.yaml"), "a: 1\nb: 2\n").unwrap();
        fs::write(dir.path().join("more.yaml"), "c: 4\n").unwrap();
        let model = |text: &str| model_of(&raw(text), dir.path());
        assert_eq!(
            model("example: m.yaml\nreplace: [[\"a: 1\", \"a: 3\"]]\nappend_file: more.yaml"),
            Ok("a: 3\nb: 2\nc: 4\n".to_string())
        );
        assert!(model("example: m.yaml\nappend_file: none.yaml")
            .is_err_and(|e| e.starts_with("Cannot read none.yaml")));
        assert_eq!(model("example: m.yaml"), Ok("a: 1\nb: 2\n".to_string()));
        assert_eq!(
            model("name: x"),
            Err("The spec needs an example:".to_string())
        );
        assert!(model("example: none.yaml").is_err_and(|e| e.starts_with("Cannot read none.yaml")));
        assert_eq!(
            model("example: m.yaml\nreplace: [[\"z\", \"y\"]]"),
            Err("m.yaml has no 'z' to replace".to_string())
        );
        assert!(model("example: m.yaml\nreplace: [\"z\"]")
            .is_err_and(|e| e.starts_with("A replace: entry is two texts")));
    }

    fn decision() -> Json {
        json!({
            "objective": "season.profit",
            "goal": "maximize",
            "runs": 1000,
            "options": [{"name": "open"}, {"name": "closed"}],
            "evpi": {"value": 1500.0},
            "inputs": {"values": [
                {"input": "stall.weather", "estimate": 1500.0, "standard_error": 47.0,
                 "grouped_by": "value", "groups": 2},
                {"input": "stall.cost", "estimate": -24.0, "standard_error": 22.0,
                 "grouped_by": "rank", "groups": 20},
            ]},
        })
    }

    fn r() -> Json {
        json!({
            "runs": 1000,
            "evpi": 1_500.000_000_001,
            "scale": 5200.0,
            "inputs": [
                {"input": "stall.weather", "estimate": 1500.0, "standard_error": 47.0,
                 "grouped_by": "value", "groups": 2, "gam": 1_499.999_999_999_998},
                {"input": "stall.cost", "estimate": -24.0, "standard_error": 22.0,
                 "grouped_by": "rank", "groups": 20, "gam": 0.0},
            ],
        })
    }

    #[test]
    fn the_params_name_the_draws_the_options_and_the_inputs() {
        let p = params(&decision(), Path::new("/d.csv"));
        assert_eq!(
            p,
            json!({"draws": "/d.csv", "objective": "season.profit", "minimize": false,
                   "options": ["open", "closed"], "inputs": ["stall.weather", "stall.cost"]})
        );
        let mut low = decision();
        low["goal"] = json!("minimize");
        assert_eq!(params(&low, Path::new("/d.csv"))["minimize"], true);
    }

    #[test]
    fn figures_that_agree_have_no_problem() {
        assert_eq!(problems(&decision(), &r()), Vec::<String>::new());
    }

    #[test]
    fn each_disagreement_is_a_problem() {
        let mut far = r();
        far["evpi"] = json!(1500.1);
        far["inputs"][0]["groups"] = json!(3);
        far["inputs"][1]["standard_error"] = json!("none");
        far["inputs"][1]["gam"] = json!(50.0);
        assert_eq!(
            problems(&decision(), &far),
            [
                "EVPI (voi::evpi): Forge 1500, R 1500.1, apart by more than 5.2e-8",
                "stall.weather: groups 2 in Forge, 3 in R",
                "stall.cost standard_error: Forge 22, R NaN, apart by more than 5.2e-8",
                "stall.cost: Forge -24 and voi's GAM 50 are more than three standard errors (22) \
                 apart",
            ]
        );
        let mut other = r();
        other["inputs"][0]["input"] = json!("stall.rain");
        other["inputs"].as_array_mut().unwrap().push(json!({}));
        assert_eq!(
            problems(&decision(), &other),
            [
                "Forge valued 2 inputs and R 3",
                "Forge's stall.weather is R's \"stall.rain\"",
            ]
        );
        assert_eq!(
            problems(&decision(), &json!({})),
            [
                "runs: Forge 1000, R NaN, apart by more than 1.0e-11",
                "EVPI (voi::evpi): Forge 1500, R NaN, apart by more than 1.0e-11",
                "Forge valued 2 inputs and R 0",
            ]
        );
    }

    #[test]
    fn the_inputs_forge_values_are_those_the_spec_lists() {
        let mut d = decision();
        d["inputs"]["not_read"] = json!(["stall.rain"]);
        d["inputs"]["not_checked"] = json!([]);
        let spec =
            raw("inputs: [stall.weather, stall.cost]\nnot_read: [stall.rain]\nnot_checked: []");
        assert_eq!(listed_problems(&spec, &d), Vec::<String>::new());
        assert_eq!(listed_problems(&raw("name: x"), &d), Vec::<String>::new());
        let wrong = raw("inputs: [stall.cost]\nnot_read: []");
        assert_eq!(
            listed_problems(&wrong, &d),
            [
                "inputs: Forge has [String(\"stall.weather\"), String(\"stall.cost\")], the spec \
                 [\"stall.cost\"]",
                "not_read: Forge has [String(\"stall.rain\")], the spec []",
            ]
        );
    }

    const STALL: &str = "{example: validation/r/tests/analytics/value_of_information/stall.yaml, inputs: [stall.weather, stall.cost]}";

    /// A rig whose Forge simulates `decision()` and writes a file of draws
    fn simulating() -> crate::analytics::rig::Rig {
        let out = json!({"monte_carlo_results": {"decision": decision()}});
        crate::analytics::rig::Rig::new(&format!("printf '%s' '{out}' > \"$4\"\nprintf x > \"$6\""))
    }

    fn run_with(
        rig: &crate::analytics::rig::Rig,
        body: &str,
        expected_only: bool,
    ) -> (&'static str, String) {
        let spec = crate::analytics::rig::spec("value_of_information_validator.R", body);
        let result = run(&spec, &rig.env(expected_only));
        let (kind, text) = crate::analytics::rig::outcome(&result);
        (kind, text.to_string())
    }

    #[test]
    fn figures_that_r_works_out_the_same_pass() {
        let rig = simulating();
        rig.answer("value_of_information_validator.R", &r().to_string());
        assert_eq!(
            run_with(&rig, STALL, false),
            (
                "pass",
                "EVPI 1500.0 and 2 inputs' values as R has them".to_string()
            )
        );
    }

    #[test]
    fn figures_that_r_works_out_otherwise_or_a_list_that_differs_fail() {
        let rig = simulating();
        let mut far = r();
        far["evpi"] = json!(1500.1);
        rig.answer("value_of_information_validator.R", &far.to_string());
        let (kind, text) = run_with(&rig, STALL, false);
        assert_eq!(kind, "fail");
        assert!(
            text.starts_with("EVPI (voi::evpi): Forge 1500, R 1500.1"),
            "{text}"
        );
        let listed = STALL.replace("[stall.weather, stall.cost]", "[stall.cost]");
        let (kind, text) = run_with(&rig, &listed, false);
        assert_eq!(kind, "fail");
        assert!(text.starts_with("inputs: Forge has "), "{text}");
    }

    #[test]
    fn without_r_a_model_that_cannot_be_read_or_a_forge_that_fails_it_is_not_run() {
        let rig = simulating();
        assert_eq!(
            run_with(&rig, STALL, true),
            (
                "skip",
                "It needs R's voi, and --expected-only runs no R".to_string()
            )
        );
        assert_eq!(
            run_with(&rig, "{seed: 1}", false),
            ("error", "The spec needs an example:".to_string())
        );
        let (kind, text) = run_with(&rig, "{example: no/such/file.yaml}", false);
        assert_eq!(kind, "error");
        assert!(
            text.starts_with("Cannot read no/such/file.yaml: "),
            "{text}"
        );
        // A rig holds the lock of the tests: the first goes before the next
        drop(rig);
        let failing = crate::analytics::rig::Rig::new("echo broken >&2\nexit 1");
        let (kind, text) = run_with(&failing, STALL, false);
        assert_eq!(kind, "error");
        assert!(
            text.starts_with("forge simulate failed: broken\n\nmodel:\n"),
            "{text}"
        );
    }

    #[test]
    fn an_r_that_fails_is_an_error_that_shows_the_model() {
        let rig = simulating();
        rig.validator(
            "value_of_information_validator.R",
            "echo '{\"validator\":\"v\",\"success\":false,\"error\":\"no voi\"}'",
        );
        let (kind, text) = run_with(&rig, STALL, false);
        assert_eq!(kind, "error");
        assert!(
            text.starts_with("R returned error: no voi\nmodel:\n"),
            "{text}"
        );
    }
}
