//! Validation of a Forge YAML model against the schema of its format
//!
//! Forge's own checks first, with messages that name the format a feature
//! needs, then the schema file of the model's `_forge_version` (1.0.0 and
//! 5.0.0 to 5.7.0), read by `schema_reader` (ADR-069).

use super::schema_reader::Schema;
use crate::error::{ForgeError, ForgeResult};
use yaml_serde::Value;

/// Validate YAML against the appropriate Forge JSON Schema based on _`forge_version`
///
/// # Errors
///
/// Returns an error if the YAML is missing `_forge_version`, specifies an unsupported
/// version, or fails schema validation.
pub fn validate_against_schema(yaml: &Value) -> ForgeResult<()> {
    // Extract the _forge_version to determine which schema to use
    let version = yaml
        .get("_forge_version")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            ForgeError::Validation(
                "Missing required field: _forge_version (the model format version). Add `_forge_version: \"5.1.0\"` as the first line of the file (the other values it takes are \"1.0.0\", \"5.0.0\", \"5.1.0\", \"5.2.0\", \"5.3.0\", \"5.4.0\", \"5.5.0\", \"5.6.0\" or \"5.7.0\", for a model that needs them)"
                    .to_string(),
            )
        })?;

    let Some(schema) = super::schema_reader::for_format(version) else {
        return Err(ForgeError::Validation(format!(
            "Unsupported _forge_version: '{version}'. Supported model formats: 1.0.0 (scalar-only), 5.0.0 (arrays/tables), 5.1.0 (5.0.0 plus the short form `price: 16`), 5.2.0 (5.1.0 plus period columns), 5.3.0 (5.2.0 plus empty cells), 5.4.0 (5.3.0 plus dates as scalars), 5.5.0 (5.4.0 plus games), 5.6.0 (5.5.0 plus `expect:`), 5.7.0 (5.6.0 plus `decision:`, empty cells among text and columns of more than one kind). This is the model format version, not the Forge version: write `_forge_version: \"5.1.0\"` for a new model (`\"5.2.0\"` if a table has a period column), or start from `forge examples starter`"
        )));
    };

    validate_with(yaml, version, schema)
}

/// `validate_against_schema` once the model format's schema is chosen.
fn validate_with(yaml: &Value, version: &str, schema: &Schema) -> ForgeResult<()> {
    // A section of a later format first, the latest first, so the message
    // names the format the file needs rather than the advice for a group
    check_decision(yaml, version)?;
    check_expect(yaml, version)?;
    check_short_form(yaml, version)?;
    check_period_columns(yaml, version)?;
    check_mixed_columns(yaml, version)?;
    check_empty_cells(yaml, version)?;
    check_date_scalars(yaml, version)?;
    check_formats(yaml, version)?;
    check_games(yaml, version)?;
    // Tables in a 1.0.0 model: say so before the schema reports the shapes
    if version == "1.0.0" {
        validate_v1_0_0_no_tables(yaml)?;
    }

    // The model as JSON, as the schema reads it
    let json_value: serde_json::Value = serde_json::to_value(yaml)
        .map_err(|e| ForgeError::Validation(format!("Failed to convert YAML to JSON: {e}")))?;
    let errors = schema.errors(&json_value);
    if errors.is_empty() {
        return Ok(());
    }
    Err(ForgeError::Validation(format!(
        "The model does not fit model format {version}:\n{}",
        super::schema_errors::describe_errors(&errors, &json_value, &schema.doc)
    )))
}

/// Whether model format `version` is `least` or later: 5.4.0 has everything
/// 5.3.0 has. 1.0.0 is earlier than every 5.x format.
#[must_use]
pub fn format_at_least(version: &str, least: &str) -> bool {
    let parts = |v: &str| -> Vec<u32> { v.split('.').map(|p| p.parse().unwrap_or(0)).collect() };
    parts(version) >= parts(least)
}

/// A `games:` section in a model of an earlier format: say which format has
/// it (ADR-068). A group named `games` that is not one reads as before.
fn check_games(yaml: &Value, version: &str) -> ForgeResult<()> {
    match yaml.get("games") {
        Some(section)
            if !format_at_least(version, "5.5.0")
                && crate::games::model::looks_like_games(section) =>
        {
            Err(ForgeError::Validation(format!(
                "'games' is a section of games, which model format 5.5.0 adds (ADR-068). Set \
                 `_forge_version: \"5.5.0\"` (this file says {version})"
            )))
        },
        _ => Ok(()),
    }
}

/// Whether a top-level `decision` is written as a choice between options:
/// `options:`, and `maximize:` or `minimize:` (ADR-083).
#[must_use]
pub fn is_written_decision(decision: &Value) -> bool {
    let has = |key: &str| decision.get(key).is_some();
    has("options") && (has("maximize") || has("minimize"))
}

