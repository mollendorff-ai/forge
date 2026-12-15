//! Forge's tools in a browser (ADR-055).
//!
//! Every tool runs the same core function as the command line and the MCP
//! server (`calculate_core`, `simulate_core`, ...) on a model held in memory:
//! nothing here calculates. A request is JSON with the model's files and the
//! tool's arguments, which are the MCP tool's arguments without file paths:
//!
//! ```json
//! {"files": {"bagel.yaml": "...", "costs.yaml": "..."}, "main": "bagel.yaml",
//!  "target": "year.profit", "value": 60000, "vary": "assumptions.staff_hours_per_day"}
//! ```
//!
//! `files` holds the main model and every file it includes, by the path
//! written in `_includes`. The answer is `{"ok": ...}` with the core
//! function's result, or `{"error": "..."}` with Forge's message.

use mollendorff_forge::cli::{
    audit_core, bayesian_core, bootstrap_core, calculate_core, calculate_plan_core, compare_core,
    decision_tree_vary_core, elasticity_core, examples_core, functions_core, game_core,
    goal_seek_core, insights_core, probability_seek_core, real_options_core, scenarios_core,
    schema_core, sensitivity_core, simulate_core, templates_core, tornado_core, validate_core_with,
    variance_core, SeekGoal, SimulateOptions,
};
use mollendorff_forge::cli::{
    commands::render, commands::report_core, ReportFormat, ReportOptions,
};
use mollendorff_forge::cli::{export_bytes_core, import_text_core};
use mollendorff_forge::edit::{edit_files, Change};
use mollendorff_forge::monte_carlo::MonteCarloConfig;
use mollendorff_forge::parser::{
    parse_model, read_model_text, read_sections, with_files_in_memory,
};
use mollendorff_forge::types::ParsedModel;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::Path;
use wasm_bindgen::prelude::wasm_bindgen;

/// The tools, by the names of the MCP tools without `forge_`, but for two that
/// are not MCP tools: `probability_seek` (the seek of `forge_simulate`) and
/// `report` (`report_core`, which Studio shows).
pub const TOOLS: [&str; 27] = [
    "validate",
    "edit",
    "calculate",
    "audit",
    "scenarios",
    "compare",
    "goal_seek",
    "break_even",
    "sensitivity",
    "tornado",
    "elasticity",
    "simulate",
    "probability_seek",
    "variance",
    "report",
    "decision_tree",
    "real_options",
    "bootstrap",
    "bayesian",
    "game",
    "insights",
    "functions",
    "templates",
    "examples",
    "schema",
    "export",
    "import",
];

/// Tools for Forge Studio that are not MCP tools.
///
/// `model` parses a model without calculating it and answers with what the page shows on its cards:
/// each scalar's input value or formula, each table column's data or formula,
/// in the order of the file, and the included files' scalars under their
/// namespace.
pub const STUDIO_TOOLS: [&str; 1] = ["model"];

/// Run `tool` on `request` (JSON) and answer in JSON: `{"ok": result}` or
/// `{"error": message}`.
#[wasm_bindgen]
#[must_use]
pub fn call(tool: &str, request: &str) -> String {
    // A panic aborts (the release profile), so its message only reaches the
    // console through this hook
    static HOOK: std::sync::Once = std::sync::Once::new();
    HOOK.call_once(|| std::panic::set_hook(Box::new(console_error_panic_hook::hook)));
    let answer = serde_json::from_str::<Value>(request)
        .map_err(|e| format!("The request is not JSON: {e}"))
        .and_then(|request| run(tool, &request));
    match answer {
        Ok(result) => json!({ "ok": result }),
        Err(message) => json!({ "error": message }),
    }
    .to_string()
}

/// The version of Forge this build runs.
#[wasm_bindgen]
#[must_use]
pub fn version() -> String {
    mollendorff_forge::VERSION.to_string()
}

/// [`call`] without JSON text on either side.
///
/// # Errors
///
/// Returns Forge's message when the tool fails, or a message naming what is
/// wrong with the request.
pub fn run(tool: &str, request: &Value) -> Result<Value, String> {
    let args = request
        .as_object()
        .ok_or("The request must be a JSON object")?;
    match tool {
        "functions" => return Ok(functions_core()),
        "templates" => return templates_core(opt_str(args, "name")?).map_err(|e| e.to_string()),
        "examples" => return examples_core(opt_str(args, "name")?).map_err(|e| e.to_string()),
        "schema" => {
            return schema_core(opt_str(args, "version")?)
                .map(Value::String)
                .map_err(|e| e.to_string())
        },
        "import" => return import(args),
        "edit" => return edit(args),
        _ => {},
    }
    if !TOOLS.contains(&tool) && !STUDIO_TOOLS.contains(&tool) {
        return Err(format!(
            "No tool named '{tool}'. The tools are: {}, {}",
            TOOLS.join(", "),
            STUDIO_TOOLS.join(", ")
        ));
    }
    let files = files(args)?;
    let main = opt_str(args, "main")?.unwrap_or("model.yaml");
    if tool != "variance" && !files.contains_key(main) {
        return Err(format!("'main' names {main}, which is not in 'files'"));
    }
    with_files_in_memory(files, || run_on_files(tool, Path::new(main), args))
}

/// [`run`] on files on disk in `dir`, for comparing with the files in memory.
/// `main`, `budget` and `actual` are names in `dir`; `files` is ignored.
///
/// # Errors
///
/// As [`run`].
#[cfg(not(target_arch = "wasm32"))]
pub fn run_on_disk(tool: &str, request: &Value, dir: &Path) -> Result<Value, String> {
    let mut args = request
        .as_object()
        .ok_or("The request must be a JSON object")?
        .clone();
    for key in ["budget", "actual"] {
        if let Some(name) = args.get(key).and_then(Value::as_str) {
            let path = dir.join(name).to_string_lossy().into_owned();
            args.insert(key.to_string(), Value::String(path));
        }
    }
    let main = dir.join(opt_str(&args, "main")?.unwrap_or("model.yaml"));
    run_on_files(tool, &main, &args)
}

