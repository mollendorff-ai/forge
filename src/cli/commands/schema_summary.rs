//! A short view of a model format, made from its JSON Schema.
//!
//! `forge schema --summary` lists each top-level section of the schema, its
//! keys (a `*` marks one that is required) and one line on it, then says how
//! a formula is written in the two places it goes. It reads the schema, so a
//! section added to a format shows up with no change here.

use serde_json::Value;

/// How a formula is written, which the schema cannot say in one place: a
/// group of scalars and a table read it differently (ADR-051).
const FORMULAS: &str = "\
Any other top-level name is an input (a number or a date), a group of scalars or a table.
A formula is written two ways:
  in a group of scalars: {formula: \"=price * quantity\"}, or {value: 16} for an input; a bare \"=price * quantity\" is refused
  in a table, whose columns are lists of the same length: profit: \"=revenue - cost\" (one string, applied to each row)";

/// The longest line a description gets, in characters.
const LONGEST: usize = 100;

/// The first sentence of a description, cut at a word when it is long.
fn first_sentence(description: &str) -> String {
    let first = description
        .split_once(". ")
        .map_or(description, |(first, _)| first)
        .trim_end_matches('.');
    if first.chars().count() <= LONGEST {
        return first.to_string();
    }
    let cut: String = first.chars().take(LONGEST).collect();
    let words = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head);
    format!("{words}...")
}

/// What `node` points at: its `$ref`, the first `$ref` of its `anyOf` or of
/// its `then` (a scalar is a number or a mapping), or itself.
fn target<'a>(schema: &'a Value, node: &'a Value) -> &'a Value {
    let reference = node["$ref"]
        .as_str()
        .or_else(|| node["anyOf"][0]["$ref"].as_str())
        .or_else(|| node["then"]["$ref"].as_str())
        .and_then(|r| r.strip_prefix("#/definitions/"));
    reference.map_or(node, |name| &schema["definitions"][name])
}

/// The keys of an object schema, each followed by `*` when it is required.
fn keys(node: &Value) -> Option<String> {
    let properties = node["properties"].as_object()?;
    let required = node["required"].as_array();
    let names: Vec<String> = properties
        .keys()
        .map(|key| {
            let needed = required.is_some_and(|r| r.iter().any(|n| n == key.as_str()));
            format!("{key}{}", if needed { "*" } else { "" })
        })
        .collect();
    Some(names.join(", "))
}

/// What a section holds: its own keys, or those of each entry or item.
fn shape(schema: &Value, node: &Value) -> String {
    let node = target(schema, node);
    if let Some(own) = keys(node) {
        return format!("keys: {own}");
    }
    for (field, word) in [
        ("additionalProperties", "each entry"),
        ("items", "each item"),
    ] {
        if node[field].is_object() {
            let inner = keys(target(schema, target(schema, &node[field])));
            return inner.map_or_else(
                || word.to_string(),
                |names| format!("{word} has keys: {names}"),
            );
        }
    }
    String::new()
}

