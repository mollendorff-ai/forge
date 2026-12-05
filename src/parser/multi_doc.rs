//! Multi-document YAML parsing for Forge models (v4.4.2)
//!
//! Handles parsing of YAML files with multiple documents (--- separators).

use crate::error::{ForgeError, ForgeResult};
use crate::types::ParsedModel;
use std::collections::HashSet;
use std::path::Path;
use yaml_serde::{Mapping, Value};

use super::includes::{resolve_includes_from, FileSource, IncludeSource};
use super::model::{parse_v1_model, ANALYSES};

/// Whether a line is a document separator: `---` at the start of the line,
/// alone or followed by a space or tab (and anything after it). An indented
/// `---` is text inside a block scalar, not a separator.
#[must_use]
pub fn is_document_separator(line: &str) -> bool {
    line.strip_prefix("---")
        .is_some_and(|rest| rest.trim().is_empty() || rest.starts_with([' ', '\t']))
}

/// Detect if content is a multi-document YAML file
/// A multi-document file has at least two document separators (---) on their own lines
#[must_use]
pub fn detect_multi_document(content: &str) -> bool {
    let mut separator_count = 0;
    for line in content.lines() {
        if is_document_separator(line) {
            separator_count += 1;
            if separator_count >= 2 {
                return true;
            }
        }
    }
    false
}

/// Parse a single YAML document
///
/// # Errors
///
/// Returns an error if the YAML content is invalid or fails schema validation.
pub fn parse_single_document_yaml(content: &str, path: &Path) -> ForgeResult<ParsedModel> {
    parse_single_document_from(&FileSource, content, path)
}

/// [`parse_single_document_yaml`], with included files read from `source`.
pub(super) fn parse_single_document_from(
    source: &dyn IncludeSource,
    content: &str,
    path: &Path,
) -> ForgeResult<ParsedModel> {
    // Strip leading document marker if present
    let blank = content.len() - content.trim_start().len();
    let content = &content[content[..blank].rfind('\n').map_or(0, |at| at + 1)..];
    let first = content.lines().next().unwrap_or_default();
    let content = if is_document_separator(first) {
        content[first.len()..].trim_start()
    } else {
        content
    };

    let yaml: Value = super::read_yaml(content)?;

    let mut model = parse_v1_model(&yaml)?;

    // Resolve includes if any (v4.0)
    if !model.includes.is_empty() {
        resolve_includes_from(source, &mut model, path, &mut HashSet::new())?;
    }

    Ok(model)
}

/// Parse a multi-document YAML file (ADR-052).
///
/// The documents are one model laid out in parts: their tables, scalars and
/// scenarios share one namespace, so a formula in one document refers to a
/// table or scalar in another exactly as it would in a single file
/// (`=SUM(sales.amount)`). A name defined in two documents is an error that
/// names both. `_name` labels a document (it is not part of any name);
/// documents without one are labelled `doc1`, `doc2`, ...
///
/// # Errors
///
/// Returns an error if any document is invalid YAML or fails schema
/// validation, or if two documents define the same table, scalar or scenario.
pub fn parse_multi_document_yaml(content: &str, path: &Path) -> ForgeResult<ParsedModel> {
    parse_multi_document_from(&FileSource, content, path)
}

