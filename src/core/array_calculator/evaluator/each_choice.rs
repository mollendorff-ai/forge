//! `IF`, `CHOOSE`, `IFS` and `SWITCH` given an array to choose by: each item
//! is given a result of its own, as in Excel (ADR-094).
//!
//! `SUM(CHOOSE({1,2}, 5, 6))` is 11. The arrays pair up by row and column, as
//! the operators and the functions of one value pair them (`each_item.rs`):
//! an array of one row or one column is repeated along the other's, so
//! `IF({TRUE,FALSE}, 1, {10;11})` is two rows of two, and past an array's
//! rows or columns an item is #N/A.
//!
//! An item's error, of what it is chosen by or of the result it is given,
//! stays in the item (ADR-093), and an error in a result no item is given is
//! no error: `SUM(IF(a > 0, 10 / a, 0))` with a = 0, 1, 2 is 15.

use super::each_item::past;
use super::error_item::{holding, kept, one};
use super::typed::{self, Texts};
use super::{evaluate_reference, info, EvalContext, EvalError, Expr, Grid, Value};
use crate::core::array_calculator::whole_column::references_by_row;

/// What an argument gave, a value or an error
type Given = Result<Value, EvalError>;

/// An argument's items as they pair up with the other arguments': how far
/// apart two are from one row to the next and from one column to the next,
/// 0 where its one row, column or value is repeated
enum Paired<'v> {
    Items {
        items: &'v [Value],
        rows: usize,
        columns: usize,
        step: (usize, usize),
    },
    Error(&'v EvalError),
}

impl<'v> Paired<'v> {
    fn new(value: &'v Given) -> Self {
        match value {
            Ok(Value::Array(grid)) => {
                let (rows, columns) = (grid.rows(), grid.columns());
                Self::Items {
                    items: grid.items(),
                    rows,
                    columns,
                    step: (
                        if rows == 1 { 0 } else { columns },
                        usize::from(columns != 1),
                    ),
                }
            },
            Ok(one) => Self::Items {
                items: std::slice::from_ref(one),
                rows: 1,
                columns: 1,
                step: (0, 0),
            },
            Err(e) => Self::Error(e),
        }
    }
}

/// The items of a call's arguments at one place of the arrays paired up
pub(super) struct Items<'v> {
    name: &'v str,
    arguments: &'v [Paired<'v>],
    place: (usize, usize),
}

impl<'v> Items<'v> {
    /// The item of the argument at `at`, its error the error
    pub(super) fn at(&self, at: usize) -> Result<&'v Value, EvalError> {
        let (row, column) = self.place;
        match &self.arguments[at] {
            Paired::Items {
                items,
                rows,
                columns,
                step,
            } => {
                if (step.0 > 0 && row >= *rows) || (step.1 > 0 && column >= *columns) {
                    return Err(past(self.name, row, column));
                }
                match &items[row * step.0 + column * step.1] {
                    Value::Error(e) => Err(e.clone()),
                    value => Ok(value),
                }
            },
            Paired::Error(e) => Err((*e).clone()),
        }
    }
}

