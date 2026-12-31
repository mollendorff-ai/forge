//! What a scalar formula's value is: a number, a date, a logical value or
//! text that spells a number (ADR-060 and its addendum of 2026-12-13). The
//! number is what arithmetic reads; the kind is what `=`, the IS functions,
//! a criterion and an aggregate of a reference read, as in a cell of Excel.

use super::evaluator::{self, Value};
use crate::error::{ForgeError, ForgeResult};
use crate::types::ScalarKind;

/// A scalar formula's value as the model holds it
#[derive(Debug, PartialEq)]
pub(super) struct Held {
    /// What arithmetic reads: the number, a date's day number, 1 or 0 for
    /// TRUE or FALSE, the number a text spells
    pub number: f64,
    /// Whether it is a date (ADR-060)
    pub is_date: bool,
    pub kind: ScalarKind,
}

impl Held {
    /// The value of a scalar's formula, an array of one value being that
    /// value. A date stays a date (ADR-060), TRUE or FALSE a logical value,
    /// and text that reads as a number (`"5"`, a date written loosely) text;
    /// other text, and text past the largest number (`"1e999"`, #VALUE! in
    /// Excel), is refused, as a scalar holds no other text. A formula never
    /// gives an empty cell: it gives 0 (ADR-059).
    pub(super) fn of(result: &Value) -> ForgeResult<Self> {
        let single = match result {
            Value::Array(items) => items.first().unwrap_or(result),
            other => other,
        };
        let held = |number, is_date, kind| Self {
            number,
            is_date,
            kind,
        };
        match single {
            Value::Boolean(b) => {
                return Ok(held(f64::from(u8::from(*b)), false, ScalarKind::Logical))
            },
            Value::Text(text) => {
                if let Some(serial) = evaluator::excel_date_serial(text) {
                    return Ok(held(serial, true, ScalarKind::Number));
                }
                if let Some(number) = single.as_number().filter(|n| n.is_finite()) {
                    return Ok(held(number, false, ScalarKind::Text(text.clone())));
                }
                // "26%" is text in its cell, though a function's argument
                // reads it as a number
                return Err(no_number());
            },
            _ => {},
        }
        single
            .as_cell_number()
            .filter(|n| n.is_finite())
            .map(|n| held(n, false, ScalarKind::Number))
            .ok_or_else(no_number)
    }
}

/// What a formula whose result a scalar cannot hold is refused with
fn no_number() -> ForgeError {
    ForgeError::Eval("result is not a number".to_string())
}

