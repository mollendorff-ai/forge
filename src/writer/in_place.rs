//! Edit a model's YAML text in place (ADR-051).
//!
//! `forge calculate` and `forge upgrade` change a few values in a file the
//! author wrote by hand. Serializing the whole document again would delete
//! comments, quotes and blank lines, so these functions edit the text itself,
//! line by line, and then read the result back to check that nothing else
//! changed. If a scalar is written in a layout they do not handle, they return
//! an error and the caller leaves the file alone.

mod verify;

use num_traits::ToPrimitive;
use verify::{verify_same_model, verify_values};
use yaml_serde::Value;

/// A scalar's place in the file: `["year", "profit"]` or `["total"]`.
pub type ScalarPath = Vec<String>;

/// A result to write into a `value:`: a number, or a date's text in a file of
/// model format 5.4.0 (ADR-060).
#[derive(Debug, Clone, PartialEq)]
pub enum Written {
    Number(f64),
    Date(String),
}

impl Written {
    /// As YAML text, reading back to the same value.
    fn yaml(&self) -> String {
        match self {
            Self::Number(n) => format_number(*n),
            Self::Date(text) => text.clone(),
        }
    }

    /// As the YAML value the file must hold afterwards.
    fn value(&self) -> Value {
        match self {
            Self::Number(n) => Value::from(*n),
            Self::Date(text) => Value::String(text.clone()),
        }
    }
}

/// Set the `value:` of each scalar, adding it after `formula:` when missing.
///
/// Returns the new text. Every other byte is kept.
///
/// # Errors
///
/// Returns an error if a scalar cannot be found, is written in a layout this
/// editor does not handle, or if the edited text does not read back as the
/// original with only those values changed.
pub fn set_values(text: &str, values: &[(ScalarPath, Written)]) -> Result<String, String> {
    let mut lines: Vec<String> = split_lines(text);
    for (path, value) in values {
        set_one(&mut lines, path, &value.yaml())?;
    }
    let edited = lines.concat();
    verify_values(text, &edited, values)?;
    Ok(edited)
}

/// `set_values` for a file of several YAML documents (ADR-052).
///
/// Each value goes to the document that defines its scalar (names are unique
/// across documents); each document is edited and checked on its own, and
/// the `---` lines between them are kept.
///
/// # Errors
///
/// Returns an error if a scalar is in no document, or if `set_values` fails
/// for a document.
pub fn set_values_multi(text: &str, values: &[(ScalarPath, Written)]) -> Result<String, String> {
    let mut chunks: Vec<(String, String)> = Vec::new(); // (separator line, body)
    let mut separator = String::new();
    let mut body = String::new();
    for line in text.split_inclusive('\n') {
        if crate::parser::is_document_separator(line) {
            chunks.push((std::mem::take(&mut separator), std::mem::take(&mut body)));
            separator = line.to_string();
        } else {
            body.push_str(line);
        }
    }
    chunks.push((separator, body));

    let mut placed = vec![false; values.len()];
    let mut out = String::new();
    for (separator, body) in chunks {
        let doc: Option<Value> = yaml_serde::from_str(&body).ok();
        let in_doc = |path: &ScalarPath| {
            doc.as_ref().is_some_and(|d| {
                let mut node = Some(d);
                for part in path {
                    node = node.and_then(|n| n.get(part.as_str()));
                }
                node.is_some()
            })
        };
        let mut mine: Vec<(ScalarPath, Written)> = Vec::new();
        for (i, (path, value)) in values.iter().enumerate() {
            if !placed[i] && in_doc(path) {
                placed[i] = true;
                mine.push((path.clone(), value.clone()));
            }
        }
        out.push_str(&separator);
        if mine.is_empty() {
            out.push_str(&body);
        } else {
            out.push_str(&set_values(&body, &mine)?);
        }
    }
    if let Some((path, _)) = values
        .iter()
        .zip(&placed)
        .find(|(_, p)| !**p)
        .map(|(v, _)| v)
    {
        return Err(format!(
            "'{}' was not found in any document",
            path.join(".")
        ));
    }
    Ok(out)
}

/// Set the `_forge_version` line of a model to `version`, every other line
/// kept as typed.
#[must_use]
pub fn set_format_version(text: &str, version: &str) -> String {
    split_lines(text)
        .iter()
        .map(|line| {
            if indent(line) == 0 && key_of(line).is_some_and(|(k, _)| k == "_forge_version") {
                replace_after_colon(line, &format!("\"{version}\""))
            } else {
                line.clone()
            }
        })
        .collect()
}

