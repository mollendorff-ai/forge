//! Arguments typed in a formula, as Excel reads them in its value lists.
//!
//! `SUM`, `COUNT`, `AVERAGE`, `NPV` and the other functions that take a list
//! of values count a logical value or a number written as text when it is
//! typed into the list: `SUM(1, TRUE, "5")` is 7. Only in a reference or an
//! array are logical values and text left out (Excel's documentation of
//! `SUM`, `COUNT` and `STDEV`; roadmap E-TYPED-LOGICAL-AND-TEXT-ARGS).

use super::operators::values_equal;
use super::{evaluate, EvalContext, Expr, Reference, Value};
use num_traits::ToPrimitive;

/// The names `LET` and `LAMBDA` bound to a typed value, in a context.
pub type TypedNames = std::collections::HashSet<String, foldhash::fast::FixedState>;

impl EvalContext {
    /// Bind `name` to `value`, as `LET` and `LAMBDA` do: typed when what it
    /// was bound to is (see [`is_typed`]), a reference otherwise, whatever
    /// the name held before.
    pub(super) fn bind(&mut self, name: String, value: Value, typed: bool) {
        // An array's logical values are left out, as typed in: in a row
        // formula the name gives one of them, which is no more typed
        if typed && !matches!(value, Value::Array(_)) {
            self.typed_names.insert(name.clone());
        } else {
            self.typed_names.remove(&name);
        }
        self.scalars.insert(name, value);
    }
}

/// Whether `arg` is typed into the list rather than a reference to cells.
///
/// A name (a scalar, a column) is a reference, and so is what `INDEX`,
/// `OFFSET`, `INDIRECT` and `XLOOKUP` give, or one row of a column
/// (`t.a[2]`). A name that `LET` or `LAMBDA` bound is what it was bound to:
/// typed for `LET(x, TRUE, ...)`, a reference for `LET(x, flag, ...)`
/// (roadmap E-LET-NAME-TYPED). `IF`, `IFS`, `CHOOSE`, `SWITCH` and `LET`
/// give one of their arguments, as Excel hands on a reference: typed when
/// the one they gave is (roadmap E-CHOSEN-RESULT-TYPED). Anything else (a
/// literal, an operation) is typed.
pub fn is_typed(arg: &Expr, ctx: &EvalContext) -> bool {
    typed_in(arg, &|name| ctx.typed_names.contains(name), Some(ctx))
}

/// The argument `name` (`IF`, `CHOOSE`, `IFS` or `SWITCH`) gives, found by
/// reading its condition, index or match in `ctx` again: none when it gives
/// none (`IF` with no else gives FALSE), and `None` when that cannot be told
/// (an array, an error).
fn chosen<'a>(name: &str, args: &'a [Expr], ctx: &EvalContext) -> Option<Vec<&'a Expr>> {
    let value = |arg: &Expr| {
        evaluate(arg, ctx)
            .ok()
            .filter(|v| !matches!(v, Value::Array(_)))
    };
    let one = |arg: Option<&'a Expr>| Some(arg.into_iter().collect());
    match name {
        "IF" => one(if value(args.first()?)?.is_truthy() {
            Some(args.get(1)?)
        } else {
            args.get(2)
        }),
        "CHOOSE" => {
            let at = value(args.first()?)?.as_cell_number()?.to_usize()?;
            one(Some(
                args.get(at).filter(|_| (1..args.len()).contains(&at))?,
            ))
        },
        "IFS" => {
            for pair in args.as_chunks::<2>().0 {
                if value(&pair[0])?.is_truthy() {
                    return one(Some(&pair[1]));
                }
            }
            None
        },
        "SWITCH" => {
            let (subject, rest) = args.split_first()?;
            let subject = value(subject)?;
            for pair in rest.as_chunks::<2>().0 {
                if values_equal(&subject, &value(&pair[0])?) {
                    return one(Some(&pair[1]));
                }
            }
            // the default, when there is one
            one(Some(rest.last().filter(|_| !rest.len().is_multiple_of(2))?))
        },
        _ => None,
    }
}

