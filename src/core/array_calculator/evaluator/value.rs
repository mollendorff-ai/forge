//! The value a formula evaluates to: a number, a text, a boolean, an
//! array, a lambda or an empty cell, and how each reads as a number or a
//! text where a formula needs one.

use super::{date_serial, number_text, EvalError};
use crate::core::array_calculator::parser::Expr;

/// Value type that can be returned from evaluation
#[derive(Debug, Clone)]
pub enum Value {
    /// A numeric value
    Number(f64),
    /// A text value
    Text(String),
    /// A boolean value
    Boolean(bool),
    /// An array of values, row by row, with its rows and columns
    /// (E-ROW-AND-COLUMN-SHAPE); its items are shared, not copied
    /// (T1-COLUMN-COPIES)
    Array(Grid),
    /// A lambda function value (parameter names, body expression, and the
    /// names of the place it is written in, which its body reads wherever it
    /// is called)
    Lambda {
        params: Vec<String>,
        body: Box<Expr>,
        names: std::sync::Arc<super::Names>,
    },
    /// Null/empty value
    Null,
    /// An error held in one item of an array, as Excel holds `#NUM!` in one
    /// item of `SQRT({4;-1})` (ADR-093). Only an item holds one: what reads
    /// an array other than the functions that read an error as an answer
    /// meets it as the error it is ([`super::evaluate`])
    Error(super::EvalError),
}

/// The items of an array, row by row, and how many columns they make.
///
/// A table's column is one column, a row constant (`{1,2,3}`) one row, and
/// `SEQUENCE(2, 3)` two rows of three (E-ROW-AND-COLUMN-SHAPE). It reads as
/// the list of its items, so what takes an array as a list is unchanged.
#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    items: std::sync::Arc<Vec<Value>>,
    columns: usize,
}

impl Grid {
    /// Items, row by row, in rows of `columns`. Items that do not fill
    /// whole rows of `columns`, or no columns, are one column.
    #[must_use]
    pub fn new(items: impl Into<std::sync::Arc<Vec<Value>>>, columns: usize) -> Self {
        let items = items.into();
        let columns = if columns > 0 && items.len() % columns == 0 {
            columns
        } else {
            1
        };
        Self { items, columns }
    }

    /// Items as one row
    #[must_use]
    pub fn row(items: impl Into<std::sync::Arc<Vec<Value>>>) -> Self {
        let items = items.into();
        let columns = items.len();
        Self::new(items, columns)
    }

    /// An array constant's items: a column (`{1;2;3}`), or a row (`{1,2,3}`)
    #[must_use]
    pub fn constant(items: Vec<Value>, column: bool) -> Self {
        if column {
            items.into()
        } else {
            Self::row(items)
        }
    }

    /// How many columns: 1 for a column, and for an empty array
    #[must_use]
    pub const fn columns(&self) -> usize {
        self.columns
    }

    /// How many rows: 0 for an empty array
    #[must_use]
    pub fn rows(&self) -> usize {
        self.items.len() / self.columns
    }

    /// Whether it has several rows and several columns
    #[must_use]
    pub fn is_table(&self) -> bool {
        self.columns > 1 && self.items.len() > self.columns
    }

    /// The items, shared
    #[must_use]
    pub const fn items(&self) -> &std::sync::Arc<Vec<Value>> {
        &self.items
    }

    /// The items, row by row, copied only where they are shared
    #[must_use]
    pub fn into_vec(self) -> Vec<Value> {
        std::sync::Arc::unwrap_or_clone(self.items)
    }

    /// A row added to a column, as a growing column gets one; what had more
    /// columns is one column after it
    pub fn push(&mut self, value: Value) {
        std::sync::Arc::make_mut(&mut self.items).push(value);
        self.columns = 1;
    }
}

/// The items, shared, as a list
impl From<Grid> for std::sync::Arc<Vec<Value>> {
    fn from(grid: Grid) -> Self {
        grid.items
    }
}

impl std::ops::Deref for Grid {
    type Target = Vec<Value>;

    fn deref(&self) -> &Vec<Value> {
        &self.items
    }
}

/// A list is one column, as a table's column is
impl From<Vec<Value>> for Grid {
    fn from(items: Vec<Value>) -> Self {
        Self::new(items, 1)
    }
}

/// A shared list is one column, as a table's column is
impl From<std::sync::Arc<Vec<Value>>> for Grid {
    fn from(items: std::sync::Arc<Vec<Value>>) -> Self {
        Self::new(items, 1)
    }
}

/// A cell of a column of more than one kind, as a formula reads it
impl From<&crate::types::CellValue> for Value {
    fn from(cell: &crate::types::CellValue) -> Self {
        match cell {
            crate::types::CellValue::Number(n) => Self::Number(*n),
            crate::types::CellValue::Text(text) => Self::Text(text.clone()),
            crate::types::CellValue::Boolean(b) => Self::Boolean(*b),
            // An empty cell of data, as among numbers or text (ADR-059)
            crate::types::CellValue::Empty => Self::Null,
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Number(a), Self::Number(b)) => a == b,
            (Self::Text(a), Self::Text(b)) => a == b,
            (Self::Boolean(a), Self::Boolean(b)) => a == b,
            (Self::Array(a), Self::Array(b)) => a == b,
            (Self::Null, Self::Null) => true,
            (Self::Error(a), Self::Error(b)) => a == b,
            _ => false, // Lambdas and mismatched types don't compare equal
        }
    }
}

/// The number `text` writes: a number to 15 digits, as Excel reads text, or
/// a date (YYYY-MM-DD) as its day number, with spaces around it, which are not
/// part of it (E-PADDED-NUMERIC-TEXT)
fn number_or_day(text: &str) -> Option<f64> {
    let text = text.trim_matches(' ');
    crate::core::precision::read_typed(text)
        .ok()
        .or_else(|| date_serial(text))
}

/// The number `text` is where one is taken, as VALUE reads it (`"50%"`,
/// `"$5"`, `"1,000"`), with spaces around it but no other whitespace: a tab
/// or a no-break space is no number
fn read_text(text: &str) -> Option<f64> {
    number_or_day(text).or_else(|| {
        (!text.chars().any(|c| c.is_whitespace() && c != ' '))
            .then(|| super::text::convert::read_number(text.trim_matches(' ')))
            .flatten()
    })
}

impl Value {
    /// An array in the rows and columns of `like`, where it has as many
    /// items: what a function gives item by item keeps the shape of the
    /// array it was given (E-ROW-AND-COLUMN-SHAPE). Any other value is as it is.
    #[must_use]
    pub fn shaped_like(self, like: &Grid) -> Self {
        match self {
            Self::Array(grid) if grid.len() == like.len() => {
                Self::Array(Grid::new(grid.items, like.columns))
            },
            other => other,
        }
    }

