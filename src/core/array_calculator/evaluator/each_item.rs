//! A function of one value given an array: the array of its results, each
//! item worked alone, as Excel does (roadmap E-TEXT-FUNCTIONS-OF-AN-ARRAY and
//! E-NUMBER-FUNCTIONS-OF-AN-ARRAY).
//!
//! Excel applies a function whose arguments are each one value (`LEN`,
//! `UPPER`, `MOD`, `ROUND`, `SIN`) to each item of an array it is given:
//! `LEN({"ab";"c"})` is `{2;1}`, `MOD({1;2;3}, 2)` is `{1;0;1}`, and two
//! arrays pair up item by item, as `+` pairs them. Forge read such an array
//! as one text, its printed form (`LEN` of eight letters was 24), or refused
//! it (`MOD requires numbers`).
//!
//! Each argument is evaluated once. The function is then called on each item,
//! its arguments given as the values already found ([`given`]), so an
//! argument is never evaluated again (a `ROUND` of a `ROUND` would double
//! its work at each level) and an empty cell stays an empty cell. An item
//! whose result is an error keeps it in its item, as Excel does (ADR-093):
//! `IFERROR(SQRT({4;-1}), 0)` is `{2;0}`, and `SUM(SQRT({4;-1}))` meets the
//! second item's `#NUM!` (`error_item.rs`).

use super::error_item::{holding, kept, one, unread};
use super::{EvalContext, EvalError, Expr, Grid, Value};

/// Whether `name` (upper case) is a function each of whose arguments is one
/// value: a text or a number, never a range it reads whole.
pub(super) fn of_one_value(name: &str) -> bool {
    matches!(
        name,
        // Text (text/)
        "LEN" | "LEFT" | "RIGHT" | "MID" | "UPPER" | "LOWER" | "TRIM" | "REPT"
            | "CONCATENATE" | "TEXT" | "VALUE" | "FIND" | "SEARCH" | "REPLACE"
            | "SUBSTITUTE" | "EXACT" | "DATEVALUE"
            // Numbers (math/)
            | "ABS" | "SQRT" | "POWER" | "POW" | "MOD" | "SIGN" | "ROUND" | "ROUNDUP"
            | "ROUNDDOWN" | "FLOOR" | "CEILING" | "MROUND" | "TRUNC" | "INT" | "EXP"
            | "LN" | "LOG10" | "LOG"
            // Angles (trig.rs)
            | "SIN" | "COS" | "TAN" | "ASIN" | "ACOS" | "ATAN" | "SINH" | "COSH"
            | "TANH" | "RADIANS" | "DEGREES"
            // Information (info.rs): what each value is (E-INFORMATION-OF-AN-ARRAY)
            | "ISNUMBER" | "ISTEXT" | "ISNONTEXT" | "ISLOGICAL" | "ISBLANK" | "N"
            // What reads an error as an answer, item by item (ADR-093)
            | "ISERROR" | "ISERR" | "ISNA" | "IFERROR" | "IFNA"
            // Dates and times (dates/, E-DATES-AND-PAYMENTS-OF-AN-ARRAY)
            | "YEAR" | "MONTH" | "DAY" | "HOUR" | "MINUTE" | "SECOND" | "WEEKDAY"
            | "DATE" | "TIME" | "DAYS" | "DAYS360" | "DATEDIF"
            // Loans and depreciation (financial.rs, schedule.rs), and normals
            | "PMT" | "PV" | "FV" | "NPER" | "RATE" | "IPMT" | "PPMT" | "SLN" | "SYD"
            | "DB" | "DDB" | "RRI"
            | "NORM.DIST" | "NORM.INV" | "NORM.S.DIST" | "NORM.S.INV"
            | "NOT"
    )
}

/// Whether argument `position` of `name` (upper case) is one value, so that
/// an array there gives an answer for each of its items: every argument of a
/// function of one value ([`of_one_value`]), and those beside the range
/// another reads whole, a criterion, a place or the value looked up
/// (E-COUNTIF-CRITERIA-ARRAY, E-K-AND-INDEX-OF-SEVERAL).
fn is_one_value(name: &str, position: usize) -> bool {
    match name {
        "COUNTIF" | "SUMIF" | "AVERAGEIF" | "LARGE" | "SMALL" | "PERCENTILE" | "PERCENTILE.INC"
        | "PERCENTILE.EXC" | "QUARTILE" | "QUARTILE.INC" | "QUARTILE.EXC" => position == 1,
        "COUNTIFS" => !position.is_multiple_of(2),
        "SUMIFS" | "AVERAGEIFS" | "MAXIFS" | "MINIFS" => position > 0 && position.is_multiple_of(2),
        "RANK" | "RANK.EQ" | "VLOOKUP" | "HLOOKUP" => position != 1,
        _ => of_one_value(name),
    }
}

/// Whether `name` (upper case) works each item of an array given where it
/// takes one value ([`is_one_value`], which no function has at neither of
/// its first two positions nor its third)
pub(super) fn works_each_item(name: &str) -> bool {
    (0..3).any(|position| is_one_value(name, position))
}

/// Whether `name` (upper case) reads an error as an answer: an IS function,
/// IFERROR or IFNA, to which an array of no items is the #CALC! Excel has
/// there (ISNUMBER of it FALSE, ISERROR TRUE, IFERROR its fallback)
fn reads_errors(name: &str) -> bool {
    name.starts_with("IS") || matches!(name, "IFERROR" | "IFNA")
}

/// What `expr` gave, a value or an error, when it is an argument already
/// evaluated by [`each_item`], which the function called is now reading.
pub(super) fn given(expr: &Expr, ctx: &EvalContext) -> Option<Result<Value, EvalError>> {
    let given = ctx.given.borrow();
    if given.is_empty() {
        return None;
    }
    let address = std::ptr::from_ref(expr) as usize;
    given
        .iter()
        .rev()
        .find(|(at, _)| *at == address)
        .map(|(_, value)| value.clone())
}

/// `value` when it is an array: by then an array of one item has been made
/// that item, so it has none or more than one
const fn grid(value: &Result<Value, EvalError>) -> Option<&Grid> {
    match value {
        Ok(Value::Array(grid)) => Some(grid),
        _ => None,
    }
}

/// The item of `grid` at `row` and `column` of the arrays paired up: its one
/// row or column repeated along the other's, as Excel repeats it, and
/// `None` past its rows or columns
pub(super) fn at(grid: &Grid, row: usize, column: usize) -> Option<&Value> {
    let row = if grid.rows() == 1 { 0 } else { row };
    let column = if grid.columns() == 1 { 0 } else { column };
    (row < grid.rows() && column < grid.columns()).then(|| &grid[row * grid.columns() + column])
}

/// The error of an item of `name`'s arrays past the rows or columns of one
pub(super) fn past(name: &str, row: usize, column: usize) -> EvalError {
    EvalError::new(format!(
        "#N/A: {name}'s arrays pair up only as far as the smaller (row {}, column {} is past one of them)",
        row + 1,
        column + 1
    ))
}

/// Call `name`, a function that takes one value somewhere
/// ([`works_each_item`]), by `call`: on its arguments' values, or on each item when one of them is an array of
/// more than one item. Arrays pair up by row and column, as the operators
/// pair them: an array of one row or one column is repeated along the
/// other's (`MOD({7;8;9}, {2,3})` is three rows of two), and past an array's
/// rows or columns an item is #N/A, as in Excel; an array of one item
/// is that item, an array of none is #CALC! (Excel has none: what would give
/// one is #CALC! there), and a single value is given to every call. An
/// argument in error is given as it is, to each call, so the function
/// reports it as it did. An item whose result is an error keeps it (ADR-093).
/// A range read whole beside the one value is given whole to every call.
pub(super) fn each_item(
    name: &str,
    args: &[Expr],
    ctx: &EvalContext,
    call: impl Fn() -> Result<Value, EvalError>,
) -> Result<Value, EvalError> {
    let none = || EvalError::new(format!("#CALC!: {name} is given an array of no items"));
    let values: Vec<Result<Value, EvalError>> = args
        .iter()
        .enumerate()
        .map(|(position, arg)| {
            holding(arg, ctx).and_then(|value| match value {
                value if !is_one_value(name, position) => Ok(value),
                // An array of one item is that item: LEN({"hello"}) is 5
                Value::Array(items) if items.len() == 1 => one(items[0].clone()),
                Value::Array(items) if items.is_empty() && reads_errors(name) => Err(none()),
                value => Ok(value),
            })
        })
        .collect();
    // An item's error met where Excel may have answered is not read as an
    // answer (error_item::unread)
    if reads_errors(name) {
        if let Some(e) = values.first().and_then(refused_in) {
            return Err(e.clone());
        }
    }
    let grids: Vec<&Grid> = values
        .iter()
        .enumerate()
        .filter(|(position, _)| is_one_value(name, *position))
        .filter_map(|(_, value)| grid(value))
        .collect();
    if grids.is_empty() {
        return with_given(args, values, ctx, &call);
    }
    if grids.iter().any(|grid| grid.is_empty()) {
        return Err(none());
    }
    let rows = grids.iter().map(|grid| grid.rows()).max().unwrap_or(1);
    let columns = grids.iter().map(|grid| grid.columns()).max().unwrap_or(1);
    // What IFERROR and IFNA give each item, for N to read it by
    let mut given = Vec::new();
    let outer = ctx.item.get();
    let results = (0..rows * columns)
        .map(|i| {
            let (row, column) = (i / columns, i % columns);
            ctx.item.set(Some((row, column)));
            // An item in error is given as its error, and a result in
            // error is kept in its item
            let item = values
                .iter()
                .enumerate()
                .map(|(position, value)| match value {
                    Ok(Value::Array(grid)) if is_one_value(name, position) => at(grid, row, column)
                        .cloned()
                        .map_or_else(|| Err(past(name, row, column)), one),
                    other => other.clone(),
                });
            let result = with_given(args, item.collect(), ctx, &call);
            if matches!(name, "IFERROR" | "IFNA") {
                given.push(super::typed::given_by(args).unwrap_or(args.len()));
            }
            kept(result.and_then(|result| finite(name, result)))
        })
        .collect::<Vec<_>>();
    // Each item gave an argument of its own: the call as a whole gave none
    // (IFERROR's choice, typed::record_given)
    super::typed::forget_given(args);
    if matches!(name, "IFERROR" | "IFNA") {
        super::typed::record_items(args, columns, given);
    }
    ctx.item.set(outer);
    // An error Excel may not give, met in a range given whole, is no item's
    // own, for IFERROR or COUNT to answer for: it is the whole call's
    let given = Ok(Value::Array(Grid::new(results, columns)));
    refused_in(&given).cloned().map_or(given, Err)
}