/// The arguments of `IF`, `CHOOSE`, `IFS` or `SWITCH` that may be what it
/// gives: not its condition, index or the values it matches.
fn results<'a>(name: &str, args: &'a [Expr]) -> Vec<&'a Expr> {
    match name {
        "IFS" => args.iter().skip(1).step_by(2).collect(),
        // a result for each match, and the default when there is one
        "SWITCH" => {
            let mut given: Vec<&Expr> = args.iter().skip(2).step_by(2).collect();
            if args.len().is_multiple_of(2) {
                given.extend(args.last());
            }
            given
        },
        _ => args.iter().skip(1).collect(),
    }
}

/// [`is_typed`], with `typed_name` saying which names are bound to a typed
/// value.
///
/// `ctx` is the context the argument is evaluated in, and `None` where a
/// name may be bound by a `LET` or a `LAMBDA` that `ctx` does not hold: the
/// result a call gives is then not read again, and it is typed only when
/// every result it may give is.
fn typed_in(arg: &Expr, typed_name: &dyn Fn(&str) -> bool, ctx: Option<&EvalContext>) -> bool {
    match arg {
        Expr::Reference(Reference::Scalar(name)) => typed_name(name),
        Expr::Reference(_) | Expr::ArrayIndex { .. } | Expr::Range { .. } => false,
        Expr::FunctionCall { name, args } => match name.to_uppercase().as_str() {
            "INDEX" | "OFFSET" | "INDIRECT" | "XLOOKUP" => false,
            "IF" | "CHOOSE" | "IFS" | "SWITCH" => {
                let name = name.to_uppercase();
                let may_give = results(&name, args);
                // Typed whichever it gives: the choice need not be read
                may_give.iter().all(|arg| typed_in(arg, typed_name, None))
                    || ctx
                        .and_then(|ctx| chosen(&name, args, ctx))
                        .is_some_and(|given| given.iter().all(|arg| typed_in(arg, typed_name, ctx)))
            },
            "LET" => let_typed(args, typed_name),
            _ => true,
        },
        Expr::CallResult { callable, args } => called_typed(callable, args, typed_name),
        _ => true,
    }
}

/// Whether calling `callable` with `args` gives a typed value: a `LAMBDA`
/// written in place gives its body, each parameter typed when its argument
/// is, so `LAMBDA(y, y)(flag)` hands on the reference as `IF` does.
fn called_typed(callable: &Expr, args: &[Expr], outer: &dyn Fn(&str) -> bool) -> bool {
    match callable {
        Expr::FunctionCall { name, args: lambda } if name.eq_ignore_ascii_case("LAMBDA") => {
            lambda.split_last().is_none_or(|(body, params)| {
                let bound: Vec<(&str, bool)> = params
                    .iter()
                    .zip(args)
                    .filter_map(|(param, arg)| match param {
                        Expr::Reference(Reference::Scalar(name)) => {
                            Some((name.as_str(), typed_in(arg, outer, None)))
                        },
                        // refused when the LAMBDA is evaluated
                        _ => None,
                    })
                    .collect();
                typed_in(body, &|name| bound_typed(&bound, outer, name), None)
            })
        },
        _ => true,
    }
}

/// Whether `LET(name1, value1, ..., calculation)` gives a typed value: its
/// calculation is, with each name typed when its value was, each value read
/// with the names bound before it.
fn let_typed(args: &[Expr], outer: &dyn Fn(&str) -> bool) -> bool {
    let Some((calculation, pairs)) = args.split_last() else {
        return true;
    };
    let mut bound: Vec<(&str, bool)> = Vec::new();
    for [bound_name, value] in pairs.as_chunks::<2>().0 {
        let typed = typed_in(value, &|name| bound_typed(&bound, outer, name), None);
        // A name that is no identifier is refused when LET is evaluated
        if let Expr::Reference(Reference::Scalar(name)) = bound_name {
            bound.push((name, typed));
        }
    }
    typed_in(calculation, &|name| bound_typed(&bound, outer, name), None)
}

