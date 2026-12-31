//! The operators of a formula: arithmetic, comparison and `&`, element by
//! element over arrays, and unary minus. `+` adds as Excel does, a text that
//! reads as a number or a date included; `&` joins.

use super::error_item::kept;
use super::{date_serial, excel_date_serial, EvalError, Grid, Value};
use crate::core::precision::{excel_equal, excel_order, final_sum};
use std::cmp::Ordering;

/// Evaluate a binary operation, element by element when an operand is an array.
///
/// Arrays pair up by row and column, as [`element_by_element`] says.
pub(super) fn evaluate_binary_op(
    op: &str,
    left: &Value,
    right: &Value,
) -> Result<Value, EvalError> {
    element_by_element(op, left, right, evaluate_scalar_binary_op)
}

/// The last operation of a cell's formula, a `+` or `-`: as
/// [`evaluate_binary_op`], with each result that nearly cancels set to 0, as
/// Excel sets it (ADR-066, [`final_sum`]).
pub(super) fn evaluate_final_op(op: &str, left: &Value, right: &Value) -> Result<Value, EvalError> {
    element_by_element(op, left, right, |op, l, r| {
        let result = evaluate_scalar_binary_op(op, l, r)?;
        Ok(match (&result, l.as_number(), r.as_number()) {
            (Value::Number(n), Some(a), Some(b)) => Value::Number(final_sum(a, b, *n)),
            _ => result,
        })
    })
}

/// A scalar operation `scalar`, applied element by element when an operand is
/// an array, as Excel applies it: two arrays of the same rows and columns
/// pair up, and an array of one row or one column is repeated along the
/// other's (`SEQUENCE(2, 3) * {1,10,100}` scales each row; `{1,2} + {10;20;30}`
/// is three rows of two), so a row and a column make a table, each item of
/// one with each of the other (E-ROW-BY-COLUMN-TABLE). A scalar applies to
/// every element. Rows or columns that differ, neither being one, are an
/// error, where Excel gives #N/A past the smaller.
fn element_by_element(
    op: &str,
    left: &Value,
    right: &Value,
    scalar: impl Fn(&str, &Value, &Value) -> Result<Value, EvalError> + Copy,
) -> Result<Value, EvalError> {
    // Each pair's result in its item, an error included: the left item's
    // error first, as Excel gives it (ADR-093)
    let each = |pairs: &mut dyn Iterator<Item = (&Value, &Value)>, columns: usize| {
        let items = pairs
            .map(|(a, b)| match (a, b) {
                (Value::Error(e), _) | (_, Value::Error(e)) => Value::Error(e.clone()),
                _ => kept(element_by_element(op, a, b, scalar)),
            })
            .collect::<Vec<_>>();
        Ok(Value::Array(Grid::new(items, columns)))
    };
    match (left, right) {
        (Value::Array(l), Value::Array(r)) => {
            let (Some(rows), Some(columns)) = (
                repeated(l.rows(), r.rows()),
                repeated(l.columns(), r.columns()),
            ) else {
                return Err(EvalError::new(format!(
                    "#N/A: '{op}' of arrays of {} and {}: arrays pair up when \
                     their rows and columns are the same, or one of them is one \
                     (Excel gives #N/A past the smaller)",
                    shape(l),
                    shape(r)
                )));
            };
            each(
                &mut (0..rows * columns).map(|i| {
                    let (row, column) = (i / columns, i % columns);
                    (repeated_at(l, row, column), repeated_at(r, row, column))
                }),
                columns,
            )
        },
        (Value::Array(l), scalar_right) => {
            each(&mut l.iter().map(|item| (item, scalar_right)), l.columns())
        },
        (scalar_left, Value::Array(r)) => {
            each(&mut r.iter().map(|item| (scalar_left, item)), r.columns())
        },
        _ => scalar(op, left, right),
    }
}

/// The rows (or columns) of two arrays paired up: the same, or the other's
/// where one has one
const fn repeated(left: usize, right: usize) -> Option<usize> {
    if left == right || right == 1 {
        Some(left)
    } else if left == 1 {
        Some(right)
    } else {
        None
    }
}

/// The item of an array at a row and column, the one row or column of an
/// array of one repeated along it
fn repeated_at(grid: &Grid, row: usize, column: usize) -> &Value {
    let column = column.min(grid.columns() - 1);
    &grid[row.min(grid.rows() - 1) * grid.columns() + column]
}

/// An array's rows and columns, in words
fn shape(grid: &Grid) -> String {
    format!("{} rows by {} columns", grid.rows(), grid.columns())
}

/// `base ^ exponent` as Excel computes it, for `^`, `POWER` and `POW`: 0^0
/// and a negative base with a fractional exponent are #NUM!, and 0 to a
/// negative power is #DIV/0!.
pub fn power(base: f64, exponent: f64) -> Result<Value, EvalError> {
    if base == 0.0 && exponent == 0.0 {
        return Err(EvalError::new("#NUM!: 0^0 is undefined"));
    }
    if base == 0.0 && exponent < 0.0 {
        return Err(EvalError::new("#DIV/0!: zero to a negative power"));
    }
    let result = base.powf(exponent);
    if result.is_nan() {
        return Err(EvalError::new(
            "#NUM!: negative base with a fractional exponent",
        ));
    }
    finite(result)
}

/// Excel returns #NUM! when arithmetic overflows; an f64 would quietly become
/// inf. A result that is not a number (infinity minus infinity) is #NUM! too:
/// written to a model it would be `.nan`, and to a workbook a cell Excel
/// cannot read.
fn finite(result: f64) -> Result<Value, EvalError> {
    if result.is_infinite() {
        Err(EvalError::new("#NUM!: result is too large"))
    } else if result.is_nan() {
        Err(EvalError::new("#NUM!: the result is not a number"))
    } else {
        Ok(Value::Number(result))
    }
}

/// An operand of arithmetic as a number: text as VALUE reads it, as Excel's
/// operators do (`"50%"`, `"$5"`, `"1,000"`; blind case B23 of
/// E-RANGE-NUMERIC-TEXT), with spaces around it but no other whitespace (a
/// tab or a no-break space is no number).
fn operand(value: &Value) -> Option<f64> {
    match value {
        Value::Text(text) => value
            .as_number()
            .or_else(|| super::text::convert::read_number(text.trim_matches(' '))),
        other => other.as_number(),
    }
}

/// Both operands as numbers, or an error naming the side that is not one.
fn numbers(left: &Value, right: &Value) -> Result<(f64, f64), EvalError> {
    let l = operand(left).ok_or_else(|| EvalError::new("Left operand must be a number"))?;
    let r = operand(right).ok_or_else(|| EvalError::new("Right operand must be a number"))?;
    Ok((l, r))
}

