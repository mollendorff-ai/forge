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

use super::each_item::paired;
use super::error_item::{holding, kept, one};
use super::{typed, EvalContext, EvalError, Expr, Grid, Value};

/// What an argument gave, a value or an error
type Given = Result<Value, EvalError>;

/// The array of what the call `name(args)` gives item by item. `known` holds
/// the arguments already evaluated, by their place; the others are evaluated
/// here, once each. `pick` says which argument an item is given, reading any
/// argument's item by its place; one past the arguments is `IF` with no
/// else, an item left empty, which aggregates skip.
pub(super) fn each_choice(
    name: &str,
    args: &[Expr],
    known: Vec<(usize, Given)>,
    ctx: &EvalContext,
    pick: impl Fn(&dyn Fn(usize) -> Given) -> Result<usize, EvalError>,
) -> Value {
    typed::forget_given(args);
    let mut values: Vec<Option<Given>> = vec![None; args.len()];
    for (at, value) in known {
        values[at] = Some(value);
    }
    let values: Vec<Given> = values
        .into_iter()
        .zip(args)
        .map(|(value, arg)| value.unwrap_or_else(|| holding(arg, ctx)))
        .collect();
    let grids = || {
        values.iter().filter_map(|value| match value {
            Ok(Value::Array(grid)) => Some(grid),
            _ => None,
        })
    };
    let rows = grids().map(Grid::rows).max().unwrap_or(1);
    let columns = grids().map(Grid::columns).max().unwrap_or(1);
    let mut by_row = None;
    // The argument each item is given, so that N reads the item by it
    let mut given = Vec::with_capacity(rows * columns);
    let items = (0..rows * columns)
        .map(|i| {
            let place = (i / columns, i % columns);
            let picked = pick(&|at| item(name, &values[at], place));
            // One whose choice is in error is given none
            given.push(*picked.as_ref().unwrap_or(&args.len()));
            kept(picked.and_then(|at| {
                let Some(arg) = args.get(at) else {
                    return Ok(Value::Null);
                };
                if values[at].is_ok() || ctx.row().is_some() {
                    return item(name, &values[at], place);
                }
                // In error as a whole: read again at this item's row alone
                let (row, of) = if rows == 1 {
                    (place.1, columns)
                } else {
                    (place.0, rows)
                };
                let row_ctx = by_row.get_or_insert_with(|| at_a_row(ctx, of));
                row_ctx.current_row = Some(row);
                item(name, &holding(arg, row_ctx), place)
            }))
        })
        .collect::<Vec<_>>();
    typed::record_items(args, columns, given);
    Value::Array(Grid::new(items, columns))
}

/// The item of `value` at `place`: of an array, the one paired there
fn item(name: &str, value: &Given, (row, column): (usize, usize)) -> Given {
    match value {
        Ok(Value::Array(grid)) => paired(name, grid, row, column).and_then(one),
        other => other.clone(),
    }
}

/// `ctx` made ready to read one of `rows` rows at a time
fn at_a_row(ctx: &EvalContext, rows: usize) -> EvalContext {
    let mut row_ctx = ctx.clone();
    row_ctx.row_count = Some(rows);
    row_ctx.hidden_row.set(0);
    row_ctx.whole_args.borrow_mut().clear();
    row_ctx
}

/// Whether `value` is an array to choose by item: one of a single item is
/// that item
pub(super) fn is_by_item(value: &Value) -> bool {
    matches!(value, Value::Array(grid) if grid.len() != 1)
}

#[cfg(test)]
mod tests {
    use crate::core::array_calculator::evaluator::tests as h;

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

    /// A result in error as a whole is read again at each item's row, of the
    /// row or the column chosen by: ISEVEN of a whole column is refused, and
    /// of 1, 2, 4 is FALSE, TRUE, TRUE, so two of the three are 1 and
    /// `{TRUE,TRUE,FALSE}` keeps the first two, one of them 1
    #[test]
    fn a_result_in_error_is_read_again_at_each_row() {
        let ctx = h::table(&[("a", h::numbers(&[1.0, 2.0, 4.0]))]);
        h::is_exactly_in("SUMPRODUCT(--CHOOSE(t.a * 0 + 1, ISEVEN(t.a)))", &ctx, 2.0);
        h::is_exactly_in(
            "SUMPRODUCT(--IFS({TRUE,TRUE,FALSE}, ISEVEN(t.a), TRUE, 0))",
            &ctx,
            1.0,
        );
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
}