/// The array of what the call `name(args)` gives item by item. `known` holds
/// the arguments already evaluated, by their place; the others are evaluated
/// here, once each. `pick` says which argument an item is given, from the
/// arguments' items there; one past the arguments is `IF` with no else, an
/// item left empty, which aggregates skip.
pub(super) fn each_choice(
    name: &str,
    args: &[Expr],
    known: Vec<(usize, Value)>,
    ctx: &EvalContext,
    pick: impl Fn(&Items) -> Result<usize, EvalError>,
) -> Value {
    typed::forget_given(args);
    let mut values: Vec<Option<Value>> = vec![None; args.len()];
    for (at, value) in known {
        values[at] = Some(value);
    }
    let values: Vec<Given> = values
        .into_iter()
        .zip(args)
        .map(|(value, arg)| {
            typed::forget_call(arg);
            value.map_or_else(|| whole_or_by_row(arg, ctx), Ok)
        })
        .collect();
    let grids = || {
        values.iter().filter_map(|value| match value {
            Ok(Value::Array(grid)) => Some(grid),
            _ => None,
        })
    };
    let rows = grids().map(Grid::rows).max().unwrap_or(1);
    let columns = grids().map(Grid::columns).max().unwrap_or(1);
    let arguments: Vec<Paired> = values.iter().map(Paired::new).collect();
    // The argument each item is given, so that N reads the item by it
    let count = rows * columns;
    let mut given = Vec::with_capacity(count);
    let items = (0..count)
        .map(|i| {
            let items = Items {
                name,
                arguments: &arguments,
                place: (i / columns, i % columns),
            };
            let picked = pick(&items);
            // One whose choice is in error is given none
            given.push(*picked.as_ref().unwrap_or(&args.len()));
            kept(picked.and_then(|at| {
                if at < args.len() {
                    items.at(at).cloned()
                } else {
                    Ok(Value::Null)
                }
            }))
        })
        .collect::<Vec<_>>();
    typed::record_items(args, columns, given);
    Value::Array(Grid::new(items, columns))
}

/// What `arg` gives; when that is an error as a whole, because a function of
/// one value refuses a column (`PMT(t.rate, 10, 1000)`), the column of what
/// it gives at each row, which is what Excel makes of it. A row formula is
/// at one row already, so its error stays
fn whole_or_by_row(arg: &Expr, ctx: &EvalContext) -> Given {
    let whole = holding(arg, ctx);
    if whole.is_ok() || ctx.row().is_some() {
        return whole;
    }
    rows_read(arg, ctx).map_or(whole, |rows| Ok(by_row(arg, rows, ctx)))
}

/// How many rows the columns `arg` reads row by row have: `None` when it
/// reads none so, or columns of two lengths
fn rows_read(arg: &Expr, ctx: &EvalContext) -> Option<usize> {
    let mut lengths = references_by_row(arg)?.into_iter().filter_map(|reference| {
        match evaluate_reference(reference, ctx) {
            Ok(Value::Array(grid)) => Some(grid.len()),
            _ => None,
        }
    });
    let rows = lengths.next()?;
    lengths.all(|length| length == rows).then_some(rows)
}

/// The column of what `arg` gives at each of `rows` rows, an error in its
/// item, and which of it is text, for N to read it by
fn by_row(arg: &Expr, rows: usize, ctx: &EvalContext) -> Value {
    let mut row_ctx = ctx.clone();
    row_ctx.formula_row = Some(ctx.row_number());
    row_ctx.row_count = Some(rows);
    row_ctx.hidden_row.set(0);
    row_ctx.whole_args.borrow_mut().clear();
    row_ctx.item.set(None);
    let mut texts = Vec::with_capacity(rows);
    let items = (0..rows)
        .map(|row| {
            row_ctx.current_row = Some(row);
            let item = holding(arg, &row_ctx).and_then(one_item);
            texts.push(info::typed_text(arg, &row_ctx));
            kept(item)
        })
        .collect::<Vec<_>>();
    // A column is an array, whose items are not typed into a list
    typed::record_call(arg, Texts::new(1, texts), false);
    Value::Array(items.into())
}

/// `value` as one item: an array of one is it, and one of more does not fit
fn one_item(value: Value) -> Given {
    match value {
        Value::Array(grid) if grid.len() == 1 => one(grid[0].clone()),
        Value::Array(_) => Err(EvalError::refusal(
            "#VALUE!: an array at one row of a column does not fit in its item",
        )),
        value => Ok(value),
    }
}

/// Whether `value` is an array to choose by item: one of a single item is
/// that item
pub(super) fn is_by_item(value: &Value) -> bool {
    matches!(value, Value::Array(grid) if grid.len() != 1)
}

#[cfg(test)]
mod tests {
    use crate::core::array_calculator::evaluator::{tests as h, Value};

