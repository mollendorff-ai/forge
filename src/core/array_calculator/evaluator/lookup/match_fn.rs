//! MATCH and XMATCH function implementations

use crate::core::array_calculator::evaluator::error_item::kept;
use crate::core::array_calculator::evaluator::{
    evaluate, require_args_range, values_equal, EvalContext, EvalError, Expr, Grid, Value,
};
use crate::core::array_calculator::evaluator::{excel_date_serial, number_or, wildcard};
use crate::core::precision;
use crate::core::precision::same;
use num_traits::ToPrimitive;
use std::cmp::Ordering;

/// Evaluate MATCH function
/// `MATCH(lookup_value`, `lookup_array`, [`match_type`])
/// Returns the relative position of an item in an array
pub fn eval_match(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args_range("MATCH", args, 2, 3)?;

    let lookup_value = evaluate(&args[0], ctx)?;

    let lookup_array = evaluate(&args[1], ctx)?;

    // A fraction is cut to a whole number (0.5 is an exact match), as
    // LibreOffice does; any other type counts by its sign, as Excel does:
    // MATCH(3, {1,3,5}, 2) is 2, an approximate match (checked in Excel,
    // 2026-11-14)
    let match_type = if args.len() > 2 {
        number_or(&args[2], ctx, 1.0)?.trunc()
    } else {
        1.0
    };

    let Value::Array(arr) = lookup_array else {
        return Err(EvalError::refusal("MATCH requires an array"));
    };
    if arr.is_table() {
        return Err(EvalError::new(format!(
            "#N/A: MATCH: {}",
            not_one_line(&arr)
        )));
    }

    let find = |lookup_value: &Value| {
        let found = if match_type == 0.0 {
            arr.iter()
                .position(|val| exact_match(lookup_value, val, true))
        } else {
            approximate_match(lookup_value, &arr, match_type.is_sign_negative())
        };
        found
            .map(|i| Value::Number(precision::count(i + 1)))
            .ok_or_else(|| EvalError::new("#N/A: MATCH: value not found"))
    };
    each_value(&lookup_value, |value, _| find(value))
}

/// What `find` gives `lookup`, or each of its values when it holds several:
/// each is looked up on its own, its error kept in its item, as in Excel:
/// `MATCH({"B","z"}, t, 0)` is {1,#N/A} (ADR-093). `find` is given the
/// value and its place.
pub(super) fn each_value(
    lookup: &Value,
    find: impl Fn(&Value, usize) -> Result<Value, EvalError>,
) -> Result<Value, EvalError> {
    match lookup {
        Value::Array(values) if values.len() > 1 => Ok(Value::Array(
            values
                .iter()
                .zip(0..)
                .map(|(value, at)| kept(find(value, at)))
                .collect::<Vec<_>>()
                .into(),
        )
        .shaped_like(values)),
        one => find(one, 0),
    }
}

/// Why a lookup does not read `table`: Excel looks in one row or one column
pub(super) fn not_one_line(table: &Grid) -> String {
    format!(
        "lookup_array must be one row or one column, and has {} rows and {} columns",
        table.rows(),
        table.columns()
    )
}

/// MATCH with match type 1 (`descending` false: the last value at most the
/// lookup value, in values sorted ascending) or -1 (the last value at least
/// it, in values sorted descending). Excel finds it by halving the range,
/// as Gnumeric and `LibreOffice` do, so on values not sorted that way it can
/// find another position than a search from the first would:
/// MATCH(0, {1,3,5,7,9,11}, -1) is 6 in all three (checked in Excel,
/// 2026-11-14). On sorted values with repeats it finds the last of them.
/// Only values of the lookup value's kind take part: numbers (a date
/// counts as its day number, as it is one in the workbook) for a number,
/// texts (ignoring case) for a text.
pub(super) fn approximate_match(lookup: &Value, arr: &[Value], descending: bool) -> Option<usize> {
    let lookup = Kind::of(lookup);
    let order = |val: &Value| -> Option<std::cmp::Ordering> {
        match (&lookup, Kind::of(val)) {
            (Kind::Number(x), Kind::Number(v)) => v.partial_cmp(x),
            (Kind::Text(x), Kind::Text(v)) if !v.is_empty() => {
                Some(v.to_lowercase().cmp(&x.to_lowercase()))
            },
            (Kind::Boolean(x), Kind::Boolean(v)) => Some(v.cmp(x)),
            _ => None,
        }
    };
    let candidates: Vec<(usize, std::cmp::Ordering)> = arr
        .iter()
        .enumerate()
        .filter_map(|(i, val)| order(val).map(|o| (i, o)))
        .collect();
    // The values that qualify come first in a sorted range: at most the
    // lookup value ascending, at least it descending
    let qualifies = |o: std::cmp::Ordering| {
        if descending {
            o != std::cmp::Ordering::Less
        } else {
            o != std::cmp::Ordering::Greater
        }
    };
    let (mut lo, mut hi) = (0, candidates.len());
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if qualifies(candidates[mid].1) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo.checked_sub(1).map(|last| candidates[last].0)
}

/// A value as MATCH compares it: a date written as text is a number
enum Kind<'v> {
    Number(f64),
    Text(&'v str),
    Boolean(bool),
    Other,
}

impl Kind<'_> {
    /// How two values compare in a closest match, by Excel's order of types:
    /// numbers, then texts (ignoring case, an empty text below every other),
    /// then FALSE, then TRUE; a value of no kind (a blank) is not comparable
    fn compare(&self, other: &Self) -> Option<Ordering> {
        match (self, other) {
            (Self::Number(a), Self::Number(b)) => a.partial_cmp(b),
            (Self::Boolean(a), Self::Boolean(b)) => Some(a.cmp(b)),
            (Self::Text(a), Self::Text(b)) => Some(a.to_lowercase().cmp(&b.to_lowercase())),
            (Self::Other, _) | (_, Self::Other) => None,
            _ => Some(self.rank().cmp(&other.rank())),
        }
    }

    /// The place of a kind in Excel's order of types
    const fn rank(&self) -> u8 {
        match self {
            Self::Number(_) | Self::Other => 0,
            Self::Text(_) => 1,
            Self::Boolean(_) => 2,
        }
    }
}

