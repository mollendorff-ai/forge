//! FILTER array function

use crate::core::array_calculator::evaluator::{
    evaluate, require_args_range, EvalContext, EvalError, Expr, Grid, Value,
};

/// Evaluate FILTER function - the rows of an array that `include` keeps, as
/// Excel's FILTER does: `include` is a column of the array's rows, or a row
/// of its columns, which keeps columns (E-ROW-AND-COLUMN-SHAPE). Any other
/// `include` is #VALUE!, as in Excel. When no row or column passes, the
/// answer is `if_empty`, the third argument, as it is given
/// (F-FILTER-SORT-UNIQUE-ARGUMENTS). It is worked out whether it is used or
/// not, so an error in it is FILTER's error, as in `LibreOffice` 26.2.
pub fn eval_filter(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args_range("FILTER", args, 2, 3)?;
    let data = evaluate(&args[0], ctx)?.into_grid();
    let include = evaluate(&args[1], ctx)?.into_grid();
    let if_empty = args.get(2).map(|arg| evaluate(arg, ctx)).transpose()?;
    let kept = filtered(&data, &include)?;
    match (kept.is_empty(), if_empty) {
        (true, Some(if_empty)) => Ok(if_empty),
        _ => Ok(Value::Array(kept)),
    }
}

/// The rows (or columns) of `data` that `include` keeps
fn filtered(data: &Grid, include: &Grid) -> Result<Grid, EvalError> {
    if include.iter().any(|c| matches!(c, Value::Text(_))) {
        return Err(EvalError::new(
            "#VALUE!: FILTER: include must be logical values or numbers, not text".to_string(),
        ));
    }
    let columns = data.columns();
    if include.columns() == 1 && include.rows() == data.rows() {
        let kept: Vec<Value> = data
            .chunks(columns)
            .zip(include.iter())
            .filter(|(_, keep)| keep.is_truthy())
            .flat_map(|(row, _)| row.iter().cloned())
            .collect();
        return Ok(Grid::new(kept, columns));
    }
    if include.rows() == 1 && include.columns() == columns {
        let kept: Vec<Value> = data
            .iter()
            .zip(include.iter().cycle())
            .filter(|(_, keep)| keep.is_truthy())
            .map(|(item, _)| item.clone())
            .collect();
        let width = include.iter().filter(|keep| keep.is_truthy()).count();
        return Ok(Grid::new(kept, width));
    }
    Err(EvalError::new(format!(
        "#VALUE!: FILTER: include has {} rows by {} columns, and must be a column of \
         the array's {} rows or a row of its {columns} columns",
        include.rows(),
        include.columns(),
        data.rows()
    )))
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::eval;
    use crate::core::array_calculator::evaluator::{EvalContext, Value};
    use std::collections::HashMap;

    // E-ROW-AND-COLUMN-SHAPE: an include as wide as the array picks its
    // columns (Excel's FILTER page: include's height or width is the
    // array's), so FILTER({1,2,3,4}, {1,0,1,0}) is the row 1, 3: by hand,
    // COLUMNS 2, ROWS 1 and SUM 4 (Forge gave COLUMNS 1).
    #[test]
    fn filter_of_a_row_by_a_row_keeps_columns() {
        use super::super::super::tests::is_exactly;
        is_exactly("COLUMNS(FILTER({1,2,3,4}, {1,0,1,0}))", 2.0);
        is_exactly("ROWS(FILTER({1,2,3,4}, {1,0,1,0}))", 1.0);
        is_exactly("SUM(FILTER({1,2,3,4}, {1,0,1,0}))", 4.0);
        // A column include of other rows than the array's is #VALUE! (Excel's
        // FILTER page: include's height is the array's); Forge kept the
        // rows the two had in common
        super::super::super::tests::fails_with("SUM(FILTER({1;2;3}, {1;0}))", "#VALUE!");
        super::super::super::tests::fails_with("SUM(FILTER({1,2,3}, {1,0}))", "#VALUE!");
    }

    // FILTER's include is logical values or numbers: text there is #VALUE!
    // (E-FILTER-SORT-BAD-ARGUMENTS; Excel and LibreOffice 26, by the audit
    // lane's arrayf.py cases f_include_text and f_include_all_text)
    #[test]
    fn filter_refuses_text_in_include() {
        use super::super::super::tests::fails_with;
        fails_with("SUM(FILTER({1;2}, {\"a\";1}))", "#VALUE!");
        fails_with("SUM(FILTER({1;2}, {\"a\";\"b\"}))", "#VALUE!");
    }

    // F-FILTER-SORT-UNIQUE-ARGUMENTS: FILTER takes if_empty, its third
    // argument, as forge functions lists it. SUM(FILTER(d.a, d.a > 9, 0))
    // for a 1 to 4 is 0 in Excel (the item; by hand, nothing passes, so the
    // 0 alone), where Forge said "FILTER requires 2 argument(s), got 3". The
    // maintainer's Excel (iOS, 2026-12-09; validation/sweep/excel_asked.py
    // rows 22 and 23): FILTER({3;1;2;3;4;-1;2;0.5}, ... > 100, "none") is the
    // one text none, ROWS 1.
    #[test]
    fn filter_takes_if_empty() {
        use super::super::super::tests::{is_exactly_in, numbers, table, text_in};
        let d = table(&[("a", numbers(&[1.0, 2.0, 3.0, 4.0]))]);
        is_exactly_in("SUM(FILTER(t.a, t.a > 9, 0))", &d, 0.0);
        // Rows that pass are the answer, and if_empty is not part of it
        is_exactly_in("SUM(FILTER(t.a, t.a > 2, 100))", &d, 7.0);
        let v = "{3;1;2;3;4;-1;2;0.5}";
        let ctx = EvalContext::new();
        assert_eq!(
            text_in(&format!("FILTER({v}, {v} > 100, \"none\")"), &ctx),
            "none"
        );
        is_exactly_in(
            &format!("ROWS(FILTER({v}, {v} > 100, \"none\"))"),
            &ctx,
            1.0,
        );
    }

    // if_empty as LibreOffice 26.2 gives it (a workbook written with
    // openpyxl, as validation/sweep/arrayf.py does, 2026-12-16): an array
    // comes back as it is (ROWS 3, SUM 24); an error in it is FILTER's
    // error, even when rows pass, and even when include is of the wrong
    // shape or holds text (#DIV/0! for FILTER({1;2;3}, {1;0}, 1/0) and
    // FILTER({1;2}, {"a";"b"}, 1/0)); with an if_empty that is no error, an
    // include of the wrong shape is #VALUE!.
    #[test]
    fn if_empty_is_the_answer_as_it_is_given() {
        use super::super::super::tests::{fails_with, is_exactly};
        is_exactly("ROWS(FILTER({1;2;3;4}, {1;2;3;4} > 9, {7;8;9}))", 3.0);
        is_exactly("SUM(FILTER({1;2;3;4}, {1;2;3;4} > 9, {7;8;9}))", 24.0);
        fails_with(
            "SUM(FILTER({1;2;3;4}, {1;2;3;4} > 9, 1/0))",
            "Division by zero",
        );
        fails_with(
            "SUM(FILTER({1;2;3;4}, {1;2;3;4} > 2, 1/0))",
            "Division by zero",
        );
        fails_with("SUM(FILTER({1;2;3}, {1;0}, 0))", "#VALUE!");
        fails_with("SUM(FILTER({1;2;3}, {1;0}, 1/0))", "Division by zero");
        fails_with("SUM(FILTER({1;2}, {\"a\";\"b\"}, 1/0))", "Division by zero");
        is_exactly("IF(FILTER({1;2}, {0;0}, TRUE) = TRUE, 1, 0)", 1.0);
    }

    // Blind cases of a fresh agent (ADR-090), figures from Excel's rules or by
    // hand as it wrote them.
    #[test]
    fn filter_blind_cases() {
        use super::super::super::tests::{fails_with, is_exactly};
        fails_with("FILTER({1;2;3}, {\"a\";\"b\";\"c\"})", "#VALUE!");
        // one text in the include is #VALUE!
        fails_with("FILTER({1;2;3}, {1;\"x\";0})", "#VALUE!");
        // numbers act as logical values: 0 is false, any other true
        is_exactly("SUM(FILTER({1;2;3}, {0;2;-1}))", 5.0);
        is_exactly("SUM(FILTER({10;20;30}, {TRUE;FALSE;TRUE}))", 40.0);
    }

    #[test]
    fn test_filter() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();

        // Create data array: [10, 20, 30, 40, 50]
        table.insert(
            "values".to_string(),
            vec![
                Value::Number(10.0),
                Value::Number(20.0),
                Value::Number(30.0),
                Value::Number(40.0),
                Value::Number(50.0),
            ],
        );

        // Create filter array: [true, false, true, false, true]
        table.insert(
            "include".to_string(),
            vec![
                Value::Boolean(true),
                Value::Boolean(false),
                Value::Boolean(true),
                Value::Boolean(false),
                Value::Boolean(true),
            ],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        // FILTER should return [10, 30, 50]
        let result = eval("FILTER(t.values, t.include)", &ctx).unwrap();
        assert_eq!(
            result,
            Value::Array(
                vec![
                    Value::Number(10.0),
                    Value::Number(30.0),
                    Value::Number(50.0)
                ]
                .into()
            )
        );
    }

    #[test]
    fn test_filter_all_false() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();

        table.insert(
            "values".to_string(),
            vec![Value::Number(10.0), Value::Number(20.0)],
        );
        table.insert(
            "include".to_string(),
            vec![Value::Boolean(false), Value::Boolean(false)],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        // FILTER should return empty array
        let result = eval("FILTER(t.values, t.include)", &ctx).unwrap();
        assert_eq!(result, Value::Array(vec![].into()));
    }

    #[test]
    fn test_filter_all_true() {
        let mut ctx = EvalContext::new();
        let mut table = HashMap::new();

        table.insert(
            "values".to_string(),
            vec![
                Value::Number(100.0),
                Value::Number(200.0),
                Value::Number(300.0),
            ],
        );
        table.insert(
            "include".to_string(),
            vec![
                Value::Boolean(true),
                Value::Boolean(true),
                Value::Boolean(true),
            ],
        );
        ctx.tables.insert(
            "t".to_string(),
            table.into_iter().map(|(k, v)| (k, v.into())).collect(),
        );

        // FILTER should return all values
        let result = eval("FILTER(t.values, t.include)", &ctx).unwrap();
        assert_eq!(
            result,
            Value::Array(
                vec![
                    Value::Number(100.0),
                    Value::Number(200.0),
                    Value::Number(300.0)
                ]
                .into()
            )
        );
    }
}

