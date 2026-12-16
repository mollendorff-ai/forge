//! Schema command - display JSON schemas for Forge model formats

use super::schema_summary::{summarize, summarize_section};
use crate::cli::console::outln;
use crate::cli::Console;
use crate::error::{ForgeError, ForgeResult};
use colored::Colorize;

/// Embedded JSON schemas (compile-time)
const SCHEMA_V1: &str = include_str!("../../../schema/forge-v1.0.0.schema.json");
const SCHEMA_V5: &str = include_str!("../../../schema/forge-v5.0.0.schema.json");
const SCHEMA_V5_1: &str = include_str!("../../../schema/forge-v5.1.0.schema.json");
const SCHEMA_V5_2: &str = include_str!("../../../schema/forge-v5.2.0.schema.json");
const SCHEMA_V5_3: &str = include_str!("../../../schema/forge-v5.3.0.schema.json");
const SCHEMA_V5_4: &str = include_str!("../../../schema/forge-v5.4.0.schema.json");
const SCHEMA_V5_5: &str = include_str!("../../../schema/forge-v5.5.0.schema.json");
const SCHEMA_V5_6: &str = include_str!("../../../schema/forge-v5.6.0.schema.json");
const SCHEMA_V5_7: &str = include_str!("../../../schema/forge-v5.7.0.schema.json");

/// Return a JSON schema as a string (no printing).
///
/// # Errors
///
/// Returns an error if an unsupported schema version is requested.
pub fn schema_core(version: Option<&str>) -> ForgeResult<String> {
    match version {
        Some("v1" | "v1.0.0" | "1" | "1.0.0") => Ok(SCHEMA_V1.to_string()),
        Some("v5" | "v5.0.0" | "5" | "5.0.0") => Ok(SCHEMA_V5.to_string()),
        Some("v5.1" | "v5.1.0" | "5.1" | "5.1.0") => Ok(SCHEMA_V5_1.to_string()),
        Some("v5.2" | "v5.2.0" | "5.2" | "5.2.0") => Ok(SCHEMA_V5_2.to_string()),
        Some("v5.3" | "v5.3.0" | "5.3" | "5.3.0") => Ok(SCHEMA_V5_3.to_string()),
        Some("v5.4" | "v5.4.0" | "5.4" | "5.4.0") => Ok(SCHEMA_V5_4.to_string()),
        Some("v5.5" | "v5.5.0" | "5.5" | "5.5.0") => Ok(SCHEMA_V5_5.to_string()),
        Some("v5.6" | "v5.6.0" | "5.6" | "5.6.0") => Ok(SCHEMA_V5_6.to_string()),
        Some("v5.7" | "v5.7.0" | "5.7" | "5.7.0") => Ok(SCHEMA_V5_7.to_string()),
        Some(v) => Err(ForgeError::Validation(format!(
            "Unknown model format '{v}'. Use 'v1', 'v5', 'v5.1', 'v5.2', 'v5.3', 'v5.4', 'v5.5', 'v5.6' or 'v5.7'."
        ))),
        None => {
            // Return list of available versions as JSON
            Ok(serde_json::json!({
                "available_versions": [
                    {"version": "v1.0.0", "description": "Scalar-only models (simple key-value pairs)"},
                    {"version": "v5.0.0", "description": "Full feature set (arrays, tables, Monte Carlo, etc.)"},
                    {"version": "v5.1.0", "description": "5.0.0 plus the short form (`price: 16`, `{formula: ...}` without nulls); use this for new models"},
                    {"version": "v5.2.0", "description": "5.1.0 plus the period column (`month: {start: 2026-12, count: 300, unit: month}`); needed only for a table with one"},
                    {"version": "v5.3.0", "description": "5.2.0 plus the empty cell (`actual: [985, 1032, null]`, ADR-059); needed only for a column with one"},
                    {"version": "v5.4.0", "description": "5.3.0 plus a date as a scalar (`last_actual: 2026-10-31`, ADR-060) and `format:`, an Excel number format beside `unit:` (ADR-061); needed only for a date scalar or a `format:`"},
                    {"version": "v5.5.0", "description": "5.4.0 plus `games:`, games whose payoffs are formulas over the model, with their dominated strategies and equilibria as results (ADR-068); needed only for a game"},
                    {"version": "v5.6.0", "description": "5.5.0 plus `expect:`, what the file and each scenario should give, which forge validate checks (ADR-074); needed only for a model that states its results"},
                    {"version": "v5.7.0", "description": "5.6.0 plus `decision:`, a choice between named options that forge simulate makes on its draws, with what knowing each uncertain input first would be worth (ADR-083), an empty cell (null) among text in a column (ADR-059), and a column of numbers, text and true/false together, each cell as its kind (ADR-095); needed only for a model with a decision, such a cell or such a column"}
                ],
                "note": "These are model format versions (_forge_version), not Forge tool versions"
            })
            .to_string())
        },
    }
}

