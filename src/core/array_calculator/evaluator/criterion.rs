//! The criteria of SUMIF, COUNTIFS and the like (`">=5"`, `""`, `0`)

use super::range::range_number;
use super::{criterion_number, date_serial, wildcard, Value};
use crate::core::precision::{excel_equal, excel_order};
use std::cmp::Ordering;

/// A criterion of SUMIF, COUNTIFS and the like, read once and then tested
/// against each value of the range (reading it for each value turned the
/// criterion into text every time).
pub struct Criterion {
    /// The criterion as text
    text: String,
    /// The criterion as a number, for a direct comparison
    number: Option<f64>,
    test: Test,
}

/// A comparison written at the start of a criterion (`">=5"`)
enum Test {
    /// `>=x`, `<=x`, `>x`, `<x`: the text after the operator and its number
    AtLeast(String, Option<f64>),
    AtMost(String, Option<f64>),
    Above(String, Option<f64>),
    Below(String, Option<f64>),
    /// `<>x`: the text after the operator and its number
    Not(String, Option<f64>),
    /// `=x`
    Equal(String, Option<f64>),
    /// No operator: equal to the criterion
    Plain,
}

impl Test {
    /// The comparison a criterion's text starts with
    fn of(text: &str) -> Self {
        if let Some(rest) = text.strip_prefix(">=") {
            return Self::AtLeast(rest.to_string(), criterion_number(rest));
        }
        if let Some(rest) = text.strip_prefix("<=") {
            return Self::AtMost(rest.to_string(), criterion_number(rest));
        }
        if let Some(rest) = text.strip_prefix("<>").or_else(|| text.strip_prefix("!=")) {
            let rest = rest.trim();
            return Self::Not(rest.to_string(), criterion_number(rest));
        }
        if let Some(rest) = text.strip_prefix('>') {
            return Self::Above(rest.to_string(), criterion_number(rest));
        }
        if let Some(rest) = text.strip_prefix('<') {
            return Self::Below(rest.to_string(), criterion_number(rest));
        }
        if let Some(rest) = text.strip_prefix('=') {
            let rest = rest.trim();
            return Self::Equal(rest.to_string(), criterion_number(rest));
        }
        Self::Plain
    }
}

impl Criterion {
    pub fn new(criteria: &Value) -> Self {
        // An empty cell given as the criterion is 0, as Excel's COUNTIFS page
        // says, and meets no empty cell
        let zero = Value::Number(0.0);
        let criteria = if matches!(criteria, Value::Null) {
            &zero
        } else {
            criteria
        };
        let text = criteria.as_text();
        let comparison = Test::of(&text);
        Self {
            // A logical criterion meets logical values only: TRUE is no 1
            number: match criteria {
                Value::Boolean(_) => None,
                other => other.as_number(),
            },
            test: comparison,
            text,
        }
    }

