//! The model read back after a change (ADR-075, decision 3): the change is
//! kept only when Forge reads the model valid, and reads in it that change
//! and nothing else, as Forge Studio checked each change it made (S9).

use super::uncertain::Expect;
use super::{Change, Kind, Op, Target, Value};
use crate::core::ArrayCalculator;
use crate::parser::parse_model_text;
use crate::types::{ColumnValue, ParsedModel, Variable};
use serde_json::Value as Json;
use std::collections::HashMap;

/// The model in `files`, `main` and the files it includes
pub(super) fn read(files: &HashMap<String, String>, main: &str) -> Result<ParsedModel, String> {
    let text = files
        .get(main)
        .ok_or_else(|| format!("'main' names {main}, which is not among the files"))?;
    parse_model_text(main, text, files).map_err(|e| e.to_string())
}

/// Whether Forge calculates the model: as `validate` does, and an uncertain
/// model at plan, each `MC.*` input at its plan figure (ADR-076)
pub(super) fn valid(model: &ParsedModel) -> Result<(), String> {
    model.check_table_lengths()?;
    let mut model = model.clone();
    for (name, input) in crate::monte_carlo::engine::plan_of(&model)? {
        model
            .set_input(&name, input.value)
            .expect("the engine read the input from this model");
    }
    ArrayCalculator::new(model)
        .calculate_all()
        .map(drop)
        .map_err(|e| e.to_string())
}

/// Whether `after` is `before` with `change` and nothing else
pub(super) fn only(
    before: &ParsedModel,
    after: &ParsedModel,
    target: &Target<'_>,
    kind: Kind,
    change: &Change,
) -> Result<(), String> {
    let chains = copies(before, target);
    let places = prefixes(&chains);
    let name = target.name.as_str();
    let scalar = |field: Option<&'static str>| {
        places
            .iter()
            .map(|at| {
                let mut path = at.clone();
                path.extend(["scalars", name]);
                path.extend(field);
                path
            })
            .collect::<Vec<_>>()
    };
    let column = |fields: &[&'static str]| {
        let (table, column) = name
            .rsplit_once('.')
            .expect("a column is named with its table");
        places
            .iter()
            .flat_map(|at| {
                fields.iter().map(move |field| {
                    let mut path = at.clone();
                    path.extend(["tables", table, field, column]);
                    path
                })
            })
            .collect::<Vec<_>>()
    };
    let sub = within(after, target);
    let mut was = snapshot(before);
    let mut now = snapshot(after);
    match (change.op, kind) {
        (Op::SetValue, Kind::Values) => copy(&mut was, &now, &column(&["columns"])),
        (Op::SetValue, _) => copy(&mut was, &now, &scalar(Some("value"))),
        (Op::SetFormula, Kind::Formula) => copy(&mut was, &now, &scalar(Some("formula"))),
        (Op::SetFormula, _) => copy(&mut was, &now, &column(&["row_formulas"])),
        (Op::Add, _) if sub.is_some_and(|m| m.scalars.contains_key(name)) => {
            remove(&mut now, &scalar(None));
        },
        (Op::Delete, Kind::Input | Kind::Formula) => remove(&mut was, &scalar(None)),
        // A column added or deleted (a rename is checked by its own)
        _ => {
            let entry = column(&["columns", "row_formulas", "formula_metadata"]);
            remove(
                if change.op == Op::Add {
                    &mut now
                } else {
                    &mut was
                },
                &entry,
            );
        },
    }
    if was != now {
        return Err("Forge reads the new text as more than this change, so it was not made".into());
    }
    let sub = sub.expect("the model is the same, with the same includes");
    if kind == Kind::Values {
        let of = |model: Option<&ParsedModel>| {
            model
                .and_then(|m| values_of(m, name))
                .map(ColumnValue::type_name)
        };
        let types = of(within(before, target)).zip(of(Some(sub)));
        if let Some((was, now)) = types.filter(|(was, now)| was != now) {
            return Err(format!(
                "Forge reads {name} in the new text as a column of {} and not of {}, so it was not made",
                plural(now),
                plural(was)
            ));
        }
    }
    if as_asked(sub, name, change) {
        Ok(())
    } else {
        Err(format!(
            "Forge reads {name} in the new text differently from what was asked, so it was not made"
        ))
    }
}