/// Rewrite a 5.0.0 model in the 5.1.0 short form (ADR-051).
///
/// - `name: {value: 16, formula: null}` (block or flow, no metadata) becomes `name: 16`
/// - `formula: null` lines are removed from inputs that keep metadata
/// - `value: null` lines are removed from formula scalars
/// - `_forge_version` becomes `"5.1.0"`
///
/// Comments on the removed lines are lost; every other line is kept as typed.
///
/// # Errors
///
/// Returns an error if the converted text does not parse to the same scalars,
/// tables and settings as the original.
pub fn to_short_form(text: &str) -> Result<String, String> {
    let lines = split_lines(text);
    let scalar_sections = scalar_sections(text);
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut section = String::new();
    let mut i = 0;
    while i < lines.len() {
        let line = &lines[i];
        if indent(line) == 0 && is_content(line) {
            section = key_of(line).map(|(k, _)| k).unwrap_or_default();
        }
        if indent(line) == 0 && key_of(line).is_some_and(|(k, _)| k == "_forge_version") {
            out.push(replace_after_colon(line, "\"5.1.0\""));
            i += 1;
            continue;
        }
        // Only scalars change: a top-level scalar, or a direct child of a
        // group of scalars. Tables and the analysis sections are kept as typed.
        let depth_ok = match scalar_sections.get(&section) {
            Some(ScalarSection::Scalar) => indent(line) == 0,
            Some(ScalarSection::Group(child_indent)) => indent(line) == *child_indent,
            None => false,
        };
        let in_scalar_block = match scalar_sections.get(&section) {
            Some(ScalarSection::Scalar) => indent(line) > 0,
            Some(ScalarSection::Group(child_indent)) => indent(line) > *child_indent,
            None => false,
        };
        if !depth_ok && !in_scalar_block {
            out.push(line.clone());
            i += 1;
            continue;
        }
        // A key with a block mapping of only `value:` (and `formula: null`)
        if let Some((name, rest)) = key_of(line).filter(|_| depth_ok) {
            let rest_trim = strip_comment(rest).trim();
            if rest_trim.is_empty() {
                let end = block_end(&lines, i);
                let children: Vec<usize> =
                    (i + 1..end).filter(|&j| is_content(&lines[j])).collect();
                let keys: Vec<(String, String)> = children
                    .iter()
                    .filter_map(|&j| {
                        key_of(&lines[j]).map(|(k, r)| (k, strip_comment(r).trim().to_string()))
                    })
                    .collect();
                // `value: <number>` alone, or with `formula: null`: an input
                let has_number = keys.iter().any(|(k, r)| k == "value" && is_plain_number(r));
                let only_value_and_null_formula = has_number
                    && (keys.len() == 1
                        || (keys.len() == 2
                            && keys.iter().any(|(k, r)| k == "formula" && is_null(r))));
                if only_value_and_null_formula
                    && children
                        .iter()
                        .all(|&j| indent(&lines[j]) == indent(&lines[children[0]]))
                {
                    let value = keys
                        .iter()
                        .find(|(k, _)| k == "value")
                        .map_or("", |(_, v)| v.as_str());
                    let ending = line_ending(line);
                    let head = &line[..line.len() - ending.len()];
                    let comment = comment_of(head);
                    let key_part = &head[..head.find(':').map_or(head.len(), |c| c + 1)];
                    let comment = if comment.is_empty() {
                        String::new()
                    } else {
                        format!("  {comment}")
                    };
                    out.push(format!("{key_part} {value}{comment}{ending}"));
                    // keep comment-only and blank lines that were inside the block
                    for inner in &lines[i + 1..end] {
                        if !is_content(inner) {
                            out.push(inner.clone());
                        }
                    }
                    let _ = name;
                    i = end;
                    continue;
                }
            } else if rest_trim.starts_with('{') && rest_trim.ends_with('}') {
                if let Some(short) = flow_input_to_number(rest_trim) {
                    out.push(replace_after_colon(line, &short));
                    i += 1;
                    continue;
                }
            }
        }
        // Drop `formula: null` and `value: null` lines inside scalar blocks
        if in_scalar_block {
            if let Some((k, r)) = key_of(line) {
                let r = strip_comment(r).trim().to_string();
                if (k == "formula" || k == "value") && is_null(&r) && comment_of(line).is_empty() {
                    i += 1;
                    continue;
                }
            }
        }
        out.push(line.clone());
        i += 1;
    }
    let converted = out.concat();
    verify_same_model(text, &converted)?;
    Ok(converted)
}

/// Where scalars live in a model: a top-level scalar, or a group of scalars
/// whose children are at the given indent.
enum ScalarSection {
    Scalar,
    Group(usize),
}

/// Top-level keys that hold scalars (not tables, not analysis sections).
const NOT_SCALARS: [&str; 11] = [
    "_forge_version",
    "_name",
    "_includes",
    "scenarios",
    "monte_carlo",
    "tornado",
    "decision_tree",
    "real_options",
    "bootstrap",
    "bayesian_network",
    "_metadata",
];

fn scalar_sections(text: &str) -> std::collections::HashMap<String, ScalarSection> {
    let mut out = std::collections::HashMap::new();
    let Ok(Value::Mapping(root)) = yaml_serde::from_str::<Value>(text) else {
        return out;
    };
    let lines = split_lines(text);
    for (key, value) in &root {
        let Some(key) = key.as_str() else { continue };
        if NOT_SCALARS.contains(&key) {
            continue;
        }
        match value {
            Value::Mapping(m) if m.contains_key("value") || m.contains_key("formula") => {
                if !crate::parser::model::is_table(m) {
                    out.insert(key.to_string(), ScalarSection::Scalar);
                }
            },
            Value::Mapping(m) if !crate::parser::model::is_table(m) => {
                let is_group = m.values().any(|v| {
                    matches!(v, Value::Number(_))
                        || matches!(v, Value::Mapping(c) if c.contains_key("value") || c.contains_key("formula"))
                });
                if is_group {
                    let start = lines
                        .iter()
                        .position(|l| indent(l) == 0 && key_of(l).is_some_and(|(k, _)| k == key));
                    if let Some(start) = start {
                        let child = (start + 1..lines.len())
                            .find(|&j| is_content(&lines[j]))
                            .map(|j| indent(&lines[j]));
                        if let Some(child) = child.filter(|c| *c > 0) {
                            out.insert(key.to_string(), ScalarSection::Group(child));
                        }
                    }
                }
            },
            _ => {},
        }
    }
    out
}

// ─────────────────────────────────────────────────────────────────────────────
// Finding and editing a scalar
// ─────────────────────────────────────────────────────────────────────────────