    /// Whether `val` meets the criterion. A comparison whose sides are not
    /// both numbers falls back to equality with the criterion's text. Only a
    /// range's cell that `range.rs` reads as a number is one: a logical
    /// value is no 1, as in Excel.
    pub fn matches(&self, val: &Value) -> bool {
        let v = range_number(val);
        match (&self.test, v) {
            // Numbers to 15 significant digits, as the operators (ADR-065)
            (Test::AtLeast(_, Some(c)), Some(v)) => {
                return excel_order(v, *c).is_some_and(Ordering::is_ge)
            },
            (Test::AtMost(_, Some(c)), Some(v)) => {
                return excel_order(v, *c).is_some_and(Ordering::is_le)
            },
            (Test::Above(_, Some(c)), Some(v)) => {
                return excel_order(v, *c).is_some_and(Ordering::is_gt)
            },
            (Test::Below(_, Some(c)), Some(v)) => {
                return excel_order(v, *c).is_some_and(Ordering::is_lt)
            },
            // A text criterion compares text with text, ignoring case, as in
            // Excel (">c" counts "date" and "x"); a number never meets it
            (Test::AtLeast(rest, None), _) => {
                return text_order(rest, val).is_some_and(std::cmp::Ordering::is_ge)
            },
            (Test::AtMost(rest, None), _) => {
                return text_order(rest, val).is_some_and(std::cmp::Ordering::is_le)
            },
            (Test::Above(rest, None), _) => {
                return text_order(rest, val).is_some_and(std::cmp::Ordering::is_gt)
            },
            (Test::Below(rest, None), _) => {
                return text_order(rest, val).is_some_and(std::cmp::Ordering::is_lt)
            },
            (Test::Not(_, Some(c)), Some(v)) => return !excel_equal(v, *c),
            // "<>" alone counts what is not an empty cell, "" included
            (Test::Not(rest, _), _) if rest.is_empty() => return !matches!(val, Value::Null),
            (Test::Not(rest, _), _) => return !text_matches(rest, val),
            (Test::Equal(_, Some(c)), Some(v)) => return excel_equal(v, *c),
            // "=" alone matches only an empty cell, not one that holds ""
            // (Excel for iPhone, 2026-12-10); "" with no operator matches both
            (Test::Equal(rest, _), _) if rest.is_empty() => return matches!(val, Value::Null),
            (Test::Equal(rest, _), _) => return text_matches(rest, val),
            _ => {},
        }
        // Direct comparison (numeric or text)
        if let (Some(v), Some(c)) = (v, self.number) {
            return excel_equal(v, c);
        }
        // Text comparison (case-insensitive, with wildcards)
        text_matches(&self.text, val)
    }
}

/// Whether a value equals a criterion's text, ignoring case; with `*`, `?`
/// or `~` in it the criterion is a pattern that only text matches, as in
/// Excel (`"b*"` counts no number and no empty cell).
fn text_matches(criterion: &str, val: &Value) -> bool {
    if wildcard::has_wildcards(criterion) {
        // An empty text is text, which `*` matches; a date is a number in
        // the workbook (ADR-054)
        return matches!(val, Value::Text(t) if date_serial(t).is_none()
            && wildcard::matches(criterion, t));
    }
    val.as_text().to_lowercase() == criterion.to_lowercase()
}

