//! Arguments typed in a formula, as Excel reads them in its value lists.
//!
//! `SUM`, `COUNT`, `AVERAGE`, `NPV` and the other functions that take a list
//! of values count a logical value or a number written as text when it is
//! typed into the list: `SUM(1, TRUE, "5")` is 7. Only in a reference or an
//! array are logical values and text left out (Excel's documentation of
//! `SUM`, `COUNT` and `STDEV`; roadmap E-TYPED-LOGICAL-AND-TEXT-ARGS).

use super::{Expr, Value};

/// Whether `arg` is typed into the list rather than a reference to cells.
///
/// A name (a scalar, a column, a `LET` name) is a reference, and so is what
/// `INDEX`, `OFFSET`, `INDIRECT` and `XLOOKUP` give, or one row of a column
/// (`t.a[2]`). `IF`, `IFS`, `CHOOSE`, `SWITCH` and `LET` give one of their
/// arguments, as Excel hands on a reference: typed only when every argument
/// they may give is. Anything else (a literal, an operation) is typed.
pub fn is_typed(arg: &Expr) -> bool {
    match arg {
        Expr::Reference(_) | Expr::ArrayIndex { .. } | Expr::Range { .. } => false,
        Expr::FunctionCall { name, args } => match name.as_str() {
            "INDEX" | "OFFSET" | "INDIRECT" | "XLOOKUP" => false,
            "IF" | "IFS" | "CHOOSE" | "SWITCH" => args.iter().skip(1).all(is_typed),
            "LET" => args.last().is_none_or(is_typed),
            _ => true,
        },
        _ => true,
    }
}

