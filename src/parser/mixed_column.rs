//! A data column of more than one kind (ADR-095, F-MIXED-DATA-COLUMN).
//!
//! A sheet column often holds a note among its numbers: `n/a`, 100, 200.
//! From model format 5.7.0 a column whose values are of more than one kind
//! (numbers, text, logical values) is `ColumnValue::Mixed`, each cell kept as
//! its kind, as a cell is in Excel; `null` among them is an empty cell. A
//! column of one kind is read by `parse_array_value` as before. The schema
//! check refuses one in an earlier format (`schema::check_mixed_columns`).

use crate::types::{CellValue, ColumnValue};
use yaml_serde::Value;

/// The kind of a value in a column, as a message names it, or `None` for an
/// empty cell and for what no cell holds: a list or a mapping. A text that
/// starts with `=` is a text, as in a column of text.
const fn kind(value: &Value) -> Option<&'static str> {
    match value {
        Value::Number(_) => Some("a number"),
        Value::String(_) => Some("a text"),
        Value::Bool(_) => Some("a logical value"),
        _ => None,
    }
}

/// A row of a column and the kind of its value
pub(super) type KindAt = (usize, &'static str);

/// The first value of `seq` and the first of another kind, when `seq` is a
/// column of more than one kind: each value a number, a text or a logical
/// value, or null. `None` for a column of one kind, and for one with a value
/// no cell holds, which the parser of one kind names
pub(super) fn mixed_rows(seq: &[Value]) -> Option<(KindAt, KindAt)> {
    let mut found: Option<(KindAt, Option<KindAt>)> = None;
    for (row, value) in seq.iter().enumerate() {
        if value.is_null() {
            continue;
        }
        let kind = kind(value)?;
        found = match found {
            None => Some(((row, kind), None)),
            Some((first, None)) if first.1 != kind => Some((first, Some((row, kind)))),
            same => same,
        };
    }
    let (first, other) = found?;
    other.map(|other| (first, other))
}

/// Whether `seq` is a column of more than one kind (`mixed_rows`)
pub(super) fn is_mixed(seq: &[Value]) -> bool {
    mixed_rows(seq).is_some()
}

/// The cells of a column that `is_mixed`: each as its kind, `null` empty
pub(super) fn parse(seq: &[Value]) -> ColumnValue {
    ColumnValue::Mixed(
        seq.iter()
            .map(|value| match value {
                // `as_f64` of a YAML number is always there
                Value::Number(n) => CellValue::Number(n.as_f64().unwrap_or_default()),
                Value::Bool(b) => CellValue::Boolean(*b),
                Value::Null => CellValue::Empty,
                // `is_mixed`: any other value is a text
                text => CellValue::Text(text.as_str().unwrap_or_default().to_string()),
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::calculate_core;

    fn column(text: &str) -> crate::error::ForgeResult<ColumnValue> {
        let seq: Vec<Value> = yaml_serde::from_str(text).unwrap();
        crate::parser::parse_array_value("c", &seq)
    }

    fn calculated(
        model: &str,
    ) -> crate::error::ForgeResult<crate::cli::commands::results::CalculationResult> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m.yaml");
        std::fs::write(&path, model).unwrap();
        calculate_core(&path, true, None)
    }

    /// The case F-MIXED-DATA-COLUMN reports, written first and seen to fail
    /// ("Column 'v' row 1: Expected Text, found Number"). Excel's SUM page:
    /// text in a reference is ignored, so by hand 100 + 200 = 300; its COUNT
    /// page counts the cells that hold numbers, 2; its COUNTA page the cells
    /// that are not empty, 3.
    #[test]
    fn a_data_column_of_text_and_numbers_is_read_cell_by_cell() {
        let result = calculated(
            "_forge_version: \"5.7.0\"\nd:\n  v: ['n/a', 100, 200]\n  s: '=SUM(d.v)'\n\
             t:\n  count: {formula: '=COUNT(d.v)'}\n  counta: {formula: '=COUNTA(d.v)'}\n",
        )
        .unwrap();
        assert_eq!(
            result.tables["d"].values["s"],
            [
                serde_json::json!(300.0),
                serde_json::json!(300.0),
                serde_json::json!(300.0)
            ]
        );
        assert_eq!(result.scalars["t.count"], Some(2.0));
        assert_eq!(result.scalars["t.counta"], Some(3.0));
        // Each cell as its kind in JSON
        assert_eq!(
            result.tables["d"].values["v"],
            [
                serde_json::json!("n/a"),
                serde_json::json!(100.0),
                serde_json::json!(200.0)
            ]
        );
    }

    #[test]
    fn each_cell_keeps_its_kind_and_null_is_an_empty_cell() {
        assert_eq!(
            column("['n/a', 100, null, true, '2026-01-15']").unwrap(),
            ColumnValue::Mixed(vec![
                CellValue::Text("n/a".to_string()),
                CellValue::Number(100.0),
                CellValue::Empty,
                CellValue::Boolean(true),
                CellValue::Text("2026-01-15".to_string()),
            ])
        );
        // A column of one kind is read as before, with or without null
        assert_eq!(
            column("[1, null]").unwrap(),
            ColumnValue::Blanks(vec![Some(1.0), None])
        );
        assert_eq!(
            column("[null, a]").unwrap(),
            ColumnValue::TextBlanks(vec![None, Some("a".to_string())])
        );
        // A list or a mapping is no cell: the column is refused as one of
        // the kind of its first value
        for (text, refused) in [
            ("[1, a, [2]]", "row 1: Expected Number, found String"),
            ("[a, 1, {b: 2}]", "row 1: Expected Text, found Number"),
        ] {
            let message = column(text).unwrap_err().to_string();
            assert!(message.ends_with(refused), "{text}: {message}");
        }
        // A text that starts with = is a text, as in a column of text
        assert_eq!(
            column("[true, '=x']").unwrap(),
            ColumnValue::Mixed(vec![
                CellValue::Boolean(true),
                CellValue::Text("=x".to_string())
            ])
        );
        assert!(!is_mixed(&[Value::Null]));
        assert!(!is_mixed(&[Value::String(String::new()), Value::Null]));
        assert_eq!(
            mixed_rows(&yaml_serde::from_str::<Vec<Value>>("[null, a, b, 7, false]").unwrap()),
            Some(((1, "a text"), (3, "a number")))
        );
    }

    /// ADR-095 decision 2: an earlier format is told which one has it
    #[test]
    fn an_earlier_format_says_5_7_0_has_a_column_of_more_than_one_kind() {
        for (version, column) in [
            ("5.6.0", "['n/a', 100, 200]"),
            ("5.0.0", "{value: [true, 5, x]}"),
            ("5.3.0", "[null, a, 7, false]"),
        ] {
            let err = calculated(&format!(
                "_forge_version: \"{version}\"\nd:\n  v: {column}\n"
            ))
            .unwrap_err()
            .to_string();
            assert!(
                err.contains("'d.v' holds values of more than one kind (row "),
                "{err}"
            );
            assert!(
                err.contains(&format!(
                    "which model format 5.7.0 reads, each cell as its kind, as in Excel \
                     (ADR-095). Set `_forge_version: \"5.7.0\"` (this file says {version})"
                )),
                "{err}"
            );
        }
        // Null among numbers is 5.3.0's, not a second kind
        assert!(calculated("_forge_version: \"5.3.0\"\nd:\n  v: [1, null, 3]\n").is_ok());
    }

    mod blind {
        //! Blind cases of F-MIXED-DATA-COLUMN, written by a fresh agent
        //! (Sonnet 5.5, 2026-12-16) from the roadmap item and ADR-095 alone,
        //! as it wrote them: each formula in `summary.s`, each figure from
        //! Excel's pages (SUM, COUNT, COUNTA, AVERAGE, MAX and MIN,
        //! COUNTBLANK, COUNTIF, SUMPRODUCT, the IS functions) or by hand. A
        //! logical result is TRUE 1, FALSE 0.

        use super::calculated;

        /// `summary.s` of the model of `table` (YAML), with `formula`
        fn s(table: &str, formula: &str) -> Option<f64> {
            let model = format!(
                "_forge_version: \"5.7.0\"\n{table}\nsummary:\n  s:\n    value: null\n    \
                 formula: \"{}\"\n",
                formula.replace('"', "\\\"")
            );
            calculated(&model).ok().and_then(|r| r.scalars["summary.s"])
        }

        const A: &str = "d:\n  v: ['n/a', 100, 200]\n  w: [1, 2, 3]";
        const B: &str = "b:\n  x: [true, 5, 'x']\n  w: [10, 20, 30]";
        const C: &str = "c:\n  v: [null, 'a', 7, false]";
        const D: &str = "t:\n  v: ['a', 'b', -3.5]";
        const E: &str = "e:\n  v: ['a', 'b']";
        const F: &str = "z:\n  v: ['z', 0, 0]";
        const G: &str = "g:\n  v: ['big', 1.0e300, 1.0e300]";
        const G2: &str = "g:\n  v: ['big', 1000000000000000, 1]";
        const H: &str = "h:\n  v: [true, false]";
        const I: &str = "n:\n  v: [1, null, 3]";
        const J: &str = "j:\n  v: ['2026-01-15', 10]";

        #[test]
        fn each_case_gives_excels_figure() {
            let cases: [(&str, &str, &str, f64); 63] = [
                // SUM, COUNT, COUNTA, AVERAGE (300 / 2), MAX and MIN pages
                ("A1", A, "=SUM(d.v)", 300.0),
                ("A2", A, "=COUNT(d.v)", 2.0),
                ("A3", A, "=COUNTA(d.v)", 3.0),
                ("A4", A, "=AVERAGE(d.v)", 150.0),
                ("A5", A, "=MAX(d.v)", 200.0),
                ("A6", A, "=MIN(d.v)", 100.0),
                // The IS functions' page
                ("A7", A, "=ISTEXT(INDEX(d.v,1))", 1.0),
                ("A8", A, "=ISNUMBER(INDEX(d.v,1))", 0.0),
                ("A9", A, "=ISNUMBER(INDEX(d.v,2))", 1.0),
                // By hand: "n/a" + 0 is #VALUE!
                ("A10", A, "=IFERROR(INDEX(d.v,1)+0,-1)", -1.0),
                ("A11", A, "=IFERROR(INDEX(d.v,2)+0,-1)", 100.0),
                // COUNTIF: text is not compared with a number; * matches text
                ("A12", A, "=COUNTIF(d.v,\">50\")", 2.0),
                ("A13", A, "=COUNTIF(d.v,\"n/a\")", 1.0),
                ("A14", A, "=COUNTIF(d.v,\"*\")", 1.0),
                ("A15", A, "=COUNTIF(d.v,100)", 1.0),
                // SUMPRODUCT: a non-number is 0, so 0*1 + 100*2 + 200*3
                ("A16", A, "=SUMPRODUCT(d.v,d.w)", 800.0),
                ("A17", A, "=COUNTBLANK(d.v)", 0.0),
                // TRUE in a range is left out by SUM, COUNT, AVERAGE, MAX, MIN
                ("B1", B, "=SUM(b.x)", 5.0),
                ("B2", B, "=COUNT(b.x)", 1.0),
                ("B3", B, "=COUNTA(b.x)", 3.0),
                ("B4", B, "=AVERAGE(b.x)", 5.0),
                ("B5", B, "=MAX(b.x)", 5.0),
                ("B6", B, "=MIN(b.x)", 5.0),
                ("B7", B, "=ISLOGICAL(INDEX(b.x,1))", 1.0),
                ("B8", B, "=ISNUMBER(INDEX(b.x,1))", 0.0),
                // By hand: TRUE + 0 is 1 (unsure, the agent said)
                ("B9", B, "=IFERROR(INDEX(b.x,1)+0,-1)", 1.0),
                // SUMPRODUCT: TRUE and the text are 0, so 5 * 20
                ("B10", B, "=SUMPRODUCT(b.x,b.w)", 100.0),
                ("B11", B, "=COUNTIF(b.x,TRUE)", 1.0),
                ("B12", B, "=COUNTIF(b.x,\"*\")", 1.0),
                // An empty cell: COUNTBLANK, COUNTA, COUNT, SUM, ISBLANK
                ("C1", C, "=COUNTBLANK(c.v)", 1.0),
                ("C2", C, "=COUNTA(c.v)", 3.0),
                ("C3", C, "=COUNT(c.v)", 1.0),
                ("C4", C, "=SUM(c.v)", 7.0),
                ("C5", C, "=ISBLANK(INDEX(c.v,1))", 1.0),
                ("C6", C, "=ISBLANK(INDEX(c.v,2))", 0.0),
                ("C7", C, "=ISLOGICAL(INDEX(c.v,4))", 1.0),
                // Text is not 0 to MAX: the only number is -3.5
                ("D1", D, "=SUM(t.v)", -3.5),
                ("D2", D, "=AVERAGE(t.v)", -3.5),
                ("D3", D, "=MAX(t.v)", -3.5),
                ("D4", D, "=MIN(t.v)", -3.5),
                ("D5", D, "=COUNT(t.v)", 1.0),
                // Only text: no number, so 0, and AVERAGE #DIV/0!
                ("E1", E, "=SUM(e.v)", 0.0),
                ("E2", E, "=COUNT(e.v)", 0.0),
                ("E3a", E, "=MAX(e.v)", 0.0),
                ("E3b", E, "=MIN(e.v)", 0.0),
                ("E4", E, "=IFERROR(AVERAGE(e.v),-1)", -1.0),
                ("F1", F, "=COUNT(z.v)", 2.0),
                ("F2", F, "=AVERAGE(z.v)", 0.0),
                ("F3", F, "=COUNTIF(z.v,\">50\")", 0.0),
                ("F4", F, "=COUNTIF(z.v,0)", 2.0),
                // By hand: 1e300 + 1e300; 10^15 + 1 is below 2^53, exact
                ("G1", G, "=SUM(g.v)", 2e300),
                ("G2", G, "=MAX(g.v)", 1e300),
                ("G3", G2, "=SUM(g.v)", 1_000_000_000_000_001.0),
                ("H1a", H, "=SUM(h.v)", 0.0),
                ("H1b", H, "=COUNT(h.v)", 0.0),
                ("H1c", H, "=COUNTA(h.v)", 2.0),
                // Null among numbers: the empty cell is not a 0
                ("I1", I, "=COUNT(n.v)", 2.0),
                ("I2", I, "=COUNTBLANK(n.v)", 1.0),
                ("I3", I, "=SUM(n.v)", 4.0),
                ("I4", I, "=AVERAGE(n.v)", 2.0),
                // A date's text (unsure for J2 and J3, the agent said: an
                // Excel date would be a number)
                ("J1", J, "=ISTEXT(INDEX(j.v,1))", 1.0),
                ("J2", J, "=COUNT(j.v)", 1.0),
                ("J3", J, "=SUM(j.v)", 10.0),
            ];
            let wrong: Vec<String> = cases
                .iter()
                .filter_map(|(id, table, formula, expected)| {
                    mismatch(id, s(table, formula), *expected, HELD.contains(id))
                })
                .collect();
            assert_eq!(wrong, Vec::<String>::new());
        }

        /// The cases Forge does not answer as written, kept as written and
        /// checked to differ still, so the change that answers one must take
        /// it out of this list. Each is a question for the maintainer's Excel.
        const HELD: &[&str] = &[
            // Forge keeps a result to 15 significant digits, as Excel shows
            // it (1E+15; SUM(...) - 1E15 is 1 in both): 1000000000000000.
            // Not this change's: a column of numbers gives the same
            "G3",
            // ADR-095 decision 4 reads the text 2026-01-15 as a date, as a
            // date typed in a cell is in Excel: ISTEXT FALSE, COUNT 2 and
            // SUM 46047 (46037 + 10); the agent took it for text (unsure)
            "J1", "J2", "J3",
        ];

        /// A case whose figure is not Excel's, or a held one that now is,
        /// said with its id
        fn mismatch(id: &str, got: Option<f64>, expected: f64, held: bool) -> Option<String> {
            ((got != Some(expected)) != held)
                .then(|| format!("{id}: {got:?}, Excel {expected}, held {held}"))
        }

        #[test]
        fn a_case_that_differs_is_named() {
            assert_eq!(mismatch("c0", Some(1.0), 1.0, false), None);
            assert_eq!(mismatch("c0", Some(2.0), 3.0, true), None);
            assert_eq!(
                mismatch("c0", Some(2.0), 3.0, false).as_deref(),
                Some("c0: Some(2.0), Excel 3, held false")
            );
            assert_eq!(
                mismatch("c0", Some(3.0), 3.0, true).as_deref(),
                Some("c0: Some(3.0), Excel 3, held true")
            );
        }

        /// R1 to R3: the same models in 5.6.0 are refused, naming 5.7.0
        #[test]
        fn an_earlier_format_is_refused_naming_5_7_0() {
            for table in [A, B, C] {
                let model = format!("_forge_version: \"5.6.0\"\n{table}\n");
                let err = calculated(&model).unwrap_err().to_string();
                assert!(err.contains("5.7.0"), "{err}");
            }
        }
    }
}