/// The tools that read a model, with its files in memory.
fn run_on_files(tool: &str, main: &Path, args: &Map<String, Value>) -> Result<Value, String> {
    let fail = |e: mollendorff_forge::ForgeError| e.to_string();
    match tool {
        // Studio checks an edit without the expectations (ADR-074)
        "validate" => {
            let expectations = args
                .get("expectations")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            to_value(validate_core_with(main, expectations).map_err(fail)?)
        },
        "export" => export(main),
        "model" => parse_model(main)
            .map(|model| structure(&model, &simulated(main)))
            .map_err(fail),
        // Results are never written back: there is no file to write to.
        // `plan`: an uncertain model at its plan figures (ADR-076)
        "calculate" => {
            let scenario = opt_str(args, "scenario")?;
            to_value(if opt_bool(args, "plan")? {
                calculate_plan_core(main, scenario).map_err(fail)?
            } else {
                calculate_core(main, true, scenario).map_err(fail)?
            })
        },
        // `plan` on a what-if tool: its uncertain inputs at plan, as calculate's
        "audit" => to_value(
            audit_core(main, str_arg(args, "variable")?, opt_bool(args, "plan")?).map_err(fail)?,
        ),
        "scenarios" => to_value(
            scenarios_core(
                main,
                opt_str(args, "scenario_filter")?,
                opt_bool(args, "plan")?,
            )
            .map_err(fail)?,
        ),
        "compare" => to_value(
            compare_core(main, &strings(args, "scenarios")?, opt_bool(args, "plan")?)
                .map_err(fail)?,
        ),
        "goal_seek" => to_value(
            goal_seek_core(
                main,
                str_arg(args, "target")?,
                f64_arg(args, "value")?,
                str_arg(args, "vary")?,
                (opt_f64(args, "min")?, opt_f64(args, "max")?),
                opt_f64(args, "tolerance")?.unwrap_or(0.0001),
                opt_bool(args, "plan")?,
            )
            .map_err(fail)?,
        ),
        // As the command line: a goal seek for 0
        "break_even" => to_value(
            goal_seek_core(
                main,
                str_arg(args, "output")?,
                0.0,
                str_arg(args, "vary")?,
                (opt_f64(args, "min")?, opt_f64(args, "max")?),
                0.0001,
                opt_bool(args, "plan")?,
            )
            .map_err(fail)?,
        ),
        "sensitivity" => to_value(
            sensitivity_core(
                main,
                str_arg(args, "vary")?,
                str_arg(args, "range")?,
                opt_str(args, "vary2")?,
                opt_str(args, "range2")?,
                str_arg(args, "output")?,
                opt_bool(args, "plan")?,
            )
            .map_err(fail)?,
        ),
        "tornado" => to_value(
            tornado_core(main, opt_str(args, "output_var")?, opt_bool(args, "plan")?)
                .map_err(fail)?,
        ),
        "elasticity" => to_value(
            elasticity_core(main, str_arg(args, "output_var")?, opt_bool(args, "plan")?)
                .map_err(fail)?,
        ),
        _ => run_analysis(tool, main, args),
    }
}

/// The tools that analyse a model of their own, or one under uncertainty:
/// [`run_on_files`] for those after the what-if tools.
fn run_analysis(tool: &str, main: &Path, args: &Map<String, Value>) -> Result<Value, String> {
    let fail = |e: mollendorff_forge::ForgeError| e.to_string();
    match tool {
        "simulate" => simulate(main, args),
        "probability_seek" => probability_seek(main, args),
        "variance" => to_value(
            variance_core(
                Path::new(str_arg(args, "budget")?),
                Path::new(str_arg(args, "actual")?),
                opt_f64(args, "threshold")?.unwrap_or(10.0),
            )
            .map_err(fail)?,
        ),
        "report" => report(main, args),
        "decision_tree" => {
            to_value(decision_tree_vary_core(main, opt_str(args, "vary")?).map_err(fail)?)
        },
        "real_options" => to_value(real_options_core(main).map_err(fail)?),
        "bootstrap" => bootstrap(main, args),
        "bayesian" => to_value(
            bayesian_core(
                main,
                opt_str(args, "query")?,
                &opt_strings(args, "evidence")?,
                opt_str(args, "scenario")?,
            )
            .map_err(fail)?,
        ),
        "game" => to_value(
            game_core(
                main,
                opt_str(args, "game")?,
                opt_str(args, "scenario")?,
                opt_bool(args, "plan")?,
            )
            .map_err(fail)?,
        ),
        "insights" => to_value(insights_core(main).map_err(fail)?),
        _ => Err(format!("No tool named '{tool}'")),
    }
}

/// The outputs `monte_carlo:` asks the simulation about, in the file's order:
/// with `decision:`'s objective, the results Studio shows first (the answer).
/// The file has been read by then, so a section that cannot be read is none.
fn simulated(main: &Path) -> Vec<String> {
    read_model_text(main)
        .ok()
        .and_then(|text| read_sections(&text).ok())
        .and_then(|sections| serde_json::to_value(sections.get("monte_carlo")?).ok())
        .and_then(|section| serde_json::from_value::<MonteCarloConfig>(section).ok())
        .map(|config| config.outputs.into_iter().map(|o| o.variable).collect())
        .unwrap_or_default()
}

/// What a model holds, before it is calculated (the `model` tool).
fn structure(model: &ParsedModel, outputs: &[String]) -> Value {
    let scalars = |model: &ParsedModel, prefix: &str| -> Vec<Value> {
        model
            .scalars
            .values()
            .map(|v| {
                // A date input's value is its text (ADR-060)
                let value = v
                    .date_text()
                    .map_or_else(|| json!(v.value), |date| json!(date));
                json!({
                    "path": format!("{prefix}{}", v.path),
                    "value": value,
                    "date": v.is_date,
                    "formula": v.formula,
                    "unit": v.metadata.unit,
                    "format": v.metadata.format,
                    "notes": v.metadata.notes,
                    "better": v.metadata.better,
                })
            })
            .collect()
    };
    let tables = |model: &ParsedModel, prefix: &str| -> Vec<Value> {
        model
            .tables
            .values()
            .map(|t| {
                let columns: Vec<Value> = t
                    .column_names()
                    .into_iter()
                    .map(|name| {
                        t.row_formulas.get(name).map_or_else(
                            || {
                                let c = &t.columns[name];
                                json!({"name": name, "type": c.values.type_name(),
                                       "unit": c.metadata.unit, "format": t.format_of(name),
                                       "rows": c.values.len()})
                            },
                            |formula| {
                                json!({"name": name, "formula": formula,
                                       "format": t.format_of(name)})
                            },
                        )
                    })
                    .collect();
                json!({"name": format!("{prefix}{}", t.name), "columns": columns})
            })
            .collect()
    };
    let includes: Vec<Value> = model
        .includes
        .iter()
        .map(|inc| {
            let prefix = format!("@{}.", inc.namespace);
            let (s, t) = model
                .resolved_includes
                .get(&inc.namespace)
                .map_or_else(Default::default, |r| {
                    (scalars(&r.model, &prefix), tables(&r.model, &prefix))
                });
            json!({"file": inc.file, "as": inc.namespace, "scalars": s, "tables": t})
        })
        .collect();
    let mut scenarios: Vec<&String> = model.scenarios.keys().collect();
    scenarios.sort();
    // The games, by name in the order of the file: Studio asks the `game`
    // tool for their results (ADR-068)
    let games: Vec<&String> = model.games.keys().collect();
    json!({
        "scalars": scalars(model, ""),
        "tables": tables(model, ""),
        "includes": includes,
        "scenarios": scenarios,
        "games": games,
        // The analysis sections, for the kind of model Studio shows (ADR-077)
        "analyses": model.analyses,
        // The results the model is about (Studio's answer card): each
        // scalar the simulation asks about, by the name its results are
        // keyed by and the scalar that name finds as `forge simulate` looks
        // it up (a table's column is not one); and the scalar `decision:`
        // chooses by, found as `forge simulate` finds it
        "outputs": outputs.iter().filter_map(|name| {
            [name.clone(), format!("outputs.{name}"), format!("scalars.{name}")]
                .into_iter()
                .find(|path| model.scalars.contains_key(path))
                .map(|path| json!({"name": name, "path": path}))
        }).collect::<Vec<Value>>(),
        "objective": model.decision.as_ref().and_then(|d| model.resolve_scalar_name(&d.objective).ok()),
    })
}