/// Blind cases of E-SCALAR-KEEPS-ITS-LOGICAL-VALUE and
/// E-SCALAR-LOGICAL-CRITERION, as a fresh agent wrote them (Sonnet 5.5,
/// 2026-12-13) from the two roadmap items, their decision and Excel's pages
/// alone, without the code: the helper scalars of section `s` (and the
/// columns of `t`), the formula of `s.out`, Excel's figure (`None` for an
/// error) and where the figure comes from. The three of its cases that
/// fail, each held by another item, are tests of their own below
#[cfg(test)]
const BLIND: [(&str, &str, Option<f64>, &str); 43] = [
    (
        r"sales: 120; hit: =sales>100",
        r"IF(hit = TRUE, 1, 0)",
        Some(1.0),
        r"Excel: a comparison gives a logical, and TRUE=TRUE is TRUE",
    ),
    (
        r"sales: 120; hit: =sales>100",
        r"IF(hit = 1, 1, 0)",
        Some(0.0),
        r"Excel: a logical never equals a number under =",
    ),
    (
        r"sales: 120; hit: =sales>100",
        r"IF(hit <> 1, 1, 0)",
        Some(1.0),
        r"Excel: TRUE<>1 is TRUE",
    ),
    (
        r"sales: 120; hit: =sales>100",
        r"hit + 1",
        Some(2.0),
        r"Excel arithmetic reads TRUE as 1",
    ),
    (
        r"sales: 120; miss: =sales<100",
        r"miss + 1",
        Some(1.0),
        r"Excel arithmetic reads FALSE as 0",
    ),
    (
        r"sales: 120; miss: =sales<100",
        r"IF(miss = FALSE, 1, 0)",
        Some(1.0),
        r"Excel: FALSE=FALSE is TRUE",
    ),
    (
        r"sales: 120; miss: =sales<100",
        r"IF(miss = 0, 1, 0)",
        Some(0.0),
        r"Excel: FALSE=0 is FALSE",
    ),
    (
        r"sales: 120; hit: =sales>100",
        r"SUM(hit, 10)",
        Some(10.0),
        r"SUM page: a logical in a reference is ignored",
    ),
    (
        r"sales: 120; hit: =sales>100",
        r"COUNT(hit)",
        Some(0.0),
        r"COUNT page: a logical in a reference is not counted",
    ),
    (
        r"sales: 120; hit: =sales>100",
        r"COUNTA(hit)",
        Some(1.0),
        r"COUNTA counts any non-empty cell, TRUE included",
    ),
    (
        r"sales: 120; hit: =sales>100",
        r"AVERAGE(hit, 4)",
        Some(4.0),
        r"AVERAGE page: a logical in a reference is ignored",
    ),
    (
        r"sales: 120; hit: =sales>100",
        r"MAX(hit, 3)",
        Some(3.0),
        r"MAX page: a logical in a reference is ignored",
    ),
    (
        r"sales: 120; hit: =sales>100",
        r"MIN(hit, 3)",
        Some(3.0),
        r"MIN: TRUE is ignored, not read as 1",
    ),
    (
        r"sales: 120; hit: =sales>100",
        r"MAX(hit)",
        Some(0.0),
        r"MAX of a reference with no numbers is 0",
    ),
    (
        r"sales: 120; hit: =sales>100",
        r"PRODUCT(hit, 7)",
        Some(7.0),
        r"PRODUCT: a logical in a reference is ignored",
    ),
    (
        r"sales: 120; hit: =sales>100",
        r"IF(ISLOGICAL(hit), 1, 0)",
        Some(1.0),
        r"Excel ISLOGICAL of a cell holding TRUE",
    ),
    (
        r"sales: 120; hit: =sales>100",
        r"IF(ISNUMBER(hit), 1, 0)",
        Some(0.0),
        r"Excel ISNUMBER of TRUE is FALSE",
    ),
    (
        r"sales: 120; hit: =sales>100",
        r"N(hit)",
        Some(1.0),
        r"N page: TRUE gives 1",
    ),
    (
        r"sales: 120; hit: =sales>100",
        r"TYPE(hit)",
        Some(4.0),
        r"TYPE page: logical is 4",
    ),
    (
        r"sales: 120; hit: =sales>100; flag2: =NOT(hit)",
        r"IF(flag2 = FALSE, 1, 0)",
        Some(1.0),
        r"Chain: NOT(TRUE) is FALSE and stays logical",
    ),
    (
        r"sales: 120; hit: =sales>100; miss: =sales<100; both: =AND(hit, NOT(miss)); any: =OR(miss, miss)",
        r"IF(both, 1, 0) + IF(any, 10, 0)",
        Some(1.0),
        r"AND(TRUE,TRUE)=TRUE, OR(FALSE,FALSE)=FALSE",
    ),
    (
        r"sales: 120; hit: =sales>100; a: =hit; b: =a",
        r"IF(ISLOGICAL(b), 1, 0) + b + b",
        Some(3.0),
        r"A chain of references keeps TRUE, and TRUE+TRUE=2",
    ),
    (
        r"sales: 120; hit: =sales>100",
        r#"LEN(hit & "x")"#,
        Some(5.0),
        r#"Concatenation prints TRUE, so "TRUEx" has 5 characters"#,
    ),
    (
        r"sales: 120; miss: =sales<100",
        r#"LEN(miss & "")"#,
        Some(5.0),
        r#""FALSE" has 5 characters"#,
    ),
    (
        r#"sales: 120; code: ="5""#,
        r"code + 1",
        Some(6.0),
        r"Excel coerces typed numeric text in arithmetic",
    ),
    (
        r#"sales: 120; code: ="5""#,
        r"IF(code = 5, 1, 0)",
        Some(0.0),
        r#"Excel: text "5" is not equal to number 5"#,
    ),
    (
        r#"sales: 120; code: ="5""#,
        r#"IF(code = "5", 1, 0)"#,
        Some(1.0),
        r#"Excel: "5"="5""#,
    ),
    (
        r#"sales: 120; code: ="5""#,
        r"IF(ISTEXT(code), 1, 0) + N(code) + TYPE(code)",
        Some(3.0),
        r"ISTEXT is TRUE (1), N of text is 0, TYPE of text is 2",
    ),
    (
        r#"sales: 120; code: ="5""#,
        r"SUM(code, 10) + COUNT(code)",
        Some(10.0),
        r"SUM and COUNT ignore text in a reference",
    ),
    (
        r#"sales: 120; code: ="5""#,
        r"VALUE(code) + LEN(code)",
        Some(6.0),
        r#"VALUE("5")=5, LEN=1"#,
    ),
    (
        r#"sales: 120; code: ="05""#,
        r"code + LEN(code)",
        Some(7.0),
        r#""05" coerces to 5, and LEN is 2"#,
    ),
    (
        r#"sales: 120; code: ="05""#,
        r#"IF(code = "5", 1, 0)"#,
        Some(0.0),
        r#"Text comparison is not numeric: "05" differs from "5""#,
    ),
    (
        r#"sales: 120; code: ="1E3""#,
        r"code + 1",
        Some(1001.0),
        r#"Excel reads "1E3" as 1000"#,
    ),
    (
        r#"sales: 120; code: ="-2""#,
        r"code * 3",
        Some(-6.0),
        r#"Coercion of "-2""#,
    ),
    (
        r#"sales: 120; code: ="5""#,
        r"IF(AND(code), 1, 0)",
        None,
        r"AND ignores text in a reference, and with no logicals gives #VALUE!",
    ),
    (
        r#"sales: 120; hit: =sales>100; code: ="5""#,
        r"IF(hit = code, 1, 0)",
        Some(0.0),
        r"A logical never equals text",
    ),
    (
        r"t.b2 = [TRUE, 1, FALSE, 0, TRUE]; want: =TRUE",
        r"COUNTIF(t.b2, want)",
        Some(2.0),
        r"Decision 2, and Excel's cell holding TRUE",
    ),
    (
        r"t.b2 = [TRUE, 1, FALSE, 0, TRUE]; want: =1",
        r"COUNTIF(t.b2, want)",
        Some(1.0),
        r"Criterion 1 meets the number 1, not TRUE",
    ),
    (
        r"t.b2 = [TRUE, 1, FALSE, 0, TRUE]; want: =FALSE",
        r"COUNTIF(t.b2, want)",
        Some(1.0),
        r"The FALSE criterion meets only FALSE, not 0",
    ),
    (
        r"t.b2 = [TRUE, 1, FALSE, 0, TRUE]; t.n = [10, 20, 30, 40, 50]; want: =TRUE",
        r"SUMIF(t.b2, want, t.n)",
        Some(60.0),
        r"10+50, the two TRUE rows",
    ),
    (
        r"t.b2 = [TRUE, 1, FALSE, 0, TRUE]; t.n = [10, 20, 30, 40, 50]; want: =TRUE",
        r"AVERAGEIF(t.b2, want, t.n)",
        Some(30.0),
        r"(10+50)/2",
    ),
    (
        r"t.b2 = [TRUE, 1, FALSE, 0, TRUE]; want: =TRUE; w2: =sales>100",
        r"COUNTIFS(t.b2, want) + COUNTIF(t.b2, w2)",
        Some(4.0),
        r"Both criteria meet the 2 TRUE cells (a comparison result as the criterion)",
    ),
    (
        r#"t.c = [5, "5", 6]; code: ="5""#,
        r"COUNTIF(t.c, code)",
        Some(2.0),
        r#"COUNTIF criterion "5" meets both the number 5 and the text "5" (unsure)"#,
    ),
];

