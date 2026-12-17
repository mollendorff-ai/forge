//! OFFSET, and the place a reference names, which ROW, COLUMN, ROWS and
//! COLUMNS read where Excel reads a reference: a table column, or the cells
//! OFFSET, INDEX or INDIRECT give.
//!
//! A table's place is where `forge export` lays it out: its header in row 1,
//! its first row in row 2, its columns in model order from column A, and
//! nothing else on its sheet. So OFFSET moves across the table's columns in
//! COLUMN's order, reads the header row above the first row and empty cells
//! past the last row or column, and is #REF! off the sheet. Forge has no
//! two-dimensional values (ADR-064): a block wider than one column is
//! refused, but for its rows and columns, which ROWS and COLUMNS count.

use super::index::from_zero;
use crate::core::array_calculator::evaluator::{
    evaluate, evaluate_without_row, number_or, require_args_range, EvalContext, EvalError, Expr,
    Grid, Value,
};
use crate::core::array_calculator::parser::Reference;
use num_traits::ToPrimitive;
use std::sync::Arc;

/// Rows of an Excel sheet: the header is row 1, a table's first row row 2,
/// so a table's rows are 0 to `LAST_ROW` counted from its first
const LAST_ROW: i64 = 1_048_574;
/// Columns of an Excel sheet, A being 1
const LAST_COLUMN: i64 = 16_384;

/// What a block of cells is in
#[derive(Debug, Clone)]
enum Within {
    /// A table of the model, from its column `number` (A is 1) on
    Table { table: String, number: i64 },
    /// One column whose neighbours Forge does not know: an included file's
    /// table, or a list a name of LET stands for
    List(Arc<Vec<Value>>),
}

/// A block of cells: `height` rows from `row` (0 is a table's first row, -1
/// its header) and `width` columns
#[derive(Debug, Clone)]
pub struct Place {
    within: Within,
    row: i64,
    height: i64,
    width: i64,
}

/// What an argument is: a place, or a value that is in none
pub enum Referred {
    Place(Place),
    Value(Value),
}

impl Place {
    /// A whole column: `values` are its cells
    fn column(within: Within, values: &[Value]) -> Self {
        Self {
            within,
            row: 0,
            height: i64::try_from(values.len()).unwrap_or(i64::MAX),
            width: 1,
        }
    }

    /// A list a name of LET stands for, or any array that is no column of a
    /// table: the whole of it, with the rows and columns it has
    fn list(values: &Grid) -> Self {
        Self {
            within: Within::List(Arc::clone(values.items())),
            row: 0,
            height: i64::try_from(values.rows()).unwrap_or(i64::MAX),
            width: i64::try_from(values.columns()).unwrap_or(i64::MAX),
        }
    }

    /// The number of rows
    pub fn height(&self) -> usize {
        usize::try_from(self.height).unwrap_or_default()
    }

    /// The number of columns
    pub fn width(&self) -> usize {
        usize::try_from(self.width).unwrap_or_default()
    }

    /// Each row's number as ROW counts it, the table's first row being 1
    /// and its header 0
    pub fn rows(&self) -> Vec<usize> {
        counted(self.row + 1, self.height)
    }

    /// Each column's number as COLUMN counts it, A being 1, if the place is
    /// in a table laid out on a sheet
    pub fn columns(&self) -> Option<Vec<usize>> {
        match &self.within {
            Within::Table { number, .. } => Some(counted(*number, self.width)),
            Within::List(_) => None,
        }
    }

    /// The refusal of a block wider than one column
    fn too_wide(&self) -> EvalError {
        EvalError::new(format!(
            "The block is {} rows by {} columns, and Forge has no two-dimensional values \
                 (ADR-064): read it a column at a time, each with a width of 1, such as \
                 SUM(OFFSET(ref, rows, cols, height, 1)) + SUM(OFFSET(ref, rows, cols + 1, \
                 height, 1)). ROWS and COLUMNS of the block are answered",
            self.height, self.width
        ))
    }

    /// The cells: one value for one cell, else a column of them
    pub fn cells(&self, ctx: &EvalContext) -> Result<Value, EvalError> {
        if self.width > 1 {
            // The whole of a list of one row or of several columns is its
            // items, as it was read before it had a width
            if let Within::List(values) = &self.within {
                let all = i64::try_from(values.len()).unwrap_or(i64::MAX);
                if self.row == 0 && self.height * self.width == all {
                    let columns = usize::try_from(self.width).unwrap_or(1);
                    return Ok(Value::Array(Grid::new(Arc::clone(values), columns)));
                }
            }
            return Err(self.too_wide());
        }
        let (values, header) = match &self.within {
            Within::Table { table, number } => match name_at(ctx, table, *number) {
                Some(name) => {
                    let own = ctx.formula_table.as_deref() == Some(table.as_str())
                        && ctx.formula_column == ctx.number_of(table, &name);
                    if own {
                        return Err(EvalError::new(format!(
                            "OFFSET reaches {table}.{name}, the column of this formula \
                             itself: a circular reference"
                        )));
                    }
                    let values = ctx.get_column(table, &name).ok_or_else(|| {
                        EvalError::new(format!(
                            "OFFSET reaches {table}.{name}, which is not calculated before this \
                             formula: Forge orders formulas by the names they read, and \
                             OFFSET's reach is not one. Name {table}.{name} in the formula, \
                             or read it without OFFSET"
                        ))
                    })?;
                    (Arc::clone(values), Value::Text(name))
                },
                // Past the table's last column the sheet is empty
                None => (Arc::default(), Value::Null),
            },
            Within::List(values) => (Arc::clone(values), Value::Null),
        };
        // A table calculated row by row with PREV holds its columns only up
        // to the row being calculated: a row past that is not yet known, and
        // never read as empty (`recursive` adds how to read it)
        if let Within::Table { table, .. } = &self.within {
            let known = i64::try_from(values.len()).unwrap_or(i64::MAX);
            let rows = ctx.row_count.and_then(|rows| i64::try_from(rows).ok());
            if ctx.growing_table.as_deref() == Some(table.as_str())
                && rows.is_some_and(|rows| self.row + self.height > known && known < rows)
            {
                return Err(EvalError::new("OFFSET: row out of bounds"));
            }
        }
        // The column itself, shared, not copied (T1-COLUMN-COPIES)
        if self.row == 0 && self.height != 1 && self.height() == values.len() {
            return Ok(Value::Array(values.into()));
        }
        let mut cells = (self.row..self.row + self.height).map(|row| {
            usize::try_from(row).map_or_else(
                |_| header.clone(),
                |row| values.get(row).cloned().unwrap_or(Value::Null),
            )
        });
        if self.height == 1 {
            return Ok(cells.next().unwrap_or(Value::Null));
        }
        Ok(Value::Array(Arc::new(cells.collect::<Vec<_>>()).into()))
    }
}

/// `count` numbers from `first`, none of them below 0
fn counted(first: i64, count: i64) -> Vec<usize> {
    (first..first + count)
        .map(|number| usize::try_from(number).unwrap_or_default())
        .collect()
}

/// The name of column `number` of `table`, as the export lays it out
fn name_at(ctx: &EvalContext, table: &str, number: i64) -> Option<String> {
    let number = usize::try_from(number).unwrap_or_default();
    ctx.column_numbers.get(table).and_then(|columns| {
        columns
            .iter()
            .find(|(_, at)| **at == number)
            .map(|(name, _)| name.clone())
    })
}

/// The table and the number of the table column `reference` names, if it
/// names one the export lays out: a bare name is a column of the row
/// formula's table, and `group.name` a scalar when there is one, as the
/// reference is read.
fn table_column(reference: &Reference, ctx: &EvalContext) -> Option<(String, usize)> {
    match reference {
        Reference::Scalar(name) => {
            let table = ctx.formula_table.as_deref()?;
            Some((table.to_string(), ctx.number_of(table, name)?))
        },
        Reference::TableColumn { table, column } => {
            if ctx.scalars.contains_key(&format!("{table}.{column}")) {
                return None;
            }
            Some((table.clone(), ctx.number_of(table, column)?))
        },
    }
}