/// The summary of a format's JSON Schema.
#[must_use]
pub fn summarize(schema: &Value) -> String {
    let version = schema["properties"]["_forge_version"]["enum"][0]
        .as_str()
        .unwrap_or_default();
    let mut lines = vec![format!(
        "Model format {version}: its top-level sections, with * on a required key"
    )];
    for (name, node) in schema["properties"].as_object().into_iter().flatten() {
        let description = node["description"].as_str().unwrap_or_default();
        lines.push(String::new());
        lines.push(format!("{name}: {}", first_sentence(description)));
        let shape = shape(schema, node);
        if !shape.is_empty() {
            lines.push(format!("  {shape}"));
        }
    }
    if schema["definitions"]["Table"].is_object() {
        lines.push(String::new());
        lines.push(FORMULAS.to_string());
    }
    lines.push(String::new());
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::commands::schema::{schema_core, schema_summary_core};
    use serde_json::json;

    const FORMATS: [&str; 9] = [
        "v1", "v5", "v5.1", "v5.2", "v5.3", "v5.4", "v5.5", "v5.6", "v5.7",
    ];

    fn schema_of(version: &str) -> Value {
        serde_json::from_str(&schema_core(Some(version)).unwrap_or_default()).unwrap_or_default()
    }

    /// A section left out of the summary, in any format, fails here.
    #[test]
    fn every_top_level_section_of_every_format_is_named() {
        for version in FORMATS {
            let schema = schema_of(version);
            let summary = summarize(&schema);
            let sections = schema["properties"].as_object().map(serde_json::Map::len);
            assert!(sections.is_some_and(|n| n >= 2), "{version}");
            for name in schema["properties"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(k, _)| k)
            {
                assert!(
                    summary.contains(&format!("\n{name}: ")),
                    "{version}: no section {name}\n{summary}"
                );
            }
        }
    }

    #[test]
    fn the_summary_of_the_newest_format_is_short_and_says_what_each_section_takes() {
        let summary = schema_summary_core(None).unwrap_or_default();
        assert!(summary.len() < 4096, "{} bytes\n{summary}", summary.len());
        assert_eq!(
            summary,
            schema_summary_core(Some("5.7.0")).unwrap_or_default()
        );
        assert!(summary.starts_with("Model format 5.7.0: "), "{summary}");
        for line in [
            "\n_forge_version: Model format version",
            "\n  keys: maximize, minimize, options*",
            "\n  keys: inputs*, output*, steps",
            "\n  each entry has keys: better, format, formula",
            "\n  each item has keys: as*, file*",
            "A formula is written two ways:",
        ] {
            assert!(summary.contains(line), "{line}\n{summary}");
        }
    }

    #[test]
    fn the_first_format_has_no_tables_and_so_no_formula_forms() {
        let summary = schema_summary_core(Some("v1")).unwrap_or_default();
        assert!(summary.starts_with("Model format 1.0.0: "), "{summary}");
        assert!(!summary.contains("A formula is written"), "{summary}");
        assert!(schema_summary_core(Some("v9")).is_err());
    }

    #[test]
    fn a_made_up_schema_shows_each_shape() {
        let schema = json!({
            "properties": {
                "a": {"description": "One. Two.", "additionalProperties": {"type": "number"}},
                "b": {"items": {"$ref": "#/definitions/B"}},
                "c": {"properties": {"x": {}, "y": {}}},
                "d": {"anyOf": [{"$ref": "#/definitions/B"}, {"type": "number"}]},
                "e": {}
            },
            "definitions": {"B": {"properties": {"p": {}}, "required": ["p"]}}
        });
        assert_eq!(
            summarize(&schema),
            "Model format : its top-level sections, with * on a required key\n\
             \n\
             a: One\n  each entry\n\
             \n\
             b: \n  each item has keys: p*\n\
             \n\
             c: \n  keys: x, y\n\
             \n\
             d: \n  keys: p*\n\
             \n\
             e: \n"
        );
        assert_eq!(first_sentence("Ends here."), "Ends here");
        let long = "word ".repeat(30);
        let cut = first_sentence(&long);
        assert!(cut.ends_with("word..."), "{cut}");
        assert!(cut.chars().count() <= LONGEST + 3, "{cut}");
        assert_eq!(
            first_sentence(&"x".repeat(LONGEST + 1)),
            format!("{}...", "x".repeat(LONGEST))
        );
    }

    /// The two forms the summary names are the ones the parser reads.
    #[test]
    fn the_formula_forms_it_says_calculate() {
        let files = std::collections::HashMap::new();
        let text = "_forge_version: 5.1.0\n\
                    g:\n  price: 16\n  quantity: 3\n  total: {formula: \"=price * quantity\"}\n\
                    t:\n  revenue: [10, 20]\n  cost: [4, 5]\n  profit: \"=revenue - cost\"\n";
        let parsed = crate::parser::parse_model_text("m.yaml", text, &files);
        assert!(parsed.is_ok_and(|m| m.scalars.contains_key("g.total")
            && m.tables
                .get("t")
                .is_some_and(|t| t.row_formulas.contains_key("profit"))));
        let dir = tempfile::tempdir();
        assert!(dir.is_ok());
        let dir = dir.map(tempfile::TempDir::keep).unwrap_or_default();
        let file = dir.join("bare.yaml");
        let written = std::fs::write(
            &file,
            "_forge_version: 5.1.0\ng:\n  price: 16\n  total: \"=price * 2\"\n",
        );
        assert!(written.is_ok());
        let refusal = crate::parser::parse_model(&file)
            .map(|_| ())
            .map_err(|e| e.to_string());
        assert!(
            refusal.is_err_and(|e| e.contains("is a formula in a group of scalars")),
            "a bare formula in a group of scalars is refused"
        );
    }
}
