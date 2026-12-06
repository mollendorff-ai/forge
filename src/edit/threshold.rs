//! `add_threshold`: a chance asked of a simulation's output (the chance that
//! `plan.profit < 1500`), written into the main file's `monte_carlo.outputs`:
//! added to the output's `thresholds`, or a new output when the simulation
//! does not list it yet. The model is read back, and its simulation must be
//! the one before with that threshold and nothing else.

use super::text::parse;
use super::{check, js_number, Change, Kind, Target, Value};
use crate::monte_carlo::config::{MonteCarloConfig, OutputConfig};
use crate::monte_carlo::statistics::parse_threshold;
use crate::parser::read_sections;
use serde_json::Value as Json;
use std::collections::HashMap;

/// A threshold as edit writes it (`< 1500`), or why it is none
fn written(given: &str) -> Result<String, String> {
    let (op, figure) = parse_threshold(given)?;
    if !figure.is_finite() {
        return Err(format!(
            "{given} is not a threshold: its figure is a finite number"
        ));
    }
    Ok(format!("{op} {}", js_number(figure)))
}

/// The simulation a file asks for, when it has one Forge reads
fn simulation(text: &str) -> Option<MonteCarloConfig> {
    read_sections(text)
        .ok()
        .and_then(|sections| sections.get("monte_carlo").cloned())
        .and_then(|section| yaml_serde::from_value(section).ok())
}

/// The output of the simulation that `path` names: an output's variable is
/// a full name (simulate refuses a short one)
fn output_of(simulation: &MonteCarloConfig, path: &str) -> Option<usize> {
    simulation.outputs.iter().position(|o| o.variable == path)
}

/// The column `at` is at, as spaces
fn indent(text: &str, at: usize) -> String {
    let line = text[..at].rfind('\n').map_or(0, |i| i + 1);
    " ".repeat(text[line..at].chars().count())
}

/// `text` with `lines` on lines of their own after the node ending at `end`
fn after(text: &str, end: usize, lines: &str) -> String {
    let (head, tail) = text.split_at(end);
    if head.ends_with('\n') {
        format!("{head}{lines}\n{tail}")
    } else {
        format!("{head}\n{lines}{tail}")
    }
}

/// The main file's text with `threshold` asked of output `at`, or of a new
/// output `path` when the simulation does not list it
fn write(text: &str, at: Option<usize>, path: &str, threshold: &str) -> Result<String, String> {
    let outputs = parse(text)
        .ok()
        .and_then(|file| file.document())
        .and_then(|d| d.as_mapping())
        .and_then(|top| top.get_mapping("monte_carlo"))
        .and_then(|simulation| simulation.get_sequence("outputs"))
        .ok_or("the simulation lists no outputs (monte_carlo.outputs) to add it to")?;
    if outputs.is_flow_style() {
        return Err("its outputs are written on one line ([...]); edit adds to a block".into());
    }
    let quoted = format!("\"{threshold}\"");
    let Some(i) = at else {
        let pad = indent(text, outputs.byte_range().start as usize);
        let lines = format!("{pad}- variable: {path}\n{pad}  thresholds: [{quoted}]");
        return Ok(after(text, outputs.byte_range().end as usize, &lines));
    };
    let output = outputs
        .get(i)
        .and_then(|node| node.as_mapping().cloned())
        .filter(|output| !output.is_flow_style())
        .ok_or("its output is written on one line ({...}); edit changes a block")?;
    match output.get_sequence("thresholds") {
        Some(list) if list.is_flow_style() => {
            let close = list.byte_range().end as usize - 1;
            // After the last item, or after a comma the list already ends with
            let item = if list.is_empty() {
                quoted
            } else if text[..close].trim_end().ends_with(',') {
                format!(" {quoted}")
            } else {
                format!(", {quoted}")
            };
            Ok(format!("{}{item}{}", &text[..close], &text[close..]))
        },
        Some(list) => {
            let pad = indent(text, list.byte_range().start as usize);
            Ok(after(
                text,
                list.byte_range().end as usize,
                &format!("{pad}- {quoted}"),
            ))
        },
        None => {
            let pad = indent(text, output.byte_range().start as usize);
            Ok(after(
                text,
                output.byte_range().end as usize,
                &format!("{pad}thresholds: [{quoted}]"),
            ))
        },
    }
}

/// Whether the simulation read back is the one wanted
fn agrees(after: Option<&MonteCarloConfig>, want: &Json) -> Result<(), String> {
    if after.and_then(|a| serde_json::to_value(a).ok()).as_ref() == Some(want) {
        Ok(())
    } else {
        Err("Forge does not read the simulation back with that threshold alone".into())
    }
}