/// The number a typed logical value or text stands for: TRUE 1, FALSE 0,
/// and text as `VALUE` reads it (`"5"`, `" 5 "`, `"50%"`, `"$5"`, a date).
/// `None` for text that is no number, and for any other value.
pub fn typed_number(value: &Value) -> Option<f64> {
    match value {
        Value::Boolean(b) => Some(f64::from(u8::from(*b))),
        Value::Text(text) => super::text::convert::read_number(text),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    //! Expected figures are Excel's, by its documentation of each function
    //! (a logical value or a text representation of a number typed into the
    //! list is counted), worked by hand here; `LibreOffice` 24.2 gives the same
    //! for the logical values (`SUM(1, TRUE)` 2, `COUNT(1, TRUE, "5")` 3,
    //! `NPV(0.1, FALSE, 100)` 82.644628). Gnumeric 1.12 leaves both out.

    use super::super::tests::{eval, table};
    use super::super::EvalContext;
    use super::*;
    use crate::core::array_calculator::parser::Reference;

    fn number(formula: &str) -> Option<f64> {
        let ctx = table(&[("b", vec![Value::Boolean(true), Value::Number(2.0)])]);
        match eval(formula, &ctx) {
            Ok(Value::Number(n)) => Some(n),
            _ => None,
        }
    }

    fn close(formula: &str, expected: f64) {
        let got = number(formula);
        assert!(
            got.is_some_and(|n| (n - expected).abs() < 1e-9),
            "{formula}: {got:?}, expected {expected}"
        );
    }

    #[test]
    fn the_four_cases_of_the_item_give_excels_figures() {
        // -1000/1.1 + 1/1.1^2 + 500/1.1^3 + 700/1.1^4, by hand
        let npv = -1000.0 / 1.1 + 1.0 / 1.21 + 500.0 / 1.331 + 700.0 / 1.4641;
        close("NPV(0.1, -1000, TRUE, 500, \"700\")", npv);
        close("NPV(0.1, -1000, TRUE, 500, \"700\")", -54.497_643_603_579);
        close("SUM(1, TRUE, \"5\")", 7.0);
        close("SUM(1, TRUE)", 2.0);
        close("COUNT(1, TRUE, \"5\")", 3.0);
    }

    // Blind cases (ADR-090): written by a fresh agent from the item and
    // Excel's documentation alone, each figure worked by hand
    #[test]
    fn typed_logical_values_count_as_1_and_0() {
        close("SUM(1, FALSE)", 1.0);
        close("SUM(TRUE)", 1.0);
        close("SUM(FALSE)", 0.0);
        close("SUM(TRUE, TRUE, TRUE)", 3.0);
        close("SUM(1=1, 2)", 3.0);
        close("SUM(1=2, 2)", 2.0);
        close("SUM(-TRUE, 5)", 4.0);
        close("COUNT(TRUE)", 1.0);
        close("COUNT(FALSE)", 1.0);
        close("AVERAGE(TRUE, FALSE)", 0.5);
        close("MAX(TRUE)", 1.0);
        close("MAX(-1, TRUE)", 1.0);
        close("MIN(TRUE, FALSE)", 0.0);
        close("PRODUCT(FALSE, 5)", 0.0);
        close("MEDIAN(TRUE, FALSE)", 0.5);
        // values 1 and 0, mean 0.5: (0.25 + 0.25) / 2 and / 1
        close("VAR.P(TRUE, FALSE)", 0.25);
        close("VAR(TRUE, FALSE)", 0.5);
        // 0/1.1 + 100/1.21 and 1/1.1 + 1/1.21
        close("NPV(0.1, FALSE, 100)", 100.0 / 1.21);
        close("NPV(0.1, TRUE, TRUE)", 1.0 / 1.1 + 1.0 / 1.21);
    }

    #[test]
    fn typed_numeric_text_counts_as_its_number() {
        close("SUM(\"5\")", 5.0);
        close("SUM(\" 5 \")", 5.0);
        close("SUM(\"1e3\")", 1000.0);
        close("SUM(\"50%\")", 0.5);
        close("SUM(\"$5\")", 5.0);
        close("SUM(\"(3)\")", -3.0);
        // (2026-01-01 - 1899-12-30) in days
        close("SUM(\"2026-01-01\")", 46023.0);
        close("COUNT(\"5\")", 1.0);
        close("COUNT(\"x\")", 0.0);
        close("COUNT(1, \"x\", TRUE)", 2.0);
        close("COUNT(\" 5 \", \"1e3\", \"50%\")", 3.0);
        // values 1, 1, 4
        close("AVERAGE(1, TRUE, \"4\")", 2.0);
        close("MIN(2, TRUE, \"0.5\")", 0.5);
        close("PRODUCT(TRUE, \"3\", 2)", 6.0);
        close("MEDIAN(1, TRUE, \"9\")", 1.0);
        // values 1, 1, 3: mean 5/3, squares 24/9, / 2, square root
        close("STDEV(1, TRUE, \"3\")", (4.0_f64 / 3.0).sqrt());
        close("STDEV.S(1, TRUE, \"3\")", (4.0_f64 / 3.0).sqrt());
        // -1000/1.1 + 500/1.21 + 700/1.331
        close("NPV(0.1, -1000, 500, \"700\")", 30.052_592_036_063);
        // Excel's NPV page: text that cannot be translated into a number is
        // ignored, so 110 is the first flow: 110/1.1
        close("NPV(0.1, \"x\", 110)", 100.0);
    }

    #[test]
    fn a_reference_to_a_logical_value_or_text_is_still_left_out() {
        let mut ctx = EvalContext::new();
        ctx.scalars.insert("flag".to_string(), Value::Boolean(true));
        ctx.scalars
            .insert("five".to_string(), Value::Text("5".to_string()));
        for (formula, expected) in [
            ("SUM(flag, 1)", 1.0),
            ("SUM(five, 1)", 1.0),
            ("COUNT(flag, five, 1)", 1.0),
            ("NPV(0.1, flag, 110)", 100.0),
            ("SUM(INDEX(t.b, 1), 1)", 1.0),
            ("SUM(t.b[0], 1)", 1.0),
            // CHOOSE and IF hand on the reference they choose
            ("SUM(CHOOSE(1, flag), 1)", 1.0),
            ("SUM(IF(1 > 0, flag, 0), 1)", 1.0),
            ("SUM(IF(1 > 0, five, 0), 1)", 1.0),
            ("SUM(IF(1 > 0, TRUE, 0), 1)", 2.0),
            ("SUM(CHOOSE(2, 0, \"5\"), 1)", 6.0),
            // A LET name is read as a reference (as a model's scalar is)
            ("SUM(LET(x, TRUE, x), 1)", 1.0),
            ("SUM(LET(x, 1, TRUE), 1)", 2.0),
        ] {
            let ctx = if formula.contains("t.b") {
                table(&[("b", vec![Value::Boolean(true), Value::Number(2.0)])])
            } else {
                ctx.clone()
            };
            let got = eval(formula, &ctx);
            assert!(
                matches!(got, Ok(Value::Number(n)) if (n - expected).abs() < 1e-9),
                "{formula}: {got:?}"
            );
        }
    }

    #[test]
    fn an_array_argument_is_no_value_list() {
        // LARGE's first argument is an array: a typed TRUE gives it no
        // number (Excel #NUM!), where a value list would read it as 1
        assert!(eval("LARGE(TRUE, 1)", &EvalContext::new()).is_err());
    }

    #[test]
    fn what_is_typed_and_what_it_stands_for() {
        let name = Expr::Reference(Reference::Scalar("x".to_string()));
        assert!(!is_typed(&name));
        assert!(is_typed(&Expr::Boolean(true)));
        let call = |name: &str| Expr::FunctionCall {
            name: name.to_string(),
            args: vec![],
        };
        assert!(is_typed(&call("IF")));
        assert!(is_typed(&call("LET")));
        for reference in ["INDEX", "OFFSET", "INDIRECT", "XLOOKUP"] {
            assert!(!is_typed(&call(reference)), "{reference}");
        }
        assert!(!is_typed(&Expr::Range {
            start: Box::new(name.clone()),
            end: Box::new(name),
        }));
        assert_eq!(typed_number(&Value::Boolean(false)), Some(0.0));
        assert_eq!(typed_number(&Value::Text("x".to_string())), None);
        assert_eq!(typed_number(&Value::Null), None);
    }
}