#[cfg(test)]
mod tests {
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::ParsedModel;

    fn model(body: &str) -> ParsedModel {
        let text = format!("_forge_version: \"5.4.0\"\n{body}");
        crate::parser::parse_model_text("m.yaml", &text, &std::collections::HashMap::new()).unwrap()
    }

    fn calculated(body: &str) -> ParsedModel {
        ArrayCalculator::new(model(body)).calculate_all().unwrap()
    }

    /// Text that VALUE reads and no plain number is not held as that number:
    /// in Excel `TEXT(0.256, "0%")` is the text 26%, which SUM of the cell
    /// skips and ISNUMBER denies. A scalar holds no such text, so it is
    /// refused (a code review found it held as 0.26)
    #[test]
    fn formatted_text_is_not_held_as_a_number() {
        for formula in [
            "TEXT(0.256, \"0%\")",
            "TEXT(1234.56, \"$#,##0\")",
            "LEFT(\"1,000 units\", 5)",
            "\"(5)\"",
            "\"12:30\"",
        ] {
            let body = format!("a:\n  x: {{formula: '={formula}'}}\n");
            let refused = ArrayCalculator::new(model(&body)).calculate_all();
            let message = refused.unwrap_err().to_string();
            assert!(
                message.contains("result is not a number"),
                "{formula}: {message}"
            );
        }
    }