/// `forge edit` on files in memory (ADR-075): the new text of each file that
/// changed, by its name in `files`.
fn edit(args: &Map<String, Value>) -> Result<Value, String> {
    let files = files(args)?;
    let main = opt_str(args, "main")?.unwrap_or("model.yaml");
    let changes: Vec<Change> = serde_json::from_value(
        args.get("changes")
            .cloned()
            .ok_or("'changes' is required: a list of changes")?,
    )
    .map_err(|e| format!("'changes': {e}"))?;
    let new_texts = edit_files(&files, main, &changes).map_err(|e| e.to_string())?;
    Ok(json!({ "files": new_texts }))
}

/// `forge export` into memory: the MCP tool's in-memory answer.
fn export(main: &Path) -> Result<Value, String> {
    use base64::Engine as _;
    let done = export_bytes_core(main).map_err(|e| e.to_string())?;
    Ok(json!({
        "table_count": done.table_count,
        "scalar_count": done.scalar_count,
        "excel_base64": base64::engine::general_purpose::STANDARD.encode(&done.bytes),
        "byte_count": done.bytes.len(),
        "warnings": done.warnings,
    }))
}

/// `forge import` of one workbook into one model file and its included files,
/// as text: `{"files": {name: yaml}, "main": name, ...}`.
fn import(args: &Map<String, Value>) -> Result<Value, String> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(str_arg(args, "excel_base64")?)
        .map_err(|e| format!("'excel_base64' is not base64: {e}"))?;
    let main = opt_str(args, "name")?.unwrap_or("model.yaml");
    let done = import_text_core(bytes).map_err(|e| e.to_string())?;
    let mut files = Map::new();
    files.insert(main.to_string(), Value::String(done.main));
    for (name, text) in done.includes {
        files.insert(name, Value::String(text));
    }
    Ok(json!({
        "files": files,
        "main": main,
        "table_count": done.table_count,
        "scalar_count": done.scalar_count,
        "warnings": done.warnings,
    }))
}

fn simulate(main: &Path, args: &Map<String, Value>) -> Result<Value, String> {
    let result = simulate_core(main, simulate_options(args)?).map_err(|e| e.to_string())?;
    serde_json::from_str(&result.to_json()).map_err(|e| e.to_string())
}

fn probability_seek(main: &Path, args: &Map<String, Value>) -> Result<Value, String> {
    let goal = args
        .get("goal")
        .and_then(Value::as_object)
        .ok_or("'goal' must be {\"output\", \"threshold\", \"probability\"}")?;
    let goal = SeekGoal {
        output: str_arg(goal, "output")?.to_string(),
        threshold: str_arg(goal, "threshold")?.to_string(),
        probability: f64_arg(goal, "probability")?,
    };
    // A seek simulates again and again, and shows no decision
    let options = SimulateOptions {
        decision: false,
        ..simulate_options(args)?
    };
    let result = probability_seek_core(
        main,
        options,
        &goal,
        str_arg(args, "input")?,
        f64_arg(args, "min")?,
        f64_arg(args, "max")?,
    )
    .map_err(|e| e.to_string())?;
    to_value(result)
}

fn report(main: &Path, args: &Map<String, Value>) -> Result<Value, String> {
    let options = ReportOptions {
        groups: opt_strings(args, "groups")?,
        keys: opt_strings(args, "keys")?,
        no_inputs: args
            .get("no_inputs")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    };
    let report = report_core(main, &options).map_err(|e| e.to_string())?;
    serde_json::from_str(&render(&report, ReportFormat::Json)).map_err(|e| e.to_string())
}

fn bootstrap(main: &Path, args: &Map<String, Value>) -> Result<Value, String> {
    let confidence = match args.get("confidence") {
        None | Some(Value::Null) => None,
        Some(_) => Some(numbers(args, "confidence")?),
    };
    let result = bootstrap_core(
        main,
        opt_u64(args, "iterations")?.map(to_usize),
        opt_u64(args, "seed")?,
        confidence,
    )
    .map_err(|e| e.to_string())?;
    to_value(result)
}

fn simulate_options(args: &Map<String, Value>) -> Result<SimulateOptions<'_>, String> {
    Ok(SimulateOptions {
        iterations: opt_u64(args, "iterations")?.map(to_usize),
        seed: opt_u64(args, "seed")?,
        sampling: opt_str(args, "sampling")?,
        scenario: opt_str(args, "scenario")?,
        // Studio shows every output of monte_carlo.outputs
        outputs: &[],
        // The answer has the decision (ADR-083) unless it is told not to:
        // Studio's ranges, which simulate on every edit, send false
        decision: bool_or(args, "decision", true)?,
    })
}

fn to_value(result: impl serde::Serialize) -> Result<Value, String> {
    serde_json::to_value(result).map_err(|e| e.to_string())
}

fn files(args: &Map<String, Value>) -> Result<HashMap<String, String>, String> {
    let files = args
        .get("files")
        .and_then(Value::as_object)
        .ok_or("'files' must be an object of file name to YAML text")?;
    files
        .iter()
        .map(|(name, text)| {
            text.as_str()
                .map(|text| (name.clone(), text.to_string()))
                .ok_or_else(|| format!("files.{name} must be the file's text"))
        })
        .collect()
}

fn str_arg<'a>(args: &'a Map<String, Value>, key: &str) -> Result<&'a str, String> {
    opt_str(args, key)?.ok_or_else(|| format!("'{key}' is required"))
}

fn opt_str<'a>(args: &'a Map<String, Value>, key: &str) -> Result<Option<&'a str>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(_) => Err(format!("'{key}' must be text")),
    }
}

