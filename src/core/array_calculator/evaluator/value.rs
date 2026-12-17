//! The value a formula evaluates to: a number, a text, a boolean, an
//! array, a lambda or an empty cell, and how each reads as a number or a
//! text where a formula needs one.

use super::{date_serial, number_text};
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
    /// A lambda function value (parameter names, body expression)
    Lambda {
        params: Vec<String>,
        body: Box<Expr>,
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
            Self::Text(s) => {
                // Spaces around it are not part of it (E-PADDED-NUMERIC-TEXT)
                let s = s.trim_matches(' ');
                // First a number, to 15 digits as Excel reads text
                if let Ok(n) = crate::core::precision::read_typed(s) {
                    return Some(n);
                }
                // Then a date (YYYY-MM-DD), as its day number
                date_serial(s)
            },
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
    /// (`=A3 + 1`, `ROUND(A3, 0)`, ADR-059). Elements of a range keep
    /// [`Value::as_number`], which skips an empty cell, as aggregates must.
    #[must_use]
    pub fn as_cell_number(&self) -> Option<f64> {
        match self {
            Self::Null => Some(0.0),
            other => other.as_number(),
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
        };
        let lambda2 = Value::Lambda {
            params: vec!["x".to_string()],
            body: Box::new(Expr::Number(1.0)),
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
}