#[cfg(test)]
mod argument_tests {
    use super::super::super::tests::{each_argument, fails_with};

    #[test]
    fn an_error_in_any_argument_is_the_filters_error() {
        each_argument("FILTER", &[("1", None), ("TRUE", None), ("0", None)]);
        // An error the criteria give when they are evaluated, not only a
        // name checked before
        fails_with("FILTER(1, 1/0)", "Division by zero");
    }
}

#[cfg(test)]
mod integration_tests {
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table, Variable};

    #[test]
    fn test_filter_function_rowwise() {
        let mut model = ParsedModel::new();

        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "value".to_string(),
            ColumnValue::Number(vec![10.0, 25.0, 5.0, 30.0]),
        ));
        data.add_column(Column::new(
            "include".to_string(),
            ColumnValue::Boolean(vec![true, true, false, true]),
        ));
        model.add_table(data);

        model.add_scalar(
            "filtered_sum".to_string(),
            Variable::new(
                "filtered_sum".to_string(),
                None,
                Some("=SUM(FILTER(data.value, data.include))".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let filtered_sum = result.scalars.get("filtered_sum").unwrap().value.unwrap();
        assert_exact!(filtered_sum, 65.0, "SUM(FILTER(...)) should return 65.0");
    }
}

#[cfg(test)]
mod command_tests {
    /// F-FILTER-SORT-UNIQUE-ARGUMENTS end to end: forge calculate, run in
    /// process, on a model with the item's two formulas. Excel's figures are
    /// the item's (0 and 4); forge export writes FILTER and SORT as values
    /// until F-EXPORT-ARRAY-FUNCTIONS, so no Gnumeric spec can hold them yet.
    #[test]
    fn forge_calculate_takes_if_empty_and_order() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("listed.yaml");
        std::fs::write(
            &path,
            "_forge_version: \"5.3.0\"\nd:\n  a: [1, 2, 3, 4]\nx:\n  \
             none: {formula: \"=SUM(FILTER(d.a, d.a > 9, 0))\"}\n  \
             top: {formula: \"=INDEX(SORT(d.a, 1, -1), 1)\"}\n",
        )
        .unwrap();
        let done = crate::cli::calculate_core(&path, true, None).unwrap();
        assert_eq!(done.scalars["x.none"], Some(0.0));
        assert_eq!(done.scalars["x.top"], Some(4.0));
    }
}