/// The table column whose list `values` is, shared and not a copy (what a
/// LET or LAMBDA name bound to the column holds), with its number
fn bound_column(values: &Arc<Vec<Value>>, ctx: &EvalContext) -> Option<(String, usize)> {
    ctx.tables.iter().find_map(|(table, columns)| {
        columns
            .iter()
            .find(|(_, column)| Arc::ptr_eq(column, values))
            .and_then(|(name, _)| Some((table.clone(), ctx.number_of(table, name)?)))
    })
}

/// The place `table.column` is, for a column the context holds
pub fn place_of_column(table: &str, column: &str, values: &[Value], ctx: &EvalContext) -> Place {
    let within = ctx.number_of(table, column).map_or_else(
        || Within::List(Arc::new(values.to_vec())),
        |number| Within::Table {
            table: table.to_string(),
            number: i64::try_from(number).unwrap_or(i64::MAX),
        },
    );
    Place::column(within, values)
}

/// Whether `expr` is a call that may give a place: OFFSET, INDEX or INDIRECT
pub fn is_place_call(expr: &Expr) -> bool {
    matches!(expr, Expr::FunctionCall { name, .. }
        if matches!(name.as_str(), "OFFSET" | "INDEX" | "INDIRECT"))
}

/// What `expr` is: the place of a reference, or of the cells OFFSET, INDEX
/// or INDIRECT give; anything else is its value
pub fn refer(expr: &Expr, ctx: &EvalContext) -> Result<Referred, EvalError> {
    match expr {
        Expr::Reference(reference) => {
            let value = evaluate_without_row(expr, ctx)?;
            let Value::Array(values) = value else {
                return Ok(Referred::Value(value));
            };
            // A bare name a LET or LAMBDA binds over a column is its value
            let column = table_column(reference, ctx).filter(|(table, _)| match reference {
                Reference::Scalar(name) => ctx
                    .get_column(table, name)
                    .is_some_and(|column| column.as_slice() == values.as_slice()),
                Reference::TableColumn { .. } => true,
            });
            // A name LET or LAMBDA binds to a column is that column, as
            // Excel's LET binds a reference: the list is the column's own
            let column = column.or_else(|| bound_column(values.items(), ctx));
            let Some((table, number)) = column else {
                return Ok(Referred::Place(Place::list(&values)));
            };
            let within = Within::Table {
                table,
                number: i64::try_from(number).unwrap_or(i64::MAX),
            };
            Ok(Referred::Place(Place::column(within, &values)))
        },
        Expr::FunctionCall { name, args } if name == "OFFSET" => moved(args, ctx),
        Expr::FunctionCall { name, args } if name == "INDEX" => indexed(expr, args, ctx),
        Expr::FunctionCall { name, args } if name == "INDIRECT" => {
            super::reference::indirect(args, ctx)
        },
        _ => Ok(Referred::Value(evaluate_without_row(expr, ctx)?)),
    }
}

/// The cell `INDEX(array, row_num, [col_num])` gives, when its array is a
/// place; its value otherwise
fn indexed(expr: &Expr, args: &[Expr], ctx: &EvalContext) -> Result<Referred, EvalError> {
    require_args_range("INDEX", args, 2, 3)?;
    let Referred::Place(base) = refer(&args[0], ctx)? else {
        return Ok(Referred::Value(evaluate(expr, ctx)?));
    };
    if base.width > 1 {
        // Refused as OFFSET refuses the block
        return Err(base.too_wide());
    }
    // Checked as INDEX checks them: a column has one column, and a row of 0
    // is the whole column (Microsoft's INDEX page)
    let row = from_zero("row_num", number_or(&args[1], ctx, f64::NAN)?)?;
    if let Some(arg) = args.get(2) {
        let col = from_zero("col_num", number_or(arg, ctx, f64::NAN)?)?;
        if let Some(col) = col.map(f64::trunc).filter(|col| *col > 1.0) {
            return Err(EvalError::new(format!(
                "#REF!: INDEX column {col} is past the array, which is one column"
            )));
        }
    }
    let Some(row) = row.map(f64::trunc) else {
        return Ok(Referred::Place(base));
    };
    let at = row
        .to_i64()
        .filter(|row| *row <= base.height)
        .ok_or_else(|| EvalError::new(format!("#REF!: INDEX row {row} out of bounds")))?;
    // One column wide, as the base is
    Ok(Referred::Place(Place {
        row: base.row + at - 1,
        height: 1,
        ..base
    }))
}

/// A whole number OFFSET is given, cut as Excel cuts it
fn whole(arg: &Expr, ctx: &EvalContext, name: &str) -> Result<f64, EvalError> {
    Ok(evaluate(arg, ctx)?
        .as_cell_number()
        .ok_or_else(|| EvalError::new(format!("OFFSET: {name} must be a number")))?
        .trunc())
}

/// A height or width: the reference's when it is not given; a negative one
/// counts up or left (`spanned`), and 0 is #REF!
fn size(arg: Option<&Expr>, ctx: &EvalContext, name: &str, of: i64) -> Result<i64, EvalError> {
    let Some(arg) = arg else {
        return Ok(of);
    };
    let size = whole(arg, ctx, name)?;
    if size == 0.0 {
        return Err(EvalError::new(format!(
            "#REF!: OFFSET's {name} is 0: a block has 1 row and 1 column or more"
        )));
    }
    // Past either end of a sheet, and far from overflowing an i64
    Ok(size.clamp(-1e12, 1e12).to_i64().unwrap_or_default())
}

/// The first row or column and the count of a block that starts at `start`
/// and is `size` long: a negative size counts up or left from `start`, as
/// Excel does (the maintainer's Excel for iPhone, 2026-12-12:
/// ROWS(OFFSET($A$5,0,0,-2,1)) is 2, A4:A5; `validation/sweep/excel_asked.py`
/// rows 28 and 29)
const fn spanned(start: i64, size: i64) -> (i64, i64) {
    match size.signum() {
        -1 => (start.saturating_add(size + 1), -size),
        _ => (start, size),
    }
}

/// The cells `OFFSET(reference, rows, cols, [height], [width])` names
fn moved(args: &[Expr], ctx: &EvalContext) -> Result<Referred, EvalError> {
    require_args_range("OFFSET", args, 3, 5)?;
    let base = match refer(&args[0], ctx)? {
        Referred::Place(place) => place,
        // An array that is no reference (a constant, a function's result) is
        // read as a column, as it always was
        Referred::Value(Value::Array(values)) => {
            Place::column(Within::List(Arc::clone(values.items())), &values)
        },
        Referred::Value(value) => return one_value(args, ctx, value),
    };
    let rows = whole(&args[1], ctx, "rows")?;
    let cols = whole(&args[2], ctx, "cols")?;
    let height = size(args.get(3), ctx, "height", base.height)?;
    let width = size(args.get(4), ctx, "width", base.width)?;
    let (row, height) = spanned(moved_by(base.row, rows), height);
    if row < -1 {
        return Err(EvalError::new(
            "#REF!: OFFSET reaches above the sheet's first row",
        ));
    }
    if row.saturating_add(height - 1) > LAST_ROW {
        return Err(EvalError::new(
            "#REF!: OFFSET reaches past the sheet's last row",
        ));
    }
    let (within, width) = match base.within {
        Within::Table { table, number } => {
            let (number, width) = spanned(moved_by(number, cols), width);
            if number < 1 {
                return Err(EvalError::new(
                    "#REF!: OFFSET reaches left of the sheet's first column",
                ));
            }
            if number.saturating_add(width - 1) > LAST_COLUMN {
                return Err(EvalError::new(
                    "#REF!: OFFSET reaches past the sheet's last column",
                ));
            }
            (Within::Table { table, number }, width)
        },
        Within::List(values) => {
            // Beside nothing, and the whole width of an array of more than
            // one column or a column's own
            if cols != 0.0
                || (width != base.width && width.abs() != 1)
                || (base.width > 1 && width != base.width)
                || row < 0
            {
                return Err(EvalError::new(
                    "OFFSET moves out of a list whose neighbours Forge does not know: only a \
                     column of a table of the model has cells beside and above it",
                ));
            }
            (Within::List(values), width.abs())
        },
    };
    Ok(Referred::Place(Place {
        within,
        row,
        height,
        width,
    }))
}