fn evaluate_scalar_binary_op(op: &str, left: &Value, right: &Value) -> Result<Value, EvalError> {
    // An empty cell is 0 in arithmetic, and equal to both 0 and "" (and to
    // FALSE), as in Excel (ADR-059); `&` reads it as "", and `<` and its like
    // as the kind of the other side
    if matches!(left, Value::Null) || matches!(right, Value::Null) {
        let empty_equal = |other: &Value| match other {
            Value::Null => true,
            Value::Text(t) => t.is_empty(),
            Value::Boolean(b) => !b,
            other => other.as_number() == Some(0.0),
        };
        let other = if matches!(left, Value::Null) {
            right
        } else {
            left
        };
        match op {
            "=" => return Ok(Value::Boolean(empty_equal(other))),
            "<>" => return Ok(Value::Boolean(!empty_equal(other))),
            // `&` reads it as "", and an order takes the other side's kind
            "&" | "<" | ">" | "<=" | ">=" => {},
            _ => {
                let zero = Value::Number(0.0);
                let l = if matches!(left, Value::Null) {
                    &zero
                } else {
                    left
                };
                let r = if matches!(right, Value::Null) {
                    &zero
                } else {
                    right
                };
                return evaluate_scalar_binary_op(op, l, r);
            },
        }
    }
    match op {
        // Arithmetic operators
        // `+` adds, as in Excel: a date is its day number and "5" is 5.
        // Text that is neither is #VALUE!; `&` joins text (ADR-054).
        "+" => {
            let (Some(l), Some(r)) = (operand(left), operand(right)) else {
                return Err(EvalError::new(
                    "#VALUE!: + adds numbers; use & or CONCAT to join text",
                ));
            };
            finite(l + r)
        },
        "-" => {
            let (l, r) = numbers(left, right)?;
            finite(l - r)
        },
        "*" => {
            let (l, r) = numbers(left, right)?;
            finite(l * r)
        },
        "/" => {
            let (l, r) = numbers(left, right)?;
            if r == 0.0 {
                Err(EvalError::new("Division by zero"))
            } else {
                finite(l / r)
            }
        },
        "^" => {
            let (l, r) = numbers(left, right)?;
            power(l, r)
        },

        // String concatenation operator
        "&" => Ok(Value::Text(format!(
            "{}{}",
            left.as_text(),
            right.as_text()
        ))),

        // Comparison operators
        "=" => Ok(Value::Boolean(values_equal(left, right))),
        "<>" => Ok(Value::Boolean(!values_equal(left, right))),
        "<" | ">" | "<=" | ">=" => {
            let order = excel_kind_order(left, right)?;
            Ok(Value::Boolean(match op {
                "<" => order == Some(Ordering::Less),
                ">" => order == Some(Ordering::Greater),
                "<=" => matches!(order, Some(Ordering::Less | Ordering::Equal)),
                _ => matches!(order, Some(Ordering::Greater | Ordering::Equal)),
            }))
        },

        _ => Err(EvalError::new(format!("Unknown operator: {op}"))),
    }
}

/// A value as `<`, `>`, `<=` and `>=` order it: Excel puts every number
/// below every text, every text below FALSE, and FALSE below TRUE
/// (Microsoft's "Sort data in a range or table"; E-LOGICAL-ABOVE-NUMBERS and
/// E-NUMERIC-TEXT-ORDERED-AS-A-NUMBER). A date written as text, four, two
/// and two digits from 1900-03-01 on, is its day number (ADR-054, ADR-060);
/// other text is text, "2" and a code such as "1-2-3" included.
#[derive(Clone, Copy)]
enum Ordered<'v> {
    Number(f64),
    Text(&'v str),
    Logical(bool),
}

impl<'v> Ordered<'v> {
    /// The value as it is ordered; `None` for an empty cell, which takes the
    /// kind of the other side
    fn of(value: &'v Value) -> Result<Option<Self>, EvalError> {
        match value {
            Value::Number(n) => Ok(Some(Self::Number(*n))),
            Value::Text(text) => Ok(Some(
                excel_date_serial(text).map_or(Self::Text(text), Self::Number),
            )),
            Value::Boolean(b) => Ok(Some(Self::Logical(*b))),
            Value::Null => Ok(None),
            _ => Err(EvalError::new("#VALUE!: a LAMBDA cannot be compared")),
        }
    }

    /// Where the kind stands in Excel's order: numbers, text, logicals
    const fn rank(self) -> u8 {
        match self {
            Self::Number(_) => 0,
            Self::Text(_) => 1,
            Self::Logical(_) => 2,
        }
    }

    /// An empty cell as this side reads it, as for = (ADR-059): 0 against a
    /// number, "" against text, FALSE against a logical
    const fn empty_beside(self) -> Self {
        match self {
            Self::Number(_) => Self::Number(0.0),
            Self::Text(_) => Self::Text(""),
            Self::Logical(_) => Self::Logical(false),
        }
    }
}

/// How `left` compares with `right` in Excel's order of kinds: two numbers to
/// 15 significant digits, as `=` (ADR-065), two texts by their characters
/// without case, and FALSE below TRUE; two empty cells are equal. `None`
/// where a number is not a number.
fn excel_kind_order(left: &Value, right: &Value) -> Result<Option<Ordering>, EvalError> {
    let (l, r) = match (Ordered::of(left)?, Ordered::of(right)?) {
        (Some(l), Some(r)) => (l, r),
        (Some(l), None) => (l, l.empty_beside()),
        (None, Some(r)) => (r.empty_beside(), r),
        (None, None) => return Ok(Some(Ordering::Equal)),
    };
    Ok(match (l, r) {
        (Ordered::Number(a), Ordered::Number(b)) => excel_order(a, b),
        (Ordered::Text(a), Ordered::Text(b)) => Some(a.to_lowercase().cmp(&b.to_lowercase())),
        (Ordered::Logical(a), Ordered::Logical(b)) => Some(a.cmp(&b)),
        (a, b) => Some(a.rank().cmp(&b.rank())),
    })
}

/// How SORT orders two values: as `<` orders them, numbers, then text, then
/// FALSE and TRUE (Microsoft's "Sort data in a range or table"), and empty
/// cells last, as a sort puts blanks
pub(super) fn sort_order(left: &Value, right: &Value) -> Ordering {
    let empty = |value: &Value| matches!(value, Value::Null);
    empty(left).cmp(&empty(right)).then_with(|| {
        excel_kind_order(left, right)
            .ok()
            .flatten()
            .unwrap_or(Ordering::Equal)
    })
}