fn f64_arg(args: &Map<String, Value>, key: &str) -> Result<f64, String> {
    opt_f64(args, key)?.ok_or_else(|| format!("'{key}' is required"))
}

fn opt_f64(args: &Map<String, Value>, key: &str) -> Result<Option<f64>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_f64()
            .map(Some)
            .ok_or_else(|| format!("'{key}' must be a number")),
    }
}

fn opt_bool(args: &Map<String, Value>, key: &str) -> Result<bool, String> {
    bool_or(args, key, false)
}

fn bool_or(args: &Map<String, Value>, key: &str, default: bool) -> Result<bool, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_bool()
            .ok_or_else(|| format!("'{key}' must be true or false")),
    }
}

fn opt_u64(args: &Map<String, Value>, key: &str) -> Result<Option<u64>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_u64()
            .map(Some)
            .ok_or_else(|| format!("'{key}' must be a whole number of 0 or more")),
    }
}

fn strings(args: &Map<String, Value>, key: &str) -> Result<Vec<String>, String> {
    args.get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("'{key}' must be a list of text"))?
        .iter()
        .map(|v| {
            v.as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("'{key}' must be a list of text"))
        })
        .collect()
}

fn opt_strings(args: &Map<String, Value>, key: &str) -> Result<Vec<String>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(_) => strings(args, key),
    }
}

fn numbers(args: &Map<String, Value>, key: &str) -> Result<Vec<f64>, String> {
    args.get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("'{key}' must be a list of numbers"))?
        .iter()
        .map(|v| {
            v.as_f64()
                .ok_or_else(|| format!("'{key}' must be a list of numbers"))
        })
        .collect()
}

/// A count from JSON; on a 32-bit target a count past `usize::MAX` is capped.
fn to_usize(n: u64) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

/// The test cases of `tests/cases.json` (native builds only): the requests
/// that the native test and the Node check of the WebAssembly build both run.
#[cfg(not(target_arch = "wasm32"))]
pub mod cases {
    use serde_json::{json, Value};
    use std::path::Path;

    /// The cases, from `tests/cases.json`.
    ///
    /// # Panics
    ///
    /// Panics if the file is not the expected JSON (a fault in the repository).
    #[must_use]
    pub fn all() -> Vec<Value> {
        serde_json::from_str(include_str!("../tests/cases.json")).expect("tests/cases.json")
    }

    /// The request of `case`, with its files read from `examples`.
    ///
    /// # Panics
    ///
    /// Panics if a file named by the case cannot be read.
    #[must_use]
    pub fn request(case: &Value, examples: &Path) -> Value {
        let mut request = case.get("args").cloned().unwrap_or_else(|| json!({}));
        if let Some(names) = case.get("files").and_then(Value::as_array) {
            let dir = examples.join(case["dir"].as_str().unwrap_or(""));
            let files: serde_json::Map<String, Value> = names
                .iter()
                .filter_map(Value::as_str)
                .map(|name| {
                    let text = std::fs::read_to_string(dir.join(name))
                        .unwrap_or_else(|e| panic!("{}: {e}", dir.join(name).display()));
                    (name.to_string(), Value::String(text))
                })
                .collect();
            request["files"] = Value::Object(files);
        }
        if let Some(main) = case.get("main") {
            request["main"] = main.clone();
        }
        // A model written in the case: one the browser must refuse
        if let Some(model) = case.get("model") {
            request["files"] = json!({ "model.yaml": model });
            request["main"] = json!("model.yaml");
        }
        request
    }
}

#[cfg(test)]
mod tests {

    mod cases {
        //! Every case of `tests/cases.json` gives the same answer from files in memory
        //! as the command's core function from the same files on disk, and the
        //! headline numbers of the examples come out of the browser's entry point.

        use crate::{call, cases, run, run_on_disk};
        use serde_json::Value;
        use std::path::{Path, PathBuf};

        fn examples() -> PathBuf {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples")
        }

        /// A result without the parts that differ from one run to the next.
        fn steady(mut value: Value) -> Value {
            match &mut value {
                Value::Object(map) => {
                    map.remove("execution_time_ms");
                    // A workbook records when it was made (docProps/core.xml); its
                    // parts are compared in tests/node/compare.mjs
                    map.remove("excel_base64");
                    map.remove("byte_count");
                    for v in map.values_mut() {
                        *v = steady(v.take());
                    }
                },
                Value::Array(items) => {
                    for v in items.iter_mut() {
                        *v = steady(v.take());
                    }
                },
                _ => {},
            }
            value
        }

        /// The same answer: equal, except that numbers may differ in their last bits.
        /// `forge bayesian` applies its evidence in hash-map order, which changes from
        /// run to run, and with it the rounding of a probability
        /// (0.7272727272727272 or ...273), on disk as in memory.
        fn same(a: &Value, b: &Value, at: &str) {
            match (a, b) {
                (Value::Number(x), Value::Number(y)) => {
                    let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
                    assert!(
                        (x - y).abs() <= 1e-12 * x.abs().max(y.abs()).max(1.0),
                        "{at}: {x} in memory, {y} on disk"
                    );
                },
                (Value::Array(x), Value::Array(y)) => {
                    assert_eq!(x.len(), y.len(), "{at}: lengths differ");
                    for (i, (x, y)) in x.iter().zip(y).enumerate() {
                        same(x, y, &format!("{at}[{i}]"));
                    }
                },
                (Value::Object(x), Value::Object(y)) => {
                    let keys =
                        |m: &serde_json::Map<String, Value>| m.keys().cloned().collect::<Vec<_>>();
                    assert_eq!(keys(x), keys(y), "{at}: keys differ");
                    for (k, v) in x {
                        same(v, &y[k], &format!("{at}.{k}"));
                    }
                },
                _ => assert_eq!(a, b, "{at}: memory and disk differ"),
            }
        }

        fn case(name: &str) -> Value {
            let case = cases::all()
                .into_iter()
                .find(|c| c["name"] == name)
                .unwrap_or_else(|| panic!("no case named {name}"));
            let tool = case["tool"].as_str().unwrap().to_string();
            run(&tool, &cases::request(&case, &examples()))
                .unwrap_or_else(|e| panic!("{name}: {e}"))
        }

        fn number(value: &Value, pointer: &str) -> f64 {
            value
                .pointer(pointer)
                .and_then(Value::as_f64)
                .unwrap_or_else(|| panic!("no number at {pointer}"))
        }

        fn close(actual: f64, expected: f64, tolerance: f64) {
            assert!(
                (actual - expected).abs() <= tolerance,
                "{actual} is not {expected} (within {tolerance})"
            );
        }