/// `from` moved by the whole number `by`: as far as an `i64` goes, which is
/// past either end of a sheet
fn moved_by(from: i64, by: f64) -> i64 {
    let edge = if by.is_sign_negative() {
        i64::MIN
    } else {
        i64::MAX
    };
    by.to_i64()
        .and_then(|by| from.checked_add(by))
        .unwrap_or(edge)
}

/// OFFSET of one value: the value itself, unmoved and of one cell; Forge
/// does not know the cells around a scalar
fn one_value(args: &[Expr], ctx: &EvalContext, value: Value) -> Result<Referred, EvalError> {
    let rows = whole(&args[1], ctx, "rows")?;
    let cols = whole(&args[2], ctx, "cols")?;
    let height = size(args.get(3), ctx, "height", 1)?;
    let width = size(args.get(4), ctx, "width", 1)?;
    if rows != 0.0 || cols != 0.0 || height.abs() != 1 || width.abs() != 1 {
        return Err(EvalError::new(
            "OFFSET cannot offset a scalar: Forge does not know the cells around one value",
        ));
    }
    Ok(Referred::Value(value))
}

/// Evaluate OFFSET(reference, rows, cols, [height], [width]): the cells
/// `height` rows by `width` columns, each the reference's when left out,
/// `rows` down and `cols` across from the reference
///
/// # Errors
///
/// Returns `EvalError` for an argument that is no number, a block of no
/// size or off the sheet (#REF!), one wider than a column, or one that
/// reaches a column not yet calculated.
pub fn eval_offset(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    match moved(args, ctx)? {
        Referred::Place(place) => place.cells(ctx),
        Referred::Value(value) => Ok(value),
    }
}

#[cfg(test)]
mod tests {
    use crate::core::array_calculator::ArrayCalculator;
    use std::collections::HashMap;

    /// The value of `formula` in a scalar beside table `d` of AU-MAP-LOOKUP
    /// (`validation/sweep/refs.py`), which `forge export` lays out on sheet
    /// `d`: a header row, then `a` in A, `b` in B, `t` in C and `k` in D,
    /// rows 2 to 6. The error's message when it fails.
    fn on_d(formula: &str) -> Result<f64, String> {
        x_of(&format!(
            "_forge_version: \"5.4.0\"\nd:\n  a: [10, 20, 30, 40, 50]\n  b: [1, 2, 3, 4, 5]\n  \
             t: [\"x\", \"y\", \"z\", \"w\", \"v\"]\n  k: \"=a * 1\"\ns:\n  y: 7\n  x: {{formula: {}}}\n",
            serde_json::to_string(formula).unwrap_or_default()
        ))
    }

    /// The number scalar `s.x` of the model `text` calculates to, or the
    /// message of what fails: the model or its calculation
    fn x_of(text: &str) -> Result<f64, String> {
        crate::parser::parse_model_text("d.yaml", text, &HashMap::new())
            .map_err(|e| e.to_string())
            .and_then(|model| {
                ArrayCalculator::new(model)
                    .calculate_all()
                    .map_err(|e| e.to_string())
            })
            // None, a value that is no number, is NaN: equal to no figure
            .map(|result| result.scalars["s.x"].value.unwrap_or(f64::NAN))
    }

    /// What the helper says when the model is not one
    #[test]
    fn the_helper_says_what_failed() {
        assert!(x_of("d: [").is_err());
    }

    /// `formula` on table `d` is exactly `value`
    fn is_on_d(formula: &str, value: f64) {
        let got = on_d(formula);
        assert!(
            got.as_ref()
                .is_ok_and(|got| got.to_bits() == value.to_bits()),
            "{formula}: {got:?}, not {value}"
        );
    }

    /// `formula` on table `d` fails with a message that holds `code`
    fn fails_on_d(formula: &str, code: &str) {
        let got = on_d(formula);
        assert!(
            got.as_ref().is_err_and(|e| e.contains(code)),
            "{formula}: {got:?}, not an error with {code}"
        );
    }

    /// OFFSET gives the block its height and width give, moved down and
    /// across the table's columns as the export lays them out
    /// (E-OFFSET-ONE-VALUE). Every figure is Excel's, from its OFFSET page,
    /// and `LibreOffice` 26.2.5.2's on the exported sheet (refs.py): Forge gave
    /// 10, 20, 10, 10, 50, 1 and 3 where cols, height and width were read for
    /// nothing.
    #[test]
    fn offset_gives_the_block_its_arguments_name() {
        // A2:A6
        is_on_d("=SUM(OFFSET(d.a, 0, 0))", 150.0);
        // A3:A4
        is_on_d("=SUM(OFFSET(d.a, 1, 0, 2, 1))", 50.0);
        // A5:A6, one column wide as the reference is
        is_on_d("=SUM(OFFSET(d.a, 3, 0, 2))", 90.0);
        // B2:B6
        is_on_d("=SUM(OFFSET(d.a, 0, 1))", 15.0);
        // A2:A3
        is_on_d("=SUM(OFFSET(d.a, 0, 0, 2))", 30.0);
        // B6
        is_on_d("=OFFSET(d.a, 4, 1, 1, 1)", 5.0);
        // A4
        is_on_d("=OFFSET(d.a, 2, 0, 1, 1)", 30.0);
        // B2 to the left is A2
        is_on_d("=OFFSET(d.b, 0, -1, 1, 1)", 10.0);
        // A2:A4
        is_on_d("=ROWS(OFFSET(d.a, 0, 0, 3))", 3.0);
        // B4:B6: (3 + 4 + 5) / 3
        is_on_d("=AVERAGE(OFFSET(d.b, 2, 0, 3, 1))", 4.0);
        // A3:A5, its second cell A4
        is_on_d("=INDEX(OFFSET(d.a, 1, 0, 3, 1), 2)", 30.0);
        // D2:D6, a formula column
        is_on_d("=SUM(OFFSET(d.k, 0, 0))", 150.0);
        // C2:C6 holds text, which SUM leaves out
        is_on_d("=SUM(OFFSET(d.k, 0, -1))", 0.0);
        // A3:A4 of INDIRECT's A2:A6
        is_on_d("=SUM(OFFSET(INDIRECT(\"d.a\"), 1, 0, 2, 1))", 50.0);
    }

    /// Below a table the exported sheet is empty: A3:A7 is 20, 30, 40, 50
    /// and an empty cell, so SUM is 140 and COUNT 4 (Excel's page;
    /// `LibreOffice` 26 on refs.py's sheet). Forge gave 20 and 1.
    #[test]
    fn offset_past_the_last_row_reads_empty_cells() {
        is_on_d("=SUM(OFFSET(d.a, 1, 0))", 140.0);
        is_on_d("=COUNT(OFFSET(d.a, 1, 0))", 4.0);
    }

    /// Rows, columns, height and width are cut to whole numbers, and text
    /// that reads as a number is that number (Excel's page; `LibreOffice` 26)
    #[test]
    fn offset_cuts_its_numbers_to_whole_ones() {
        // 1.9 rows is 1: A3
        is_on_d("=OFFSET(d.a, 1.9, 0, 1, 1)", 20.0);
        // a height of 2.7 is 2: A2:A3
        is_on_d("=SUM(OFFSET(d.a, 0, 0, 2.7, 1))", 30.0);
        // "2" rows is 2: A4
        is_on_d("=OFFSET(d.a, \"2\", 0, 1, 1)", 30.0);
    }