/// The short view of a model format, or of one of its sections.
///
/// Without a version, the newest format. Without a section, each section of
/// its schema, its keys and one line on it; with one, that section's keys and
/// theirs, each with its description.
///
/// A section that is the name of a format is read as the format, so
/// `forge schema --summary v5.5` gives the summary of 5.5.0.
///
/// # Errors
///
/// Returns an error if an unsupported schema version is requested, or a
/// section the format does not have.
pub fn schema_summary_core(version: Option<&str>, section: Option<&str>) -> ForgeResult<String> {
    let newest = FORMATS[FORMATS.len() - 1].0;
    let (version, section) = match section {
        Some(s) if version.is_none() && names_a_format(s) => (Some(s), None),
        _ => (version, section),
    };
    let text = schema_core(Some(version.unwrap_or(newest)))?;
    let schema: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let Some(section) = section else {
        return Ok(summarize(&schema));
    };
    summarize_section(&schema, section).ok_or_else(|| {
        let names: Vec<&str> = schema["properties"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, _)| name.as_str())
            .collect();
        ForgeError::Validation(format!(
            "This format has no section '{section}'. Its sections: {}",
            names.join(", ")
        ))
    })
}

/// Whether a word is written as a format is (`v5.5`, `5.5.0`), known or not.
fn names_a_format(word: &str) -> bool {
    let digits = word.strip_prefix('v').unwrap_or(word);
    !digits.is_empty()
        && digits
            .split('.')
            .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Display JSON schema for Forge model formats.
///
/// # Errors
///
/// Returns an error if an unsupported schema version is requested.
pub fn schema(
    c: &mut Console<'_>,
    version: Option<&str>,
    list: bool,
    summary: Option<Option<&str>>,
) -> ForgeResult<()> {
    if let Some(section) = summary.filter(|_| !list) {
        outln!(c, "{}", schema_summary_core(version, section)?.trim_end());
        return Ok(());
    }
    let Some(version) = version.filter(|_| !list) else {
        print_schema_list(c);
        return Ok(());
    };

    let schema = match version {
        "v1" | "v1.0.0" | "1" | "1.0.0" => SCHEMA_V1,
        "v5" | "v5.0.0" | "5" | "5.0.0" => SCHEMA_V5,
        "v5.1" | "v5.1.0" | "5.1" | "5.1.0" => SCHEMA_V5_1,
        "v5.2" | "v5.2.0" | "5.2" | "5.2.0" => SCHEMA_V5_2,
        "v5.3" | "v5.3.0" | "5.3" | "5.3.0" => SCHEMA_V5_3,
        "v5.4" | "v5.4.0" | "5.4" | "5.4.0" => SCHEMA_V5_4,
        "v5.5" | "v5.5.0" | "5.5" | "5.5.0" => SCHEMA_V5_5,
        "v5.6" | "v5.6.0" | "5.6" | "5.6.0" => SCHEMA_V5_6,
        "v5.7" | "v5.7.0" | "5.7" | "5.7.0" => SCHEMA_V5_7,
        v => {
            return Err(ForgeError::Validation(format!(
                "Unknown model format '{v}'. Use 'v1', 'v5', 'v5.1', 'v5.2', 'v5.3', 'v5.4', 'v5.5', 'v5.6' or 'v5.7'.\n\n\
                 Run {} to see available versions.",
                "forge schema --list".yellow()
            )));
        },
    };

    outln!(c, "{schema}");
    Ok(())
}

/// Each model format: its version, what it is, and what it adds.
const FORMATS: [(&str, &str, &[&str]); 9] = [
    (
        "v1.0.0",
        "Scalar-only models (simple key-value pairs)",
        &[
            "Named variables with value/formula/metadata",
            "Scenarios for what-if analysis",
            "No arrays or tables",
        ],
    ),
    (
        "v5.0.0",
        "Full feature set",
        &[
            "Arrays and tables with row-wise formulas",
            "inputs/outputs separation",
            "Monte Carlo, Decision Trees, Real Options",
            "Cross-file includes",
        ],
    ),
    (
        "v5.1.0",
        "5.0.0 plus the short form (use for new models)",
        &[
            "Inputs as plain numbers: price: 16",
            "Formulas without value: null: {formula: \"=a * b\"}",
            "forge calculate writes each result next to its formula",
            "forge upgrade converts a 5.0.0 model, keeping comments",
        ],
    ),
    (
        "v5.2.0",
        "5.1.0 plus the period column (ADR-053)",
        &[
            "month: {start: 2026-12, count: 300, unit: month}",
            "Needed only for a table with a period column",
        ],
    ),
    (
        "v5.3.0",
        "5.2.0 plus the empty cell (ADR-059)",
        &[
            "actual: [985, 1032, null]: aggregates skip it, formulas read 0",
            "Needed only for a column with an empty cell",
        ],
    ),
    (
        "v5.4.0",
        "5.3.0 plus a date as a scalar (ADR-060) and a number format (ADR-061)",
        &[
            "last_actual: 2026-10-31: a date, read as a date column's cell is",
            "price: {value: 16, format: \"$#,##0.00\"}: how a number is shown, never its value",
            "Needed only for a scalar written as a date or a format:",
        ],
    ),
    (
        "v5.5.0",
        "5.4.0 plus games (ADR-068)",
        &[
            "games: players, strategies and payoffs that are formulas over the model",
            "forge game: dominated strategies and equilibria, as scalars too",
            "Needed only for a model with a game",
        ],
    ),
    (
        "v5.6.0",
        "5.5.0 plus expect: (ADR-074)",
        &[
            "expect: {kinship.barrier: =2/11}: what the file, or a scenario, should give",
            "forge validate calculates each one and names every result that differs",
            "Needed only for a model that states its results",
        ],
    ),
    (
        "v5.7.0",
        "5.6.0 plus decision: (ADR-083)",
        &[
            "decision: {maximize: year.profit, options: {...}}: a choice between options",
            "forge simulate gives the best choice and what knowing each input first is worth",
            "A column of text may hold null, an empty cell",
            "A column may hold numbers, text and true/false together: ['n/a', 100, 200]",
            "Needed only for a model with a decision, an empty cell among text, or a column \
             of more than one kind",
        ],
    ),
];

/// Print list of available schema versions
fn print_schema_list(c: &mut Console<'_>) {
    outln!(
        c,
        "{}",
        "Forge Model Formats (_forge_version)".bold().green()
    );
    outln!(
        c,
        "These are versions of the model file format, not of Forge."
    );
    for (version, summary, adds) in FORMATS {
        outln!(c);
        outln!(c, "  {}  {summary}", version.cyan().bold());
        for line in adds {
            outln!(c, "         - {line}");
        }
    }
    outln!(c);
    outln!(
        c,
        "Usage: {}, {}, {}, {}, {} or {}",
        "forge schema v1".yellow(),
        "forge schema v5".yellow(),
        "forge schema v5.1".yellow(),
        "forge schema v5.2".yellow(),
        "forge schema v5.3".yellow(),
        "forge schema v5.4".yellow()
    );
    outln!(c);
    outln!(
        c,
        "Pipe to file: {}",
        "forge schema v5.1 > schema.json".dimmed()
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::console::capture;

    #[test]
    fn test_schema_v1_is_valid_json() {
        let parsed: Result<serde_json::Value, _> = serde_json::from_str(SCHEMA_V1);
        assert!(parsed.is_ok(), "v1.0.0 schema should be valid JSON");
    }

    #[test]
    fn test_schema_v5_is_valid_json() {
        let parsed: Result<serde_json::Value, _> = serde_json::from_str(SCHEMA_V5);
        assert!(parsed.is_ok(), "v5.0.0 schema should be valid JSON");
    }

    #[test]
    fn test_schema_v5_1_is_valid_json_and_listed() {
        let parsed: serde_json::Value = serde_json::from_str(SCHEMA_V5_1).unwrap();
        assert_eq!(parsed["properties"]["_forge_version"]["enum"][0], "5.1.0");
        assert!(schema_core(None).unwrap().contains("v5.1.0"));
        assert_eq!(schema_core(Some("v5.1")).unwrap(), SCHEMA_V5_1);
    }

    #[test]
    fn the_list_names_every_format() {
        for (version, list) in [(None, false), (None, true), (Some("v1"), true)] {
            let (result, printed) = capture(|c| schema(c, version, list, None));
            result.unwrap();
            assert!(
                printed
                    .out
                    .starts_with("Forge Model Formats (_forge_version)\n"),
                "{}",
                printed.out
            );
            for format in [
                "v1.0.0", "v5.0.0", "v5.1.0", "v5.2.0", "v5.3.0", "v5.4.0", "v5.5.0", "v5.6.0",
                "v5.7.0",
            ] {
                assert!(printed.out.contains(format), "{format}: {}", printed.out);
            }
            assert!(printed
                .out
                .ends_with("Pipe to file: forge schema v5.1 > schema.json\n"));
        }
    }

    #[test]
    fn each_name_of_a_format_prints_its_schema() {
        let formats = [
            (["v1", "v1.0.0", "1", "1.0.0"], SCHEMA_V1),
            (["v5", "v5.0.0", "5", "5.0.0"], SCHEMA_V5),
            (["v5.1", "v5.1.0", "5.1", "5.1.0"], SCHEMA_V5_1),
            (["v5.2", "v5.2.0", "5.2", "5.2.0"], SCHEMA_V5_2),
            (["v5.3", "v5.3.0", "5.3", "5.3.0"], SCHEMA_V5_3),
            (["v5.4", "v5.4.0", "5.4", "5.4.0"], SCHEMA_V5_4),
            (["v5.5", "v5.5.0", "5.5", "5.5.0"], SCHEMA_V5_5),
            (["v5.6", "v5.6.0", "5.6", "5.6.0"], SCHEMA_V5_6),
            (["v5.7", "v5.7.0", "5.7", "5.7.0"], SCHEMA_V5_7),
        ];
        for (names, expected) in &formats {
            for name in names {
                assert_eq!(&schema_core(Some(name)).unwrap(), expected, "{name}");
            }
        }
        for (names, expected) in formats {
            for name in names {
                let (result, printed) = capture(|c| schema(c, Some(name), false, None));
                result.unwrap();
                assert_eq!(printed.out, format!("{expected}\n"), "{name}");
            }
        }
    }

    #[test]
    fn an_unknown_format_is_refused_with_the_known_ones() {
        let (result, printed) = capture(|c| schema(c, Some("v9"), false, None));
        let err = result.unwrap_err().to_string();
        assert!(err.contains("Unknown model format 'v9'"), "{err}");
        assert!(err.contains("'v5.7'"), "{err}");
        let core = schema_core(Some("v9")).unwrap_err().to_string();
        assert!(core.contains("'v5.6' or 'v5.7'."), "{core}");
        assert!(schema_core(None).unwrap().contains("v5.7.0"));
        assert!(err.contains("forge schema --list"), "{err}");
        assert_eq!(printed.both(), "");
    }

    /// F-HELP-5-7-EMPTY-TEXT-CELL: format 5.7.0 also takes an empty cell
    /// among text, and the list of formats says so; and a column of more
    /// than one kind (ADR-095)
    #[test]
    fn the_list_says_5_7_0_takes_an_empty_cell_among_text() {
        let (result, printed) = capture(|c| schema(c, None, true, None));
        result.unwrap();
        for said in [
            "A column of text may hold null, an empty cell",
            "A column may hold numbers, text and true/false together",
        ] {
            assert!(printed.out.contains(said), "{}", printed.out);
        }
        let mut cli = <crate::cli::args::Cli as clap::CommandFactory>::command();
        let help = cli
            .find_subcommand_mut("schema")
            .map(|c| c.render_long_help().to_string())
            .unwrap_or_default();
        assert!(help.contains("an empty cell"), "{help}");
        assert!(help.contains("each cell as its kind (ADR-095)"), "{help}");
    }

    #[test]
    fn summary_prints_the_short_view_and_the_list_wins_over_it() {
        let (result, printed) = capture(|c| schema(c, Some("v5.7"), false, Some(None)));
        result.unwrap();
        assert!(
            printed.out.starts_with("Model format 5.7.0: "),
            "{}",
            printed.out
        );
        assert!(
            printed.out.ends_with("(forge_schema with section)\n"),
            "{}",
            printed.out
        );
        let (none, newest) = capture(|c| schema(c, None, false, Some(None)));
        none.unwrap();
        assert_eq!(newest.out, printed.out);
        let (listed, list) = capture(|c| schema(c, None, true, Some(None)));
        listed.unwrap();
        assert!(list.out.starts_with("Forge Model Formats"), "{}", list.out);
        let (bad, _) = capture(|c| schema(c, Some("v9"), false, Some(None)));
        assert!(bad.is_err());
    }

    #[test]
    fn summary_takes_a_section_on_the_command_line() {
        let (result, printed) =
            capture(|c| crate::cli::run_from(["forge", "schema", "--summary", "games"], c));
        assert_eq!(result, 0);
        assert!(printed.out.starts_with("games: "), "{}", printed.out);
        assert!(printed.out.contains("tournament*"), "{}", printed.out);
        let (result, printed) =
            capture(|c| crate::cli::run_from(["forge", "schema", "v5.4", "--summary", "games"], c));
        assert_eq!(result, 1);
        assert!(
            printed.err.contains("no section 'games'"),
            "{}",
            printed.err
        );
        assert_eq!(printed.out, "");
    }

    #[test]
    fn the_payoffs_description_ends_with_the_rule_for_three_players() {
        let (result, printed) =
            capture(|c| crate::cli::run_from(["forge", "schema", "--summary", "games"], c));
        assert_eq!(result, 0);
        assert!(
            printed
                .out
                .contains("with three or more players it must use the count form"),
            "{}",
            printed.out
        );
        for text in [
            include_str!("../../../schema/forge-v5.5.0.schema.json"),
            include_str!("../../../schema/forge-v5.6.0.schema.json"),
            include_str!("../../../schema/forge-v5.7.0.schema.json"),
        ] {
            assert!(
                text.contains("it must use the count form, and the table form there is refused\""),
                "the payoffs description is cut"
            );
        }
    }

    #[test]
    fn the_list_and_the_summary_are_refused_together() {
        let (code, printed) =
            capture(|c| crate::cli::run_from(["forge", "schema", "--list", "--summary"], c));
        assert_eq!(code, 2);
        assert!(
            printed.err.contains("cannot be used with"),
            "{}",
            printed.err
        );
    }
}
