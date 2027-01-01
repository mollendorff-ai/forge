//! An error held in one item of an array, as Excel holds it (ADR-093,
//! roadmap E-ERROR-IN-AN-ITEM).
//!
//! `SQRT({4;-1})` is `{2;#NUM!}` in Excel: the error is the second item's,
//! and `IFERROR(SQRT({4;-1}), 0)` makes it a 0 there alone. Forge held no
//! error inside an array, so the whole formula failed, or a function that
//! reads an error as an answer read the whole array as one error.
//!
//! An item's error is [`Value::Error`]. The functions that work item by item
//! and the operators keep an item's error in its item, and only what reads an
//! error as an answer, or picks an item without reading it, evaluates its
//! argument [`holding`] errors: the IS functions, `IFERROR`, `IFNA`, `TYPE`,
//! `COUNT`, `COUNTA`, `IF`'s results, `INDEX`, `ROWS` and `COLUMNS`, and
//! what hands a value on (`CHOOSE`, `LET`, a `LAMBDA`'s call, `IFS` and
//! `SWITCH`). Every other reader meets the first item in error as the
//! formula's error ([`met`], called by `evaluate`), naming the item: `SUM`
//! of an array holding one is that error, as in Excel, and never skips it
//! as it skips text.
//!
//! Where that reader is an aggregate, the error is Excel's answer too, and
//! `IFERROR(SUM(SQRT({4;-1})), 0)` is 0 in both. Any other reader may answer
//! in Excel where Forge meets the error (`TRANSPOSE`, a lookup's array), so
//! its error is [`unread`]: IFERROR, IFNA, the IS functions and TYPE refuse
//! it rather than answer for a value Excel would have given.

use super::{evaluate, EvalContext, EvalError, Expr, Value};

/// `expr` evaluated where an item's error is read as an answer or picked:
/// an array keeps the errors of its items, and one value that is an error
/// is that error (`INDEX` picking an item in error)
pub(super) fn holding(expr: &Expr, ctx: &EvalContext) -> Result<Value, EvalError> {
    ctx.holding.set(true);
    evaluate(expr, ctx).and_then(one)
}

/// An argument of COUNT and COUNTA: one that is an error is a value among
/// the others, as an item in error is (E-ERROR-IN-AN-ARGUMENT), when the
/// error is one Excel gives. Any other is refused still, of an item too: a
/// name that names nothing, a misspelling, and an error [`unread`].
pub(super) fn counted(expr: &Expr, ctx: &EvalContext) -> Result<Value, EvalError> {
    let uncounted = |e: &EvalError| unread(e) || e.message.starts_with("Unknown ");
    let value = holding(expr, ctx).or_else(|e| {
        if uncounted(&e) {
            Err(e)
        } else {
            Ok(Value::Error(e))
        }
    })?;
    if let Value::Array(items) = &value {
        let refused = items.iter().find_map(|item| match item {
            Value::Error(e) if uncounted(e) => Some(e.clone()),
            _ => None,
        });
        if let Some(e) = refused {
            return Err(e);
        }
    }
    Ok(value)
}

/// What reads the value `evaluate` gives: no function (a cell's formula)
pub(super) const NO_READER: u8 = 0;
/// An aggregate, or IF's and NOT's condition: in Excel its answer is the
/// error of any item it reads
pub(super) const AGGREGATE: u8 = 1;
/// Any other function
const OTHER: u8 = 2;

/// What kind of reader function `name` (upper case) is
pub(super) fn reader(name: &str) -> u8 {
    if matches!(
        name,
        "SUM"
            | "AVERAGE"
            | "AVG"
            | "MAX"
            | "MIN"
            | "PRODUCT"
            | "SUMPRODUCT"
            | "MEDIAN"
            | "STDEV"
            | "STDEV.S"
            | "STDEV.P"
            | "VAR"
            | "VAR.S"
            | "VAR.P"
            | "AND"
            | "OR"
            | "XOR"
            | "NPV"
            | "LARGE"
            | "SMALL"
            | "PERCENTILE"
            | "PERCENTILE.INC"
            | "PERCENTILE.EXC"
            | "QUARTILE"
            | "QUARTILE.INC"
            | "QUARTILE.EXC"
            | "MODE"
            | "MODE.SNGL"
            | "GEOMEAN"
            | "STDEVP"
            | "VARP"
            | "CORREL"
            | "SLOPE"
            | "INTERCEPT"
            | "RSQ"
            | "FORECAST"
            | "FORECAST.LINEAR"
            | "COVARIANCE.P"
            | "COVARIANCE.S"
            | "IRR"
            | "MIRR"
            | "XNPV"
            | "XIRR"
            | "CONCAT"
            | "TEXTJOIN"
    ) {
        AGGREGATE
    } else {
        OTHER
    }
}

/// The arguments of `name` (upper case) beside the range it reads whole that
/// Excel works item by item and Forge does not (FORECAST's x, a rate, a
/// guess): their addresses in `args`, from the first to past the last. An
/// item's error there is not the answer of the whole call.
pub(super) fn beside_the_range(name: &str, args: &[Expr]) -> (usize, usize) {
    let positions = match name {
        "FORECAST" | "FORECAST.LINEAR" | "NPV" | "XNPV" => 0..1,
        "IRR" | "TEXTJOIN" => 1..2,
        "MIRR" => 1..3,
        "XIRR" => 2..3,
        _ => 0..0,
    };
    let beside = args.get(positions).unwrap_or_default().as_ptr_range();
    (beside.start as usize, beside.end as usize)
}

/// What kind of reader reads `expr`: the function being called, unless `expr`
/// is an argument beside its range ([`beside_the_range`])
pub(super) fn reader_of(expr: &Expr, ctx: &EvalContext) -> u8 {
    let (start, end) = ctx.beside.get();
    if (start..end).contains(&(std::ptr::from_ref(expr) as usize)) {
        OTHER
    } else {
        ctx.reader.get()
    }
}

/// What an item's error met by a reader that is no aggregate says: such a
/// reader may answer in Excel, so the error is not read as an answer
const UNREAD: &str = "met inside a function that does not hand an item's error on yet, so it is not read as an answer";

/// Whether what reads an error as an answer refuses `e`: a refusal of
/// Forge's own ([`EvalError::refused`]), an item's error met by a reader that
/// may answer in Excel ([`reader`]) among them
pub(super) const fn unread(e: &EvalError) -> bool {
    e.refused
}

/// `value`, unless it holds an error: an item's error is the formula's,
/// naming the item (`SQRT of negative number (item 2 of 2)`), and marked
/// [`unread`] when `reader` is neither a cell nor an aggregate
pub(super) fn met(value: Value, reader: u8) -> Result<Value, EvalError> {
    if let Value::Array(grid) = &value {
        if let Some((at, Value::Error(e))) = grid
            .iter()
            .enumerate()
            .find(|(_, item)| matches!(item, Value::Error(_)))
        {
            let said = if reader == OTHER && !unread(e) {
                format!("; {UNREAD}")
            } else {
                String::new()
            };
            return Err(EvalError {
                message: format!("{} (item {} of {}{said})", e.message, at + 1, grid.len()),
                refused: reader == OTHER || unread(e),
            });
        }
    }
    one(value)
}

/// One value read as itself: an item's error is that error
pub(super) fn one(value: Value) -> Result<Value, EvalError> {
    match value {
        Value::Error(e) => Err(e),
        other => Ok(other),
    }
}

/// What a function gives for one item, its error kept in the item
pub(super) fn kept(result: Result<Value, EvalError>) -> Value {
    result.unwrap_or_else(Value::Error)
}

#[cfg(test)]
mod tests {
    use super::super::tests as h;
    use super::super::{EvalContext, EvalError, Value};
    use super::{kept, met, one, reader, unread, NO_READER};