    /// A height or width of 0, a move left of column A or above row 1 is
    /// #REF! (Excel's page; `LibreOffice` 26 gives #REF! for each); Forge gave
    /// 10 for the first three
    #[test]
    fn offset_off_the_sheet_or_of_no_size_is_ref() {
        fails_on_d("=SUM(OFFSET(d.a, 0, 0, 0, 1))", "#REF!");
        fails_on_d("=SUM(OFFSET(d.a, 0, 0, 1, 0))", "#REF!");
        fails_on_d("=SUM(OFFSET(d.a, 0, -1))", "#REF!");
        // Two rows above A2 is row 0
        fails_on_d("=SUM(OFFSET(d.a, -2, 0))", "#REF!");
        fails_on_d("=SUM(OFFSET(d.a, \"x\", 0))", "rows must be a number");
    }

    /// COLUMNS of a block three columns wide is 3 (Excel's page; `LibreOffice`
    /// 26); Forge gave 1
    #[test]
    fn columns_of_an_offset_is_its_width() {
        is_on_d("=COLUMNS(OFFSET(d.a, 0, 0, 1, 3))", 3.0);
    }

    /// ROW and COLUMN of the reference INDEX and OFFSET give
    /// (E-ROW-COLUMN-OF-A-REFERENCE): Excel's ROW(INDEX(A2:A6, 3)) is 4, its
    /// row on the sheet, which is 3 by Forge's count from a table's first
    /// row; COLUMN(INDEX(B2:B6, 2)) is 2; OFFSET(A2:A6, 2, 0, 2, 1) is
    /// A4:A5, rows 4 and 5 (3 and 4); OFFSET(A2:A6, 0, 2, 1, 1) is C2, column
    /// 3. `LibreOffice` 26 agrees on all four (refs.py); Forge refused them
    #[test]
    fn row_and_column_read_the_reference_index_and_offset_give() {
        is_on_d("=ROW(INDEX(d.a, 3))", 3.0);
        is_on_d("=COLUMN(INDEX(d.b, 2))", 2.0);
        is_on_d("=MIN(ROW(OFFSET(d.a, 2, 0, 2, 1)))", 3.0);
        is_on_d("=COLUMN(OFFSET(d.a, 0, 2, 1, 1))", 3.0);
    }

    /// Above a table's first row is its header, the column's name, as the
    /// export writes it in row 1: A1:A5 is "a", 10, 20, 30, 40, so SUM is
    /// 100 and A1's row is 1, 0 by Forge's count (Excel's OFFSET and ROW
    /// pages, on the exported sheet, by hand). Past the last column the
    /// sheet is empty: E2:E6 sums to 0
    #[test]
    fn offset_reads_the_header_above_and_empty_cells_beside() {
        is_on_d("=SUM(OFFSET(d.a, -1, 0))", 100.0);
        is_on_d("=IF(OFFSET(d.b, -1, 0, 1, 1) = \"b\", 1, 0)", 1.0);
        is_on_d("=ROW(OFFSET(d.a, -1, 0, 1, 1))", 0.0);
        is_on_d("=SUM(OFFSET(d.a, 0, 4))", 0.0);
        is_on_d("=COUNT(OFFSET(d.a, 0, 4, 2, 1))", 0.0);
    }

    /// A negative height counts up and a negative width left from where
    /// OFFSET moves to, as Excel does: the maintainer's Excel for iPhone
    /// (2026-12-12, `validation/sweep/excel_asked.py` rows 28 and 29) gives
    /// ROWS(OFFSET($A$5,0,0,-2,1)) 2 and COLUMNS(OFFSET($D$5,0,0,1,-2)) 2.
    /// So OFFSET(d.a, 4, 0, -2, 1) is A5:A6, 40 + 50 = 90 (refs.py's
    /// `o_height_negative`), OFFSET(d.a, 0, 0, -2, 1) A1:A2, the header and
    /// 10, and three rows up from A2, or two columns left from A, are off the
    /// sheet: #REF!
    #[test]
    fn a_negative_height_counts_up_and_a_negative_width_left() {
        is_on_d("=ROWS(OFFSET(d.a, 4, 0, -2, 1))", 2.0);
        is_on_d("=SUM(OFFSET(d.a, 4, 0, -2, 1))", 90.0);
        is_on_d("=COLUMNS(OFFSET(d.k, 0, 0, 1, -2))", 2.0);
        is_on_d("=COLUMNS(OFFSET(d.b, 0, 0, 1, -2))", 2.0);
        is_on_d("=MIN(ROW(OFFSET(d.a, 4, 0, -2, 1)))", 4.0);
        is_on_d("=SUM(COLUMN(OFFSET(d.k, 0, 0, 1, -2)))", 7.0);
        is_on_d("=SUM(OFFSET(d.a, 0, 0, -2, 1))", 10.0);
        is_on_d("=OFFSET(d.b, 0, 0, -1, -1)", 1.0);
        // B2:B6 counted left two columns is A2:B6, 165 in Excel: two columns
        // wide, refused (ADR-064)
        fails_on_d("=SUM(OFFSET(d.b, 0, 0, 5, -2))", "two-dimensional");
        fails_on_d(
            "=SUM(OFFSET(d.a, 0, 0, -3, 1))",
            "above the sheet's first row",
        );
        fails_on_d(
            "=COLUMNS(OFFSET(d.a, 0, 0, 1, -2))",
            "left of the sheet's first column",
        );
    }

    /// The sheet ends at row 1,048,576 (row 1,048,574 of a table, counted
    /// from 0 below its header) and column XFD, 16,384: a block that reaches
    /// past either end is #REF!, as Excel's page says of a block off the
    /// sheet; one that ends on the last row or column is empty there
    #[test]
    fn offset_stops_at_the_sheets_edges() {
        is_on_d("=SUM(OFFSET(d.a, 1048574, 0, 1, 1))", 0.0);
        is_on_d("=SUM(OFFSET(d.a, 0, 16383, 1, 1))", 0.0);
        for (formula, why) in [
            (
                "=SUM(OFFSET(d.a, 1048575, 0, 1, 1))",
                "past the sheet's last row",
            ),
            ("=SUM(OFFSET(d.a, 1048571, 0))", "past the sheet's last row"),
            ("=SUM(OFFSET(d.a, 1E+20, 0))", "past the sheet's last row"),
            (
                "=SUM(OFFSET(d.a, -1E+20, 0))",
                "above the sheet's first row",
            ),
            (
                "=SUM(OFFSET(d.a, 0, 16384, 1, 1))",
                "past the sheet's last column",
            ),
            (
                "=COLUMNS(OFFSET(d.a, 0, 16383, 1, 2))",
                "past the sheet's last column",
            ),
            (
                "=SUM(OFFSET(d.a, 0, 1E+20))",
                "past the sheet's last column",
            ),
            (
                "=SUM(OFFSET(d.a, 0, -1E+20))",
                "left of the sheet's first column",
            ),
            (
                "=SUM(OFFSET(d.a, 0, 0, 1E+20))",
                "past the sheet's last row",
            ),
            ("=SUM(OFFSET(d.a, 0, 0, \"x\"))", "height must be a number"),
            (
                "=SUM(OFFSET(d.a, 0, 0, 1, \"x\"))",
                "width must be a number",
            ),
        ] {
            fails_on_d(formula, why);
        }
    }

