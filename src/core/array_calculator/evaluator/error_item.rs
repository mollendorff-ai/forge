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
    ) {
        AGGREGATE
    } else {
        OTHER
    }
}

/// What an item's error met by a reader that is no aggregate says: such a
/// reader may answer in Excel, so the error is not read as an answer
const UNREAD: &str = "met inside a function that does not hand an item's error on yet, so it is not read as an answer";

/// Whether `e` is an item's error met by a reader that may answer in Excel
/// ([`reader`]): what reads an error as an answer refuses it
pub(super) fn unread(e: &EvalError) -> bool {
    e.message.contains(UNREAD)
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
            let unread = if reader == OTHER && !unread(e) {
                format!("; {UNREAD}")
            } else {
                String::new()
            };
            return Err(EvalError::new(format!(
                "{} (item {} of {}{unread})",
                e.message,
                at + 1,
                grid.len()
            )));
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
            Err(EvalError::new(format!(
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
        for &(formula, expected, source) in BLIND_LET_ERRORS {
            match expected {
                "TRUE" | "FALSE" => {
                    assert_eq!(
                        h::truth(formula),
                        expected == "TRUE",
                        "{formula} ({source})"
                    );
                },
                // Forge's "Division by zero" is #DIV/0!
                "#DIV/0!" => h::fails_with(formula, "Division by zero"),
                number => h::is_exactly(formula, number.parse().unwrap()),
            }
        }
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