    /// Each kind of result, and an array of one value as that value
    #[test]
    fn each_result_is_held_as_its_kind() {
        use super::Held;
        use crate::core::array_calculator::evaluator::Value;
        use crate::types::ScalarKind;
        let text = |t: &str| Value::Text(t.to_string());
        let of = |v: &Value| Held::of(v).map_err(|e| e.to_string());
        let held = |number, is_date, kind| {
            Ok(Held {
                number,
                is_date,
                kind,
            })
        };
        assert_eq!(
            of(&Value::Array(vec![Value::Boolean(true)].into())),
            held(1.0, false, ScalarKind::Logical)
        );
        assert_eq!(
            of(&Value::Boolean(false)),
            held(0.0, false, ScalarKind::Logical)
        );
        assert_eq!(
            of(&text("2026-01-31")),
            held(46053.0, true, ScalarKind::Number)
        );
        assert_eq!(
            of(&text("5")),
            held(5.0, false, ScalarKind::Text("5".to_string()))
        );
        // A date written loosely is text in Excel, read as its day number
        assert_eq!(
            of(&text("2026-1-31")),
            held(46053.0, false, ScalarKind::Text("2026-1-31".to_string()))
        );
        // Text past the largest number is no number: #VALUE! in Excel
        assert_eq!(
            of(&text("1e999")),
            Err("Formula evaluation error: result is not a number".to_string())
        );
        assert_eq!(of(&Value::Null), held(0.0, false, ScalarKind::Number));
        assert_eq!(
            of(&text("abc")),
            Err("Formula evaluation error: result is not a number".to_string())
        );
    }