#[cfg(test)]
mod edge_case_tests {
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table, Variable};

    #[test]
    fn test_filter_greater() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0, 4.0, 5.0]),
        ));
        table.add_column(Column::new(
            "include".to_string(),
            ColumnValue::Number(vec![0.0, 0.0, 0.0, 1.0, 1.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=SUM(FILTER(data.values, data.include))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(9.0));
    }

    #[test]
    fn test_filter_function() {
        let mut model = ParsedModel::new();
        let mut data = Table::new("data".to_string());
        data.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0, 4.0, 5.0]),
        ));
        data.add_column(Column::new(
            "flags".to_string(),
            ColumnValue::Boolean(vec![true, false, true, false, true]),
        ));
        model.add_table(data);
        model.add_scalar(
            "sum".to_string(),
            Variable::new(
                "sum".to_string(),
                None,
                Some("=SUM(FILTER(data.values, data.flags))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");

        let sum_result = result.scalars.get("sum").unwrap().value.unwrap();
        assert_exact!(sum_result, 9.0);
    }

    #[test]
    fn test_filter_less() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0, 4.0, 5.0]),
        ));
        table.add_column(Column::new(
            "include".to_string(),
            ColumnValue::Number(vec![1.0, 1.0, 0.0, 0.0, 0.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=SUM(FILTER(data.values, data.include))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(3.0));
    }

    #[test]
    fn test_filter_count() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![1.0, 2.0, 3.0, 4.0, 5.0]),
        ));
        table.add_column(Column::new(
            "include".to_string(),
            ColumnValue::Number(vec![0.0, 0.0, 1.0, 1.0, 1.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=COUNT(FILTER(data.values, data.include))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(3.0));
    }

    #[test]
    fn test_filter_first_only() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());
        table.add_column(Column::new(
            "values".to_string(),
            ColumnValue::Number(vec![10.0, 20.0, 30.0]),
        ));
        table.add_column(Column::new(
            "include".to_string(),
            ColumnValue::Number(vec![1.0, 0.0, 0.0]),
        ));
        model.add_table(table);
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=SUM(FILTER(data.values, data.include))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        assert_eq!(result.scalars.get("result").unwrap().value, Some(10.0));
    }
}