    /// The three sums the audit lane reported (E-CHOOSE-SWITCH-IFS-OF-AN-ARRAY),
    /// 5 + 6 by hand and `LibreOffice` 26.2 as an array formula, and whole
    /// columns chosen by a row, a table of two columns: 1 + 2 + 30 + 40 is
    /// 73. Forge refused each
    #[test]
    fn choose_ifs_and_switch_work_item_by_item() {
        let ctx = h::table(&[
            ("a", h::numbers(&[1.0, 2.0])),
            ("b", h::numbers(&[30.0, 40.0])),
        ]);
        for (formula, expected) in [
            ("SUM(CHOOSE({1,2}, 5, 6))", 11.0),
            ("SUM(IFS({TRUE,FALSE}, 5, TRUE, 6))", 11.0),
            ("SUM(SWITCH({1,2}, 1, 5, 2, 6))", 11.0),
            ("SUM(CHOOSE({1,2}, t.a, t.b))", 73.0),
            ("COLUMNS(CHOOSE({1,2}, t.a, t.b))", 2.0),
        ] {
            h::is_exactly_in(formula, &ctx, expected);
        }
    }

    /// A row and a column make a grid, as the operators make one (Excel's
    /// array formulas page): 1, 10 / 1, 11 is 23. Found by the blind cases
    /// of E-TYPED-TEXT-ITEMS-THROUGH-A-NAME; Forge gave 12, one row
    #[test]
    fn if_pairs_a_row_with_a_column() {
        h::is_exactly("SUM(IF({TRUE,FALSE}, 1, {10;11}))", 23.0);
        h::is_exactly("ROWS(IF({TRUE,FALSE}, 1, {10;11}))", 2.0);
    }

    /// An argument that a function of one value refuses as a whole column is
    /// the column it gives row by row: ISEVEN of 1, 2, 4 is FALSE, TRUE,
    /// TRUE, two of the three. A row pairs with that column as a grid:
    /// `{TRUE,TRUE,FALSE}` gives it twice and 0 once, 4 by hand. So are a
    /// condition of IFS and a value SWITCH matches read: 3 + 2 + 2 and
    /// 5 + 3 + 3 (`LibreOffice` 24.2 gives each as an array formula)
    #[test]
    fn an_argument_refused_as_a_whole_is_its_column_row_by_row() {
        let ctx = h::table(&[("a", h::numbers(&[1.0, 2.0, 4.0]))]);
        h::is_exactly_in("SUM(IFS(t.a > 9, 1, ISEVEN(t.a), 2, TRUE, 3))", &ctx, 7.0);
        h::is_exactly_in(
            "SUM(SWITCH(t.a > 0, FALSE, 1, ISODD(t.a), 5, 3))",
            &ctx,
            11.0,
        );
        h::is_exactly_in("SUMPRODUCT(--CHOOSE(t.a * 0 + 1, ISEVEN(t.a)))", &ctx, 2.0);
        h::is_exactly_in(
            "SUMPRODUCT(--IFS({TRUE,TRUE,FALSE}, ISEVEN(t.a), TRUE, 0))",
            &ctx,
            4.0,
        );
    }

    /// PMT of rates 1% and 2% over 10 periods for 1,000 is -105.582077 and
    /// -111.326528 (the annuity formula, worked in Python): a row of two
    /// choices pairs with that column as a grid, so its first choice is
    /// their sum. Found by a code review: Forge gave the first rate's alone.
    /// The date text of the second row is text to N, and the first row's
    /// date is not (45292, 2024-01-01's day number by hand)
    #[test]
    fn a_column_worked_row_by_row_pairs_as_a_column() {
        let ctx = h::table(&[("r", h::numbers(&[0.01, 0.02]))]);
        let both = -216.908_604_416_488;
        for formula in [
            "SUM(CHOOSE({1,2}, PMT(t.r, 10, 1000), 0))",
            "SUM(IF({TRUE,FALSE}, PMT(t.r, 10, 1000), 0))",
        ] {
            let sum = h::number_in(formula, &ctx);
            assert!(h::near(sum, both), "{formula}: {sum}");
        }
        h::is_exactly_in(
            "SUM(N(IF(t.r > 0, IF(PMT(t.r, 10, 1000) < -111, \"2024-01-15\", DATE(2024,1,1)))))",
            &ctx,
            45292.0,
        );
    }

