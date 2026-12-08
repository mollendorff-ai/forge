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

/// The summary of a format's JSON Schema. Sections and keys are in
/// alphabetical order, as `serde_json` keeps them.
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
    // 1.0.0 has no tables, and 5.0.0 writes a scalar as value and formula
    // (null), which the short form of 5.1.0 replaced
    if schema["definitions"]["Table"].is_object() && version != "5.0.0" {
        let date = if schema["definitions"]["ScalarDate"].is_object() {
            " or a date"
        } else {
            ""
        };
        lines.push(String::new());
        lines.push(format!(
            "Any other top-level name is an input (a number{date}), a group of scalars or a table."
        ));
        lines.push(FORMULAS.to_string());
    }
    lines.push(String::new());
    lines.push(
        "One section's keys and theirs, described: forge schema --summary <section> (forge_schema with section)"
            .to_string(),
    );
    lines.push(String::new());
    lines.join("\n")
}

/// How deep a section's view goes: its keys, and two levels of keys below.
const DEEPEST: usize = 3;

/// What `node` names through its `$ref`, or itself.
fn resolved<'a>(schema: &'a Value, node: &'a Value) -> &'a Value {
    node["$ref"]
        .as_str()
        .and_then(|r| r.strip_prefix("#/definitions/"))
        .map_or(node, |name| &schema["definitions"][name])
}

/// A description in full, on one line, or the one its `$ref` names.
fn said(schema: &Value, node: &Value) -> String {
    node["description"]
        .as_str()
        .or_else(|| resolved(schema, node)["description"].as_str())
        .unwrap_or_default()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_end_matches('.')
        .to_string()
}