/// A top-level `decision`: a choice between options from model format 5.7.0.
///
/// Before 5.7.0 it is a group, as it was (ADR-083). A choice in an earlier
/// format, a group in 5.7.0 or later, and a choice with no simulation to make
/// it on are each refused with what to do.
fn check_decision(yaml: &Value, version: &str) -> ForgeResult<()> {
    let Some(Value::Mapping(decision)) = yaml.get("decision") else {
        return Ok(());
    };
    let has = |key: &str| decision.contains_key(key);
    let choice = is_written_decision(&yaml["decision"]);
    // From 5.7.0 one with any of its keys is a decision, whatever it lacks:
    // the parser says what
    let group = !has("options") && !has("maximize") && !has("minimize");
    let why = match (format_at_least(version, "5.7.0"), choice) {
        (false, true) => format!(
            "'decision' is a choice between options, which model format 5.7.0 adds (ADR-083). \
             Set `_forge_version: \"5.7.0\"` (this file says {version})"
        ),
        (true, false) if group => format!(
            "From model format 5.7.0 a top-level `decision:` is a choice between options, with \
             `maximize:` or `minimize:` and `options:` (ADR-083). This file's is a group: rename \
             it, or keep the file at an earlier format (it says {version})"
        ),
        (true, true) if yaml.get("monte_carlo").is_none() => "'decision' is chosen on the \
             simulation's draws, so it needs a `monte_carlo:` section (ADR-083). A choice under \
             no uncertainty is a comparison of scenarios: `forge compare`"
            .to_string(),
        _ => return Ok(()),
    };
    Err(ForgeError::Validation(why))
}

/// Whether a model's top-level `expect` is written as the file's `expect:`
/// of format 5.6.0 (ADR-074) and could not be read as a group.
///
/// Each entry a number or an `=formula`, at least one of each (a group of
/// scalars with a bare formula, which `check_short_form` refuses; formulas
/// alone are a table), and no formula of the model reading it.
#[must_use]
pub fn is_written_expect(yaml: &Value) -> bool {
    let Some(Value::Mapping(top)) = yaml.get("expect") else {
        return false;
    };
    let formula = |v: &Value| v.as_str().is_some_and(|f| f.starts_with('='));
    let number = |v: &Value| matches!(v, Value::Number(_));
    top.values().all(|v| number(v) || formula(v))
        && top.values().any(number)
        && top.values().any(formula)
        && !reads_expect(yaml)
}

/// A scenario's `expect:`, or the file's, in a model of an earlier format:
/// say which format has it (ADR-074).
///
/// A top-level group named `expect` before 5.6.0 is a group, as it was,
/// unless it is written as the file's `expect:` ([`is_written_expect`]).
fn check_expect(yaml: &Value, version: &str) -> ForgeResult<()> {
    if format_at_least(version, "5.6.0") {
        return Ok(());
    }
    if is_written_expect(yaml) {
        return Err(ForgeError::Validation(format!(
            "'expect' states what the file should give, which model format 5.6.0 adds \
             (ADR-074). Set `_forge_version: \"5.6.0\"` (this file says {version})"
        )));
    }
    let Some(Value::Mapping(scenarios)) = yaml.get("scenarios") else {
        return Ok(());
    };
    let stated = scenarios.iter().find_map(|(name, scenario)| {
        scenario
            .as_mapping()
            .filter(|m| m.contains_key("expect"))
            .and(name.as_str())
    });
    stated.map_or(Ok(()), |name| {
        Err(ForgeError::Validation(format!(
            "'scenarios.{name}.expect' states what the scenario should give, which model \
             format 5.6.0 adds (ADR-074). Set `_forge_version: \"5.6.0\"` (this file says \
             {version})"
        )))
    })
}

/// Whether a formula of the model, outside a top-level `expect`, names an
/// entry of it (`expect.growth`, in any case).
fn reads_expect(yaml: &Value) -> bool {
    fn names(value: &Value) -> bool {
        match value {
            Value::String(f) => {
                let f = f.to_lowercase();
                f.starts_with('=')
                    && f.match_indices("expect.").any(|(at, _)| {
                        !f[..at]
                            .chars()
                            .next_back()
                            .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.')
                    })
            },
            Value::Sequence(items) => items.iter().any(names),
            Value::Mapping(m) => m.values().any(names),
            _ => false,
        }
    }
    yaml.as_mapping().is_some_and(|root| {
        root.iter()
            .any(|(k, v)| k.as_str() != Some("expect") && names(v))
    })
}