    /// Two columns of one length are read together: PMT(1%, 5, 1000) +
    /// PMT(2%, 8, 1000) is -342.549599 (the annuity formula, in Python). An
    /// array of one at a row is that item (`SEQUENCE(1)` is 1, twice), and
    /// what is no error is not worked by row: 1, 2 / 2, 3 is 8 by hand
    #[test]
    fn a_column_is_worked_by_row_only_when_it_is_refused() {
        let ctx = h::table(&[
            ("r", h::numbers(&[0.01, 0.02])),
            ("n", h::numbers(&[5.0, 8.0])),
            ("one", h::numbers(&[1.0, 1.0])),
            ("a", h::numbers(&[1.0, 2.0])),
        ]);
        let sum = h::number_in("SUM(CHOOSE(t.one, PMT(t.r, t.n, 1000)))", &ctx);
        assert!(h::near(sum, -342.549_598_749_642_4), "{sum}");
        h::is_exactly_in("SUM(CHOOSE(t.one, SEQUENCE(t.one)))", &ctx, 2.0);
        // read together at each row: SEQUENCE(1, 1) is 1, twice
        h::is_exactly_in("SUM(CHOOSE(t.one, SEQUENCE(t.one, t.one)))", &ctx, 2.0);
        // an array of one value is that value: 1 + 2 + 3
        h::is_exactly("SUM(SEQUENCE({3}))", 6.0);
        h::is_exactly_in("SUM(IF({TRUE,TRUE}, t.a + {0,1}, 0))", &ctx, 8.0);
        h::is_exactly("SWITCH(5, 1, 2, 5)", 5.0);
    }

    /// A LAMBDA called twice reads its choice afresh: of rates 1% and 2%, PMT
    /// is below -111 at the second alone, so N gives the first's date, 45292
    /// (2024-01-01 by hand), to each of two items; of 2% alone, text, 0
    #[test]
    fn a_choice_worked_again_is_read_afresh() {
        let ctx = h::table(&[("r", h::numbers(&[0.01, 0.02]))]);
        h::is_exactly_in(
            "LET(f, LAMBDA(r, SUM(N(CHOOSE({1,1}, IF(PMT(r, 10, 1000) < -111, \"2024-01-15\", \
             DATE(2024,1,1)))))), CHOOSE(1, f)(t.r) + CHOOSE(1, f)(0.02))",
            &ctx,
            90584.0,
        );
    }

    /// What cannot be worked row by row stays an error: SORT's index is one
    /// value, columns of two lengths have no row in common, a name that names
    /// nothing has none, and an array at one row does not fit in an item
    #[test]
    fn an_argument_with_no_rows_of_its_own_stays_an_error() {
        // One that reads the column whole, or gives a column of its own, has
        // the rows of the others: loans over 9 periods at 1% and at 2%, by the
        // annuity formula, of 2 each and then of 0.01 and 0.02
        let payment = |rate: f64, loan: f64| -rate * loan / (1.0 - (1.0 + rate).powi(-9));
        let rates = h::table(&[("r", h::numbers(&[0.01, 0.02]))]);
        for (loan, expected) in [
            ("COUNTUNIQUE(t.r)", payment(0.01, 2.0) + payment(0.02, 2.0)),
            ("SORT(t.r)", payment(0.01, 0.01) + payment(0.02, 0.02)),
        ] {
            let formula = format!("SUM(CHOOSE({{1,2}}, PMT(t.r, 9, {loan}), 0))");
            let got = h::number_in(&formula, &rates);
            assert!((got - expected).abs() < 1e-12, "{formula}: {got}");
        }
        let mut ctx = h::table(&[
            ("r", h::numbers(&[0.01, 0.02])),
            ("long", h::numbers(&[1.0, 2.0, 3.0])),
        ]);
        ctx.scalars.insert("n".to_string(), Value::Number(10.0));
        for (formula, error) in [
            ("SUM(CHOOSE({1,2}, SORT(t.r, t.r), 0))", "single value"),
            ("SUM(CHOOSE({1,2}, PMT(t.r, t.long, 1), 0))", "#N/A: PMT"),
            ("SUM(CHOOSE({1,2}, nope, 0))", "Unknown variable: nope"),
            (
                "SUM(CHOOSE(t.long * 0 + 1, SEQUENCE(t.long)))",
                "#VALUE!: an array at one row of a column does not fit in its item",
            ),
        ] {
            h::fails_in(formula, &ctx, error);
        }
    }