    /// The four forms of a value an item's error can take, read back
    #[test]
    fn an_item_in_error_is_met_as_its_error_naming_the_item() {
        let error = EvalError::new("#NUM!: x");
        let held = Value::Array(vec![Value::Number(2.0), Value::Error(error.clone())].into());
        assert_eq!(
            met(held.clone(), NO_READER).unwrap_err().message,
            "#NUM!: x (item 2 of 2)"
        );
        assert_eq!(
            met(held.clone(), reader("SUM")).unwrap_err().message,
            "#NUM!: x (item 2 of 2)"
        );
        let unread_error = met(held, reader("SORT")).unwrap_err();
        assert!(unread(&unread_error), "{unread_error:?}");
        // said once, however deep
        let again = Value::Array(vec![Value::Error(unread_error.clone())].into());
        assert_eq!(
            met(again, reader("SORT")),
            Err(EvalError::refusal(format!(
                "{} (item 1 of 1)",
                unread_error.message
            )))
        );
        assert_eq!(
            met(Value::Error(error.clone()), NO_READER),
            Err(error.clone())
        );
        assert_eq!(one(Value::Number(1.0)), Ok(Value::Number(1.0)));
        assert_eq!(kept(Err(error.clone())), Value::Error(error.clone()));
        assert_eq!(Value::Error(error.clone()), Value::Error(error));
        assert_ne!(Value::Error(EvalError::new("a")), Value::Null);
        // An item's error is never read as a number nor as text
        assert_eq!(Value::Error(EvalError::new("a")).as_number(), None);
        assert_eq!(Value::Error(EvalError::new("a")).as_text(), "");
        // The flag is taken by the one evaluation it was set for
        let ctx = EvalContext::new();
        assert!(h::error_in("SUM(SQRT({4;-1}))", &ctx).contains("(item 2 of 2)"));
        assert!(!ctx.holding.get());
    }

    /// The review's cases (a fresh agent reading the diff), each figure by
    /// hand from Excel's rules: arrays pair up by row and column, a row or a
    /// column of one repeated; what hands a value on (CHOOSE, LET, a LAMBDA's
    /// call, IFS, SWITCH) hands its items' errors on; IFERROR of an
    /// aggregate's error is the fallback, as in Excel
    #[test]
    fn arrays_pair_by_row_and_column_and_errors_are_handed_on() {
        for (formula, expected) in [
            // MOD of 7, 8, 9 by 2 and 3: 1, 1; 0, 2; 1, 0
            ("SUM(IFERROR(MOD({7;8;9}, {2,3}), 0))", 5.0),
            // 1/3 and 2/3 to 0 places, 1 and 4/3 to 1 place: 0 + 1 + 1 + 1.3
            ("SUM(IFERROR(ROUND(SEQUENCE(2, 2) / 3, {0;1}), 0))", 3.3),
            // {2;#NUM!;3} against {10,20}: 2, 2; 10, 20; 3, 3
            ("SUM(IFERROR(SQRT({4;-1;9}), {10,20}))", 40.0),
            // {2;#NUM!} handed on, then {2;0}
            ("SUM(IFERROR(CHOOSE(1, SQRT({4;-1})), 0))", 2.0),
            ("SUM(IFERROR(LET(x, {4;-1}, SQRT(x)), 0))", 2.0),
            ("SUMPRODUCT(--ISNUMBER(LET(x, {4;-1}, SQRT(x))))", 1.0),
            ("SUM(IFERROR(LAMBDA(x, SQRT(x))({4;-1}), 0))", 2.0),
            ("SUM(IFERROR(IFS(FALSE, 0, TRUE, SQRT({4;-1})), 0))", 2.0),
            ("SUM(IFERROR(SWITCH(1, 1, SQRT({4;-1}), 0), 0))", 2.0),
            ("SUM(IFERROR(SWITCH(2, 1, 0, SQRT({4;-1})), 0))", 2.0),
            // SUM of {2;#NUM!} is #NUM!, which IFERROR makes 0
            ("IFERROR(SUM(SQRT({4;-1})), 0)", 0.0),
            ("IFERROR(SUM(CHOOSE(1, SQRT({4;-1}))), 0)", 0.0),
        ] {
            assert!(h::near(h::number(formula), expected), "{formula}");
        }
        // SORT meets the error, where Excel hands {2;#NUM!} on: what reads an
        // error as an answer refuses it rather than answer for the whole
        let ctx = EvalContext::new();
        for formula in [
            "SUM(IFERROR(SORT(SQRT({4;-1})), 0))",
            "ISERROR(SORT(SQRT({4;-1})))",
            "TYPE(SORT(SQRT({4;-1})))",
        ] {
            assert!(
                h::error_in(formula, &ctx).contains("not read as an answer"),
                "{formula}"
            );
        }
    }

    /// A name LET binds to an error holds that error, as a cell would: what
    /// reads it meets it, IFERROR, IFNA and ISNA answer for it, and a
    /// calculation that never reads it is not in error (Excel's LET, IFERROR,
    /// IFNA and ISNA pages). Forge refused each as it bound the name. Found
    /// by a blind case of E-LET-CALCULATION-READ-UNEVALUATED. {2;#NUM!} keeps
    /// its items: IFERROR gives {2;0}, SUM 2
    #[test]
    fn a_let_name_holds_an_error() {
        for (formula, expected) in [
            ("LET(x, 1/0, 5)", 5.0),
            ("LET(x, 1/0, IFERROR(x, 7))", 7.0),
            ("LET(x, NA(), IFNA(x, 7))", 7.0),
            ("LET(x, 1/0, y, x, IFERROR(y, 7))", 7.0),
            ("SUM(IFERROR(LET(x, SQRT({4;-1}), x), 0))", 2.0),
        ] {
            h::is_exactly(formula, expected);
        }
        assert!(h::truth("LET(x, NA(), ISNA(x))"));
        for formula in [
            "LET(x, 1/0, x)",
            "LET(x, 1/0, x + 1)",
            "LET(x, 1/0, SUM(x))",
        ] {
            h::fails_with(formula, "Division by zero");
        }
        h::fails_with("LET(x, NA(), IFNA(1/0, x))", "Division by zero");
        h::fails_with("SUM(LET(x, SQRT({4;-1}), x))", "(item 2 of 2)");
    }

    /// A LAMBDA's parameter bound to an argument in error holds that error,
    /// as a LET name does (Excel's LAMBDA, IFERROR, IFNA and ISNA pages).
    /// Forge refused the call. Found by a blind case of
    /// E-LAMBDA-BODY-READ-UNEVALUATED
    #[test]
    fn a_lambda_parameter_holds_an_error() {
        for (formula, expected) in [
            ("LAMBDA(x, 5)(1/0)", 5.0),
            ("LAMBDA(x, IFERROR(x, 7))(1/0)", 7.0),
            ("LAMBDA(x, IFNA(x, 7))(NA())", 7.0),
            ("LAMBDA(x, SUM(IFERROR(x, 0)))(SQRT({4;-1}))", 2.0),
        ] {
            h::is_exactly(formula, expected);
        }
        assert!(h::truth("LAMBDA(x, ISNA(x))(NA())"));
        for formula in ["LAMBDA(x, x)(1/0)", "LAMBDA(x, IFNA(x, 7))(1/0)"] {
            h::fails_with(formula, "Division by zero");
        }
        h::fails_with("LAMBDA(x, SUM(x))(SQRT({4;-1}))", "(item 2 of 2)");
    }