/// The names a value may take, when the schema lists them.
fn choices(node: &Value) -> Option<String> {
    let names: Vec<&str> = node["enum"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    Some(format!("one of {}", names.join(", ")))
}

/// The view of one node: the forms of an `anyOf` whose forms have keys, the
/// keys of an object (the required ones first, marked `*`), or what each
/// entry of a map holds. `depth` counts the levels of keys above it.
fn view(schema: &Value, node: &Value, indent: usize, depth: usize, lines: &mut Vec<String>) {
    // a definition that names itself through forms, entries or items would
    // otherwise be followed for ever: the indent grows on every step down
    if indent > 4 * DEEPEST + 8 {
        return;
    }
    let node = resolved(schema, node);
    let pad = " ".repeat(indent);
    if let Some(forms) = node["anyOf"].as_array() {
        if forms
            .iter()
            .any(|f| resolved(schema, f)["properties"].is_object())
        {
            for form in forms {
                let form = resolved(schema, form);
                let text = choices(form).unwrap_or_else(|| said(schema, form));
                let text = if text.is_empty() {
                    "or a mapping:".to_string()
                } else {
                    text
                };
                lines.push(format!("{pad}- {text}"));
                view(schema, form, indent + 2, depth, lines);
            }
        }
        return;
    }
    if let Some(properties) = node["properties"].as_object() {
        if depth >= DEEPEST {
            return;
        }
        let required = |key: &str| {
            node["required"]
                .as_array()
                .is_some_and(|r| r.iter().any(|n| n == key))
        };
        let (first, rest): (Vec<_>, Vec<_>) = properties.iter().partition(|(k, _)| required(k));
        for (key, value) in first.into_iter().chain(rest) {
            let star = if required(key) { "*" } else { "" };
            let text = [Some(said(schema, value)), choices(resolved(schema, value))]
                .into_iter()
                .flatten()
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join("; ");
            let colon = if text.is_empty() {
                String::new()
            } else {
                format!(": {text}")
            };
            lines.push(format!("{pad}{key}{star}{colon}"));
            view(schema, value, indent + 2, depth + 1, lines);
        }
        return;
    }
    for (field, word) in [
        ("additionalProperties", "each entry, by a name of your own:"),
        ("items", "each item:"),
    ] {
        let before = lines.len();
        if node[field].is_object() {
            view(schema, &node[field], indent + 2, depth, lines);
        }
        if lines.len() > before {
            lines.insert(before, format!("{pad}{word}"));
        }
    }
}

/// What a section's keys alone do not say: the forms a game takes, each
/// with the template that writes one.
const NOTES: [(&str, &str); 1] = [(
    "games",
    "Its forms, each a block to copy from forge templates <name> (forge_templates):
  two players: game_of_two; payoffs nested one level per player, a cell a list of payoffs
  many players alike: game_of_many; symmetric: true, one payoff for each strategy over <game>.others.<strategy>
  a tournament: tournament; an entry of its own beside the game, whose round: names it; that game
    is symmetric: true, with two strategies, the cooperative one first
  a population: dynamics; a symmetric game with dynamics:",
)];

/// One section of a format's schema, its keys and theirs, or `None` when
/// the format has no such section.
#[must_use]
pub fn summarize_section(schema: &Value, name: &str) -> Option<String> {
    let node = schema["properties"].get(name)?;
    let mut lines = vec![format!("{name}: {}", said(schema, node))];
    let more = said(schema, resolved(schema, node));
    if !more.is_empty() && more != lines[0][name.len() + 2..] {
        lines.push(format!("  {more}"));
    }
    view(schema, node, 2, 0, &mut lines);
    for (_, note) in NOTES.iter().filter(|(section, _)| *section == name) {
        lines.push(String::new());
        lines.push((*note).to_string());
    }
    lines.push(String::new());
    Some(lines.join("\n"))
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
        let summary = schema_summary_core(None, None).unwrap_or_default();
        assert!(summary.len() < 4096, "{} bytes\n{summary}", summary.len());
        assert_eq!(
            summary,
            schema_summary_core(Some("5.7.0"), None).unwrap_or_default()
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
    fn the_first_formats_have_no_formula_forms_and_a_date_needs_5_4() {
        for version in ["v1", "v5"] {
            let summary = schema_summary_core(Some(version), None).unwrap_or_default();
            assert!(!summary.contains("A formula is written"), "{summary}");
        }
        let v1 = schema_summary_core(Some("v1"), None).unwrap_or_default();
        assert!(v1.starts_with("Model format 1.0.0: "), "{v1}");
        for (version, date) in [
            ("v5.1", false),
            ("v5.3", false),
            ("v5.4", true),
            ("v5.7", true),
        ] {
            let summary = schema_summary_core(Some(version), None).unwrap_or_default();
            assert!(
                summary.contains("A formula is written two ways:"),
                "{version}"
            );
            assert_eq!(summary.contains("(a number or a date)"), date, "{version}");
            assert_eq!(summary.contains("(a number)"), !date, "{version}");
        }
        assert!(schema_summary_core(Some("v9"), None).is_err());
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
             e: \n\n\
             One section's keys and theirs, described: forge schema --summary <section> (forge_schema with section)\n"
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

    #[test]
    fn each_section_of_each_format_has_a_view_and_games_shows_every_form() {
        for version in FORMATS {
            let schema = schema_of(version);
            for name in schema["properties"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(k, _)| k)
            {
                let view = summarize_section(&schema, name).unwrap_or_default();
                assert!(
                    view.starts_with(&format!("{name}: ")),
                    "{version} {name}\n{view}"
                );
            }
            assert_eq!(summarize_section(&schema, "nope"), None);
        }
        let games = schema_summary_core(None, Some("games")).unwrap_or_default();
        for line in [
            "\n      payoffs*: The first player's strategy",
            "<game>.others.<strategy>",
            "\n      dynamics: In a symmetric game",
            "\n        generations*: How many times",
            "\n        start*: Every strategy's share",
            "\n        baseline: Added to every payoff",
            "\n      tournament*\n        players*: ",
            "\n            - or a mapping:\n              plays*: one of always_cooperate,",
            "\n        round*: A symmetric game",
            "\n        continuation: Instead of rounds",
            "\n        self_play: Whether",
            "\n  many players alike: game_of_many;",
            "\n  a tournament: tournament;",
            "\n  a population: dynamics;",
        ] {
            assert!(games.contains(line), "{line}\n{games}");
        }
        assert!(games.len() < 4096, "{} bytes", games.len());
        let plain = schema_summary_core(None, None).unwrap_or_default();
        assert!(plain.ends_with("(forge_schema with section)\n"), "{plain}");
        assert!(!plain.contains("game_of_many"), "{plain}");
    }

    #[test]
    fn a_section_is_read_as_a_format_when_it_names_one_and_refused_when_unknown() {
        assert_eq!(
            schema_summary_core(None, Some("v5.5")).unwrap_or_default(),
            schema_summary_core(Some("v5.5"), None).unwrap_or_default()
        );
        let err = schema_summary_core(Some("v5.4"), Some("games"))
            .map_err(|e| e.to_string())
            .err()
            .unwrap_or_default();
        assert!(err.contains("This format has no section 'games'"), "{err}");
        assert!(err.contains("_forge_version, _includes"), "{err}");
        assert!(!err.contains("expect"), "{err}");
        assert!(schema_summary_core(Some("v9"), Some("games")).is_err());
        for word in ["v9", "5.8.0", "v5.8"] {
            let err = schema_summary_core(None, Some(word))
                .map_err(|e| e.to_string())
                .err()
                .unwrap_or_default();
            assert!(
                err.contains(&format!("Unknown model format '{word}'")),
                "{err}"
            );
        }
        for word in ["v", "v5..1", "va", ""] {
            let err = schema_summary_core(None, Some(word))
                .map_err(|e| e.to_string())
                .err()
                .unwrap_or_default();
            assert!(err.contains("This format has no section"), "{word}: {err}");
        }
    }

    #[test]
    fn a_made_up_section_shows_forms_names_items_and_stops_three_levels_down() {
        let schema = json!({
            "properties": {
                "s": {"description": "Own.", "$ref": "#/definitions/S"},
                "t": {"description": "Same", "$ref": "#/definitions/T"}
            },
            "definitions": {
                "S": {"description": "Defined", "additionalProperties": {"anyOf": [
                    {"enum": ["x", "y"]},
                    {"properties": {"k": {"enum": ["p"]}}, "required": ["k"]},
                    {"$ref": "#/definitions/L"}
                ]}},
                "L": {"description": "Deep", "properties": {"a": {"properties": {"b": {
                    "properties": {"c": {"properties": {"d": {}}}}}}}}},
                "T": {"description": "Same", "items": {"anyOf": [{"type": "number"}]},
                      "additionalProperties": {"type": "number"}}
            }
        });
        assert_eq!(
            summarize_section(&schema, "s").unwrap_or_default(),
            "s: Own\n  Defined\n  each entry, by a name of your own:\n    - one of x, y\n    \
             - or a mapping:\n      k*: one of p\n    - Deep\n      a\n        b\n          c\n"
        );
        assert_eq!(
            summarize_section(&schema, "t").unwrap_or_default(),
            "t: Same\n"
        );
    }

    #[test]
    fn a_definition_that_names_itself_ends_and_a_description_stays_on_one_line() {
        let schema = json!({
            "properties": {"n": {"description": "First.\n  Second.", "$ref": "#/definitions/N"}},
            "definitions": {"N": {"items": {"$ref": "#/definitions/N"}}}
        });
        let view = summarize_section(&schema, "n").unwrap_or_default();
        assert!(view.starts_with("n: First. Second\n"), "{view}");
        assert_eq!(view.lines().count(), 1, "{view}");
    }

    /// The two forms the summary names are the ones the parser reads, in
    /// each format that is given them.
    #[test]
    fn the_formula_forms_it_says_calculate() {
        let files = std::collections::HashMap::new();
        let dir = tempfile::tempdir().ok();
        let folder = dir
            .as_ref()
            .map_or_else(std::path::PathBuf::new, |d| d.path().to_path_buf());
        {
            for version in [
                "5.1.0", "5.2.0", "5.3.0", "5.4.0", "5.5.0", "5.6.0", "5.7.0",
            ] {
                let text = format!(
                    "_forge_version: {version}\n\
                     g:\n  price: 16\n  quantity: 3\n  total: {{formula: \"=price * quantity\"}}\n\
                     t:\n  revenue: [10, 20]\n  cost: [4, 5]\n  profit: \"=revenue - cost\"\n"
                );
                let parsed = crate::parser::parse_model_text("m.yaml", &text, &files);
                assert!(
                    parsed.is_ok_and(|m| m.scalars.contains_key("g.total")
                        && m.tables
                            .get("t")
                            .is_some_and(|t| t.row_formulas.contains_key("profit"))),
                    "{version}"
                );
                let file = folder.join("bare.yaml");
                let bare = format!(
                    "_forge_version: {version}\ng:\n  price: 16\n  total: \"=price * 2\"\n"
                );
                assert!(std::fs::write(&file, bare).is_ok());
                let refusal = crate::parser::parse_model(&file)
                    .map(|_| ())
                    .map_err(|e| e.to_string());
                assert!(
                    refusal.is_err_and(|e| e.contains("is a formula in a group of scalars")),
                    "{version}: a bare formula in a group of scalars is refused"
                );
            }
        }
    }
}