/// Whether `name` is typed: as the last of `bound` that binds it, or as
/// `outer` says when none does.
fn bound_typed(bound: &[(&str, bool)], outer: &dyn Fn(&str) -> bool, name: &str) -> bool {
    bound
        .iter()
        .rev()
        .find(|(bound_name, _)| *bound_name == name)
        .map_or_else(|| outer(name), |&(_, typed)| typed)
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
    //! list is counted), worked by hand here; `LibreOffice` 26.2 gives the same
    //! for the logical values (`SUM(1, TRUE)` 2, `COUNT(1, TRUE, "5")` 3,
    //! `NPV(0.1, FALSE, 100)` 82.644628). Gnumeric 1.12 leaves both out.

    use super::super::tests::{eval, table};
    use super::super::EvalContext;
    use super::*;
    use crate::core::array_calculator::parser::Reference;

    fn close(formula: &str, expected: f64) {
        let ctx = table(&[("b", vec![Value::Boolean(true), Value::Number(2.0)])]);
        let got = eval(formula, &ctx);
        assert!(
            matches!(got, Ok(Value::Number(n)) if (n - expected).abs() < 1e-9),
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

    fn value_error(formula: &str) {
        let got = eval(formula, &EvalContext::new());
        assert!(
            matches!(&got, Err(e) if e.to_string().contains("#VALUE!")),
            "{formula}: {got:?}"
        );
    }

    // Excel's SUM page: 'If any arguments are error values, or text that
    // cannot be translated into numbers, Excel displays the #VALUE! error';
    // the AVERAGE, MAX, MIN, PRODUCT, MEDIAN and STDEV pages say the same of
    // an argument typed in (roadmap E-TYPED-TEXT-NOT-A-NUMBER)
    #[test]
    fn typed_text_that_is_no_number_is_value_error() {
        for formula in [
            "SUM(\"a\", 1)",
            "SUM(\"\", 1)",
            "LET(x, \"a\", SUM(x, 1))",
            "LAMBDA(x, SUM(x, 1))(\"a\")",
            "AVERAGE(\"a\", 1)",
            "MAX(\"a\", 1)",
            "MIN(\"a\", 5)",
            "PRODUCT(\"a\", 2)",
            "MEDIAN(\"a\", 1, 3)",
            "STDEV(\"a\", 1, 3)",
        ] {
            value_error(formula);
        }
        // COUNT counts numbers and NPV's page ignores such text
        close("COUNT(\"a\", 1)", 1.0);
        close("NPV(0.1, \"a\", 100)", 90.909_090_909_090_9);
        close("SUM(\"5\", 1)", 6.0);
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
            // A LET or LAMBDA name bound to a reference is a reference
            ("SUM(LET(x, 1, TRUE), 1)", 2.0),
            ("LET(y, flag, SUM(y, 1))", 1.0),
            ("LET(y, five, COUNT(y, 1))", 1.0),
            ("LAMBDA(x, SUM(x, 1))(flag)", 1.0),
            ("LET(y, INDEX(t.b, 1), SUM(y, 1))", 1.0),
            // a name bound again to a reference is no longer typed
            ("LET(x, TRUE, LET(x, flag, SUM(x, 1)))", 1.0),
            ("LET(x, TRUE, x, flag, SUM(x, 1))", 1.0),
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

    // Roadmap E-LET-NAME-TYPED. A name that LET or LAMBDA binds to a value
    // is that value, not a cell (Excel's LET page: a name is given 'the
    // result of a calculation'), so a typed TRUE or "700" bound to it counts
    // as it would typed in its place, by the SUM, COUNT and NPV pages. The
    // figures are worked by hand; Excel's own are asked of the maintainer.
    #[test]
    fn a_let_or_lambda_name_bound_to_a_typed_value_is_typed() {
        let mut ctx = EvalContext::new();
        ctx.scalars.insert("flag".to_string(), Value::Boolean(true));
        for (formula, expected) in [
            ("LET(x, TRUE, SUM(x, 1))", 2.0),
            ("LAMBDA(x, SUM(x, 1))(TRUE)", 2.0),
            // -1000/1.1 + 700/1.21
            (
                "LET(n, \"700\", NPV(0.1, -1000, n))",
                -1000.0 / 1.1 + 700.0 / 1.21,
            ),
            ("LET(n, \"700\", COUNT(n, 1))", 2.0),
            ("SUM(LET(x, TRUE, x), 1)", 2.0),
            // bound to a typed name, or to an operation on a reference
            ("LET(x, TRUE, y, x, SUM(y, 1))", 2.0),
            ("LET(x, flag, LET(x, TRUE, SUM(x, 1)))", 2.0),
            ("LET(x, NOT(NOT(flag)), SUM(x, 1))", 2.0),
            ("LET(x, flag = TRUE, SUM(x, 1))", 2.0),
            ("LET(x, TRUE, LAMBDA(y, SUM(y, 1))(x))", 2.0),
            ("LET(x, flag, LAMBDA(y, SUM(y, 1))(x))", 1.0),
            ("LAMBDA(x, y, SUM(x, y))(TRUE, flag)", 1.0),
        ] {
            let got = eval(formula, &ctx);
            assert!(
                matches!(got, Ok(Value::Number(n)) if (n - expected).abs() < 1e-9),
                "{formula}: {got:?}, expected {expected}"
            );
        }
    }

    // Found by the review of E-LET-NAME-TYPED, figures by hand from the same
    // pages: a LAMBDA hands on the reference it is given, as IF does; an
    // array's logical values are left out, in a row formula too (one row of
    // {TRUE;TRUE} is no TRUE typed in); and IFS and SWITCH give only their
    // values and results, not their conditions or the values they match
    #[test]
    fn what_a_name_holds_is_typed_only_where_it_was_typed() {
        let mut ctx = table(&[("b", vec![Value::Boolean(true), Value::Number(2.0)])]);
        ctx.scalars.insert("flag".to_string(), Value::Boolean(true));
        let row = ctx.clone().with_row(0, 2);
        for (formula, ctx, expected) in [
            ("LET(x, LAMBDA(y, y)(flag), SUM(x, 1))", &ctx, 1.0),
            ("SUM(LAMBDA(y, y)(flag), 1)", &ctx, 1.0),
            ("LET(x, LAMBDA(y, y)(TRUE), SUM(x, 1))", &ctx, 2.0),
            ("SUM(LAMBDA(y, z, z)(flag, TRUE), 1)", &ctx, 2.0),
            ("SUM(LAMBDA(y, 1 = 1)(flag), 1)", &ctx, 2.0),
            ("LET(x, {TRUE; TRUE}, SUM(x, 1))", &row, 1.0),
            ("LET(c, flag, SUM(IFS(FALSE, 0, c, TRUE), 1))", &ctx, 2.0),
            ("SUM(IFS(FALSE, 0, TRUE, flag), 1)", &ctx, 1.0),
            ("SUM(SWITCH(3, flag, 5, TRUE), 1)", &ctx, 2.0),
            ("SUM(SWITCH(3, 1, 5, flag, 6, TRUE), 1)", &ctx, 2.0),
            // the matched result is the cell: SWITCH hands it on
            ("SUM(SWITCH(1, 1, flag, TRUE), 1)", &ctx, 1.0),
            ("SUM(SWITCH(2, 1, TRUE, flag), 1)", &ctx, 1.0),
            ("SUM(SWITCH(2, 1, TRUE, 2, flag), 1)", &ctx, 1.0),
        ] {
            let got = eval(formula, ctx);
            assert!(
                matches!(got, Ok(Value::Number(v)) if (v - expected).abs() < 1e-9),
                "{formula}: {got:?}, expected {expected}"
            );
        }
    }

    // Blind cases of E-LET-NAME-TYPED (ADR-090), written by a fresh agent
    // from the item and Excel's documentation of SUM, COUNT, AVERAGE, MAX,
    // MIN and NPV alone, each figure worked by hand, kept as it wrote them.
    // It marked 7, 8, 20, 23, 24 and 39 unsure (NPV's page names no typed
    // logical value; a duplicate name in one LET; a reference passed to a
    // LAMBDA; LET handing on a reference), asked of the maintainer's Excel.
    #[test]
    fn blind_cases_of_a_let_or_lambda_name() {
        let mut ctx = EvalContext::new();
        ctx.scalars.insert("flag".to_string(), Value::Boolean(true));
        ctx.scalars
            .insert("five".to_string(), Value::Text("5".to_string()));
        ctx.scalars.insert("n".to_string(), Value::Number(3.0));
        for (formula, expected) in [
            // A. typed values bound to a name
            ("LET(x, TRUE, SUM(x, 1))", 2.0),
            ("LET(x, FALSE, SUM(x, 1))", 1.0),
            ("LET(x, FALSE, COUNT(x, 1))", 2.0),
            ("LET(x, \"5\", SUM(x, 1))", 6.0),
            ("LET(x, \"abc\", COUNT(x, 1))", 1.0),
            ("LET(x, \"700\", NPV(0.1, -1000, x))", -330.578_512),
            ("LET(x, TRUE, NPV(0.1, x))", 0.909_091),
            ("LET(x, \"abc\", NPV(0.1, -1000, x))", -909.090_909),
            // B. names bound to references
            ("LET(x, flag, SUM(x, 1))", 1.0),
            ("SUM(flag, 1)", 1.0),
            ("LET(x, five, SUM(x, 1))", 1.0),
            ("LET(x, n, SUM(x, 1))", 4.0),
            ("LET(x, flag, MAX(x, -5))", -5.0),
            ("LET(x, five, NPV(0.1, -1000, x))", -909.090_909),
            // C. rebinding, shadowing, name to name
            ("LET(x, TRUE, LET(x, FALSE, COUNT(x, 1)))", 2.0),
            ("LET(x, flag, LET(x, TRUE, SUM(x, 1)))", 2.0),
            ("LET(x, TRUE, LET(x, flag, SUM(x, 1)))", 1.0),
            ("LET(x, TRUE, y, x, SUM(y, 1))", 2.0),
            ("LET(x, flag, y, x, SUM(y, 1))", 1.0),
            ("LET(x, flag, x, TRUE, SUM(x, 1))", 2.0),
            // D. LAMBDA
            ("LAMBDA(x, SUM(x, 1))(TRUE)", 2.0),
            ("LAMBDA(x, y, SUM(x, y))(TRUE, \"5\")", 6.0),
            ("LAMBDA(x, y, SUM(x, y))(TRUE, five)", 1.0),
            ("LAMBDA(x, y, COUNT(x, y))(FALSE, flag)", 1.0),
            // E. other functions and computed values
            ("LET(x, 5, x)", 5.0),
            ("N(LET(x, TRUE, x))", 1.0),
            ("LET(x, TRUE, AVERAGE(x, 3))", 2.0),
            ("LET(x, flag, AVERAGE(x, 3))", 3.0),
            ("LET(x, TRUE, MIN(x, 5))", 1.0),
            ("LET(x, FALSE, MAX(x, -5))", 0.0),
            ("LET(x, flag*1, SUM(x, 1))", 2.0),
            ("LET(x, --five, SUM(x, 1))", 6.0),
            ("LET(x, 1=1, SUM(x, 1))", 2.0),
            ("LET(x, flag, y, x*1, SUM(y, 1))", 2.0),
            // F. IF and CHOOSE giving a name
            ("LET(x, flag, SUM(IF(TRUE, x), 1))", 1.0),
            ("LET(x, TRUE, SUM(IF(TRUE, x), 1))", 2.0),
            ("LET(x, TRUE, SUM(CHOOSE(1, x), 1))", 2.0),
            ("LET(x, five, SUM(CHOOSE(1, x), 1))", 1.0),
            ("SUM(LET(x, flag, x), 1)", 1.0),
        ] {
            let got = eval(formula, &ctx);
            assert!(
                matches!(got, Ok(Value::Number(v)) if (v - expected).abs() < 1e-6),
                "{formula}: {got:?}, expected {expected}"
            );
        }
    }

    // Excel's IF, CHOOSE, IFS and SWITCH pages: each gives the value it chose,
    // and the SUM page counts a logical value typed into the list: the TRUE
    // chosen beside a reference is 1, so the sums are 2, by hand. A reference
    // chosen is left out: 1 (roadmap E-CHOSEN-RESULT-TYPED)
    #[test]
    fn a_typed_result_chosen_beside_a_reference_is_typed() {
        let mut ctx = EvalContext::new();
        ctx.scalars.insert("flag".to_string(), Value::Boolean(true));
        for (formula, expected) in [
            ("SUM(IF(TRUE, TRUE, flag), 1)", 2.0),
            // function names in any case, as the parser takes them
            ("SUM(if(TRUE, TRUE, flag), 1)", 2.0),
            ("SUM(if(FALSE, TRUE, flag), 1)", 1.0),
            ("SUM(choose(1, TRUE, flag), 1)", 2.0),
            ("SUM(switch(1, 1, TRUE, flag), 1)", 2.0),
            ("SUM(ifs(TRUE, TRUE, TRUE, flag), 1)", 2.0),
            ("SUM(let(x, TRUE, x), 1)", 2.0),
            ("SUM(lambda(y, y)(flag), 1)", 1.0),
            ("SUM(lambda(y, y)(TRUE), 1)", 2.0),
            ("SUM(Index({TRUE}, 1), 1)", 1.0),
            ("SUM(CHOOSE(1, TRUE, flag), 1)", 2.0),
            ("SUM(IFS(TRUE, TRUE, TRUE, flag), 1)", 2.0),
            ("SUM(SWITCH(1, 1, TRUE, flag), 1)", 2.0),
            ("SUM(SWITCH(3, 1, flag, TRUE), 1)", 2.0),
            ("SUM(IF(FALSE, TRUE, flag), 1)", 1.0),
            ("SUM(IF(TRUE, flag, TRUE), 1)", 1.0),
            ("SUM(CHOOSE(2, TRUE, flag), 1)", 1.0),
            ("SUM(IFS(FALSE, TRUE, TRUE, flag), 1)", 1.0),
            ("SUM(SWITCH(2, 1, TRUE, 2, flag), 1)", 1.0),
            ("SUM(SWITCH(3, 1, TRUE, flag), 1)", 1.0),
            // as a LET's value the call is not read again: every result it may give
            ("SUM(LET(x, 1, IFS(TRUE, TRUE, flag, TRUE)), 1)", 2.0),
            ("SUM(LET(x, 1, IFS(TRUE, TRUE, TRUE, flag)), 1)", 1.0),
            (
                "SUM(LET(x, 1, SWITCH(1, flag, TRUE, 1, TRUE, TRUE)), 1)",
                2.0,
            ),
            ("SUM(LET(x, 1, SWITCH(1, 2, TRUE, flag)), 1)", 1.0),
            ("SUM(LET(x, 1, SWITCH(1, 1, flag, 3, TRUE)), 1)", 1.0),
            ("SUM(SWITCH(9, 1, flag, 2, flag, TRUE), 1)", 2.0),
            ("SUM(IFS(TRUE, TRUE, FALSE, flag), 1)", 2.0),
            // a one-element array is read as the scalar it stands for
            ("SUM(IFS({TRUE}, flag, TRUE, TRUE), 1)", 1.0),
            ("SUM(SWITCH(1, {1}, flag, TRUE), 1)", 1.0),
            // no else: the FALSE it gives is typed in, 0: (0 + 3) / 2
            ("AVERAGE(IF(FALSE, flag), 3)", 1.5),
            // inside a LET the call is not read again: typed only when
            // every result it may give is
            ("SUM(LET(c, TRUE, IF(c, TRUE, flag)), 1)", 1.0),
        ] {
            let got = eval(formula, &ctx);
            assert!(
                matches!(got, Ok(Value::Number(n)) if (n - expected).abs() < 1e-9),
                "{formula}: {got:?}, expected {expected}"
            );
        }
    }

    // Blind cases (ADR-090) from a fresh agent, written from Excel's pages
    // and hand derivations alone; `None` is an error. Its COUNT("5", 1) and
    // COUNT(TRUE, 1) of 2 are Excel's COUNT page, as Forge reads them.
    #[test]
    fn blind_cases_of_typed_arguments() {
        let mut ctx = EvalContext::new();
        ctx.scalars.insert("flag".to_string(), Value::Boolean(true));
        let cases: &[(&str, Option<f64>)] = &[
            ("SUM(\"\")", None),
            ("SUM(\"-2\", 1)", Some(-1.0)),
            ("SUM(\"1e2\", 1)", Some(101.0)),
            ("SUM(\" 5 \", 1)", Some(6.0)),
            ("SUM(FALSE)", Some(0.0)),
            ("SUM(SUM(\"abc\"), 1)", None),
            ("AVERAGE(\"abc\", 1)", None),
            ("AVERAGE(\"4\", 2)", Some(3.0)),
            ("AVERAGE(TRUE, 3)", Some(2.0)),
            ("MAX(\"7\", 1)", Some(7.0)),
            ("MAX(-1, \"-5\")", Some(-1.0)),
            ("MAX(TRUE, 0)", Some(1.0)),
            ("MIN(\"abc\", 1)", None),
            ("MIN(\"-3\", 1)", Some(-3.0)),
            ("PRODUCT(\"3\", 2)", Some(6.0)),
            ("PRODUCT(\"0\", 5)", Some(0.0)),
            ("MEDIAN(\"abc\", 1)", None),
            ("MEDIAN(\"1\", \"3\", 2)", Some(2.0)),
            ("STDEV(\"abc\", 1, 2)", None),
            ("STDEV(\"1\", 3)", Some(std::f64::consts::SQRT_2)),
            ("COUNT(\"5\", 1)", Some(2.0)),
            ("COUNT(TRUE, 1)", Some(2.0)),
            ("NPV(0.1, \"abc\", 110)", Some(100.0)),
            ("VARIANCE_STATUS(100, 100)", Some(0.0)),
            ("VARIANCE_STATUS(110, 100)", Some(1.0)),
            ("VARIANCE_STATUS(90, 100)", Some(-1.0)),
            ("VARIANCE_STATUS(105, 100, 0.1)", Some(0.0)),
            ("VARIANCE_STATUS(115, 100, 0.1)", Some(1.0)),
            ("VARIANCE_STATUS(85, 100, 0.1)", Some(-1.0)),
            ("VARIANCE_STATUS(100.0001, 100, 0)", Some(1.0)),
            ("VARIANCE_STATUS(100, 100, 0)", Some(0.0)),
            ("VARIANCE_STATUS(90, 100, \"cost\")", Some(1.0)),
            ("VARIANCE_STATUS(110, 100, \"cost\")", Some(-1.0)),
            ("VARIANCE_STATUS(110, 100, \"COST\")", Some(-1.0)),
            ("VARIANCE_STATUS(100.5, 100, \"cost\")", Some(0.0)),
            ("VARIANCE_STATUS(-90, -100)", Some(1.0)),
            ("VARIANCE_STATUS(-110, -100)", Some(-1.0)),
            ("VARIANCE_STATUS(5, 0)", Some(1.0)),
            ("VARIANCE_STATUS(-5, 0)", Some(-1.0)),
            ("VARIANCE_STATUS(0, 0)", Some(0.0)),
            ("VARIANCE_STATUS(110, 100, TRUE)", Some(0.0)),
            ("VARIANCE_STATUS(100.5, 100, FALSE)", Some(1.0)),
            ("VARIANCE_STATUS(160, 100, \"0.5\")", Some(1.0)),
            ("VARIANCE_STATUS(140, 100, \"0.5\")", Some(0.0)),
            ("VARIANCE_STATUS(110, 100, \"costs\")", None),
            ("VARIANCE_STATUS(110, 100, \"\")", None),
            ("VARIANCE_STATUS(SUM(60, 50), 100)", Some(1.0)),
            ("SUM(IF(FALSE, 1), 1)", Some(1.0)),
            ("SUM(IF(TRUE, \"5\"), 1)", Some(6.0)),
            ("SUM(IF(TRUE, \"abc\"), 1)", None),
            ("SUM(IF(TRUE, IF(TRUE, TRUE)), 1)", Some(2.0)),
            ("SUM(IF(TRUE, CHOOSE(1, flag)), 1)", Some(1.0)),
            ("SUM(IFS(FALSE, 0, TRUE, TRUE), 1)", Some(2.0)),
            ("SUM(IFS(TRUE, flag), 1)", Some(1.0)),
            ("SUM(IFS(FALSE, flag, TRUE, TRUE), 1)", Some(2.0)),
            ("SUM(IFS(FALSE, 1), 1)", None),
            ("SUM(CHOOSE(2, flag, TRUE), 1)", Some(2.0)),
            ("SUM(CHOOSE(1, flag, TRUE), 1)", Some(1.0)),
            ("SUM(CHOOSE(3, flag, TRUE), 1)", None),
            ("SUM(CHOOSE(0, flag, TRUE), 1)", None),
            ("SUM(SWITCH(2, 1, flag, TRUE), 1)", Some(2.0)),
            ("SUM(SWITCH(2, 1, TRUE, flag), 1)", Some(1.0)),
            ("SUM(SWITCH(1, 1, flag, TRUE), 1)", Some(1.0)),
            ("SUM(SWITCH(3, 1, TRUE, 2, TRUE), 1)", None),
            ("MAX(IF(TRUE, TRUE), 0)", Some(1.0)),
            ("AVERAGE(IF(TRUE, TRUE), 3)", Some(2.0)),
        ];
        for (formula, expected) in cases {
            let got = eval(formula, &ctx);
            let ok = expected.map_or_else(
                || got.is_err(),
                |e| matches!(&got, Ok(Value::Number(n)) if (n - e).abs() < 1e-9),
            );
            assert!(ok, "{formula}: {got:?}, expected {expected:?}");
        }
    }

    #[test]
    fn a_choice_that_cannot_be_read_is_none() {
        let ctx = EvalContext::new();
        let parsed = |formula: &str| {
            let tokens = crate::core::array_calculator::tokenizer::tokenize(formula);
            let ast = crate::core::array_calculator::parser::parse(tokens.unwrap_or_default());
            ast.unwrap_or(Expr::Number(0.0))
        };
        let args = |list: &[&str]| list.iter().map(|arg| parsed(arg)).collect::<Vec<_>>();
        for (name, list) in [
            ("IF", &[][..]),
            ("IF", &["TRUE"]),
            ("IF", &["{1;2}", "1", "2"]),
            ("CHOOSE", &[]),
            ("CHOOSE", &["\"x\"", "1"]),
            ("CHOOSE", &["{1;2}", "5"]),
            ("CHOOSE", &["-1", "5"]),
            ("CHOOSE", &["3", "5"]),
            ("CHOOSE", &["0", "5"]),
            ("IFS", &["FALSE", "1"]),
            ("SWITCH", &[]),
            ("SWITCH", &["{1;2}", "1", "2"]),
            ("SWITCH", &["3", "1", "2", "4", "5"]),
            ("ABS", &["1"]),
        ] {
            assert!(chosen(name, &args(list), &ctx).is_none(), "{name} {list:?}");
        }
        // what it gives: one argument, or none for IF with no else
        assert_eq!(chosen("IF", &args(&["FALSE", "1"]), &ctx), Some(vec![]));
        assert_eq!(
            chosen("CHOOSE", &args(&["2", "7", "8"]), &ctx).map(|v| v.len()),
            Some(1)
        );
    }

    #[test]
    fn an_array_argument_is_no_value_list() {
        // LARGE's first argument is an array: a typed TRUE gives it no
        // number (Excel #NUM!), where a value list would read it as 1
        assert!(eval("LARGE(TRUE, 1)", &EvalContext::new()).is_err());
    }

    #[test]
    fn what_is_typed_and_what_it_stands_for() {
        let ctx = EvalContext::new();
        let name = Expr::Reference(Reference::Scalar("x".to_string()));
        assert!(!is_typed(&name, &ctx));
        assert!(is_typed(&Expr::Boolean(true), &ctx));
        let call = |name: &str| Expr::FunctionCall {
            name: name.to_string(),
            args: vec![],
        };
        assert!(is_typed(&call("IF"), &ctx));
        assert!(is_typed(&call("ABS"), &ctx));
        assert!(is_typed(&call("LET"), &ctx));
        for reference in ["INDEX", "OFFSET", "INDIRECT", "XLOOKUP"] {
            assert!(!is_typed(&call(reference), &ctx), "{reference}");
        }
        assert!(!is_typed(
            &Expr::Range {
                start: Box::new(name.clone()),
                end: Box::new(name.clone()),
            },
            &ctx
        ));
        // A LET whose name is no identifier (refused when evaluated) binds
        // nothing: its x is still the outer reference
        let let_of = |bound: Expr| Expr::FunctionCall {
            name: "LET".to_string(),
            args: vec![bound, Expr::Boolean(true), name.clone()],
        };
        assert!(!is_typed(&let_of(Expr::Number(1.0)), &ctx));
        assert!(is_typed(&let_of(name.clone()), &ctx));
        // A call of what is no LAMBDA written in place is typed, as any other
        // value; a LAMBDA whose parameter is no identifier binds nothing
        let called = |callable: Expr| Expr::CallResult {
            callable: Box::new(callable),
            args: vec![name.clone()],
        };
        assert!(is_typed(&called(name.clone()), &ctx));
        let abs_of_x = Expr::FunctionCall {
            name: "ABS".to_string(),
            args: vec![name.clone()],
        };
        assert!(is_typed(&called(abs_of_x), &ctx));
        assert!(is_typed(&called(call("LAMBDA")), &ctx));
        let lambda = |params: Vec<Expr>| Expr::FunctionCall {
            name: "LAMBDA".to_string(),
            args: params,
        };
        assert!(!is_typed(
            &called(lambda(vec![Expr::Number(1.0), name.clone()])),
            &ctx
        ));
        assert!(is_typed(
            &called(lambda(vec![name.clone(), Expr::Boolean(true)])),
            &ctx
        ));
        assert_eq!(typed_number(&Value::Boolean(false)), Some(0.0));
        assert_eq!(typed_number(&Value::Text("x".to_string())), None);
        assert_eq!(typed_number(&Value::Null), None);
    }
}