/// Check if two values are equal
pub fn values_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        // Rounded to 15 significant digits, as Excel's `=` (ADR-065)
        (Value::Number(l), Value::Number(r)) => excel_equal(*l, *r),
        (Value::Text(l), Value::Text(r)) => l.to_lowercase() == r.to_lowercase(),
        (Value::Boolean(l), Value::Boolean(r)) => l == r,
        (Value::Null, Value::Null) => true,
        (Value::Array(l), Value::Array(r)) => {
            // Arrays are equal if same length and all elements equal
            if l.len() != r.len() {
                return false;
            }
            l.iter().zip(r.iter()).all(|(a, b)| values_equal(a, b))
        },
        // Single-element array compared with scalar
        (Value::Array(arr), other) if arr.len() == 1 => values_equal(&arr[0], other),
        (other, Value::Array(arr)) if arr.len() == 1 => values_equal(other, &arr[0]),
        // A date is equal to its day number: `d = DATE(2026, 1, 31)` (ADR-054).
        // Other text is never equal to a number, as in Excel (`"5" = 5` is FALSE).
        (Value::Text(text), Value::Number(n)) | (Value::Number(n), Value::Text(text)) => {
            date_serial(text).is_some_and(|serial| excel_equal(serial, *n))
        },
        // Boolean vs Number is never equal: in Excel and Gnumeric `TRUE = 1`
        // and `FALSE = 0` are FALSE (arithmetic still coerces: TRUE + 1 = 2).
        _ => false,
    }
}

/// Evaluate a unary operation
pub(super) fn evaluate_unary_op(op: &str, operand: &Value) -> Result<Value, EvalError> {
    if let Value::Array(grid) = operand {
        // An item's error stays in its item (ADR-093)
        let items = grid
            .iter()
            .map(|item| match item {
                Value::Error(e) => Value::Error(e.clone()),
                _ => kept(evaluate_unary_op(op, item)),
            })
            .collect::<Vec<_>>();
        return Ok(Value::Array(Grid::new(items, grid.columns())));
    }
    match op {
        // -(an empty cell) is 0 (ADR-059), and so is its percent
        "-" | "%" if matches!(operand, Value::Null) => Ok(Value::Number(0.0)),
        "-" => {
            let n = operand
                .as_number()
                .ok_or_else(|| EvalError::new("Operand must be a number"))?;
            // 0 - n, so that -(0) is 0 and not -0, as Excel shows it
            Ok(Value::Number(0.0 - n))
        },
        // Excel's `x%`, a hundredth of x
        "%" => {
            let n = operand
                .as_number()
                .ok_or_else(|| EvalError::new("Operand of % must be a number"))?;
            Ok(Value::Number(n / 100.0))
        },
        _ => Err(EvalError::new(format!("Unknown unary operator: {op}"))),
    }
}

#[cfg(test)]
mod tests {
    /// Unary minus over an array keeps an item's error in its item
    /// (ADR-093): -(1/{1;0}) is {-1;#DIV/0!}, then {-1;7}, 6 by hand
    #[test]
    fn unary_minus_keeps_an_items_error() {
        super::super::tests::is_exactly("SUM(IFERROR(-(1 / {1;0}), 7))", 6.0);
        // and keeps the item's own error: -IF({1;0}, 1, NA()) is {-1;#N/A},
        // which IFNA makes {-1;7}, 6 by hand (an error of its own, #VALUE!,
        // would pass IFNA)
        super::super::tests::is_exactly("SUM(IFNA(-IF({1;0}, 1, NA()), 7))", 6.0);
    }

    /// The last `+` or `-` of a cell (ADR-066): element by element, and only
    /// where both operands are numbers
    mod final_op {
        use super::super::{evaluate_final_op, Value};

        fn numbers(value: &Value) -> Vec<f64> {
            match value {
                Value::Array(items) => items.iter().map(|v| v.as_number().unwrap()).collect(),
                other => vec![other.as_number().unwrap()],
            }
        }

        #[test]
        fn each_element_that_nearly_cancels_is_zero() {
            let sums = Value::Array(vec![Value::Number(0.1 + 0.2), Value::Number(1.0)].into());
            let result = evaluate_final_op("-", &sums, &Value::Number(0.3)).unwrap();
            let got = numbers(&result);
            assert!(got[0].abs() <= 0.0, "{got:?}");
            assert!((got[1] - 0.7).abs() <= 0.0, "{got:?}");
        }

        #[test]
        fn an_empty_cell_is_zero_and_cancels_nothing() {
            let result = evaluate_final_op("+", &Value::Null, &Value::Number(5e-17)).unwrap();
            assert!((numbers(&result)[0] - 5e-17).abs() <= 0.0);
        }
    }

    /// Excel's comparison operators compare two numbers rounded to 15
    /// significant digits (ADR-065), all six alike: Microsoft's floating-point
    /// article and Q&A. `LibreOffice` 26.2 gives each of these; Gnumeric 1.12
    /// compares exactly.
    mod fifteen_digits {
        use crate::core::array_calculator::evaluator::tests as h;

        fn holds(formula: &str) -> bool {
            h::truth(formula)
        }

        #[test]
        fn binary_noise_is_equal_and_neither_above_nor_below() {
            for (a, b) in [
                ("0.1 + 0.2", "0.3"),
                ("100 * 1.1", "110"),
                ("0.3 - 0.1", "0.2"),
            ] {
                assert!(holds(&format!("{a} = {b}")), "{a} = {b}");
                assert!(!holds(&format!("{a} <> {b}")), "{a} <> {b}");
                assert!(holds(&format!("{a} <= {b}")), "{a} <= {b}");
                assert!(holds(&format!("{a} >= {b}")), "{a} >= {b}");
                assert!(!holds(&format!("{a} < {b}")), "{a} < {b}");
                assert!(!holds(&format!("{a} > {b}")), "{a} > {b}");
            }
        }

        /// The sixteenth digit does not count, the fifteenth does
        #[test]
        fn the_fifteenth_digit_counts() {
            assert!(holds("1 + 1E-15 = 1"));
            assert!(!holds("1 + 1E-14 = 1"));
            assert!(holds("1 + 1E-14 > 1"));
            assert!(!holds("1 + 1E-13 = 1"));
            assert!(!holds("1 + 5E-11 = 1"));
            assert!(holds("1E15 + 0.2 = 1E15"));
            assert!(holds("1E10 + 1E-6 = 1E10"));
            assert!(holds("123456789.12345678 = 123456789.12345679"));
            // 1000000000000001 is 1.00000000000000E+15 to 15 digits. LibreOffice
            // and Gnumeric find it unequal; the rule as Microsoft describes it
            // finds it equal (not checked in Excel: ADR-065)
            assert!(holds("1E15 + 1 = 1E15"));
            assert!(!holds("1E15 + 10 = 1E15"));
        }

        /// Fifteen digits of each number, however small: no tolerance near 0
        #[test]
        fn a_tiny_number_is_not_zero() {
            assert!(!holds("-1E-12 = 0"));
            assert!(holds("-1E-12 < 0"));
            assert!(!holds("1E-12 = 2E-12"));
            assert!(!holds("1E-300 = 0"));
            assert!(holds("1E-300 > 0"));
            assert!(holds("0 = -0"));
        }

        /// A date and its day number, by the same rule
        #[test]
        fn a_date_and_its_day_number() {
            assert!(holds("\"2026-01-31\" = 46053"));
            assert!(!holds("\"2026-01-31\" = 46053.0001"));
        }