fn set_one(lines: &mut Vec<String>, path: &[String], value: &str) -> Result<(), String> {
    let name = path.join(".");
    let scalar =
        find_path(lines, path).ok_or_else(|| format!("'{name}' was not found in the file"))?;
    let line = lines[scalar].clone();
    // `find_path` returns a line that has a key
    let (_, rest) = key_of(&line).unwrap_or_default();
    let rest_trim = strip_comment(rest).trim().to_string();

    if rest_trim.is_empty() {
        // Block mapping: change `value:` or add it after `formula:`
        let end = block_end(lines, scalar);
        let children: Vec<usize> = (scalar + 1..end)
            .filter(|&j| is_content(&lines[j]))
            .collect();
        let Some(&first) = children.first() else {
            return Err(format!("'{name}' has an empty block"));
        };
        let child_indent = indent(&lines[first]);
        let direct: Vec<usize> = children
            .iter()
            .copied()
            .filter(|&j| indent(&lines[j]) == child_indent)
            .collect();
        let key_line = |key: &str| {
            direct
                .iter()
                .copied()
                .find(|&j| key_of(&lines[j]).is_some_and(|(k, _)| k == key))
        };
        if let Some(v) = key_line("value") {
            let current = key_of(&lines[v]).map(|(_, r)| strip_comment(r).trim().to_string());
            if !current.is_some_and(|c| c == value || same_number(&c, value)) {
                lines[v] = replace_after_colon(&lines[v], value);
            }
            return Ok(());
        }
        let formula = key_line("formula");
        let after = match formula {
            Some(f) if is_single_line_value(&lines[f]) => f,
            _ => *children.last().unwrap_or(&first),
        };
        let ending = line_ending(&lines[after]).to_string();
        let ending = if ending.is_empty() {
            "\n".to_string()
        } else {
            ending
        };
        if line_ending(&lines[after]).is_empty() {
            lines[after].push_str(&ending);
        }
        lines.insert(
            after + 1,
            format!("{}value: {value}{ending}", " ".repeat(child_indent)),
        );
        return Ok(());
    }

    if rest_trim.starts_with('{') && rest_trim.ends_with('}') {
        let edited = set_flow_value(&rest_trim, value)
            .ok_or_else(|| format!("'{name}' uses a flow mapping Forge cannot edit"))?;
        lines[scalar] = replace_after_colon(&line, &edited);
        return Ok(());
    }

    Err(format!(
        "'{name}' is not written as a mapping with `formula:`, so its result has nowhere to go"
    ))
}

/// The line index of the key at `path`, starting from the top level.
fn find_path(lines: &[String], path: &[String]) -> Option<usize> {
    let mut start = 0;
    let mut end = lines.len();
    let mut want_indent = Some(0);
    let mut found = None;
    for part in path {
        let child_indent = match want_indent {
            Some(i) => i,
            None => (start..end)
                .find(|&j| is_content(&lines[j]))
                .map(|j| indent(&lines[j]))?,
        };
        let idx = (start..end).find(|&j| {
            is_content(&lines[j])
                && indent(&lines[j]) == child_indent
                && key_of(&lines[j]).is_some_and(|(k, _)| k == *part)
        })?;
        found = Some(idx);
        start = idx + 1;
        end = block_end(lines, idx);
        want_indent = None;
    }
    found
}

/// One past the last content line of the block under the key at `i`.
fn block_end(lines: &[String], i: usize) -> usize {
    let base = indent(&lines[i]);
    let mut last = i;
    for (j, line) in lines.iter().enumerate().skip(i + 1) {
        if !is_content(line) {
            continue;
        }
        if indent(line) <= base {
            break;
        }
        last = j;
    }
    last + 1
}

/// Change the `value` entry of a one-line flow mapping, or add it.
fn set_flow_value(flow: &str, value: &str) -> Option<String> {
    let inner = &flow[1..flow.len() - 1];
    let mut entries = split_flow(inner)?;
    let mut set = false;
    for entry in &mut entries {
        let trimmed = entry.trim_start();
        if trimmed.starts_with("value:") || trimmed.starts_with("\"value\":") {
            let current = trimmed.split_once(':').map_or("", |(_, v)| v.trim());
            if !same_number(current, value) {
                let lead = &entry[..entry.len() - trimmed.len()];
                *entry = format!("{lead}value: {value}");
            }
            set = true;
        }
    }
    if !set {
        entries.push(format!(" value: {value}"));
    }
    let body = entries.join(",");
    let body = body.trim_end();
    let close = if inner.ends_with(' ') { " }" } else { "}" };
    Some(format!("{{{body}{close}"))
}

/// `{value: 16, formula: null}` as `16`; `None` if it has anything else.
fn flow_input_to_number(flow: &str) -> Option<String> {
    let entries = split_flow(&flow[1..flow.len() - 1])?;
    let mut value = None;
    let mut formula_null = false;
    for entry in &entries {
        let (k, v) = entry.split_once(':')?;
        let (k, v) = (k.trim(), v.trim());
        match k {
            "value" if is_plain_number(v) => value = Some(v.to_string()),
            "formula" if is_null(v) => formula_null = true,
            _ => return None,
        }
    }
    if entries.len() == 1 || (entries.len() == 2 && formula_null) {
        value
    } else {
        None
    }
}

/// Split the inside of a flow mapping at top-level commas.
fn split_flow(inner: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut depth = 0i32;
    for c in inner.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => {
                quote = None;
                current.push(c);
            },
            (None, '"' | '\'') => {
                quote = Some(c);
                current.push(c);
            },
            (None, '{' | '[') => {
                depth += 1;
                current.push(c);
            },
            (None, '}' | ']') => {
                depth -= 1;
                current.push(c);
            },
            (None, ',') if depth == 0 => out.push(std::mem::take(&mut current)),
            (_, c) => current.push(c),
        }
    }
    if quote.is_some() || depth != 0 {
        return None;
    }
    if !current.trim().is_empty() {
        out.push(current);
    }
    Some(out)
}

// ─────────────────────────────────────────────────────────────────────────────
// Line helpers
// ─────────────────────────────────────────────────────────────────────────────

fn split_lines(text: &str) -> Vec<String> {
    text.split_inclusive('\n').map(str::to_string).collect()
}