/// [`parse_multi_document_yaml`], with included files read from `source`.
pub(super) fn parse_multi_document_from(
    source: &dyn IncludeSource,
    content: &str,
    path: &Path,
) -> ForgeResult<ParsedModel> {
    let mut merged_model = ParsedModel::new();
    // Which document defined each name, and the network, for the collision
    // message
    let mut defined_in: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    let mut network_in: Option<String> = None;
    let mut decision_in: Option<String> = None;
    let mut analysis_in: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    let mut doc_index = 0;

    for doc_content in split_yaml_documents(content) {
        let doc_content = doc_content.trim();
        if !has_content(doc_content) {
            continue;
        }
        doc_index += 1;

        let yaml: Value = super::read_yaml(doc_content)
            .map_err(|e| ForgeError::Parse(format!("Failed to parse document {doc_index}: {e}")))?;
        let doc_model = parse_v1_model(&yaml)?;
        let doc_name = if let Some(Value::String(name)) = yaml.get("_name") {
            name.clone()
        } else {
            format!("doc{doc_index}")
        };

        let mut claim = |kind: &str, name: &str| -> ForgeResult<()> {
            let key = format!("{kind}:{name}");
            if let Some(first) = defined_in.get(&key) {
                return Err(ForgeError::Validation(format!(
                    "{kind} '{name}' is defined in document '{first}' and again in '{doc_name}'. \
                     The documents of a file share one set of names; rename one, or put the \
                     two in separate files (and compare them with forge variance)"
                )));
            }
            defined_in.insert(key, doc_name.clone());
            Ok(())
        };

        for (table_name, table) in doc_model.tables {
            claim("Table", &table_name)?;
            merged_model.tables.insert(table_name, table);
        }
        for (scalar_name, scalar) in doc_model.scalars {
            claim("Scalar", &scalar_name)?;
            merged_model.scalars.insert(scalar_name, scalar);
        }
        for (scenario_name, scenario) in doc_model.scenarios {
            claim("Scenario", &scenario_name)?;
            merged_model.scenarios.insert(scenario_name, scenario);
        }
        for (game_name, game) in doc_model.games {
            claim("Game", &game_name)?;
            merged_model.games.insert(game_name, game);
        }
        if let Some(network) = doc_model.network {
            if let Some(first) = &network_in {
                return Err(ForgeError::Validation(format!(
                    "A file has one Bayesian network, and documents '{first}' and '{doc_name}' \
                     each have one. Put one of them in a file of its own"
                )));
            }
            network_in = Some(doc_name.clone());
            merged_model.network = Some(network);
        }
        for expected in doc_model.expect {
            claim("Expected value", &expected.name)?;
            merged_model.expect.push(expected);
        }
        if let Some(decision) = doc_model.decision {
            if let Some(first) = &decision_in {
                return Err(ForgeError::Validation(format!(
                    "A file has one decision, and documents '{first}' and '{doc_name}' each \
                     have one. Put one of them in a file of its own"
                )));
            }
            decision_in = Some(doc_name.clone());
            merged_model.decision = Some(decision);
        }
        for analysis in doc_model.analyses {
            if let Some(first) = analysis_in.insert(analysis.clone(), doc_name.clone()) {
                return Err(ForgeError::Validation(one_section(
                    &analysis, &first, &doc_name,
                )));
            }
            merged_model.analyses.push(analysis);
        }
        merged_model.includes.extend(doc_model.includes);
        merged_model.documents.push(doc_name);
    }
    check_merged_names(&merged_model)?;

    if !merged_model.includes.is_empty() {
        resolve_includes_from(source, &mut merged_model, path, &mut HashSet::new())?;
    }

    Ok(merged_model)
}

/// Whether a document holds more than comments and blank lines: one that
/// does not is skipped and not counted
#[must_use]
pub fn has_content(doc: &str) -> bool {
    doc.lines()
        .any(|line| !line.trim().starts_with('#') && !line.trim().is_empty())
}

/// The message for an analysis section that two documents each have
fn one_section(section: &str, first: &str, again: &str) -> String {
    format!(
        "A file has one `{section}:` section, and documents '{first}' and '{again}' each have \
         one. Put one of them in a file of its own"
    )
}