    /// A formula column OFFSET reaches is read once it is calculated; one
    /// that is not yet is refused with the order named, never read as empty.
    /// D2:D6 is 150 in Excel: a scalar whose OFFSET moves across d is
    /// calculated after d's formula columns (`order`, `reached_dependencies`).
    /// The formula's own column is a circular reference in Excel
    #[test]
    fn offset_does_not_read_a_column_before_it_is_calculated() {
        is_on_d("=SUM(OFFSET(d.a, 0, 3))", 150.0);
        is_on_d("=SUM(OFFSET(d.a, 0, 3)) + 0 * COUNT(d.k)", 150.0);
        let text = "_forge_version: \"5.4.0\"\nd:\n  a: [1, 2]\n  m: \"=SUM(OFFSET(a, 0, 1))\"\n";
        let model = crate::parser::parse_model_text("m.yaml", text, &HashMap::new()).unwrap();
        let err = ArrayCalculator::new(model)
            .calculate_all()
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("OFFSET reaches d.m, the column of this formula itself"),
            "{err}"
        );
    }

    /// In a row formula a bare name is its table's column, read whole, so
    /// OFFSET moves across the table from it: B2:B6 sums to 15 in each row,
    /// and A's column is 1
    #[test]
    fn offset_in_a_row_formula_moves_across_its_table() {
        let text = "_forge_version: \"5.4.0\"\nd:\n  a: [10, 20, 30]\n  b: [1, 2, 3]\n  \
                    n: \"=SUM(OFFSET(a, 0, 1)) + COLUMN(OFFSET(b, 0, -1, 1, 1))\"\n";
        let model = crate::parser::parse_model_text("m.yaml", text, &HashMap::new()).unwrap();
        let result = ArrayCalculator::new(model).calculate_all().unwrap();
        assert_eq!(
            result.tables["d"].columns["n"].values,
            crate::types::ColumnValue::Number(vec![7.0, 7.0, 7.0])
        );
    }

    /// A name LET binds over a column of the row formula's table is the value
    /// bound, not the column: OFFSET of {5;6} sums to 11 in each row (by
    /// hand; Excel's LET page: a name is its value), where reading d.b would
    /// give 6
    #[test]
    fn a_let_name_over_a_column_is_its_value() {
        let text = "_forge_version: \"5.4.0\"\nd:\n  a: [10, 20, 30]\n  b: [1, 2, 3]\n  \
                    n: \"=LET(b, {5;6}, SUM(OFFSET(b, 0, 0)))\"\n";
        let model = crate::parser::parse_model_text("m.yaml", text, &HashMap::new()).unwrap();
        let result = ArrayCalculator::new(model).calculate_all().unwrap();
        assert_eq!(
            result.tables["d"].columns["n"].values,
            crate::types::ColumnValue::Number(vec![11.0, 11.0, 11.0])
        );
        // A value has no column: Excel's COLUMN refuses what is no reference
        let text = "_forge_version: \"5.4.0\"\nd:\n  a: [10, 20, 30]\n  b: [1, 2, 3]\n  \
                    n: \"=LET(b, {5;6}, COLUMN(b))\"\n";
        let model = crate::parser::parse_model_text("m.yaml", text, &HashMap::new()).unwrap();
        let err = ArrayCalculator::new(model).calculate_all().unwrap_err();
        assert!(
            err.to_string().contains("COLUMN needs a table column"),
            "{err}"
        );
    }

    /// A name LET binds to a column is that column, as Excel's LET binds a
    /// reference: LET(r, B2:B6, COLUMN(r)) is 2 and OFFSET from it moves as
    /// from B (A2:A6, 150, by hand); a name bound to a value has no column,
    /// as Excel's COLUMN refuses one (#VALUE!, its page)
    #[test]
    fn a_let_name_bound_to_a_column_is_that_column() {
        is_on_d("=LET(r, d.b, COLUMN(r))", 2.0);
        is_on_d("=LET(r, d.b, SUM(OFFSET(r, 0, -1)))", 150.0);
        is_on_d("=LET(r, d.a, MAX(ROW(r)))", 5.0);
        fails_on_d("=LET(x, 5, COLUMN(x))", "COLUMN needs a table column");
        fails_on_d("=LET(x, d.b * 1, COLUMN(x))", "COLUMN needs a table column");
    }

    /// A row of 0 is the whole column where INDEX gives a reference
    /// (Microsoft's INDEX page): ROW of A2:A6 is rows 1 to 5 by Forge's
    /// count, COLUMN of B2:B6 2; a column of 0 of one column is the cell.
    /// INDEX's value of row 0 stays refused, as on main: a scalar formula
    /// holds one value, where Excel's cell would spill the column
    #[test]
    fn index_row_zero_is_the_whole_column_as_a_reference() {
        is_on_d("=MAX(ROW(INDEX(d.a, 0)))", 5.0);
        is_on_d("=COLUMN(INDEX(d.b, 0, 1))", 2.0);
        is_on_d("=ROW(INDEX(d.a, 2, 0))", 2.0);
        is_on_d("=SUM(OFFSET(INDEX(d.a, 0), 1, 0))", 140.0);
        // A value too: the whole column, 150 as the sum of d.a (Microsoft's INDEX page)
        is_on_d("=SUM(INDEX(d.a, 0))", 150.0);
    }

    /// Where INDEX gives a reference, text that is no number as its row or
    /// column is #VALUE! (Excel's `="x"*1` is #VALUE!, E-TEXT-ARGUMENT-READ-AS-ZERO),
    /// and so is a LAMBDA, which is no number at all
    #[test]
    fn index_as_a_reference_refuses_a_row_or_column_that_is_no_number() {
        fails_on_d("=ROW(INDEX(d.a, \"x\"))", "#VALUE!");
        fails_on_d("=ROW(INDEX(d.a, 1, \"x\"))", "#VALUE!");
        fails_on_d("=ROW(INDEX(d.a, LAMBDA(x, x)))", "must be a number");
        fails_on_d("=ROW(INDEX(d.a, 1, LAMBDA(x, x)))", "must be a number");
    }

    /// ROW, COLUMN, ROWS and COLUMNS of what INDIRECT, INDEX and OFFSET give:
    /// Excel's ROW(A2:A6) is rows 2 to 6 (1 to 5 by Forge's count, SUM 15),
    /// COLUMN(C2:C6) 3, COLUMN(A2:B2) {1, 2} (SUM 3), ROWS(A2:B6) 5,
    /// COLUMNS of one cell 1 (Excel's pages, by hand)
    #[test]
    fn row_column_rows_and_columns_of_each_kind_of_place() {
        is_on_d("=SUM(ROW(INDIRECT(\"d.a\")))", 15.0);
        is_on_d("=COLUMN(INDIRECT(\"d.t\"))", 3.0);
        is_on_d("=SUM(COLUMN(OFFSET(d.a, 0, 0, 1, 2)))", 3.0);
        // COLUMN of a block three columns wide is a row of three (Excel's
        // COLUMN page: an array across), so it pairs with a row: 1 + 4 + 9
        // by hand (code review, E-ROW-AND-COLUMN-SHAPE)
        is_on_d("=COLUMNS(COLUMN(OFFSET(d.a, 0, 0, 1, 3)))", 3.0);
        is_on_d(
            "=SUMPRODUCT(COLUMN(OFFSET(d.a, 0, 0, 1, 3)), {1,2,3})",
            14.0,
        );
        is_on_d("=ROWS(OFFSET(d.a, 0, 0, 5, 2))", 5.0);
        is_on_d("=ROWS(INDEX(d.a, 2))", 1.0);
        is_on_d("=ROWS(INDIRECT(\"d.b\"))", 5.0);
        is_on_d("=COLUMNS(INDEX(d.a, 2))", 1.0);
        is_on_d("=ROWS(OFFSET(5, 0, 0))", 1.0);
        // A scalar is one cell, unmoved
        is_on_d("=OFFSET(s.y, 0, 0) * 2", 14.0);
        is_on_d("=COLUMNS(OFFSET(5, 0, 0))", 1.0);
        is_on_d("=ROW(INDEX(d.a, 2, 1))", 2.0);
        is_on_d("=ROW(INDEX(OFFSET(d.a, 1, 0, 3, 1), 3))", 4.0);
        // OFFSET from the cell INDEX gives: A3 down 1 is A4
        is_on_d("=OFFSET(INDEX(d.a, 2), 1, 0)", 30.0);
        // INDEX past its column, as INDEX alone refuses it
        fails_on_d("=ROW(INDEX(d.a, 6))", "#REF!: INDEX row 6 out of bounds");
        fails_on_d("=ROW(INDEX(d.a, 2, 2))", "#REF!: INDEX column 2 is past");
        fails_on_d("=ROW(INDEX(d.a, \"x\"))", "#VALUE!");
        fails_on_d("=ROW(INDEX(d.a, 1, \"x\"))", "#VALUE!");
        fails_on_d("=ROW(INDEX(d.a))", "INDEX requires");
        fails_on_d("=ROW(OFFSET(d.a))", "OFFSET requires");
        fails_on_d(
            "=COLUMN(INDEX(OFFSET(d.a, 0, 0, 5, 2), 1))",
            "two-dimensional",
        );
        // What is no reference has no row or column, as Excel refuses it
        for formula in [
            "=ROW(INDEX({1,2,3}, 2))",
            "=ROW(OFFSET(5, 0, 0))",
            "=COLUMN(OFFSET(5, 0, 0))",
            "=ROW(INDIRECT(\"s.y\"))",
        ] {
            fails_on_d(formula, "needs a table column");
        }
    }

    /// A block two columns wide, A2:B6, sums to 165 in Excel (its page;
    /// `LibreOffice` 26): Forge has no two-dimensional values (ADR-064), so it
    /// refuses the block and says how to read it a column at a time, rather
    /// than give 10 as it did
    #[test]
    fn a_block_wider_than_a_column_is_refused_with_the_way_round() {
        fails_on_d("=SUM(OFFSET(d.a, 0, 0, 5, 2))", "two-dimensional");
    }

    /// The value of `formula` in a scalar beside the model of the blind
    /// cases: table `d` of `on_d` with `k` twice `a`, and scalars `s.v` 7
    /// and `s.w` its triple
    fn on_blind(formula: &str) -> Result<f64, String> {
        let text = format!(
            "_forge_version: \"5.4.0\"\nd:\n  a: [10, 20, 30, 40, 50]\n  b: [1, 2, 3, 4, 5]\n  \
             t: [\"x\", \"y\", \"z\", \"w\", \"v\"]\n  k: \"=a * 2\"\ns:\n  v: {{value: 7}}\n  \
             w: {{formula: \"=s.v * 3\"}}\n  x: {{formula: {}}}\n",
            serde_json::to_string(formula).unwrap_or_default()
        );
        x_of(&text)
    }

    /// Blind cases (docs/SESSIONS.md), written by a fresh agent on another
    /// model from the three roadmap items (E-OFFSET-ONE-VALUE,
    /// E-ROW-COLUMN-OF-A-REFERENCE, E-INDIRECT-FORMULA-COLUMN) and Excel's
    /// pages alone, as it wrote them: its number, the formula, its figure
    /// (`None` for an error, whose Excel code is in its source) and its
    /// source. Each failing case is reported, not changed
    #[test]
    fn blind_cases_of_offset_row_column_and_indirect() {
        let cases: &[(u32, &str, Option<f64>, &str)] = &[
            (1, "=SUM(OFFSET(d.a,0,0))", Some(150.0), "OFFSET page: height and width default to the reference's, so A2:A6 = 10+20+30+40+50"),
            (2, "=SUM(OFFSET(d.a,2,0,1,1))", Some(30.0), "OFFSET page: one cell, A4 = 30"),
            (3, "=SUM(OFFSET(d.a,0,0,5,1))", Some(150.0), "Hand calculation: A2:A6, the whole column"),
            (4, "=SUM(OFFSET(d.a,1,0,3,1))", Some(90.0), "Hand calculation: A3:A5 = 20+30+40"),
            (5, "=SUM(OFFSET(d.a,4,0,1,1))", Some(50.0), "Hand calculation: A6 is the last row, 50"),
            (6, "=SUM(OFFSET(d.a,3,0,2,1))", Some(90.0), "Hand calculation: A5:A6 ends exactly on the last row, 40+50"),
            (7, "=SUM(OFFSET(d.a,3,0,3,1))", Some(90.0), "Hand calculation: A5:A7 one past the end, 40+50+empty"),
            (8, "=SUM(OFFSET(d.a,1,0))", Some(140.0), "Hand calculation: default height 5 gives A3:A7 = 20+30+40+50+empty"),
            (9, "=COUNT(OFFSET(d.a,1,0))", Some(4.0), "Hand calculation: A3:A7 holds 4 numbers, the empty cell is not counted"),
            (10, "=SUM(OFFSET(d.a,5,0,1,1))", Some(0.0), "Hand calculation: A7 is empty, so the sum of no numbers is 0"),
            (11, "=COUNTA(OFFSET(d.a,5,0,1,1))", Some(0.0), "COUNTA page: empty cells are not counted"),
            (12, "=MIN(OFFSET(d.a,5,0,2,1))", Some(0.0), "MIN page: no numbers in the reference gives 0"),
            (13, "=AVERAGE(OFFSET(d.a,0,0,7,1))", Some(30.0), "AVERAGE page: empty cells are ignored, so 150/5"),
            (14, "=AVERAGE(OFFSET(d.a,5,0,1,1))", None, "error #DIV/0!: AVERAGE page: no numeric cells gives #DIV/0!"),
            (15, "=SUM(OFFSET(d.a,-1,0,1,1))", Some(0.0), "Hand calculation: A1 holds the header text \"a\", which SUM ignores in a reference"),
            (16, "=COUNTA(OFFSET(d.a,-1,0,6,1))", Some(6.0), "COUNTA page: A1:A6 = the header plus 5 values"),
            (17, "=COUNT(OFFSET(d.a,-1,0,6,1))", Some(5.0), "COUNT page: the header text is not counted"),
            (18, "=SUM(OFFSET(d.a,-2,0,1,1))", None, "error #REF!: OFFSET page: a result above row 1 is #REF!"),
            (19, "=SUM(OFFSET(d.a,0,-1,1,1))", None, "error #REF!: OFFSET page: a result left of column A is #REF!"),
            (20, "=SUM(OFFSET(d.a,0,1,5,1))", Some(15.0), "Hand calculation: B2:B6 = 1+2+3+4+5"),
            (21, "=SUM(OFFSET(d.a,0,3,5,1))", Some(300.0), "Hand calculation: D2:D6 = 20+40+60+80+100 (the formula column, as exported)"),
            (22, "=SUM(OFFSET(d.a,0,4,5,1))", Some(0.0), "Hand calculation: column E is empty, past the last column"),
            (23, "=COUNTA(OFFSET(d.t,0,0,5,1))", Some(5.0), "COUNTA page: 5 text cells"),
            (24, "=COUNT(OFFSET(d.t,0,0,5,1))", Some(0.0), "COUNT page: text is not counted"),
            (25, "=SUM(OFFSET(d.k,-1,0,1,1))", Some(0.0), "Hand calculation: D1 is the header text \"k\""),
            (26, "=SUM(OFFSET(d.a,1048575,0,1,1))", None, "error #REF!: OFFSET page: the result lands on row 1048577, past the sheet's last row, 1048576. UNSURE: Forge's limit may differ, so it may give a different refusal"),
            (27, "=SUM(OFFSET(d.a,0.5,0,1,1))", Some(10.0), "OFFSET page: 0.5 is truncated to 0, so A2"),
            (28, "=SUM(OFFSET(d.a,-0.5,0,1,1))", Some(10.0), "Truncation is toward zero, so -0.5 becomes 0 and gives A2 (not row -1). UNSURE: the page does not say \"toward zero\" for negatives, but Excel's INT-free truncation of arguments is the usual reading"),
            (29, "=SUM(OFFSET(d.a,2.9,0,1,1))", Some(30.0), "Hand calculation: 2.9 is truncated to 2, so A4"),
            (30, "=SUM(OFFSET(d.a,0,0,1.9,1))", Some(10.0), "Hand calculation: height 1.9 is truncated to 1, so A2"),
            (31, "=SUM(OFFSET(d.a,0,0,0,1))", None, "error #REF!: OFFSET page: height 0 gives #REF!"),
            (32, "=SUM(OFFSET(d.a,0,0,1,0))", None, "error #REF!: OFFSET page: width 0 gives #REF!"),
            (33, "=SUM(OFFSET(d.a,\"2\",0,1,1))", Some(30.0), "Excel coerces numeric text in numeric arguments, so \"2\" is 2 and gives A4"),
            (34, "=SUM(OFFSET(d.a,TRUE,0,1,1))", Some(20.0), "UNSURE: Excel coerces TRUE to 1, so A3 = 20, but the OFFSET page does not state it for booleans"),
            (35, "=SUM(OFFSET(d.a,\"\",0,1,1))", None, "error #VALUE!: UNSURE: \"\" cannot be read as a number, so Excel gives #VALUE!; the page is silent"),
            (36, "=SUM(OFFSET(OFFSET(d.a,1,0,3,1),1,0,1,1))", Some(30.0), "Hand calculation: the inner block is A3:A5, moved down 1 with height 1 gives A4 = 30"),
            (37, "=SUM(OFFSET(OFFSET(d.a,1,0,3,1),1,0))", Some(120.0), "Hand calculation: the inner block is A3:A5 (height 3), moved down 1 gives A4:A6 = 30+40+50"),
            (38, "=SUM(OFFSET(INDEX(d.a,2),1,0,2,1))", Some(70.0), "Hand calculation: INDEX gives A3, so OFFSET gives A4:A5 = 30+40"),
            (39, "=INDEX(OFFSET(d.a,1,0,3,1),2)", Some(30.0), "INDEX page: row 2 of A3:A5 is A4 = 30"),
            (40, "=SUM(OFFSET(d.a,1,0,5,1))", Some(140.0), "Hand calculation: A3:A7 = 20+30+40+50+empty"),
            (41, "=SUM(OFFSET(INDIRECT(\"d.k\"),1,0,1,1))", Some(40.0), "Hand calculation: INDIRECT gives D2:D6, moved down 1 gives D3 = 40"),
            (42, "=ROWS(OFFSET(d.a,0,0,3,1))", Some(3.0), "ROWS page: the block's height"),
            (43, "=ROWS(OFFSET(d.a,0,0,3,2))", Some(3.0), "ROWS page: height 3 whatever the width"),
            (44, "=COLUMNS(OFFSET(d.a,0,0,3,2))", Some(2.0), "COLUMNS page: the block's width"),
            (45, "=COLUMNS(OFFSET(d.a,0,0))", Some(1.0), "COLUMNS page: the default width is the reference's, 1"),
            (46, "=ROW(OFFSET(d.a,2,0,1,1))", Some(3.0), "ROW page: the sheet row is 4, and Forge counts 1 less"),
            (47, "=ROW(OFFSET(d.a,-1,0,1,1))", Some(0.0), "ROW page: the header is sheet row 1, which is 0 by Forge's count. UNSURE: whether Forge accepts the header row"),
            (48, "=COLUMN(OFFSET(d.a,0,2,1,1))", Some(3.0), "COLUMN page: column C is 3"),
            (49, "=MIN(ROW(OFFSET(d.a,1,0,3,1)))", Some(2.0), "ROW page: the block is sheet rows 3 to 5, which is 2 to 4 by Forge's count"),
            (50, "=MAX(ROW(OFFSET(d.a,1,0,3,1)))", Some(4.0), "Same block as case 49, largest row"),
            (51, "=SUM(ROW(OFFSET(d.a,1,0,3,1)))", Some(9.0), "Same block as case 49: 2+3+4 (Excel itself would give 3+4+5 = 12)"),
            (52, "=MIN(ROW(d.a))", Some(1.0), "ROW page: the column starts at sheet row 2, which is 1 by Forge's count"),
            (53, "=MAX(ROW(d.a))", Some(5.0), "Sheet row 6, which is 5 by Forge's count"),
            (54, "=MAX(COLUMN(OFFSET(d.a,0,1,1,3)))", Some(4.0), "COLUMN page: the block is B:D, so columns 2, 3, 4. UNSURE: Forge may refuse a block wider than one column; the refusal must name what it cannot do"),
            (55, "=SUM(COLUMN(OFFSET(d.a,0,1,1,3)))", Some(9.0), "2+3+4. Same caveat as case 54"),
            (56, "=ROW(INDEX(d.a,3))", Some(3.0), "Roadmap item 2: Excel gives 4, Forge's count gives 3"),
            (57, "=ROW(INDEX(d.a,1))", Some(1.0), "Sheet row 2, which is 1 by Forge's count"),
            (58, "=ROW(INDEX(d.b,5))", Some(5.0), "Sheet row 6, which is 5 by Forge's count"),
            (59, "=COLUMN(INDEX(d.b,2))", Some(2.0), "Column B is 2"),
            (60, "=COLUMN(INDEX(d.a,1))", Some(1.0), "Column A is 1"),
            (61, "=ROW(INDEX(d.a,6))", None, "error #REF!: INDEX page: a row number beyond the reference is #REF!"),
            (62, "=MIN(ROW(INDEX(d.a,0)))", Some(1.0), "UNSURE: INDEX row 0 returns the whole column as a reference, so ROW gives its first row. Forge may refuse; the INDEX page says so for a reference argument"),
            (63, "=SUM(INDIRECT(\"d.a\"))", Some(150.0), "Hand calculation: Forge name d.a"),
            (64, "=SUM(INDIRECT(\"d.k\"))", Some(300.0), "Roadmap item 3: 20+40+60+80+100"),
            (65, "=INDIRECT(\"s.w\")", Some(21.0), "Hand calculation: the scalar 7*3"),
            (66, "=INDIRECT(\"s.v\")", Some(7.0), "The scalar's value"),
            (67, "=SUM(INDIRECT(\"d.\"&\"k\"))", Some(300.0), "INDIRECT page: the text is built first, then read as a name"),
            (68, "=ROWS(INDIRECT(\"d.k\"))", Some(5.0), "Hand calculation: 5 rows"),
            (69, "=COUNTA(INDIRECT(\"d.t\"))", Some(5.0), "5 text cells"),
            (70, "=SUM(INDIRECT(\"d.t\"))", Some(0.0), "SUM page: text in a reference is ignored"),
            (71, "=SUM(INDIRECT(\"d.zz\"))", None, "error #REF!: INDIRECT page: a reference that is not valid gives #REF!"),
            (72, "=SUM(INDIRECT(\"nope.a\"))", None, "error #REF!: INDIRECT page: same"),
            (73, "=INDIRECT(\"\")", None, "error #REF!: INDIRECT page: same. UNSURE: Excel gives #REF! for empty text; the page is silent on it"),
        ];
        // Each case that fails, with what Forge gave
        let failed: Vec<_> = cases
            .iter()
            .map(|case| (case, on_blind(case.1)))
            .filter(|((_, _, figure, _), got)| {
                !figure.map_or_else(
                    || got.is_err(),
                    |figure| {
                        got.as_ref()
                            .is_ok_and(|got| got.to_bits() == figure.to_bits())
                    },
                )
            })
            .collect();
        assert_eq!(failed, Vec::new());
    }

    /// In a table calculated row by row with PREV, OFFSET reads the rows
    /// already known, and a column past its last row as empty; another
    /// table of fewer rows is read as empty past its end. By hand, with x 1,
    /// 2, 3: a is b's row above (0 first) plus x, b is a plus a's first row
    /// plus x's rows 2 and 3 (2 + 3), so a is 1, 9, 18 and b 7, 15, 24; and
    /// e.y's three rows from 10, 20 are 10, 20 and an empty cell: 30
    #[test]
    fn offset_in_a_prev_group_reads_the_rows_known() {
        let text = "_forge_version: \"5.4.0\"\nt:\n  x: [1, 2, 3]\n  \
                    a: \"=PREV(b, 0) + x\"\n  \
                    b: \"=a + OFFSET(a, 0, 0, 1, 1) + SUM(OFFSET(x, 1, 0))\"\n  \
                    c: \"=SUM(OFFSET(e.y, 0, 0, 3))\"\ne:\n  y: [10, 20]\n";
        let model = crate::parser::parse_model_text("m.yaml", text, &HashMap::new()).unwrap();
        let result = ArrayCalculator::new(model).calculate_all().unwrap();
        let column = |name: &str| result.tables["t"].columns[name].values.clone();
        let numbers = |n: &[f64]| crate::types::ColumnValue::Number(n.to_vec());
        assert_eq!(column("a"), numbers(&[1.0, 9.0, 18.0]));
        assert_eq!(column("b"), numbers(&[7.0, 15.0, 24.0]));
        assert_eq!(column("c"), numbers(&[30.0, 30.0, 30.0]));
    }

    /// A column whose neighbours Forge does not know (a table no sheet lays
    /// out, such as an included file's, or a list LET names) moves only
    /// down it; a scalar not at all
    #[test]
    fn a_list_moves_only_down_and_a_scalar_not_at_all() {
        use crate::core::array_calculator::evaluator::tests as h;
        use crate::core::array_calculator::evaluator::Value;
        let ctx = h::table(&[
            ("v", h::numbers(&[10.0, 20.0, 30.0])),
            ("one", h::numbers(&[4.0])),
        ]);
        h::is_exactly_in("SUM(OFFSET(t.v, 1, 0))", &ctx, 50.0);
        h::is_exactly_in("COUNT(OFFSET(t.v, 1, 0))", &ctx, 2.0);
        h::is_exactly_in("SUM(INDIRECT(\"t.v\"))", &ctx, 60.0);
        h::is_exactly_in("INDIRECT(\"t.one\")", &ctx, 4.0);
        // A column of one row is its one value, not a list of one
        assert_eq!(
            h::eval("OFFSET(t.one, 0, 0)", &ctx).ok(),
            Some(Value::Number(4.0))
        );
        h::is_exactly_in("LET(x, t.v, SUM(OFFSET(x, 2, 0)))", &ctx, 30.0);
        h::is_exactly_in("SUM(OFFSET({1,2,3}, 1, 0))", &ctx, 5.0);
        h::is_exactly_in("OFFSET(1 + 2, 0, 0)", &ctx, 3.0);
        h::is_exactly_in("OFFSET(ABS(-5), 0, 0)", &ctx, 5.0);
        h::is_exactly_in("OFFSET(5, 0, 0, 1, 1)", &ctx, 5.0);
        h::is_exactly_in("OFFSET(5, 0, 0, -1, -1)", &ctx, 5.0);
        h::is_exactly_in("SUM(OFFSET(t.v, 0, 0, 3, -1))", &ctx, 60.0);
        h::is_exactly_in("OFFSET(INDEX({1,2,3}, 2), 0, 0)", &ctx, 2.0);
        h::is_exactly_in("ROW(INDEX(t.v, 2))", &ctx, 2.0);
        for formula in [
            "OFFSET(t.v, 0, 1)",
            "OFFSET(t.v, -1, 0)",
            "OFFSET(t.v, 0, 0, 3, 2)",
        ] {
            h::fails_in(formula, &ctx, "neighbours Forge does not know");
        }
        for formula in [
            "OFFSET(5, 0, 1)",
            "OFFSET(5, 1, 0)",
            "OFFSET(5, 0, 0, 2)",
            "OFFSET(5, 0, 0, 1, 2)",
        ] {
            h::fails_in(formula, &ctx, "cannot offset a scalar");
        }
        h::fails_in("COLUMN(OFFSET(t.v, 0, 0))", &ctx, "needs a table column");
        // An error in any argument is passed on, whatever the reference
        for (formula, error) in [
            ("OFFSET(1/0, 0, 0)", "Division by zero"),
            ("OFFSET(5, \"x\", 0)", "rows must be a number"),
            ("OFFSET(5, 0, \"x\")", "cols must be a number"),
            ("OFFSET(5, 0, 0, \"x\")", "height must be a number"),
            ("OFFSET(5, 0, 0, 1, \"x\")", "width must be a number"),
            ("ROW(INDEX(nope, 1))", "Unknown variable: nope"),
            ("ROW(INDEX({1,2,3}, 5))", "#REF!"),
            ("ROW(INDEX(t.v, 1/0))", "Division by zero"),
            ("ROW(INDEX(t.v, 1, 1/0))", "Division by zero"),
        ] {
            h::fails_in(formula, &ctx, error);
        }
        assert_eq!(
            h::eval("OFFSET(t.v, 1, 0, 1, 1)", &ctx).ok(),
            Some(Value::Number(20.0))
        );
    }

    /// A name LET binds to a row is a place of one row and as many columns:
    /// OFFSET of it by 0 rows and 0 columns is the same 1-by-3 reference, by
    /// Excel's OFFSET page (E-OFFSET-OF-A-BOUND-ROW)
    #[test]
    fn a_bound_row_keeps_its_columns() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("LET(x, {1,2,3}, ROWS(OFFSET(x, 0, 0)))", 1.0);
        h::is_exactly("LET(x, {1,2,3}, COLUMNS(OFFSET(x, 0, 0)))", 3.0);
        h::is_exactly("LET(x, {1;2;3}, ROWS(OFFSET(x, 0, 0)))", 3.0);
        h::is_exactly("LET(x, {1;2;3}, COLUMNS(OFFSET(x, 0, 0)))", 1.0);
        h::is_exactly("LET(x, {1;2;3}, OFFSET(x, 1, 0, 1, 1))", 2.0);
        // A bound row still reads as its items, and a negative width of it
        // is refused, not turned into a rightward block
        h::is_exactly("LET(x, {1,2,3}, SUM(OFFSET(x, 0, 0)))", 6.0);
        // A part of a table-shaped list is still refused as too wide
        h::fails_in(
            "LET(x, SEQUENCE(2, 3), SUM(OFFSET(x, 0, 0, 1, 3)))",
            &crate::core::array_calculator::evaluator::EvalContext::new(),
            "no two-dimensional values",
        );
        // A bound row of three columns is no place of one column
        h::fails_in(
            "LET(x, {1,2,3}, OFFSET(x, 0, 0, 1, 1))",
            &crate::core::array_calculator::evaluator::EvalContext::new(),
            "neighbours Forge does not know",
        );
        h::fails_in(
            "LET(x, {1,2,3}, OFFSET(x, 0, 0, 1, -3))",
            &crate::core::array_calculator::evaluator::EvalContext::new(),
            "neighbours Forge does not know",
        );
    }

    /// Blind cases (ADR-090) of the shape of a bound array's OFFSET; its 3-by-2 array is SEQUENCE(3,2), as Forge has no 2-D constants (ADR-064)
    #[test]
    fn blind_cases_of_a_bound_array() {
        use crate::core::array_calculator::evaluator::tests as h;
        for (formula, figure) in [
            ("LET(x,SEQUENCE(3,2),ROWS(OFFSET(x,0,0)))", 3.0),
            ("LET(x,SEQUENCE(3,2),COLUMNS(OFFSET(x,0,0)))", 2.0),
            ("LET(x,{1,2,3},ROWS(x))", 1.0),
            ("LET(x,{1;2;3},COLUMNS(x))", 1.0),
            ("LET(x,5,ROWS(OFFSET(x,0,0)))", 1.0),
        ] {
            h::is_exactly(formula, figure);
        }
    }
}