        /// SWITCH matches as = does (`LibreOffice`; not checked in Excel)
        #[test]
        fn switch_matches_as_equals_does() {
            h::is_exactly("SWITCH(0.1 + 0.2, 0.3, 1, 0)", 1.0);
            h::is_exactly("SWITCH(-1E-12, 0, 1, 2)", 2.0);
        }
    }
    /// `<`, `>`, `<=` and `>=` order values of different kinds as Excel does:
    /// every number, then every text, then FALSE, then TRUE (Microsoft's
    /// "Sort data in a range or table", which the comparison operators
    /// follow). Measured in the maintainer's Excel (iOS, 2026-12-09):
    /// `TRUE>100` and `FALSE>1E300` are both TRUE
    /// (`validation/sweep/excel_asked.py`, rows 1 and 2); Gnumeric 1.12
    /// gives 1 and 1 for `=IF(TRUE>100, 1, 0)` and `=IF(FALSE>1E300, 1, 0)`
    /// (E-LOGICAL-ABOVE-NUMBERS). `LibreOffice` reads a logical as a number
    /// and is no judge here.
    mod logical_above_numbers {
        use crate::core::array_calculator::evaluator::tests as h;

        #[test]
        fn a_logical_value_is_above_every_number() {
            assert!(h::truth("TRUE > 100"));
            assert!(h::truth("FALSE > 1E300"));
            assert!(h::truth("FALSE < TRUE"));
            assert!(!h::truth("TRUE < 0"));
            assert!(h::truth("-1E300 < FALSE"));
            assert!(h::truth("100 <= TRUE"));
            assert!(!h::truth("1 >= TRUE"));
            assert!(!h::truth("TRUE <= FALSE"));
            assert!(h::truth("TRUE >= TRUE"));
        }

        /// A logical is above every text too, and a date (a number) below it
        #[test]
        fn a_logical_value_is_above_every_text_and_date() {
            assert!(h::truth("FALSE > \"zzz\""));
            assert!(h::truth("\"2\" < TRUE"));
            assert!(h::truth("DATE(2026, 1, 31) < FALSE"));
            assert!(h::truth("\"2026-01-31\" < FALSE"));
        }

        /// A LAMBDA, on either side, has no place in the order
        #[test]
        fn a_lambda_is_not_compared() {
            use crate::core::array_calculator::evaluator::Value;
            use crate::core::array_calculator::parser::Expr;
            let lambda = Value::Lambda {
                params: vec!["x".into()],
                body: Box::new(Expr::Number(1.0)),
                names: std::sync::Arc::default(),
            };
            let one = Value::Number(1.0);
            for (l, r) in [(&lambda, &one), (&one, &lambda)] {
                assert_eq!(
                    super::super::evaluate_binary_op("<", l, r)
                        .unwrap_err()
                        .message,
                    "#VALUE!: a LAMBDA cannot be compared"
                );
            }
        }

        /// = and <> are untouched: a logical never equals a number
        #[test]
        fn equality_is_unchanged() {
            assert!(!h::truth("TRUE = 1"));
            assert!(h::truth("TRUE <> 1"));
        }
    }

    /// `<`, `>`, `<=` and `>=` keep text that spells a number as text
    /// (E-NUMERIC-TEXT-ORDERED-AS-A-NUMBER): text is above every number, and
    /// two texts compare by their characters, without case. Excel's order of
    /// kinds (numbers, then text, then FALSE, then TRUE: Microsoft's "Sort
    /// data in a range or table"); `LibreOffice` 26.2 gives `"2">2` and
    /// `"10"<"9"` TRUE. A date written as text is its day number (ADR-054).
    mod numeric_text_is_text {
        use crate::core::array_calculator::evaluator::tests as h;
        use crate::core::array_calculator::evaluator::Value;

        #[test]
        fn text_is_above_every_number() {
            assert!(h::truth("\"2\" > 2"));
            assert!(h::truth("2 < \"2\""));
            assert!(!h::truth("\"2\" <= 2"));
            assert!(h::truth("\"2\" >= 1E300"));
            assert!(h::truth("\"x\" > 1"));
            assert!(h::truth("1 < \"x\""));
        }

        #[test]
        fn two_texts_compare_by_their_characters_without_case() {
            assert!(h::truth("\"10\" < \"9\""));
            assert!(h::truth("\"a\" < \"B\""));
            assert!(h::truth("\"ABC\" <= \"abc\""));
            assert!(h::truth("\"ABC\" >= \"abc\""));
            assert!(!h::truth("\"b\" < \"A\""));
            assert!(h::truth("\"\" < \"0\""));
        }

        /// An empty cell is 0 against a number, "" against a text and FALSE
        /// against a logical, as it is for = (ADR-059)
        #[test]
        fn an_empty_cell_takes_the_kind_of_the_other_side() {
            let ctx = h::empty_cells();
            let truth = |formula: &str| h::eval(formula, &ctx);
            let yes = Ok(Value::Boolean(true));
            let no = Ok(Value::Boolean(false));
            assert_eq!(truth("blank < \"0\""), yes);
            assert_eq!(truth("\"0\" > blank"), yes);
            assert_eq!(truth("blank < \"\""), no);
            assert_eq!(truth("blank < 1"), yes);
            assert_eq!(truth("blank > -1"), yes);
            assert_eq!(truth("blank < FALSE"), no);
            assert_eq!(truth("blank >= FALSE"), yes);
            assert_eq!(truth("blank < TRUE"), yes);
            assert_eq!(truth("blank <= blank"), yes);
            assert_eq!(truth("blank < blank"), no);
            // <> is still the opposite of =: an empty cell equals "" and 0
            assert_eq!(truth("blank <> \"\""), no);
            assert_eq!(truth("blank <> 1"), yes);
        }

        /// Text only loosely shaped like a date, such as a part code, is
        /// text: above every number by Excel's order of kinds. Only four,
        /// two and two digits from 1900-03-01 on are a date (ADR-060)
        #[test]
        fn a_code_shaped_loosely_like_a_date_is_text() {
            assert!(h::truth("\"1-2-3\" > 0"));
            assert!(h::truth("\"10-11-12\" > 1E300"));
            assert!(h::truth("\"2026-1-5\" > 1E300"));
            assert!(h::truth("\"1900-01-15\" > 1E300"));
        }

        /// A date written as text is ordered as its day number (ADR-054)
        #[test]
        fn a_date_is_its_day_number() {
            assert!(h::truth("\"2026-01-31\" > 46052"));
            assert!(h::truth("\"2026-01-31\" < DATE(2026, 2, 1)"));
            assert!(h::truth("\"2026-01-31\" < \"2026-02-01\""));
            assert!(h::truth("\"2026-01-31\" >= 46053"));
        }