fn line_ending(line: &str) -> &str {
    if line.ends_with("\r\n") {
        "\r\n"
    } else if line.ends_with('\n') {
        "\n"
    } else {
        ""
    }
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn is_content(line: &str) -> bool {
    let t = line.trim();
    !t.is_empty()
        && !t.starts_with('#')
        && !crate::parser::is_document_separator(line)
        && line.trim_end() != "..."
}

/// The key and the text after its colon, for a `key: ...` line.
fn key_of(line: &str) -> Option<(String, &str)> {
    let t = line.trim_start_matches(' ');
    let t = t.trim_end_matches(['\n', '\r']);
    if t.starts_with('#') || t.starts_with('-') {
        return None;
    }
    let (key, rest) = if let Some(q) = t.chars().next().filter(|c| *c == '"' || *c == '\'') {
        let close = t[1..].find(q)? + 1;
        let after = &t[close + 1..];
        let rest = after.strip_prefix(':')?;
        (t[1..close].to_string(), rest)
    } else {
        let colon = t.find(": ").or_else(|| t.strip_suffix(':').map(str::len))?;
        (t[..colon].trim().to_string(), &t[colon + 1..])
    };
    Some((key, rest))
}

/// The text before a ` #` comment, outside quotes.
fn strip_comment(s: &str) -> &str {
    let mut quote: Option<char> = None;
    let bytes: Vec<char> = s.chars().collect();
    let mut byte_pos = 0;
    for (i, c) in bytes.iter().enumerate() {
        match (quote, *c) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(*c),
            (None, '#') if i == 0 || bytes[i - 1].is_whitespace() => return &s[..byte_pos],
            _ => {},
        }
        byte_pos += c.len_utf8();
    }
    s
}

/// The ` # comment` at the end of a line, if any (without the line ending).
fn comment_of(line: &str) -> String {
    let body = line.trim_end_matches(['\n', '\r']);
    let before = strip_comment(body);
    body[before.len()..].trim().to_string()
}

/// Replace what follows `key:` on a line, keeping indent, comment and ending.
fn replace_after_colon(line: &str, new_value: &str) -> String {
    let ending = line_ending(line);
    let body = &line[..line.len() - ending.len()];
    let lead = indent(body);
    let t = &body[lead..];
    let colon = if t.starts_with('"') || t.starts_with('\'') {
        let q = t.chars().next().unwrap_or('"');
        // A line `key_of` read has its quote closed
        t[1..].find(q).unwrap_or_default() + 2
    } else {
        t.find(':').unwrap_or(0)
    };
    let key = &body[..=(lead + colon)];
    let comment = comment_of(body);
    let comment = if comment.is_empty() {
        String::new()
    } else {
        format!("  {comment}")
    };
    format!("{key} {new_value}{comment}{ending}")
}

fn is_single_line_value(line: &str) -> bool {
    key_of(line).is_some_and(|(_, r)| {
        let r = strip_comment(r).trim();
        !r.is_empty() && !r.starts_with('|') && !r.starts_with('>')
    })
}

/// Two YAML scalars that are the same number (`16` and `16.0`).
fn same_number(a: &str, b: &str) -> bool {
    match (
        yaml_serde::from_str::<f64>(a),
        yaml_serde::from_str::<f64>(b),
    ) {
        (Ok(x), Ok(y)) => crate::core::precision::same(x, y) || (x.is_nan() && y.is_nan()),
        _ => false,
    }
}

fn is_null(s: &str) -> bool {
    matches!(s, "null" | "~" | "Null" | "NULL")
}

fn is_plain_number(s: &str) -> bool {
    !s.is_empty() && s.parse::<f64>().is_ok() && !s.contains(['"', '\''])
}

/// A number as YAML that reads back to the same `f64`.
#[must_use]
pub fn format_number(v: f64) -> String {
    if v.is_nan() {
        return ".nan".to_string();
    }
    if v.is_infinite() {
        return if v > 0.0 { ".inf" } else { "-.inf" }.to_string();
    }
    if let Some(whole) = v.to_i64().filter(|_| v.fract() == 0.0 && v.abs() < 1e15) {
        return format!("{whole}");
    }
    let mut plain = format!("{v}");
    // A whole number from 1e15 on prints as digits alone, which YAML reads
    // as an integer: past i64 (about 9.2e18) the file no longer parses. A
    // decimal point makes it a float of any size.
    if !plain.contains(['.', 'e', 'E']) {
        plain.push_str(".0");
    }
    if plain.len() <= 24 {
        return plain;
    }
    // Very large or very small: scientific with a decimal point, which YAML
    // 1.1 and 1.2 both read as a float.
    let sci = format!("{v:e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let mantissa = if mantissa.contains('.') {
        mantissa.to_string()
    } else {
        format!("{mantissa}.0")
    };
    let exp = exp.parse::<i32>().unwrap_or(0);
    format!("{mantissa}e{exp:+}")
}

#[cfg(test)]
mod tests {
    use super::verify::parse;
    use super::*;

    fn number(n: f64) -> Written {
        Written::Number(n)
    }

    fn set(text: &str, path: &str, n: f64) -> Result<String, String> {
        set_values(text, &paths(&[(path, n)]))
    }

    #[test]
    fn a_scalar_in_no_document_is_named() {
        let values = paths(&[("zz", 1.0)]);
        assert_eq!(
            set_values_multi(
                "a:\n  formula: \"=1\"\n---\nb:\n  formula: \"=2\"\n",
                &values
            ),
            Err("'zz' was not found in any document".to_string())
        );
    }

    #[test]
    fn a_dashed_line_in_the_middle_of_a_block_scalar_is_content() {
        let text =
            "a:\n  formula: \"=1\"\n  note: |\n    text\n    ---\n    ...\n    more\n  other: 1\n";
        let out = set(text, "a", 1.0).unwrap();
        assert!(
            out.contains("    ---\n    ...\n    more\n  other: 1\n"),
            "{out}"
        );
        assert_eq!(out.matches("value: 1").count(), 1, "{out}");
        assert!(is_content("    ---\n") && is_content("  ...\n"));
        assert!(!is_content("---\n") && !is_content("...\n"));
    }