        /// The linear spec of the R comparison (`elasticity_rankings`): profit
        /// = 1000 price + 100 volume - `fixed_cost` at 100, 1000 and 50000 is
        /// 150000, so the elasticities are 100000/150000, 100000/150000 and
        /// -50000/150000 by hand (coefficient * value / profit)
        #[test]
        fn elasticity_ranks_the_inputs_in_the_browser() {
            let model = "_forge_version: \"5.4.0\"\nprice: {value: 100}\nvolume: {value: 1000}\nfixed_cost: {value: 50000}\nprofit: {formula: \"=1000 * price + 100 * volume - fixed_cost\"}\n";
            let answer = run(
                "elasticity",
                &serde_json::json!({"files": {"model.yaml": model}, "output_var": "profit"}),
            )
            .unwrap();
            assert_eq!(answer["output"], "profit");
            for (row, want) in [(0, 2.0 / 3.0), (1, 2.0 / 3.0), (2, -1.0 / 3.0)] {
                close(
                    number(&answer, &format!("/rows/{row}/elasticity")),
                    want,
                    1e-9,
                );
            }
        }

        /// What `expect:` states is checked as the command checks it, and
        /// Studio's edit check can leave it out (ADR-074)
        #[test]
        fn validate_checks_the_expectations_unless_asked_not_to() {
            let model = "_forge_version: \"5.6.0\"\nw: 0.6\nout:\n  twice: {formula: \"=w * 2\"}\n\
                         scenarios:\n  short:\n    scalars: {w: 0.4}\n    expect: {out.twice: 0.9}\n";
            let request = |extra: Value| {
                let mut r = serde_json::json!({ "files": { "m.yaml": model }, "main": "m.yaml" });
                if let Value::Object(more) = extra {
                    r.as_object_mut().unwrap().extend(more);
                }
                r
            };
            let checked = run("validate", &request(serde_json::json!({}))).unwrap();
            assert_eq!(checked["expectations_met"], false);
            assert_eq!(checked["expectation_differences"][0]["got"], 0.8);
            // The engine's verdict, as the command line exits by it
            assert_eq!(checked["uncalculated"], serde_json::json!(["out.twice"]));
            assert_eq!(checked["passed"], false);
            let gate = run(
                "validate",
                &request(serde_json::json!({ "expectations": false })),
            )
            .unwrap();
            assert_eq!(gate["expectations_checked"], 0);
            assert_eq!(gate["expectations_met"], true);
        }

        #[test]
        fn every_case_answers_from_memory_as_from_disk() {
            for case in cases::all() {
                let name = case["name"].as_str().unwrap();
                let tool = case["tool"].as_str().unwrap();
                let request = cases::request(&case, &examples());
                let in_memory = run(tool, &request);
                // A refused model: refused for the reason named, and with the
                // same message as the command line's, from a file on disk
                if let Some(why) = case.get("refused").and_then(Value::as_str) {
                    let message = in_memory.unwrap_err();
                    assert!(message.contains(why), "{name}: {message}");
                    let dir = tempfile::tempdir().unwrap();
                    let model = case["model"].as_str().unwrap();
                    std::fs::write(dir.path().join("model.yaml"), model).unwrap();
                    assert_eq!(
                        run_on_disk(tool, &request, dir.path()),
                        Err(message),
                        "{name}"
                    );
                    continue;
                }
                assert!(in_memory.is_ok(), "{name}: {in_memory:?}");
                if case.get("files").is_none() {
                    continue;
                }
                let dir = examples().join(case["dir"].as_str().unwrap());
                let on_disk = run_on_disk(tool, &request, &dir);
                // A finding names its file, and the command that shows it: on
                // disk, by the folder it is in
                let folder = format!("{}/", dir.display());
                let on_disk = on_disk.unwrap().to_string().replace(&folder, "");
                let on_disk: Value = serde_json::from_str(&on_disk).unwrap();
                same(&steady(in_memory.unwrap()), &steady(on_disk), name);
            }
        }

        // The numbers below are the ones examples/bagel/README.md and the main
        // README give, and that src/cli/commands/examples.rs (its bagel_example tests) and src/cli/commands/examples.rs (its demo_examples tests)
        // check against calculations made outside Forge.

        #[test]
        fn bagel_plan_profit_and_flour_shock() {
            close(
                number(&case("calculate bagel"), "/scalars/year.profit"),
                786.32,
                0.005,
            );
            close(
                number(
                    &case("calculate bagel, flour shock"),
                    "/scalars/year.profit",
                ),
                -16_943.27,
                0.005,
            );
        }

        /// The simulation's model at plan is the plan: every uncertain input at
        /// its value:, and the year at the plan's profit (ADR-076)
        #[test]
        fn bagel_simulate_at_plan_is_the_plan() {
            let plan = case("calculate bagel simulate at plan");
            close(number(&plan, "/scalars/year.profit"), 786.32, 0.005);
            let simulated = case("simulate bagel");
            let inputs = simulated["monte_carlo_results"]["inputs"]
                .as_object()
                .unwrap();
            assert_eq!(plan["at_plan"].as_object().unwrap().len(), inputs.len());
            for (name, input) in inputs {
                close(
                    number(&plan, &format!("/at_plan/{name}")),
                    number(input, "/plan"),
                    0.0,
                );
            }
        }

        #[test]
        fn bagel_break_even_and_goal_seek() {
            close(number(&case("break-even price"), "/solution"), 15.97, 0.005);
            close(
                number(&case("goal seek staff hours"), "/solution"),
                24.27,
                0.005,
            );
        }

        /// The what-if tools with `plan` (ADR-076, addendum of 2026-11-26):
        /// the bagel's simulation file at plan is bagel.yaml's plan, so each
        /// answers what bagel.yaml answers, and the audit has nothing to say
        #[test]
        fn the_bagels_simulation_at_plan_answers_as_its_plan() {
            for (at_plan, plain) in [
                (
                    "break-even price, bagel simulate at plan",
                    "break-even price",
                ),
                (
                    "goal seek staff hours, bagel simulate at plan",
                    "goal seek staff hours",
                ),
            ] {
                close(
                    number(&case(at_plan), "/solution"),
                    number(&case(plain), "/solution"),
                    1e-9,
                );
            }
            let sensitivity = case("sensitivity price, bagel simulate at plan");
            close(
                number(&sensitivity, "/data/OneVar/entries/1/output"),
                786.32,
                0.005,
            );
            let compared = case("compare rent hike, bagel simulate at plan");
            let rent = case("calculate bagel simulate at plan, rent hike");
            close(
                number(&compared, "/values/year.profit/rent_hike"),
                number(&rent, "/scalars/year.profit"),
                1e-9,
            );
            let audit = case("audit profit, bagel simulate at plan");
            close(number(&audit, "/calculated_value"), 786.32, 0.005);
            assert!(audit["calculation_error"].is_null(), "{audit}");
        }