    /// E-SCALAR-KEEPS-ITS-LOGICAL-VALUE, the audit's model word for word.
    /// Each figure is Excel's by its rules and Gnumeric 1.12's on
    /// recalculating Forge's own workbook (`forge export`, then
    /// `ssconvert -S --recalc`): a comparison gives a logical value and
    /// TRUE = TRUE is TRUE; ISLOGICAL and ISTEXT of a cell holding TRUE or
    /// ="5" are TRUE; Excel's SUM and COUNT pages: in a reference, logical
    /// values and text are ignored, so `SUM(hit, 10)` is 10 and `COUNT(hit)`
    /// 0. Forge gave `hit_is_true` 0, `code_is_5text` 0, `sum_hit` 11,
    /// `count_hit` 1, `isl` 0 and `ist` 0.
    #[test]
    fn a_scalar_keeps_its_logical_value_and_its_text() {
        let done = calculated(
            "inputs:\n  sales: {value: 120}\n\
             outputs:\n\
             \x20 hit: {formula: \"=sales > 100\"}\n\
             \x20 code: {formula: '=\"5\"'}\n\
             \x20 hit_is_true: {formula: \"=IF(hit = TRUE, 1, 0)\"}\n\
             \x20 code_is_5text: {formula: '=IF(code = \"5\", 1, 0)'}\n\
             \x20 sum_hit: {formula: \"=SUM(hit, 10)\"}\n\
             \x20 count_hit: {formula: \"=COUNT(hit)\"}\n\
             \x20 isl: {formula: \"=IF(ISLOGICAL(hit), 1, 0)\"}\n\
             \x20 ist: {formula: \"=IF(ISTEXT(code), 1, 0)\"}\n",
        );
        let value = |name: &str| done.scalars[&format!("outputs.{name}")].value;
        assert_eq!(
            [
                "hit_is_true",
                "code_is_5text",
                "sum_hit",
                "count_hit",
                "isl",
                "ist"
            ]
            .map(value),
            [1.0, 1.0, 10.0, 0.0, 1.0, 1.0].map(Some)
        );
        // Arithmetic still reads TRUE as 1 and "5" as 5, as Excel does
        let plus = calculated(
            "outputs:\n\
             \x20 hit: {formula: \"=1 < 2\"}\n\
             \x20 code: {formula: '=\"5\"'}\n\
             \x20 sum: {formula: \"=hit + code\"}\n",
        );
        assert_eq!(plus.scalars["outputs.sum"].value, Some(6.0));
    }

    /// E-LET-NAME-TYPED's case: a model scalar flag TRUE is left out of
    /// SUM(flag, 1), a reference (Excel's SUM page): 1, where Forge gave 2
    #[test]
    fn a_model_flag_is_still_left_out_of_sum() {
        let done = calculated(
            "s:\n\
             \x20 flag: {formula: \"=TRUE\"}\n\
             \x20 sum: {formula: \"=SUM(flag, 1)\"}\n",
        );
        assert_eq!(done.scalars["s.sum"].value, Some(1.0));
    }

    /// E-SCALAR-LOGICAL-CRITERION: a scalar that holds TRUE, given as a
    /// criterion, meets the TRUE cells. Excel's COUNTIF page: a criterion
    /// matches the cells equal to it, and TRUE equals only TRUE; with b2
    /// [TRUE, 1, FALSE, 0, TRUE] that is 2 (Forge gave 1, the number 1 only),
    /// and SUMIF of v [1, 2, 4, 8, 16] over the same cells 1 + 16 = 17. A
    /// data column holds one kind, so b2 is a formula column
    #[test]
    fn a_scalar_that_holds_true_as_a_criterion_meets_the_true_cells() {
        let done = calculated(
            "t:\n  n: [1, 2, 3, 4, 5]\n  v: [1, 2, 4, 8, 16]\n\
             \x20 b2: \"=CHOOSE(n, TRUE, 1, FALSE, 0, TRUE)\"\n\
             s:\n\
             \x20 want: {formula: \"=TRUE\"}\n\
             \x20 count: {formula: \"=COUNTIF(t.b2, want)\"}\n\
             \x20 sum: {formula: \"=SUMIF(t.b2, want, t.v)\"}\n",
        );
        assert_eq!(done.scalars["s.count"].value, Some(2.0));
        assert_eq!(done.scalars["s.sum"].value, Some(17.0));
    }