/// A period column in a model of an earlier format: say which format has it,
/// before the schema reports the keys it does not know.
fn check_period_columns(yaml: &Value, version: &str) -> ForgeResult<()> {
    let (Some(root), false) = (yaml.as_mapping(), format_at_least(version, "5.2.0")) else {
        return Ok(());
    };
    for (key, value) in root {
        let (Some(table), Some(columns)) = (key.as_str(), value.as_mapping()) else {
            continue;
        };
        let period = columns.iter().find_map(|(name, column)| {
            column
                .as_mapping()
                .filter(|m| crate::parser::periods::is_period_column(m))
                .and(name.as_str())
        });
        if let Some(column) = period {
            return Err(ForgeError::Validation(format!(
                "'{table}.{column}' is a period column (start, count, unit), which model format \
                 5.2.0 adds. Set `_forge_version: \"5.2.0\"` (this file says {version})"
            )));
        }
    }
    Ok(())
}

/// Every scalar written as a date (ADR-060), as `(path, text)`: at the top
/// level, in a group, as a mapping's `value:` and as a scenario's override.
fn date_scalars(yaml: &Value) -> Vec<(String, String)> {
    use crate::parser::looks_like_date;
    let date = |v: &Value| match v {
        Value::String(text) if looks_like_date(text) => Some(text.clone()),
        Value::Mapping(m) => match m.get("value") {
            Some(Value::String(text)) if looks_like_date(text) => Some(text.clone()),
            _ => None,
        },
        _ => None,
    };
    let mut found = Vec::new();
    let Some(root) = yaml.as_mapping() else {
        return found;
    };
    for (key, value) in root {
        let Some(key) = key.as_str() else { continue };
        if key.starts_with('_') {
            continue;
        }
        if let Some(text) = date(value) {
            found.push((key.to_string(), text));
            continue;
        }
        let Value::Mapping(group) = value else {
            continue;
        };
        if crate::parser::model::is_table(group) {
            continue;
        }
        for (name, child) in group {
            let Some(name) = name.as_str() else { continue };
            if let Some(text) = date(child) {
                found.push((format!("{key}.{name}"), text));
            }
            // A scenario's overrides, flat or under `scalars:`
            if key == "scenarios" {
                let overrides = match child {
                    Value::Mapping(m) => match m.get("scalars") {
                        Some(Value::Mapping(inner)) => Some(inner),
                        _ => Some(m),
                    },
                    _ => None,
                };
                for (var, v) in overrides.into_iter().flatten() {
                    if let (Some(var), Some(text)) = (var.as_str(), date(v)) {
                        found.push((format!("scenarios.{name}.{var}"), text));
                    }
                }
            }
        }
    }
    found
}

/// A `format:` in a model of an earlier format: say which format has it
/// (ADR-061).
fn check_formats(yaml: &Value, version: &str) -> ForgeResult<()> {
    if format_at_least(version, "5.4.0") {
        return Ok(());
    }
    let Some(root) = yaml.as_mapping() else {
        return Ok(());
    };
    let has_format = |v: &Value| matches!(v, Value::Mapping(m) if m.contains_key("format"));
    for (key, value) in root {
        let Some(key) = key.as_str() else { continue };
        if key.starts_with('_') {
            continue;
        }
        let found = if has_format(value) {
            Some(key.to_string())
        } else if let Value::Mapping(group) = value {
            group
                .iter()
                .find(|(_, child)| has_format(child))
                .and_then(|(name, _)| name.as_str())
                .map(|name| format!("{key}.{name}"))
        } else {
            None
        };
        if let Some(path) = found {
            return Err(ForgeError::Validation(format!(
                "'{path}' has a format:, which model format 5.4.0 adds (ADR-061). Set \
                 `_forge_version: \"5.4.0\"` (this file says {version})"
            )));
        }
    }
    Ok(())
}

/// A scalar written as a date in a model of an earlier format: say which
/// format has it. In 5.4.0, a month, an impossible date or one before
/// 1900-03-01 is refused with what is wanted (ADR-060).
fn check_date_scalars(yaml: &Value, version: &str) -> ForgeResult<()> {
    for (path, text) in date_scalars(yaml) {
        if format_at_least(version, "5.4.0") {
            super::variables::date_or_message(&text, &path).map_err(ForgeError::Validation)?;
        } else {
            return Err(ForgeError::Validation(format!(
                "'{path}' is the date {text}, and a date as a scalar is in model format 5.4.0 \
                 (ADR-060). Set `_forge_version: \"5.4.0\"` (this file says {version})"
            )));
        }
    }
    Ok(())
}