/// Whether `after` is `before` with the scalar of `target` made uncertain or
/// certain as `expect` says, and, when it says so, a `monte_carlo:` block,
/// and nothing else
pub(super) fn only_uncertainty(
    before: &ParsedModel,
    after: &ParsedModel,
    target: &Target<'_>,
    expect: &Expect,
) -> Result<(), String> {
    let chains = copies(before, target);
    let name = target.name.as_str();
    let mut paths: Vec<Vec<&str>> = prefixes(&chains)
        .into_iter()
        .flat_map(|at| {
            ["formula", "value"].into_iter().map(move |field| {
                let mut path = at.clone();
                path.extend(["scalars", name, field]);
                path
            })
        })
        .collect();
    if expect.block {
        paths.push(vec!["model", "analyses"]);
    }
    let mut was = snapshot(before);
    copy(&mut was, &snapshot(after), &paths);
    if was != snapshot(after) {
        return Err("Forge reads the new text as more than this change, so it was not made".into());
    }
    let sub = target
        .aliases
        .iter()
        .try_fold(after, |model, alias| {
            model.resolved_includes.get(alias).map(|r| &r.model)
        })
        .expect("the model is the same, with the same includes");
    let var = sub.scalars.get(name);
    let as_asked = var.is_some_and(|v| {
        v.formula == expect.formula && expect.value.is_none_or(|n| v.value == Some(n))
    }) && (!expect.block || after.analyses.iter().any(|a| a == "monte_carlo"));
    if as_asked {
        Ok(())
    } else {
        Err(format!(
            "Forge reads {name} in the new text differently from what was asked, so it was not made"
        ))
    }
}

/// Each chain of include aliases by which `model` reads the file of
/// `target`: its own, and any other, since a file that two includes reach
/// is read at both, and a change to it changes both
fn copies(model: &ParsedModel, target: &Target<'_>) -> Vec<Vec<String>> {
    let mut found = vec![target.aliases.clone()];
    if !target.aliases.is_empty() {
        chains_to(model, &target.file, &mut Vec::new(), &mut found);
    }
    found
}

/// Each chain from `model` down to an include of `file`, but those already
/// in `found`
fn chains_to(model: &ParsedModel, file: &str, on: &mut Vec<String>, found: &mut Vec<Vec<String>>) {
    for (alias, included) in &model.resolved_includes {
        on.push(alias.clone());
        if included.resolved_path.to_string_lossy() == file && !found.contains(on) {
            found.push(on.clone());
        }
        chains_to(&included.model, file, on, found);
        on.pop();
    }
}

/// The path in a [`snapshot`] to the model at the end of each chain
fn prefixes(chains: &[Vec<String>]) -> Vec<Vec<&str>> {
    chains
        .iter()
        .map(|chain| {
            let mut at: Vec<&str> = Vec::new();
            for alias in chain {
                at.extend(["includes", alias.as_str()]);
            }
            at.push("model");
            at
        })
        .collect()
}

/// Whether Forge reads at `name` what `change` asked for
fn as_asked(model: &ParsedModel, name: &str, change: &Change) -> bool {
    let var = model.scalars.get(name);
    let column = || {
        let (table, column) = name.rsplit_once('.')?;
        model.tables.get(table)?.row_formulas.get(column)
    };
    let values = || values_of(model, name);
    let reads = |v: &Variable| match &change.value {
        Some(Value::Number(n)) => v.value == Some(*n),
        _ => v.value.is_some(),
    };
    match change.op {
        Op::Delete
        | Op::Rename
        | Op::MakeUncertain
        | Op::MakeCertain
        | Op::AddStrategy
        | Op::DeleteStrategy
        | Op::AddPlayer
        | Op::DeletePlayer
        | Op::SetHabit
        | Op::Insert => true,
        Op::SetValue => match (&change.value, values()) {
            (Some(Value::List(items)), Some(values)) => column_reads(values, items),
            _ => var.is_some_and(reads),
        },
        Op::SetFormula => {
            var.and_then(|v| v.formula.as_ref()).or_else(column) == change.formula.as_ref()
        },
        Op::Add => var.map_or_else(
            || column() == change.formula.as_ref(),
            |v| {
                v.formula == change.formula
                    && v.metadata.unit == change.unit
                    && (change.value.is_none() || reads(v))
            },
        ),
    }
}