    /// [`Value::shaped_like`] the first array among `given`, the arguments
    /// of a function that works item by item; as it is when there is none
    #[must_use]
    pub fn shaped_like_first(self, given: &[Result<Self, super::EvalError>]) -> Self {
        match given.iter().find_map(|value| match value {
            Ok(Self::Array(grid)) => Some(grid),
            _ => None,
        }) {
            Some(like) => self.shaped_like(like),
            None => self,
        }
    }

    /// The value as an array: an array as it is, any other value an array
    /// of one, as Excel takes one value where an array is asked for
    #[must_use]
    pub fn into_grid(self) -> Grid {
        match self {
            Self::Array(grid) => grid,
            other => vec![other].into(),
        }
    }

    /// Try to convert to f64
    /// For text, tries numeric parsing first, then date parsing (YYYY-MM-DD -> Excel serial)
    ///
    /// # Panics
    ///
    /// Cannot panic in practice: the Excel epoch date (1899-12-30) is always valid.
    #[must_use]
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            Self::Text(text) => number_or_day(text),
            Self::Boolean(b) => Some(if *b { 1.0 } else { 0.0 }),
            // A one-element array is its element. A longer array has no single
            // numeric value; callers must aggregate it or report an error.
            Self::Array(arr) => match arr.as_slice() {
                [only] => only.as_number(),
                _ => None,
            },
            Self::Lambda { .. } | Self::Null | Self::Error(_) => None,
        }
    }

    /// A value used as one number, where an empty cell is 0, as in Excel
    /// (`=A3 + 1`, `ROUND(A3, 0)`, ADR-059), and text is the number VALUE
    /// reads in it (`"50%"`, `"$5"`, E-NUMBER-TEXT-IN-ARGUMENTS). Elements of a range keep
    /// [`Value::as_number`], which skips an empty cell, as aggregates must.
    #[must_use]
    pub fn as_cell_number(&self) -> Option<f64> {
        match self {
            Self::Null => Some(0.0),
            Self::Text(text) => read_text(text),
            Self::Array(items) if items.len() == 1 => items[0].as_cell_number(),
            other => other.as_number(),
        }
    }

    /// [`Value::as_cell_number`], or an error that says `message`: Excel's
    /// #VALUE! for text that is no number, and a refusal of Forge's own for
    /// one Excel may read a date in, and for an array of several, which Excel
    /// works item by item.
    ///
    /// # Errors
    ///
    /// When the value is no number.
    pub fn number_for(&self, message: impl std::fmt::Display) -> Result<f64, EvalError> {
        self.as_cell_number().ok_or_else(|| {
            let message = message.to_string();
            match self {
                Self::Array(items) if items.len() != 1 => EvalError::refusal(message),
                other => super::text::convert::no_number(&other.as_text(), message),
            }
        })
    }

    /// A value given where a function takes one number or a flag: a number,
    /// a logical value as 1 or 0, an empty cell as 0, and text that reads as
    /// a number as VALUE reads it (`"2"`, `" 2 "`, `"50%"`). Text that reads
    /// as none (`""`, `"x"`, `"TRUE"`) is #VALUE!, as Excel's `="x"*1` is
    /// (E-TEXT-ARGUMENT-READ-AS-ZERO). `None` for what is no value at all.
    ///
    /// # Errors
    ///
    /// #VALUE! for text that is no number.
    pub fn argument_number(&self) -> Result<Option<f64>, super::EvalError> {
        match self {
            Self::Null => Ok(Some(0.0)),
            // An error given is that error (ADR-093), and a one-item array
            // its item
            Self::Error(error) => Err(error.clone()),
            Self::Array(items) if items.len() == 1 => items[0].argument_number(),
            Self::Text(text) => read_text(text).map(Some).ok_or_else(|| {
                let message = format!("#VALUE!: \"{text}\" is not a number");
                super::text::convert::no_number(text, message)
            }),
            other => Ok(other.as_number()),
        }
    }

    /// A value given as a flag (`range_lookup`, `a1`, `ignore_empty`,
    /// `whole_number`): a logical value, the text TRUE or FALSE (in any
    /// case, as Forge read it before; Excel's reading is to be asked), or a
    /// number or the text of one, which is TRUE unless it is 0; an empty
    /// cell is FALSE. Other text is #VALUE!, as in Excel
    /// (E-TEXT-ARGUMENT-READ-AS-ZERO).
    ///
    /// # Errors
    ///
    /// #VALUE! for text that is no number, and for what is no value.
    pub fn argument_flag(&self) -> Result<bool, super::EvalError> {
        match self {
            Self::Boolean(b) => Ok(*b),
            Self::Text(text) if text.eq_ignore_ascii_case("TRUE") => Ok(true),
            Self::Text(text) if text.eq_ignore_ascii_case("FALSE") => Ok(false),
            other => other
                .argument_number()?
                .map(|n| n != 0.0)
                .ok_or_else(|| super::EvalError::new("#VALUE!: a flag must be TRUE or FALSE")),
        }
    }

    /// Try to convert to string
    pub fn as_text(&self) -> String {
        match self {
            Self::Number(n) => number_text(*n),
            Self::Text(s) => s.clone(),
            Self::Boolean(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
            // An item's error is never read as text: what reads it meets the
            // error first (ADR-093)
            Self::Null | Self::Error(_) => String::new(),
            Self::Array(arr) => {
                let strs: Vec<String> = arr.iter().map(Self::as_text).collect();
                format!("[{}]", strs.join(", "))
            },
            Self::Lambda { params, .. } => {
                format!("LAMBDA({})", params.join(", "))
            },
        }
    }

    /// Try to convert to boolean
    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Boolean(b) => Some(*b),
            Self::Array(arr) if arr.len() == 1 => arr[0].as_bool(),
            Self::Number(n) => Some(*n != 0.0),
            Self::Text(s) => {
                let upper = s.to_uppercase();
                if upper == "TRUE" || upper == "1" {
                    Some(true)
                } else if upper == "FALSE" || upper == "0" {
                    Some(false)
                } else {
                    None
                }
            },
            _ => None,
        }
    }

    /// Check if value is truthy
    #[must_use]
    pub fn is_truthy(&self) -> bool {
        self.as_bool().unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(values: &[f64]) -> Vec<Value> {
        values.iter().copied().map(Value::Number).collect()
    }

    /// E-ROW-AND-COLUMN-SHAPE: an array's rows and columns, by hand
    #[test]
    fn a_grid_has_rows_and_columns() {
        let table = Grid::new(n(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]), 3);
        assert_eq!((table.rows(), table.columns()), (2, 3));
        assert_eq!(table[3], Value::Number(4.0));
        // Items that do not fill whole rows, or no columns, are one column
        let column = Grid::new(n(&[1.0, 2.0, 3.0]), 2);
        assert_eq!((column.rows(), column.columns()), (3, 1));
        let none = Grid::new(n(&[1.0, 2.0]), 0);
        assert_eq!((none.rows(), none.columns()), (2, 1));
        let empty = Grid::new(Vec::new(), 4);
        assert_eq!((empty.rows(), empty.columns()), (0, 4));
        let row = Grid::row(n(&[1.0, 2.0]));
        assert_eq!((row.rows(), row.columns()), (1, 2));
        assert_eq!(Grid::constant(n(&[1.0, 2.0]), false), row);
        assert_eq!(Grid::constant(n(&[1.0, 2.0]), true).columns(), 1);
        // A row and a column of the same items are two arrays
        assert_ne!(Grid::from(n(&[1.0, 2.0])), row);
        assert_eq!(
            Grid::from(std::sync::Arc::new(n(&[1.0]))),
            Grid::from(n(&[1.0]))
        );
        assert_eq!(row.items().as_slice(), n(&[1.0, 2.0]).as_slice());
        assert_eq!(row.clone().into_vec(), n(&[1.0, 2.0]));
        assert_eq!(
            std::sync::Arc::<Vec<Value>>::from(row.clone()).as_slice(),
            n(&[1.0, 2.0]).as_slice()
        );
        // A row added makes one column of what was a row
        let mut grown = row;
        grown.push(Value::Number(3.0));
        assert_eq!(grown, Grid::from(n(&[1.0, 2.0, 3.0])));
    }

    /// A function that works item by item keeps its array's shape: by hand,
    /// IF, NOT and ABS of a row of three are a row of three (Excel gives each
    /// item its own result in the array's place)
    #[test]
    fn what_works_item_by_item_keeps_a_row() {
        use super::super::tests::is_exactly;
        is_exactly("COLUMNS(IF({1,0,1}, 1, 0))", 3.0);
        is_exactly("SUMPRODUCT(IF({1,0,1}, 1, 0), {1,10,100})", 101.0);
        is_exactly("COLUMNS(NOT({TRUE,FALSE}))", 2.0);
        is_exactly("COLUMNS(ABS({-1,2,-3}))", 3.0);
        is_exactly("ROWS(ABS({-1,2,-3}))", 1.0);
        is_exactly("INDEX(ABS(SEQUENCE(2, 2, -2)), 2, 1)", 0.0);
        // The code review's cases: Excel 14, 4 and 3, by hand
        is_exactly("SUMPRODUCT({1,2,3}, ABS({1,2,3}))", 14.0);
        is_exactly("SUM(FILTER({1,2,3}, NOT({0,1,0})))", 4.0);
        is_exactly("COLUMNS(IF({1,0,1}, 1, 2))", 3.0);
    }

    #[test]
    fn a_value_as_an_array_and_in_the_shape_of_another() {
        let row = Grid::row(n(&[1.0, 2.0]));
        assert_eq!(Value::Number(5.0).into_grid(), Grid::from(n(&[5.0])));
        assert_eq!(Value::Array(row.clone()).into_grid(), row);
        let column = Value::Array(n(&[7.0, 8.0]).into());
        assert_eq!(
            column.clone().shaped_like(&row),
            Value::Array(Grid::row(n(&[7.0, 8.0])))
        );
        // Another count of items, or no array, is as it is
        assert_eq!(column.clone().shaped_like(&Grid::row(n(&[1.0]))), column);
        let table = Grid::new(n(&[1.0, 2.0, 3.0, 4.0]), 2);
        assert_eq!(column.clone().shaped_like(&table), column);
        assert_eq!(Value::Null.shaped_like(&row), Value::Null);
        let given = [
            Err(super::super::EvalError::new("no")),
            Ok(Value::Number(1.0)),
            Ok(Value::Array(row)),
        ];
        assert_eq!(
            column.clone().shaped_like_first(&given),
            Value::Array(Grid::row(n(&[7.0, 8.0])))
        );
        assert_eq!(column.clone().shaped_like_first(&given[..2]), column);
    }

    #[test]
    fn test_value_array_equality() {
        let arr1 = Value::Array(vec![Value::Number(1.0), Value::Number(2.0)].into());
        let arr2 = Value::Array(vec![Value::Number(1.0), Value::Number(2.0)].into());
        let arr3 = Value::Array(vec![Value::Number(1.0)].into());
        assert_eq!(arr1, arr2);
        assert_ne!(arr1, arr3);
    }

    #[test]
    fn test_value_null_equality() {
        assert_eq!(Value::Null, Value::Null);
        assert_ne!(Value::Null, Value::Number(0.0));
    }

    #[test]
    fn test_value_lambda_never_equal() {
        use crate::core::array_calculator::parser::Expr;
        let lambda1 = Value::Lambda {
            params: vec!["x".to_string()],
            body: Box::new(Expr::Number(1.0)),
            names: std::sync::Arc::default(),
        };
        let lambda2 = Value::Lambda {
            params: vec!["x".to_string()],
            body: Box::new(Expr::Number(1.0)),
            names: std::sync::Arc::default(),
        };
        // Lambdas never compare equal
        assert_ne!(lambda1, lambda2);
    }

    #[test]
    fn test_value_array_as_number() {
        // An array has no single number, so it must not become its length
        let arr =
            Value::Array(vec![Value::Number(1.0), Value::Number(2.0), Value::Number(3.0)].into());
        assert_eq!(arr.as_number(), None);
        assert_eq!(
            Value::Array(vec![Value::Number(7.0)].into()).as_number(),
            Some(7.0)
        );
    }

    #[test]
    fn test_value_lambda_as_number() {
        use crate::core::array_calculator::parser::Expr;
        let lambda = Value::Lambda {
            params: vec![],
            body: Box::new(Expr::Number(42.0)),
            names: std::sync::Arc::default(),
        };
        assert_eq!(lambda.as_number(), None);
    }

    #[test]
    fn test_value_null_as_number() {
        assert_eq!(Value::Null.as_number(), None);
    }

    #[test]
    fn test_value_date_string_as_number() {
        // Date string converts to Excel serial number
        let date = Value::Text("2024-01-01".to_string());
        // Excel serial: days since 1899-12-30
        // 2024-01-01 is 45292 days from 1899-12-30
        assert_eq!(date.as_number(), Some(45292.0));

        // Invalid date string returns None
        let invalid = Value::Text("not-a-date".to_string());
        assert_eq!(invalid.as_number(), None);

        // Numeric string still works
        let num = Value::Text("42.5".to_string());
        assert_eq!(num.as_number(), Some(42.5));
    }

    #[test]
    fn test_value_mixed_type_inequality() {
        // Different types should not be equal
        assert_ne!(Value::Number(1.0), Value::Text("1".to_string()));
        assert_ne!(Value::Boolean(true), Value::Number(1.0));
        assert_ne!(Value::Array(vec![].into()), Value::Null);
    }

    #[test]
    fn each_kind_of_value_reads_as_a_text() {
        let lambda = Value::Lambda {
            params: vec!["x".to_string(), "y".to_string()],
            body: Box::new(Expr::Number(1.0)),
            names: std::sync::Arc::default(),
        };
        let nested = Value::Array(
            vec![
                Value::Number(1.5),
                Value::Text("a".to_string()),
                Value::Boolean(false),
                Value::Null,
            ]
            .into(),
        );
        for (value, expected) in [
            (Value::Number(2.0), "2"),
            (Value::Text("b".to_string()), "b"),
            (Value::Boolean(true), "TRUE"),
            (Value::Boolean(false), "FALSE"),
            (Value::Null, ""),
            (nested, "[1.5, a, FALSE, ]"),
            (lambda, "LAMBDA(x, y)"),
        ] {
            assert_eq!(value.as_text(), expected);
        }
    }

    #[test]
    fn each_kind_of_value_reads_as_a_boolean() {
        let text = |s: &str| Value::Text(s.to_string());
        let one = |v: Value| Value::Array(vec![v].into());
        for (value, expected) in [
            (Value::Boolean(true), Some(true)),
            (one(Value::Boolean(false)), Some(false)),
            (one(Value::Number(3.0)), Some(true)),
            (Value::Number(0.0), Some(false)),
            (Value::Number(-0.5), Some(true)),
            (text("true"), Some(true)),
            (text("1"), Some(true)),
            (text("False"), Some(false)),
            (text("0"), Some(false)),
            (text("yes"), None),
            (Value::Null, None),
            (
                Value::Array(vec![Value::Boolean(true), Value::Boolean(true)].into()),
                None,
            ),
        ] {
            assert_eq!(value.as_bool(), expected, "{value:?}");
            assert_eq!(value.is_truthy(), expected == Some(true), "{value:?}");
        }
    }

    #[test]
    fn an_empty_cell_is_zero_as_one_number_and_others_read_as_numbers() {
        assert_eq!(Value::Null.as_cell_number(), Some(0.0));
        assert_eq!(Value::Boolean(true).as_cell_number(), Some(1.0));
        assert_eq!(Value::Boolean(false).as_number(), Some(0.0));
        assert_eq!(Value::Text("x".to_string()).as_cell_number(), None);
        assert_eq!(Value::Text("a".into()), Value::Text("a".into()));
        assert_ne!(Value::Text("a".into()), Value::Text("b".into()));
        assert_eq!(Value::Boolean(true), Value::Boolean(true));
        assert_ne!(Value::Number(1.0), Value::Number(2.0));
    }

    /// An empty cell (ADR-059): the table of the ADR, measured in Gnumeric 1.12
    /// and `LibreOffice` 26.2 on 2026-11-12, which agree on every value here.
    /// `x` is 10, empty, 30, empty, 0; `blank` is one empty cell; `b` is a column
    /// of empty cells.
    mod empty_cells {
        use crate::core::array_calculator::evaluator::tests as h;
        use crate::core::array_calculator::evaluator::Value;

        #[test]
        fn an_empty_cell_is_what_excel_reads_it_as() {
            let ctx = h::empty_cells();
            let b = Value::Boolean;
            for (formula, expected) in [
                ("blank + 1", Value::Number(1.0)),
                ("blank * 5", Value::Number(0.0)),
                ("-blank", Value::Number(0.0)),
                ("blank = 0", b(true)),
                ("blank = \"\"", b(true)),
                ("blank = FALSE", b(true)),
                ("blank <> 0", b(false)),
                ("blank <> \"\"", b(false)),
                ("blank = 1", b(false)),
                ("blank < 1", b(true)),
                ("ISBLANK(blank)", b(true)),
                ("ISNUMBER(blank)", b(false)),
                ("IF(blank, 1, 2)", Value::Number(2.0)),
                ("\"[\" & blank & \"]\"", Value::Text("[]".into())),
                ("LEN(blank)", Value::Number(0.0)),
                ("ROUND(blank, 0)", Value::Number(0.0)),
                ("ABS(blank)", Value::Number(0.0)),
            ] {
                assert_eq!(h::eval(formula, &ctx).unwrap(), expected, "{formula}");
            }
        }
    }

    /// E-PADDED-NUMERIC-TEXT: text that spells a number with spaces around
    /// it is that number where text is read as a number. Gnumeric 1.12 and
    /// `LibreOffice` 24.2 (`ssconvert --recalc` and `soffice`, 2026-12-13) give
    /// `" 5"+1`, `"5 "+1` and `" 5 "+1` 6, `"  -2 "*3` -6, `" 1E3"+1` 1001,
    /// `VALUE(" 5 ")` 5 and `" 2026-01-31"+0` 46053; Excel's VALUE page
    /// allows spaces around the number. Text of spaces alone is no number
    #[test]
    fn text_with_spaces_around_a_number_is_that_number() {
        use crate::core::array_calculator::evaluator::tests as h;
        for (formula, expected) in [
            ("\" 5\" + 1", 6.0),
            ("\"5 \" + 1", 6.0),
            ("\" 5 \" + 1", 6.0),
            ("\"  -2 \" * 3", -6.0),
            ("\" 1E3\" + 1", 1001.0),
            ("--\" 5\"", 5.0),
            ("VALUE(\" 5 \")", 5.0),
            ("\" 2026-01-31\" + 0", 46053.0),
        ] {
            h::is_exactly(formula, expected);
        }
        assert_eq!(Value::Text("   ".to_string()).as_number(), None);
        h::fails("\"   \" + 1");
    }

    /// Text an operator reads as a number is read as VALUE reads it, as in
    /// Excel, whose VALUE page takes a percentage, a currency sign and
    /// thousands separators: `"50%"+1` is 1.5 (blind case B23 of
    /// E-RANGE-NUMERIC-TEXT), `"$5"+1` 6, `"1,000"+1` 1001
    #[test]
    fn an_operator_reads_text_as_value_does() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("\"50%\" + 1", 1.5);
        h::is_exactly("\"$5\" + 1", 6.0);
        h::is_exactly("\"1,000\" + 1", 1001.0);
        h::is_exactly("\"1,000\" * 2", 2000.0);
        h::fails("\"x\" + 1");
        // a tab or a no-break space is not a space around the number
        h::fails("(\"5\" & CHAR(160)) + 1");
        h::fails("(CHAR(9) & \"5\") - 1");
        // spaces around a form only VALUE reads are no bar, any other
        // whitespace is: 1.5 and 1001 by hand
        h::is_exactly("\" 50% \" + 1", 1.5);
        h::is_exactly("\" 1,000\" + 1", 1001.0);
        h::fails("(CHAR(9) & \"50%\") + 1");
        h::fails("(\"1,000\" & CHAR(160)) + 1");
        h::fails("(\"$5\" & CHAR(10)) + 1");
        // what is not an operator keeps the narrower reading
        assert_eq!(Value::Text("50%".to_string()).as_number(), None);
    }

    /// An array of one is its item, read as the item alone is: "50%" is a
    /// half, an empty cell 0 and "x" #VALUE!, as in Excel `="50%"*1`, `=A3+1`
    /// of an empty A3 and `="x"*1` are
    #[test]
    fn an_array_of_one_is_read_as_its_item() {
        let one = |item: Value| Value::Array(vec![item].into());
        let text = |text: &str| Value::Text(text.to_string());
        for (item, number) in [(text("50%"), 0.5), (Value::Null, 0.0)] {
            assert_eq!(one(item.clone()).as_cell_number(), Some(number));
            assert_eq!(one(item).argument_number(), Ok(Some(number)));
        }
        assert_eq!(one(text("x")).as_cell_number(), None);
        assert!(one(text("x")).argument_number().is_err());
    }

    /// Only an array of one item is read as its item: an empty array and an
    /// array of two have no one number, so they are no value (`None`), as
    /// the doc of `argument_number` says; a mutant that read the first item
    /// of any array survived the review's tests (Mutants, shard 0)
    #[test]
    fn an_array_of_no_item_or_of_several_is_no_number() {
        let array = |items: Vec<Value>| Value::Array(items.into());
        assert_eq!(array(vec![]).argument_number(), Ok(None));
        assert_eq!(
            array(vec![Value::Number(1.0), Value::Number(2.0)]).argument_number(),
            Ok(None)
        );
        assert_eq!(
            array(vec![Value::Number(7.0)]).argument_number(),
            Ok(Some(7.0))
        );
    }

    /// Text that VALUE reads is that number wherever one is taken, as
    /// `"50%" + 1` was already (E-NUMBER-TEXT-IN-ARGUMENTS): most functions,
    /// the minus and the percent sign refused it. Each figure is what
    /// `LibreOffice` 26.2 and Gnumeric 1.12 give (the audit's rc53.py), or by
    /// hand with the number in the text's place
    #[test]
    fn text_as_value_reads_it_is_a_number_in_every_argument() {
        use crate::core::array_calculator::evaluator::tests as h;
        for (formula, expected) in [
            ("-\"50%\"", -0.5),
            ("\"50%\"%", 0.005),
            ("ABS(\"-50%\")", 0.5),
            ("ROUND(\"50%\", 1)", 0.5),
            ("ROUND(\"1,000.4\", 0)", 1000.0),
            ("ROUNDUP(\"1,000.4\", 0)", 1001.0),
            ("TRUNC(\"$16.5\")", 16.0),
            ("INT(\"$16.5\")", 16.0),
            ("SQRT(\"$16\")", 4.0),
            ("POWER(\"50%\", 2)", 0.25),
            ("MOD(\"1,003\", 10)", 3.0),
            ("SIGN(\"-$5\")", -1.0),
            ("CEILING(\"$16.5\", 1)", 17.0),
            ("EXP(\"0%\")", 1.0),
            ("SIN(\"0%\")", 0.0),
            ("LEN(LEFT(\"apple\", \"200%\"))", 2.0),
            ("CHOOSE(\"200%\", 5, 6)", 6.0),
            ("DATE(\"2,024\", 1, 1) * 1", 45292.0),
            ("TIME(\"600%\", 0, 0)", 0.25),
            ("EDATE(45306, \"100%\") * 1", 45337.0),
            ("LARGE({5,6,7}, \"200%\")", 6.0),
            ("PERCENTILE({5,6,7}, \"50%\")", 6.0),
            ("NPV(\"10%\", 110)", 100.0),
            ("SLN(\"$1,000\", 0, 5)", 200.0),
            ("NORM.S.INV(\"50%\")", 0.0),
            ("FORECAST(\"300%\", {1,2}, {1,2})", 3.0),
            ("SUM(SEQUENCE(\"300%\"))", 6.0),
            ("ISEVEN(\"200%\") * 1", 1.0),
            ("NORM.DIST(0, 0, 1, \"TRUE\")", 0.5),
            ("NORM.S.DIST(0, \"true\")", 0.5),
        ] {
            let got = h::number(formula);
            assert!((got - expected).abs() < 1e-12, "{formula}: {got}");
        }
        assert!((h::number("EFFECT(\"12%\", 12)") - 0.126_825_03).abs() < 5e-9);
        // What VALUE does not read is refused as it was
        for formula in [
            "-\"abc\"",
            "ABS(\"5 %x\")",
            "ROUND(\"\", 0)",
            "ABS(\"\t5\")",
        ] {
            h::fails(formula);
        }
        h::fails_with("NORM.S.DIST(0, \"yes\")", "needs TRUE or FALSE");
    }

    /// E-TEXT-ARGUMENT-READ-AS-ZERO: text that is no number, where a number
    /// or a flag is taken, is #VALUE! in Excel (its `="x"*1` and
    /// `="TRUE"*1`, and its financial pages: a nonnumeric argument is
    /// #VALUE!); Forge read it as 0, FALSE or the argument left out
    #[test]
    fn text_that_is_no_number_is_value_error_where_a_number_is_taken() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[]);
        for formula in [
            "ROUND(2.345,\"x\")",
            "PMT(\"x\",12,1000)",
            "PMT(0.05,12,1000,100,\"TRUE\")",
            "LEFT(\"apple\",\"x\")",
            "HLOOKUP(4,{1,2,4,7,9},1,\"x\")",
            "YEARFRAC(DATE(2024,1,15),DATE(2025,3,20),\"\")",
            "TEXTJOIN(\",\",\"x\",\"a\")",
        ] {
            h::fails_in(formula, &ctx, "#VALUE!");
        }
        // numeric text is its number, as in Excel: 2.3
        h::is_exactly_in("ROUND(2.345,\"1\")", &ctx, 2.3);
        // found by the review of #908: a one-item array of text, a flag of
        // RANDARRAY, a tab or a no-break space around a number
        for formula in [
            "ROUND(2.345,{\"x\"})",
            "PMT({\"x\"},12,1000)",
            "RANDARRAY(2,1,1,10,\"x\")",
            "ROUND(2.345,\"\t1\")",
            "ROUND(2.345,\"1\u{a0}\")",
        ] {
            h::fails_in(formula, &ctx, "#VALUE!");
        }
        h::is_exactly_in("ROUND(2.345,{\"1\"})", &ctx, 2.3);
        // an error item given as an argument is that error (ADR-093)
        assert!(matches!(
            Value::Error(crate::core::array_calculator::evaluator::EvalError::new("#N/A")).argument_flag(),
            Err(e) if e.message == "#N/A"
        ));
        // the text TRUE or FALSE as a flag reads as before, until Excel is asked
        h::is_exactly_in("HLOOKUP(5,{1,2,4,7,9},1,\"TRUE\")", &ctx, 4.0);
        h::fails_in("HLOOKUP(5,{1,2,4,7,9},1,\"false\")", &ctx, "#N/A");
        assert!(Value::Lambda {
            params: Vec::new(),
            body: Box::new(Expr::Number(1.0)),
            names: std::sync::Arc::default(),
        }
        .argument_flag()
        .is_err());
    }

    /// E-TEXT-ARGUMENT-READ-AS-ZERO's blind cases (ADR-090), by a fresh
    /// agent on Sonnet 5.5 from the item and Excel's documentation alone
    /// (2026-12-16), as it wrote them: text where a function takes a number
    /// or a flag is read as its number when it is one and is #VALUE! when it
    /// is none ("", " ", "x", "TRUE"). It marked T5, T10, T71, T76 and T90
    /// unsure. T77 to T80 and T84, of a two-dimensional array constant that
    /// Forge refuses (ADR-064), are taken out by the maintainer's ruling
    /// (2026-12-17) and recorded in the item.
    const BLIND_CASES: &[(&str, &str, f64)] = &[
        // Excel ROUND: num_digits non-numeric text is #VALUE!
        ("T1", "=IFERROR(ROUND(2.345,\"x\"),-1)", -1.0),
        // "" is text, not coercible: #VALUE!
        ("T2", "=IFERROR(ROUND(2.345,\"\"),-1)", -1.0),
        // " " is not a number: #VALUE!
        ("T3", "=IFERROR(ROUND(2.345,\" \"),-1)", -1.0),
        // numeric text "1" read as 1 digit
        ("T4", "=IF(ROUND(2.345,\"1\")=2.3,1,0)", 1.0),
        // " 2 " reads as 2 like VALUE(" 2 ") (unsure on padded spaces)
        ("T5", "=IF(ROUND(2.345,\" 2 \")=2.35,1,0)", 1.0),
        // numeric text "-2" is -2
        ("T6", "=ROUND(1234,\"-2\")", 1200.0),
        // text "TRUE" is not a number (="TRUE"*1 is #VALUE!)
        ("T7", "=IFERROR(ROUND(2.345,\"TRUE\"),-1)", -1.0),
        // logical TRUE typed is 1
        ("T8", "=IF(ROUND(2.345,TRUE)=2.3,1,0)", 1.0),
        // "1E1" = 10 digits
        ("T9", "=IF(ROUND(2.345,\"1E1\")=2.345,1,0)", 1.0),
        // "50%" = 0.5, truncated to 0 digits (unsure)
        ("T10", "=ROUND(2.345,\"50%\")", 2.0),
        // #VALUE! non-numeric digits
        ("T11", "=IFERROR(ROUNDUP(2.341,\"x\"),-1)", -1.0),
        // "1" read as 1
        ("T12", "=IF(ROUNDUP(2.341,\"1\")=2.4,1,0)", 1.0),
        // "" is text
        ("T13", "=IFERROR(ROUNDUP(2.341,\"\"),-1)", -1.0),
        // "" is text
        ("T14", "=IFERROR(ROUNDDOWN(2.349,\"\"),-1)", -1.0),
        // "1" read as 1
        ("T15", "=IF(ROUNDDOWN(2.349,\"1\")=2.3,1,0)", 1.0),
        // number arg text is #VALUE!
        ("T16", "=IFERROR(ROUNDDOWN(\"x\",1),-1)", -1.0),
        // #VALUE!
        ("T17", "=IFERROR(TRUNC(2.349,\"x\"),-1)", -1.0),
        // "1" read as 1
        ("T18", "=IF(TRUNC(2.349,\"1\")=2.3,1,0)", 1.0),
        // "" is text
        ("T19", "=IFERROR(TRUNC(2.349,\"\"),-1)", -1.0),
        // #VALUE!
        ("T20", "=IFERROR(CEILING(2.1,\"x\"),-1)", -1.0),
        // "1" read as significance 1
        ("T21", "=CEILING(2.1,\"1\")", 3.0),
        // #VALUE!
        ("T22", "=IFERROR(CEILING(\"x\",1),-1)", -1.0),
        // "" is text
        ("T23", "=IFERROR(FLOOR(2.9,\"\"),-1)", -1.0),
        // "1" read as 1
        ("T24", "=FLOOR(2.9,\"1\")", 2.0),
        // #VALUE!
        ("T25", "=IFERROR(INT(\"x\"),-1)", -1.0),
        // numeric text read as 2.7
        ("T26", "=INT(\"2.7\")", 2.0),
        // "" as typed text is #VALUE!
        ("T27", "=IFERROR(INT(\"\"),-1)", -1.0),
        // " " is not a number
        ("T28", "=IFERROR(INT(\" \"),-1)", -1.0),
        // logical TRUE typed is 1
        ("T29", "=INT(TRUE)", 1.0),
        // text "TRUE" not a number
        ("T30", "=IFERROR(INT(\"TRUE\"),-1)", -1.0),
        // #VALUE!
        ("T31", "=IFERROR(MOD(10,\"x\"),-1)", -1.0),
        // "3" read as 3
        ("T32", "=MOD(10,\"3\")", 1.0),
        // #VALUE!
        ("T33", "=IFERROR(MOD(\"x\",3),-1)", -1.0),
        // "" is text
        ("T34", "=IFERROR(MOD(10,\"\"),-1)", -1.0),
        // #VALUE!
        ("T35", "=IFERROR(POWER(2,\"x\"),-1)", -1.0),
        // "3" read as 3
        ("T36", "=POWER(2,\"3\")", 8.0),
        // "" is text
        ("T37", "=IFERROR(POWER(\"\",2),-1)", -1.0),
        // "-1" is -1
        ("T38", "=POWER(2,\"-1\")", 0.5),
        // LEFT num_chars text is #VALUE!
        ("T39", "=IFERROR(LEN(LEFT(\"apple\",\"x\")),-1)", -1.0),
        // "2" read as 2
        ("T40", "=LEN(LEFT(\"apple\",\"2\"))", 2.0),
        // "" is text (error, not a string)
        ("T41", "=IFERROR(LEFT(\"apple\",\"\"),-1)", -1.0),
        // TRUE is 1
        ("T42", "=LEN(LEFT(\"apple\",TRUE))", 1.0),
        // negative num_chars is #VALUE!
        ("T43", "=IFERROR(LEFT(\"apple\",\"-1\"),-1)", -1.0),
        // #VALUE!
        ("T44", "=IFERROR(RIGHT(\"apple\",\"x\"),-1)", -1.0),
        // "2" read as 2
        ("T45", "=IF(RIGHT(\"apple\",\"2\")=\"le\",1,0)", 1.0),
        // start_num text #VALUE!
        ("T46", "=IFERROR(MID(\"apple\",\"x\",3),-1)", -1.0),
        // num_chars text #VALUE!
        ("T47", "=IFERROR(MID(\"apple\",2,\"x\"),-1)", -1.0),
        // numeric text read as numbers
        ("T48", "=IF(MID(\"apple\",\"2\",\"3\")=\"ppl\",1,0)", 1.0),
        // #VALUE!
        ("T49", "=IFERROR(REPT(\"a\",\"x\"),-1)", -1.0),
        // "3" read as 3
        ("T50", "=LEN(REPT(\"ab\",\"3\"))", 6.0),
        // "" is text
        ("T51", "=IFERROR(REPT(\"a\",\"\"),-1)", -1.0),
        // start_num text #VALUE!
        ("T52", "=IFERROR(FIND(\"p\",\"apple\",\"x\"),-1)", -1.0),
        // "3" read as 3
        ("T53", "=FIND(\"p\",\"apple\",\"3\")", 3.0),
        // "" is text
        ("T54", "=IFERROR(FIND(\"p\",\"apple\",\"\"),-1)", -1.0),
        // TRUE is 1
        ("T55", "=FIND(\"p\",\"apple\",TRUE)", 2.0),
        // #VALUE!
        ("T56", "=IFERROR(SEARCH(\"P\",\"apple\",\"x\"),-1)", -1.0),
        // "3" read as 3
        ("T57", "=SEARCH(\"p\",\"apple\",\"3\")", 3.0),
        // start_num text #VALUE!
        ("T58", "=IFERROR(REPLACE(\"apple\",\"x\",1,\"Z\"),-1)", -1.0),
        // num_chars text #VALUE!
        ("T59", "=IFERROR(REPLACE(\"apple\",1,\"x\",\"Z\"),-1)", -1.0),
        // numeric text read as numbers
        (
            "T60",
            "=IF(REPLACE(\"apple\",\"2\",\"1\",\"Z\")=\"aZple\",1,0)",
            1.0,
        ),
        // instance_num text #VALUE!
        (
            "T61",
            "=IFERROR(SUBSTITUTE(\"banana\",\"a\",\"o\",\"x\"),-1)",
            -1.0,
        ),
        // "2" = second instance
        (
            "T62",
            "=IF(SUBSTITUTE(\"banana\",\"a\",\"o\",\"2\")=\"banona\",1,0)",
            1.0,
        ),
        // return_type text #VALUE!
        ("T63", "=IFERROR(WEEKDAY(DATE(2024,3,15),\"x\"),-1)", -1.0),
        // 2024-03-15 is a Friday; type 2 Mon=1
        ("T64", "=WEEKDAY(DATE(2024,3,15),\"2\")", 5.0),
        // "" is text
        ("T65", "=IFERROR(WEEKDAY(DATE(2024,3,15),\"\"),-1)", -1.0),
        // TRUE is 1, type 1 Sun=1, Fri=6
        ("T66", "=WEEKDAY(DATE(2024,3,15),TRUE)", 6.0),
        // match_type text #VALUE!
        ("T67", "=IFERROR(MATCH(4,{1,2,4,7,9},\"x\"),-1)", -1.0),
        // "0" read as exact
        ("T68", "=MATCH(4,{1,2,4,7,9},\"0\")", 3.0),
        // "1" read as ascending approximate
        ("T69", "=MATCH(5,{1,2,4,7,9},\"1\")", 3.0),
        // "" is text
        ("T70", "=IFERROR(MATCH(4,{1,2,4,7,9},\"\"),-1)", -1.0),
        // TRUE is 1 (unsure)
        ("T71", "=MATCH(5,{1,2,4,7,9},TRUE)", 3.0),
        // range_lookup text #VALUE!
        ("T72", "=IFERROR(HLOOKUP(4,{1,2,4,7,9},1,\"x\"),-1)", -1.0),
        // logical FALSE exact
        ("T73", "=HLOOKUP(4,{1,2,4,7,9},1,FALSE)", 4.0),
        // "" is text
        ("T74", "=IFERROR(HLOOKUP(4,{1,2,4,7,9},1,\"\"),-1)", -1.0),
        // row_index text #VALUE!
        (
            "T75",
            "=IFERROR(HLOOKUP(4,{1,2,4,7,9},\"x\",FALSE),-1)",
            -1.0,
        ),
        // "1" read as TRUE approximate (unsure)
        ("T76", "=HLOOKUP(5,{1,2,4,7,9},1,\"1\")", 4.0),
        // column_num text #VALUE!
        ("T81", "=IFERROR(INDEX({1,2,4,7,9},1,\"x\"),-1)", -1.0),
        // "3" read as 3
        ("T82", "=INDEX({1,2,4,7,9},1,\"3\")", 4.0),
        // "" is text
        ("T83", "=IFERROR(INDEX({1,2,4,7,9},1,\"\"),-1)", -1.0),
        // a1 text #VALUE!
        ("T85", "=IFERROR(ADDRESS(3,2,1,\"x\"),-1)", -1.0),
        // abs_num text #VALUE!
        ("T86", "=IFERROR(ADDRESS(3,2,\"x\"),-1)", -1.0),
        // FALSE gives R1C1
        ("T87", "=IF(ADDRESS(3,2,1,FALSE)=\"R3C2\",1,0)", 1.0),
        // numeric text row
        ("T88", "=IF(ADDRESS(\"3\",2)=\"$B$3\",1,0)", 1.0),
        // column text #VALUE!
        ("T89", "=IFERROR(ADDRESS(3,\"x\"),-1)", -1.0),
        // "" is text (unsure)
        ("T90", "=IFERROR(ADDRESS(3,2,1,\"\"),-1)", -1.0),
        // financial: nonnumeric arg is #VALUE!
        ("T91", "=IFERROR(PMT(\"x\",12,1000,100,0),-1)", -1.0),
        // text "TRUE" not a number
        ("T92", "=IFERROR(PMT(0.05,12,1000,100,\"TRUE\"),-1)", -1.0),
        // "" is text
        ("T93", "=IFERROR(PMT(0.05,12,1000,100,\"\"),-1)", -1.0),
        // type "1" read as 1; derivation
        (
            "T94",
            "=IF(ABS(PMT(0.05,12,1000,100,\"1\")+113.43614383)<0.000001,1,0)",
            1.0,
        ),
        // same formula, type 0
        (
            "T95",
            "=IF(ABS(PMT(0.05,12,1000,100,0)+119.10795102)<0.000001,1,0)",
            1.0,
        ),
        // #VALUE!
        ("T96", "=IFERROR(FV(\"x\",12,-100,1000,0),-1)", -1.0),
        // #VALUE!
        ("T97", "=IFERROR(FV(0.05,12,-100,1000,\"x\"),-1)", -1.0),
        // type "1"
        (
            "T98",
            "=IF(ABS(FV(0.05,12,-100,1000,\"1\")+124.55804138)<0.000001,1,0)",
            1.0,
        ),
        // #VALUE!
        ("T99", "=IFERROR(PV(0.05,\"x\",-100,0,0),-1)", -1.0),
        // text TRUE not number
        ("T100", "=IFERROR(PV(0.05,12,-100,0,\"TRUE\"),-1)", -1.0),
        // derivation
        (
            "T101",
            "=IF(ABS(PV(0.05,12,-100,0,\"0\")-886.32516365)<0.000001,1,0)",
            1.0,
        ),
        // #VALUE!
        ("T102", "=IFERROR(NPER(\"x\",-100,1000,0,0),-1)", -1.0),
        // "" is text
        ("T103", "=IFERROR(NPER(0.05,-100,1000,0,\"\"),-1)", -1.0),
        // ln(100/50)/ln(1.05)
        (
            "T104",
            "=IF(ABS(NPER(0.05,-100,1000)-14.20669908)<0.000001,1,0)",
            1.0,
        ),
        // #VALUE!
        ("T105", "=IFERROR(RATE(12,-100,\"x\"),-1)", -1.0),
        // "" is text
        ("T106", "=IFERROR(RATE(\"\",-100,1000),-1)", -1.0),
        // #VALUE!
        ("T107", "=IFERROR(RATE(12,-100,1000,0,\"x\"),-1)", -1.0),
        // #VALUE!
        ("T108", "=IFERROR(IPMT(0.05,1,12,1000,100,\"x\"),-1)", -1.0),
        // #VALUE!
        ("T109", "=IFERROR(IPMT(\"x\",1,12,1000),-1)", -1.0),
        // period 1 interest is -pv*r
        (
            "T110",
            "=IF(ABS(IPMT(0.05,1,12,1000,100,0)+50)<0.000001,1,0)",
            1.0,
        ),
        // text TRUE not number
        (
            "T111",
            "=IFERROR(PPMT(0.05,1,12,1000,100,\"TRUE\"),-1)",
            -1.0,
        ),
        // #VALUE!
        ("T112", "=IFERROR(PPMT(0.05,\"x\",12,1000),-1)", -1.0),
        // PMT minus IPMT
        (
            "T113",
            "=IF(ABS(PPMT(0.05,1,12,1000,100,0)+69.10795102)<0.000001,1,0)",
            1.0,
        ),
        // basis text #VALUE!
        (
            "T114",
            "=IFERROR(YEARFRAC(DATE(2024,1,1),DATE(2024,7,1),\"x\"),-1)",
            -1.0,
        ),
        // "" is text
        (
            "T115",
            "=IFERROR(YEARFRAC(DATE(2024,1,1),DATE(2024,7,1),\"\"),-1)",
            -1.0,
        ),
        // 30/360: 180/360
        (
            "T116",
            "=YEARFRAC(DATE(2024,1,1),DATE(2024,7,1),\"0\")",
            0.5,
        ),
        // factor text #VALUE!
        ("T117", "=IFERROR(DDB(1000,100,5,1,\"x\"),-1)", -1.0),
        // 1000*2/5
        ("T118", "=DDB(1000,100,5,1,\"2\")", 400.0),
        // "" is text
        ("T119", "=IFERROR(DDB(1000,100,5,1,\"\"),-1)", -1.0),
        // period text #VALUE!
        ("T120", "=IFERROR(DDB(1000,100,5,\"x\"),-1)", -1.0),
        // ignore_empty text #VALUE!
        (
            "T121",
            "=IFERROR(TEXTJOIN(\",\",\"x\",\"a\",\"b\"),-1)",
            -1.0,
        ),
        // "a,b"
        ("T122", "=LEN(TEXTJOIN(\",\",TRUE,\"a\",\"\",\"b\"))", 3.0),
        // "a,,b"
        ("T123", "=LEN(TEXTJOIN(\",\",FALSE,\"a\",\"\",\"b\"))", 4.0),
        // "" is text
        ("T124", "=IFERROR(TEXTJOIN(\",\",\"\",\"a\"),-1)", -1.0),
        // number 0 is FALSE
        ("T125", "=LEN(TEXTJOIN(\",\",0,\"a\",\"\",\"b\"))", 4.0),
    ];

    #[test]
    fn blind_text_where_a_number_or_a_flag_is_taken() {
        let ctx = crate::core::array_calculator::evaluator::tests::table(&[]);
        let wrong: Vec<String> = BLIND_CASES
            .iter()
            .map(|(id, formula, expected)| {
                let got = crate::core::array_calculator::evaluator::tests::eval(formula, &ctx);
                let right = matches!(got, Ok(Value::Number(n)) if (n - expected).abs() < 1e-9);
                (
                    right,
                    format!("{id}: {formula} gave {got:?}, expected {expected}"),
                )
            })
            .filter(|(right, _)| !right)
            .map(|(_, line)| line)
            .collect();
        assert_eq!(wrong, Vec::<String>::new());
    }
}