/// An empty cell (null in a column of data) in a model of an earlier format:
/// say which format has it, 5.3.0 among numbers (ADR-059) and 5.7.0 among
/// text (E-IMPORTED-BLANK-TEXT-CELL) or logical values
/// (E-IMPORTED-BLANK-BOOLEAN-CELL).
fn check_empty_cells(yaml: &Value, version: &str) -> ForgeResult<()> {
    if format_at_least(version, "5.7.0") {
        return Ok(());
    }
    for (table, name, values) in data_columns(yaml) {
        let Some(row) = values.iter().position(Value::is_null) else {
            continue;
        };
        let among = match values.iter().find(|v| !v.is_null()) {
            Some(Value::String(t)) if !super::arrays::is_valid_date_format(t) => Some((
                "text",
                "or write \"\" if the cell holds the text of length 0",
            )),
            Some(Value::Bool(_)) => {
                Some(("logical values", "or write false if the cell holds FALSE"))
            },
            _ => None,
        };
        if let Some((kind, or)) = among {
            return Err(ForgeError::Validation(format!(
                "'{table}.{name}' row {} is empty (null), and an empty cell among {kind} is \
                     in model format 5.7.0: TRUE to ISBLANK and not counted by COUNTA, as \
                     in Excel (ADR-059). Set `_forge_version: \"5.7.0\"` (this file says \
                     {version}), {or}",
                row + 1
            )));
        }
        if !format_at_least(version, "5.3.0") {
            return Err(ForgeError::Validation(format!(
                "'{table}.{name}' row {} is empty (null), which model format 5.3.0 adds: an \
                     empty cell, skipped by aggregates and read as 0 by formulas, as in Excel \
                     (ADR-059). Set `_forge_version: \"5.3.0\"` (this file says {version}), or \
                     write 0 if the value is 0",
                row + 1
            )));
        }
    }
    Ok(())
}

/// Each column of data of each table, as `(table, column, values)`: a list,
/// or the list of a column written with `value:`
fn data_columns(yaml: &Value) -> Vec<(&str, &str, &Vec<Value>)> {
    let mut found = Vec::new();
    for (key, value) in yaml.as_mapping().into_iter().flatten() {
        let (Some(table), Some(columns)) = (key.as_str(), value.as_mapping()) else {
            continue;
        };
        if !crate::parser::model::is_table(columns) {
            continue;
        }
        for (name, column) in columns {
            let values = match column {
                Value::Sequence(values) => values,
                Value::Mapping(rich) => match rich.get("value") {
                    Some(Value::Sequence(values)) => values,
                    _ => continue,
                },
                _ => continue,
            };
            found.push((table, name.as_str().unwrap_or("?"), values));
        }
    }
    found
}

/// A column of data of more than one kind in a model of an earlier format:
/// say that 5.7.0 reads it (ADR-095), naming the first row of another kind.
fn check_mixed_columns(yaml: &Value, version: &str) -> ForgeResult<()> {
    if format_at_least(version, "5.7.0") {
        return Ok(());
    }
    for (table, name, values) in data_columns(yaml) {
        let Some(((first, first_kind), (other, other_kind))) =
            super::mixed_column::mixed_rows(values)
        else {
            continue;
        };
        return Err(ForgeError::Validation(format!(
            "'{table}.{name}' holds values of more than one kind (row {} is {}, row {} {}), \
             which model format 5.7.0 reads, each cell as its kind, as in Excel (ADR-095). Set \
             `_forge_version: \"5.7.0\"` (this file says {version})",
            other + 1,
            other_kind,
            first + 1,
            first_kind,
        )));
    }
    Ok(())
}