/// `add_threshold` in `files`, kept only when Forge reads the model back
/// with that threshold and nothing else
pub(super) fn apply(
    files: &mut HashMap<String, String>,
    main: &str,
    target: &Target<'_>,
    change: &Change,
) -> Result<(), String> {
    let Some(Value::Text(given)) = &change.value else {
        return Err("it needs `value`, the threshold: \"< 1500\", \"> 0\"".into());
    };
    let threshold = written(given)?;
    if !target.aliases.is_empty() {
        return Err("a simulation's output is a name of the main file".into());
    }
    if target.kind() == Kind::Absent {
        return Err("it is not in the model".into());
    }
    let text = &files[main];
    let before = simulation(text)
        .ok_or("the model has no monte_carlo: section; make an input uncertain first")?;
    let at = output_of(&before, &change.path);
    let mut want = serde_json::to_value(&before).expect("a simulation is JSON");
    if let Some(i) = at {
        let asked = before.outputs[i].all_thresholds();
        if asked
            .iter()
            .any(|t| written(t).as_deref() == Ok(threshold.as_str()))
        {
            return Err(format!("its simulation asks {threshold} already"));
        }
        want["outputs"][i]["thresholds"]
            .as_array_mut()
            .expect("an output's thresholds are a list")
            .push(Json::String(threshold.clone()));
    } else {
        let output: OutputConfig = serde_json::from_value(
            serde_json::json!({"variable": change.path, "thresholds": [threshold]}),
        )
        .expect("a variable and a threshold are an output");
        want["outputs"]
            .as_array_mut()
            .expect("a simulation's outputs are a list")
            .push(serde_json::to_value(output).expect("an output is JSON"));
    }
    let new = write(text, at, &change.path, &threshold)?;
    let mut changed = files.clone();
    changed.insert(main.to_string(), new);
    let read_back = check::read(&changed, main)
        .ok()
        .and_then(|_| simulation(&changed[main]));
    agrees(read_back.as_ref(), &want).map(|()| *files = changed)
}

#[cfg(test)]
mod tests {
    use super::super::{edit_files, Op};
    use super::*;

    /// A model with a simulation of `outputs` (the lines under `outputs:`)
    fn model(outputs: &str) -> String {
        format!(
            "_forge_version: \"5.4.0\"
_includes:
  - file: costs.yaml
    as: costs
x:
  value: 2
  formula: \"=MC.Triangular(1, 2, 3)\"
y:
  formula: \"=x * 2\"
z:
  formula: \"=x + @costs.rent\"

monte_carlo:
  iterations: 100   # few
  seed: 7
{outputs}"
        )
    }

    /// The main file after `add_threshold` of `value` at `path`, or why not
    fn ask(text: &str, path: &str, value: Option<Value>) -> Result<String, String> {
        let files = HashMap::from([
            ("model.yaml".to_string(), text.to_string()),
            (
                "costs.yaml".to_string(),
                "_forge_version: \"5.4.0\"\nrent: 900\n".to_string(),
            ),
        ]);
        let change = Change {
            op: Op::AddThreshold,
            path: path.into(),
            value,
            formula: None,
            unit: None,
            after: None,
            new_name: None,
            plays: None,
        };
        edit_files(&files, "model.yaml", &[change])
            .map(|mut changed| changed.remove("model.yaml").unwrap_or_default())
            .map_err(|e| e.to_string())
    }

    fn text(t: &str) -> Value {
        Value::Text(t.into())
    }

    /// An output with no thresholds gets the key, after its last line; one
    /// with a list on one line gets one more; an output not listed is added
    #[test]
    fn a_threshold_goes_where_the_file_writes_its_outputs() {
        let one =
            model("  outputs:\n    - variable: y\n      label: twice   # y\n    - variable: x\n");
        assert_eq!(
            ask(&one, "y", Some(text("<1500"))),
            Ok(one.replace(
                "label: twice   # y\n",
                "label: twice   # y\n      thresholds: [\"< 1500\"]\n"
            ))
        );
        let listed = model("  outputs:\n    - variable: y\n      thresholds: [\"> 0\"]\n");
        assert_eq!(
            ask(&listed, "y", Some(text(">= 4.5"))),
            Ok(listed.replace("[\"> 0\"]", "[\"> 0\", \">= 4.5\"]"))
        );
        let comma = model("  outputs:\n    - variable: y\n      thresholds: [\"> 0\",]\n");
        assert_eq!(
            ask(&comma, "y", Some(text("< 9"))),
            Ok(comma.replace("[\"> 0\",]", "[\"> 0\", \"< 9\"]"))
        );
        let empty = model("  outputs:\n    - variable: y\n      thresholds: []\n");
        assert_eq!(
            ask(&empty, "y", Some(text("=3"))),
            Ok(empty.replace("[]", "[\"= 3\"]"))
        );
        let block = model("  outputs:\n  - variable: y\n    thresholds:\n      - \"> 0\"\n");
        assert_eq!(
            ask(&block, "y", Some(text("< 1e-7"))),
            Ok(format!("{block}      - \"< 1e-7\"\n"))
        );
        let new = model("  outputs:\n    - variable: y\n");
        assert_eq!(
            ask(&new, "z", Some(text("> 1000"))),
            Ok(format!(
                "{new}    - variable: z\n      thresholds: [\"> 1000\"]\n"
            ))
        );
    }