    /// An error in what is chosen by is the error, of the whole call or of
    /// the item that reads it: 1/0 is #DIV/0! (Excel's error values), so of
    /// two items one is 5 and the other the 7 of IFERROR
    #[test]
    fn an_error_in_what_is_chosen_by() {
        for formula in [
            "CHOOSE(1/0, 5)",
            "CHOOSE(1/{0}, 5)",
            "IFS(1/0, 5)",
            "IFS(1/{0}, 5)",
            "SWITCH(1/0, 1, 5)",
            "SWITCH(1/{0}, 1, 5)",
            "SWITCH(1, 1/0, 5)",
            "SWITCH(1, 1/{0}, 5)",
            "SUM(SWITCH({1,2}, 1/0, 5))",
        ] {
            h::fails_with(formula, "Division by zero");
        }
        for formula in [
            "SUM(IFERROR(CHOOSE(1/{1,0}, 5), 7))",
            "SUM(IFERROR(IFS(1/{1,0}, 5), 7))",
            // text that is no logical value is #VALUE!
            "SUM(IFERROR(IFS({\"TRUE\",\"x\"}, 5), 7))",
            "SUM(IFERROR(SWITCH(1/{1,0}, 1, 5), 7))",
            "SUM(IFERROR(SWITCH(1, 1/{1,0}, 5), 7))",
        ] {
            h::is_exactly(formula, 12.0);
        }
    }