/// The error in `given`, or in an item of it, that is not read as an answer
/// ([`unread`])
fn refused_in(given: &Result<Value, EvalError>) -> Option<&EvalError> {
    match given {
        Err(e) => Some(e).filter(|e| unread(e)),
        Ok(Value::Array(items)) => items.iter().find_map(|item| match item {
            Value::Error(e) => Some(e).filter(|e| unread(e)),
            _ => None,
        }),
        Ok(_) => None,
    }
}

/// `call` with each argument of `args` given as what it gave in `values`
fn with_given(
    args: &[Expr],
    values: Vec<Result<Value, EvalError>>,
    ctx: &EvalContext,
    call: &impl Fn() -> Result<Value, EvalError>,
) -> Result<Value, EvalError> {
    let before = ctx.given.borrow().len();
    ctx.given.borrow_mut().extend(
        args.iter()
            .map(|arg| std::ptr::from_ref(arg) as usize)
            .zip(values),
    );
    let result = call();
    ctx.given.borrow_mut().truncate(before);
    result
}

/// `value`, the result of function `name`, unless it is a number too large
/// or none at all: Excel never gives one, it gives #NUM!
pub(super) fn finite(name: &str, value: Value) -> Result<Value, EvalError> {
    match value {
        Value::Number(n) if n.is_infinite() => {
            Err(EvalError::new(format!("#NUM!: {name} result is too large")))
        },
        Value::Number(n) if n.is_nan() => Err(EvalError::new(format!(
            "#NUM!: {name} has no result for these arguments"
        ))),
        value => Ok(value),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests as h;
    use super::super::{EvalContext, Value};

    /// The audit's table `d` (AU-MAP-ARRAY): `t`, eight one-letter texts,
    /// and `n`, eight numbers
    fn audit() -> EvalContext {
        let mut ctx = EvalContext::new();
        let column = |values: Vec<Value>| std::sync::Arc::new(values);
        let mut d = super::super::NameMap::default();
        d.insert(
            "t".to_string(),
            column(h::texts(&["b", "A", "a", "B", "c", "b", "C", "a"])),
        );
        d.insert(
            "n".to_string(),
            column(h::numbers(&[3.0, 1.0, 2.0, 3.0, 4.0, -1.0, 2.0, 0.5])),
        );
        ctx.tables.insert("d".to_string(), d);
        ctx
    }

    fn number(formula: &str) -> f64 {
        h::number_in(formula, &audit())
    }

    /// E-TEXT-FUNCTIONS-OF-AN-ARRAY's cases, each figure counted by hand:
    /// Forge gave 24, 7, 27, 1, 0 and 1, the lengths of the arrays' printed
    /// forms (`[b, A, a, B, c, b, C, a]` is 24 characters)
    #[test]
    fn a_function_of_one_text_works_on_each_item() {
        // eight texts of one letter each
        assert!(h::near(number("SUM(LEN(d.t))"), 8.0));
        // "ab" and "c": 2 + 1
        assert!(h::near(number("SUM(LEN({\"ab\";\"c\"}))"), 3.0));
        // 3, 1, 2, 3, 4, -1, 2, 0.5: 1+1+1+1+1+2+1+3
        assert!(h::near(number("SUM(LEN(d.n))"), 11.0));
        // one length for each of the eight
        assert!(h::near(number("ROWS(LEN(d.t))"), 8.0));
        // ab and c: 2 + 1 (the audit's SUM(LEN(UNIQUE(d.t))), 3 in Excel,
        // also waits on UNIQUE comparing text without case, E-UNIQUE-SORT-TEXT)
        assert!(h::near(
            number("SUM(LEN(UNIQUE({\"ab\";\"c\";\"ab\"})))"),
            3.0
        ));
        // b, B and b
        assert!(h::near(number("SUMPRODUCT(--(UPPER(d.t) = \"B\"))"), 3.0));
    }

    /// E-NUMBER-FUNCTIONS-OF-AN-ARRAY's cases, each figure by hand: Forge
    /// refused each (`MOD requires numbers`, `ABS requires a number`)
    #[test]
    fn a_function_of_one_number_works_on_each_item() {
        // 1, 0, 1
        assert!(h::near(number("SUM(MOD({1;2;3}, 2))"), 2.0));
        // 1+1+0+1+0+1+0+0.5, MOD(-1, 2) being 1
        assert!(h::near(number("SUM(MOD(d.n, 2))"), 4.5));
        // -1, 0, 1
        assert!(h::near(number("SUM(ABS(SEQUENCE(3, 1, -1)))"), 2.0));
        // 3+1+2+3+4-1+2+1, 0.5 rounding away from zero
        assert!(h::near(number("SUM(ROUND(d.n, 0))"), 15.0));
        // 3+1+2+3+4-1+2+0
        assert!(h::near(number("SUM(INT(d.n))"), 14.0));
        // 1 + sqrt 2 + sqrt 3 + 2
        assert!(h::near(
            number("SUM(SQRT(SEQUENCE(4)))"),
            1.0 + 2f64.sqrt() + 3f64.sqrt() + 2.0
        ));
        // 2 + 4 + 6 + 8 + 10
        assert!(h::near(
            number("SUM(FILTER(SEQUENCE(10), MOD(SEQUENCE(10), 2) = 0))"),
            30.0
        ));
    }

    /// Two arrays pair up item by item, and one value or an array of one
    /// item goes with each: by hand
    #[test]
    fn arrays_pair_up_and_one_value_goes_with_each() {
        // MOD(7, 2), MOD(8, 3), MOD(9, 4): 1 + 2 + 1
        assert!(h::near(number("SUM(MOD({7;8;9}, {2;3;4}))"), 4.0));
        // ROUND(1.25, 0), ROUND(1.25, 1), ROUND(1.25, 2): 1 + 1.3 + 1.25
        assert!(h::near(number("SUM(ROUND(1.25, {0;1;2}))"), 3.55));
        // "ab" and "cd", each with the one item "x"
        assert_eq!(
            h::eval("CONCATENATE({\"a\";\"c\"}, {\"x\"})", &EvalContext::new()),
            Ok(Value::Array(
                vec![Value::Text("ax".into()), Value::Text("cx".into())].into()
            ))
        );
        // ROUND(1.5, 1), ROUND(1.5, 2), ROUND(1.5, 3); TEXT(1, "0") and so on
        let ctx = h::array_ctx();
        assert!(h::near(h::number_in("SUM(ROUND(1.5, p.a))", &ctx), 4.5));
        assert_eq!(h::text_in("INDEX(TEXT(p.a, \"0\"), 3)", &ctx), "3");
        // MID("abcdef", {1;3}, 2): "ab" and "cd"
        assert_eq!(h::text("INDEX(MID(\"abcdef\", {1;3}, 2), 2)"), "cd");
    }

    /// One value, or an array of one item, is not lifted: the function gives
    /// one value, as it did
    #[test]
    fn one_value_gives_one_value() {
        h::is_exactly("LEN(\"abc\")", 3.0);
        h::is_exactly("ABS({-4})", 4.0);
        // an array of one item is its item, not its printed form "[hello]"
        h::is_exactly("LEN({\"hello\"})", 5.0);
        // an empty cell stays empty: LEN of it is 0, ABS of it 0
        let ctx = h::empty_cells();
        // 10, empty, 30, empty, 0: 2 + 0 + 2 + 0 + 1
        h::is_exactly_in("SUM(LEN(t.x))", &ctx, 5.0);
        h::is_exactly_in("SUM(LEN(t.b))", &ctx, 0.0);
        h::is_exactly_in("SUM(ABS(t.b))", &ctx, 0.0);
    }

    /// An error in one item stays in its item (ADR-093), so what reads an
    /// error as an answer reads it there alone, as Excel does. By hand from
    /// Excel's FIND, IS functions, IFERROR and TYPE pages: UPPER(d.t) is B,
    /// A, A, B, C, B, C, A, so FIND("B") is 1 in items 1, 4 and 6 and
    /// #VALUE! in the five others; FIND("B", d.t), case and all, finds item
    /// 4 alone, #VALUE! in seven; SQRT({4;-1}) is {2;#NUM!}; 1/{1;0} is
    /// {1;#DIV/0!}. Forge refused the first and the IS functions here, and
    /// gave 0 for IFERROR(1/{1;0}, 0), one value, in silence
    #[test]
    fn an_item_in_error_stays_in_its_item() {
        let ctx = audit();
        for (formula, expected) in [
            ("SUMPRODUCT(--ISNUMBER(FIND(\"B\", UPPER(d.t))))", 3.0),
            ("SUMPRODUCT(--ISERROR(FIND(\"B\", d.t)))", 7.0),
            // #VALUE! is no #N/A, and is an error ISERR counts
            ("SUMPRODUCT(--ISNA(FIND(\"B\", d.t)))", 0.0),
            ("SUMPRODUCT(--ISERR(FIND(\"B\", d.t)))", 7.0),
            // an error is no text, no logical value and no empty cell
            ("SUMPRODUCT(--ISTEXT(FIND(\"B\", d.t)))", 0.0),
            ("SUMPRODUCT(--ISNONTEXT(FIND(\"B\", d.t)))", 8.0),
            ("SUMPRODUCT(--ISLOGICAL(FIND(\"B\", d.t)))", 0.0),
            ("SUMPRODUCT(--ISBLANK(FIND(\"B\", d.t)))", 0.0),
            // TYPE of an array is 64, whatever its items hold
            ("TYPE(SQRT({4;-1}))", 64.0),
            // {2;0} and {1;0}
            ("SUM(IFERROR(SQRT({4;-1}), 0))", 2.0),
            ("SUM(IFERROR(1/{1;0}, 0))", 1.0),
        ] {
            assert!(h::near(h::number_in(formula, &ctx), expected), "{formula}");
        }
        // IFNA leaves an error that is no #N/A, and SUM meets it, naming it
        for formula in ["SUM(IFNA(SQRT({4;-1}), 0))", "SUM(SQRT({4;-1}))"] {
            assert_eq!(
                h::error_in(formula, &ctx),
                "Eval error: SQRT of negative number (item 2 of 2)",
                "{formula}"
            );
        }
        // an error of the whole argument is still read as an answer
        assert!(h::truth("ISERROR(SQRT(-1))"));
        h::is_exactly("IFERROR(SQRT(-1), 7)", 7.0);
        // said once, however deep: SQRT's item, through MOD's
        assert_eq!(
            h::error_in("MOD({1;2}, SQRT({4;-1}))", &ctx),
            "Eval error: SQRT of negative number (item 2 of 2)"
        );
    }

    /// What a call was given is its own: one formula, read again in the next
    /// row, reads that row's value and not the last one's ("abc" 3, "de" 2)
    #[test]
    fn a_formula_read_row_after_row_reads_each_row() {
        use crate::core::array_calculator::{parser::parse, tokenizer::tokenize};
        let mut ctx = h::table(&[("w", h::texts(&["abc", "de"]))]);
        let formula = parse(tokenize("LEN(t.w)").unwrap_or_default()).ok();
        let lengths: Vec<Option<Value>> = (0..2)
            .map(|row| {
                ctx.current_row = Some(row);
                formula
                    .as_ref()
                    .and_then(|f| super::super::evaluate(f, &ctx).ok())
            })
            .collect();
        assert_eq!(
            lengths,
            [Some(Value::Number(3.0)), Some(Value::Number(2.0))]
        );
        assert!(ctx.given.borrow().is_empty());
    }

    /// Arrays of two lengths, both above one, pair up as far as the shorter,
    /// and past it an item is #N/A, as in Excel; an item's error is the
    /// formula's when nothing reads it as an answer, naming the item
    #[test]
    fn past_the_shorter_array_or_in_error_an_item_is_its_error() {
        let ctx = EvalContext::new();
        // MOD(1, 1), MOD(2, 2), then #N/A
        assert_eq!(
            h::error_in("MOD({1;2;3}, {1;2})", &ctx),
            "Eval error: #N/A: MOD's arrays pair up only as far as the smaller (row 3, column 1 is past one of them) (item 3 of 3)"
        );
        h::is_exactly("SUM(IFNA(MOD({1;2;3}, {1;2}), 7))", 7.0);
        // the same by columns: MOD(1, 1), MOD(2, 2), then #N/A
        assert_eq!(
            h::error_in("MOD({1,2,3}, {1,2})", &ctx),
            "Eval error: #N/A: MOD's arrays pair up only as far as the smaller (row 1, column 3 is past one of them) (item 3 of 3)"
        );
        h::is_exactly("SUM(IFNA(MOD({1,2,3}, {1,2}), 7))", 7.0);
        assert_eq!(
            h::error_in("SQRT({4;-1})", &ctx),
            "Eval error: SQRT of negative number (item 2 of 2)"
        );
        // EXP(1000) is too large: #NUM! in Excel, as is -8 to the power 0.5
        assert_eq!(
            h::error_in("EXP({1;1000})", &ctx),
            "Eval error: #NUM!: EXP result is too large (item 2 of 2)"
        );
        assert_eq!(
            h::error_in("POWER({-8;4}, 0.5)", &ctx),
            "Eval error: #NUM!: negative base with a fractional exponent (item 1 of 2)"
        );
        // an array of no items, alone or beside a longer one (FILTER keeping
        // nothing; #CALC! in Excel)
        let ctx = h::table(&[
            ("v", h::numbers(&[10.0, 20.0])),
            ("f", h::numbers(&[0.0, 0.0])),
        ]);
        for formula in [
            "MOD(FILTER(t.v, t.f), 2)",
            "MOD({1;2}, FILTER(t.v, t.f))",
            "LEN(FILTER(t.v, t.f))",
            // IFNA leaves #CALC!, which is no #N/A
            "IFNA(FILTER(t.v, t.f), 5)",
        ] {
            assert!(h::error_in(formula, &ctx).contains("#CALC!"), "{formula}");
        }
        // what reads an error as an answer reads that #CALC! as one, as
        // Excel's IS functions and IFERROR read any error
        // (E-INFORMATION-OF-AN-ARRAY); N passes it on, as Excel's N does
        for (formula, expected) in [
            ("ISNUMBER(FILTER(t.v, t.f))", Value::Boolean(false)),
            ("ISBLANK(FILTER(t.v, t.f))", Value::Boolean(false)),
            ("ISERROR(FILTER(t.v, t.f))", Value::Boolean(true)),
            ("IFERROR(FILTER(t.v, t.f), 5)", Value::Number(5.0)),
        ] {
            assert_eq!(h::eval(formula, &ctx), Ok(expected), "{formula}");
        }
        assert!(h::error_in("N(FILTER(t.v, t.f))", &ctx).contains("#CALC!"));
        // an argument in error fails before any item is worked
        assert_eq!(h::error_in("LEN(1/0)", &ctx), h::error_in("1/0", &ctx));
        // only what reads an error as an answer refuses an error met where
        // Excel may have answered (error_item::unread): MOD reads its first
        // argument's #DIV/0! first, as it did
        assert_eq!(
            h::error_in("MOD(1/0, SORT(SQRT({4;-1})))", &ctx),
            h::error_in("1/0", &ctx)
        );
        // beside an array, in each item: the first item meets it
        assert_eq!(
            h::error_in("MOD({1;2}, 1/0)", &ctx),
            format!("{} (item 1 of 2)", h::error_in("1/0", &ctx))
        );
    }

    /// Blind cases (ADR-090): written by a fresh agent on another model from
    /// the two roadmap items and Excel's documented rules alone, never this
    /// code, each figure from a derivation in its comment, as it wrote them.
    /// Each case is calculated in a model of its own, so one refusal does not
    /// hide the others. The lint has its long figures written with
    /// separators, and pi / 2 and ln 10 as Rust's constants: the same figures.
    mod blind {
        use crate::core::array_calculator::ArrayCalculator;

        const MODEL: &str = "_forge_version: \"5.3.0\"\nd:\n  n: [2.5, -3, 0, 7, 10]\n  w: [\"apple\", \"Banana\", \"  kiwi \", \"\", \"cherry pie\"]\n  k: [1, 2, 3, 4, 5]\n";

        /// The figure of `formula` as the scalar `s.x` of the model, or
        /// `None` when the model does not calculate
        fn figure(formula: &str) -> Option<f64> {
            let text = format!("{MODEL}s:\n  x: {{formula: '{formula}'}}\n");
            crate::parser::parse_model_text("m.yaml", &text, &std::collections::HashMap::new())
                .ok()
                .and_then(|model| ArrayCalculator::new(model).calculate_all().ok())
                .and_then(|model| model.scalars.get("s.x").and_then(|s| s.value))
        }

        #[test]
        fn each_case_gives_its_figure() {
            let cases = [
                // apple 5, Banana 6, kiwi with spaces 7, empty 0, cherry pie 10: 5+6+7+0+10 = 28
                ("X1", "=SUM(LEN(d.w))", 28.0),
                // audit example: "ab" 2 + "c" 1 = 3
                ("X2", "=SUM(LEN({\"ab\";\"c\"}))", 3.0),
                // array of one item: LEN("hello") = 5
                ("X3", "=SUM(LEN({\"hello\"}))", 5.0),
                // empty text item has length 0, "a" 1: 0 + 1 = 1
                ("X4", "=SUM(LEN({\"\";\"a\"}))", 1.0),
                // numbers in an array are worked as text: "12345" 5, "-1.5" 4, "0" 1: 10
                ("X5", "=SUM(LEN({12345;-1.5;0}))", 10.0),
                // booleans as text: "TRUE" 4 + "FALSE" 5 = 9
                ("X6", "=SUM(LEN({TRUE;FALSE}))", 9.0),
                // UPPER of numbers keeps them as text: "1" 1 + "22" 2 = 3
                ("X7", "=SUM(LEN(UPPER({1;22})))", 3.0),
                // TRIM strips outer spaces: apple 5, Banana 6, kiwi 4, empty 0, cherry pie 10: 25
                ("X8", "=SUM(LEN(TRIM(d.w)))", 25.0),
                // UPPER keeps lengths: 5+6+7+0+10 = 28
                ("X9", "=SUM(LEN(UPPER(d.w)))", 28.0),
                // UPPER(d.w)="APPLE" is true for one item only (comparison is case-insensitive in Excel, but only "apple" is apple): 1
                ("X10", "=SUMPRODUCT(--(UPPER(d.w)=\"APPLE\"))", 1.0),
                // LOWER(d.w)="banana": only Banana matches: 1
                ("X11", "=SUMPRODUCT(--(LOWER(d.w)=\"banana\"))", 1.0),
                // LEFT(.,3) lengths: app 3, Ban 3, "  k" 3, empty 0, che 3 = 12
                ("X12", "=SUM(LEN(LEFT(d.w,3)))", 12.0),
                // LEFT with default 1 char: 1+1+1+0+1 = 4
                ("X13", "=SUM(LEN(LEFT(d.w)))", 4.0),
                // two arrays paired: LEFT(w,k) lengths min(len,k): 1, 2, 3, 0, 5 = 11
                ("X14", "=SUM(LEN(LEFT(d.w,d.k)))", 11.0),
                // RIGHT(.,2): "le" 2, "na" 2, "i " 2, empty 0, "ie" 2 = 8
                ("X15", "=SUM(LEN(RIGHT(d.w,2)))", 8.0),
                // MID(.,2,3): "ppl" 3, "ana" 3, " ki" 3, empty 0, "her" 3 = 12
                ("X16", "=SUM(LEN(MID(d.w,2,3)))", 12.0),
                // single text with array start: MID("abcdef",{5;6;7},2): "ef" 2, "f" 1, "" 0 = 3
                ("X17", "=SUM(LEN(MID(\"abcdef\",{5;6;7},2)))", 3.0),
                // single text with array count: LEFT("abcdef",{1;2;3}) lengths 1+2+3 = 6
                ("X18", "=SUM(LEN(LEFT(\"abcdef\",{1;2;3})))", 6.0),
                // REPT("ab",k) lengths 2k: 2*(1+2+3+4+5) = 30
                ("X19", "=SUM(LEN(REPT(\"ab\",d.k)))", 30.0),
                // REPT with zero count: 0 + 2 + 4 = 6
                ("X20", "=SUM(LEN(REPT(\"ab\",{0;1;2})))", 6.0),
                // CONCATENATE(w,"-",k) lengths: len(w)+1+1 each: 28 + 10 = 38
                ("X21", "=SUM(LEN(CONCATENATE(d.w,\"-\",d.k)))", 38.0),
                // TEXT(n,"0.0"): "2.5" 3, "-3.0" 4, "0.0" 3, "7.0" 3, "10.0" 4 = 17
                ("X22", "=SUM(LEN(TEXT(d.n,\"0.0\")))", 17.0),
                // TEXT(k*1000,"#,##0"): "1,000".."5,000" each 5 chars = 25
                ("X23", "=SUM(LEN(TEXT(d.k*1000,\"#,##0\")))", 25.0),
                // VALUE of trimmed texts: 10 + 2.5 = 12.5
                ("X24", "=SUM(VALUE(TRIM({\" 10 \";\"2.5 \"})))", 12.5),
                // VALUE: 1 + 2.5 - 3 + 100 = 100.5
                ("X25", "=SUM(VALUE({\"1\";\"2.5\";\"-3\";\"1e2\"}))", 100.5),
                // FIND("a", w&"a") (case sensitive; sentinel a appended): apple 1, Banana 2, "  kiwi a" 8, "a" 1, "cherry piea" 11 = 23
                ("X26", "=SUM(FIND(\"a\",d.w&\"a\"))", 23.0),
                // FIND with start 2 on w&"aa": apple 6, Banana 2, kiwi 8, "aa" 2, cherry 11 = 29
                ("X27", "=SUM(FIND(\"a\",d.w&\"aa\",2))", 29.0),
                // SEARCH is case-insensitive: "N" in LOWER(w)&"n" form: apple 6, Banana 3, kiwi 8, "" 1, cherry pie 11 = 29 (SEARCH("N", w&"n"))
                ("X28", "=SUM(SEARCH(\"N\",d.w&\"n\"))", 29.0),
                // FIND("N", w&"n") is case-sensitive, never matches the N-less texts except the sentinel? "n" lowercase differs from "N", so use FIND("N", w&"N"): apple 6, Banana 7, kiwi 8, "N" 1, cherry 11 = 33
                ("X29", "=SUM(FIND(\"N\",d.w&\"N\"))", 33.0),
                // REPLACE(w,1,2,"XYZ"): "XYZple" 6, "XYZnana" 7, "XYZkiwi " 8, "XYZ" 3, "XYZerry pie" 11 = 35
                ("X30", "=SUM(LEN(REPLACE(d.w,1,2,\"XYZ\")))", 35.0),
                // SUBSTITUTE(w,"a",""): apple 4, Banana (3 lowercase a) 3, kiwi 7, empty 0, cherry pie 10 = 24
                ("X31", "=SUM(LEN(SUBSTITUTE(d.w,\"a\",\"\")))", 24.0),
                // ABS(n): 2.5+3+0+7+10 = 22.5
                ("X32", "=SUM(ABS(d.n))", 22.5),
                // array of one item: ABS(-4) = 4
                ("X33", "=SUM(ABS({-4}))", 4.0),
                // array of one item: SQRT(16) = 4
                ("X34", "=SUM(SQRT({16}))", 4.0),
                // roadmap example: 1 + sqrt2 + sqrt3 + 2 = 6.146264369941973
                ("X35", "=SUM(SQRT(SEQUENCE(4)))", 6.146_264_369_941_973),
                // roadmap example: MOD 1,0,1 = 2
                ("X36", "=SUM(MOD({1;2;3},2))", 2.0),
                // MOD with negative divisor takes the divisor's sign: 7 mod -3 = -2, -7 mod -3 = -1, 8 mod -3 = -1: -4
                ("X37", "=SUM(MOD({7;-7;8},-3))", -4.0),
                // two arrays paired: MOD(7,-3) = -2, MOD(-7,3) = 2: 0
                ("X38", "=SUM(MOD({7;-7},{-3;3}))", 0.0),
                // MOD(n,3): 2.5 + 0 + 0 + 1 + 1 = 4.5
                ("X39", "=SUM(MOD(d.n,3))", 4.5),
                // SIGN(n): 1 -1 0 1 1 = 2
                ("X40", "=SUM(SIGN(d.n))", 2.0),
                // ROUND(n,0): 2.5->3, -3, 0, 7, 10 = 17
                ("X41", "=SUM(ROUND(d.n,0))", 17.0),
                // ROUND negative digits, half away from zero: 1234.5678->1200, -1250->-1300, 151->200: 100
                ("X42", "=SUM(ROUND({1234.5678;-1250;151},-2))", 100.0),
                // single value with array of digits: 3 + 3.1 + 3.14 + 3.142 = 12.382
                ("X43", "=SUM(ROUND(3.14159,{0;1;2;3}))", 12.382),
                // ROUNDUP away from zero: 2.1->3, -2.1->-3, 0.01->1: 1
                ("X44", "=SUM(ROUNDUP({2.1;-2.1;0.01},0))", 1.0),
                // ROUNDDOWN toward zero to 1 digit: 2.9 + -2.9 + 1.9 = 1.9
                ("X45", "=SUM(ROUNDDOWN({2.9;-2.9;1.99},1))", 1.9),
                // INT floors: n -> 2, -3, 0, 7, 10 = 16
                ("X46", "=SUM(INT(d.n))", 16.0),
                // INT of negatives floors: -3 + 2 + -1 = -2
                ("X47", "=SUM(INT({-2.5;2.5;-0.1}))", -2.0),
                // TRUNC toward zero: -2 + 2 + 0 = 0
                ("X48", "=SUM(TRUNC({-2.5;2.5;-0.1}))", 0.0),
                // FLOOR significance 2 (Excel 2010+): 2 + -4 + 6 = 4
                ("X49", "=SUM(FLOOR({2.5;-2.5;7},2))", 4.0),
                // CEILING significance 2: 4 + -2 + 8 = 10
                ("X50", "=SUM(CEILING({2.5;-2.5;7},2))", 10.0),
                // MROUND paired: MROUND(10,3)=9, MROUND(7,2)=8 (3.5 rounds up), MROUND(-9,-3)=-9: 8
                ("X51", "=SUM(MROUND({10;7;-9},{3;2;-3}))", 8.0),
                // POWER(k,2): 1+4+9+16+25 = 55
                ("X52", "=SUM(POWER(d.k,2))", 55.0),
                // POWER(2,{0..3}) = 1+2+4+8 = 15
                ("X53", "=SUM(POWER(2,{0;1;2;3}))", 15.0),
                // EXP(0)+EXP(1) = 1 + e = 3.718281828459045
                ("X54", "=SUM(EXP({0;1}))", 3.718_281_828_459_045),
                // LN(1)+LN(10) = 2.302585092994046
                ("X55", "=SUM(LN({1;10}))", std::f64::consts::LN_10),
                // LOG10: 0 + 1 + 3 = 4
                ("X56", "=SUM(LOG10({1;10;1000}))", 4.0),
                // LOG paired bases: log2(8) + log3(9) = 3 + 2 = 5
                ("X57", "=SUM(LOG({8;9},{2;3}))", 5.0),
                // ASIN(0)+ASIN(1) = pi/2 = 1.5707963267948966
                ("X61", "=SUM(ASIN({0;1}))", std::f64::consts::FRAC_PI_2),
                // ACOS(1)+ACOS(0) = 0 + pi/2 = 1.5707963267948966
                ("X62", "=SUM(ACOS({1;0}))", std::f64::consts::FRAC_PI_2),
                // ATAN(1)+ATAN(1) = pi/2 = 1.5707963267948966
                ("X63", "=SUM(ATAN({1;1}))", std::f64::consts::FRAC_PI_2),
                // SINH(0)+SINH(1) = 1.1752011936438014
                ("X64", "=SUM(SINH({0;1}))", 1.175_201_193_643_801_4),
                // COSH(0)+COSH(1) = 1 + 1.5430806348152437 = 2.5430806348152437
                ("X65", "=SUM(COSH({0;1}))", 2.543_080_634_815_243_7),
                // TANH(0)+TANH(1) = 0.7615941559557649
                ("X66", "=SUM(TANH({0;1}))", 0.761_594_155_955_764_9),
                // RADIANS(180)+RADIANS(90) = pi + pi/2 = 4.71238898038469
                ("X67", "=SUM(RADIANS({180;90}))", 4.712_388_980_384_69),
                // nested ROUND(SQRT(k),2): 1 + 1.41 + 1.73 + 2 + 2.24 = 8.38
                ("X69", "=SUM(ROUND(SQRT(d.k),2))", 8.38),
                // SUMPRODUCT of ABS(n) and k: 2.5*1 + 3*2 + 0 + 7*4 + 10*5 = 86.5
                ("X70", "=SUMPRODUCT(ABS(d.n),d.k)", 86.5),
                // SUMPRODUCT of LEN(w) and k: 5*1 + 6*2 + 7*3 + 0*4 + 10*5 = 88
                ("X71", "=SUMPRODUCT(LEN(d.w),d.k)", 88.0),
                // count of texts longer than 5: Banana, kiwi, cherry pie = 3
                ("X72", "=SUMPRODUCT(--(LEN(d.w)>5))", 3.0),
                // FILTER k where LEN(w)>5: rows 2,3,5 -> 2+3+5 = 10
                ("X73", "=SUM(FILTER(d.k,LEN(d.w)>5))", 10.0),
                // rows whose trimmed text is empty: only the empty item -> 1 row
                ("X74", "=ROWS(FILTER(d.k,LEN(TRIM(d.w))=0))", 1.0),
                // INDEX into an array result: LEN of the 3rd text "  kiwi " = 7
                ("X75", "=INDEX(LEN(d.w),3)", 7.0),
                // INDEX of an array result: LEN of the 5th text = 10
                ("X76", "=INDEX(LEN(d.w),5)", 10.0),
                // MAX of lengths = 10
                ("X77", "=MAX(LEN(d.w))", 10.0),
                // MIN of lengths (empty text) = 0
                ("X78", "=MIN(LEN(d.w))", 0.0),
                // AVERAGE of lengths = 28 / 5 = 5.6
                ("X79", "=AVERAGE(LEN(d.w))", 5.6),
                // ROWS of an array function result: 5 items
                ("X80", "=ROWS(UPPER(d.w))", 5.0),
            ];
            assert_eq!(wrong(&cases), Vec::<String>::new());
        }

        /// The four cases the agent wrote with `PI()` inside an array
        /// constant, which Excel refuses as a formula and Forge refuses with
        /// Excel's rule: rewritten with the constant's value written out (pi,
        /// pi / 2, pi / 4), by the maintainer's decision of 2026-12-12; each
        /// tests and expects what it did
        #[test]
        fn each_case_with_pi_written_out_gives_its_figure() {
            let cases = [
                // SIN(0)+SIN(pi/2) = 0+1 = 1; COS(0)+COS(pi) = 1-1 = 0 (combined below separately)
                ("X58", "=SUM(SIN({0;1.5707963267948966}))", 1.0),
                // COS(0)+COS(pi) = 1 + -1 = 0
                ("X59", "=SUM(COS({0;3.141592653589793}))", 0.0),
                // TAN(0)+TAN(pi/4) = 0 + 1 = 1 (floating 0.9999999999999999)
                ("X60", "=SUM(TAN({0;0.7853981633974483}))", 1.0),
                // DEGREES(pi)+DEGREES(pi/2) = 180 + 90 = 270
                (
                    "X68",
                    "=SUM(DEGREES({3.141592653589793;1.5707963267948966}))",
                    270.0,
                ),
            ];
            assert_eq!(wrong(&cases), Vec::<String>::new());
        }

        /// The cases whose figure is not the one expected (to 1E-9)
        fn wrong(cases: &[(&str, &str, f64)]) -> Vec<String> {
            cases
                .iter()
                .filter_map(|(name, formula, expected)| {
                    let got = figure(formula);
                    (!got.is_some_and(|n| (n - expected).abs() < 1e-9))
                        .then(|| format!("{name}: {formula} gave {got:?}, expected {expected}"))
                })
                .collect()
        }

        #[test]
        fn a_case_that_does_not_calculate_or_differs_is_reported() {
            assert_eq!(
                wrong(&[
                    ("one", "=SUM(d.k)", 15.0),
                    ("two", "=SUM(d.k)", 16.0),
                    ("bad", "=1 +", 0.0)
                ]),
                [
                    "two: =SUM(d.k) gave Some(15.0), expected 16".to_string(),
                    "bad: =1 + gave None, expected 0".to_string(),
                ]
            );
        }
    }

    /// Three rows: k 1, 1, 2; n 3, 1, 2; v 10, 20, 30; d 2024-01-15,
    /// 2023-02-01 and 2024-03-01; r 10%, 20%, 0
    fn rows() -> EvalContext {
        h::table(&[
            ("k", h::numbers(&[1.0, 1.0, 2.0])),
            ("n", h::numbers(&[3.0, 1.0, 2.0])),
            ("v", h::numbers(&[10.0, 20.0, 30.0])),
            ("d", h::texts(&["2024-01-15", "2023-02-01", "2024-03-01"])),
            ("r", h::numbers(&[0.1, 0.2, 0.0])),
        ])
    }

    /// A list of criteria gives an answer for each, as Excel's COUNTIF page
    /// sums them (E-COUNTIF-CRITERIA-ARRAY): it was one criterion no value
    /// meets, 0. By hand, each criterion alone and then the sum
    #[test]
    fn each_of_several_criteria_is_met_on_its_own() {
        for (formula, expected) in [
            // one 1 and one 2
            ("SUM(COUNTIF(t.n, {1,2}))", 2.0),
            ("SUM(COUNTIF(t.n, {\">1\";\"<3\"}))", 4.0),
            ("SUM(COUNTIF(t.n, t.n))", 3.0),
            // how many different values, the usual formula: 1/2 + 1/2 + 1
            ("SUMPRODUCT(1/COUNTIF(t.k, t.k))", 2.0),
            ("COUNTIF(t.n, {2})", 1.0),
            // rows 2 and 3: 20 + 30
            ("SUM(SUMIF(t.n, {1,2}, t.v))", 50.0),
            ("SUM(SUMIF(t.n, {1,2}))", 3.0),
            // k 1: 10 and 20, mean 15; k 2: 30
            ("SUM(AVERAGEIF(t.k, {1,2}, t.v))", 45.0),
            // k 1 and v over 10: 20; k 2: 30
            ("SUM(SUMIFS(t.v, t.k, {1,2}, t.v, \">10\"))", 50.0),
            ("SUM(COUNTIFS(t.k, {1,2}, t.v, \">10\"))", 2.0),
            // both lists pair up: k 1 and n 3, k 2 and n 2
            ("SUM(COUNTIFS(t.k, {1,2}, t.n, {3,2}))", 2.0),
            // and a row against a column is every pair: (1,3) (1,1) (2,3) (2,1)
            ("SUM(COUNTIFS(t.k, {1,2}, t.n, {3;1}))", 2.0),
            ("SUM(AVERAGEIFS(t.v, t.k, {1,2}))", 45.0),
            ("SUM(MAXIFS(t.v, t.k, {1,2}))", 50.0),
            ("SUM(MINIFS(t.v, t.k, {1,2}))", 40.0),
        ] {
            h::is_exactly_in(formula, &rows(), expected);
        }
        // the error of a criterion no row meets is its item's: 15 + 0
        h::is_exactly_in("SUM(IFERROR(AVERAGEIF(t.k, {1,9}, t.v), 0))", &rows(), 15.0);
        // in a row formula the range is whole and the criteria are the list
        h::is_exactly_in("SUM(COUNTIF(t.n, {1,2}))", &rows().with_row(0, 3), 2.0);
        h::is_exactly_in("COUNTIF(t.n, t.n)", &rows().with_row(0, 3), 1.0);
    }

    /// The one value beside a range (E-K-AND-INDEX-OF-SEVERAL): each of
    /// several is an answer, where the list was refused. By hand, and
    /// `LibreOffice` 24.2 gives LARGE's and VLOOKUP's
    #[test]
    fn each_of_several_places_beside_a_range() {
        for (formula, expected) in [
            // the two largest of 10, 20, 30, and the two smallest
            ("SUM(LARGE(t.v, {1,2}))", 50.0),
            ("SUM(SMALL(t.v, {1;2}))", 30.0),
            ("SUM(IFERROR(LARGE(t.v, {1,9}), 5))", 35.0),
            ("SUM(PERCENTILE(t.v, {0,0.5,1}))", 60.0),
            ("SUM(PERCENTILE.EXC(t.v, {0.25,0.5}))", 30.0),
            ("SUM(QUARTILE(t.v, {0,1}))", 25.0),
            ("SUM(QUARTILE.EXC(t.v, {1,2}))", 30.0),
            // 10 is third of the three and 30 first
            ("SUM(RANK({10,30}, t.v))", 4.0),
            ("SUM(RANK.EQ(t.v, t.v))", 6.0),
            // the value found and the one beside it: 2 + 30
            (
                "SUM(VLOOKUP(2, CHOOSE({1,2}, {1;2}, {10;30}), {1,2}, FALSE))",
                32.0,
            ),
            (
                "SUM(HLOOKUP(2, CHOOSE({1;2}, {1,2}, {10,30}), {1,2}, FALSE))",
                32.0,
            ),
        ] {
            h::is_exactly_in(formula, &rows(), expected);
        }
    }

    /// A date function, a payment and NOT of a whole column, each row's
    /// answer (E-DATES-AND-PAYMENTS-OF-AN-ARRAY): Excel's own way to add up a
    /// year, SUMPRODUCT((YEAR(dates)=2024)*amounts), was refused. By hand
    #[test]
    fn dates_and_payments_of_a_whole_column() {
        for (formula, expected) in [
            // 10 and 30 are 2024's, 10 alone January's
            ("SUMPRODUCT((YEAR(t.d)=2024)*t.v)", 40.0),
            ("SUMPRODUCT((MONTH(t.d)=1)*t.v)", 10.0),
            ("SUM(DAY(t.d))", 17.0),
            // Monday 2, Wednesday 4, Friday 6
            ("SUM(WEEKDAY(t.d))", 12.0),
            // 2024-01-01 is day 45292 and 2025-01-01 day 45658
            ("SUM(DATE({2024,2025}, 1, 1) * 1)", 90950.0),
            // to 2024-03-01: 46 days, 394 days (2024 has a February 29) and 0
            ("SUM(DAYS(DATE(2024,3,1), t.d))", 440.0),
            ("SUM(DATEDIF(t.d, DATE(2024,3,1), \"m\"))", 14.0),
            ("SUM(HOUR({0.25,0.5}))", 18.0),
            ("SUM(MINUTE({0.25,0.5}))", 0.0),
            ("SUM(SECOND({0.25,0.5}))", 0.0),
            ("SUM(TIME({6,12}, 0, 0))", 0.75),
            ("SUM(DAYS360(DATE(2024,{1,2},1), DATE(2024,3,1)))", 90.0),
            // a loan of 100 over one period: 110, 120 and 100
            ("SUM(PMT(t.r, 1, -100))", 330.0),
            ("SUM(FV(t.r, 1, 0, -100))", 330.0),
            ("SUM(PV(0, 1, -t.v))", 60.0),
            ("SUM(NPER(0, -t.v, 60))", 11.0),
            ("SUM(SLN(t.v, 0, 10))", 6.0),
            // the first period's interest, 10 and 20 of 100, and its principal
            ("SUM(IPMT({0.1,0.2}, 1, 1, -100))", 30.0),
            ("SUM(PPMT({0.1,0.2}, 1, 1, -100))", 200.0),
            ("SUM(NOT({0,1}) * 1)", 1.0),
        ] {
            let got = h::number_in(formula, &rows());
            assert!((got - expected).abs() < 1e-9, "{formula}: {got}");
        }
        // half of a normal lies under its mean, whatever its deviation
        h::is_exactly("SUM(NORM.S.DIST({0,0}, TRUE))", 1.0);
        h::is_exactly("SUM(NORM.DIST(5, {5;5;5}, 2, TRUE))", 1.5);
        h::is_exactly("SUM(NORM.INV(0.5, {1,2}, 3))", 3.0);
        h::is_exactly("SUM(NORM.S.INV({0.5,0.5}))", 0.0);
    }

    /// An error met inside a function that may answer in Excel is no item's
    /// answer: of k 1, 2 and 1/n 1/3, 1/2 the lookups give 1/3 + 1/2 in
    /// Excel (`LibreOffice` 24.2 agrees), which Forge cannot work while
    /// 1/0 is in the table, and it says so. It gave 200, the fallbacks, and
    /// COUNT 0 (found by a code review)
    #[test]
    fn an_error_not_read_as_an_answer_is_the_whole_calls() {
        let ctx = h::table(&[
            ("k", h::numbers(&[1.0, 2.0, 3.0])),
            ("n", h::numbers(&[3.0, 2.0, 0.0])),
        ]);
        let lookup = "VLOOKUP({1,2}, CHOOSE({1,2}, t.k, 1/t.n), 2, FALSE)";
        for formula in [
            format!("SUM(IFERROR({lookup}, 100))"),
            format!("COUNT({lookup})"),
            format!("SUMPRODUCT(--ISERROR({lookup}))"),
            "SUM(IFERROR(MOD({7,8}, SORT(SQRT({4;-1}))), 7))".to_string(),
        ] {
            h::fails_in(&formula, &ctx, "so it is not read as an answer");
        }
    }

    /// Blind cases (ADR-090) of the functions that work each item of a list,
    /// COUNT and COUNTA of an error, and the functions that read a whole
    /// column in a row formula: written by a fresh agent of another model from
    /// Excel's documented behaviour alone, each figure by hand and checked in
    /// `LibreOffice` 24.2 where it has the function. Two of its row formulas,
    /// `v-AVERAGE(v)` and `COUNT(1/n)`, are not here: its brief left out that
    /// a lone argument of AVERAGE and COUNT is the whole column (ADR-058). Its
    /// text scalar is written in the formula, as a scalar holds no text.
    mod blind_lists {
        use crate::core::array_calculator::ArrayCalculator;
        use crate::types::ParsedModel;

        const MODEL: &str = "_forge_version: \"5.4.0\"\nt:\n  k: [1, 1, 2, 3]\n  n: [3, 1, 2, 0]\n  v: [10, 20, 30, -5]\n  w: [\"a\", \"B\", \"b\", \"\"]\n  b: [1, null, 3, 4]\n  d: [2024-01-15, 2023-02-01, 2024-02-29, 1999-12-31]\n  r: [0.1, 0.2, 0, 0.05]\n";
        const OTHERS: &str = "u1:\n  one: [7]\nu2:\n  h: [2024-01-16, 2024-01-17]\n";

        /// The model with `row` in its table and `rest` after it, calculated
        fn calculated(row: &str, rest: &str) -> Result<ParsedModel, String> {
            let text = format!("{MODEL}{row}{OTHERS}{rest}");
            let files = std::collections::HashMap::new();
            crate::parser::parse_model_text("m.yaml", &text, &files)
                .and_then(|model| ArrayCalculator::new(model).calculate_all())
                .map_err(|e| e.to_string())
        }

        fn close(got: f64, expected: f64) -> bool {
            (got - expected).abs() <= 1e-9 * expected.abs().max(1.0)
        }

        const SCALARS: &[(&str, Result<f64, &str>, &str)] = &[
            ("SUM(COUNTIF(t.k, {1}))", Ok(2.0), "one-item list: two 1s"),
            ("SUM(COUNTIF(t.n, {1,2}))", Ok(2.0), "one 1 and one 2"),
            (
                "SUMPRODUCT(1/COUNTIF(t.k, t.k))",
                Ok(3.0),
                "distinct k = 1,2,3",
            ),
            (
                "SUM(COUNTIF(t.b, t.b))",
                Ok(3.0),
                "empty criterion cell is read as 0, no zero in b: 1+0+1+1 (Excel page)",
            ),
            (
                "SUMPRODUCT(1/COUNTIF(t.b, t.b))",
                Err("#DIV/0!"),
                "empty criterion counts 0, 1/0",
            ),
            (
                "SUM(COUNTIF(t.b, {\"<>\",\"\"}))",
                Ok(4.0),
                "3 non-blank + 1 blank",
            ),
            (
                "SUM(SUMIF(t.b, {\">=3\",\"<3\"}, t.v))",
                Ok(35.0),
                "(30-5)+10; blank matches neither",
            ),
            (
                "SUM(COUNTIF(t.w, {\"a\",\"b*\",\"?\"}))",
                Ok(6.0),
                "1 + 2 (B,b) + 3 one-char texts",
            ),
            (
                "SUM(SUMIF(t.w, {\"B\"}, t.v))",
                Ok(50.0),
                "case-insensitive: 20+30",
            ),
            (
                "SUM(COUNTIF(t.w, {\"<>b\",\"<>a\"}))",
                Ok(5.0),
                "<>b: a,\"\" =2; <>a: B,b,\"\" =3",
            ),
            ("SUM(COUNTIF(t.n, {\">=2\",\"<>1\"}))", Ok(5.0), "2 + 3"),
            (
                "SUM(COUNTIF(t.v, {\"<0\",\">0\",\"=-5\"}))",
                Ok(5.0),
                "1+3+1",
            ),
            ("SUM(COUNTIF(t.n, {7,-1}))", Ok(0.0), "nothing found"),
            (
                "SUM(COUNTIF(u1.one, t.k))",
                Ok(0.0),
                "one-cell range, none equals 7",
            ),
            ("SUM(COUNTIF(t.d, t.d))", Ok(4.0), "four distinct dates"),
            (
                "SUM(IF(COUNTIF(t.k, t.k)>1, t.v, 0))",
                Ok(30.0),
                "rows with repeated k: 10+20",
            ),
            (
                "SUMPRODUCT(COUNTIF(t.n, t.k), t.v)",
                Ok(55.0),
                "each k in 1,1,2,3 occurs once in n: sum v",
            ),
            (
                "SUM(SUMIFS(t.v, t.k, {1,2}, t.n, {1,2}))",
                Ok(50.0),
                "paired: (1,1)=20, (2,2)=30",
            ),
            (
                "SUM(SUMIFS(t.v, t.k, {1,2}, t.n, {3;2}))",
                Ok(40.0),
                "all pairs: 10+0+0+30",
            ),
            (
                "SUM(COUNTIFS(t.k, {1,2,3}, t.n, {3,2}))",
                Err("#N/A"),
                "third item past the smaller list",
            ),
            (
                "SUM(IFERROR(COUNTIFS(t.k, {1,2,3}, t.n, {3,2}), 100))",
                Ok(102.0),
                "1+1+100",
            ),
            (
                "SUM(COUNTIFS(t.k, {1,2}, t.n, {3}))",
                Ok(1.0),
                "one-item list repeats: (1,3)=1, (2,3)=0",
            ),
            ("SUM(AVERAGEIF(t.k, {1,9}, t.v))", Err("#DIV/0!"), "no k=9"),
            (
                "SUM(IFERROR(AVERAGEIF(t.k, {1,9}, t.v), 100))",
                Ok(115.0),
                "avg(10,20)=15, +100",
            ),
            ("SUM(AVERAGEIFS(t.v, t.k, {1,2}))", Ok(45.0), "15+30"),
            (
                "SUM(MAXIFS(t.v, t.k, {1,2,9}))",
                Ok(50.0),
                "20+30+0 (no match gives 0) (Excel page)",
            ),
            ("SUM(MINIFS(t.v, t.k, {1,3}))", Ok(5.0), "10 + -5"),
            ("SUM(LARGE(t.v, {1,2}))", Ok(50.0), "30+20"),
            ("SUM(SMALL(t.v, {1}))", Ok(-5.0), "one-item list"),
            ("SUM(LARGE(t.n, {1,5}))", Err("#NUM!"), "k=5 > 4"),
            (
                "SUM(IFERROR(LARGE(t.n, {1,5,0}), 100))",
                Ok(203.0),
                "3+100+100",
            ),
            (
                "SUM(IFERROR(SMALL(t.b, {1,4}), 50))",
                Ok(51.0),
                "blank ignored: only 3 numbers",
            ),
            ("SUM(PERCENTILE.INC(t.v, {0.25,0.5}))", Ok(21.25), "6.25+15"),
            (
                "SUM(IFERROR(PERCENTILE.EXC(t.v, {0.5,0.1}), 1000))",
                Ok(1015.0),
                "0.1*(4+1)<1 is #NUM!",
            ),
            ("SUM(PERCENTILE(t.n, {0,1}))", Ok(3.0), "min 0 + max 3"),
            ("SUM(QUARTILE(t.v, {1,3}))", Ok(28.75), "6.25+22.5"),
            ("SUM(QUARTILE.EXC(t.v, {1,3}))", Ok(26.25), "-1.25+27.5"),
            (
                "SUM(QUARTILE.INC(t.v, {4,5}))",
                Err("#NUM!"),
                "quart 5 invalid",
            ),
            (
                "SUMPRODUCT(RANK(t.k, t.k), t.v)",
                Ok(145.0),
                "ranks 3,3,2,1",
            ),
            (
                "SUM(IFERROR(RANK.EQ({1,9}, t.k), 100))",
                Ok(103.0),
                "rank of 1 is 3; 9 not in ref",
            ),
            (
                "SUM(VLOOKUP({1,2}, CHOOSE({1,2}, t.k, t.v), 2, FALSE))",
                Ok(40.0),
                "10+30",
            ),
            (
                "SUM(VLOOKUP(t.k, CHOOSE({1,2}, t.k, t.v), 2, FALSE))",
                Ok(45.0),
                "10+10+30-5",
            ),
            (
                "SUM(IFERROR(VLOOKUP({1,9}, CHOOSE({1,2}, t.k, t.v), 2, FALSE), 100))",
                Ok(110.0),
                "10+100",
            ),
            (
                "SUM(VLOOKUP(2, CHOOSE({1,2}, t.k, t.v), {1,2}, FALSE))",
                Ok(32.0),
                "2+30",
            ),
            (
                "SUM(IFERROR(VLOOKUP(2, CHOOSE({1,2}, t.k, t.v), {2,3}, FALSE), 100))",
                Ok(130.0),
                "column 3 is #REF!",
            ),
            (
                "SUM(VLOOKUP(2, CHOOSE({1,2}, t.k, t.v), {0}, FALSE))",
                Err("#VALUE!"),
                "index < 1",
            ),
            (
                "SUM(VLOOKUP({1,2}, CHOOSE({1,2}, t.k, t.v), {2,1}, FALSE))",
                Ok(12.0),
                "paired: 10 + 2",
            ),
            (
                "SUM(VLOOKUP({1,2}, CHOOSE({1,2}, t.k, t.v), {1;2}, FALSE))",
                Ok(43.0),
                "all pairs: 1+2+10+30",
            ),
            (
                "SUM(HLOOKUP({1,3}, CHOOSE({1;2}, {1,2,3}, {10,20,30}), 2, FALSE))",
                Ok(40.0),
                "10+30",
            ),
            (
                "SUM(HLOOKUP(2, CHOOSE({1;2}, {1,2,3}, {10,20,30}), {1,2}, FALSE))",
                Ok(22.0),
                "2+20",
            ),
            (
                "SUM(MATCH({\"b\",\"A\"}, t.w, 0))",
                Ok(3.0),
                "case-insensitive: 2+1",
            ),
            ("SUM(MATCH({1,9}, t.k, 0))", Err("#N/A"), "9 kept as #N/A"),
            (
                "COUNT(MATCH({1,9,2}, t.k, 0))",
                Ok(2.0),
                "error item not counted",
            ),
            (
                "COUNTA(MATCH({1,9,2}, t.k, 0))",
                Ok(3.0),
                "error item counted",
            ),
            (
                "SUM(IF(ISNA(MATCH(t.n, t.k, 0)), 1, 0))",
                Ok(1.0),
                "only 0 missing",
            ),
            (
                "SUM(XLOOKUP({1,2}, t.k, t.v))",
                Ok(40.0),
                "first match 10 + 30",
            ),
            ("SUM(XLOOKUP({1,9}, t.k, t.v))", Err("#N/A"), "9 not found"),
            (
                "SUM(XLOOKUP({1,9}, t.k, t.v, 100))",
                Ok(110.0),
                "if_not_found per item",
            ),
            (
                "SUM(XLOOKUP({1,2}, t.k, t.v, 1/0))",
                Ok(40.0),
                "all found, if_not_found unused",
            ),
            (
                "SUM(IFERROR(XLOOKUP({1,9}, t.k, t.v, 1/0), 7))",
                Ok(17.0),
                "10 + 7",
            ),
            (
                "XLOOKUP(9, t.k, t.v, 1/0)",
                Err("#DIV/0!"),
                "nothing found, fallback error",
            ),
            (
                "SUM(XLOOKUP({2.5,0}, t.k, t.v, 100, -1))",
                Ok(130.0),
                "next smaller 2 ->30; none below 0 ->100",
            ),
            (
                "SUM(XLOOKUP({1}, t.k, t.v, 0, 0, -1))",
                Ok(20.0),
                "search last to first",
            ),
            (
                "SUM(IFERROR(XMATCH({0,9}, t.k, 1), 50))",
                Ok(51.0),
                "next larger of 0 is pos 1; 9 none",
            ),
            (
                "SUM(XMATCH({1,3}, t.k, 0, -1))",
                Ok(6.0),
                "last 1 is pos 2, 3 at 4",
            ),
            ("SUM(YEAR(t.d))", Ok(8070.0), "2024+2023+2024+1999"),
            ("SUM(DAY(t.d))", Ok(76.0), "15+1+29+31"),
            (
                "SUM(YEAR(t.b))",
                Ok(7600.0),
                "serials 1,0,3,4 all year 1900 in Excel (LibreOffice epoch differs)",
            ),
            (
                "SUM(DAY(t.b))",
                Ok(8.0),
                "Excel: serial 0 is 'January 0', day 0: 1+0+3+4",
            ),
            (
                "SUM(WEEKDAY(t.d, 2))",
                Ok(13.0),
                "Mon,Wed,Thu,Fri = 1+3+4+5",
            ),
            ("SUM(HOUR(t.r))", Ok(7.0), "2.4h,4.8h,0,1.2h"),
            ("SUM(MINUTE(t.r))", Ok(84.0), "24+48+0+12"),
            ("SUM(MONTH(DATE(2024, t.k, 1)))", Ok(7.0), "1+1+2+3"),
            ("SUM(TIME({1,2}, 0, 0))*24", Ok(3.0), "1h+2h"),
            (
                "SUM(DAYS(t.d, DATE(2024,1,1)))",
                Ok(-9028.0),
                "calendar differences",
            ),
            (
                "SUM(DAYS360(t.d, DATE(2024,6,15)))",
                Ok(9554.0),
                "US 30/360; Feb month-end start counts as 30 (Excel page)",
            ),
            (
                "SUM(DATEDIF(t.d, DATE(2024,12,31), \"y\"))",
                Ok(26.0),
                "0+1+0+25",
            ),
            (
                "SUM(IFERROR(DATEDIF(t.d, DATE(2024,1,15), \"d\"), 1000))",
                Ok(10_129.0),
                "start after end is #NUM!",
            ),
            (
                "DATE(9999,12,31)",
                Ok(2_958_465.0),
                "last Excel date (Excel page)",
            ),
            (
                "DATE(10000,1,1)",
                Err("#NUM!"),
                "year >= 10000 (Excel page)",
            ),
            (
                "SUM(DATE(9999, 12, {31,32}))",
                Err("#NUM!"),
                "second item past 9999-12-31",
            ),
            (
                "SUM(IFERROR(DATE(9999, 12, {31,32}), 0))",
                Ok(2_958_465.0),
                "only first item valid",
            ),
            ("EDATE(DATE(9999,12,1), 1)", Err("#NUM!"), "past 9999-12-31"),
            (
                "WORKDAY(DATE(9999,12,31), 1)",
                Err("#NUM!"),
                "past 9999-12-31",
            ),
            (
                "SUM(PMT(t.r, 12, 1000))",
                Ok(-568.187_023_358_217_9),
                "annuity formula per rate",
            ),
            ("SUM(PV(0, {1,2}, -100))", Ok(300.0), "100+200"),
            ("SUM(FV(0.1, {1,2}, 0, -100))", Ok(231.0), "110+121"),
            ("SUM(NPER(0, {-10,-20}, 100))", Ok(15.0), "10+5"),
            ("SUM(RATE({1,2}, 0, -100, 121))", Ok(0.31), "0.21+0.1"),
            (
                "SUM(IPMT(0.1, {1,2}, 2, -100))",
                Ok(15.238_095_238_095_24),
                "interest on 100 then on remaining balance",
            ),
            (
                "SUM(PPMT(0.1, {1,2}, 2, -100))",
                Ok(100.0),
                "principal parts repay 100",
            ),
            (
                "SUM(IFERROR(IPMT(0.1, {0,3}, 2, -100), 1))",
                Ok(2.0),
                "per outside 1..nper is #NUM!",
            ),
            ("SUM(SLN(100, 10, {1,2}))", Ok(135.0), "90+45"),
            (
                "SUM(SYD(100, 10, 3, {1,2,3}))",
                Ok(90.0),
                "whole depreciable base",
            ),
            (
                "SUM(DB(1000, 100, 3, {1,2,3}))",
                Ok(900.102_655_999_999_9),
                "rate rounded to 0.536 (Excel page)",
            ),
            (
                "SUM(DDB(1000, 100, 3, {1,2,3}))",
                Ok(900.0),
                "last year capped at salvage (Excel page)",
            ),
            ("SUM(RRI({1,2}, 100, 121))", Ok(0.31), "0.21+0.1"),
            (
                "SUM(NORM.S.DIST({0,1}, TRUE))",
                Ok(1.341_344_746_068_542_8),
                "Phi(0)+Phi(1)",
            ),
            (
                "SUM(IFERROR(NORM.S.INV({0.5,0}), 9))",
                Ok(9.0),
                "0 + 9 (p=0 is #NUM!)",
            ),
            (
                "SUM(NORM.DIST(t.n, 1, 2, TRUE))",
                Ok(2.341_344_746_068_543),
                "Phi((n-1)/2)",
            ),
            (
                "SUM(NORM.INV({0.5,0.975}, 10, 2))",
                Ok(23.919_927_969_080_106),
                "10 + (10+2*z.975)",
            ),
            ("SUM(NORM.DIST(t.n, 1, 0, TRUE))", Err("#NUM!"), "sd <= 0"),
            ("SUM(IF(NOT(t.n), 1, 0))", Ok(1.0), "only 0 is FALSE"),
            (
                "SUM(IF(NOT(t.b), 1, 0))",
                Ok(1.0),
                "blank is FALSE, NOT gives TRUE",
            ),
            ("NOT(\"abc\")", Err("#VALUE!"), "text is not logical"),
            ("YEAR(\"abc\")", Err("#VALUE!"), "non-date text"),
            (
                "COUNT(1/0, 1)",
                Ok(1.0),
                "error argument not counted (Excel page)",
            ),
            ("COUNTA(NA(), 1)", Ok(2.0), "error counted (Excel page)"),
            ("COUNT(1/t.n)", Ok(3.0), "one #DIV/0! item"),
            ("COUNTA(1/t.n)", Ok(4.0), "error item counted"),
            ("COUNT(LARGE(t.n, {1,9}))", Ok(1.0), "#NUM! item skipped"),
            ("COUNTUNIQUE(t.k)", Ok(3.0), "1,2,3"),
            (
                "COUNTUNIQUE(t.w)",
                Ok(3.0),
                "UNIQUE ignores case: a, B, \"\"",
            ),
        ];

        const ROWS: &[(&str, [f64; 4], &str)] = &[
            (
                "k*10+COUNTUNIQUE(k)",
                [13.0, 13.0, 23.0, 33.0],
                "COUNTUNIQUE reads whole column",
            ),
            (
                "VARP(n)*k",
                [1.25, 1.25, 2.5, 3.75],
                "VARP of 3,1,2,0 = 1.25",
            ),
            (
                "STDEVP(n)+n",
                [
                    4.118_033_988_749_895,
                    2.118_033_988_749_895,
                    3.118_033_988_749_895,
                    1.118_033_988_749_895,
                ],
                "STDEVP whole column",
            ),
            (
                "NETWORKDAYS(d, DATE(2024,1,19), u2.h)",
                [3.0, 251.0, -30.0, 6274.0],
                "Mon-Fri minus both holidays, negative if start later",
            ),
            (
                "WORKDAY(d, 1, u2.h)",
                [45_309.0, 44_959.0, 45_352.0, 36_528.0],
                "next working day, both holidays skipped",
            ),
            (
                "SUM(LARGE({5,3,8}, {1,2}))+k",
                [14.0, 14.0, 15.0, 16.0],
                "8+5 plus k",
            ),
            (
                "XLOOKUP(k, {1,2}, {100,200}, -1)",
                [100.0, 100.0, 200.0, -1.0],
                "per row",
            ),
            ("MATCH(n, {0,1,2,3}, 0)", [4.0, 2.0, 3.0, 1.0], "per row"),
            (
                "SUM(COUNTIF(u2.h, d))+WEEKDAY(d, 2)",
                [1.0, 3.0, 4.0, 5.0],
                "no d equals a holiday; weekday per row",
            ),
        ];

        /// An error is the case's code, where Forge's message has a code
        #[test]
        fn each_scalar_gives_its_figure() {
            for (formula, expected, why) in SCALARS {
                let quoted = formula.replace('\'', "\'\'");
                let scalar = format!("o:\n  x: {{formula: '={quoted}'}}\n");
                let got = calculated("", &scalar)
                    .map(|model| model.scalars["o.x"].value.unwrap_or(f64::NAN));
                let agrees = match expected {
                    Ok(expected) => got.as_ref().is_ok_and(|got| close(*got, *expected)),
                    Err(code) => got
                        .as_ref()
                        .is_err_and(|e| e.contains(code) || !e.contains('#')),
                };
                assert!(agrees, "{formula}: {got:?}, not {expected:?} ({why})");
            }
        }

        #[test]
        fn each_row_formula_gives_its_rows() {
            for (formula, expected, why) in ROWS {
                let quoted = formula.replace('\'', "\'\'");
                // each row read by itself, a date as its day number
                let rest = "o:\n  x0: {formula: '=INDEX(t.x, 1) * 1'}\n  x1: {formula: '=INDEX(t.x, 2) * 1'}\n  x2: {formula: '=INDEX(t.x, 3) * 1'}\n  x3: {formula: '=INDEX(t.x, 4) * 1'}\n";
                let model = calculated(&format!("  x: '={quoted}'\n"), rest).unwrap();
                for (row, expected) in expected.iter().enumerate() {
                    let got = model.scalars[&format!("o.x{row}")]
                        .value
                        .unwrap_or(f64::NAN);
                    assert!(close(got, *expected), "{formula}, row {row}: {got} ({why})");
                }
            }
        }
    }
}