impl<'v> Kind<'v> {
    fn of(value: &'v Value) -> Self {
        match value {
            Value::Number(n) => Self::Number(*n),
            Value::Text(t) => excel_date_serial(t).map_or(Self::Text(t), Self::Number),
            Value::Boolean(b) => Self::Boolean(*b),
            _ => Self::Other,
        }
    }
}

/// Evaluate XMATCH function
/// `XMATCH(lookup_value`, `lookup_array`, [`match_mode`], [`search_mode`])
/// `match_mode`: 0 exact (default), -1 exact or the next smaller, 1 exact or
/// the next larger, 2 a wildcard pattern. `search_mode`: 1 first to last
/// (default), -1 last to first, 2 and -2 a binary search of sorted values,
/// which on sorted values finds what a search from the first finds.
pub fn eval_xmatch(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args_range("XMATCH", args, 2, 4)?;

    let lookup_value = evaluate(&args[0], ctx)?;
    let Value::Array(arr) = evaluate(&args[1], ctx)? else {
        return Err(EvalError::refusal("XMATCH requires an array"));
    };
    if arr.is_table() {
        return Err(EvalError::new(format!(
            "#VALUE!: XMATCH: {}",
            not_one_line(&arr)
        )));
    }
    let match_mode = if args.len() > 2 {
        number_or(&args[2], ctx, 0.0)?
    } else {
        0.0
    };
    let search_mode = if args.len() > 3 {
        number_or(&args[3], ctx, 1.0)?
    } else {
        1.0
    };
    each_value(&lookup_value, |value, _| {
        xmatch_index("XMATCH", value, &arr, match_mode, search_mode)?.map_or_else(
            || Err(EvalError::new("#N/A: XMATCH: value not found")),
            |i| Ok(Value::Number(precision::count(i + 1))),
        )
    })
}

/// Whether `val` is what an exact match looks for: with wildcards allowed
/// and a text with `*`, `?` or `~`, a text matching it as a pattern
pub(super) fn exact_match(lookup: &Value, val: &Value, wildcards: bool) -> bool {
    if wildcards {
        if let Value::Text(pattern) = lookup {
            if wildcard::has_wildcards(pattern) {
                // An empty text is text, which `*` matches, as in Excel
                return matches!(val, Value::Text(t) if wildcard::matches(pattern, t));
            }
        }
    }
    found_exactly(lookup, val)
}

/// Whether an exact lookup finds `lookup` in `val`: numbers, and a date and
/// its day number, compared exactly, as Excel's lookups compare them (a
/// calculated value off in its last binary digit is not found), where `=`
/// rounds them to 15 digits (ADR-065); text and the rest as `=` compares them.
fn found_exactly(lookup: &Value, val: &Value) -> bool {
    match (lookup, val) {
        (Value::Number(a), Value::Number(b)) => same(*a, *b),
        (Value::Number(n), Value::Text(t)) | (Value::Text(t), Value::Number(n)) => {
            excel_date_serial(t).is_some_and(|serial| same(serial, *n))
        },
        _ => values_equal(lookup, val),
    }
}