    #[test]
    fn a_dashed_line_inside_a_block_scalar_does_not_split_a_document() {
        let text =
            "a:\n  formula: \"=1\"\n  note: |\n    ---\n    two\n---\nb:\n  formula: \"=2\"\n";
        let out = set_values_multi(text, &paths(&[("a", 1.0), ("b", 2.0)])).unwrap();
        assert!(out.contains("    ---\n    two\n---\nb:"), "{out}");
        assert_eq!(out.matches("value: 1").count(), 1, "{out}");
        assert_eq!(out.matches("value: 2").count(), 1, "{out}");
    }

    #[test]
    fn a_block_without_children_has_nowhere_to_put_a_value() {
        assert_eq!(
            set("a:\nb:\n  formula: \"=1\"\n", "a", 1.0),
            Err("'a' has an empty block".to_string())
        );
    }

    #[test]
    fn a_value_goes_after_the_last_line_of_a_formula_written_as_a_block() {
        let text = "a:\n  formula: |\n    =1+1\n";
        assert_eq!(
            set(text, "a", 2.0).unwrap(),
            "a:\n  formula: |\n    =1+1\n  value: 2\n"
        );
    }

    #[test]
    fn a_value_added_to_a_last_line_without_an_ending_gets_one() {
        assert_eq!(
            set("a:\n  formula: \"=1\"", "a", 1.0).unwrap(),
            "a:\n  formula: \"=1\"\n  value: 1\n"
        );
    }

    #[test]
    fn a_value_added_keeps_the_line_ending_of_the_file() {
        assert_eq!(
            set("a:\r\n  formula: \"=1\"\r\n", "a", 1.0).unwrap(),
            "a:\r\n  formula: \"=1\"\r\n  value: 1\r\n"
        );
    }

    #[test]
    fn a_flow_mapping_that_does_not_close_cannot_be_edited() {
        assert_eq!(
            set("a: {formula: 'x}\n", "a", 1.0),
            Err("'a' uses a flow mapping Forge cannot edit".to_string())
        );
    }

    #[test]
    fn a_flow_mapping_is_split_at_its_top_level_commas() {
        assert_eq!(
            split_flow("a: [1, 2], b: {c: 1, d: 2}, e: 'x, y'"),
            Some(vec![
                "a: [1, 2]".to_string(),
                " b: {c: 1, d: 2}".to_string(),
                " e: 'x, y'".to_string(),
            ])
        );
        assert_eq!(split_flow("a: 1, "), Some(vec!["a: 1".to_string()]));
        assert_eq!(split_flow("a: [1"), None);
        assert_eq!(split_flow("a: 'x"), None);
    }

    #[test]
    fn a_flow_input_becomes_a_number_only_when_it_is_one() {
        assert_eq!(flow_input_to_number("{value: 1}"), Some("1".to_string()));
        assert_eq!(
            flow_input_to_number("{value: 1, formula: null}"),
            Some("1".to_string())
        );
        assert_eq!(flow_input_to_number("{value: 1, value: 2}"), None);
        assert_eq!(flow_input_to_number("{value: 1, unit: CAD}"), None);
        assert_eq!(flow_input_to_number("{value: 1, formula: []"), None);
        assert_eq!(flow_input_to_number("{value}"), None);
    }

    #[test]
    fn a_quoted_key_is_read_with_its_quotes_removed() {
        assert_eq!(key_of("  \"a b\": 1\n"), Some(("a b".to_string(), " 1")));
        assert_eq!(key_of("'a b':\n"), Some(("a b".to_string(), "")));
        assert_eq!(key_of("\"abc"), None);
        assert_eq!(key_of("\"abc\" x"), None);
        assert_eq!(key_of("# a: 1"), None);
        assert_eq!(key_of("just text"), None);
        assert_eq!(key_of("- a: 1"), None);
    }

    #[test]
    fn a_value_replaces_what_follows_a_quoted_key() {
        assert_eq!(
            replace_after_colon("  \"a b\": 1  # why\n", "2"),
            "  \"a b\": 2  # why\n"
        );
        assert_eq!(replace_after_colon("'a': 1\r\n", "2"), "'a': 2\r\n");
    }

    #[test]
    fn a_nan_and_the_infinities_are_written_as_yaml() {
        assert_eq!(format_number(f64::NAN), ".nan");
        assert_eq!(format_number(f64::INFINITY), ".inf");
        assert_eq!(format_number(f64::NEG_INFINITY), "-.inf");
        assert_eq!(Written::Number(f64::NAN).yaml(), ".nan");
        assert_eq!(number(1.5).value(), Value::from(1.5));
    }

    #[test]
    fn a_result_that_does_not_read_back_as_written_is_refused() {
        // The text `true` is a date's text here, but YAML reads it as a boolean
        let values = vec![(vec!["a".to_string()], Written::Date("true".to_string()))];
        assert_eq!(
            set_values("a:\n  formula: \"=1\"\n", &values),
            Err("writing the results would have changed more than the values".to_string())
        );
    }

    #[test]
    fn a_collapsed_input_keeps_the_comments_and_blank_lines_inside_it() {
        let text = "_forge_version: \"5.0.0\"\nprice:\n  value: 16\n  # why\n\n  formula: null\n";
        assert_eq!(
            to_short_form(text).unwrap(),
            "_forge_version: \"5.1.0\"\nprice: 16\n  # why\n\n"
        );
    }

    #[test]
    fn a_comment_inside_a_scalar_that_keeps_metadata_is_kept() {
        let text = "_forge_version: \"5.0.0\"\nprice:\n  value: 16\n  formula: null\n  unit: CAD\n  # why\n";
        assert_eq!(
            to_short_form(text).unwrap(),
            "_forge_version: \"5.1.0\"\nprice:\n  value: 16\n  unit: CAD\n  # why\n"
        );
    }