    /// Blind cases (ADR-090): written by a fresh agent on Sonnet from the
    /// rule and Microsoft's pages of the functions alone (2026-12-31), as it
    /// wrote them: the formula, Excel's answer and how the agent worked it
    /// out. `LibreOffice` 24.2 gave 42 of them the same as array formulas; it
    /// has no LET and no SEQUENCE, which the other three read
    const BLIND: &[(&str, f64, &str)] = &[
        ("SUM(IF({TRUE},7,0))", 7.0, "one-item array: TRUE picks 7"),
        (
            "SUM(CHOOSE({2},3,9))",
            9.0,
            "one-item index picks the 2nd value",
        ),
        (
            "SUM(IF({1,0,2},10,1))",
            21.0,
            "row of numeric conditions, 0 is FALSE: 10+1+10",
        ),
        (
            "SUM(IF({1;0;0},{5;6;7},{1;2;3}))",
            10.0,
            "column by column: 5+2+3",
        ),
        (
            "SUM(IF({TRUE;FALSE},{1,2,3},{10,20,30}))",
            66.0,
            "column condition against row results: rows 1,2,3 and 10,20,30",
        ),
        (
            "10*ROWS(IF({TRUE;FALSE},{1,2,3},0))+COLUMNS(IF({TRUE;FALSE},{1,2,3},0))",
            23.0,
            "grid of 2 rows by 3 columns",
        ),
        (
            "SUM(IF({1,0,1},{1;2},10))",
            26.0,
            "2x3 grid: 1,10,1 / 2,10,2",
        ),
        (
            "SUM(CHOOSE({1,2},{10;20},{1;2}))",
            33.0,
            "row index, column values: 10,1 / 20,2",
        ),
        (
            "SUM(CHOOSE({1;2},{1,2,3},{10,20,30}))",
            66.0,
            "column index, row values: 6+60",
        ),
        (
            "10*INDEX(CHOOSE({1,2},{10;20},{1;2}),2,1)+INDEX(CHOOSE({1,2},{10;20},{1;2}),1,2)",
            201.0,
            "grid item (2,1)=20 and (1,2)=1",
        ),
        (
            "SUM(CHOOSE({1.9,2.9},5,100))",
            105.0,
            "index truncated to 1 and 2",
        ),
        (
            "SUM(IFERROR(CHOOSE({0,1,2},5,6),100))",
            111.0,
            "index 0 is #VALUE! in its item only: 100+5+6",
        ),
        (
            "SUM(IFERROR(CHOOSE({1,3},5,6),-1))",
            4.0,
            "index past last value errors in its item: 5-1",
        ),
        (
            "IFERROR(SUM(CHOOSE({1,3},5,6)),-1)",
            -1.0,
            "SUM of an array holding an error is an error",
        ),
        (
            "SUM(IFERROR(CHOOSE({1,\"a\"},5,6),-2))",
            3.0,
            "text index errors in its item: 5-2",
        ),
        (
            "SUM(IFERROR(IFS({TRUE,FALSE},5),-1))",
            4.0,
            "no condition holds for item 2: 5-1",
        ),
        (
            "SUMPRODUCT(--ISNA(IFS({1,0,0},5,{0,1,0},6)))",
            1.0,
            "only the third item has no true condition",
        ),
        (
            "SUM(IFS(FALSE,100,{TRUE,FALSE},1,TRUE,2))",
            3.0,
            "scalar condition first, array second: 1+2",
        ),
        (
            "SUM(IFS(TRUE,{1,2},{TRUE,FALSE},9))",
            3.0,
            "scalar TRUE first takes 1,2",
        ),
        (
            "SUM(IFS({TRUE,FALSE},1,{FALSE;TRUE},2,TRUE,3))",
            7.0,
            "row and column conditions: 1,3 / 1,2",
        ),
        (
            "SUM(IFNA(SWITCH({1,3},1,5,2,6),100))",
            105.0,
            "no match and no default is #N/A in item 2",
        ),
        (
            "SUM(SWITCH({1,3},1,5,2,6,100))",
            105.0,
            "default for the unmatched item",
        ),
        (
            "SUM(SWITCH({\"a\",\"B\",\"c\"},\"A\",1,\"b\",2,0))",
            3.0,
            "text matched ignoring case: 1+2+0",
        ),
        (
            "SUM(SWITCH(2,{1,2},10,20))",
            30.0,
            "array of values to match: item 1 default 20, item 2 10",
        ),
        (
            "SUM(SWITCH(2,1,0,2,{4,5,6}))",
            15.0,
            "scalar expression, array result",
        ),
        (
            "SUM(SWITCH({1;2},1,{1,2},2,{10,20}))",
            33.0,
            "column expression, row results: 1,2 / 10,20",
        ),
        (
            "SUM(IFERROR(IF({1,1,1},{1,2},0),-10))",
            -7.0,
            "third item of the short value array is #N/A: 1+2-10",
        ),
        (
            "SUM(IF({1,1,0},{1,2},5))",
            8.0,
            "short array's missing item not chosen: 1+2+5",
        ),
        (
            "SUM(IF({TRUE,TRUE},{1,2},1/0))",
            3.0,
            "error branch never chosen",
        ),
        (
            "SUM(IFERROR(IF({TRUE,FALSE},1/0,7),100))",
            107.0,
            "error only in the item that chose it",
        ),
        (
            "SUM(CHOOSE({1,1},5,NA()))",
            10.0,
            "the NA() value is never chosen",
        ),
        (
            "SUM(IFERROR(IF({1,0,1}/{1,1,0},5,6),100))",
            111.0,
            "error condition stays in its item: 5+6+100",
        ),
        ("SUM(IF({1,0,1},4))", 8.0, "no else: FALSE skipped by SUM"),
        (
            "COUNT(IF({1,0,1},4))",
            2.0,
            "FALSE in an array is not counted",
        ),
        (
            "SUMPRODUCT(--(IF({0,1},5)=FALSE))",
            1.0,
            "no else gives FALSE in item 1",
        ),
        (
            "10*SUMPRODUCT(--ISTEXT(IF({1,0},\"x\",3)))+SUM(IF({1,0},\"x\",3))",
            13.0,
            "one text item, SUM skips it and adds 3",
        ),
        (
            "SUMPRODUCT(--ISTEXT(SWITCH({1,2,3},1,\"one\",2,2,\"other\")))",
            2.0,
            "items 1 and 3 are text",
        ),
        (
            "SUM(CHOOSE(IF({1,0},1,2),{10,20},{30,40}))",
            50.0,
            "IF gives index 1,2: 10+40",
        ),
        (
            "SUM(IF({1,0},CHOOSE({1,2},1,2),CHOOSE({2,1},10,20)))",
            11.0,
            "item 1 from first CHOOSE (1), item 2 from second (10)",
        ),
        (
            "LET(a,{1,2,3},SUM(IF(a>1,a,0)))",
            5.0,
            "LET-bound array: 2+3",
        ),
        (
            "LET(x,SEQUENCE(4),SUM(SWITCH(x,1,10,3,30,x)))",
            46.0,
            "10+2+30+4",
        ),
        (
            "SUM(IF({2,0,-3},1,100))",
            102.0,
            "non-zero including negative is TRUE: 1+100+1",
        ),
        (
            "MAX(IF({1,0,1},{3,100,7}))",
            7.0,
            "100 not chosen; FALSE ignored",
        ),
        (
            "SUM(IFERROR(IF(SEQUENCE(3,3)>0,SEQUENCE(2,2),0),-1))",
            5.0,
            "2x2 values sum 10, five items outside are #N/A at -1",
        ),
        (
            "SUM(IFERROR(SWITCH({1,2}/{1,0},1,5,99),7))",
            12.0,
            "error expression stays an error, not the default: 5+7",
        ),
    ];