    /// The model of a blind case: `t.x = [..]` a column of `t` (a column of
    /// more than one kind written as a formula column, as a data column
    /// holds one kind), `name: =formula` a formula scalar and `name: 120` a
    /// value, all in section `s`, beside `out`
    fn blind_model(scalars: &str, formula: &str) -> String {
        use std::fmt::Write;
        let quoted = |f: &str| format!("'{}'", f.replace('\'', "''"));
        let mut table = String::new();
        let mut section = String::new();
        for part in scalars.split("; ") {
            if let Some((column, items)) = part.strip_prefix("t.").and_then(|p| p.split_once(" = "))
            {
                let items = items.trim_matches(['[', ']']);
                if items.split(", ").all(|i| i.parse::<f64>().is_ok()) {
                    let _ = writeln!(table, "  {column}: [{items}]");
                } else {
                    let count = items.split(", ").count();
                    let rows: Vec<String> = (1..=count).map(|i| i.to_string()).collect();
                    let _ = writeln!(table, "  k_{column}: [{}]", rows.join(", "));
                    let choose = format!("=CHOOSE(k_{column}, {items})");
                    let _ = writeln!(table, "  {column}: {}", quoted(&choose));
                }
            } else {
                let (name, value) = part.split_once(": ").unwrap_or_default();
                let entry = if value.starts_with('=') {
                    format!("{{formula: {}}}", quoted(value))
                } else {
                    format!("{{value: {value}}}")
                };
                let _ = writeln!(section, "  {name}: {entry}");
            }
        }
        if !section.contains("  sales:") {
            section.push_str("  sales: {value: 120}\n");
        }
        let table = if table.is_empty() {
            String::new()
        } else {
            format!("t:\n{table}")
        };
        format!(
            "{table}s:\n{section}  out: {{formula: {}}}\n",
            quoted(&format!("={formula}"))
        )
    }

    /// What `s.out` calculates to in a blind case's model, `None` for an
    /// error
    fn blind_figure(scalars: &str, formula: &str) -> Option<f64> {
        crate::parser::parse_model_text(
            "m.yaml",
            &format!(
                "_forge_version: \"5.4.0\"\n{}",
                blind_model(scalars, formula)
            ),
            &std::collections::HashMap::new(),
        )
        .ok()
        .and_then(|m| ArrayCalculator::new(m).calculate_all().ok())
        .and_then(|done| done.scalars["s.out"].value)
    }

    #[test]
    fn blind_cases_of_a_scalars_kind() {
        let got: Vec<(&str, Option<f64>, &str)> = super::BLIND
            .iter()
            .map(|(scalars, formula, _, source)| {
                (*formula, blind_figure(scalars, formula), *source)
            })
            .collect();
        let expected: Vec<(&str, Option<f64>, &str)> = super::BLIND
            .iter()
            .map(|(_, formula, figure, source)| (*formula, *figure, *source))
            .collect();
        assert_eq!(got, expected);
    }

    /// A blind case, as the agent wrote it: its figure is its model's
    fn blind_case_holds(case: (&str, &str, Option<f64>, &str)) {
        let (scalars, formula, figure, source) = case;
        assert_eq!(
            (formula, blind_figure(scalars, formula), source),
            (formula, figure, source)
        );
    }

    /// A blind case held by E-NUMERIC-TEXT-ORDERED-AS-A-NUMBER (#823): text
    /// is above every number in Excel's order
    #[test]
    fn blind_case_held_by_e_numeric_text_ordered_as_a_number() {
        blind_case_holds((
            r#"sales: 120; code: ="5""#,
            r"IF(code > 1000, 1, 0)",
            Some(1.0),
            r"Excel orders text above every number",
        ));
    }

    /// A blind case held by E-LOGICAL-TYPED-TEXT: text as IF's condition is
    /// #VALUE! (the maintainer's Excel, `IF("1",1,2)`)
    #[test]
    fn blind_case_held_by_e_logical_typed_text() {
        blind_case_holds((
            r#"sales: 120; code: ="0""#,
            r"IF(code, 1, 0)",
            None,
            r"IF with text as the condition gives #VALUE! (unsure)",
        ));
    }

    /// A blind case held by E-PADDED-NUMERIC-TEXT: text with a space before
    /// its number (the agent marked it unsure)
    #[test]
    fn blind_case_held_by_e_padded_numeric_text() {
        blind_case_holds((
            r#"sales: 120; code: =" 5""#,
            r"code + 1",
            Some(6.0),
            r"Excel trims leading spaces when it coerces text (unsure)",
        ));
    }
}