        /// `examples/expected_loss.yaml` in its recession: the prior reads the
        /// scenario's outlook (ADR-074), so a default makes a bad year
        /// 0.0865 / 0.1254 likely, by Bayes' rule by hand
        #[test]
        fn a_network_under_a_scenario() {
            let answer = case("bayesian expected loss, recession");
            let economy = &answer["queries"]["economy"];
            assert_eq!(
                economy["states"],
                serde_json::json!(["good", "neutral", "bad"])
            );
            close(number(economy, "/probabilities/2"), 0.0865 / 0.1254, 1e-12);
            assert_eq!(answer["evidence"], serde_json::json!({"default": "yes"}));
        }

        /// `examples/questions/price_cut.yaml` at plan: 28 in 100
        /// customers leave, so matching earns 6,000 against 1,000 x 0.72 x 8
        /// = 5,760 for holding alone: two pure equilibria and a mix
        #[test]
        fn an_uncertain_street_is_played_at_plan() {
            let reports = case("game price cut at plan");
            assert_eq!(reports[0]["equilibria"].as_array().unwrap().len(), 3);
        }

        /// kinship-protocol's tournament with c = 0.2 (examples/games): the
        /// exact scores, by hand for AD, 2.208 - c; src/cli/commands/game.rs
        /// checks them against the axelrod library
        #[test]
        fn axelrods_tournament_at_a_cost_of_a_fifth() {
            let reports = case("game axelrod");
            assert_eq!(reports[1]["kind"], "tournament");
            assert_eq!(reports[1]["ranking"][0]["player"], "grim");
            let ad = reports[1]["ranking"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["player"] == "ad")
                .unwrap();
            close(number(ad, "/score"), 2.008, 1e-12);
        }

        /// Each of the bagel's files names its analysis sections, so Studio
        /// can tell a decision tree from a plan without reading the YAML
        /// (ADR-077)
        #[test]
        fn each_bagel_file_names_its_analyses() {
            let dir = examples().join("bagel");
            for (file, analyses) in [
                ("bagel.yaml", serde_json::json!(["tornado"])),
                ("bagel_simulate.yaml", serde_json::json!(["monte_carlo"])),
                ("second_shop.yaml", serde_json::json!(["decision_tree"])),
                ("wait_option.yaml", serde_json::json!(["real_options"])),
                ("first_month.yaml", serde_json::json!(["bootstrap"])),
                ("slow_week.yaml", serde_json::json!(["bayesian_network"])),
                ("price_war.yaml", serde_json::json!([])),
            ] {
                let files: serde_json::Map<String, Value> = std::fs::read_dir(&dir)
                    .unwrap()
                    .map(|e| e.unwrap().path())
                    .filter(|p| p.extension().is_some_and(|x| x == "yaml"))
                    .map(|p| {
                        let name = p.file_name().unwrap().to_string_lossy().into_owned();
                        (name, Value::String(std::fs::read_to_string(&p).unwrap()))
                    })
                    .collect();
                let model = run("model", &serde_json::json!({"files": files, "main": file}))
                    .unwrap_or_else(|e| panic!("{file}: {e}"));
                assert_eq!(model["analyses"], analyses, "{file}");
            }
        }

        /// The results a model is about, for Studio's answer card: the
        /// scalars `monte_carlo:` asks about in the file's order, and the
        /// scalar `decision:` chooses by; a plan names neither
        #[test]
        fn a_model_names_the_results_it_is_about() {
            let model = |dir: &str, main: &str| {
                let files: serde_json::Map<String, Value> = std::fs::read_dir(examples().join(dir))
                    .unwrap()
                    .map(|e| e.unwrap().path())
                    .filter(|p| p.extension().is_some_and(|x| x == "yaml"))
                    .map(|p| {
                        let name = p.file_name().unwrap().to_string_lossy().into_owned();
                        (name, Value::String(std::fs::read_to_string(&p).unwrap()))
                    })
                    .collect();
                run("model", &serde_json::json!({"files": files, "main": main})).unwrap()
            };
            let simulated = model("bagel", "bagel_simulate.yaml");
            // months.profit is a table's column, with its range on its card
            assert_eq!(
                simulated["outputs"],
                serde_json::json!([
                    {"name": "year.profit", "path": "year.profit"},
                    {"name": "year.worst_month_profit", "path": "year.worst_month_profit"}
                ])
            );
            assert_eq!(simulated["objective"], Value::Null);
            let plan = model("bagel", "bagel.yaml");
            assert_eq!(plan["outputs"], serde_json::json!([]));
            assert_eq!(plan["objective"], Value::Null);
            let decision = model("questions", "food_truck_decision.yaml");
            assert_eq!(
                decision["outputs"],
                serde_json::json!([{"name": "season.profit", "path": "season.profit"}])
            );
            assert_eq!(decision["objective"], "decide.profit");
        }

        /// `examples/bagel/price_war.yaml`: the model names its two games, and
        /// the table's cells are the margins worked out by hand in
        /// src/cli/commands/examples (21,489.38 each if both hold, 25,585.252
        /// and 12,893.628 if one cuts, 19,188.939 each if both cut)
        #[test]
        fn the_bagel_price_war_names_its_games_and_gives_its_cells() {
            let model = case("model bagel price war");
            assert_eq!(model["games"], serde_json::json!(["price_war", "rivalry"]));
            assert_eq!(case("model bagel")["games"], serde_json::json!([]));
            let reports = case("game bagel price war");
            let cells = reports[0]["cells"].as_array().unwrap();
            let expected = [
                (["hold", "hold"], [21_489.38, 21_489.38]),
                (["hold", "cut"], [12_893.628, 25_585.252]),
                (["cut", "hold"], [25_585.252, 12_893.628]),
                (["cut", "cut"], [19_188.939, 19_188.939]),
            ];
            assert_eq!(cells.len(), expected.len());
            for (cell, (strategies, payoffs)) in cells.iter().zip(expected) {
                assert_eq!(cell["strategies"], serde_json::json!(strategies));
                close(number(cell, "/payoffs/0"), payoffs[0], 1e-6);
                close(number(cell, "/payoffs/1"), payoffs[1], 1e-6);
            }
            assert_eq!(reports[1]["kind"], "tournament");
        }