/// The model of the file the target is in: `model`, or the one it includes
/// by the target's aliases
fn within<'m>(model: &'m ParsedModel, target: &Target<'_>) -> Option<&'m ParsedModel> {
    target.aliases.iter().try_fold(model, |model, alias| {
        model.resolved_includes.get(alias).map(|r| &r.model)
    })
}

/// The values of the column `name` (`table.column`) in `model`
fn values_of<'m>(model: &'m ParsedModel, name: &str) -> Option<&'m ColumnValue> {
    let (table, column) = name.rsplit_once('.')?;
    model
        .tables
        .get(table)?
        .columns
        .get(column)
        .map(|c| &c.values)
}

/// A column's type, as a message names its values
fn plural(type_name: &str) -> &str {
    [
        ("Number", "numbers"),
        ("Date", "dates"),
        ("Text", "text"),
        ("Boolean", "true and false"),
    ]
    .iter()
    .find(|(name, _)| *name == type_name)
    .map_or(type_name, |(_, values)| values)
}

/// Whether a column holds the list a change gives: each number as given,
/// each date and each text as written; a row given as text that reads as a
/// number, as that number
fn column_reads(values: &ColumnValue, items: &[Value]) -> bool {
    let number = |item: &Value| match item {
        Value::Number(n) => Some(*n),
        Value::Text(text) => text.parse().ok(),
        Value::List(_) => None,
    };
    match values {
        ColumnValue::Number(numbers) => numbers
            .iter()
            .zip(items)
            .all(|(n, item)| number(item) == Some(*n)),
        ColumnValue::Date(dates) => dates
            .iter()
            .zip(items)
            .all(|(date, item)| matches!(item, Value::Text(text) if text == date)),
        ColumnValue::Text(texts) => texts
            .iter()
            .zip(items)
            .all(|(was, item)| matches!(item, Value::Text(text) if text == was)),
        _ => false,
    }
}

/// A model and the models it includes, by alias, as JSON
pub(super) fn snapshot(model: &ParsedModel) -> Json {
    let includes: serde_json::Map<String, Json> = model
        .resolved_includes
        .iter()
        .map(|(alias, included)| (alias.clone(), snapshot(&included.model)))
        .collect();
    serde_json::json!({"model": model, "includes": includes})
}

/// The value at `path`, followed key by key
fn at<'j>(json: &'j mut Json, path: &[&str]) -> Option<&'j mut Json> {
    path.iter().try_fold(json, |j, key| j.get_mut(*key))
}

/// Each of `paths` in `to` set to what it is in `from`
fn copy(to: &mut Json, from: &Json, paths: &[Vec<&str>]) {
    for path in paths {
        let value = path.iter().try_fold(from, |j, key| j.get(*key)).cloned();
        if let (Some(slot), Some(value)) = (at(to, path), value) {
            *slot = value;
        }
    }
}