    #[test]
    fn scalar_sections_are_found_by_where_their_children_start() {
        let sections = scalar_sections(
            "a:\n  value: 1\ng:\n  x: 1\nm:\n  x: hi\ng2:\n  b:\n    formula: \"=1\"\nflow: {x: 1}\nt:\n  value: [1, 2]\n  other: [3, 4]\n",
        );
        let child_indent = |key: &str| {
            sections.get(key).map(|section| match section {
                ScalarSection::Scalar => 0,
                ScalarSection::Group(indent) => *indent,
            })
        };
        assert_eq!(child_indent("a"), Some(0));
        assert_eq!(child_indent("g"), Some(2));
        assert_eq!(child_indent("g2"), Some(2));
        // A group written in flow has no children on lines of their own, and a
        // table with a column called value is not a scalar
        assert_eq!(child_indent("flow"), None);
        assert_eq!(child_indent("m"), None);
        assert_eq!(child_indent("t"), None);
        // A key that is not text, and a document that is not a mapping
        assert!(scalar_sections("1:\n  value: 1\n").is_empty());
        assert!(scalar_sections("- 1\n").is_empty());
        // A document indented as a whole has no top-level keys to find
        assert!(scalar_sections("  g:\n    x: 1\n").is_empty());
    }

    #[test]
    fn a_scalar_that_cannot_take_a_result_in_one_document_fails_the_whole_write() {
        assert_eq!(
            set_values_multi("a: 5\n---\nb:\n  formula: \"=1\"\n", &paths(&[("a", 1.0)])),
            Err(
                "'a' is not written as a mapping with `formula:`, so its result has nowhere to go"
                    .to_string()
            )
        );
    }

    #[test]
    fn a_path_missing_from_the_file_is_named() {
        let text = "a:\n  formula: \"=1\"\nb:\n";
        assert_eq!(
            set(text, "zz", 1.0),
            Err("'zz' was not found in the file".to_string())
        );
        assert_eq!(
            set(text, "b.q", 1.0),
            Err("'b.q' was not found in the file".to_string())
        );
    }

    #[test]
    fn a_flow_mapping_keeps_its_value_when_it_is_the_same_number() {
        let text = "a: {formula: \"=1\", value: 5}\n";
        assert_eq!(set(text, "a", 5.0).unwrap(), text);
        assert_eq!(
            set(text, "a", 6.0).unwrap(),
            "a: {formula: \"=1\", value: 6}\n"
        );
    }

    #[test]
    fn a_flow_mapping_keeps_the_space_before_its_closing_brace() {
        assert_eq!(
            set("a: { formula: \"=1\" }\n", "a", 2.0).unwrap(),
            "a: { formula: \"=1\" , value: 2 }\n"
        );
    }

    #[test]
    fn a_flow_input_with_metadata_is_kept_as_typed_in_the_short_form() {
        let text = "_forge_version: \"5.0.0\"\nprice: {value: 1, unit: CAD}\n";
        assert_eq!(
            to_short_form(text).unwrap(),
            "_forge_version: \"5.1.0\"\nprice: {value: 1, unit: CAD}\n"
        );
    }

    #[test]
    fn a_file_that_does_not_parse_is_not_converted() {
        let reason = to_short_form("_forge_version: \"5.0.0\"\nfoo: [\n").unwrap_err();
        assert!(
            reason.starts_with("the edited file does not parse"),
            "{reason}"
        );
    }

    #[test]
    fn the_numbers_of_two_scalars_are_the_same_by_value() {
        assert!(same_number("16", "16.0"));
        assert!(same_number(".nan", ".nan"));
        assert!(!same_number("16", "17"));
        assert!(!same_number("16", "x"));
    }

    #[test]
    fn a_whole_number_below_1e15_is_written_without_a_point() {
        assert_eq!(format_number(16.0), "16");
        assert_eq!(format_number(-0.0), "0");
        assert_eq!(format_number(999_999_999_999_999.0), "999999999999999");
        assert_ne!(format_number(1e15), "1000000000000000");
        assert_eq!(format_number(2.5), "2.5");
    }

    fn paths(items: &[(&str, f64)]) -> Vec<(ScalarPath, Written)> {
        items
            .iter()
            .map(|(p, v)| {
                (
                    p.split('.').map(str::to_string).collect(),
                    Written::Number(*v),
                )
            })
            .collect()
    }

    #[test]
    fn a_date_is_written_as_its_text() {
        let text = "_forge_version: \"5.4.0\"\nend:\n  formula: \"=DATE(2026, 10, 31)\"\n";
        let values = vec![(
            vec!["end".to_string()],
            Written::Date("2026-10-31".to_string()),
        )];
        let edited = set_values(text, &values).unwrap();
        assert!(edited.contains("  value: 2026-10-31\n"), "{edited}");
    }

    #[test]
    fn adds_value_after_formula_and_keeps_everything_else() {
        let text = "_forge_version: \"5.1.0\"\n# My plan. Keep this.\nassumptions:\n  price: 16   # per dozen\n\nyear:\n  revenue:\n    formula: \"=assumptions.price * 100\"  # yearly\n    unit: CAD\n";
        let out = set_values(text, &paths(&[("year.revenue", 1600.0)])).unwrap();
        assert_eq!(
            out,
            "_forge_version: \"5.1.0\"\n# My plan. Keep this.\nassumptions:\n  price: 16   # per dozen\n\nyear:\n  revenue:\n    formula: \"=assumptions.price * 100\"  # yearly\n    value: 1600\n    unit: CAD\n"
        );
    }

    #[test]
    fn replaces_an_existing_value_and_keeps_its_comment() {
        let text = "_forge_version: \"5.0.0\"\nout:\n  total:\n    value: null   # filled by forge\n    formula: \"=1 + 1\"\n";
        let out = set_values(text, &paths(&[("out.total", 2.5)])).unwrap();
        assert_eq!(
            out,
            "_forge_version: \"5.0.0\"\nout:\n  total:\n    value: 2.5  # filled by forge\n    formula: \"=1 + 1\"\n"
        );
    }