    #[test]
    fn blind_cases_of_a_choice_by_item() {
        for (formula, expected, _) in BLIND {
            h::is_exactly(formula, *expected);
        }
    }

    /// A part of a formula worked row by row, then as a whole, is read as it
    /// was the last time, as a LAMBDA's body called twice may be: SEQUENCE(1)
    /// at each of two rows is 1 + 1, and a date's text typed in the formula
    /// is 0 to N (Excel's SEQUENCE and N pages), not its day number, 45306
    #[test]
    fn what_a_row_gave_before_is_forgotten() {
        use crate::core::array_calculator::{parser::Parser, tokenizer::Tokenizer};
        let formula = "SUM(N(IF(t.c, CHOOSE(k, SEQUENCE(t.one), \"2024-01-15\"), 0)))";
        let tokens = Tokenizer::new(formula).tokenize().unwrap();
        let expr = Parser::new(tokens).parse().unwrap();
        let mut ctx = h::table(&[
            ("c", vec![Value::Boolean(true); 2]),
            ("one", h::numbers(&[1.0, 1.0])),
        ]);
        for (k, want) in [(1.0, 2.0), (2.0, 0.0), (1.0, 2.0)] {
            ctx.scalars.insert("k".to_string(), Value::Number(k));
            let got = super::super::evaluate(&expr, &ctx);
            assert!(
                matches!(got, Ok(Value::Number(n)) if (n - want).abs() < 1e-9),
                "{k}: {got:?}"
            );
        }
    }
}
