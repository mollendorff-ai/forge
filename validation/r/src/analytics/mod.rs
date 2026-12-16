//! Category runners for the analytics specs (bootstrap, tornado, ...).
//!
//! Each runner turns a spec into a Forge model, runs the Forge command, runs
//! the matching R validator, and compares the two. Forge's answer always comes
//! from the real binary; R's answer comes from the validator script.
//!
//! This file has what the runners share. Each category is a module of its own.

mod bayesian;
mod bootstrap;
mod commands;
mod decision_tree;
mod real_options;
mod sensitivity;
mod tornado;

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value as Json;

use crate::r_validator::{validate_with_json, RConfig};
use crate::stats::within_tolerance;
use crate::types::{AnalyticsTestSpec, TestResult};

/// What a runner needs to run a test.
pub struct Env<'a> {
    pub forge: &'a Path,
    pub r: &'a RConfig,
    /// Compare Forge with the spec's `r_expected` values and do not run R.
    /// The decision tree, real options and Bayesian runners use this, for
    /// machines without the R packages data.tree, derivmkts and bnlearn.
    pub expected_only: bool,
}

/// Runs the runner for the spec's validator, or `None` when the spec belongs
/// to another category.
#[must_use]
pub fn run(spec: &AnalyticsTestSpec, env: &Env) -> Option<TestResult> {
    match spec.r_validator.as_deref() {
        Some("bootstrap_validator.R") => Some(bootstrap::run(spec, env)),
        Some("tornado_validator.R") => Some(tornado::run(spec, env)),
        Some("sensitivity_validator.R") => Some(sensitivity::run(spec, env)),
        Some("decision_tree_validator.R") => Some(decision_tree::run(spec, env)),
        Some("real_options_validator.R") => Some(real_options::run(spec, env)),
        Some("bayesian_validator.R") => Some(bayesian::run(spec, env)),
        Some("commands_validator.R") => Some(commands::run(spec, env)),
        Some("sampling_validator.R") => Some(crate::sampling::run(spec, env)),
        Some("value_of_information_validator.R") => {
            Some(crate::value_of_information::run(spec, env))
        },
        _ => None,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Helpers
// ─────────────────────────────────────────────────────────────────────────────

fn pass(spec: &AnalyticsTestSpec, details: String) -> TestResult {
    TestResult::Pass {
        name: spec.name.clone(),
        details,
    }
}

fn fail(spec: &AnalyticsTestSpec, reason: String) -> TestResult {
    TestResult::Fail {
        name: spec.name.clone(),
        reason,
    }
}

pub(crate) fn error(spec: &AnalyticsTestSpec, error: String) -> TestResult {
    TestResult::Error {
        name: spec.name.clone(),
        error,
    }
}

pub(crate) fn skip(spec: &AnalyticsTestSpec, reason: &str) -> TestResult {
    TestResult::Skip {
        name: spec.name.clone(),
        reason: reason.to_string(),
    }
}

/// Reads a number from a YAML value.
fn yaml_f64(value: &yaml_serde::Value) -> Option<f64> {
    value.as_f64()
}

/// Reads a list of numbers from a YAML value.
fn yaml_f64_list(value: &yaml_serde::Value) -> Option<Vec<f64>> {
    value.as_sequence()?.iter().map(yaml_f64).collect()
}

/// Reads a list of strings from a YAML value, leaving out what is not one.
fn string_list(value: Option<&yaml_serde::Value>) -> Vec<String> {
    value
        .and_then(|v| v.as_sequence())
        .map(|s| {
            s.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// Tolerance from the spec, or a default.
fn tolerance(spec: &AnalyticsTestSpec, key: &str, default: f64) -> f64 {
    spec.raw
        .get("tolerance")
        .and_then(|t| t.get(key))
        .and_then(yaml_f64)
        .unwrap_or(default)
}

/// Runs a Forge command and returns what it printed, or an error with its
/// output when it fails.
pub(crate) fn run_forge_output(forge: &Path, args: &[&OsStr]) -> Result<Output, String> {
    let output = Command::new(forge)
        .args(args)
        .output()
        .map_err(|e| format!("Failed to run forge: {e}"))?;
    if output.status.success() {
        Ok(output)
    } else {
        Err(format!(
            "forge {} failed: {}{}",
            args.first()
                .map(|a| a.to_string_lossy())
                .unwrap_or_default(),
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        ))
    }
}

/// Runs a Forge command and returns an error with its output on failure.
pub(crate) fn run_forge(forge: &Path, args: &[&OsStr]) -> Result<(), String> {
    run_forge_output(forge, args).map(drop)
}

/// Compares two numbers with a relative tolerance and records a problem if they differ.
fn check(problems: &mut Vec<String>, label: &str, forge: f64, r: f64, tol: f64) {
    if !within_tolerance(forge, r, tol) {
        problems.push(format!(
            "{label}: forge={forge:.6}, R={r:.6}, tolerance={:.1}%",
            tol * 100.0
        ));
    }
}

/// Like `check`, for two numbers that may be missing: a missing one is a
/// problem, `label` and then `missing`.
fn check_opt(
    problems: &mut Vec<String>,
    label: &str,
    values: (Option<f64>, Option<f64>),
    tol: f64,
    missing: &str,
) {
    match values {
        (Some(forge), Some(r)) => check(problems, label, forge, r, tol),
        _ => problems.push(format!("{label}{missing}")),
    }
}

fn json_f64(value: &Json, key: &str) -> Option<f64> {
    value.get(key).and_then(Json::as_f64)
}

/// The term of a linear or multiplicative model for an input and its coefficient.
fn model_term(model_kind: &str, name: &str, coefficient: f64) -> String {
    if model_kind == "multiplicative" {
        format!("(assumptions.{name} ^ ({coefficient}))")
    } else {
        format!("(assumptions.{name} * ({coefficient}))")
    }
}

/// The terms of a linear or multiplicative model, as one expression.
fn model_expression(model_kind: &str, terms: &[String]) -> String {
    let joiner = if model_kind == "multiplicative" {
        " * "
    } else {
        " + "
    };
    terms.join(joiner)
}

// ─────────────────────────────────────────────────────────────────────────────
// Shared plumbing for model-based categories
// ─────────────────────────────────────────────────────────────────────────────

/// A temporary folder with the model in it as `model.yaml`.
fn stage_model(model: &str) -> Result<tempfile::TempDir, String> {
    tempfile::tempdir()
        .and_then(|dir| fs::write(dir.path().join("model.yaml"), model).map(|()| dir))
        .map_err(|e| format!("Failed to write the model in a temp dir: {e}"))
}

/// Runs `forge <command> model.yaml -o out.json` on a model and returns the JSON.
fn forge_json(env: &Env, command: &str, model: &str) -> Result<Json, String> {
    forge_json_with(env, command, model, &[])
}

/// Like `forge_json`, with extra command-line arguments after the model path.
/// Some commands write YAML to the output file, so YAML is accepted too.
pub(crate) fn forge_json_with(
    env: &Env,
    command: &str,
    model: &str,
    extra: &[String],
) -> Result<Json, String> {
    forge_json_in(env, &stage_model(model)?, command, extra)
}

/// What `forge simulate --draws` gives for a model: its JSON, and the file
/// it wrote its draws to, in the folder that is returned with them (the draws
/// are gone when it is dropped).
pub(crate) fn simulate_with_draws(
    env: &Env,
    model: &str,
) -> Result<(Json, PathBuf, tempfile::TempDir), String> {
    let dir = stage_model(model)?;
    let draws = dir.path().join("draws.csv");
    let extra = ["--draws".to_string(), draws.display().to_string()];
    let json = forge_json_in(env, &dir, "simulate", &extra)?;
    Ok((json, draws, dir))
}

/// Runs `forge <command> model.yaml -o out.json` on the model in `model_dir`.
fn forge_json_in(
    env: &Env,
    model_dir: &tempfile::TempDir,
    command: &str,
    extra: &[String],
) -> Result<Json, String> {
    let model_path = model_dir.path().join("model.yaml");
    let out_path = model_dir.path().join("out.json");
    let mut args: Vec<&OsStr> = vec![
        command.as_ref(),
        model_path.as_os_str(),
        "-o".as_ref(),
        out_path.as_os_str(),
    ];
    args.extend(extra.iter().map(|a| a.as_ref() as &OsStr));
    run_forge(env.forge, &args)?;
    let text =
        fs::read_to_string(&out_path).map_err(|e| format!("Cannot read forge output: {e}"))?;
    serde_json::from_str(&text)
        .or_else(|_| yaml_serde::from_str::<Json>(&text))
        .map_err(|e| format!("Cannot parse forge output: {e}"))
}

/// Runs an R validator and returns its `results` object.
pub(crate) fn r_results(env: &Env, validator: &str, params: &Json) -> Result<Json, String> {
    match validate_with_json(validator, params, env.r) {
        Ok(r) if r.success => Ok(r.results.unwrap_or(Json::Null)),
        Ok(r) => Err(format!("R returned error: {}", r.error.unwrap_or_default())),
        Err(e) => Err(format!("R validator failed: {e}")),
    }
}

/// Converts a YAML value from a spec to JSON.
fn to_json(value: &yaml_serde::Value) -> Json {
    serde_json::to_value(value).unwrap_or(Json::Null)
}

/// Turns a list of problems into a pass or fail.
pub(crate) fn verdict(spec: &AnalyticsTestSpec, problems: &[String], ok: &str) -> TestResult {
    if problems.is_empty() {
        pass(spec, ok.to_string())
    } else {
        fail(spec, problems.join("; "))
    }
}

/// What the tests of the runners share: a stand-in Forge, a stand-in R, and
/// the specs and results to hand them.
#[cfg(test)]
pub(crate) mod rig {
    use std::path::PathBuf;

    use super::Env;
    use crate::r_validator::RConfig;
    use crate::testing::{script, serial};
    use crate::types::{load_analytics_tests, AnalyticsTestSpec, TestResult};

    /// A Forge and an R that are shell scripts in a folder of their own.
    /// `$RIG` in a script is that folder. Holds the lock of `serial` while it
    /// lives.
    pub struct Rig {
        pub dir: tempfile::TempDir,
        pub forge: PathBuf,
        pub r: RConfig,
        _serial: Box<dyn std::any::Any>,
    }

    impl Rig {
        /// A rig whose Forge runs `forge_body`, which is given the command
        /// line of a runner: `$1` is the command, `$2` the model, and for
        /// most commands `$4` is where it writes its answer.
        pub fn new(forge_body: &str) -> Self {
            let guard: Box<dyn std::any::Any> = Box::new(serial());
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().display().to_string();
            let forge = script(dir.path(), "forge", &forge_body.replace("$RIG", &root));
            std::fs::create_dir(dir.path().join("validators")).unwrap();
            let r = RConfig {
                rscript_bin: PathBuf::from("sh"),
                validators_dir: dir.path().join("validators"),
                timeout: std::time::Duration::from_secs(30),
            };
            Self {
                dir,
                forge,
                r,
                _serial: guard,
            }
        }

        /// Adds the validator `name`, a shell script run as `sh name --json
        /// <parameters>`: `$2` is the parameters.
        pub fn validator(&self, name: &str, body: &str) {
            let root = self.dir.path().display().to_string();
            std::fs::write(
                self.r.validators_dir.join(name),
                body.replace("$RIG", &root),
            )
            .unwrap();
        }

        /// Adds the validator `name`, which answers with `results`.
        pub fn answer(&self, name: &str, results: &str) {
            self.validator(name, &r_answer(results));
        }

        pub fn env(&self, expected_only: bool) -> Env<'_> {
            Env {
                forge: &self.forge,
                r: &self.r,
                expected_only,
            }
        }

        /// What a script wrote to the file `name` in the rig's folder.
        pub fn seen(&self, name: &str) -> String {
            std::fs::read_to_string(self.dir.path().join(name)).unwrap_or_default()
        }
    }

    /// The script body that writes `json` to the output path Forge is given.
    pub fn writes(json: &str) -> String {
        format!("cat > \"$4\" <<'EOF'\n{json}\nEOF")
    }

    /// The script body that records the command line and the model, then
    /// writes `json` to the output path.
    pub fn records_and_writes(json: &str) -> String {
        format!(
            "echo \"$@\" > \"$RIG/args\"\ncp \"$2\" \"$RIG/model\"\n{}",
            writes(json)
        )
    }

    /// The script body of a validator that answers with `results`.
    pub fn r_answer(results: &str) -> String {
        format!("cat <<'EOF'\n{{\"validator\":\"v\",\"success\":true,\"results\":{results}}}\nEOF")
    }

    /// The test `t` of a spec file whose validator is `validator`, its text
    /// the YAML `body`.
    pub fn spec(validator: &str, body: &str) -> AnalyticsTestSpec {
        let file = format!("_r_validator: \"{validator}\"\ntests:\n  t: {body}\n");
        let mut specs = load_analytics_tests(&file).unwrap_or_default();
        assert_eq!(specs.len(), 1, "{file}");
        specs.remove(0)
    }

    /// What a result says, as its kind and its text.
    pub fn outcome(result: &TestResult) -> (&'static str, &str) {
        match result {
            TestResult::Pass { details, .. } => ("pass", details),
            TestResult::Fail { reason, .. } => ("fail", reason),
            TestResult::Error { error, .. } => ("error", error),
            TestResult::Skip { reason, .. } => ("skip", reason),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::json;

    use super::rig::{outcome, spec, writes, Rig};
    use super::*;

    fn raw(text: &str) -> yaml_serde::Value {
        yaml_serde::from_str(text).unwrap_or_default()
    }

    #[test]
    fn a_result_is_named_for_its_spec() {
        let s = spec("x.R", "{seed: 1}");
        assert_eq!(outcome(&pass(&s, "fine".to_string())), ("pass", "fine"));
        assert_eq!(outcome(&fail(&s, "bad".to_string())), ("fail", "bad"));
        assert_eq!(outcome(&error(&s, "oops".to_string())), ("error", "oops"));
        assert_eq!(outcome(&skip(&s, "later")), ("skip", "later"));
        assert_eq!(pass(&s, String::new()).name(), "t");
        assert_eq!(skip(&s, "").name(), "t");
    }

    #[test]
    fn a_verdict_passes_without_problems_and_fails_with_them_all() {
        let s = spec("x.R", "{seed: 1}");
        assert_eq!(outcome(&verdict(&s, &[], "all good")), ("pass", "all good"));
        let problems = ["a".to_string(), "b".to_string()];
        assert_eq!(
            outcome(&verdict(&s, &problems, "all good")),
            ("fail", "a; b")
        );
    }

    #[test]
    fn numbers_and_lists_are_read_from_yaml() {
        assert_eq!(yaml_f64(&raw("1.5")), Some(1.5));
        assert_eq!(yaml_f64(&raw("one")), None);
        assert_eq!(yaml_f64_list(&raw("[1, 2.5]")), Some(vec![1.0, 2.5]));
        assert_eq!(yaml_f64_list(&raw("[1, x]")), None);
        assert_eq!(yaml_f64_list(&raw("1")), None);
        let strings = raw("[a, 1, b]");
        assert_eq!(string_list(Some(&strings)), ["a", "b"]);
        assert_eq!(string_list(Some(&raw("a"))), Vec::<String>::new());
        assert_eq!(string_list(None), Vec::<String>::new());
    }

    #[test]
    fn a_tolerance_is_the_specs_or_the_default() {
        let s = spec("x.R", "{tolerance: {mean: 0.5}}");
        assert_eq!(tolerance(&s, "mean", 0.1).to_bits(), 0.5_f64.to_bits());
        assert_eq!(tolerance(&s, "std", 0.1).to_bits(), 0.1_f64.to_bits());
        let none = spec("x.R", "{seed: 1}");
        assert_eq!(tolerance(&none, "mean", 0.2).to_bits(), 0.2_f64.to_bits());
    }

    #[test]
    fn a_number_outside_its_tolerance_is_a_problem_and_a_missing_one_too() {
        let mut problems = Vec::new();
        check(&mut problems, "x", 1.0, 1.0005, 0.001);
        assert_eq!(problems, Vec::<String>::new());
        check(&mut problems, "x", 1.0, 2.0, 0.05);
        assert_eq!(problems, ["x: forge=1.000000, R=2.000000, tolerance=5.0%"]);
        let mut problems = Vec::new();
        check_opt(&mut problems, "y", (Some(1.0), Some(1.0)), 0.1, " missing");
        check_opt(&mut problems, "y", (None, Some(1.0)), 0.1, " missing");
        check_opt(&mut problems, "z", (Some(1.0), None), 0.1, ": missing");
        assert_eq!(problems, ["y missing", "z: missing"]);
    }

    #[test]
    fn json_numbers_are_read_by_key() {
        assert_eq!(json_f64(&json!({"a": 2.5}), "a"), Some(2.5));
        assert_eq!(json_f64(&json!({"a": "x"}), "a"), None);
        assert_eq!(json_f64(&json!({}), "a"), None);
    }

    #[test]
    fn a_linear_model_adds_its_terms_and_a_multiplicative_one_multiplies() {
        assert_eq!(model_term("linear", "x", 2.0), "(assumptions.x * (2))");
        assert_eq!(
            model_term("multiplicative", "x", 0.5),
            "(assumptions.x ^ (0.5))"
        );
        let terms = ["a".to_string(), "b".to_string()];
        assert_eq!(model_expression("linear", &terms), "a + b");
        assert_eq!(model_expression("multiplicative", &terms), "a * b");
        assert_eq!(model_expression("linear", &[]), "");
    }

    #[test]
    fn a_yaml_value_becomes_json_unless_json_cannot_hold_it() {
        assert_eq!(to_json(&raw("{a: [1, x]}")), json!({"a": [1, "x"]}));
        assert_eq!(to_json(&raw("? [1, 2]\n: a")), Json::Null);
    }

    #[test]
    fn forge_is_run_with_its_arguments_and_its_failure_is_reported() {
        let rig = Rig::new("echo \"$@\" > \"$RIG/args\"\nif [ \"$1\" = bad ]; then echo no >&2; echo out; exit 3; fi");
        let args = ["tornado".as_ref(), "m.yaml".as_ref()];
        assert_eq!(run_forge(&rig.forge, &args), Ok(()));
        assert_eq!(rig.seen("args"), "tornado m.yaml\n");
        let output = run_forge_output(&rig.forge, &args);
        assert_eq!(output.map(|o| o.stdout), Ok(Vec::new()));
        assert_eq!(
            run_forge(&rig.forge, &["bad".as_ref()]),
            Err("forge bad failed: no\nout\n".to_string())
        );
        assert_eq!(run_forge(&rig.forge, &[]), Ok(()));
        assert_eq!(
            run_forge(Path::new("/nonexistent/forge"), &args),
            Err("Failed to run forge: No such file or directory (os error 2)".to_string())
        );
    }

    #[test]
    fn forge_json_gives_what_forge_wrote_as_json_or_yaml() {
        let rig = Rig::new(&format!(
            "echo \"$@\" > \"$RIG/args\"\ncp \"$2\" \"$RIG/model\"\nif [ \"$1\" = yaml ]; then printf 'a: 1\\nb: [2, 3]\\n' > \"$4\"; exit 0; fi\n{}",
            writes("{\"a\": 1}")
        ));
        let env = rig.env(false);
        assert_eq!(forge_json(&env, "json", "the model"), Ok(json!({"a": 1})));
        assert_eq!(rig.seen("model"), "the model");
        assert!(rig.seen("args").starts_with("json "));
        assert!(rig.seen("args").ends_with("/out.json\n"));
        assert_eq!(
            forge_json(&env, "yaml", "m"),
            Ok(json!({"a": 1, "b": [2, 3]}))
        );
        let extra = ["-q".to_string(), "x".to_string()];
        assert_eq!(
            forge_json_with(&env, "json", "m", &extra),
            Ok(json!({"a": 1}))
        );
        assert!(rig.seen("args").ends_with("/out.json -q x\n"));
    }

    #[test]
    fn forge_json_says_what_went_wrong() {
        let rig = Rig::new(
            "case \"$1\" in\n  fails) echo broken >&2; exit 1;;\n  nothing) ;;\n  garbage) echo '[1, 2' > \"$4\";;\nesac",
        );
        let env = rig.env(false);
        assert_eq!(
            forge_json(&env, "fails", "m"),
            Err("forge fails failed: broken\n".to_string())
        );
        let unread = forge_json(&env, "nothing", "m");
        assert!(unread.is_err_and(|e| e.starts_with("Cannot read forge output: ")));
        let unparsed = forge_json(&env, "garbage", "m");
        assert!(unparsed.is_err_and(|e| e.starts_with("Cannot parse forge output: ")));
    }

    #[test]
    fn a_model_that_cannot_be_staged_is_an_error() {
        let rig = Rig::new("exit 0");
        let env = rig.env(false);
        let before = std::env::temp_dir();
        std::env::set_var("TMPDIR", "/nonexistent/forge-e2e-r");
        let staged = forge_json(&env, "tornado", "m");
        std::env::set_var("TMPDIR", before);
        assert!(staged.is_err_and(|e| e.starts_with("Failed to write the model in a temp dir: ")));
    }

    #[test]
    fn r_gives_its_results_or_says_why_not() {
        let rig = Rig::new("exit 0");
        rig.answer("ok.R", "{\"x\": 1}");
        rig.validator("nothing.R", "echo '{\"validator\":\"v\",\"success\":true}'");
        rig.validator(
            "refuses.R",
            "echo '{\"validator\":\"v\",\"success\":false,\"error\":\"no package\"}'",
        );
        rig.validator("silent.R", "echo '{\"validator\":\"v\",\"success\":false}'");
        rig.validator("crashes.R", "echo boom >&2; exit 2");
        rig.validator("garbage.R", "echo not json");
        let env = rig.env(false);
        let params = json!({});
        assert_eq!(r_results(&env, "ok.R", &params), Ok(json!({"x": 1})));
        assert_eq!(r_results(&env, "nothing.R", &params), Ok(Json::Null));
        assert_eq!(
            r_results(&env, "refuses.R", &params),
            Err("R returned error: no package".to_string())
        );
        assert_eq!(
            r_results(&env, "silent.R", &params),
            Err("R returned error: ".to_string())
        );
        assert_eq!(
            r_results(&env, "crashes.R", &params),
            Err("R returned error: R script failed (exit 2): boom".to_string())
        );
        let unparsed = r_results(&env, "garbage.R", &params);
        assert!(unparsed.is_err_and(|e| e.starts_with("R validator failed: ")));
    }

    #[test]
    fn each_validator_has_its_runner_and_another_has_none() {
        let rig = Rig::new("exit 0");
        let env = rig.env(true);
        let cases = [
            ("bootstrap_validator.R", "Spec has no numeric 'data' list"),
            ("tornado_validator.R", "Spec has no 'variables' list"),
            ("sensitivity_validator.R", "Spec has no usable base_values"),
            ("decision_tree_validator.R", "Spec has no 'tree'"),
            ("real_options_validator.R", "Spec needs S and K"),
            ("bayesian_validator.R", "Spec has no 'network'"),
            (
                "commands_validator.R",
                "Unknown command '': scenarios, variance or break_even",
            ),
        ];
        for (validator, message) in cases {
            let result = run(&spec(validator, "{seed: 1}"), &env);
            assert_eq!(result.as_ref().map(outcome), Some(("error", message)));
        }
        let sampling = run(&spec("sampling_validator.R", "{seed: 1}"), &env);
        assert_eq!(
            sampling.as_ref().map(outcome),
            Some((
                "skip",
                "It reads Forge's draws in R, and --expected-only runs no R"
            ))
        );
        let voi = run(&spec("value_of_information_validator.R", "{seed: 1}"), &env);
        assert_eq!(
            voi.as_ref().map(outcome),
            Some(("skip", "It needs R's voi, and --expected-only runs no R"))
        );
        assert!(run(&spec("monte_carlo_validator.R", "{seed: 1}"), &env).is_none());
        let mut unnamed = spec("x.R", "{seed: 1}");
        unnamed.r_validator = None;
        assert!(run(&unnamed, &env).is_none());
    }

    #[test]
    fn a_simulation_gives_its_json_and_the_file_of_its_draws() {
        let rig = Rig::new(&format!(
            "echo \"$@\" > \"$RIG/args\"\nprintf '1,2\\n' > \"$6\"\n{}",
            writes("{\"monte_carlo_results\": {}}")
        ));
        let (json, draws, dir) = simulate_with_draws(&rig.env(false), "the model").unwrap();
        assert_eq!(json, json!({"monte_carlo_results": {}}));
        assert_eq!(draws, dir.path().join("draws.csv"));
        assert_eq!(fs::read_to_string(&draws).unwrap(), "1,2\n");
        let dir = dir.path().display();
        assert_eq!(
            rig.seen("args"),
            format!("simulate {dir}/model.yaml -o {dir}/out.json --draws {dir}/draws.csv\n")
        );
    }

    #[test]
    fn a_simulation_that_fails_or_cannot_be_staged_is_an_error() {
        let rig = Rig::new("echo broken >&2\nexit 1");
        let env = rig.env(false);
        assert_eq!(
            simulate_with_draws(&env, "m").map(|_| ()),
            Err("forge simulate failed: broken\n".to_string())
        );
        let before = std::env::temp_dir();
        std::env::set_var("TMPDIR", "/nonexistent/forge-e2e-r");
        let staged = simulate_with_draws(&env, "m").map(|_| ());
        std::env::set_var("TMPDIR", before);
        assert!(staged.is_err_and(|e| e.starts_with("Failed to write the model in a temp dir: ")));
    }
}