        /// The case a modeller meets: codes kept as text. `d.zip` is
        /// `["02139", "10001", "9"]` and `d.v` `[1, 2, 4]`: `zip > "1"` is
        /// `[0, 1, 1]` ("0" is before "1"), and
        /// `SUMPRODUCT((d.zip > "1") * d.v)` is 6, as `LibreOffice` 26.2 gives
        /// (Forge gave `[1, 1, 1]` and 7)
        #[test]
        fn a_column_of_codes_kept_as_text() {
            let ctx = h::table(&[
                ("zip", h::texts(&["02139", "10001", "9"])),
                ("v", h::numbers(&[1.0, 2.0, 4.0])),
            ]);
            h::is_exactly_in("SUMPRODUCT((t.zip > \"1\") * t.v)", &ctx, 6.0);
            // The weights are a column, as the codes are: a row would make a
            // table of the two, as in Excel (E-ROW-BY-COLUMN-TABLE)
            h::is_exactly_in("SUM(IF(t.zip > \"1\", 1, 0) * {100; 10; 1})", &ctx, 11.0);
        }
    }

    use super::*;
    use crate::core::array_calculator::evaluator::tests::{array_ctx, eval};
    use crate::core::array_calculator::evaluator::EvalContext;

    /// The blind cases below: formula, Excel's figure, and its source
    const BLIND: [(&str, f64, &str); 46] = [
        (
            r"IF(TRUE>100, 1, 0)",
            1.0,
            r"Item 1 (measured in Excel; logical above every number)",
        ),
        (r"IF(FALSE>1E300, 1, 0)", 1.0, r"Item 1 (measured in Excel)"),
        (
            r"IF(TRUE>-1E300, 1, 0)",
            1.0,
            r"Type order numbers < text < FALSE < TRUE",
        ),
        (
            r"IF(FALSE>0, 1, 0)",
            1.0,
            r"FALSE is above every number, zero included",
        ),
        (r"IF(FALSE<0, 1, 0)", 0.0, r"Same rule, reversed"),
        (
            r"IF(FALSE<-1E300, 1, 0)",
            0.0,
            r"FALSE is above even the smallest number",
        ),
        (r"IF(TRUE<=1E300, 1, 0)", 0.0, r"TRUE is above every number"),
        (r"IF(TRUE>=FALSE, 1, 0)", 1.0, r"FALSE < TRUE"),
        (r"IF(FALSE>TRUE, 1, 0)", 0.0, r"FALSE < TRUE"),
        (r"IF(FALSE>=FALSE, 1, 0)", 1.0, r"Equal logicals"),
        (
            r"IF(TRUE=1, 1, 0)",
            0.0,
            r"Item 1: = is unchanged, a logical never equals a number",
        ),
        (
            r#"IF("2"=2, 1, 0)"#,
            0.0,
            r"Item 2: = already keeps text apart",
        ),
        (
            r#"IF("2">2, 1, 0)"#,
            1.0,
            r"Item 2: text is above every number",
        ),
        (r#"IF("2"<=2, 1, 0)"#, 0.0, r"Text above number, so not <="),
        (r#"IF("2">=2, 1, 0)"#, 1.0, r"Text above number"),
        (
            r#"IF("10"<"9", 1, 0)"#,
            1.0,
            r#"Item 2: text compared by characters, "1" < "9""#,
        ),
        (r#"IF("2"<TRUE, 1, 0)"#, 1.0, r"Item 2: text below TRUE"),
        (r#"IF("a"<FALSE, 1, 0)"#, 1.0, r"Text below FALSE"),
        (
            r#"IF("a">1E300, 1, 0)"#,
            1.0,
            r"Text above the largest number",
        ),
        (
            r#"IF("a"<-1E300, 1, 0)"#,
            0.0,
            r"Text is not below the smallest number",
        ),
        (
            r#"IF(""<0, 1, 0)"#,
            0.0,
            r"Empty text is still text, above numbers",
        ),
        (
            r#"IF(""<"a", 1, 0)"#,
            1.0,
            r"Empty string sorts before any non-empty text",
        ),
        (r#"IF(""<"", 1, 0)"#, 0.0, r"Equal strings, not less"),
        (r#"IF(""<=FALSE, 1, 0)"#, 1.0, r"Text below FALSE"),
        (
            r#"IF("ABC"<="abc", 1, 0)"#,
            1.0,
            r"Text compared without case, so equal",
        ),
        (r#"IF("ABC">="abc", 1, 0)"#, 1.0, r"Same"),
        (r#"IF("ABC"<"abc", 1, 0)"#, 0.0, r"Equal without case"),
        (r#"IF("a"<"B", 1, 0)"#, 1.0, r"Case-insensitive: a < b"),
        (
            r#"IF("Z">"a", 1, 0)"#,
            1.0,
            r"Case-insensitive: z > a (a plain code-point comparison would give 0)",
        ),
        (
            r#"IF("007"<"07", 1, 0)"#,
            1.0,
            r#"Character by character: second char "0" < "7""#,
        ),
        (
            r#"IF(" a"<"a", 1, 0)"#,
            1.0,
            r"A space sorts before letters",
        ),
        (
            r#"IF("ab"<"abc", 1, 0)"#,
            1.0,
            r"A proper prefix sorts first",
        ),
        (
            r#"SUMPRODUCT(({1,"a",TRUE}>0)*1)"#,
            3.0,
            r#"1>0, "a">0 (text above number), TRUE>0"#,
        ),
        (
            r#"SUMPRODUCT(({1,"a",TRUE}>"a")*1)"#,
            1.0,
            r#"1>"a" no, "a">"a" no, TRUE>"a" yes"#,
        ),
        (
            r#"SUMPRODUCT(({1,"a",TRUE}<1E300)*1)"#,
            1.0,
            r"Only the number is below 1E300",
        ),
        (
            r#"SUMPRODUCT(({"02139","10001","9"}>"1")*{1,2,4})"#,
            6.0,
            r#"Item 2 zip example: "02139" no, "10001" yes (prefix then longer), "9" yes, so 2+4"#,
        ),
        (
            r#"IF(TEXT(5,"0")>4, 1, 0)"#,
            1.0,
            r#"TEXT gives text "5", text above number"#,
        ),
        (
            r#"IF(UPPER("a")<"b", 1, 0)"#,
            1.0,
            r#""A" vs "b" without case: a < b"#,
        ),
        (r#"IF(LOWER("B")>="b", 1, 0)"#, 1.0, r"Equal without case"),
        (
            r#"IF(LEN("abc")>"2", 1, 0)"#,
            0.0,
            r"A number is below any text",
        ),
        (
            r#"IF(VALUE("2")<"1", 1, 0)"#,
            1.0,
            r#"VALUE gives the number 2, below text "1""#,
        ),
        (r"IF(NOT(TRUE>100), 1, 0)", 0.0, r"TRUE>100 is TRUE"),
        (
            r#"IF("2026-01-31">=46053, 1, 0)"#,
            1.0,
            r"Engine's date rule: 2026-01-31 is day 46053 (Jan 1 2026 = 46023, plus 30), so equal",
        ),
        (
            r#"IF("2026-01-31">46053, 1, 0)"#,
            0.0,
            r"Date rule, equal not greater",
        ),
        (
            r#"IF("2026-01-31"<46054, 1, 0)"#,
            1.0,
            r"Date rule: 46053 < 46054",
        ),
        (
            r#"IF("2026-13-45">46054, 1, 0)"#,
            1.0,
            r"Not a valid date shape, so text, above numbers (unsure)",
        ),
    ];

    /// Blind cases of E-LOGICAL-ABOVE-NUMBERS and
    /// E-NUMERIC-TEXT-ORDERED-AS-A-NUMBER, as a fresh agent wrote them
    /// (Sonnet 5.5, 2026-12-13) from the two roadmap items and Excel's
    /// order of kinds alone, without the code: formula, Excel's figure, and
    /// where the figure comes from
    #[test]
    fn blind_cases_of_the_order_of_kinds() {
        use crate::core::array_calculator::evaluator::tests as h;
        let got: Vec<(&str, Option<Value>, &str)> = BLIND
            .iter()
            .map(|(formula, _, source)| {
                (
                    *formula,
                    h::eval(formula, &EvalContext::new()).ok(),
                    *source,
                )
            })
            .collect();
        let expected: Vec<(&str, Option<Value>, &str)> = BLIND
            .iter()
            .map(|(formula, figure, source)| (*formula, Some(Value::Number(*figure)), *source))
            .collect();
        assert_eq!(got, expected);
    }

    /// `POWER` and `POW` gave 1 for 0^0, where Excel and Forge's own `^` give
    /// #NUM!; all three now follow Excel.
    #[test]
    fn power_functions_match_the_operator() {
        let ctx = EvalContext::new();
        for (formula, error) in [
            ("0^0", "#NUM!"),
            ("POWER(0, 0)", "#NUM!"),
            ("POW(0, 0)", "#NUM!"),
            ("POWER(0, -1)", "#DIV/0!"),
            ("POW(-8, 1/3)", "#NUM!"),
        ] {
            let err = eval(formula, &ctx).unwrap_err().to_string();
            assert!(err.contains(error), "{formula}: {err}");
        }
        assert_eq!(eval("POWER(2, 10)", &ctx).unwrap(), Value::Number(1024.0));
        assert_eq!(eval("POW(-2, 3)", &ctx).unwrap(), Value::Number(-8.0));
    }

    #[test]
    fn test_eval_arithmetic() {
        let ctx = EvalContext::new();
        assert_eq!(eval("2 + 3", &ctx).unwrap(), Value::Number(5.0));
        assert_eq!(eval("10 - 4", &ctx).unwrap(), Value::Number(6.0));
        assert_eq!(eval("3 * 4", &ctx).unwrap(), Value::Number(12.0));
        assert_eq!(eval("15 / 3", &ctx).unwrap(), Value::Number(5.0));
        assert_eq!(eval("2 ^ 3", &ctx).unwrap(), Value::Number(8.0));
    }

    #[test]
    fn test_eval_power_zero_to_zero() {
        let ctx = EvalContext::new();
        // Excel: 0^0 is #NUM!
        assert!(eval("0 ^ 0", &ctx)
            .unwrap_err()
            .to_string()
            .contains("#NUM!"));
        // Excel: 0 to a negative power is #DIV/0!
        assert!(eval("0 ^ -1", &ctx)
            .unwrap_err()
            .to_string()
            .contains("#DIV/0!"));
        // Excel: negative base, fractional exponent is #NUM!
        assert!(eval("(0 - 8) ^ 0.5", &ctx).is_err());
    }

    #[test]
    fn test_eval_overflow_is_num_error() {
        // Excel: arithmetic that overflows is #NUM!, never infinity
        let ctx = EvalContext::new();
        for formula in [
            "2 ^ 1024",
            "1E308 * 10",
            "1E308 + 1E308",
            "-1E308 - 1E308",
            "1E308 / 1E-10",
        ] {
            let err = eval(formula, &ctx).unwrap_err().to_string();
            assert!(err.contains("#NUM!"), "{formula}: {err}");
        }
        for formula in ["POWER(2, 1024)", "EXP(1000)", "SUM(1E308, 1E308)"] {
            let err = eval(formula, &ctx).unwrap_err().to_string();
            assert!(err.contains("#NUM!"), "{formula}: {err}");
        }
        assert_eq!(
            eval("2 ^ 1023", &ctx)
                .unwrap()
                .as_number()
                .map(f64::is_finite),
            Some(true)
        );
    }

    #[test]
    fn test_eval_precedence() {
        let ctx = EvalContext::new();
        assert_eq!(eval("2 + 3 * 4", &ctx).unwrap(), Value::Number(14.0));
        assert_eq!(eval("(2 + 3) * 4", &ctx).unwrap(), Value::Number(20.0));
    }

    #[test]
    fn test_eval_unary_minus() {
        let ctx = EvalContext::new();
        assert_eq!(eval("-5", &ctx).unwrap(), Value::Number(-5.0));
        assert_eq!(eval("10 + -3", &ctx).unwrap(), Value::Number(7.0));
    }

    #[test]
    fn test_eval_double_negative() {
        let ctx = EvalContext::new();
        // --5 = 5
        assert_eq!(eval("--5", &ctx).unwrap(), Value::Number(5.0));
    }

    /// Excel's postfix `%` (E-PERCENT-LITERAL): a hundredth of what it
    /// follows, binding tighter than `^` and less than a sign
    #[test]
    fn a_percent_is_a_hundredth() {
        use crate::core::array_calculator::evaluator::tests::empty_cells;
        let mut ctx = empty_cells();
        ctx.scalars.insert("price".into(), Value::Number(80.0));
        ctx.scalars.insert("word".into(), Value::Text("a".into()));
        for (formula, expected) in [
            ("price * 10%", 8.0),
            ("10%", 0.1),
            ("-50%", -0.5),
            ("50%^2", 0.25),
            ("2^200%", 4.0),
            ("-50%^2", 0.25),
            ("(1 + 1)%", 0.02),
            ("price%", 0.8),
            ("50%%", 0.005),
            ("blank%", 0.0),
            ("\"30\"%", 0.3),
            ("SUM({50, 150}%)", 2.0),
        ] {
            assert_eq!(
                eval(formula, &ctx),
                Ok(Value::Number(expected)),
                "{formula}"
            );
        }
        assert_eq!(
            eval("word%", &ctx).unwrap_err().message,
            "Operand of % must be a number"
        );
        assert!(eval("%5", &ctx).is_err());
    }

    #[test]
    fn test_eval_triple_negative() {
        let ctx = EvalContext::new();
        // ---5 = -5
        assert_eq!(eval("---5", &ctx).unwrap(), Value::Number(-5.0));
    }

    #[test]
    fn test_eval_comparison() {
        let ctx = EvalContext::new();
        assert_eq!(eval("5 > 3", &ctx).unwrap(), Value::Boolean(true));
        assert_eq!(eval("5 < 3", &ctx).unwrap(), Value::Boolean(false));
        assert_eq!(eval("5 = 5", &ctx).unwrap(), Value::Boolean(true));
        assert_eq!(eval("5 <> 3", &ctx).unwrap(), Value::Boolean(true));
    }

    #[test]
    fn test_eval_boolean_comparison() {
        let ctx = EvalContext::new();
        // TRUE > FALSE = true: FALSE is below TRUE in Excel's order
        assert_eq!(eval("TRUE > FALSE", &ctx).unwrap(), Value::Boolean(true));
    }

    #[test]
    fn test_eval_boolean_number_equality() {
        let ctx = EvalContext::new();
        // Excel and Gnumeric: a boolean never equals a number
        assert_eq!(eval("TRUE = 1", &ctx).unwrap(), Value::Boolean(false));
        assert_eq!(eval("FALSE = 0", &ctx).unwrap(), Value::Boolean(false));
        assert_eq!(eval("TRUE <> 1", &ctx).unwrap(), Value::Boolean(true));
    }

    #[test]
    fn test_eval_string_equality() {
        let ctx = EvalContext::new();
        // "ABC" = "ABC" = true (exact string match)
        assert_eq!(
            eval("\"ABC\" = \"ABC\"", &ctx).unwrap(),
            Value::Boolean(true)
        );
        // Note: Forge uses case-insensitive string comparison (differs from Excel)
        // In Excel: "ABC" = "abc" would be false (case sensitive)
        // In Forge: "ABC" = "abc" is true (case insensitive)
        assert_eq!(
            eval("\"ABC\" = \"abc\"", &ctx).unwrap(),
            Value::Boolean(true)
        );
    }

    #[test]
    fn test_eval_floating_point_precision() {
        let ctx = EvalContext::new();
        // Two numbers are compared to 15 significant digits, as in Excel
        // (ADR-065): 0.1 + 0.2 is 0.30000000000000004, and 0.3 to 15 digits
        assert_eq!(eval("0.1 + 0.2 = 0.3", &ctx).unwrap(), Value::Boolean(true));
        // ROUND also ensures equality
        assert_eq!(
            eval("ROUND(0.1 + 0.2, 1) = 0.3", &ctx).unwrap(),
            Value::Boolean(true)
        );
    }

    #[test]
    fn test_eval_boolean_addition() {
        let ctx = EvalContext::new();
        // TRUE + 1 = 2 (TRUE coerces to 1)
        assert_eq!(eval("TRUE + 1", &ctx).unwrap(), Value::Number(2.0));
        // FALSE + 1 = 1 (FALSE coerces to 0)
        assert_eq!(eval("FALSE + 1", &ctx).unwrap(), Value::Number(1.0));
    }

    #[test]
    fn test_eval_boolean_multiplication() {
        let ctx = EvalContext::new();
        // TRUE * 5 = 5 (TRUE coerces to 1)
        assert_eq!(eval("TRUE * 5", &ctx).unwrap(), Value::Number(5.0));
        // FALSE * 5 = 0 (FALSE coerces to 0)
        assert_eq!(eval("FALSE * 5", &ctx).unwrap(), Value::Number(0.0));
    }

    #[test]
    fn test_array_arithmetic_inside_aggregates() {
        let ctx = array_ctx();
        for (formula, expected) in [
            ("SUM(p.a * p.b)", 140.0),
            ("SUM(p.a + 1)", 9.0),
            ("SUM(1 + p.a)", 9.0),
            ("SUM(-p.a)", -6.0),
            ("SUM(p.b / p.a)", 30.0),
            ("SUM(p.a ^ 2)", 14.0),
            ("SUM(p.a * p.one)", 30.0),
            ("AVERAGE(p.b / p.a)", 10.0),
            ("MAX(p.a + p.b)", 33.0),
            ("MIN(p.a * p.b)", 10.0),
            ("SUM((p.a > 1) * p.b)", 50.0),
        ] {
            assert_eq!(
                eval(formula, &ctx).unwrap(),
                Value::Number(expected),
                "{formula}"
            );
        }
    }

    /// Two arrays of as many items in shapes that are not a row and a
    /// column do not pair up: 2 rows by 3 columns against 3 by 2 leaves
    /// cells outside one of them, #N/A in Excel (by hand; Forge gave 91)
    #[test]
    fn a_table_against_another_of_other_rows_is_an_error() {
        use crate::core::array_calculator::evaluator::tests::{fails_with, is_exactly};
        fails_with("SUM(SEQUENCE(2, 3) * SEQUENCE(3, 2))", "#N/A");
        // Two tables of the same shape pair up, and a row repeats down one
        is_exactly("SUM(SEQUENCE(2, 3) * SEQUENCE(2, 3))", 91.0);
        is_exactly("SUM(SEQUENCE(2, 3) * {1,0,1})", 14.0);
    }

    /// E-ROW-BY-COLUMN-TABLE: a row and a column make a table, each item of
    /// the column with each of the row, as Excel makes it. By hand,
    /// {1,2,3} + {10;20;30} is 11 12 13 / 21 22 23 / 31 32 33: SUM 198, three
    /// rows and three columns, row 2 column 3 is 23 (Forge paired them item
    /// by item: 11, 22, 33, SUM 66)
    #[test]
    fn a_row_and_a_column_make_a_table() {
        use crate::core::array_calculator::evaluator::tests::is_exactly;
        is_exactly("SUM({1,2,3} + {10;20;30})", 198.0);
        is_exactly("ROWS({1,2,3} + {10;20;30})", 3.0);
        is_exactly("COLUMNS({1,2,3} + {10;20;30})", 3.0);
        is_exactly("INDEX({1,2,3} + {10;20;30}, 2, 3)", 23.0);
        // The column first gives the same table
        is_exactly("INDEX({10;20;30} + {1,2,3}, 3, 1)", 31.0);
    }

    #[test]
    fn test_array_arithmetic_length_mismatch_is_error() {
        let err = eval("SUM(p.a * p.short)", &array_ctx()).unwrap_err();
        // p.a is 3 rows and p.short 2: Excel gives #N/A past the shorter
        assert!(
            err.message
                .starts_with("#N/A: '*' of arrays of 3 rows by 1 columns and 2 rows by 1 columns"),
            "{}",
            err.message
        );
    }

    #[test]
    fn test_array_division_by_zero_element_is_error() {
        let err = eval("SUM(p.a / (p.a - 1))", &array_ctx()).unwrap_err();
        assert!(err.message.contains("zero"), "{}", err.message);
    }

    /// A date is a date (ADR-054): the text `2026-01-31` in a model, and its day
    /// number wherever a formula reads a number. `+` adds and `&` joins, as in
    /// Excel. Each result here is what Gnumeric and `LibreOffice` give for the
    /// exported formula over a real date (forge-e2e-gnumeric,
    /// `edge_real_dates.yaml`).
    /// What is not a number on either side of an arithmetic or comparing
    /// operator, or after a minus, is refused; an operator the parser does
    /// not make is unknown; and the last `+` of a cell passes an error on
    #[test]
    fn operands_that_are_not_numbers() {
        let refused = |formula: &str| eval(formula, &EvalContext::new()).unwrap_err().message;
        for op in ["-", "*", "/", "^"] {
            assert_eq!(
                refused(&format!("\"x\" {op} 1")),
                "Left operand must be a number",
                "{op}"
            );
            assert_eq!(
                refused(&format!("1 {op} \"x\"")),
                "Right operand must be a number",
                "{op}"
            );
        }
        assert_eq!(refused("-\"x\""), "Operand must be a number");
        let one = Value::Number(1.0);
        assert_eq!(
            evaluate_binary_op("%", &one, &one).unwrap_err().message,
            "Unknown operator: %"
        );
        assert_eq!(
            evaluate_unary_op("+", &one).unwrap_err().message,
            "Unknown unary operator: +"
        );
        assert_eq!(
            evaluate_final_op("+", &Value::Text("x".into()), &one)
                .unwrap_err()
                .message,
            "#VALUE!: + adds numbers; use & or CONCAT to join text"
        );
    }

    /// An array of one value on the left applies to each value on the right
    #[test]
    fn one_value_on_the_left_applies_to_each_on_the_right() {
        let numbers = |values: &[f64]| {
            Value::Array(crate::core::array_calculator::evaluator::Grid::row(
                values.iter().map(|v| Value::Number(*v)).collect::<Vec<_>>(),
            ))
        };
        // {1, 2} is a row, and so is the sum: 6, 7 by hand
        assert_eq!(
            eval("{5} + {1, 2}", &EvalContext::new()),
            Ok(numbers(&[6.0, 7.0]))
        );
    }

    /// An empty cell equals empty text and another empty cell
    #[test]
    fn an_empty_cell_equals_empty_text_and_itself() {
        use crate::core::array_calculator::evaluator::tests::empty_cells;
        let ctx = empty_cells();
        assert_eq!(eval("blank = \"\"", &ctx), Ok(Value::Boolean(true)));
        assert_eq!(
            eval("SWITCH(blank, blank, 1, 2)", &ctx),
            Ok(Value::Number(1.0))
        );
    }

    /// SWITCH compares as `=` does: TRUE with TRUE, an array of one value as
    /// that value, and arrays item by item, an item past the shorter one
    /// #N/A (Excel's array formulas): {1,1} is 2, and {1,2} is 3, by hand
    #[test]
    fn switch_compares_as_equals_does() {
        let ctx = EvalContext::new();
        for (formula, expected) in [
            ("SWITCH(TRUE, TRUE, 1, 2)", 1.0),
            ("SUM(SWITCH({1, 2}, {1, 2}, 1, 2))", 2.0),
            ("SUM(SWITCH({1, 2}, {1, 3}, 1, 2))", 3.0),
            ("SUM(IFERROR(SWITCH({1, 2}, {1, 2, 3}, 1, 2), 9))", 11.0),
            ("SWITCH({1}, 1, 1, 2)", 1.0),
            ("SWITCH(1, {1}, 1, 2)", 1.0),
        ] {
            assert_eq!(
                eval(formula, &ctx),
                Ok(Value::Number(expected)),
                "{formula}"
            );
        }
    }

    /// What overflows, or is not a number, is #NUM!: an infinite operand can
    /// come only from outside a formula, as a literal past the largest double
    /// is refused
    #[test]
    fn a_result_that_is_not_finite_is_num() {
        let infinity = Value::Number(f64::INFINITY);
        let refused =
            |op: &str, l: &Value, r: &Value| evaluate_binary_op(op, l, r).unwrap_err().message;
        assert_eq!(
            refused("-", &infinity, &infinity),
            "#NUM!: the result is not a number"
        );
        assert_eq!(
            refused("*", &Value::Number(0.0), &infinity),
            "#NUM!: the result is not a number"
        );
        assert_eq!(
            refused("+", &infinity, &Value::Number(1.0)),
            "#NUM!: result is too large"
        );
    }

    mod dates_as_dates {
        use crate::core::array_calculator::evaluator::tests as h;
        use crate::core::array_calculator::evaluator::EvalContext;

        /// `+` joined text when either side was text: `"5" + 1` was `"51"` (Excel:
        /// 6) and a date plus a day was `"2026-01-311"` (Excel: the next day).
        #[test]
        fn plus_adds_as_in_excel() {
            assert!((h::number("\"5\" + 1") - 6.0).abs() < 1e-12);
            assert!((h::number("\"2026-01-31\" + 1") - 46054.0).abs() < 1e-12);
            assert!((h::number("TRUE + 1") - 2.0).abs() < 1e-12);
            let error = h::eval("\"a\" + \"b\"", &EvalContext::new())
                .unwrap_err()
                .to_string();
            assert!(error.contains("#VALUE!"), "{error}");
            assert!(error.contains("use & or CONCAT"), "{error}");
        }

        #[test]
        fn ampersand_joins_text() {
            assert_eq!(h::text("\"a\" & \"b\""), "ab");
            assert_eq!(h::text("\"n\" & 1"), "n1");
            assert_eq!(h::text("1 & 2"), "12");
            assert_eq!(h::text("\"due \" & \"2026-01-31\""), "due 2026-01-31");
            // It binds less than + and more than a comparison, as in Excel
            assert_eq!(h::text("\"x\" & 1 + 2"), "x3");
            assert!(h::truth("\"a\" & \"b\" = \"ab\""));
        }

        /// `d = DATE(2026, 1, 31)` was FALSE for the date 2026-01-31.
        #[test]
        fn a_date_equals_its_day_number() {
            assert!(h::truth("\"2026-01-31\" = DATE(2026, 1, 31)"));
            assert!(h::truth("DATE(2026, 1, 31) = \"2026-01-31\""));
            assert!(!h::truth("\"2026-01-31\" <> 46053"));
            assert!(!h::truth("\"2026-01-31\" = 46054"));
            // Other text is never equal to a number, as in Excel
            assert!(!h::truth("\"5\" = 5"));
            assert!(h::truth("\"2026-01-31\" = \"2026-01-31\""));
        }
    }

    /// A date and its day number are equal wherever values are compared,
    /// either way round; two empty cells are equal
    #[test]
    fn a_date_equals_its_day_number_and_empty_equals_empty() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("SWITCH(\"2026-01-31\", 46053, 1, 2)", 1.0);
        h::is_exactly("SWITCH(46053, \"2026-01-31\", 1, 2)", 1.0);
        h::is_exactly("SWITCH(\"5\", 5, 1, 2)", 2.0);
        let ctx = h::empty_cells();
        assert_eq!(
            h::eval("blank = blank", &ctx).unwrap(),
            crate::core::array_calculator::evaluator::Value::Boolean(true)
        );
    }
}