/// The top-level sections of a model's text, as one YAML mapping.
///
/// A command that reads its own section (`monte_carlo:`, `tornado:`,
/// `scenarios:` and the others) reads it from here, so that it finds it in
/// whichever document of a multi-document file has it (ADR-052). The
/// documents' sections are put together as their names are: a group or
/// `scenarios:` in several documents is one, with the members of each. A
/// single document is read as it is.
///
/// # Errors
///
/// Returns the YAML error of a document that is not YAML (or has a merge
/// key), or an error naming both documents when two have the same analysis
/// section.
pub fn read_sections(text: &str) -> Result<Value, yaml_serde::Error> {
    use serde::de::Error as _;
    if !detect_multi_document(text) {
        return super::read_yaml(text);
    }
    let mut merged = Mapping::new();
    let mut section_in: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    let mut doc_index = 0;
    for doc in split_yaml_documents(text) {
        // Counted as the model's parse counts them, so that both name a
        // document alike
        if !has_content(&doc) {
            continue;
        }
        doc_index += 1;
        let Value::Mapping(map) = super::read_yaml(&doc)? else {
            continue;
        };
        let doc_name = match map.get("_name") {
            Some(Value::String(name)) => name.clone(),
            _ => format!("doc{doc_index}"),
        };
        for (key, value) in map {
            let name = key.as_str().unwrap_or_default();
            if ANALYSES.contains(&name) {
                if let Some(first) = section_in.insert(name.to_string(), doc_name.clone()) {
                    return Err(yaml_serde::Error::custom(one_section(
                        name, &first, &doc_name,
                    )));
                }
            }
            match (merged.get_mut(&key), value) {
                (Some(Value::Mapping(into)), Value::Mapping(more)) => {
                    for (inner, item) in more {
                        if !into.contains_key(&inner) {
                            into.insert(inner, item);
                        }
                    }
                },
                // `_forge_version` and the others each document repeats
                (Some(_), _) => {},
                (None, value) => {
                    merged.insert(key, value);
                },
            }
        }
    }
    Ok(Value::Mapping(merged))
}

/// The names of the documents put together: a game in one document and a
/// group of the same name in another, a table and a group of scalars of one
/// name (which would read `name.x` two ways), and a document's label in a
/// formula are each refused.
fn check_merged_names(model: &ParsedModel) -> ForgeResult<()> {
    super::model::check_game_names(model)?;
    for table in model.tables.keys() {
        let prefix = format!("{table}.");
        if let Some(scalar) = model.scalars.keys().find(|s| s.starts_with(&prefix)) {
            return Err(ForgeError::Validation(format!(
                "'{table}' is both a table and the group of scalar '{scalar}'; rename one"
            )));
        }
    }
    check_document_labels_in_formulas(model)
}

/// Before ADR-052 names were stored as `document.name`. A formula written that
/// way (`=SUM(data.sales.amount)` for document `data`) gets a clear message.
fn check_document_labels_in_formulas(model: &ParsedModel) -> ForgeResult<()> {
    let is_group = |name: &str| {
        model.tables.contains_key(name)
            || model.scalars.contains_key(name)
            || model
                .scalars
                .keys()
                .any(|s| s.starts_with(&format!("{name}.")))
    };
    let formulas = model
        .scalars
        .iter()
        .filter_map(|(n, v)| v.formula.as_deref().map(|f| (n.clone(), f)))
        .chain(model.tables.iter().flat_map(|(t, table)| {
            table
                .row_formulas
                .iter()
                .map(move |(c, f)| (format!("{t}.{c}"), f.as_str()))
        }));
    for (owner, formula) in formulas {
        for word in formula.split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.'))) {
            let Some((first, rest)) = word.split_once('.') else {
                continue;
            };
            if !rest.is_empty() && model.documents.iter().any(|d| d == first) && !is_group(first) {
                return Err(ForgeError::Validation(format!(
                    "{owner}: '{word}' starts with the document label '{first}'. The documents \
                     of a file share one set of names, so write '{rest}'"
                )));
            }
        }
    }
    Ok(())
}