#[cfg(test)]
mod blind_cases_of_the_listed_arguments {
    //! F-FILTER-SORT-UNIQUE-ARGUMENTS: blind cases of a fresh agent (Sonnet
    //! 5.5, 2026-12-16, ADR-090), written from the roadmap item and the
    //! listing of forge functions alone, as it wrote them: each with its
    //! source. t.a is 3, 1, 2, 3, 4, -1, 2, 0.5.

    use super::super::super::tests::{eval, numbers, table};
    use crate::core::array_calculator::evaluator::Value;

    enum Want {
        Number(f64),
        Text(&'static str),
        Logical(bool),
        Error(&'static str),
    }

    /// Whether Forge's answer is the one the case wants
    fn agrees(
        got: &Result<Value, crate::core::array_calculator::evaluator::EvalError>,
        want: &Want,
    ) -> bool {
        match (got, want) {
            (Ok(Value::Number(n)), Want::Number(w)) => n.to_bits() == w.to_bits(),
            (Ok(Value::Text(t)), Want::Text(w)) => t == w,
            (Ok(Value::Boolean(b)), Want::Logical(w)) => b == w,
            (Err(e), Want::Error(code)) => e.message.contains(code),
            _ => false,
        }
    }

    #[test]
    fn each_case_gives_its_figure() {
        let ctx = table(&[("a", numbers(&[3.0, 1.0, 2.0, 3.0, 4.0, -1.0, 2.0, 0.5]))]);
        let cases: [(&str, &str, Want, &str); 70] = [
            ("F01", "SUM(FILTER({1;2;3},{TRUE;FALSE;TRUE},0))", Want::Number(4.0), "by hand: rows 1 and 3 kept, 1+3"),
            ("F02", "SUM(FILTER(t.a,t.a>100,0))", Want::Number(0.0), "Excel FILTER page: if_empty is returned when nothing matches; by hand"),
            ("F03", "ISTEXT(FILTER(t.a,t.a>100,\"none\"))", Want::Logical(true), "roadmap item (Excel iOS measured: the one text none)"),
            ("F04", "ROWS(FILTER(t.a,t.a>100,\"none\"))", Want::Number(1.0), "roadmap item (Excel iOS measured: ROWS 1)"),
            ("F05", "ROWS(FILTER(t.a,t.a>100))", Want::Error("#CALC!"), "Excel FILTER page: no match and no if_empty gives #CALC!"),
            ("F06", "FILTER(t.a,t.a>100,FALSE)", Want::Logical(false), "Excel FILTER page: if_empty is returned as given; a logical is a valid value"),
            ("F07", "FILTER(t.a,t.a>100,NA())", Want::Error("#N/A"), "Excel FILTER page: if_empty is returned as given, an error value included (unsure)"),
            ("F08", "SUM(FILTER(t.a,t.a>3,99))", Want::Number(4.0), "by hand: only 4 matches, if_empty unused"),
            ("F09", "SUM(FILTER(t.a,t.a>100,{7;8;9}))", Want::Number(24.0), "by hand: if_empty array returned whole, 7+8+9 (unsure)"),
            ("F10", "ROWS(FILTER(t.a,t.a>100,{7;8;9}))", Want::Number(3.0), "by hand: same array (unsure)"),
            ("F11", "SUM(FILTER(t.a,t.a=4,0))", Want::Number(4.0), "by hand: one match"),
            ("F12", "SUM(FILTER(t.a,t.a<0,0))", Want::Number(-1.0), "by hand: only -1 is negative"),
            ("F13", "ROWS(FILTER(t.a,t.a=3,0))", Want::Number(2.0), "by hand: two 3s kept"),
            ("F14", "SUM(FILTER(t.a,t.a>=0,0))", Want::Number(15.5), "by hand: 14.5 - (-1) = 15.5"),
            ("F15", "SUM(FILTER({1,2,3,4},{1,0,1,0},0))", Want::Number(4.0), "Excel FILTER page: a row filtered by a row; by hand 1+3"),
            ("F16", "COLUMNS(FILTER({1,2,3,4},{1,0,1,0},0))", Want::Number(2.0), "by hand"),
            ("F17", "COLUMNS(FILTER({1,2,3},{0,0,0},\"x\"))", Want::Number(1.0), "by hand: if_empty \"x\" is a 1x1 result"),
            ("F18", "SUM(FILTER({1;2;3},{0;5;-1},0))", Want::Number(5.0), "Excel FILTER page: nonzero numbers count as TRUE; rows 2 and 3 kept, 2+3 = 5"),
            ("F19", "SUM(FILTER({1;2;3},{TRUE;FALSE},0))", Want::Error("#VALUE!"), "Excel FILTER page: include must have the same dimension as array (unsure)"),
            ("F20", "SUM(FILTER({1;2;3},{\"a\";\"b\";\"c\"},0))", Want::Error("#VALUE!"), "Excel FILTER page: include text is not logical (unsure)"),
            ("S01", "INDEX(SORT(t.a,1,-1),1)", Want::Number(4.0), "Excel SORT page: sort_order -1 is descending; max first"),
            ("S02", "INDEX(SORT(t.a,1,1),1)", Want::Number(-1.0), "Excel SORT page: 1 is ascending; min first"),
            ("S03", "INDEX(SORT(t.a,1,-1),8)", Want::Number(-1.0), "by hand: descending 4,3,3,2,2,1,0.5,-1"),
            ("S04", "INDEX(SORT(t.a,1,-1),7)", Want::Number(0.5), "by hand: same list"),
            ("S05", "SUM(SORT(t.a,1,-1))", Want::Number(14.5), "by hand: sort keeps every value, 3+1+2+3+4-1+2+0.5"),
            ("S06", "ROWS(SORT(t.a,1,1))", Want::Number(8.0), "by hand: sort keeps the shape"),
            ("S07", "SORT(t.a,1,0)", Want::Error("#VALUE!"), "Excel SORT page: sort_order must be 1 or -1 (unsure)"),
            ("S08", "SORT(t.a,1,2)", Want::Error("#VALUE!"), "Excel SORT page: sort_order must be 1 or -1 (unsure)"),
            ("S09", "SORT(t.a,2,1)", Want::Error("#VALUE!"), "Excel SORT page: sort_index beyond the array's columns gives #VALUE!"),
            ("S10", "SORT(t.a,0,1)", Want::Error("#VALUE!"), "Excel SORT page: sort_index must be at least 1 (unsure)"),
            ("S11", "INDEX(SORT({\"b\";2;TRUE;1;\"a\";FALSE},1,-1),1)", Want::Logical(true), "roadmap item (Excel iOS measured: TRUE, FALSE, b, a, 2, 1)"),
            ("S12", "INDEX(SORT({\"b\";2;TRUE;1;\"a\";FALSE},1,-1),2)", Want::Logical(false), "roadmap item, same measurement"),
            ("S13", "INDEX(SORT({\"b\";2;TRUE;1;\"a\";FALSE},1,-1),3)", Want::Text("b"), "roadmap item, same measurement"),
            ("S14", "INDEX(SORT({\"b\";2;TRUE;1;\"a\";FALSE},1,-1),5)", Want::Number(2.0), "roadmap item, same measurement"),
            ("S15", "INDEX(SORT({\"b\";2;TRUE;1;\"a\";FALSE},1,-1),6)", Want::Number(1.0), "roadmap item, same measurement"),
            ("S16", "INDEX(SORT({\"b\";2;TRUE;1;\"a\";FALSE},1,1),1)", Want::Number(1.0), "Excel sort order is numbers, text, logicals, so ascending starts at 1"),
            ("S17", "INDEX(SORT({\"b\";2;TRUE;1;\"a\";FALSE},1,1),3)", Want::Text("a"), "by hand: ascending is 1,2,a,b,FALSE,TRUE"),
            ("S18", "INDEX(SORT({\"b\";2;TRUE;1;\"a\";FALSE},1,1),5)", Want::Logical(false), "by hand: same list"),
            ("S19", "SUM(SORT({5},1,-1))", Want::Number(5.0), "by hand: one value"),
            ("S20", "INDEX(SORT({3,1,2},1,-1),1,1)", Want::Number(3.0), "Excel SORT page: a row sorts across its columns, descending 3,1,2 -> 3,2,1"),
            ("S21", "INDEX(SORT({3,1,2},1,-1),1,3)", Want::Number(1.0), "by hand: 3,2,1"),
            ("S22", "COLUMNS(SORT({3,1,2},1,-1))", Want::Number(3.0), "by hand: shape kept"),
            ("S23", "INDEX(SORT({\"b\";\"A\";\"c\"},1,1),3)", Want::Text("c"), "by hand: text ascending A,b,c (case-insensitive)"),
            ("R01", "RANK(3,t.a,0)", Want::Number(2.0), "Excel RANK page: order 0 is descending; 4,3,3,... so the first 3 is rank 2, ties share the top rank"),
            ("R02", "RANK(3,t.a,1)", Want::Number(6.0), "Excel RANK page: ascending -1,0.5,1,2,2,3,3,4, first 3 is position 6"),
            ("R03", "RANK(2,t.a,0)", Want::Number(4.0), "by hand: 4,3,3,2 gives rank 4"),
            ("R04", "RANK(2,t.a,1)", Want::Number(4.0), "by hand: -1,0.5,1,2 gives rank 4"),
            ("R05", "RANK(4,t.a,0)", Want::Number(1.0), "by hand: the maximum"),
            ("R06", "RANK(4,t.a,1)", Want::Number(8.0), "by hand: the maximum, ascending"),
            ("R07", "RANK(-1,t.a,0)", Want::Number(8.0), "by hand: the minimum, descending"),
            ("R08", "RANK(-1,t.a,1)", Want::Number(1.0), "by hand: the minimum, ascending"),
            ("R09", "RANK(5,t.a,0)", Want::Error("#N/A"), "Excel RANK page: a value not in the array gives #N/A"),
            ("R10", "RANK(2.5,t.a,1)", Want::Error("#N/A"), "by hand: 2.5 is not in the array, so #N/A"),
            ("R11", "RANK(3,t.a,5)", Want::Number(6.0), "Excel RANK page: any nonzero order is ascending"),
            ("R12", "RANK(3,t.a,-1)", Want::Number(6.0), "Excel RANK page: any nonzero order is ascending (unsure)"),
            ("R13", "RANK.EQ(3,t.a,0)", Want::Number(2.0), "Excel RANK.EQ page: same as RANK"),
            ("R14", "RANK.EQ(3,t.a,1)", Want::Number(6.0), "Excel RANK.EQ page"),
            ("R15", "RANK.EQ(5,t.a,1)", Want::Error("#N/A"), "Excel RANK.EQ page"),
            ("R16", "RANK(7,{7},0)", Want::Number(1.0), "by hand: one value"),
            ("R17", "RANK(0,{0;1;-1},0)", Want::Number(2.0), "by hand: 1,0,-1 gives rank 2 for zero"),
            ("R18", "RANK(2,{3;\"x\";2;1},0)", Want::Number(2.0), "Excel RANK page: non-numeric values in ref are ignored"),
            ("R19", "RANK(1,{TRUE;1;2},0)", Want::Number(2.0), "by hand: logicals in an array are ignored, so 2,1 gives rank 2 (unsure)"),
            ("R20", "RANK(2,{1,2,3},0)", Want::Number(2.0), "by hand: a row array, 3,2,1 gives rank 2"),
            ("U01", "COUNTUNIQUE(t.a)", Want::Number(6.0), "Google Sheets COUNTUNIQUE: distinct values 3,1,2,4,-1,0.5"),
            ("U02", "COUNTUNIQUE({1;1;1})", Want::Number(1.0), "by hand"),
            ("U03", "COUNTUNIQUE({1;\"1\"})", Want::Number(2.0), "by hand: number and text differ (unsure)"),
            ("U04", "COUNTUNIQUE({TRUE;1})", Want::Number(2.0), "by hand: logical and number differ (unsure)"),
            ("U05", "COUNTUNIQUE({\"a\";\"A\"})", Want::Number(1.0), "Sheets and Excel compare text case-insensitively (unsure)"),
            ("U06", "COUNTUNIQUE({5})", Want::Number(1.0), "by hand: one value"),
            ("U07", "ROWS(UNIQUE(t.a))", Want::Number(6.0), "Excel UNIQUE page: same distinct values as U01"),
        ];
        let wrong: Vec<String> = cases
            .iter()
            .filter_map(|(id, formula, want, _source)| {
                let got = eval(formula, &ctx);
                let held = HELD.contains(id);
                let line = format!("{id} {formula}: {got:?}, held {held}");
                (agrees(&got, want) == held).then_some(line)
            })
            .collect();
        assert_eq!(wrong, Vec::<String>::new());
    }

    /// The cases Forge does not answer as written, kept as written and
    /// checked to differ still: the change that answers one takes it out
    const HELD: &[&str] = &[
        // FILTER that keeps nothing, with no if_empty, is #CALC! in Excel
        // (and Err:533 in LibreOffice 26.2); Forge gives an empty array, ROWS
        // 0. The engine lane's E-EXCEL-ERRORS-FILTER-SORT-TYPES
        "F05",
        // SORT sorts rows, so a row constant is one row and stays as it is:
        // INDEX(SORT({3,1,2},1,-1),1,3) is 2 in Forge and in LibreOffice 26.2
        // (2026-12-16), as INDEX(SORT({3,1,2}),1) is 3 (sort_of_a_row_keeps_the_row,
        // the audit lane's s_row_by_rows). The agent sorted across the
        // columns; a question for the maintainer's Excel
        "S21",
    ];
}