    /// Blind cases of a name LET binds to an error, written as they were by
    /// a fresh agent on Haiku from that rule and Excel's LET, IFERROR, IFNA,
    /// ISERROR, ISERR, ISNA, ISNUMBER, TYPE, COUNT, SUM, IF and CHOOSE pages
    /// (2026-12-24): the formula, Excel's answer and the agent's source
    const BLIND_LET_ERRORS: &[(&str, &str, &str)] = &[
        (
            "LET(x, 1/0, 5)",
            "5",
            "an errored name that is never read does not put the calculation in error",
        ),
        (
            "LET(x, 1/0, IF(TRUE, 3, x))",
            "3",
            "IF evaluates only the branch it takes, so the errored name is not read",
        ),
        (
            "LET(x, 1/0, IF(FALSE, x, 4))",
            "4",
            "the unchosen IF branch is not evaluated",
        ),
        (
            "LET(x, 1/0, IFERROR(x, 7))",
            "7",
            "the rule's example: IFERROR catches the error the name holds",
        ),
        (
            "LET(x, 1/0, ISERROR(x))",
            "TRUE",
            "ISERROR is TRUE for any error value",
        ),
        (
            "LET(x, 1/0, ISERR(x))",
            "TRUE",
            "ISERR is TRUE for every error except #N/A",
        ),
        ("LET(x, NA(), ISERR(x))", "FALSE", "ISERR is FALSE for #N/A"),
        ("LET(x, NA(), ISNA(x))", "TRUE", "ISNA is TRUE for #N/A"),
        ("LET(x, NA(), IFNA(x, 2))", "2", "IFNA replaces #N/A"),
        (
            "LET(x, 1/0, IFNA(x, 2))",
            "#DIV/0!",
            "IFNA passes other errors through unchanged",
        ),
        (
            "LET(x, 1/0, TYPE(x))",
            "16",
            "TYPE returns 16 for an error value",
        ),
        (
            "LET(x, 1/0, ISNUMBER(x))",
            "FALSE",
            "an error is not a number",
        ),
        (
            "LET(x, 1/0, x+1)",
            "#DIV/0!",
            "arithmetic on an errored name propagates the error",
        ),
        (
            "LET(x, 1/0, SUM(x, 1))",
            "#DIV/0!",
            "SUM given an error as a direct argument returns that error",
        ),
        (
            "LET(x, 1/0, y, x, IFERROR(y, 9))",
            "9",
            "a name chained from an errored name carries the error",
        ),
        (
            "LET(x, 1/0, LET(x, 2, x*3))",
            "6",
            "the inner binding shadows the errored name",
        ),
        (
            "LET(x, 2, LET(x, 1/0, IFERROR(x, 0)) + x)",
            "2",
            "the inner error is caught to 0; the outer x is still 2, so 0+2",
        ),
        (
            "LET(x, 1/0, LET(y, 1, IFERROR(x, y)))",
            "1",
            "the nested LET reads the errored outer name and IFERROR falls back to y",
        ),
        (
            "LET(x, 1/0, CHOOSE(1, x, 5))",
            "#DIV/0!",
            "CHOOSE returns the chosen value, which is the errored one",
        ),
        (
            "LET(x, 1/0, CHOOSE(2, x, 5))",
            "5",
            "CHOOSE returns the second value and the errored one is not read",
        ),
        (
            "LET(a, SQRT({4;-1}), SUM(IFERROR(a,0)))",
            "2",
            "SQRT gives {2;#NUM!}, IFERROR gives {2;0}, and SUM is 2",
        ),
        (
            "LET(a, SQRT({4;-1}), COUNT(a))",
            "1",
            "COUNT counts the numeric item {2;#NUM!} and skips the error",
        ),
        (
            "IFERROR(LET(x, 1/0, x), 7)",
            "7",
            "the errored name is returned by LET and caught by IFERROR outside it",
        ),
    ];

    #[test]
    fn blind_cases_of_a_let_name_holding_an_error() {
        answers_as_blind(BLIND_LET_ERRORS);
    }

    /// Each blind case: a formula, Excel's answer (a number, TRUE or FALSE,
    /// or an error's code) and its source
    fn answers_as_blind(cases: &[(&str, &str, &str)]) {
        for &(formula, expected, source) in cases {
            match expected {
                "TRUE" | "FALSE" => {
                    assert_eq!(
                        h::truth(formula),
                        expected == "TRUE",
                        "{formula} ({source})"
                    );
                },
                // Forge's "Division by zero" is #DIV/0!, and its "SQRT of
                // negative number" #NUM!
                "#DIV/0!" => h::fails_with(formula, "Division by zero"),
                "#NUM!" => h::fails_with(formula, "SQRT of negative number"),
                number => h::is_exactly(formula, number.parse().unwrap()),
            }
        }
    }

    /// Blind cases of the names a LAMBDA reads and of a parameter bound to
    /// an error, written as they were by a fresh agent on Sonnet from the two
    /// rules and Excel's LAMBDA, LET, IF, CHOOSE, IFERROR, IFNA, ISERROR,
    /// ISNA, SUM and SEQUENCE pages (2026-12-27): the formula, Excel's answer
    /// and the agent's source
    const BLIND_LAMBDA_NAMES: &[(&str, &str, &str)] = &[
        ("LET(a, 10, f, LAMBDA(x, x*a), LET(a, 3, CHOOSE(1, f)(2)))", "20", "Lexical scope: f reads a=10 where written; 2*10"),
        ("LET(k, 1, f, LAMBDA(x, x+k), LET(k, 100, g, LAMBDA(y, CHOOSE(1, f)(y)+k), LET(k, 1000, CHOOSE(1, g)(0)+k)))", "1101", "3 levels: f(0)=1, g adds 100, outer expression adds 1000"),
        ("LAMBDA(x, LAMBDA(x, x*2)(x+1)+x)(5)", "17", "Parameter shadowing: (5+1)*2 + 5"),
        ("LET(a, 1, f, LAMBDA(x, LET(a, x+a, a*10)), CHOOSE(1, f)(2)+a)", "31", "LET value reads outer a: (2+1)*10, then +1"),
        ("LAMBDA(n, LET(f, LAMBDA(x, x-n), LAMBDA(n, CHOOSE(1, f)(n))(50)))(8)", "42", "f captured n=8; called with 50"),
        ("LAMBDA(x, LAMBDA(y, x-y))(10)(3)", "7", "Currying: 10-3"),
        ("LET(make, LAMBDA(n, LAMBDA(x, x+n)), addone, CHOOSE(1, make)(1), addten, CHOOSE(1, make)(10), CHOOSE(1, addone)(5)*100+CHOOSE(1, addten)(5))", "615", "Two closures, own n: 6*100+15"),
        ("LET(y, 1000, CHOOSE(1, LET(y, 4, LAMBDA(x, x*y)))(3)+y)", "1012", "Closure returned by LET keeps y=4: 12+1000"),
        ("LET(k, 2, g, IF(TRUE, LET(k, 7, LAMBDA(x, x+k)), LAMBDA(x, x)), LET(k, 100, CHOOSE(1, g)(1)))", "8", "Closure returned by IF keeps k=7"),
        ("LET(m, 3, g, CHOOSE(2, LAMBDA(x, x+m), LAMBDA(x, x*m)), LAMBDA(m, CHOOSE(1, g)(m))(5))", "15", "CHOOSE picks x*m with m=3; called with 5"),
        ("LET(n, 2, f, LAMBDA(x, x*n), LAMBDA(n, g, CHOOSE(1, g)(n))(9, f))", "18", "Closure passed to LAMBDA with same-named parameter: 9*2"),
        ("LET(comp, LAMBDA(f, g, LAMBDA(x, CHOOSE(1, f)(CHOOSE(1, g)(x)))), inc, LAMBDA(x, x+1), dbl, LAMBDA(x, x*2), CHOOSE(1, comp)(inc, dbl)(5)*100+CHOOSE(1, comp)(dbl, inc)(5))", "1112", "Composition: inc(dbl(5))=11, dbl(inc(5))=12"),
        ("LAMBDA(a, LAMBDA(b, LAMBDA(d, a*100+b*10+d)))(1)(2)(3)", "123", "Currying three deep"),
        ("LET(s, \"ab\", f, LAMBDA(t, s&t), LAMBDA(s, CHOOSE(1, f)(s))(\"cd\"))=\"abcd\"", "TRUE", "Captured text s=ab, argument cd"),
        ("LET(flag, FALSE, f, LAMBDA(x, IF(flag, x, -x)), LET(flag, TRUE, CHOOSE(1, f)(4)))", "-4", "Captured boolean is FALSE"),
        ("LET(v, {1,2,3}, f, LAMBDA(m, SUM(v*m)), LET(v, {10,20}, CHOOSE(1, f)(2)))", "12", "Captured array: (1+2+3)*2"),
        ("LET(h, LAMBDA(x, x*3), f, LAMBDA(y, CHOOSE(1, h)(y)+1), LET(h, LAMBDA(x, x*100), CHOOSE(1, f)(2)))", "7", "Captured LAMBDA h is x*3: 6+1"),
        ("LET(base, 1, fact, LAMBDA(self, n, IF(n<=1, base, n*CHOOSE(1, self)(self, n-1))), LET(base, 999, CHOOSE(1, fact)(fact, 5)))", "120", "5! with captured base case 1"),
        ("LAMBDA(b, LET(pow, LAMBDA(self, n, IF(n=0, 1, b*CHOOSE(1, self)(self, n-1))), LAMBDA(b, CHOOSE(1, pow)(pow, 3))(10)))(-2)", "-8", "Recursion with captured b=-2: (-2)^3"),
        ("LET(z, 0, f, LAMBDA(x, x+z), LAMBDA(z, CHOOSE(1, f)(-2.5))(7))", "-2.5", "Captured zero, not the caller's 7"),
        ("LAMBDA(n, LAMBDA(k, SUM(SEQUENCE(n))+k))(4)(1)", "11", "SUM(SEQUENCE(4))=10, +1"),
        ("LAMBDA(x, 5)(1/0)", "5", "Unread error argument does not propagate"),
        ("LAMBDA(x, y, IF(x>0, x, y))(3, 1/0)", "3", "IF does not take the error branch"),
        ("LAMBDA(x, IFERROR(x, 7))(1/0)", "7", "IFERROR catches the parameter's error"),
        ("LAMBDA(x, IFNA(x, 3))(1/0)", "#DIV/0!", "IFNA catches only #N/A"),
        ("LAMBDA(x, ISNA(x))(NA())", "TRUE", "ISNA of a #N/A parameter"),
        ("LAMBDA(x, ISERROR(x))(SQRT(-1))", "TRUE", "ISERROR of a #NUM! parameter"),
        ("LAMBDA(x, x*0)(1/0)", "#DIV/0!", "Reading an error parameter yields that error"),
        ("LAMBDA(x, SUM(IFERROR(x, 10)))(1/{1,0,2})", "11.5", "Item errors kept: 1+10+0.5"),
        ("LAMBDA(x, SUM(x))(SQRT({4,-1}))", "#NUM!", "SUM over an array with a #NUM! item"),
        ("LET(e, 1/0, f, LAMBDA(flag, IF(flag, e, 2)), CHOOSE(1, f)(FALSE))", "2", "Captured error in the branch not taken"),
        ("LET(e, 1/0, f, LAMBDA(flag, IF(flag, e, 2)), CHOOSE(1, f)(TRUE))", "#DIV/0!", "Captured error read by the taken branch"),
        ("LAMBDA(x, LAMBDA(y, IFERROR(x, y)))(1/0)(9)", "9", "Closure holds the error; IFERROR answers"),
        ("LAMBDA(x, LAMBDA(y, y*2))(NA())(4)", "8", "Captured #N/A never read"),
    ];