    #[test]
    fn edits_flow_mappings() {
        let text = "x:\n  a: {formula: \"=1, 2\"}\n  b: {value: null, formula: \"=3\"}\n";
        let out = set_values(text, &paths(&[("x.a", 1.0), ("x.b", 3.0)])).unwrap();
        assert_eq!(
            out,
            "x:\n  a: {formula: \"=1, 2\", value: 1}\n  b: {value: 3, formula: \"=3\"}\n"
        );
    }

    #[test]
    fn top_level_scalar() {
        let text = "total:\n  formula: \"=2 * 3\"\n";
        assert_eq!(
            set_values(text, &paths(&[("total", 6.0)])).unwrap(),
            "total:\n  formula: \"=2 * 3\"\n  value: 6\n"
        );
    }

    #[test]
    fn a_bare_number_has_nowhere_to_put_a_result() {
        let err = set_values("x:\n  a: 5\n", &paths(&[("x.a", 6.0)])).unwrap_err();
        assert!(err.contains("nowhere to go"), "{err}");
    }

    #[test]
    fn numbers_read_back_exactly() {
        for v in [
            0.1,
            1.0 / 3.0,
            -42.0,
            1e-9,
            6.02e23,
            1e15,
            -0.0,
            123_456.789,
            // Whole numbers past i64: written as digits alone, YAML read
            // them as an integer that does not fit (found by
            // src/lib.rs (its properties tests), calculating_again_changes_nothing)
            1e20,
            -9_999_999_999_999_970_000.0,
            9.3e18,
            -1e24,
        ] {
            let s = format_number(v);
            let back: f64 = yaml_serde::from_str(&s).unwrap();
            assert!(
                back.to_bits() == v.to_bits() || crate::core::precision::same(back, v),
                "{v} -> {s} -> {back}"
            );
            // As part of a file, read without knowing it is a number
            let in_file: Value = parse(&format!("x: {s}\n")).unwrap();
            let back = in_file["x"].as_f64().unwrap();
            assert!(
                back.to_bits() == v.to_bits() || crate::core::precision::same(back, v),
                "{v} -> {s} -> {back} in a file"
            );
        }
    }

    #[test]
    fn short_form_leaves_analysis_sections_and_tables_alone() {
        let text = "_forge_version: \"5.0.0\"\ndecision_tree:\n  name: t\n  root:\n    type: decision\n    branches:\n      stay:\n        value: 0\n      go:\n        cost: 5\n        value: 10\nsales:\n  amount:\n    value: [1, 2]\n    unit: CAD\n";
        let out = to_short_form(text).unwrap();
        assert_eq!(out, text.replace("\"5.0.0\"", "\"5.1.0\""));
    }

    #[test]
    fn short_form_conversion_keeps_comments_and_meaning() {
        let text = "_forge_version: \"5.0.0\"\n# inputs\nassumptions:\n  price:   # per dozen\n    value: 16\n    formula: null\n  rate: {value: 0.03, formula: null}\n  rent:\n    value: 4800\n    formula: null\n    unit: CAD\nyear:\n  total:\n    value: null\n    formula: \"=assumptions.price * 2\"\n";
        let out = to_short_form(text).unwrap();
        assert_eq!(
            out,
            "_forge_version: \"5.1.0\"\n# inputs\nassumptions:\n  price: 16  # per dozen\n  rate: 0.03\n  rent:\n    value: 4800\n    unit: CAD\nyear:\n  total:\n    formula: \"=assumptions.price * 2\"\n"
        );
    }

    mod large_numbers {
        //! A result that is a whole number too large for a 64-bit integer
        //! (from about 9.2e18) is written back to the model so that it reads as the
        //! same number. `forge calculate` wrote it as digits alone, which YAML reads
        //! as an integer: the edited file did not parse, and Forge refused to write
        //! any result ("results not written, the file is unchanged"). Found by
        //! src/lib.rs (its properties tests) (`calculating_again_changes_nothing`).

        use crate::cli::calculate_core;