        /// `forge insights` in the browser: the three findings of
        /// `examples/bagel` (ADR-082), each with its command, in memory the
        /// same as on disk (`every_case_is_the_same_in_memory_and_on_disk`)
        #[test]
        fn the_bagels_insights_are_the_same_in_the_browser() {
            let plan = case("insights bagel");
            assert_eq!(plan["findings"][0]["check"], "near_break_even");
            assert_eq!(plan["findings"][0]["input"], "assumptions.price_per_dozen");
            close(
                number(&plan, "/findings/0/figures/inputs/0/break_even"),
                15.97,
                0.005,
            );
            let simulated = case("insights bagel simulate");
            let mean = &simulated["findings"][1];
            assert_eq!(mean["check"], "mean_is_not_plan");
            close(number(mean, "/figures/mean"), -15_925.94, 0.005);
            close(number(mean, "/plan"), 786.32, 0.005);
            let war = case("insights bagel price war");
            assert_eq!(war["findings"][0]["figures"]["kind"], "left_together");
            close(
                number(&war, "/findings/0/figures/better/payoffs/0"),
                21_489.38,
                0.005,
            );
        }

        #[test]
        fn mortgage_extra_payment_for_80000_of_interest() {
            close(
                number(&case("goal seek mortgage extra"), "/solution"),
                397.044_208,
                1e-6,
            );
        }

        /// ADR-083, step 4: a model with a `decision:` gets its figures from
        /// `simulate`, and Studio's ranges send `decision: false` to leave
        /// them out; anything but true or false is refused
        #[test]
        fn simulate_gives_the_decision_unless_told_not_to() {
            let model = "_forge_version: \"5.7.0\"\nstall:\n  open: 1\n  weather:\n    value: 0.45\n    \
                formula: \"=MC.Discrete({0.3, 0.6}, {0.5, 0.5})\"\nseason:\n  profit: {formula: \"=stall.open * \
                (30000 * stall.weather - 12000)\"}\nmonte_carlo:\n  iterations: 200\n  seed: 7\n  \
                sampling: latin_hypercube\n  outputs:\n    - variable: season.profit\ndecision:\n  \
                maximize: season.profit\n  options:\n    open: {}\n    closed: {scalars: {stall.open: 0}}\n";
            let request = |extra: Value| {
                let mut request = serde_json::json!({"files": {"m.yaml": model}, "main": "m.yaml"});
                request
                    .as_object_mut()
                    .unwrap()
                    .extend(extra.as_object().unwrap().clone());
                request
            };
            let with = run("simulate", &request(serde_json::json!({}))).unwrap();
            let decision = &with["monte_carlo_results"]["decision"];
            assert_eq!(decision["best"], "open");
            close(number(decision, "/evpi/value"), 1500.0, 1.0);
            for extra in [
                serde_json::json!({"decision": null}),
                serde_json::json!({"decision": true}),
            ] {
                assert_eq!(
                    run("simulate", &request(extra)).unwrap()["monte_carlo_results"]["decision"]
                        ["best"],
                    "open"
                );
            }
            let without =
                run("simulate", &request(serde_json::json!({"decision": false}))).unwrap();
            assert!(without["monte_carlo_results"].get("decision").is_none());
            assert_eq!(
                run("simulate", &request(serde_json::json!({"decision": "no"}))).unwrap_err(),
                "'decision' must be true or false"
            );
        }

        /// Studio's chance (F-STUDIO-THRESHOLD): the starter made uncertain,
        /// with `plan.profit < 1500` asked through `edit`, simulates in memory
        /// as the command line simulates the file on disk, 23.64% with 5000
        /// runs and seed 7 (`forge simulate starter.yaml -n 5000 --seed 7`)
        #[test]
        fn a_threshold_asked_through_edit_is_the_command_lines_chance() {
            let starter = std::fs::read_to_string(examples().join("starter.yaml")).unwrap();
            let edited = run(
                "edit",
                &serde_json::json!({"files": {"starter.yaml": starter}, "main": "starter.yaml", "changes": [
                    {"op": "make_uncertain", "path": "plan.units_per_month"},
                    {"op": "add_threshold", "path": "plan.profit", "value": "<1500"}]}),
            )
            .unwrap();
            let text = edited["files"]["starter.yaml"].as_str().unwrap();
            let request = serde_json::json!({"files": {"starter.yaml": text}, "main": "starter.yaml",
                "iterations": 5000, "seed": 7, "decision": false});
            let chance = |answer: Value| {
                answer["monte_carlo_results"]["outputs"]["plan.profit"]["thresholds"]["< 1500"]
                    .as_f64()
            };
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join("starter.yaml"), text).unwrap();
            assert_eq!(chance(run("simulate", &request).unwrap()), Some(0.2364));
            assert_eq!(
                chance(run_on_disk("simulate", &request, dir.path()).unwrap()),
                Some(0.2364)
            );
        }

        #[test]
        fn bagel_simulation_with_seed_7() {
            let result = case("simulate bagel");
            let profit = &result["monte_carlo_results"]["outputs"]["year.profit"];
            let above_zero = profit["thresholds"]["> 0"]
                .as_f64()
                .expect("P(year.profit > 0)");
            close(above_zero, 0.3476, 0.000_05);
        }

        #[test]
        fn bagel_decisions_and_options() {
            let tree = case("decision tree second shop");
            assert_eq!(tree["decision_policy"]["root"], "popup_first");
            close(number(&tree, "/root_expected_value"), 61_500.0, 0.005);
            let options = case("real options wait");
            assert_eq!(options["best_option"], "Wait up to a year");
        }