/// How a text value compares with a criterion's text, ignoring case; None
/// for a value that is not text. An empty text is text, below any other
fn text_order(criterion: &str, val: &Value) -> Option<std::cmp::Ordering> {
    match val {
        // A date is a number in the workbook, not text (ADR-054)
        Value::Text(t) if date_serial(t).is_none() => {
            Some(t.to_lowercase().cmp(&criterion.to_lowercase()))
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::core::array_calculator::evaluator::tests as h;

    /// A number criterion compares as the comparison operators do: rounded
    /// to 15 significant digits (ADR-065), so COUNTIF counts 0.3 for 0.1 + 0.2,
    /// as Excel's documentation says and `LibreOffice` 26.2 does
    #[test]
    fn number_criteria_compare_to_fifteen_digits() {
        let ctx = h::table(&[
            ("v", h::numbers(&[0.3, 0.3, 0.300_000_000_000_01])),
            ("z", h::numbers(&[0.0, 1E-12])),
            // 0.30000000000000004 and 110.00000000000001, as calculated
            ("n", h::numbers(&[0.1 + 0.2, 100.0 * 1.1])),
        ]);
        for (formula, count) in [
            ("COUNTIF(t.v, 0.1 + 0.2)", 2.0),
            ("COUNTIF(t.v, \"=\" & (0.1 + 0.2))", 2.0),
            ("COUNTIF(t.v, \"<>0.3\")", 1.0),
            ("COUNTIF(t.v, \">0.3\")", 1.0),
            ("COUNTIF(t.v, \"<=\" & (0.1 + 0.2))", 2.0),
            ("COUNTIF(t.v, \">\" & (0.1 + 0.2))", 1.0),
            ("COUNTIF(t.z, 0)", 1.0),
            ("COUNTIF(t.z, -1E-12)", 0.0),
            ("COUNTIF(t.z, \">0\")", 1.0),
            // Off by more than the smallest step, the same to 15 digits
            ("COUNTIF(t.n, 110)", 1.0),
            ("COUNTIF(t.n, \"=110\")", 1.0),
            ("COUNTIF(t.n, \"<=0.3\")", 1.0),
            ("COUNTIF(t.n, \">0.3\")", 1.0),
            ("COUNTIF(t.n, \"<>110\")", 1.0),
            ("SUMIF(t.n, \">=110\")", 100.0 * 1.1),
        ] {
            h::is_exactly_in(formula, &ctx, count);
        }
    }

    /// A text that holds "" is text, which `forge export` now writes as text
    /// (E-EMPTY-TEXT-EXPORTED-AS-NO-CELL): Excel's COUNTIF page says `*`
    /// matches any sequence of characters, the empty one too, and `"<>"`
    /// counts the cells that are not empty. Gnumeric 1.12 and `LibreOffice`
    /// 24.2 on the workbook `forge export` writes of this column give each
    /// figure (2026-12-10); Forge gave 5, 2, 1, 1 and 5, as if "" were no cell
    #[test]
    fn an_empty_text_is_text_to_a_criterion() {
        let text = |t: &str| crate::core::array_calculator::evaluator::Value::Text(t.into());
        let ctx = h::table(&[(
            "t",
            vec![
                text(""),
                text(" a  b "),
                text("Banana"),
                text("date"),
                text("x"),
                text("Hello World"),
            ],
        )]);
        for (formula, count) in [
            ("COUNTIF(t.t, \"*\")", 6.0),
            ("MATCH(\"*\", t.t, 0)", 1.0),
            ("COUNTIF(t.t, \"<=b\")", 2.0),
            ("COUNTIF(t.t, \"<a\")", 2.0),
            ("COUNTIF(t.t, \"<>\")", 6.0),
            // unchanged: ? needs one character, "" equals "", and "" is
            // below "c"
            ("COUNTIF(t.t, \"?*\")", 5.0),
            ("COUNTIF(t.t, \"\")", 1.0),
            ("COUNTIF(t.t, \">c\")", 3.0),
            // every cell but x, "" included: Excel's COUNTIF page, <> is not
            // equal to (hand)
            ("COUNTIF(t.t, \"<>x\")", 5.0),
        ] {
            h::is_exactly_in(formula, &ctx, count);
        }
        // A date is a number, which a text criterion never meets, though its
        // text sorts below "b" (ADR-054; edge_generated.yaml in Gnumeric)
        let dates = h::table(&[("d", vec![text("2026-01-15"), text("2024-02-29")])]);
        h::is_exactly_in("COUNTIF(t.d, \"<b\")", &dates, 0.0);
    }

    /// The four blind cases marked unsure, measured in Excel for iPhone by
    /// the maintainer, 2026-12-10, on A2 holding the formula `=""` (ISTEXT
    /// TRUE, LEN 0) and A3:A5 apple, Banana, x. `"="` matches only a truly
    /// empty cell, not one that holds "" (Forge gave 1); `""` matches both
    #[test]
    fn measured_by_the_maintainers_excel() {
        use crate::core::array_calculator::evaluator::Value;
        let text = |t: &str| Value::Text(t.into());
        let ctx = h::table(&[(
            "t",
            vec![text(""), text("apple"), text("Banana"), text("x")],
        )]);
        for (formula, excel) in [
            // C6
            ("COUNTIF(t.t, \"=\")", 0.0),
            // C7
            ("COUNTIF(t.t, \"<a\")", 1.0),
            // C10
            ("COUNTIF(t.t, \"<b\")", 2.0),
            // C21
            ("MATCH(\"\", t.t, 0)", 1.0),
        ] {
            h::is_exactly_in(formula, &ctx, excel);
        }
        // the empty cell of 1, empty, 3 is what "=" matches, and "" too
        let blanks = h::table(&[(
            "b",
            vec![Value::Number(1.0), Value::Null, Value::Number(3.0)],
        )]);
        h::is_exactly_in("COUNTIF(t.b, \"=\")", &blanks, 1.0);
        h::is_exactly_in("COUNTIF(t.b, \"\")", &blanks, 1.0);
        // "=" before a text still compares with that text, ignoring case:
        // one cell is apple (Excel's COUNTIF page, by hand)
        h::is_exactly_in("COUNTIF(t.t, \"=APPLE\")", &ctx, 1.0);
    }

    /// Blind cases (ADR-090) of E-EMPTY-TEXT-EXPORTED-AS-NO-CELL's change to
    /// the criteria, by a fresh agent on Sonnet 5.5 from Excel's pages alone
    /// (COUNTIF: `*` matches any sequence of characters, `?` one; `"<>"`
    /// counts what is not empty; COUNTBLANK counts a cell that holds ""),
    /// each figure worked by hand, 2026-12-10. Four it marked unsure, with
    /// two figures each (`"="`, `"<a"`, `"<b"` and `MATCH("", ...)`), were
    /// measured in the maintainer's Excel: `measured_by_the_maintainers_excel`.
    mod blind {
        use crate::core::array_calculator::ArrayCalculator;

        /// The cases of `model` whose figure as the scalar `s.x` is not the
        /// one expected, or that do not calculate
        fn wrong(model: &str, cases: &[(&str, &str, f64)]) -> Vec<String> {
            cases
                .iter()
                .filter_map(|(name, formula, expected)| {
                    let text = format!("{model}s:\n  x: {{formula: '{formula}'}}\n");
                    let got = crate::parser::parse_model_text(
                        "m.yaml",
                        &text,
                        &std::collections::HashMap::new(),
                    )
                    .ok()
                    .and_then(|model| ArrayCalculator::new(model).calculate_all().ok())
                    .and_then(|model| model.scalars.get("s.x").and_then(|s| s.value));
                    (!got.is_some_and(|n| (n - expected).abs() < 1e-9))
                        .then(|| format!("{name}: {formula} gave {got:?}, expected {expected}"))
                })
                .collect()
        }

        #[test]
        fn a_case_that_differs_or_does_not_calculate_is_reported() {
            let model = "_forge_version: \"5.3.0\"\nd:\n  t: [\"\"]\n";
            assert_eq!(
                wrong(model, &[("a", "=COUNTA(d.t)", 2.0), ("b", "=nothing", 0.0)]),
                [
                    "a: =COUNTA(d.t) gave Some(1.0), expected 2",
                    "b: =nothing gave None, expected 0"
                ]
            );
        }

        /// Model A: t is "", apple, Banana, x; k is "", apple, "", ""
        #[test]
        fn an_empty_text_among_words() {
            let model = "_forge_version: \"5.3.0\"\nd:\n  t: [\"\", \"apple\", \"Banana\", \"x\"]\n  v: [10, 20, 30, 40]\n  k: '=IF(v > 25, \"\", t)'\n";
            let cases = [
                ("C1", "=COUNTIF(d.t,\"*\")", 4.0),
                ("C2", "=COUNTIF(d.t,\"?*\")", 3.0),
                ("C3", "=COUNTIF(d.t,\"?\")", 1.0),
                ("C4", "=COUNTIF(d.t,\"<>\")", 4.0),
                ("C5", "=COUNTIF(d.t,\"\")", 1.0),
                ("C8", "=COUNTIF(d.t,\">=a\")", 3.0),
                ("C9", "=COUNTIF(d.t,\"*a*\")", 2.0),
                ("C11", "=COUNTIFS(d.t,\"*\",d.v,\">15\")", 3.0),
                ("C12", "=COUNTIFS(d.t,\"?*\",d.v,\"<30\")", 1.0),
                ("C13", "=COUNTIFS(d.t,\"\",d.v,10)", 1.0),
                ("C14", "=SUMIF(d.t,\"*\",d.v)", 100.0),
                ("C15", "=SUMIF(d.t,\"?*\",d.v)", 90.0),
                ("C16", "=SUMIF(d.t,\"<>\",d.v)", 100.0),
                ("C17", "=AVERAGEIF(d.t,\"*\",d.v)", 25.0),
                ("C18", "=AVERAGEIF(d.t,\"?*\",d.v)", 30.0),
                ("C19", "=MATCH(\"*\",d.t,0)", 1.0),
                ("C20", "=MATCH(\"?*\",d.t,0)", 2.0),
                ("C22", "=XLOOKUP(\"*\",d.t,d.v,-1,2)", 10.0),
                ("C23", "=XLOOKUP(\"?*\",d.t,d.v,-1,2)", 20.0),
                ("C24", "=IF(ISBLANK(INDEX(d.t,1)),1,0)", 0.0),
                ("C25", "=IF(ISTEXT(INDEX(d.t,1)),1,0)", 1.0),
                ("C25b", "=LEN(INDEX(d.t,1))", 0.0),
                ("C26", "=COUNTA(d.t)", 4.0),
                ("C26b", "=COUNTBLANK(d.t)", 1.0),
                ("C27", "=COUNTIF(d.k,\"*\")", 4.0),
                ("C28", "=COUNTIF(d.k,\"?*\")", 1.0),
                ("C29", "=COUNTBLANK(d.k)", 3.0),
                ("C30", "=COUNTA(d.k)", 4.0),
                ("C31", "=SUMIF(d.k,\"<>\",d.v)", 100.0),
                ("C32", "=SUMIF(d.k,\"\",d.v)", 80.0),
            ];
            assert_eq!(wrong(model, &cases), Vec::<String>::new());
        }

        /// Model B: every cell ""
        #[test]
        fn every_cell_an_empty_text() {
            let model = "_forge_version: \"5.3.0\"\nb:\n  t: [\"\", \"\", \"\"]\n  v: [1, 2, 3]\n";
            let cases = [
                ("C33", "=COUNTIF(b.t,\"*\")", 3.0),
                ("C34", "=COUNTIF(b.t,\"?*\")", 0.0),
                ("C35", "=COUNTBLANK(b.t)", 3.0),
                ("C36", "=COUNTA(b.t)", 3.0),
                ("C37", "=SUMIF(b.t,\"*\",b.v)", 6.0),
                ("C38", "=IFERROR(AVERAGEIF(b.t,\"?*\",b.v),-1)", -1.0),
                ("C39", "=IFERROR(MATCH(\"?*\",b.t,0),-1)", -1.0),
                ("C40", "=COUNTIF(b.t,\"<>\")", 3.0),
                ("C41", "=IF(ISBLANK(INDEX(b.t,3)),1,0)", 0.0),
            ];
            assert_eq!(wrong(model, &cases), Vec::<String>::new());
        }

        /// Model C: "" first and last
        #[test]
        fn an_empty_text_first_and_last() {
            let model = "_forge_version: \"5.3.0\"\nc:\n  t: [\"\", \"a\", \"b\", \"\"]\n  v: [1, 2, 3, 4]\n";
            let cases = [
                ("C42", "=COUNTIF(c.t,\"*\")", 4.0),
                ("C43", "=COUNTIF(c.t,\"\")", 2.0),
                ("C44", "=SUMIF(c.t,\"\",c.v)", 5.0),
                ("C45", "=MATCH(\"*\",c.t,0)", 1.0),
                ("C46", "=MATCH(\"?*\",c.t,0)", 2.0),
                ("C47", "=XLOOKUP(\"?*\",c.t,c.v,-1,2)", 2.0),
                ("C48", "=COUNTIFS(c.t,\"*\",c.t,\"<>\")", 4.0),
                ("C49", "=COUNTIF(c.t,\">=a\")", 2.0),
                ("C50", "=AVERAGEIF(c.t,\"<>\",c.v)", 2.5),
            ];
            assert_eq!(wrong(model, &cases), Vec::<String>::new());
        }
    }

    /// A text criterion compares text with text, ignoring case; a number
    /// never meets it (`LibreOffice` Calc 24.2 counts 4, 3, 4, 1 and 0)
    #[test]
    fn text_compares_with_text() {
        use crate::core::array_calculator::evaluator::tests::{
            is_exactly_in, sweep_number, sweep_table,
        };
        for (criterion, count) in [
            (">b", 4.0),
            (">=banana", 3.0),
            ("<c", 4.0),
            ("<=apple", 1.0),
        ] {
            assert_exact!(
                sweep_number(&format!("COUNTIF(t.nm, \"{criterion}\")")),
                count,
                "{criterion}"
            );
        }
        is_exactly_in("COUNTIF(t.pr, \">b\")", &sweep_table(), 0.0);
    }
}