    #[test]
    fn blind_cases_of_a_lambdas_names() {
        answers_as_blind(BLIND_LAMBDA_NAMES);
    }

    /// Blind cases (ADR-090): written by a fresh agent on Sonnet 5.5 from
    /// the roadmap item E-ERROR-IN-AN-ITEM and Excel's documented rules
    /// alone, never this code, each figure from the derivation in its
    /// comment, as it wrote them. An error is expected where the agent wrote
    /// one, and its kind must be in the message, Forge's "Division by zero"
    /// being #DIV/0! and "SQRT of negative number" #NUM!, as the blind cases
    /// of info/mod.rs and validation/sweep read them. "(unsure)" is the
    /// agent's.
    /// The table is its: d.t = b, A, a, B, c, b, C, a; d.n = 3, 1, 2, 3, 4,
    /// -1, 2, 0.5
    #[test]
    fn blind_cases_of_an_error_in_an_item() {
        enum Is {
            N(f64),
            E(&'static str),
        }
        use Is::{E, N};
        let ctx = blind();
        let cases: [(&str, &str, Is); 65] = [
            // E1: SQRT(-4) is #NUM! in the only item, IFERROR makes it 7
            ("E1", "SUM(IFERROR(SQRT({-4}),7))", N(7.0)),
            // E2: both items #NUM!, each becomes 5
            ("E2", "SUM(IFERROR(SQRT({-1;-4}),5))", N(10.0)),
            // E3: both items are errors: {TRUE;TRUE}
            ("E3", "SUMPRODUCT(--ISERROR(SQRT({-1;-4})))", N(2.0)),
            // E4: an array of errors passed to SUM is an error
            ("E4", "SUM(SQRT({-1;-4}))", E("#NUM!")),
            // E5: COUNT ignores error items; no item is a number (fairly sure)
            ("E5", "COUNT(SQRT({-1;-4}))", N(0.0)),
            // E6: ISNUMBER of an error is FALSE
            ("E6", "SUMPRODUCT(--ISNUMBER(SQRT({-1;-4})))", N(0.0)),
            // E7: 2 + 3
            ("E7", "SUM(IFERROR(SQRT({4;9}),0))", N(5.0)),
            // E8: no error, SUM as normal
            ("E8", "SUM(SQRT({4;9}))", N(5.0)),
            // E9: no error
            ("E9", "SUMPRODUCT(--ISERROR(SQRT({4;9})))", N(0.0)),
            // E10: UPPER gives B,A,A,B,C,B,C,A; FIND("B") 1 in items 1, 4, 6
            (
                "E10",
                "SUMPRODUCT(--ISNUMBER(FIND(\"B\",UPPER(d.t))))",
                N(3.0),
            ),
            // E11: {2;0}
            ("E11", "SUM(IFERROR(SQRT({4;-1}),0))", N(2.0)),
            // E12: {1;0}
            ("E12", "SUM(IFERROR(1/{1;0},0))", N(1.0)),
            // E13
            ("E13", "SUM(SQRT({4;-1}))", E("#NUM!")),
            // E14: the error in the first item: {0;2;3}
            ("E14", "SUM(IFERROR(SQRT({-1;4;9}),0))", N(5.0)),
            // E15: the error in the last item: {2;3;0}
            ("E15", "SUM(IFERROR(SQRT({4;9;-1}),0))", N(5.0)),
            // E16: INDEX picks the bad item
            ("E16", "INDEX(SQRT({-1;4;9}),1)", E("#NUM!")),
            // E17: INDEX picks a good item (fairly sure)
            ("E17", "INDEX(SQRT({-1;4;9}),2)", N(2.0)),
            // E18
            ("E18", "INDEX(SQRT({4;-1}),2)", E("#NUM!")),
            // E19: the shape is kept, no error comes out (fairly sure)
            ("E19", "ROWS(SQRT({4;-1}))", N(2.0)),
            // E20: FIND is case-sensitive: only item 4, "B"
            ("E20", "SUMPRODUCT(--ISNUMBER(FIND(\"B\",d.t)))", N(1.0)),
            // E21: SEARCH ignores case: b, B, b
            ("E21", "SUMPRODUCT(--ISNUMBER(SEARCH(\"B\",d.t)))", N(3.0)),
            // E22: A, a, a
            ("E22", "SUMPRODUCT(--ISNUMBER(SEARCH(\"a\",d.t)))", N(3.0)),
            // E23: COUNT ignores the five #VALUE! items
            ("E23", "COUNT(SEARCH(\"b\",d.t))", N(3.0)),
            // E24: every item #VALUE!
            ("E24", "SUM(IFERROR(FIND(\"z\",d.t),0))", N(0.0)),
            // E25: LEN(2) is 1, LEN of #NUM! is #NUM!, which becomes 0
            ("E25", "SUM(IFERROR(LEN(SQRT({4;-1})),0))", N(1.0)),
            // E26: 1 + (-5)
            ("E26", "SUM(IFERROR(LEN(SQRT({4;-1})),-5))", N(-4.0)),
            // E27: inner {#NUM!;4}, outer {#NUM!;2}
            ("E27", "SUM(IFERROR(SQRT(SQRT({-1;16})),0))", N(2.0)),
            // E28: the error persists through LEN
            ("E28", "SUM(LEN(SQRT({4;-1})))", E("#NUM!")),
            // E29: LN(-1) is #NUM!, the seven others are positive
            ("E29", "COUNT(LN(d.n))", N(7.0)),
            // E30: √3, 1, √2, √3, 2, 0, √2, √0.5, rounded to 7 places
            ("E30", "SUM(IFERROR(SQRT(d.n),0))", N(9.999_635_5)),
            // E31: (-1)^0.5 is #NUM!
            ("E31", "SUM(IFERROR({4;-1}^0.5,0))", N(2.0)),
            // E32: {2;#DIV/0!;1.5}, the error staying through +1
            ("E32", "SUM(IFERROR(1/{1;0;2}+1,0))", N(3.5)),
            // E33
            ("E33", "SUM(1/{1;0;2}+1)", E("#DIV/0!")),
            // E34: d.n-3 is {0,-2,-1,0,1,-4,-1,-2.5}: items 1 and 4 #DIV/0!
            ("E34", "SUMPRODUCT(--ISERROR(MOD(d.n,d.n-3)))", N(2.0)),
            // E35: {TRUE;#NUM!}
            ("E35", "SUMPRODUCT(--ISERROR(SQRT({4;-1})=2))", N(1.0)),
            // E36: {"2x";#NUM!}, LEN("2x") 2
            ("E36", "SUM(IFERROR(LEN(SQRT({4;-1})&\"x\"),0))", N(2.0)),
            // E37: VALUE("x") is #VALUE!
            ("E37", "SUM(IFERROR(VALUE({\"1\";\"x\"}),0))", N(1.0)),
            // E38: {2;#VALUE!} becomes {2;0}
            ("E38", "SUM(IFERROR({1;\"a\"}+1,0))", N(2.0)),
            // E39: {2;20}, the fallback item by item (fairly sure)
            ("E39", "SUM(IFERROR(SQRT({4;-1}),{10;20}))", N(22.0)),
            // E40: IFNA replaces only #N/A
            ("E40", "SUM(IFNA(SQRT({4;-1}),0))", E("#NUM!")),
            // E41: {1;#N/A} gives {1;9}
            ("E41", "SUM(IFNA(IF({1;0}=1,1,NA()),9))", N(10.0)),
            // E42
            ("E42", "SUMPRODUCT(--ISNA(IF({1;0}=1,1,NA())))", N(1.0)),
            // E43: ISERR is FALSE for #N/A
            ("E43", "SUMPRODUCT(--ISERR(IF({1;0}=1,1,NA())))", N(0.0)),
            // E44: #NUM! counts as ISERR
            ("E44", "SUMPRODUCT(--ISERR(SQRT({4;-1})))", N(1.0)),
            // E45: #DIV/0! is not #N/A
            ("E45", "SUMPRODUCT(--ISNA(1/{1;0}))", N(0.0)),
            // E46
            ("E46", "SUMPRODUCT(--ISERROR(IF({1;0;1}=1,1,NA())))", N(1.0)),
            // E47: "B" first at item 1 (MATCH ignores case), "z" #N/A: {1,#N/A}
            ("E47", "SUM(IFNA(MATCH({\"B\",\"z\"},d.t,0),0))", N(1.0)),
            // E48: ISTEXT of an error is FALSE
            ("E48", "SUMPRODUCT(--ISTEXT(SQRT({4;-1})))", N(0.0)),
            // E49
            ("E49", "SUMPRODUCT(--ISLOGICAL(SQRT({4;-1})))", N(0.0)),
            // E50: ISBLANK of an error is FALSE
            ("E50", "SUMPRODUCT(--ISBLANK(SQRT({4;-1})))", N(0.0)),
            // E51
            ("E51", "SUMPRODUCT(--ISNUMBER(SQRT({4;-1})))", N(1.0)),
            // E52: TYPE of any array is 64
            ("E52", "TYPE(SQRT({4;-1}))", N(64.0)),
            // E53: a scalar error has TYPE 16
            ("E53", "TYPE(SQRT(-1))", N(16.0)),
            // E54: N(#NUM!) is #NUM! (unsure: Excel's page is silent on N of
            // an array)
            ("E54", "SUM(IFERROR(N(SQRT({4;-1})),0))", N(2.0)),
            // E55 to E58
            ("E55", "SUM(SQRT({4;-1}))", E("#NUM!")),
            ("E56", "AVERAGE(SQRT({4;-1}))", E("#NUM!")),
            ("E57", "MAX(SQRT({4;-1}))", E("#NUM!")),
            ("E58", "MIN(SQRT({4;-1}))", E("#NUM!")),
            // E59: SUMPRODUCT passes errors on; only what is no number is 0
            ("E59", "SUMPRODUCT(SQRT({4;-1}),{1;1})", E("#NUM!")),
            // E60: COUNT skips the error item (fairly sure)
            ("E60", "COUNT(SQRT({4;-1}))", N(1.0)),
            // E61: COUNTA counts errors (unsure for an array in memory)
            ("E61", "COUNTA(SQRT({4;-1}))", N(2.0)),
            // E62: the second item takes the else value 0 (fairly sure)
            ("E62", "SUM(IF({TRUE;FALSE},SQRT({4;-1}),0))", N(2.0)),
            // E63: the error item is chosen
            ("E63", "SUM(IF({FALSE;TRUE},SQRT({4;-1}),0))", E("#NUM!")),
            // E64: a scalar error still fails the formula
            ("E64", "SQRT(-1)", E("#NUM!")),
            // E65
            ("E65", "IFERROR(SQRT(-1),0)", N(0.0)),
        ];
        let failed: Vec<String> = cases
            .iter()
            .filter_map(|(id, formula, expected)| {
                let got = h::eval(formula, &ctx);
                let right = match expected {
                    N(n) => got
                        .as_ref()
                        .ok()
                        .and_then(Value::as_number)
                        .is_some_and(|v| (v - n).abs() <= 1e-7 * n.abs().max(1.0)),
                    E(kind) => got.as_ref().err().is_some_and(|e| {
                        e.message
                            .replace("Division by zero", "#DIV/0!")
                            .replace("SQRT of negative number", "#NUM!")
                            .contains(kind)
                    }),
                };
                let said = format!("{id} {formula}: {got:?}");
                (!right).then_some(said)
            })
            .collect();
        assert!(failed.is_empty(), "{failed:#?}");
    }

    /// IFERROR, IFNA, the IS functions and TYPE do not answer for what only
    /// Forge refuses: Excel gives 4 for the sum (3 + 1, INDEX of a list),
    /// 200 for NPV's (110/1.1 + 120/1.2), 2024 for the year and takes no
    /// `LEFT()`; each was the fallback, or an error, in silence
    #[test]
    fn a_refusal_of_forges_own_is_no_error_to_answer_for() {
        let ctx = blind();
        for (argument, message) in [
            ("SUM(INDEX(d.n, {1,2}))", "single value"),
            ("SUM(NPV({0.1,0.2}, 110))", "NPV rate"),
            ("YEAR(\"1/15/2024\")", "Invalid date format"),
            ("HOUR(\"1:00PM\")", "Could not parse time"),
            ("LEFT()", "requires 1-2 arguments"),
            ("IF(1, 2, 3, 4)", "requires 2-3 arguments"),
            ("NOSUCH(1)", "Unknown function: NOSUCH"),
            (
                "ACCRINT(\"1/15/2024\", 1, 2, 0.1, 1, 2)",
                "Invalid date format",
            ),
            ("TEXT(1, \"[h]:mm\")", "is not one Forge reads"),
        ] {
            for formula in [
                format!("IFERROR({argument}, 0)"),
                format!("IFNA({argument}, 0)"),
                format!("ISERROR({argument})"),
                format!("ISNUMBER({argument})"),
                format!("TYPE({argument})"),
                format!("SUM(IFERROR(IF({{TRUE,FALSE}}, {argument}, 1), 0))"),
            ] {
                h::fails_in(&formula, &ctx, message);
            }
        }
        // a fallback not taken is not read
        h::is_exactly_in("IFERROR(5, SUM(INDEX(d.n, {1,2})))", &ctx, 5.0);
        // Excel's own error is answered for, its message with a code or not:
        // each is #VALUE!, #DIV/0!, #NUM! or #N/A there, by its page
        for argument in [
            "YEAR(\"abc\")",
            "YEAR(\"2024-13-45\")",
            "HOUR(\"noon\")",
            "NPV(\"a\", 110)",
            "SQRT(\"a\")",
            "1/0",
            "LN(0)",
            "LARGE(d.n, 99)",
            "MATCH(99, d.n, 0)",
            "CHOOSE(9, 1, 2)",
        ] {
            h::is_exactly_in(&format!("IFERROR({argument}, 7)"), &ctx, 7.0);
        }
    }

    /// COUNT and COUNTA count an error of Excel's own, and refuse what only
    /// Forge refuses: Excel counts 2 in the first four (`LibreOffice` 24.2)
    /// and 1 in the two dates, takes no `LEFT()` for a formula, and a name
    /// that names nothing is a misspelling. They counted 0 (found by a code
    /// review)
    #[test]
    fn a_refusal_of_forges_own_is_not_counted() {
        let ctx = blind();
        for (argument, message) in [
            ("INDEX(d.n, {1,2})", "single value"),
            ("NPV({0.1,0.2}, 100)", "NPV rate"),
            ("XLOOKUP({1,2}, d.n, d.t, 0, {0,1})", "single value"),
            ("YEAR(\"1/15/2024\")", "Invalid date format"),
            ("LEFT()", "requires 1-2 arguments"),
            ("nope", "Unknown variable: nope"),
            ("COUNTIF(d.nope, {1,2})", "Unknown column: d.nope"),
        ] {
            for count in ["COUNT", "COUNTA"] {
                h::fails_in(&format!("{count}(1, {argument})"), &ctx, message);
            }
        }
        // each of these is an error in Excel, by its page: #DIV/0!, #NUM! or
        // #N/A, which COUNT skips and COUNTA counts
        for argument in [
            "1/0",
            "MOD(1, 0)",
            "SQRT(-1)",
            "LN(0)",
            "ACOS(2)",
            "LARGE(d.n, 99)",
            "AVERAGEIF(d.n, 99)",
            "AVERAGE({\"a\"})",
            "STDEV({1})",
            "CORREL({1,1}, {1,2})",
            "MATCH(99, d.n, 0)",
        ] {
            h::is_exactly_in(&format!("COUNT(1, {argument})"), &ctx, 1.0);
            h::is_exactly_in(&format!("COUNTA(1, {argument})"), &ctx, 2.0);
        }
    }

    /// Every function that reads the whole of an array gives an item's error,
    /// so IFERROR answers for it: -9 for each in `LibreOffice` 26.2
    #[test]
    fn a_function_of_a_whole_array_gives_its_items_error() {
        for call in [
            "LARGE(_, 1)",
            "SMALL(_, 1)",
            "PERCENTILE(_, 0.5)",
            "PERCENTILE.INC(_, 0.5)",
            "PERCENTILE.EXC(_, 0.5)",
            "QUARTILE(_, 1)",
            "QUARTILE.INC(_, 1)",
            "QUARTILE.EXC(_, 1)",
            "MODE(_)",
            "MODE.SNGL(_)",
            "GEOMEAN(_)",
            "STDEVP(_)",
            "VARP(_)",
            "CORREL(_, {1,2})",
            "SLOPE(_, {1,2})",
            "INTERCEPT(_, {1,2})",
            "RSQ(_, {1,2})",
            "FORECAST(1, _, {1,2})",
            "FORECAST.LINEAR(1, _, {1,2})",
            "COVARIANCE.P(_, {1,2})",
            "COVARIANCE.S(_, {1,2})",
            "IRR(_)",
            "MIRR(_, 0.1, 0.1)",
            "XNPV(0.1, _, {1,2})",
            "XIRR(_, {1,2})",
            "CONCAT(_)",
            "TEXTJOIN(\",\", TRUE, _)",
        ] {
            let call = call.replace('_', "1/{1,0}");
            h::is_exactly(&format!("IFERROR({call}, -9)"), -9.0);
        }
    }

    /// An argument beside the range is worked item by item in Excel
    /// (`LibreOffice` 26.2: 1, 0.1225, 0.1225, 0.1307, 9.0909, 100 and the
    /// text of 4 letters), which Forge does not do: refused, not the fallback
    #[test]
    fn an_error_beside_the_range_is_not_the_answer_of_the_call() {
        for call in [
            "FORECAST(1/{1,0}, {1,2}, {1,2})",
            "FORECAST(1/{1,0} + 0, {1,2}, {1,2})",
            "FORECAST.LINEAR(1/{1,0}, {1,2}, {1,2})",
            "MIRR({-100,60,60}, 1/{10,0}, 0.1)",
            "MIRR({-100,60,60}, 0.1, 1/{10,0})",
            "IRR({-100,60,60}, 1/{10,0})",
            "XNPV(1/{10,0}, {-100,120}, {45000,45365})",
            "XIRR({-100,120}, {45000,45365}, 1/{10,0})",
            "NPV(1/{10,0}, 110)",
            "TEXTJOIN(\",\", 1/{1,0}, \"a\", \"b\")",
        ] {
            let got = h::eval(&format!("SUM(IFERROR({call}, 0))"), &EvalContext::new());
            assert!(got.as_ref().is_err_and(|e| e.refused), "{call}: {got:?}");
        }
        // One error there is the call's, and so is one in the range after it
        h::is_exactly("IFERROR(FORECAST(1/0, {1,2}, {1,2}), -9)", -9.0);
        h::is_exactly("IFERROR(NPV(0.1, 1/{1,0}), -9)", -9.0);
        h::is_exactly("IFERROR(MIRR(1/{1,0}, 0.1, 0.1), -9)", -9.0);
    }

    /// Only the error #N/A is one, not the text that reads so: `LibreOffice`
    /// 26.2 gives FALSE and an error for VALUE's; MODE of no value twice is
    /// #N/A by Excel's page
    #[test]
    fn a_text_that_reads_na_is_no_na_error() {
        h::is_exactly("IF(ISNA(VALUE(\"#N/A\")), 1, 0)", 0.0);
        h::is_exactly("IF(ISERR(VALUE(\"#N/A\")), 1, 0)", 1.0);
        h::fails_with("IFNA(VALUE(\"#N/A\"), -999)", "#VALUE!");
        h::is_exactly("IFNA(MODE({1,2}), -999)", -999.0);
        h::is_exactly("IFNA(NA(), -999)", -999.0);
    }

    /// What Excel answers and Forge does not is no error to fall back from:
    /// `LibreOffice` 26.2 gives the row 1 and the cell's 7, and Excel 4 for
    /// WEEKDAY(60) and a date for EDATE (ADR-054)
    #[test]
    fn what_excel_answers_is_not_read_as_an_error() {
        let mut ctx = h::table(&[("a", h::numbers(&[1.0, 2.0, 3.0]))]);
        ctx.scalars.insert("s.y".to_string(), Value::Number(7.0));
        for argument in [
            "ROW(s.y)",
            "INDIRECT(\"C1\")",
            "INDIRECT(\"xfd$1\")",
            // two letters are before XFD, whatever they are
            "INDIRECT(\"ZZ1\")",
            "SUM(INDIRECT(\"A:A\"))",
            "SUM(INDIRECT(\"$1:1\"))",
            "ROW(IF(TRUE, s.y))",
            "LET(x, s.y, ROW(x))",
            "INDIRECT(\"Sheet1!$C$1:$C$1048576\")",
            "SUM(IF(t.a > 0, SEQUENCE(t.a), 0))",
            "WEEKDAY(60)",
            "EDATE(60, 1)",
        ] {
            let got = h::eval(&format!("IFERROR({argument}, -999)"), &ctx);
            assert!(
                got.as_ref().is_err_and(|e| e.refused),
                "{argument}: {got:?}"
            );
        }
        // A SEQUENCE of one number is no such array: 0 + 1 + 1 (`LibreOffice`
        // 26.2). A blind case had it refused, as its brief wrongly said
        h::is_exactly_in("IFERROR(SUM(IF(SEQUENCE(3)>1,1,0)),0)", &ctx, 2.0);
        // Text that names no cell is Excel's #REF!, and a serial below 0 its
        // #NUM!
        for argument in [
            "INDIRECT(\"nothing here\")",
            "INDIRECT(\"C\")",
            "INDIRECT(\"C0\")",
            "INDIRECT(\"C+1\")",
            "INDIRECT(\"C1048577\")",
            "INDIRECT(\"ABCD1\")",
            // past column XFD, as a name that ends in a year is
            "INDIRECT(\"XFE1\")",
            "INDIRECT(\"YTD2025\")",
            "INDIRECT(\"C1$\")",
            "INDIRECT(\"$$C1\")",
            "INDIRECT(\"$:$\")",
            "INDIRECT(\"A:1\")",
            "INDIRECT(\"A1:B2:C3\")",
            // no row 0, and no column of four letters
            "INDIRECT(\"C0:D0\")",
            "INDIRECT(\"ABCD1:ABCD2\")",
            // a value is no reference
            "LET(x, 5, ROW(x))",
            "ROW(IF(TRUE, 5, 6))",
            "COLUMN(IF(TRUE, 5, 6))",
            "WEEKDAY(-1)",
        ] {
            h::is_exactly_in(&format!("IFERROR({argument}, -999)"), &ctx, -999.0);
        }
    }

    /// What a blind case gives
    enum Gives {
        Number(f64),
        Text(&'static str),
        Error(&'static str),
        Refused,
    }
    use Gives::{Error, Number, Refused, Text};

    /// The blind cases of ADR-090, as a fresh agent on another model wrote
    /// them, each with where its figure came from. Forge says some of Excel's
    /// errors in words: those words stand for the code.
    fn holds_each(cases: &[(&str, Gives, &str)]) {
        let mut ctx = h::table(&[
            ("a", h::numbers(&[1.0, 2.0, 3.0])),
            ("b", h::numbers(&[10.0, 20.0, 30.0])),
        ]);
        ctx.scalars.insert("s.y".to_string(), Value::Number(7.0));
        ctx.scalars.insert("s.e".to_string(), Value::Null);
        for (formula, gives, from) in cases {
            let got = h::eval(formula, &ctx);
            let holds = match gives {
                Number(expected) => got.as_ref().is_ok_and(|v| *v == Value::Number(*expected)),
                Text(expected) => got.as_ref().is_ok_and(|v| v.as_text() == *expected),
                Refused => got.as_ref().is_err_and(|e| e.refused),
                Error(code) => {
                    let words = match *code {
                        "#DIV/0!" => "Division by zero",
                        "#NUM!" => "SQRT of negative number",
                        "#REF!" => "INDIRECT: cannot resolve",
                        code => code,
                    };
                    got.as_ref()
                        .is_err_and(|e| !e.refused && e.message.starts_with(words))
                },
            };
            assert!(holds, "{formula} ({from}): {got:?}");
        }
    }

    #[test]
    fn blind_cases_of_what_is_na() {
        holds_each(&[
            ("ISNA(s.e)", Text("FALSE"), "Excel: empty cell is not #N/A (boolean FALSE; adapt to harness boolean form); LibreOffice"),
            ("IFNA(0,1)", Number(0.0), "Excel IFNA: non-#N/A value passes through"),
            ("IFNA(\"#N/A\",1)", Text("#N/A"), "Excel: a text is not the error"),
            ("IFNA(VALUE(\"#N/A\"),1)", Error("#VALUE!"), "Excel: VALUE of non-numeric text is #VALUE!; LibreOffice ISNA of it is FALSE"),
            ("IF(ISNA(VALUE(\"#N/A\")),1,0)", Number(0.0), "LibreOffice: ISNA(VALUE(\"#N/A\")) is FALSE"),
            ("IFNA(1/0,5)", Error("#DIV/0!"), "Excel IFNA: only #N/A is replaced"),
            ("IFNA(NA(),5)", Number(5.0), "Excel NA/IFNA docs"),
            ("IFNA(MATCH(5,{1,2},0),-1)", Number(-1.0), "Excel MATCH: not found is #N/A"),
            ("IFNA(XLOOKUP(5,t.a,t.b),-1)", Number(-1.0), "Excel XLOOKUP: not found is #N/A"),
            ("IFNA(IFS(s.y<0,1),\"none\")", Text("none"), "Excel IFS: no TRUE is #N/A; LibreOffice"),
            ("IFNA(SWITCH(s.y,1,\"a\"),\"none\")", Text("none"), "Excel SWITCH: no match and no default is #N/A"),
            ("IFNA(RANK(s.y,t.a),\"none\")", Text("none"), "Excel RANK: number not in ref is #N/A; LibreOffice"),
            ("IFNA(MODE(t.a),\"none\")", Text("none"), "Excel MODE docs: no repeat is #N/A (LibreOffice says #VALUE!, Excel used)"),
            ("IFNA(MODE(s.y),\"none\")", Text("none"), "Excel MODE: one value has no repeat, #N/A"),
        ]);
    }

    #[test]
    fn blind_cases_of_an_error_in_an_array() {
        holds_each(&[
            (
                "LARGE(1/s.e,1)",
                Error("#DIV/0!"),
                "Excel: 1/empty is 1/0, error propagates",
            ),
            (
                "IFERROR(LARGE(1/{1,0},1),\"err\")",
                Text("err"),
                "Excel error propagation; LibreOffice LARGE is #DIV/0!",
            ),
            (
                "COUNT(LARGE(1/{1,0},1))",
                Number(0.0),
                "Excel COUNT does not count an error result",
            ),
            (
                "IF(ISERROR(SMALL(1/(t.a-2),1)),1,0)",
                Number(1.0),
                "Excel: error in middle item is the function's error",
            ),
            (
                "SMALL(SQRT({4;-1}),1)",
                Error("#NUM!"),
                "Excel SQRT of negative is #NUM! (LibreOffice Err:502)",
            ),
            (
                "LARGE(IF({1,0},1/0,NA()),1)",
                Error("#DIV/0!"),
                "first error met; LibreOffice",
            ),
            (
                "LARGE(IF({0,1},1/0,NA()),1)",
                Error("#N/A"),
                "first error met; LibreOffice",
            ),
            (
                "IFNA(SMALL(IF({1,0},5,NA()),1),\"na\")",
                Text("na"),
                "#N/A item stays #N/A",
            ),
            (
                "IFERROR(IFNA(LARGE(1/{1,0},1),\"na\"),\"err\")",
                Text("err"),
                "IFNA passes #DIV/0!, IFERROR catches",
            ),
            (
                "LARGE({1,2,3},1/0)",
                Error("#DIV/0!"),
                "Excel: error argument k propagates",
            ),
            (
                "IFNA(PERCENTILE({1,2},NA()),\"na\")",
                Text("na"),
                "Excel: error argument propagates",
            ),
            (
                "QUARTILE({1,2,3},VALUE(\"#N/A\"))",
                Error("#VALUE!"),
                "Excel: VALUE error propagates from quart",
            ),
            (
                "PERCENTILE(IF({1,0},5,NA()),0.5)",
                Error("#N/A"),
                "LibreOffice",
            ),
            (
                "IFERROR(PERCENTILE.INC(1/{0,1},0),-1)",
                Number(-1.0),
                "Excel: error in first item propagates",
            ),
            (
                "IFERROR(PERCENTILE.EXC(1/{1,1,0},0.5),-1)",
                Number(-1.0),
                "Excel: error in last item propagates",
            ),
            ("QUARTILE.EXC(1/{1,1,0},2)", Error("#DIV/0!"), "LibreOffice"),
            (
                "IFNA(QUARTILE.INC(IF({1,0},5,NA()),1),\"na\")",
                Text("na"),
                "#N/A item propagates",
            ),
            ("MODE(IF({1,1,0},5,NA()))", Error("#N/A"), "LibreOffice"),
            (
                "MODE(1/{1,1,0})",
                Error("#DIV/0!"),
                "Excel: error item wins over the repeated value",
            ),
            (
                "GEOMEAN(SQRT({4;-1}))",
                Error("#NUM!"),
                "Excel SQRT(-1) is #NUM!, propagates",
            ),
        ]);
    }

    #[test]
    fn blind_cases_of_an_error_in_a_pair_or_a_list() {
        holds_each(&[
            ("STDEVP(1/{1,0})", Error("#DIV/0!"), "LibreOffice"),
            (
                "COUNT(VARP(IF({1,0},5,NA())))",
                Number(0.0),
                "VARP is #N/A (LibreOffice); COUNT of error is 0",
            ),
            (
                "CORREL(t.a,1/(t.a-2))",
                Error("#DIV/0!"),
                "error in second array; LibreOffice",
            ),
            (
                "IFNA(SLOPE({1,2,3},IF({1,0,1},{10,20,30},NA())),\"na\")",
                Text("na"),
                "#N/A in second array; LibreOffice",
            ),
            (
                "INTERCEPT(1/{1,0,1},{1,2,3})",
                Error("#DIV/0!"),
                "Excel: error item in first array propagates",
            ),
            (
                "IFERROR(RSQ({1,2,3},1/{1,1,0}),-1)",
                Number(-1.0),
                "Excel: error item in second array propagates",
            ),
            ("FORECAST(1,1/(t.a-1),t.b)", Error("#DIV/0!"), "LibreOffice"),
            (
                "IFNA(FORECAST(NA(),t.b,t.a),\"na\")",
                Text("na"),
                "Excel: error x propagates",
            ),
            (
                "COVARIANCE.P(1/(t.a-3),t.b)",
                Error("#DIV/0!"),
                "LibreOffice",
            ),
            (
                "IFNA(COVARIANCE.S({1,2,3},IF({1,1,0},{1,2,3},NA())),\"na\")",
                Text("na"),
                "#N/A in second array propagates",
            ),
            (
                "IRR(IF({1,1,0},{-100,60,0},NA()))",
                Error("#N/A"),
                "LibreOffice",
            ),
            (
                "MIRR(IF({1,1,0},{-100,60,0},1/0),0.1,0.1)",
                Error("#DIV/0!"),
                "LibreOffice",
            ),
            (
                "XNPV(0.1,IF({1,0},-100,NA()),{45000,45365})",
                Error("#N/A"),
                "LibreOffice",
            ),
            (
                "IFNA(XIRR({-100,110},IF({1,0},45000,NA())),\"na\")",
                Text("na"),
                "error in dates; LibreOffice #N/A",
            ),
            ("CONCAT(IF({1,0},\"a\",NA()))", Error("#N/A"), "LibreOffice"),
            (
                "IFERROR(CONCAT(IF({1,0},TRUE,1/0)),\"err\")",
                Text("err"),
                "Excel CONCAT: error item is the result",
            ),
            (
                "TEXTJOIN(\",\",TRUE,1/{1,0})",
                Error("#DIV/0!"),
                "LibreOffice",
            ),
            (
                "IFNA(TEXTJOIN(NA(),TRUE,\"a\"),\"na\")",
                Text("na"),
                "Excel: error delimiter propagates",
            ),
        ]);
    }

    #[test]
    fn blind_cases_of_a_method_and_of_what_is_refused() {
        holds_each(&[
            (
                "DAYS360(DATE(2021,1,15),DATE(2021,3,31))",
                Number(76.0),
                "Excel US rule: end 31 rolls to Apr 1; LibreOffice",
            ),
            (
                "DAYS360(DATE(2021,1,15),DATE(2021,3,31),DATE(2021,1,1))",
                Number(75.0),
                "non-zero date = European; LibreOffice",
            ),
            (
                "DAYS360(DATE(2021,1,15),DATE(2021,3,31),s.e)",
                Number(76.0),
                "empty = FALSE = US; LibreOffice",
            ),
            (
                "DAYS360(DATE(2021,1,15),DATE(2021,3,31),0)",
                Number(76.0),
                "0 = FALSE = US",
            ),
            (
                "DAYS360(DATE(2021,1,15),DATE(2021,3,31),-1)",
                Number(75.0),
                "non-zero = TRUE; LibreOffice",
            ),
            (
                "DAYS360(DATE(2021,1,15),DATE(2021,3,31),s.y)",
                Number(75.0),
                "7 is non-zero = European, hand",
            ),
            (
                "DAYS360(DATE(2021,3,31),DATE(2021,1,15),TRUE)",
                Number(-75.0),
                "European, reversed: hand (1-3)*30+(15-30)",
            ),
            (
                "DAYS360(DATE(2021,1,15),DATE(2021,3,31),\"abc\")",
                Error("#VALUE!"),
                "non-numeric text; LibreOffice",
            ),
            (
                "IFNA(DAYS360(DATE(2021,1,15),DATE(2021,3,31),NA()),\"na\")",
                Text("na"),
                "Excel: error argument propagates",
            ),
            (
                "IFERROR(INDIRECT(\"zzz\"),5)",
                Number(5.0),
                "Excel: text naming nothing is #REF!; LibreOffice",
            ),
            (
                "INDIRECT(\"\")",
                Error("#REF!"),
                "Excel INDIRECT: invalid ref_text is #REF!",
            ),
            (
                "IFNA(INDIRECT(\"no such\"),5)",
                Error("#REF!"),
                "Excel: #REF!, not #N/A",
            ),
            (
                "IFERROR(INDIRECT(\"A1\"),0)",
                Refused,
                "spec: A1 reference unsupported",
            ),
            (
                "IFERROR(ROW(s.y),0)",
                Refused,
                "spec: ROW of a single named cell unsupported",
            ),
            (
                "IFERROR(WEEKDAY(60),0)",
                Refused,
                "spec: serial 60 unsupported",
            ),
            (
                "IFERROR(EDATE(60,1),0)",
                Refused,
                "spec: serial 60 unsupported",
            ),
            (
                "WEEKDAY(61)",
                Number(5.0),
                "1 Mar 1900 is a Thursday; LibreOffice",
            ),
        ]);
    }

    /// What a code review found of a refusal that lost its mark, and of an
    /// error that was given one. Excel may answer each of the first list:
    /// 2,000,000 values, TRUE for OFFSET's reference, 45293 for the date typed
    /// into the list, or takes no such formula (a number worked out as a
    /// lookup's range is Err:504 in `LibreOffice` 26.2); the last list is text
    /// in an array of one, #VALUE!
    #[test]
    fn a_refusal_keeps_its_mark_and_an_error_gets_none() {
        let ctx = h::table(&[
            ("a", h::numbers(&[1.0, 2.0, 3.0])),
            ("n", h::texts(&["x", "y", "z"])),
        ]);
        for argument in [
            "MATCH(7, 7 + 0, 0)",
            "XMATCH(7, 7 + 0)",
            "XLOOKUP(7, 7 + 0, 8)",
            "XLOOKUP(7, {7,8}, 8)",
            "VLOOKUP(7, 7 + 0, 1, FALSE)",
            "SUM(XLOOKUP({1;2}, t.a, CHOOSE({1,2}, t.a, t.a * 10)))",
            "SUM(SEQUENCE(2000, 1000))",
            "SUM(\"1/2/2024\")",
            "MAX(\"1/2/2024\", 1)",
            "MODE(\"1/2/2024\", 1, 1)",
            "NPV(0.1, \"1/2/2024\")",
            "NORM.DIST(1, 0, 1, \"1/2/2024\")",
            "SCENARIO(\"typo\", \"y\")",
            "SUMPRODUCT()",
            "ISREF(OFFSET(t.a, 0, 0, 2, 2))",
            "ISREF(LEFT())",
        ] {
            for formula in ["IFERROR(_, -999)", "COUNT(1, _)", "ISERROR(_)"] {
                let formula = formula.replace('_', argument);
                let got = h::eval(&formula, &ctx);
                assert!(got.as_ref().is_err_and(|e| e.refused), "{formula}: {got:?}");
            }
        }
        // One value looked up in the same table is the row 2 and 20
        // (`LibreOffice` 26.2), refused until E-LOOKUP-IN-A-SINGLE-VALUE
        let row = "IFERROR(SUM(XLOOKUP(2, t.a, CHOOSE({1,2}, t.a, t.a * 10))), -999)";
        h::is_exactly_in(row, &ctx, 22.0);
        let got = h::eval("COUNT(\"1/2/2024\")", &ctx);
        assert!(got.as_ref().is_err_and(|e| e.refused), "{got:?}");
        for argument in [
            "ISEVEN(FILTER(t.n, t.a = 1))",
            "EFFECT(FILTER(t.n, t.a = 1), 4)",
            "EDATE(FILTER(t.n, t.a = 1), 1)",
            "SUM(\"abc\")",
            "NORM.DIST(1, 0, 1, \"abc\")",
            // more rows, or columns, than a sheet has
            "SUM(SEQUENCE(1048577))",
            "SUM(SEQUENCE(100, 16385))",
            "SUM(SEQUENCE(-1))",
        ] {
            h::is_exactly_in(&format!("IFERROR({argument}, -999)"), &ctx, -999.0);
        }
        h::is_exactly_in("COUNT(\"abc\", 1)", &ctx, 1.0);
        h::is_exactly_in("SUM(SEQUENCE(1, 16384) * 0 + 1)", &ctx, 16_384.0);
    }

    /// What mutants of the code showed no test held. An array of one is its
    /// item where one value is taken, and a list of fallbacks is given whole
    /// to one value not found (`LibreOffice` 26.2: 6, 11 and 11). A date in a
    /// cell counts as the number it is; SUMPRODUCT takes 255 arrays (its
    /// page), and LET pairs and a calculation (its page)
    #[test]
    fn one_value_and_the_number_of_arguments() {
        let ctx = h::table(&[
            ("a", h::numbers(&[1.0, 2.0])),
            ("d", h::texts(&["2024-01-15", "2024-02-01"])),
        ]);
        let ones = |count: usize| format!("SUMPRODUCT({})", vec!["1"; count].join(","));
        for (formula, expected) in [
            ("SUM(SEQUENCE(1, {3}))", 6.0),
            ("SUM(XLOOKUP({9}, {1;2}, {10;20}, {5,6}))", 11.0),
            ("SUM(XLOOKUP(9, {1;2}, {10;20}, {5,6}))", 11.0),
            ("COUNT(INDEX(t.d, 1), 1)", 2.0),
            (ones(255).as_str(), 1.0),
        ] {
            h::is_exactly_in(formula, &ctx, expected);
        }
        for (formula, message) in [
            (ones(256).as_str(), "SUMPRODUCT takes 1 to 255 arrays"),
            ("LET(5)", "LET requires pairs of name/value"),
            ("LET(x, 1, y, 2)", "LET requires pairs of name/value"),
            ("SUM(SEQUENCE(1, {3,4}))", "single value"),
        ] {
            h::fails_in(formula, &ctx, message);
        }
        let days = Value::Array(vec![Value::Number(1.0), Value::Number(2.0)].into());
        let got = super::super::serial::parse_date_value(&days);
        assert!(got.as_ref().is_err_and(|e| e.refused), "{got:?}");
    }

    /// The blind agent's table
    fn blind() -> EvalContext {
        let mut ctx = EvalContext::new();
        let mut d = super::super::NameMap::default();
        d.insert(
            "t".to_string(),
            std::sync::Arc::new(h::texts(&["b", "A", "a", "B", "c", "b", "C", "a"])),
        );
        d.insert(
            "n".to_string(),
            std::sync::Arc::new(h::numbers(&[3.0, 1.0, 2.0, 3.0, 4.0, -1.0, 2.0, 0.5])),
        );
        ctx.tables.insert("d".to_string(), d);
        ctx
    }
}