/// Each of `paths` removed from `json`
fn remove(json: &mut Json, paths: &[Vec<&str>]) {
    for path in paths {
        let (key, parent) = path.split_last().expect("a path names a key");
        if let Some(map) = at(json, parent).and_then(Json::as_object_mut) {
            map.remove(*key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{locate, Change, Op, Value};
    use super::*;

    #[test]
    fn a_column_reads_as_asked_row_by_row() {
        let numbers = ColumnValue::Number(vec![20.0, 45.0]);
        let given = |items: &[Value]| column_reads(&numbers, items);
        assert!(given(&[Value::Number(20.0), Value::Text("45".into())]));
        assert!(!given(&[Value::Number(20.0), Value::Text("0x2d".into())]));
        assert!(!given(&[Value::Number(20.0), Value::List(vec![])]));
        let dates = ColumnValue::Date(vec!["2026-01-31".into()]);
        assert!(column_reads(&dates, &[Value::Text("2026-01-31".into())]));
        assert!(!column_reads(&dates, &[Value::Number(1.0)]));
        // Texts as written, not as numbers
        let texts = ColumnValue::Text(vec!["1.0".into()]);
        assert!(column_reads(&texts, &[Value::Text("1.0".into())]));
        assert!(!column_reads(&texts, &[Value::Text("1".into())]));
        assert!(!column_reads(&texts, &[Value::Number(1.0)]));
        // A column of another kind is never one edit wrote
        let flags = ColumnValue::Boolean(vec![true]);
        assert!(!column_reads(&flags, &[Value::Text("true".into())]));
    }

    fn model(text: &str) -> Result<ParsedModel, String> {
        read(
            &HashMap::from([("m.yaml".to_string(), text.to_string())]),
            "m.yaml",
        )
    }

    #[test]
    fn a_model_forge_cannot_calculate_is_not_valid() {
        let unequal = model("_forge_version: \"5.1.0\"\nt:\n  a: [1, 2]\n  b: [1]\n").unwrap();
        assert_eq!(
            valid(&unequal),
            Err("Table 't': Column 'b' has 1 rows, expected 2 rows".to_string())
        );
        let distribution =
            model("_forge_version: \"5.1.0\"\nx:\n  formula: \"=MC.Normal(1)\"\n").unwrap();
        assert!(valid(&distribution).unwrap_err().contains("MC.Normal"));
        // An uncertain model is calculated at plan
        let uncertain = model("_forge_version: \"5.1.0\"\nx:\n  formula: \"=MC.Normal(10, 1)\"\ny:\n  formula: \"=x * 2\"\n").unwrap();
        assert_eq!(valid(&uncertain), Ok(()));
        assert!(model("a: [\n").unwrap_err().contains("YAML"));
    }

    /// `only` for a change of `a` from `before` to `after`
    fn only_of(before: &str, after: &str, change: &Change) -> Result<(), String> {
        let before = model(before).unwrap();
        let after = model(after).unwrap();
        let target = locate(&before, "m.yaml", &change.path).unwrap();
        only(&before, &after, &target, target.kind(), change)
    }

    #[test]
    fn a_name_that_is_not_a_scalar_or_a_column_is_not_read_as_asked() {
        let m = model("_forge_version: \"5.1.0\"\nt:\n  a: [1]\n  b: =a * 2\n").unwrap();
        let formula = |op: Op, name: &str, text: &str| Change {
            op,
            path: name.into(),
            value: None,
            formula: Some(text.into()),
            unit: None,
            after: None,
            new_name: None,
            plays: None,
        };
        let set = |name: &str, text: &str| as_asked(&m, name, &formula(Op::SetFormula, name, text));
        // A column of a table
        assert!(set("t.b", "=a * 2"));
        assert!(!set("t.b", "=a * 3"));
        // No dot, a table that is not there, a column that is not there
        assert!(!set("b", "=a * 2"));
        assert!(!set("u.b", "=a * 2"));
        assert!(!set("t.c", "=a * 2"));
        assert!(!as_asked(&m, "u.b", &formula(Op::Add, "u.b", "=1")));
    }

    #[test]
    fn a_path_that_is_not_there_is_left_alone_when_copying_and_removing() {
        let from = serde_json::json!({"a": 2, "b": {"c": 3}});
        let mut to = serde_json::json!({"a": 1, "n": 5});
        // Only a path both have is copied
        copy(&mut to, &from, &[vec!["a"], vec!["zz"], vec!["b", "c"]]);
        assert_eq!(to, serde_json::json!({"a": 2, "n": 5}));
        // A parent that is missing or not an object removes nothing
        remove(&mut to, &[vec!["q", "r"], vec!["a", "x"]]);
        assert_eq!(to, serde_json::json!({"a": 2, "n": 5}));
        remove(&mut to, &[vec!["n"]]);
        assert_eq!(to, serde_json::json!({"a": 2}));
    }

    #[test]
    fn a_text_forge_reads_as_more_or_other_than_the_change_is_refused() {
        let set = Change {
            op: Op::SetValue,
            path: "a".into(),
            value: Some(Value::Number(3.0)),
            formula: None,
            unit: None,
            after: None,
            new_name: None,
            plays: None,
        };
        let before = "_forge_version: \"5.1.0\"\na: 1\nb: 2\n";
        assert_eq!(
            only_of(before, &before.replace("a: 1", "a: 3"), &set),
            Ok(())
        );
        assert_eq!(
            only_of(before, &before.replace("a: 1\nb: 2", "a: 3\nb: 4"), &set),
            Err(
                "Forge reads the new text as more than this change, so it was not made".to_string()
            )
        );
        assert_eq!(
            only_of(before, &before.replace("a: 1", "a: 4"), &set),
            Err(
                "Forge reads a in the new text differently from what was asked, so it was not made"
                    .to_string()
            )
        );
    }
}