/// Clear messages for the two likely mistakes with the 5.1.0 short form
/// (ADR-051), before the schema reports them as an unmatched `anyOf`.
///
/// # Errors
///
/// Returns an error if a pre-5.1.0 model uses a plain number as a scalar, or
/// if a group of scalars has a bare formula string.
fn check_short_form(yaml: &Value, version: &str) -> ForgeResult<()> {
    const SECTIONS: [&str; 9] = [
        "_forge_version",
        "_name",
        "_includes",
        "scenarios",
        "monte_carlo",
        "tornado",
        "decision_tree",
        "real_options",
        "bootstrap",
    ];
    let Value::Mapping(root) = yaml else {
        return Ok(());
    };
    for (key, value) in root {
        let Some(key) = key.as_str() else { continue };
        if SECTIONS.contains(&key)
            || key == "bayesian_network"
            || (key == "games" && format_at_least(version, "5.5.0"))
            || (key == "expect" && format_at_least(version, "5.6.0"))
            || (key == "decision" && format_at_least(version, "5.7.0"))
        {
            continue;
        }
        // `price: {value: 100}` is one scalar, not a group with an entry `value`
        if let Value::Mapping(m) = value {
            if (m.contains_key("value") || m.contains_key("formula"))
                && !crate::parser::model::is_table(m)
            {
                continue;
            }
        }
        let numbers: Vec<String> = match value {
            Value::Number(_) => vec![key.to_string()],
            Value::Mapping(group) if !crate::parser::model::is_table(group) => group
                .iter()
                .filter(|(_, v)| matches!(v, Value::Number(_)))
                .filter_map(|(k, _)| k.as_str().map(|k| format!("{key}.{k}")))
                .collect(),
            _ => Vec::new(),
        };
        if !format_at_least(version, "5.1.0") {
            if let Some(first) = numbers.first() {
                return Err(ForgeError::Validation(format!(
                    "'{first}' is a plain number, which is the short form of model format 5.1.0. \
                     Set `_forge_version: \"5.1.0\"`, or write it as `{{value: ..., formula: null}}` for {version}"
                )));
            }
        }
        if let Value::Mapping(group) = value {
            let is_scalar_group = !crate::parser::model::is_table(group)
                && group.values().any(|v| {
                    matches!(v, Value::Number(_))
                        || matches!(v, Value::Mapping(m) if m.contains_key("value") || m.contains_key("formula"))
                });
            if is_scalar_group {
                for (k, v) in group {
                    if let (Some(k), Value::String(f)) = (k.as_str(), v) {
                        if f.starts_with('=') {
                            return Err(ForgeError::Validation(format!(
                                "'{key}.{k}' is a formula in a group of scalars; write it as \
                                 `{k}: {{formula: \"{f}\"}}` so its result has a place in the file \
                                 (a bare formula string is a column, and belongs in a table)"
                            )));
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

/// Runtime validation: v1.0.0 models must NOT contain tables (arrays)
/// This provides a clear error message when users try to use v5.0.0 features in a v1.0.0 model
///
/// # Errors
///
/// Returns an error if the v1.0.0 model contains tables, arrays, or `monte_carlo` sections.
pub fn validate_v1_0_0_no_tables(yaml: &Value) -> ForgeResult<()> {
    if let Value::Mapping(map) = yaml {
        for (key, value) in map {
            let key_str = key.as_str().unwrap_or("");

            // Skip special keys
            if key_str == "_forge_version" || key_str == "_name" || key_str == "scenarios" {
                continue;
            }

            // Block monte_carlo in v1.0.0 (requires v5.0.0)
            if key_str == "monte_carlo" {
                return Err(ForgeError::Validation(
                    "monte_carlo requires v5.0.0+. \
                     Upgrade to _forge_version: \"5.0.0\" to use Monte Carlo simulation."
                        .to_string(),
                ));
            }

            // Check if this is a table (mapping with arrays)
            if let Value::Mapping(inner_map) = value {
                // Skip if this is a scalar (has value/formula keys)
                if inner_map.contains_key("value") || inner_map.contains_key("formula") {
                    continue;
                }

                // Check if any child contains arrays (indicates a table)
                for (col_key, col_value) in inner_map {
                    let col_key_str = col_key.as_str().unwrap_or("");

                    // Check for direct array values (table columns)
                    if matches!(col_value, Value::Sequence(_)) {
                        return Err(ForgeError::Validation(format!(
                            "v1.0.0 models do not support tables/arrays. Found table '{key_str}' with array column '{col_key_str}'.\n\
                            \n\
                            v1.0.0 only supports scalar values.\n\
                            To use tables/arrays, upgrade to v5.0.0:\n\
                            \n\
                            _forge_version: \"5.0.0\"\n\
                            \n\
                            Or convert your table to scalars using dot notation:\n\
                            {key_str}.{col_key_str}: {{ value: ..., formula: null }}\n\
                            {key_str}.{col_key_str}: {{ value: ..., formula: null }}"
                        )));
                    }

                    // Check for rich column format with array value
                    if let Value::Mapping(col_map) = col_value {
                        if let Some(Value::Sequence(_)) = col_map.get("value") {
                            return Err(ForgeError::Validation(format!(
                                "v1.0.0 models do not support tables/arrays. Found table '{key_str}' with array column '{col_key_str}' (rich format).\n\
                                \n\
                                v1.0.0 only supports scalar values.\n\
                                To use tables/arrays, upgrade to v5.0.0:\n\
                                \n\
                                _forge_version: \"5.0.0\""
                            )));
                        }
                    }

                    // Check for row formulas (string starting with =)
                    if let Value::String(s) = col_value {
                        if s.starts_with('=') {
                            return Err(ForgeError::Validation(format!(
                                "v1.0.0 models do not support tables/arrays. Found table '{key_str}' with formula column '{col_key_str}'.\n\
                                \n\
                                v1.0.0 only supports scalar values.\n\
                                To use tables/arrays, upgrade to v5.0.0:\n\
                                \n\
                                _forge_version: \"5.0.0\""
                            )));
                        }
                    }
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_schema_validates_tornado_section() {
        // Verify schema accepts valid tornado configuration
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            r#"_forge_version: "5.0.0"

price:
  value: 100

tornado:
  output: price
  inputs:
    - name: price
      low: 80
      high: 120
"#
        )
        .unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let yaml: Value = yaml_serde::from_str(&content).unwrap();
        let result = validate_against_schema(&yaml);
        result.unwrap();
    }

    /// F-SCHEMA-TORNADO-STEPS: a tornado calculates each input at its low
    /// and its high, so the schema takes `steps: 2` and no other
    #[test]
    fn the_schema_takes_only_two_steps_in_a_tornado() {
        let model = |steps: u32| {
            let text = format!(
                "_forge_version: \"5.0.0\"\n\nprice:\n  value: 100\n\ntornado:\n  output: price\n  steps: {steps}\n  inputs:\n    - name: price\n      low: 80\n      high: 120\n"
            );
            yaml_serde::from_str::<Value>(&text).unwrap_or(Value::Null)
        };
        assert!(validate_against_schema(&model(2)).is_ok());
        for steps in [3, 100_000_000] {
            assert!(validate_against_schema(&model(steps)).is_err(), "{steps}");
        }
    }

    #[test]
    fn test_schema_validates_decision_tree_section() {
        // Verify schema accepts valid decision_tree configuration
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            r#"_forge_version: "5.0.0"

decision_tree:
  name: "Simple Decision"
  root:
    type: decision
    branches:
      option_a:
        value: 100
      option_b:
        value: 200
"#
        )
        .unwrap();

        let content = std::fs::read_to_string(file.path()).unwrap();
        let yaml: Value = yaml_serde::from_str(&content).unwrap();
        let result = validate_against_schema(&yaml);
        result.unwrap();
    }

    fn validate_str(yaml: &str) -> ForgeResult<()> {
        validate_against_schema(&yaml_serde::from_str(yaml).unwrap())
    }

    #[test]
    fn test_schema_accepts_row_formula_starting_with_aggregate_name() {
        // "=MAX(" matched both RowFormula and AggregationFormula, so `oneOf` rejected it
        let result = validate_str(
            r#"
_forge_version: "5.0.0"
t:
  ebit: [100, -50]
  tax: "=MAX(0, ebit * 0.25)"
  total: "=SUM(ebit)"
"#,
        );
        result.unwrap();
    }

    #[test]
    fn test_schema_accepts_date_and_formula_arrays() {
        // Date strings and formula strings also match TextArray
        let result = validate_str(
            r#"
_forge_version: "5.0.0"
t:
  month: ["2025-01-01", "2025-02-01"]
  x: [1, 2]
  doubled: ["=x * 2", "=x * 2"]
"#,
        );
        result.unwrap();
    }

    #[test]
    fn test_schema_accepts_command_sections() {
        let result = validate_str(
            r#"
_forge_version: "5.0.0"
price:
  value: 100
real_options:
  method: binomial
bootstrap:
  iterations: 1000
  data: [1, 2, 3]
bayesian_network:
  name: "Example"
"#,
        );
        result.unwrap();
    }

    #[test]
    fn test_schema_still_rejects_invalid_column() {
        let result = validate_str(
            r#"
_forge_version: "5.0.0"
t:
  x: [1, "two", true]
"#,
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_v1_rejects_tables() {
        let yaml_str = r#"
_forge_version: "1.0.0"
data:
  values: [1, 2, 3]
"#;
        let yaml: Value = yaml_serde::from_str(yaml_str).unwrap();
        let result = validate_v1_0_0_no_tables(&yaml);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("v1.0.0"));
    }

    #[test]
    fn test_v1_allows_scalars() {
        let yaml_str = r#"
_forge_version: "1.0.0"
price:
  value: 100
  formula: null
"#;
        let yaml: Value = yaml_serde::from_str(yaml_str).unwrap();
        let result = validate_v1_0_0_no_tables(&yaml);
        assert!(result.is_ok());
    }

    #[test]
    fn test_v1_rejects_monte_carlo() {
        let yaml_str = r#"
_forge_version: "1.0.0"
monte_carlo:
  iterations: 1000
"#;
        let yaml: Value = yaml_serde::from_str(yaml_str).unwrap();
        let result = validate_v1_0_0_no_tables(&yaml);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("monte_carlo"));
    }

    #[test]
    fn test_missing_forge_version() {
        let yaml_str = r"
price:
  value: 100
";
        let yaml: Value = yaml_serde::from_str(yaml_str).unwrap();
        let result = validate_against_schema(&yaml);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("_forge_version"));
    }

    #[test]
    fn a_later_format_has_what_an_earlier_one_has() {
        assert!(format_at_least("5.5.0", "5.4.0"));
        assert!(format_at_least("5.4.0", "5.4.0"));
        assert!(!format_at_least("5.3.0", "5.4.0"));
        assert!(!format_at_least("1.0.0", "5.1.0"));
        assert!(!format_at_least("", "5.5.0"));
        // 5.5.0 is 5.4.0 plus games: a date as a scalar, a format:, an
        // empty cell and a period column are all read
        let yaml: Value = yaml_serde::from_str(
            "_forge_version: \"5.5.0\"\nlast: 2026-10-31\nprice: {value: 16, format: \"0.00\"}\n\
             t:\n  month: {start: 2026-12, count: 2, unit: month}\n  sales: [1, null]\n",
        )
        .unwrap();
        validate_against_schema(&yaml).unwrap();
    }

    #[test]
    fn test_unsupported_version() {
        let yaml_str = r#"
_forge_version: "99.0.0"
price:
  value: 100
"#;
        let yaml: Value = yaml_serde::from_str(yaml_str).unwrap();
        let result = validate_against_schema(&yaml);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Unsupported"));
    }

    fn refused(yaml_str: &str) -> String {
        let yaml: Value = yaml_serde::from_str(yaml_str).unwrap();
        validate_against_schema(&yaml).unwrap_err().to_string()
    }

    #[test]
    fn a_period_column_in_an_earlier_format_says_which_format_has_it() {
        let model = "_forge_version: \"5.1.0\"\nt:\n  month:\n    start: \"2026-01\"\n    count: 12\n    unit: month\n";
        assert_eq!(
            refused(model),
            "Validation error: 't.month' is a period column (start, count, unit), which model \
             format 5.2.0 adds. Set `_forge_version: \"5.2.0\"` (this file says 5.1.0)"
        );
    }

    #[test]
    fn a_format_in_an_earlier_format_says_which_format_has_it() {
        let top = "_forge_version: \"5.3.0\"\nprice:\n  value: 1\n  format: \"0.00\"\n";
        let group = "_forge_version: \"5.3.0\"\ng:\n  a:\n    value: 1\n    format: \"0.00\"\n";
        for (model, path) in [(top, "price"), (group, "g.a")] {
            assert_eq!(
                refused(model),
                format!(
                    "Validation error: '{path}' has a format:, which model format 5.4.0 adds \
                     (ADR-061). Set `_forge_version: \"5.4.0\"` (this file says 5.3.0)"
                )
            );
        }
    }

    /// E-IMPORTED-BLANK-TEXT-CELL: null among text is in 5.7.0, among
    /// numbers in 5.3.0 (ADR-059); each earlier format is told which
    #[test]
    fn an_empty_cell_in_an_earlier_format_says_which_format_has_it() {
        let text = |version: &str, column: &str| {
            format!("_forge_version: \"{version}\"\nt:\n  name: {column}\n")
        };
        let among_text = |version: &str| {
            format!(
                "Validation error: 't.name' row 2 is empty (null), and an empty cell among text \
                 is in model format 5.7.0: TRUE to ISBLANK and not counted by COUNTA, as in \
                 Excel (ADR-059). Set `_forge_version: \"5.7.0\"` (this file says {version}), \
                 or write \"\" if the cell holds the text of length 0"
            )
        };
        assert_eq!(refused(&text("5.6.0", "[a, null, b]")), among_text("5.6.0"));
        assert_eq!(
            refused(&text("5.6.0", "[true, null, false]")),
            "Validation error: 't.name' row 2 is empty (null), and an empty cell among logical \
             values is in model format 5.7.0: TRUE to ISBLANK and not counted by COUNTA, as in \
             Excel (ADR-059). Set `_forge_version: \"5.7.0\"` (this file says 5.6.0), or write \
             false if the cell holds FALSE"
        );
        assert_eq!(
            refused(&text("5.2.0", "{value: [a, null]}")),
            among_text("5.2.0")
        );
        assert_eq!(
            refused(&text("5.2.0", "[1, null]")),
            "Validation error: 't.name' row 2 is empty (null), which model format 5.3.0 adds: \
             an empty cell, skipped by aggregates and read as 0 by formulas, as in Excel \
             (ADR-059). Set `_forge_version: \"5.3.0\"` (this file says 5.2.0), or write 0 if \
             the value is 0"
        );
        for model in [
            text("5.7.0", "[a, null, b]"),
            text("5.7.0", "[true, null, false]"),
            text("5.6.0", "[1, null]"),
        ] {
            let yaml: Value = yaml_serde::from_str(&model).unwrap();
            validate_against_schema(&yaml).unwrap();
        }
        // A column of dates with an empty cell is the parser's to refuse
        let dates: Value = yaml_serde::from_str(&text("5.6.0", "[\"2026-01-31\", null]")).unwrap();
        assert!(check_empty_cells(&dates, "5.6.0").is_ok());
    }

    #[test]
    fn a_date_scalar_in_an_earlier_format_says_which_format_has_it() {
        assert_eq!(
            refused("_forge_version: \"5.3.0\"\nstart: \"2026-01-31\"\n"),
            "Validation error: 'start' is the date 2026-01-31, and a date as a scalar is in model \
             format 5.4.0 (ADR-060). Set `_forge_version: \"5.4.0\"` (this file says 5.3.0)"
        );
        // In 5.4.0 an impossible date is refused with what is wanted
        let reason = refused("_forge_version: \"5.4.0\"\nstart: \"2026-02-30\"\n");
        assert!(
            reason.contains("'start' is not a date: 2026-02-30"),
            "{reason}"
        );
    }

    #[test]
    fn a_schema_that_cannot_be_read_refuses_the_model_and_says_why() {
        let yaml: Value = yaml_serde::from_str("a: 1\n").unwrap();
        for (text, why) in [
            ("not json", "not JSON ("),
            ("{\"const\": 1}", "no words for Constant"),
        ] {
            let reason = validate_with(&yaml, "5.1.0", &Schema::from_text(text))
                .unwrap_err()
                .to_string();
            assert!(
                reason
                    .starts_with("Validation error: The model does not fit model format 5.1.0:\n")
                    && reason.contains("(a bug in Forge)")
                    && reason.contains(why),
                "{reason}"
            );
        }
    }

    #[test]
    fn a_model_that_is_not_text_keyed_cannot_become_json() {
        let reason = refused("_forge_version: \"5.1.0\"\n? [1, 2]\n: x\n");
        assert!(
            reason.starts_with("Validation error: Failed to convert YAML to JSON: "),
            "{reason}"
        );
    }

    #[test]
    fn a_table_in_a_1_0_0_model_is_refused_before_the_schema_speaks() {
        let reason = refused("_forge_version: \"1.0.0\"\nt:\n  x: [1, 2]\n");
        assert!(
            reason.contains("v1.0.0 models do not support tables/arrays"),
            "{reason}"
        );
    }

    #[test]
    fn what_is_not_a_mapping_or_not_text_keyed_has_no_scalars_to_check() {
        let list: Value = yaml_serde::from_str("- 1\n").unwrap();
        assert_eq!(date_scalars(&list), Vec::<(String, String)>::new());
        assert!(check_formats(&list, "5.0.0").is_ok());
        assert!(check_short_form(&list, "5.0.0").is_ok());
        let keys: Value =
            yaml_serde::from_str("1: \"2026-10-31\"\ng:\n  1: \"2026-10-31\"\n").unwrap();
        assert_eq!(date_scalars(&keys), Vec::<(String, String)>::new());
        assert!(check_formats(&keys, "5.0.0").is_ok());
    }

    fn v1(yaml_str: &str) -> ForgeResult<()> {
        let yaml: Value = yaml_serde::from_str(yaml_str).unwrap();
        validate_v1_0_0_no_tables(&yaml)
    }

    #[test]
    fn a_table_in_a_v1_model_is_refused_by_its_column() {
        let reason = v1("t:\n  x: [1, 2]\n").unwrap_err().to_string();
        assert!(
            reason.contains("Found table 't' with array column 'x'.\n"),
            "{reason}"
        );
        let reason = v1("t:\n  x:\n    value: [1, 2]\n").unwrap_err().to_string();
        assert!(
            reason.contains("Found table 't' with array column 'x' (rich format)."),
            "{reason}"
        );
        let reason = v1("t:\n  x: \"=1 + 2\"\n").unwrap_err().to_string();
        assert!(
            reason.contains("Found table 't' with formula column 'x'."),
            "{reason}"
        );
    }

    #[test]
    fn scalars_and_text_in_a_v1_model_are_not_tables() {
        assert!(v1("price: 5\ng:\n  a: 1\n  note: hello\n  b:\n    value: 2\n").is_ok());
        assert!(v1("- 1\n").is_ok());
    }
}