        #[test]
        fn the_browser_entry_point_answers_in_json() {
            let request = cases::request(
                &cases::all()
                    .into_iter()
                    .find(|c| c["name"] == "calculate starter")
                    .unwrap(),
                &examples(),
            );
            let answer: Value =
                serde_json::from_str(&call("calculate", &request.to_string())).unwrap();
            close(number(&answer, "/ok/scalars/plan.profit"), 1800.0, 1e-9);

            let missing: Value =
                serde_json::from_str(&call("calculate", r#"{"files": {}}"#)).unwrap();
            assert_eq!(
                missing["error"],
                "'main' names model.yaml, which is not in 'files'"
            );

            let unknown: Value = serde_json::from_str(&call("nope", r#"{"files": {}}"#)).unwrap();
            assert!(unknown["error"]
                .as_str()
                .unwrap()
                .starts_with("No tool named 'nope'"));
        }

        #[test]
        fn model_lists_inputs_and_formulas_in_file_order() {
            let model = case("model bagel");
            let first = &model["scalars"][0];
            assert_eq!(first["path"], "assumptions.price_per_dozen");
            assert_eq!(first["value"], 16.0);
            assert!(first["formula"].is_null());
            let profit = model["scalars"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["path"] == "year.profit")
                .unwrap();
            assert_eq!(profit["formula"], "=SUM(months.profit)");
            let months = &model["tables"][0];
            assert_eq!(months["name"], "months");
            assert_eq!(months["columns"][0]["name"], "month");
            assert_eq!(months["columns"][0]["rows"], 12);
            assert_eq!(months["columns"][2]["name"], "dozens");
            assert!(months["columns"][2]["formula"].is_string());
            let costs = &model["includes"][0];
            assert_eq!(costs["as"], "costs");
            assert!(costs["scalars"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["path"] == "@costs.ingredients.flour_per_kg"));
        }

        #[test]
        fn a_workbook_comes_back_through_import() {
            let exported = case("export bagel");
            assert!(exported["byte_count"].as_u64().unwrap() > 1000);
            // What stays in the YAML file is said, as forge export says it
            let said: Vec<&str> = exported["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| w.as_str().unwrap())
                .collect();
            assert!(
                said.iter()
                    .any(|w| w.starts_with("better: (on 1 line(s)) not exported")),
                "{said:?}"
            );
            assert!(
                said.iter()
                    .any(|w| w.starts_with("comments (") && w.contains("not exported")),
                "{said:?}"
            );
            let imported = run(
                "import",
                &serde_json::json!({"excel_base64": exported["excel_base64"], "name": "bagel.yaml"}),
            )
            .unwrap();
            assert_eq!(imported["main"], "bagel.yaml");
            let files = imported["files"].as_object().unwrap();
            assert!(
                files.contains_key("costs.yaml"),
                "files: {:?}",
                files.keys()
            );
            let calculated = run(
                "calculate",
                &serde_json::json!({"files": imported["files"], "main": "bagel.yaml"}),
            )
            .unwrap();
            close(number(&calculated, "/scalars/year.profit"), 786.32, 0.005);

            let refused = run(
                "import",
                &serde_json::json!({"excel_base64": "bm90IGEgd29ya2Jvb2s="}),
            );
            let message = refused.unwrap_err();
            assert!(message.contains("Failed to open Excel file"), "{message}");
        }

        /// `templates` lists the blocks `insert` adds, or answers one, and
        /// `insert` adds one to the bagel (ADR-075 step 6)
        #[test]
        fn templates_are_listed_and_inserted() {
            let all = run("templates", &serde_json::json!({})).unwrap();
            let names: Vec<&str> = all
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t["name"].as_str().unwrap())
                .collect();
            assert_eq!(
                names,
                ["game_of_two", "game_of_many", "tournament", "dynamics"]
            );
            let one = run("templates", &serde_json::json!({"name": "dynamics"})).unwrap();
            assert_eq!(one["default"], "new_population");
            assert_eq!(
                run("templates", &serde_json::json!({"name": "nothing"})).unwrap_err(),
                "Validation error: Unknown template 'nothing'. Available: game_of_two, game_of_many, tournament, dynamics"
            );
            let dir = examples().join("bagel");
            let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
            let files = serde_json::json!({"bagel.yaml": read("bagel.yaml"), "costs.yaml": read("costs.yaml")});
            let inserted = run(
                "edit",
                &serde_json::json!({"files": files, "main": "bagel.yaml",
                                    "changes": [{"op": "insert", "path": "tournament", "new_name": "league"}]}),
            )
            .unwrap();
            let text = inserted["files"]["bagel.yaml"].as_str().unwrap();
            assert!(text.contains("\n\ngames:\n  league_round:\n"), "{text}");
            assert!(text.contains("round: league_round"), "{text}");
        }

        /// `edit` changes the bagel's own files and answers the new text of
        /// each one that changed (ADR-075)
        #[test]
        fn edit_answers_the_files_it_changed() {
            let dir = examples().join("bagel");
            let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
            let files = serde_json::json!({"bagel.yaml": read("bagel.yaml"), "costs.yaml": read("costs.yaml")});
            let price = run(
                "model",
                &serde_json::json!({"files": files, "main": "bagel.yaml"}),
            )
            .unwrap()["scalars"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["formula"].is_null() && s["path"].as_str().unwrap().contains('.'))
                .unwrap()["path"]
                .as_str()
                .unwrap()
                .to_string();
            let edited = run(
                "edit",
                &serde_json::json!({"files": files, "main": "bagel.yaml",
                                    "changes": [{"op": "set_value", "path": price, "value": 123.5}]}),
            )
            .unwrap();
            let changed = edited["files"].as_object().unwrap();
            assert_eq!(changed.keys().collect::<Vec<_>>(), ["bagel.yaml"]);
            let before = read("bagel.yaml");
            let after = changed["bagel.yaml"].as_str().unwrap();
            assert_eq!(after.lines().count(), before.lines().count());
            let differ: Vec<&str> = after
                .lines()
                .zip(before.lines())
                .filter(|(a, b)| a != b)
                .map(|(a, _)| a)
                .collect();
            assert_eq!(differ.len(), 1, "{differ:?}");
            assert!(differ[0].contains("123.5"), "{differ:?}");
            // A rename, and every name that reads it
            let renamed = run(
                "edit",
                &serde_json::json!({"files": files, "main": "bagel.yaml",
                                    "changes": [{"op": "rename", "path": price, "new_name": "edit_renamed"}]}),
            )
            .unwrap();
            let last = price.rsplit('.').next().unwrap();
            let text = renamed["files"]["bagel.yaml"].as_str().unwrap();
            assert!(text.contains("edit_renamed:"), "{text}");
            assert!(!text.contains(&format!("{last}:")), "{text}");
            // An input made uncertain keeps its value as the plan, and the
            // model asks for a simulation
            let uncertain = run(
                "edit",
                &serde_json::json!({"files": files, "main": "bagel.yaml",
                                    "changes": [{"op": "make_uncertain", "path": price}]}),
            )
            .unwrap();
            let text = uncertain["files"]["bagel.yaml"].as_str().unwrap();
            assert!(text.contains("formula: \"=MC.Triangular("), "{text}");
            assert!(
                text.contains("\nmonte_carlo:\n  iterations: 5000\n"),
                "{text}"
            );

            let message = |request: Value| run("edit", &request).unwrap_err();
            assert_eq!(
                message(serde_json::json!({"files": files, "main": "bagel.yaml"})),
                "'changes' is required: a list of changes"
            );
            assert!(message(serde_json::json!({"files": files, "main": "bagel.yaml", "changes": [{"op": "move"}]}))
                .starts_with("'changes': unknown variant `move`"));
            assert_eq!(
                message(serde_json::json!({"files": files, "main": "bagel.yaml",
                                           "changes": [{"op": "delete", "path": "nothing"}]})),
                "Validation error: delete nothing: it is not in the model (bagel.yaml). No file was changed"
            );
            assert_eq!(
                message(serde_json::json!({"changes": []})),
                "'files' must be an object of file name to YAML text"
            );
        }
    }
}