        #[test]
        fn a_whole_number_past_i64_is_written_and_read_back() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("big.yaml");
            std::fs::write(
                &path,
                "_forge_version: \"5.1.0\"\ns:\n  x: 10000000000\n  big: {formula: \"=s.x * s.x\"}\n  neg: {formula: \"=-s.x * 999999999.999999\"}\n",
            )
            .unwrap();
            let first = calculate_core(&path, false, None).unwrap();
            assert_eq!(first.scalars["s.big"], Some(1e20));
            let written = std::fs::read_to_string(&path).unwrap();
            // The written file calculates again to the same numbers
            let again = calculate_core(&path, true, None).unwrap();
            assert_eq!(again.scalars["s.big"], Some(1e20), "{written}");
            assert_eq!(again.scalars["s.neg"], first.scalars["s.neg"], "{written}");
        }
    }

    mod float_noise {
        //! Numbers Forge writes or prints have at most 15 significant digits, as in
        //! Excel (Session Prompt part 1, item 2; `core::precision`). `forge calculate`
        //! wrote `418.3299999999999` and `2170.9700000000003`, and the bagel dry run
        //! printed `year.worst_month_profit = -7935.533406400002`: binary rounding
        //! noise in the last digits. The engine keeps full precision between formulas.

        use crate::cli::calculate_core;
        use crate::core::precision::to_15_digits;
        use std::path::{Path, PathBuf};

        /// Every YAML file under `dir`, at any depth, sorted.
        fn yaml_files(dir: &Path) -> Vec<PathBuf> {
            let mut out = Vec::new();
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    out.extend(yaml_files(&path));
                } else if path.extension().is_some_and(|e| e == "yaml") {
                    out.push(path);
                }
            }
            out.sort();
            out
        }

        fn copy_dir(from: &Path, to: &Path) {
            std::fs::create_dir_all(to).unwrap();
            for entry in std::fs::read_dir(from).unwrap() {
                let path = entry.unwrap().path();
                let target = to.join(path.file_name().unwrap());
                if path.is_dir() {
                    copy_dir(&path, &target);
                } else {
                    std::fs::copy(&path, &target).unwrap();
                }
            }
        }

        /// The numbers with more than 15 significant digits in a YAML document, with
        /// where they are.
        fn noisy_yaml(value: &yaml_serde::Value, at: &str, out: &mut Vec<String>) {
            match value {
                yaml_serde::Value::Number(n) => {
                    if let Some(v) = n.as_f64().filter(|_| n.is_f64()) {
                        if to_15_digits(v).to_bits() != v.to_bits() {
                            out.push(format!("{at} = {v}"));
                        }
                    }
                },
                yaml_serde::Value::Sequence(items) => {
                    for (i, item) in items.iter().enumerate() {
                        noisy_yaml(item, &format!("{at}[{i}]"), out);
                    }
                },
                yaml_serde::Value::Mapping(map) => {
                    for (k, v) in map {
                        let key = k.as_str().map_or_else(|| format!("{k:?}"), str::to_string);
                        noisy_yaml(v, &format!("{at}.{key}"), out);
                    }
                },
                yaml_serde::Value::Tagged(tagged) => noisy_yaml(&tagged.value, at, out),
                _ => {},
            }
        }

        fn noisy_json(value: &serde_json::Value, at: &str, out: &mut Vec<String>) {
            match value {
                serde_json::Value::Number(n) if n.is_f64() => {
                    let v = n.as_f64().unwrap();
                    if to_15_digits(v).to_bits() != v.to_bits() {
                        out.push(format!("{at} = {v}"));
                    }
                },
                serde_json::Value::Array(items) => {
                    for (i, item) in items.iter().enumerate() {
                        noisy_json(item, &format!("{at}[{i}]"), out);
                    }
                },
                serde_json::Value::Object(map) => {
                    for (k, v) in map {
                        noisy_json(v, &format!("{at}.{k}"), out);
                    }
                },
                _ => {},
            }
        }

        #[test]
        fn noise_is_found_wherever_a_number_sits_in_a_document() {
            let text = "a: 0.30000000000000004\nb: [0.5, 0.30000000000000004]\nc: !t 0.30000000000000004\n1: 0.30000000000000004\nd: ok\n";
            let value: yaml_serde::Value = yaml_serde::from_str(text).unwrap();
            let mut out = Vec::new();
            noisy_yaml(&value, "doc", &mut out);
            assert_eq!(
                out,
                [
                    "doc.a = 0.30000000000000004",
                    "doc.b[1] = 0.30000000000000004",
                    "doc.c = 0.30000000000000004",
                    "doc.Number(1) = 0.30000000000000004",
                ]
            );
        }

        #[test]
        fn noise_is_found_wherever_a_number_sits_in_a_result() {
            let json: serde_json::Value = serde_json::from_str(
                r#"{"a": 0.30000000000000004, "b": [0.5, 0.30000000000000004], "c": "x", "d": 3}"#,
            )
            .unwrap();
            let mut out = Vec::new();
            noisy_json(&json, "result", &mut out);
            assert_eq!(
                out,
                [
                    "result.a = 0.30000000000000004",
                    "result.b[1] = 0.30000000000000004",
                ]
            );
        }

        fn noisy_file(path: &Path) -> Vec<String> {
            let text = std::fs::read_to_string(path).unwrap();
            let mut out = Vec::new();
            let documents = text
                .split("\n---")
                .filter_map(|document| yaml_serde::from_str::<yaml_serde::Value>(document).ok());
            for (i, value) in documents.enumerate() {
                noisy_yaml(&value, &format!("{}#{i}", path.display()), &mut out);
            }
            out
        }

        #[test]
        fn no_value_stored_in_the_examples_has_more_than_15_digits() {
            let files = yaml_files(Path::new("examples"));
            assert!(files.len() > 20, "{files:?}");
            let noisy: Vec<String> = files.iter().flat_map(|f| noisy_file(f)).collect();
            assert!(noisy.is_empty(), "noise in the examples: {noisy:#?}");
        }

        #[test]
        fn calculating_any_example_stores_and_returns_no_noise() {
            let dir = tempfile::tempdir().unwrap();
            copy_dir(Path::new("examples"), dir.path());
            let mut calculated = 0;
            for file in yaml_files(dir.path()) {
                // Files of other commands (simulate, decision trees, ...) do not calculate
                let Ok(result) = calculate_core(&file, false, None) else {
                    continue;
                };
                calculated += 1;
                let mut noisy = noisy_file(&file);
                let json = serde_json::to_value(&result).unwrap();
                noisy_json(&json, &format!("{} (result)", file.display()), &mut noisy);
                assert!(noisy.is_empty(), "{noisy:#?}");
            }
            assert!(calculated >= 10, "only {calculated} examples calculated");
        }

        #[test]
        fn a_noisy_sum_is_stored_as_written_and_the_engine_keeps_every_digit() {
            // 14.11 + 404.22 is 418.33000000000004 in binary floating point
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("m.yaml");
            std::fs::write(
                &path,
                r#"_forge_version: "5.1.0"
prices:
  a: 14.11
  b: 404.22
  total:
    formula: "=a + b"
  # The noise itself, which the engine keeps: about 5.7e-14, not 0. In
  # parentheses, as in Excel, where the last - of a formula that nearly
  # cancels is 0 (ADR-066): bare, the residual is 0 in both
  residual:
    formula: "=((a + b) - 418.33)"
  bare:
    formula: "=(a + b) - 418.33"
"#,
            )
            .unwrap();
            let result = calculate_core(&path, false, None).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.contains("    value: 418.33\n"), "{text}");
            assert_eq!(result.scalars["prices.total"], Some(418.33));
            let residual = result.scalars["prices.residual"].unwrap();
            assert!(residual > 5e-14 && residual < 6e-14, "{residual}");
            assert!(text.contains("    value: 5.6843418860808e-14\n"), "{text}");
            assert_eq!(result.scalars["prices.bare"], Some(0.0));
        }
    }
}