/// Split YAML content into separate documents by "---" separator lines
#[must_use]
pub fn split_yaml_documents(content: &str) -> Vec<String> {
    let mut documents = Vec::new();
    let mut current_doc = String::new();
    let mut in_document = false;

    for line in content.lines() {
        if is_document_separator(line) {
            if in_document && !current_doc.trim().is_empty() {
                documents.push(std::mem::take(&mut current_doc));
            }
            in_document = true;
            current_doc.clear();
        } else {
            // Add line to current document
            if !current_doc.is_empty() {
                current_doc.push('\n');
            }
            current_doc.push_str(line);
        }
    }

    // Don't forget the last document
    if !current_doc.trim().is_empty() {
        documents.push(current_doc);
    }

    documents
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_detect_multi_document_true() {
        let content = "---\nfirst: 1\n---\nsecond: 2\n";
        assert!(detect_multi_document(content));
    }

    #[test]
    fn test_detect_multi_document_false_single_separator() {
        let content = "---\nfirst: 1\n";
        assert!(!detect_multi_document(content));
    }

    #[test]
    fn test_detect_multi_document_false_no_separator() {
        let content = "first: 1\nsecond: 2\n";
        assert!(!detect_multi_document(content));
    }

    #[test]
    fn test_detect_multi_document_with_trailing_content() {
        let content = "--- first doc\nfirst: 1\n--- second\nsecond: 2\n";
        assert!(detect_multi_document(content));
    }

    #[test]
    fn only_a_separator_at_the_start_of_a_line_separates_documents() {
        for line in ["---", "--- ", "---\t", "--- # c", "--- a: 1", "---\r"] {
            assert!(is_document_separator(line), "{line:?}");
        }
        for line in ["  ---", "\t---", "----", "---a", "-- -", "a: ---", ""] {
            assert!(!is_document_separator(line), "{line:?}");
        }
        let text = "---\n_forge_version: \"5.7.0\"\ninputs:\n  a:\n    value: 1\n    notes: |\n      one\n      ---\n      two\n---\n_forge_version: \"5.7.0\"\nb: 2\n";
        assert!(detect_multi_document(text));
        let docs = split_yaml_documents(text);
        assert_eq!(docs.len(), 2);
        assert!(docs[0].contains("      ---\n      two"), "{docs:?}");
        let parsed = parse_multi_document_yaml(text, Path::new("m.yaml")).unwrap();
        assert!(parsed.scalars.contains_key("inputs.a") && parsed.scalars.contains_key("b"));
        assert!(!detect_multi_document("a: 1\nnotes: |\n  ---\n  ---\n"));
    }

    #[test]
    fn a_single_document_may_start_with_a_marker_only_at_the_start_of_a_line() {
        let model = "_forge_version: \"5.7.0\"\nx: 1\n";
        for text in [
            format!("---\n{model}"),
            format!("\n  \n--- # c\n{model}"),
            model.to_string(),
        ] {
            let parsed = parse_single_document_yaml(&text, Path::new("m.yaml")).unwrap();
            assert!(parsed.scalars.contains_key("x"), "{text:?}");
        }
        let indented = format!("  ---\n{model}");
        assert!(parse_single_document_yaml(&indented, Path::new("m.yaml")).is_err());
    }

    #[test]
    fn test_split_yaml_documents() {
        let content = "---\nfirst: 1\n---\nsecond: 2\n";
        let docs = split_yaml_documents(content);
        assert_eq!(docs.len(), 2);
        assert!(docs[0].contains("first: 1"));
        assert!(docs[1].contains("second: 2"));
    }

    #[test]
    fn test_split_yaml_documents_empty() {
        let content = "";
        let docs = split_yaml_documents(content);
        assert_eq!(docs.len(), 0);
    }

    #[test]
    fn test_split_yaml_documents_single() {
        let content = "---\nfirst: 1\n";
        let docs = split_yaml_documents(content);
        assert_eq!(docs.len(), 1);
    }

    #[test]
    fn test_parse_multi_doc_with_names() {
        let yaml_content = r#"---
_forge_version: "5.0.0"
_name: "revenue"
data:
  values: [100, 200, 300]
---
_forge_version: "5.0.0"
_name: "costs"
expenses:
  amounts: [50, 100, 150]
"#;

        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(yaml_content.as_bytes()).unwrap();

        let content = std::fs::read_to_string(temp_file.path()).unwrap();
        let result = parse_multi_document_yaml(&content, temp_file.path()).unwrap();

        assert!(result.tables.contains_key("data"));
        assert!(result.tables.contains_key("expenses"));
        assert_eq!(result.documents.len(), 2);
        assert!(result.documents.contains(&"revenue".to_string()));
        assert!(result.documents.contains(&"costs".to_string()));
    }

    /// A file's analysis sections, over all its documents (ADR-077), each
    /// in one document: two of one are refused, as two networks are
    #[test]
    fn the_analysis_sections_of_every_document_are_noted_once() {
        let content = "---\n_forge_version: \"5.1.0\"\nprice: 16\nbootstrap:\n  data: [1, 2, 3]\n---\n_forge_version: \"5.1.0\"\nunits: 3\nmonte_carlo:\n  iterations: 100\n";
        let model = parse_multi_document_yaml(content, Path::new("m.yaml")).unwrap();
        assert_eq!(model.analyses, ["bootstrap", "monte_carlo"]);
        assert_eq!(model.documents.len(), 2);
        let twice = format!("{content}bootstrap:\n  data: [4, 5, 6]\n");
        let err = parse_multi_document_yaml(&twice, Path::new("m.yaml"))
            .unwrap_err()
            .to_string();
        assert_eq!(
            err,
            "Validation error: A file has one `bootstrap:` section, and documents 'doc1' and \
             'doc2' each have one. Put one of them in a file of its own"
        );
    }

    /// A file has one network, in any of its documents (ADR-074)
    #[test]
    fn a_file_has_one_network() {
        let net = "bayesian_network:\n  nodes:\n    a: {states: [x, y], prior: [=p, =1 - p]}\n";
        let doc = |name: &str, extra: &str| {
            format!("---\n_forge_version: \"5.6.0\"\n_name: {name}\n{extra}")
        };
        let one = format!("{}{}", doc("inputs", "p: 0.25\n"), doc("network", net));
        let model = parse_multi_document_yaml(&one, Path::new("m.yaml")).unwrap();
        assert_eq!(
            model.network.unwrap().formulas(),
            ["=p", "=1 - p"],
            "the network reads a scalar of another document"
        );
        let two = format!("{}{}", doc("one", net), doc("two", net));
        let err = parse_multi_document_yaml(&two, Path::new("m.yaml"))
            .unwrap_err()
            .to_string();
        assert!(
            err.contains(
                "A file has one Bayesian network, and documents 'one' and 'two' each have one. \
                 Put one of them in a file of its own"
            ),
            "{err}"
        );
    }

    #[test]
    fn test_parse_multi_doc_auto_names() {
        let yaml_content = r#"---
_forge_version: "5.0.0"
data1:
  values: [1, 2, 3]
---
_forge_version: "5.0.0"
data2:
  values: [4, 5, 6]
"#;

        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(yaml_content.as_bytes()).unwrap();

        let content = std::fs::read_to_string(temp_file.path()).unwrap();
        let result = parse_multi_document_yaml(&content, temp_file.path()).unwrap();

        assert!(result.tables.contains_key("data1"));
        assert!(result.tables.contains_key("data2"));
        assert_eq!(result.documents, ["doc1", "doc2"]);
    }

    #[test]
    fn test_parse_multi_doc_with_scalars() {
        let yaml_content = r#"---
_forge_version: "5.0.0"
_name: "config"
rate:
  value: 0.05
  formula: null
---
_forge_version: "5.0.0"
_name: "data"
values:
  items: [1, 2, 3]
"#;

        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(yaml_content.as_bytes()).unwrap();

        let content = std::fs::read_to_string(temp_file.path()).unwrap();
        let result = parse_multi_document_yaml(&content, temp_file.path()).unwrap();

        assert!(result.scalars.contains_key("rate"));
        assert!(result.tables.contains_key("values"));
    }

    #[test]
    fn test_parse_multi_doc_skip_comments() {
        let yaml_content = r#"---
# This is a comment-only document
# No actual content
---
_forge_version: "5.0.0"
data:
  values: [1, 2, 3]
"#;

        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(yaml_content.as_bytes()).unwrap();

        let content = std::fs::read_to_string(temp_file.path()).unwrap();
        let result = parse_multi_document_yaml(&content, temp_file.path()).unwrap();
        assert!(!result.tables.is_empty());
    }

    #[test]
    fn test_parse_multi_doc_with_empty_doc() {
        let yaml_content = r#"---
_forge_version: "5.0.0"
data:
  values: [1, 2, 3]
---

---
_forge_version: "5.0.0"
data2:
  values: [4, 5, 6]
"#;

        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(yaml_content.as_bytes()).unwrap();

        let content = std::fs::read_to_string(temp_file.path()).unwrap();
        let result = parse_multi_document_yaml(&content, temp_file.path()).unwrap();
        assert_eq!(result.tables.len(), 2);
    }

    #[test]
    fn test_parse_multi_doc_invalid_yaml_error() {
        let yaml_content = r#"---
_forge_version: "5.0.0"
data:
  values: [1, 2, 3]
---
invalid: yaml: [[[
"#;

        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(yaml_content.as_bytes()).unwrap();

        let content = std::fs::read_to_string(temp_file.path()).unwrap();
        let result = parse_multi_document_yaml(&content, temp_file.path());
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Failed to parse document"));
    }

    #[test]
    fn test_parse_multi_doc_with_scenarios() {
        let yaml_content = r#"---
_name: doc1
_forge_version: "5.0.0"
budget:
  revenue: [1000, 2000]
scenarios:
  optimistic:
    growth: 1.2
---
_name: doc2
_forge_version: "5.0.0"
spending:
  costs: [500, 600]
scenarios:
  pessimistic:
    growth: 0.8
"#;

        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(yaml_content.as_bytes()).unwrap();

        let content = std::fs::read_to_string(temp_file.path()).unwrap();
        let result = parse_multi_document_yaml(&content, temp_file.path()).unwrap();
        assert!(result.scenarios.contains_key("optimistic"));
        assert!(result.scenarios.contains_key("pessimistic"));
    }

    #[test]
    fn test_multi_document_yaml_with_leading_separator() {
        let yaml_content = r#"---
_forge_version: "5.0.0"

sales:
  month: ["Jan", "Feb", "Mar"]
  revenue: [100, 200, 300]
"#;

        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(yaml_content.as_bytes()).unwrap();

        let content = std::fs::read_to_string(temp_file.path()).unwrap();
        // Single doc with leading separator should be parsed as single doc
        let result = parse_single_document_yaml(&content, temp_file.path()).unwrap();

        assert_eq!(result.tables.len(), 1);
        let sales = result.tables.get("sales").unwrap();
        assert_eq!(sales.row_count(), 3);
    }

    fn parse_str(text: &str) -> ForgeResult<ParsedModel> {
        let mut f = NamedTempFile::with_suffix(".yaml").unwrap();
        f.write_all(text.as_bytes()).unwrap();
        crate::parser::parse_model(f.path())
    }

    /// ADR-052: one namespace; a formula in one document uses another's names
    #[test]
    fn formulas_refer_across_documents() {
        let model = parse_str(
            "---\n_forge_version: \"5.1.0\"\n_name: data\nsales:\n  amount: [100, 200]\n  tax: \"=amount * 0.1\"\n---\n_forge_version: \"5.1.0\"\n_name: summary\ntotals:\n  tax:\n    formula: \"=SUM(sales.tax)\"\n  double:\n    formula: \"=totals.tax * 2\"\n",
        )
        .unwrap();
        assert_eq!(model.documents, ["data", "summary"]);
        let calc = crate::core::ArrayCalculator::new(model)
            .calculate_all()
            .unwrap();
        assert_eq!(calc.scalars["totals.tax"].value, Some(30.0));
        assert_eq!(calc.scalars["totals.double"].value, Some(60.0));
    }

    #[test]
    fn a_name_in_two_documents_is_an_error() {
        let err = parse_str(
            "---\n_forge_version: \"5.1.0\"\n_name: budget\nrevenue:\n  total: 100\n---\n_forge_version: \"5.1.0\"\n_name: actual\nrevenue:\n  total: 90\n",
        )
        .unwrap_err()
        .to_string();
        assert!(
            err.contains("'revenue.total' is defined in document 'budget' and again in 'actual'"),
            "{err}"
        );
    }

    #[test]
    fn a_document_label_in_a_formula_is_explained() {
        let err = parse_str(
            "---\n_forge_version: \"5.1.0\"\n_name: data\nsales:\n  amount: [1, 2]\n---\n_forge_version: \"5.1.0\"\n_name: summary\nt:\n  s:\n    formula: \"=SUM(data.sales.amount)\"\n",
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("so write 'sales.amount'"), "{err}");
    }

    #[test]
    fn documents_that_cannot_share_their_names_are_refused() {
        let head = "_forge_version: \"5.1.0\"\n";
        let refused = |a: &str, b: &str| {
            let text = format!("---\n{head}{a}---\n{head}{b}");
            parse_multi_document_yaml(&text, Path::new("m.yaml"))
                .unwrap_err()
                .to_string()
        };
        let again = |kind: &str, name: &str| {
            format!(
                "Validation error: {kind} '{name}' is defined in document 'doc1' and again in 'doc2'. The documents of a file share one set of names; rename one, or put the two in separate files (and compare them with forge variance)"
            )
        };
        assert_eq!(
            refused("t:\n  x: [1]\n", "a: [\n"),
            "Parse error: Failed to parse document 2: did not find expected node content at line 3 column 1, while parsing a flow node"
        );
        assert_eq!(
            refused("t:\n  x: [1]\n", "1:\n  value: 5\n"),
            "Parse error: Table name must be a string"
        );
        assert_eq!(
            refused("t:\n  x: [1]\n", "t:\n  y: [2]\n"),
            again("Table", "t")
        );
        let scenario = |n: &str| {
            format!("{n}: 1\nscenarios:\n  s:\n    probability: 1\n    scalars: {{{n}: 2}}\n")
        };
        assert_eq!(
            refused(&scenario("n"), &scenario("m")),
            again("Scenario", "s")
        );
        assert_eq!(
            refused("t:\n  x: [1]\n", "t:\n  a: {value: 1}\n"),
            "Validation error: 't' is both a table and the group of scalar 't.a'; rename one"
        );
    }

    /// A file in two documents keeps the `expect:` of each, so `forge
    /// validate` fails it as it fails the same model in one document
    #[test]
    fn every_documents_expectations_are_kept_and_checked() {
        let head = "---\n_forge_version: \"5.7.0\"\n";
        let text = |expected: &str| {
            format!(
                "{head}_name: inputs\nbase:\n  value: 100\nexpect:\n  base: 100\n\
                 {head}_name: outputs\nout:\n  total:\n    value: 200\n    formula: \"=base * 2\"\n\
                 expect:\n  out.total: {expected}\n"
            )
        };
        let model = parse_str(&text("200")).unwrap();
        let names: Vec<&str> = model.expect.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["base", "out.total"]);
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("m.yaml");
        std::fs::write(&file, text("200")).unwrap();
        let met = crate::cli::commands::validate_core(&file).unwrap();
        assert!(met.passed && met.expectations_checked == 2, "{met:?}");
        std::fs::write(&file, text("500")).unwrap();
        let unmet = crate::cli::commands::validate_core(&file).unwrap();
        assert!(!unmet.passed && !unmet.expectations_met, "{unmet:?}");
        let twice = format!("{}{head}_name: again\nexpect:\n  base: 100\n", text("200"));
        let err = parse_multi_document_yaml(&twice, Path::new("m.yaml"))
            .unwrap_err()
            .to_string();
        assert!(
            err.contains(
                "Expected value 'base' is defined in document 'inputs' and again in 'again'"
            ),
            "{err}"
        );
    }

    /// A file has one decision, in any of its documents (ADR-083)
    #[test]
    fn a_file_has_one_decision() {
        let decision = "monte_carlo:\n  iterations: 100\ndecision:\n  maximize: profit\n  \
                        options:\n    low: {scalars: {price: 1}}\n    high: {scalars: {price: 2}}\n";
        let doc = |name: &str, extra: &str| {
            format!("---\n_forge_version: \"5.7.0\"\n_name: {name}\n{extra}")
        };
        let one = format!(
            "{}{}",
            doc(
                "inputs",
                "price: 1\nprofit:\n  value: 1\n  formula: \"=price\"\n"
            ),
            doc("choice", decision)
        );
        let model = parse_multi_document_yaml(&one, Path::new("m.yaml")).unwrap();
        assert_eq!(
            model.decision.map(|d| d.objective),
            Some("profit".to_string())
        );
        let two = format!("{}{}", doc("one", decision), doc("two", decision));
        let err = parse_multi_document_yaml(&two, Path::new("m.yaml"))
            .unwrap_err()
            .to_string();
        assert!(
            err.contains(
                "A file has one decision, and documents 'one' and 'two' each have one. \
                 Put one of them in a file of its own"
            ),
            "{err}"
        );
    }

    /// The sections a command reads for itself are read from every
    /// document, put together as the model's names are
    #[test]
    fn the_documents_sections_are_read_as_one() {
        let text = "---\n_forge_version: \"5.1.0\"\n_name: a\ng:\n  x: 1\nscenarios:\n  s: {probability: 1, scalars: {g.x: 2}}\n\
                    ---\n# only a comment\n\
                    ---\n_forge_version: \"5.1.0\"\ng:\n  y: 2\nscenarios:\n  s: {probability: 0.5}\n  t: {probability: 0.5}\nmonte_carlo:\n  iterations: 10\n";
        let read = read_sections(text).unwrap();
        let keys = |v: &Value| -> Vec<String> {
            v.as_mapping()
                .map(|m| {
                    m.keys()
                        .filter_map(|k| k.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default()
        };
        assert_eq!(
            keys(&read),
            ["_forge_version", "_name", "g", "scenarios", "monte_carlo"]
        );
        assert_eq!(keys(&read["g"]), ["x", "y"]);
        assert_eq!(keys(&read["scenarios"]), ["s", "t"]);
        assert_eq!(read["scenarios"]["s"]["probability"], Value::from(1));
        // One document is read as it is
        let one = "_forge_version: \"5.1.0\"\ng:\n  x: 1\n";
        assert_eq!(
            read_sections(one).unwrap(),
            super::super::read_yaml(one).unwrap()
        );
        // A document that is not YAML, and a section in two documents
        let message = |text: &str| read_sections(text).map(|_| ()).unwrap_err().to_string();
        assert!(message("---\na: 1\n---\nb: [1\n").contains("did not find expected"));
        // A document that is not a mapping is counted, as the model's parse
        // counts it
        assert_eq!(
            message(
                "---\n~\n---\nmonte_carlo: {iterations: 1}\n---\nmonte_carlo: {iterations: 2}\n"
            ),
            "A file has one `monte_carlo:` section, and documents 'doc2' and 'doc3' each have \
             one. Put one of them in a file of its own"
        );
        assert_eq!(
            message(&format!(
                "{text}---\n_name: again\nmonte_carlo:\n  iterations: 5\n"
            )),
            "A file has one `monte_carlo:` section, and documents 'doc2' and 'again' each have \
             one. Put one of them in a file of its own"
        );
    }

    /// `forge simulate`, `forge scenarios` and `forge bootstrap` read a file
    /// of several documents, each its section from the document that has it
    #[test]
    fn the_analysis_commands_read_a_file_of_several_documents() {
        use crate::cli::commands::{
            bootstrap_core, scenarios_core, simulate_core, SimulateOptions,
        };
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("m.yaml");
        std::fs::write(
            &file,
            "---\n_forge_version: \"5.7.0\"\n_name: inputs\nprice: 1\nprofit:\n  value: 1\n  formula: \"=price\"\n\
             scenarios:\n  dear: {probability: 1, scalars: {price: 3}}\n\
             ---\n_forge_version: \"5.7.0\"\n_name: choice\nmonte_carlo:\n  iterations: 100\n\
             decision:\n  maximize: profit\n  options:\n    low: {scalars: {price: 1}}\n    high: {scalars: {price: 2}}\n\
             bootstrap:\n  data: [1, 2, 3, 4]\n  iterations: 100\n  seed: 1\n",
        )
        .unwrap();
        let options = SimulateOptions {
            decision: true,
            ..SimulateOptions::default()
        };
        let simulated = simulate_core(&file, options).map(|r| r.decision.map(|d| d.best));
        assert_eq!(simulated.unwrap_or_default(), Some("high".to_string()));
        let scenarios = scenarios_core(&file, None, false).map(|r| r.scenarios.len());
        assert_eq!(scenarios.unwrap_or_default(), 1);
        let bootstrap = bootstrap_core(&file, None, None, None).map(|r| r.original_estimate);
        assert_eq!(bootstrap.unwrap_or_default().to_bits(), 2.5_f64.to_bits());
    }
}