/// The position XMATCH and XLOOKUP find, or None (#N/A)
pub(super) fn xmatch_index(
    name: &str,
    lookup_value: &Value,
    arr: &[Value],
    match_mode: f64,
    search_mode: f64,
) -> Result<Option<usize>, EvalError> {
    // An empty array is what FILTER gives when nothing matches, and Excel
    // gives its error, #CALC!, to whatever reads it (measured, Excel for iOS,
    // 2026-12-12: XMATCH(1, FILTER({1, 2}, {FALSE, FALSE}), -1))
    if arr.is_empty() {
        return Err(EvalError::new(format!(
            "#CALC!: {name}: the lookup array is empty"
        )));
    }
    // Each cut to a whole number, as Excel cuts them
    let Some(match_mode) = match_mode.to_i8().filter(|m| [-1, 0, 1, 2].contains(m)) else {
        return Err(EvalError::new(format!(
            "#VALUE!: {name}: match_mode must be 0, -1, 1 or 2, not {match_mode}"
        )));
    };
    let Some(search_mode) = search_mode.to_i8().filter(|s| [-2, -1, 1, 2].contains(s)) else {
        return Err(EvalError::new(format!(
            "#VALUE!: {name}: search_mode must be 1, -1, 2 or -2, not {search_mode}"
        )));
    };
    // Positions in the order they are searched
    let order: Vec<usize> = if search_mode == -1 {
        (0..arr.len()).rev().collect()
    } else {
        (0..arr.len()).collect()
    };
    let wildcards = match_mode == 2;
    if let Some(&i) = order
        .iter()
        .find(|&&i| exact_match(lookup_value, &arr[i], wildcards))
    {
        return Ok(Some(i));
    }
    if match_mode == -1 || match_mode == 1 {
        // A one-element array is its element
        let single = match lookup_value {
            Value::Array(items) if items.len() == 1 => &items[0],
            other => other,
        };
        let wanted = Kind::of(single);
        if !matches!(wanted, Kind::Other) {
            // The closest value on the chosen side, in Excel's order of
            // types (numbers, a date as its day number, as MATCH takes them;
            // then texts, ignoring case; then FALSE, then TRUE); the first
            // met wins a tie
            let side = if match_mode == -1 {
                Ordering::Less
            } else {
                Ordering::Greater
            };
            let mut best: Option<(usize, Kind)> = None;
            for &i in &order {
                let kind = Kind::of(&arr[i]);
                let on_side = kind.compare(&wanted) == Some(side);
                let closer = best
                    .as_ref()
                    .is_none_or(|(_, b)| kind.compare(b) == Some(side.reverse()));
                if on_side && closer {
                    best = Some((i, kind));
                }
            }
            return Ok(best.map(|(i, _)| i));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {

    /// MATCH of one value, or of an array of one item, gives one number, and
    /// of an array of no items an error (Excel's MATCH of #CALC!); only
    /// several values give an array (ADR-093). TYPE tells them apart: 1 for a
    /// number, 16 for an error, 64 for an array, by Excel's TYPE page
    #[test]
    fn one_lookup_value_gives_one_number_and_none_an_error() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("TYPE(MATCH({2}, {1;2}, 0))", 1.0);
        h::is_exactly("TYPE(MATCH({1;2}, {1;2}, 0))", 64.0);
        let ctx = h::table(&[
            ("v", h::numbers(&[10.0, 20.0])),
            ("f", h::numbers(&[0.0, 0.0])),
        ]);
        h::is_exactly_in("TYPE(MATCH(FILTER(t.v, t.f), t.v, 0))", &ctx, 16.0);
    }

    /// An exact lookup compares the numbers exactly, as `LibreOffice` 26.2 and
    /// Gnumeric 1.12 do, and as a Microsoft Q&A answer reports for Excel
    /// (a calculated value off in its last binary digit is #N/A): it does not
    /// round to 15 digits as = does (ADR-065)
    mod exact_numbers {
        use crate::core::array_calculator::evaluator::tests as h;
        use crate::core::array_calculator::evaluator::EvalContext;

        #[test]
        fn binary_noise_is_not_found() {
            let ctx = EvalContext::new();
            for formula in [
                "MATCH(0.1 + 0.2, {0.3}, 0)",
                "MATCH(1 + 1E-15, {1}, 0)",
                "MATCH(-1E-12, {0}, 0)",
                "XMATCH(0.1 + 0.2, {0.3})",
                "XLOOKUP(0.1 + 0.2, {0.3}, {7})",
                "VLOOKUP(0.1 + 0.2, {0.3}, 1, FALSE)",
                "HLOOKUP(-1E-12, {0}, 1, FALSE)",
            ] {
                h::fails_in(formula, &ctx, "#N/A");
            }
            h::is_exactly("MATCH(0.3, {0.1, 0.3}, 0)", 2.0);
            h::is_exactly("MATCH(-0, {0}, 0)", 1.0);
            h::is_exactly("MATCH(\"2026-01-31\", {46053}, 0)", 1.0);
            h::is_exactly("MATCH(46053, {\"2026-01-31\"}, 0)", 1.0);
            // Text that is no date is never a number
            h::fails_in("MATCH(\"abc\", {1}, 0)", &ctx, "#N/A");
            h::is_exactly("MATCH(1, {\"abc\", 1}, 0)", 2.0);
        }
    }
    use super::*;
    use crate::core::array_calculator::evaluator::tests::eval;
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table, Variable};
    use std::collections::HashMap;

    #[test]
    fn test_match() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();
        table.insert(
            "data".to_string(),
            vec![
                Value::Number(10.0),
                Value::Number(20.0),
                Value::Number(30.0),
            ],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        // Exact match (match_type = 0)
        assert_eq!(
            eval("MATCH(20, t.data, 0)", &ctx).unwrap(),
            Value::Number(2.0)
        );
    }

    #[test]
    fn test_match_exact() {
        let mut model = ParsedModel::new();
        let mut products = Table::new("products".to_string());
        products.add_column(Column::new(
            "product_id".to_string(),
            ColumnValue::Number(vec![101.0, 102.0, 103.0, 104.0]),
        ));
        products.add_column(Column::new(
            "product_name".to_string(),
            ColumnValue::Text(vec![
                "Widget A".to_string(),
                "Widget B".to_string(),
                "Widget C".to_string(),
                "Widget D".to_string(),
            ]),
        ));
        model.add_table(products);
        let mut sales = Table::new("sales".to_string());
        sales.add_column(Column::new(
            "lookup_id".to_string(),
            ColumnValue::Number(vec![102.0, 104.0, 101.0]),
        ));
        sales.add_row_formula(
            "position".to_string(),
            "=MATCH(lookup_id, products.product_id, 0)".to_string(),
        );
        model.add_table(sales);

        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");
        let result_table = result.tables.get("sales").unwrap();

        let position = result_table.columns.get("position").unwrap();
        assert_eq!(position.values, ColumnValue::Number(vec![2.0, 4.0, 1.0]));
    }

    #[test]
    fn test_match_function_basic() {
        let mut model = ParsedModel::new();

        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0, 40.0, 50.0]),
        ));
        model.add_table(table);

        model.add_scalar(
            "pos".to_string(),
            Variable::new(
                "pos".to_string(),
                None,
                Some("=MATCH(30, data.values, 0)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let val = result.scalars.get("pos").unwrap().value.unwrap();
        assert!((val - 3.0).abs() < 0.01);
    }

    #[test]
    fn test_match_text_exact() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "names".to_string(),
            ColumnValue::Text(vec![
                "Apple".to_string(),
                "Banana".to_string(),
                "Cherry".to_string(),
            ]),
        ));
        model.add_table(data);

        model.add_scalar(
            "pos".to_string(),
            Variable::new(
                "pos".to_string(),
                None,
                Some("=MATCH(\"Banana\", data.names, 0)".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let pos = result.scalars.get("pos").unwrap().value.unwrap();
        assert!((pos - 2.0).abs() < 0.01);
    }

    #[test]
    fn test_match_exact_match_found() {
        let mut model = ParsedModel::new();

        let mut lookup_table = Table::new("products".to_string());
        lookup_table.add_column(Column::new(
            "name".to_string(),
            ColumnValue::Text(vec![
                "Apple".to_string(),
                "Banana".to_string(),
                "Cherry".to_string(),
            ]),
        ));
        lookup_table.add_column(Column::new(
            "price".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0]),
        ));
        model.add_table(lookup_table);

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "search".to_string(),
            ColumnValue::Text(vec!["Banana".to_string()]),
        ));
        data.row_formulas.insert(
            "position".to_string(),
            "=MATCH(search, products.name, 0)".to_string(),
        );
        model.add_table(data);

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(result.is_ok());
        let model = result.unwrap();
        let table = model.tables.get("data").unwrap();
        let col = table.columns.get("position").unwrap();
        let vals = col.values.numbers().unwrap();
        let vals = vals.as_ref();
        assert_exact!(vals[0], 2.0);
    }

    #[test]
    fn test_match_exact_match_not_found() {
        let mut model = ParsedModel::new();

        let mut lookup_table = Table::new("products".to_string());
        lookup_table.add_column(Column::new(
            "name".to_string(),
            ColumnValue::Text(vec!["Apple".to_string(), "Banana".to_string()]),
        ));
        model.add_table(lookup_table);

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "search".to_string(),
            ColumnValue::Text(vec!["Orange".to_string()]),
        ));
        data.row_formulas.insert(
            "position".to_string(),
            "=MATCH(search, products.name, 0)".to_string(),
        );
        model.add_table(data);

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(result.is_err());
    }

    #[test]
    fn test_match_less_than_or_equal_ascending() {
        let mut model = ParsedModel::new();

        let mut lookup_table = Table::new("ranges".to_string());
        lookup_table.add_column(Column::new(
            "threshold".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0, 40.0]),
        ));
        model.add_table(lookup_table);

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "value".to_string(),
            ColumnValue::Number(vec![25.0]),
        ));
        data.row_formulas.insert(
            "position".to_string(),
            "=MATCH(value, ranges.threshold, 1)".to_string(),
        );
        model.add_table(data);

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(result.is_ok());
        let model = result.unwrap();
        let table = model.tables.get("data").unwrap();
        let col = table.columns.get("position").unwrap();
        let vals = col.values.numbers().unwrap();
        let vals = vals.as_ref();
        assert_exact!(vals[0], 2.0);
    }

    #[test]
    fn test_match_greater_than_or_equal_descending() {
        let mut model = ParsedModel::new();

        let mut lookup_table = Table::new("ranges".to_string());
        lookup_table.add_column(Column::new(
            "threshold".to_string(),
            ColumnValue::Number(vec![40.0, 30.0, 20.0, 10.0]),
        ));
        model.add_table(lookup_table);

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "value".to_string(),
            ColumnValue::Number(vec![25.0]),
        ));
        data.row_formulas.insert(
            "position".to_string(),
            "=MATCH(value, ranges.threshold, -1)".to_string(),
        );
        model.add_table(data);

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(result.is_ok());
        let model = result.unwrap();
        let table = model.tables.get("data").unwrap();
        let col = table.columns.get("position").unwrap();
        let vals = col.values.numbers().unwrap();
        let vals = vals.as_ref();
        assert_exact!(vals[0], 2.0);
    }

    #[test]
    fn test_match_type_2_counts_as_1() {
        // Excel counts a match type by its sign (checked 2026-11-14)
        let mut model = ParsedModel::new();

        let mut lookup_table = Table::new("ranges".to_string());
        lookup_table.add_column(Column::new(
            "value".to_string(),
            ColumnValue::Number(vec![10.0, 20.0]),
        ));
        model.add_table(lookup_table);

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "search".to_string(),
            ColumnValue::Number(vec![15.0]),
        ));
        data.row_formulas.insert(
            "position".to_string(),
            "=MATCH(search, ranges.value, 2)".to_string(),
        );
        model.add_table(data);

        let result = ArrayCalculator::new(model).calculate_all().unwrap();
        let vals = result.tables["data"].columns["position"]
            .values
            .numbers()
            .unwrap();
        let vals = vals.as_ref();
        // 15 is past 10 and before 20: position 1
        assert_eq!(vals, &vec![1.0]);
    }

    #[test]
    fn test_match_no_value_found_ascending() {
        let mut model = ParsedModel::new();

        let mut lookup_table = Table::new("ranges".to_string());
        lookup_table.add_column(Column::new(
            "threshold".to_string(),
            ColumnValue::Number(vec![100.0, 200.0, 300.0]),
        ));
        model.add_table(lookup_table);

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "value".to_string(),
            ColumnValue::Number(vec![50.0]),
        ));
        data.row_formulas.insert(
            "position".to_string(),
            "=MATCH(value, ranges.threshold, 1)".to_string(),
        );
        model.add_table(data);

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(result.is_err());
    }

    #[test]
    fn test_match_no_value_found_descending() {
        let mut model = ParsedModel::new();

        let mut lookup_table = Table::new("ranges".to_string());
        lookup_table.add_column(Column::new(
            "threshold".to_string(),
            ColumnValue::Number(vec![300.0, 200.0, 100.0]),
        ));
        model.add_table(lookup_table);

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "value".to_string(),
            ColumnValue::Number(vec![500.0]),
        ));
        data.row_formulas.insert(
            "position".to_string(),
            "=MATCH(value, ranges.threshold, -1)".to_string(),
        );
        model.add_table(data);

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        assert!(result.is_err());
    }

    #[test]
    fn test_match_exact_first() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=MATCH(10, data.values, 0)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(1.0));
    }

    #[test]
    fn test_match_exact_last() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=MATCH(30, data.values, 0)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(3.0));
    }

    #[test]
    fn test_match_exact_middle() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=MATCH(20, data.values, 0)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(2.0));
    }

    #[test]
    fn test_match_approx_less() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=MATCH(25, data.values, 1)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(2.0));
    }

    #[test]
    fn test_match_approx_greater() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![30.0, 20.0, 10.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=MATCH(25, data.values, -1)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(1.0));
    }

    /// Tests of the functions added in 10.1: schedules, conveniences, percentiles.
    /// Their expected values were computed outside Forge (R, Python, by hand); the
    /// Gnumeric suite (`statistics_finance_batch.yaml`) checks the same functions
    /// against two spreadsheet engines.
    mod batch_10_1 {
        use crate::core::array_calculator::evaluator::tests as h;

        #[test]
        fn xmatch_exact_nearest_and_from_the_end() {
            let ctx = h::table(&[
                ("ten", h::numbers(&[10.0, 20.0, 30.0, 40.0, 50.0])),
                ("dup", h::numbers(&[5.0, 3.0, 5.0, 3.0, 5.0])),
            ]);
            assert!(h::near(h::number_in("XMATCH(30, t.ten)", &ctx), 3.0));
            // 35 is not there: the next smaller is 30 (position 3), the next larger 40 (position 4)
            assert!(h::near(h::number_in("XMATCH(35, t.ten, -1)", &ctx), 3.0));
            assert!(h::near(h::number_in("XMATCH(35, t.ten, 1)", &ctx), 4.0));
            assert!(h::error_in("XMATCH(35, t.ten)", &ctx).contains("not found"));
            // The first or the last of equal values
            assert!(h::near(h::number_in("XMATCH(5, t.dup)", &ctx), 1.0));
            assert!(h::near(h::number_in("XMATCH(5, t.dup, 0, -1)", &ctx), 5.0));
            // Of equal nearest values, the first met in the direction searched
            assert!(h::near(h::number_in("XMATCH(4, t.dup, -1)", &ctx), 2.0));
            assert!(h::near(h::number_in("XMATCH(4, t.dup, -1, -1)", &ctx), 4.0));
            // What is not supported says so
            // A wildcard match (mode 2) and a binary search of sorted values (2, -2)
            assert!(h::near(h::number_in("XMATCH(30, t.ten, 2)", &ctx), 3.0));
            assert!(h::near(h::number_in("XMATCH(30, t.ten, 0, 2)", &ctx), 3.0));
            assert!(h::error_in("XMATCH(30, t.ten, 3)", &ctx).contains("match_mode"));
            assert!(h::error_in("XMATCH(30, t.ten, 0, 3)", &ctx).contains("search_mode"));
        }
    }

    /// The five answers Excel gave differently from Forge when 40 formulas were
    /// checked in Excel on 2026-11-14
    /// (`validation/gnumeric/tests/edge/edge_excel_checks.yaml`), and what
    /// follows from each rule.
    mod checked_in_excel {
        use crate::core::array_calculator::evaluator::tests as h;

        #[test]
        fn match_counts_a_type_by_its_sign() {
            assert_exact!(h::number("MATCH(3, {1,3,5}, 2)"), 2.0); // Excel
            assert_exact!(h::number("MATCH(3, {5,3,1}, -2)"), 2.0); // Gnumeric
            assert_exact!(h::number("MATCH(3, {1,3,5}, 0.5)"), 2.0); // cut to 0: exact
        }

        #[test]
        fn match_halves_the_range_as_excel_does() {
            // Excel and both engines: 6, where a search from the first finds 1
            assert_exact!(h::number("MATCH(0, {1,3,5,7,9,11}, -1)"), 6.0);
            // The last of repeated values, in all three
            assert_exact!(h::number("MATCH(3, {1,3,3,5}, 1)"), 3.0);
            assert_exact!(h::number("MATCH(2, {1,2,2,2,3}, 1)"), 4.0);
            // Sorted values give what they gave
            assert_exact!(h::number("MATCH(6, {1,3,5,7,9,11}, 1)"), 3.0);
            assert_exact!(h::number("MATCH(6, {11,9,7,5,3,1}, -1)"), 3.0);
            assert_exact!(h::number("MATCH(\"b\", {\"a\",\"B\",\"c\"}, 1)"), 2.0);
            h::fails("MATCH(0, {1,3,5}, 1)");
            h::fails("MATCH(12, {11,9,7}, -1)");
            // A text among numbers is passed over (as Gnumeric does)
            assert_exact!(h::number("MATCH(4, {1,\"x\",3,5}, 1)"), 3.0);
            // A date is its day number
            assert_exact!(
                h::number(
                    "MATCH(DATE(2024,3,1), {\"2024-01-01\",\"2024-02-01\",\"2024-04-01\"}, 1)"
                ),
                2.0
            );
        }
    }

    /// The modes are cut to whole numbers, as Excel cuts them
    #[test]
    fn the_modes_are_whole_numbers() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[("v", h::numbers(&[10.0, 20.0, 30.0, 20.0]))]);
        h::is_exactly_in("XMATCH(20, t.v, 0.9)", &ctx, 2.0);
        h::is_exactly_in("XMATCH(20, t.v, 0, -1.5)", &ctx, 4.0);
        h::is_exactly_in("XMATCH(25, t.v, 1.5)", &ctx, 3.0);
        assert!(h::error_in("XMATCH(20, t.v, 1E+20)", &ctx).contains("match_mode"));
        assert!(h::error_in("XMATCH(20, t.v, 0, 1E+20)", &ctx).contains("search_mode"));
        assert!(h::error_in("XMATCH(20, t.v, 0, 0.5)", &ctx).contains("not 0.5"));
    }

    /// An error in any argument is passed on; what is looked in must be an
    /// array
    #[test]
    fn each_argument_is_checked() {
        use crate::core::array_calculator::evaluator::tests::{each_argument, fails_with};
        each_argument("MATCH", &[("3", None), ("{1, 3, 5}", None), ("0", None)]);
        each_argument(
            "XMATCH",
            &[("3", None), ("{1, 3, 5}", None), ("0", None), ("1", None)],
        );
        fails_with("MATCH(1, 5)", "MATCH requires an array");
        fails_with("XMATCH(1, 5)", "XMATCH requires an array");
    }

    /// MATCH's type is 1 when it is not given; TRUE and FALSE are matched
    /// among themselves, and an empty cell takes no part
    #[test]
    fn match_types_and_kinds() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("MATCH(3, {1, 3, 5})", 2.0);
        h::is_exactly("MATCH(4, {1, 3, 5})", 2.0);
        h::is_exactly("MATCH(TRUE, {FALSE, TRUE}, 1)", 2.0);
        let ctx = h::table(&[(
            "x",
            vec![Value::Number(10.0), Value::Null, Value::Number(30.0)],
        )]);
        h::is_exactly_in("MATCH(30, t.x, 1)", &ctx, 3.0);
    }

    /// XMATCH's next larger number passes over what is not a number
    #[test]
    fn xmatch_next_larger_passes_over_text() {
        use crate::core::array_calculator::evaluator::tests::is_exactly;
        is_exactly("XMATCH(4, {1, \"a\", 5}, 1)", 3.0);
    }

    /// The next larger or smaller value skips the values of another kind
    #[test]
    fn a_closest_match_skips_text() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("XMATCH(5, {\"a\", 3, 7}, 1)", 3.0);
        h::is_exactly("XMATCH(5, {\"a\", 3, 7}, -1)", 2.0);
        // A text has a closest text, ignoring case (Excel, LibreOffice 26):
        // the next larger after "b" is "c"
        h::is_exactly("XMATCH(\"b\", {\"a\", \"c\"}, 1)", 2.0);
        h::is_exactly("XMATCH(\"b\", {\"a\", \"c\"}, -1)", 1.0);
    }

    /// A logical is no number for the next smaller or larger: Excel (iOS,
    /// measured 2026-12-09) gives XMATCH(1.5, {TRUE, 0.5}, -1) 2 and
    /// XLOOKUP(1.5, {TRUE, 0.5}, {10, 20}, -9, -1) 20; the same for FALSE
    /// as 0 on the larger side, and for a logical lookup value
    #[test]
    fn a_logical_is_not_a_number_for_the_closest() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("XMATCH(1.5, {TRUE, 0.5}, -1)", 2.0);
        h::is_exactly("XLOOKUP(1.5, {TRUE, 0.5}, {10, 20}, -9, -1)", 20.0);
        h::is_exactly("XMATCH(0.2, {FALSE, 0.5}, 1)", 2.0);
        h::is_exactly("XMATCH(1, {TRUE, 0.5}, -1)", 2.0);
        h::is_exactly("XMATCH(0, {FALSE, 0.5}, 1)", 2.0);
        h::fails_with("XMATCH(TRUE, {0.5, 3}, 1)", "#N/A: XMATCH: value not found");
    }

    /// The first of two equally close numbers in the search order wins
    /// (Excel's XMATCH page: the search starts at the first item, or the
    /// last with -1, and the first found is returned)
    #[test]
    fn a_tie_for_the_closest_goes_to_the_first_searched() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("XMATCH(2, {3, 3}, 1)", 1.0);
        h::is_exactly("XMATCH(2, {3, 3}, 1, -1)", 2.0);
        h::is_exactly("XMATCH(4, {3, 3}, -1)", 1.0);
        h::is_exactly("XMATCH(4, {3, 3}, -1, -1)", 2.0);
    }

    /// Search mode -2, a binary search of values sorted descending (Excel's
    /// XMATCH page): 3 is third in {5, 4, 3, 2, 1}
    #[test]
    fn search_mode_minus_two_is_accepted() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("XMATCH(3, {5, 4, 3, 2, 1}, 0, -2)", 3.0);
    }

    /// An empty text takes no part in a text MATCH of type 1
    /// (`LibreOffice` 24.2 recalculating forge export)
    #[test]
    fn match_passes_over_empty_text() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("MATCH(\"b\", {\"a\", \"\", \"c\"}, 1)", 1.0);
        h::is_exactly("MATCH(\"d\", {\"a\", \"\", \"c\"}, 1)", 3.0);
    }

    /// A number finds a date text only by its exact day number, not rounded
    /// to 15 digits (Gnumeric 1.12; 2023-03-15 is 45000)
    #[test]
    fn a_number_finds_a_date_text_exactly() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("MATCH(45000, {\"2023-03-15\", \"2023-03-16\"}, 0)", 1.0);
        h::fails_with(
            "MATCH(45000 + 1E-11, {\"2023-03-15\", \"2023-03-16\"}, 0)",
            "#N/A",
        );
    }

    /// Blind cases, written by a fresh agent from Excel's documentation of
    /// XMATCH and XLOOKUP alone (docs/SESSIONS.md, Pull requests); each
    /// figure is the agent's derivation from the documented rules (numbers
    /// compared as numbers, the first found in the search order wins a tie,
    /// an exact match beats the closest, a match is of the lookup value's
    /// kind), not Forge's answer
    #[test]
    fn blind_cases_of_the_closest_match() {
        use crate::core::array_calculator::evaluator::tests as h;
        for (formula, expected) in [
            ("XMATCH(5, {5}, -1)", 1.0),
            ("XMATCH(5, {6}, 1)", 1.0),
            ("XMATCH(0, {-2, -1, 1, 2}, -1)", 2.0),
            ("XMATCH(0, {-2, -1, 1, 2}, 1)", 3.0),
            ("XMATCH(-0.5, {-2, -1, 1}, 1)", 3.0),
            ("XMATCH(-0.5, {-2, -1, 1}, -1)", 2.0),
            ("XMATCH(4, {3, 4, 5}, -1)", 2.0),
            ("XMATCH(5, {3, 4, 6, 4, 6}, -1, 1)", 2.0),
            ("XMATCH(5, {3, 4, 6, 4, 6}, -1, -1)", 4.0),
            ("XMATCH(5, {3, 4, 6, 4, 6}, 1, 1)", 3.0),
            ("XMATCH(5, {3, 4, 6, 4, 6}, 1, -1)", 5.0),
            ("XMATCH(9.99999999999999E+307, {1, 2, 3}, -1)", 3.0),
            ("XMATCH(-9.99999999999999E+307, {1, 2, 3}, 1)", 1.0),
            ("XMATCH(5, {1, \"a\", TRUE, 7}, 1)", 4.0),
            ("XMATCH(5, {1, \"a\", TRUE, 0.5}, -1)", 1.0),
            ("XMATCH(TRUE, {1, TRUE, 0}, 0)", 2.0),
            ("XMATCH(TRUE, {1, 0, FALSE}, -1)", 3.0),
            ("XMATCH(\"\", {\"a\", \"\", 1}, 0)", 2.0),
            ("XMATCH(10, {10, \"10\"}, 0)", 1.0),
            ("XMATCH(\"10\", {10, \"10\"}, 0)", 2.0),
            ("XMATCH(4, {1, 3, 5, 7}, -1, 2)", 2.0),
            ("XMATCH(4, {1, 3, 5, 7}, 1, 2)", 3.0),
            ("XMATCH(4, {7, 5, 3, 1}, -1, -2)", 3.0),
            ("XMATCH(4, {7, 5, 3, 1}, 1, -2)", 2.0),
        ] {
            h::is_exactly(formula, expected);
        }
        for formula in [
            "XMATCH(5, {6}, -1)",
            "XMATCH(-9.99999999999999E+307, {1, 2, 3}, -1)",
            "XMATCH(TRUE, {1, \"a\", FALSE}, 1)",
        ] {
            h::fails_in(formula, &EvalContext::new(), "#N/A");
        }
        for (formula, expected) in [
            (
                "XLOOKUP(10, {1, 2, 3}, {\"a\", \"b\", \"c\"}, \"none\", 1)",
                "none",
            ),
            (
                "XLOOKUP(2.5, {1, 2, 3}, {\"a\", \"b\", \"c\"}, \"none\", -1)",
                "b",
            ),
        ] {
            assert_eq!(
                eval(formula, &EvalContext::new()).unwrap(),
                Value::Text(expected.to_string()),
                "{formula}"
            );
        }
        // XLOOKUP's if_not_found is the number 0, not an empty value
        h::is_exactly("XLOOKUP(0, {1, 2, 3}, {\"a\", \"b\", \"c\"}, 0, -1)", 0.0);
    }

    /// The blind cases a fresh agent marked UNCERTAIN, each with the figure
    /// it wrote, kept as written until the maintainer's Excel answers (its
    /// question: does a closest match consider only items of the lookup
    /// value's kind, and does a blank cell count as 0?). 19 and 23 are #N/A
    /// if only items of that kind take part (2 under Excel's full order of
    /// types); 33 is #N/A if a blank is skipped (2 if it counts as 0); 42, an
    /// empty array from FILTER, is #CALC! (Excel for iOS, 2026-12-12: answered, and Forge gives #N/A, a wrong answer held by E-EXCEL-ERRORS-FILTER-SORT-TYPES)
    #[test]
    fn closest_match_takes_every_type_in_excels_order() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = EvalContext::new();
        // Excel for iPhone, 2026-12-13 (excel_asked.py rows 56 and 57): a
        // closest match takes every item in Excel's order of types
        h::is_exactly("XMATCH(10, {1, \"z\", TRUE}, 1)", 2.0);
        h::is_exactly("XMATCH(FALSE, {1, \"a\", TRUE}, -1)", 2.0);
        h::is_exactly("XLOOKUP(10, {1, \"z\", TRUE}, {7, 8, 9}, 0, 1)", 8.0);
        h::is_exactly("XLOOKUP(FALSE, {1, \"a\", TRUE}, {7, 8, 9}, 0, -1)", 8.0);
        let blanks = h::table(&[(
            "v",
            vec![
                Value::Number(1.0),
                Value::Null,
                Value::Number(3.0),
                Value::Null,
            ],
        )]);
        h::fails_in("XMATCH(0.5, t.v, -1)", &blanks, "#N/A");
        h::fails_in(
            "XMATCH(1, FILTER({1, 2}, {FALSE, FALSE}), -1)",
            &ctx,
            "#CALC!",
        );
    }

    /// Blind case 32: a blank cell in the range, with a lookup value between
    /// the numbers (A1 = 1, A2 blank, A3 = 3, A4 blank): 1 whether a blank
    /// is skipped or counts as 0
    #[test]
    fn an_empty_value_has_no_closest_match() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[("b", vec![Value::Number(5.0), Value::Null])]);
        h::fails_in("XMATCH(INDEX(t.b, 2), {1,2}, -1)", &ctx, "#N/A");
    }

    #[test]
    fn blind_case_of_a_range_with_blanks() {
        use crate::core::array_calculator::evaluator::tests as h;
        let blanks = h::table(&[(
            "v",
            vec![
                Value::Number(1.0),
                Value::Null,
                Value::Number(3.0),
                Value::Null,
            ],
        )]);
        h::is_exactly_in("XMATCH(2, t.v, -1)", &blanks, 1.0);
    }

    /// Blind cases of the next smaller or larger text, from the same agent
    /// (E-XLOOKUP-TEXT-APPROXIMATE builds what they ask: text compared
    /// ignoring case, an empty text below every other)
    #[test]
    fn blind_cases_of_the_closest_text() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("XMATCH(\"bb\", {\"a\", \"c\", \"b\"}, -1)", 3.0);
        h::is_exactly("XMATCH(\"b\", {\"a\", \"c\", \"B\"}, 1)", 3.0);
        h::is_exactly("XMATCH(\"b\", {\"\", \"a\", 1}, -1)", 2.0);
        h::is_exactly("XMATCH(\"0\", {5, \"\"}, -1)", 2.0);
    }

    /// A one-element array is its element for the closest match, as it is in
    /// Excel (XMATCH({2}, {1, 3}, 1) is {2}: 3 is the next larger, second),
    /// of its own kind (a logical in one is still no number); two values are
    /// each looked up, 1 + 3 (E-LOOKUP-OF-SEVERAL-VALUES: it was #N/A)
    #[test]
    fn an_array_as_the_lookup_value_of_the_closest_match() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("XMATCH({2}, {1, 3}, 1)", 2.0);
        h::is_exactly("XMATCH({\"b\"}, {\"a\", \"c\"}, 1)", 2.0);
        for formula in ["XMATCH({TRUE}, {0.5, 3}, 1)", "XMATCH({\"5\"}, {3, 7}, 1)"] {
            h::fails_in(formula, &EvalContext::new(), "#N/A");
        }
        h::is_exactly("SUM(XMATCH({1, 2.5}, {1, 2, 3}, 1))", 4.0);
    }

    /// XLOOKUP and XMATCH find the next smaller or larger text, ignoring
    /// case: with ant, bee, cat, dog, eel, "cow" is next larger dog (4) and
    /// next smaller cat (3), as in Excel and `LibreOffice` (the figures of
    /// E-XLOOKUP-TEXT-APPROXIMATE)
    #[test]
    fn the_next_text_of_xlookup_and_xmatch() {
        use crate::core::array_calculator::evaluator::tests as h;
        let names = "{\"ant\", \"bee\", \"cat\", \"dog\", \"eel\"}";
        let values = "{1, 2, 3, 4, 5}";
        for (lookup, mode, search, expected) in [
            ("cow", -1, 1, 3.0),
            ("cow", 1, 1, 4.0),
            ("COW", -1, 1, 3.0),
            ("COW", 1, -1, 4.0),
            ("cow", -1, 2, 3.0),
            ("cow", 1, 2, 4.0),
            ("zzz", 1, 1, -99.0),
            ("aaa", -1, 1, -99.0),
        ] {
            h::is_exactly(
                &format!("XLOOKUP(\"{lookup}\", {names}, {values}, -99, {mode}, {search})"),
                expected,
            );
        }
        h::is_exactly(&format!("XMATCH(\"cow\", {names}, -1)"), 3.0);
    }

    /// An empty lookup array (FILTER with no match) is #CALC!, as Excel gives
    /// it to XMATCH (measured 2026-12-12), whatever the other arguments say
    #[test]
    fn an_empty_lookup_array_is_calc_error() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = EvalContext::new();
        for formula in [
            "XMATCH(1, FILTER({1, 2}, {FALSE, FALSE}), -1)",
            "XMATCH(1, FILTER({1, 2}, {FALSE, FALSE}))",
            "XLOOKUP(1, FILTER({1, 2}, {FALSE, FALSE}), FILTER({3, 4}, {FALSE, FALSE}), 7)",
        ] {
            h::fails_in(formula, &ctx, "#CALC!");
        }
    }

    /// Blind cases (ADR-090) of the closest match across types, by a fresh
    /// agent from Excel's order of types alone; each figure is its hand
    /// derivation or the maintainer's Excel (`excel_asked.py` rows 56, 57)
    #[test]
    fn blind_cases_of_the_closest_match_across_types() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = EvalContext::new();
        for (formula, position) in [
            ("XMATCH(10,{1,\"z\",TRUE},-1)", 1.0),
            ("XMATCH(10,{TRUE,\"z\",1},1)", 2.0),
            ("XMATCH(0,{\"a\",FALSE,TRUE},1)", 1.0),
            ("XMATCH(\"m\",{1,5,\"a\",\"z\",TRUE},-1)", 3.0),
            ("XMATCH(\"m\",{1,5,\"a\",\"z\",TRUE},1)", 4.0),
            ("XMATCH(\"M\",{\"a\",\"m\",\"z\"},-1)", 2.0),
            ("XMATCH(\"B\",{\"a\",\"c\"},1)", 2.0),
            ("XMATCH(\"b\",{\"A\",\"C\"},-1)", 1.0),
            ("XMATCH(FALSE,{0,\"FALSE\",TRUE},-1)", 2.0),
            ("XMATCH(FALSE,{0,\"FALSE\",TRUE},1)", 3.0),
            ("XMATCH(TRUE,{1,\"TRUE\",FALSE},-1)", 3.0),
            ("XMATCH(1,{TRUE,\"1\",0},-1)", 3.0),
            ("XMATCH(1,{TRUE,\"1\",0},1)", 2.0),
            ("XMATCH(-5,{-10,-3,0},-1)", 1.0),
            ("XMATCH(-5,{-10,-3,0},1)", 2.0),
            ("XMATCH(5,{5},1)", 1.0),
            ("XMATCH(4,{3,7,3},-1)", 1.0),
            ("XMATCH(4,{3,7,3},-1,-1)", 3.0),
            ("XMATCH(9.99999999999999E+307,{1,\"a\"},1)", 2.0),
            ("XLOOKUP(10,{1,\"z\",TRUE},{5,6,7},0,1)", 6.0),
            ("XLOOKUP(10,{1,\"z\",TRUE},{5,6,7},0,-1)", 5.0),
            ("XLOOKUP(FALSE,{1,\"x\",TRUE},{10,20,30},0,-1)", 20.0),
        ] {
            h::is_exactly(formula, position);
        }
        for formula in [
            "XMATCH(0,{\"a\",FALSE,TRUE},-1)",
            "XMATCH(TRUE,{1,\"TRUE\",FALSE},1)",
            "XMATCH(1,{TRUE,\"1\",0},0)",
            "XMATCH(6,{5},1)",
        ] {
            h::fails_in(formula, &ctx, "#N/A");
        }
        let blanks = h::table(&[(
            "v",
            vec![Value::Number(1.0), Value::Null, Value::Number(5.0)],
        )]);
        h::is_exactly_in("XMATCH(2, t.v, 1)", &blanks, 3.0);
        h::fails_in("XMATCH(0, t.v, -1)", &blanks, "#N/A");
        // A blank is no number, text or logical value, so it is below no text
        // and above no logical value: nothing is smaller than "a" or TRUE here
        let text_and_blank = h::table(&[("v", vec![Value::Null, Value::Text("b".into())])]);
        h::fails_in("XMATCH(\"a\", t.v, -1)", &text_and_blank, "#N/A");
        let only_blank = h::table(&[("v", vec![Value::Null])]);
        h::fails_in("XMATCH(TRUE, t.v, -1)", &only_blank, "#N/A");
    }
}