    /// A file that ends on the output's last line, with no newline, ends on
    /// the threshold's
    #[test]
    fn a_file_with_no_last_newline_gets_none() {
        let bare = model("  outputs:\n    - variable: y");
        assert_eq!(
            ask(&bare, "y", Some(text("< 3"))),
            Ok(format!("{bare}\n      thresholds: [\"< 3\"]"))
        );
    }

    /// The simulation reads what edit wrote: the chance asked is in its answer
    #[test]
    fn the_simulation_reads_the_threshold_written() {
        let asked = ask(
            &model("  outputs:\n    - variable: y\n"),
            "y",
            Some(text("< 4")),
        );
        let read = asked
            .ok()
            .and_then(|t| simulation(&t))
            .map(|s| s.outputs[0].all_thresholds().join(","));
        assert_eq!(read.as_deref(), Some("< 4"));
    }

    /// Each refusal says why, and changes no file
    #[test]
    fn what_cannot_be_asked_is_refused_with_why() {
        let simulated = model("  outputs:\n    - variable: y\n      threshold: \"< 4\"\n");
        let refused = |text: &str, path: &str, value: Option<Value>| {
            ask(text, path, value).err().unwrap_or_default().replacen(
                &format!("Validation error: add_threshold {path}: "),
                "",
                1,
            )
        };
        let tail = ". No file was changed";
        for (path, value, why) in [
            (
                "y",
                None,
                "it needs `value`, the threshold: \"< 1500\", \"> 0\"",
            ),
            (
                "y",
                Some(Value::Number(4.0)),
                "it needs `value`, the threshold: \"< 1500\", \"> 0\"",
            ),
            (
                "y",
                Some(text("about 4")),
                "Invalid threshold format: about 4. Use '> 0', '< 100', etc.",
            ),
            (
                "y",
                Some(text("< inf")),
                "< inf is not a threshold: its figure is a finite number",
            ),
            ("y", Some(text("<4")), "its simulation asks < 4 already"),
            (
                "@costs.rent",
                Some(text("> 0")),
                "a simulation's output is a name of the main file",
            ),
            ("w", Some(text("> 0")), "it is not in the model"),
        ] {
            assert_eq!(
                refused(&simulated, path, value),
                format!("{why}{tail}"),
                "{path}"
            );
        }
        let plain = "_forge_version: \"5.4.0\"\ny: 2\n";
        assert_eq!(
            refused(plain, "y", Some(text("> 0"))),
            format!("the model has no monte_carlo: section; make an input uncertain first{tail}")
        );
        for (outputs, why) in [
            (
                "",
                "the simulation lists no outputs (monte_carlo.outputs) to add it to",
            ),
            (
                "  outputs: [{variable: y}]\n",
                "its outputs are written on one line ([...]); edit adds to a block",
            ),
            (
                "  outputs:\n    - {variable: y}\n",
                "its output is written on one line ({...}); edit changes a block",
            ),
        ] {
            assert_eq!(
                refused(&model(outputs), "y", Some(text("> 0"))),
                format!("{why}{tail}"),
                "{outputs}"
            );
        }
    }

    /// A simulation read back otherwise than wanted, or not at all, is refused
    #[test]
    fn a_simulation_read_back_otherwise_is_refused() {
        let read = simulation(&model("  outputs:\n    - variable: y\n"));
        let want = serde_json::to_value(&read).unwrap_or_default();
        assert_eq!(agrees(read.as_ref(), &want), Ok(()));
        let why =
            Err("Forge does not read the simulation back with that threshold alone".to_string());
        assert_eq!(agrees(None, &want), why);
        assert_eq!(agrees(read.as_ref(), &Json::Null), why);
    }
}
