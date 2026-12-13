//! Array functions: UNIQUE, COUNTUNIQUE, SORT, FILTER, SEQUENCE, RANDARRAY

mod filter;
mod generators;
mod sort;
mod unique;

use super::{EvalContext, EvalError, Expr, Value};

/// Try to evaluate an array function. Returns None if function not recognized.
pub fn try_evaluate(
    name: &str,
    args: &[Expr],
    ctx: &EvalContext,
) -> Result<Option<Value>, EvalError> {
    let result = match name {
        "UNIQUE" => unique::eval_unique(args, ctx)?,
        "COUNTUNIQUE" => unique::eval_countunique(args, ctx)?,
        "SORT" => sort::eval_sort(args, ctx)?,
        "FILTER" => filter::eval_filter(args, ctx)?,
        "SEQUENCE" => generators::eval_sequence(args, ctx)?,
        "RANDARRAY" => generators::eval_randarray(args, ctx)?,
        _ => return Ok(None),
    };

    Ok(Some(result))
}

#[cfg(test)]
mod blind_tests {
    use super::super::tests::eval;
    use super::{EvalContext, Value};

    /// What a blind case expects
    enum Expected {
        Num(f64),
        Txt(&'static str),
        Err(&'static str),
    }
    use Expected::{Err, Num, Txt};

    /// Blind cases (ADR-090) of E-ARRAY-FUNCTIONS-ON-A-ROW,
    /// E-ROW-AND-COLUMN-SHAPE and E-UNIQUE-SORT-TEXT, written by a fresh
    /// agent (another model) from the roadmap items and Excel's documented
    /// rules alone, never the code or its tests: each as it wrote it, with
    /// the source it gave for its figure.
    const CASES: &[(&str, Expected, &str)] = &[
        (
            "SUM(UNIQUE({1,2,1}))",
            Num(4.0),
            "Excel UNIQUE: a row is one row, returned whole; 1+2+1=4",
        ),
        (
            "COLUMNS(UNIQUE({1,2,1}))",
            Num(3.0),
            "Excel UNIQUE: the single row is kept whole, so 3 columns",
        ),
        (
            "ROWS(UNIQUE({1,2,1}))",
            Num(1.0),
            "by hand: a single row has one row",
        ),
        (
            "ROWS(UNIQUE({1;2;1}))",
            Num(2.0),
            "by hand: a column's rows 1,2,1 give distinct rows 1,2",
        ),
        (
            "SUM(UNIQUE({1;1;2;2;3}))",
            Num(6.0),
            "by hand: distinct rows 1,2,3 sum to 6",
        ),
        (
            "ROWS(UNIQUE(SEQUENCE(3,2,1,0)))",
            Num(1.0),
            "by hand: SEQUENCE(3,2,1,0) is three rows of 1 1, so one distinct row",
        ),
        (
            "COLUMNS(UNIQUE(SEQUENCE(3,2,1,0)))",
            Num(2.0),
            "by hand: the surviving row 1 1 has 2 columns",
        ),
        (
            "SUM(UNIQUE(SEQUENCE(3,2,0,0)+{1,2}))",
            Num(3.0),
            "by hand: the row {1,2} repeats for each of 3 rows, so UNIQUE keeps one row 1 2; sum 3",
        ),
        (
            "ROWS(UNIQUE(SEQUENCE(3,2)))",
            Num(3.0),
            "by hand: rows 1 2 / 3 4 / 5 6 are all distinct",
        ),
        (
            "COUNTA(UNIQUE({\"a\";\"A\";\"b\"}))",
            Num(2.0),
            "Excel UNIQUE: text compares without case, so a and A are one; result a, b",
        ),
        (
            "COUNTA(UNIQUE({\"a\",\"A\",\"b\"}))",
            Num(3.0),
            "Excel UNIQUE: one row is one row, returned whole, 3 items",
        ),
        (
            "INDEX(UNIQUE({\"B\";\"b\";\"a\"}),1)",
            Txt("B"),
            "Excel UNIQUE: the first spelling is kept",
        ),
        (
            "COUNTA(UNIQUE({1;\"1\"}))",
            Num(2.0),
            "Excel: the number 1 and the text \"1\" are different values",
        ),
        (
            "SUM(UNIQUE(5))",
            Num(5.0),
            "by hand: a single value is a 1x1 array",
        ),
        (
            "INDEX(SORT({3,1,2}),1)",
            Num(3.0),
            "roadmap item 1: a single row sorts as one row and stays as it is",
        ),
        (
            "INDEX(SORT({3,1,2}),1,3)",
            Num(2.0),
            "by hand: the row is unchanged 3,1,2, so column 3 is 2",
        ),
        (
            "INDEX(SORT({3;1;2}),1)",
            Num(1.0),
            "Excel SORT: the column sorts to 1,2,3",
        ),
        (
            "INDEX(SORT({3;1;2}),3)",
            Num(3.0),
            "by hand: sorted 1,2,3, third is 3",
        ),
        (
            "INDEX(SORT({3;1;2}),4)",
            Err("#REF!"),
            "Excel INDEX: a row past a 3-row array is #REF!",
        ),
        (
            "INDEX(SORT({0;-5;3}),1)",
            Num(-5.0),
            "by hand: ascending -5,0,3",
        ),
        (
            "INDEX(SORT({\"b\";2;TRUE;1;\"a\";FALSE}),3)",
            Txt("a"),
            "roadmap item 3 (measured in Excel): order is 1,2,a,b,FALSE,TRUE, third is a",
        ),
        (
            "INDEX(SORT({\"b\";2;TRUE;1;\"a\";FALSE}),4)",
            Txt("b"),
            "roadmap item 3 (measured in Excel): the fourth item is b",
        ),
        (
            "COUNT(SORT({\"b\";2;TRUE;1;\"a\";FALSE}))",
            Num(2.0),
            "by hand: all 6 rows kept; only 1 and 2 are numbers",
        ),
        (
            "INDEX(SORT({\"b\";\"A\";\"c\"}),1)",
            Txt("A"),
            "Excel SORT: text orders without case, so A, b, c",
        ),
        (
            "INDEX(SORT({\"b\";\"B\"}),1)",
            Txt("b"),
            "Excel SORT: rows that tie keep their order, so b stays first",
        ),
        (
            "INDEX(SORT(SEQUENCE(3,2,6,-1)*{1,-1}),1,1)",
            Num(2.0),
            "by hand: the table is 6,-5 / 4,-3 / 2,-1; sorted by column 1 the first row is 2,-1",
        ),
        (
            "INDEX(SORT(SEQUENCE(3,2,6,-1)*{1,-1},2),1,1)",
            Num(6.0),
            "by hand: sorted by column 2 (-5,-3,-1) the first row is 6,-5",
        ),
        (
            "INDEX(SORT(SEQUENCE(3,2,6,-1)*{1,-1},2),3,2)",
            Num(-1.0),
            "by hand: sorted by column 2 the last row is 2,-1, so row 3 column 2 is -1",
        ),
        (
            "INDEX(SORT(SEQUENCE(3,2),3),1,1)",
            Err("#VALUE!"),
            "Excel SORT: sort_index past the array's 2 columns is #VALUE!",
        ),
        (
            "INDEX(SORT(SEQUENCE(3,2),0),1,1)",
            Err("#VALUE!"),
            "Excel SORT: sort_index below 1 is #VALUE!",
        ),
        (
            "INDEX(SORT({3;1;2},2),1)",
            Err("#VALUE!"),
            "Excel SORT: a column has 1 column, so sort_index 2 is #VALUE!",
        ),
        (
            "INDEX(SORT({3,1,2},2),1,1)",
            Num(3.0),
            "by hand: a single row sorted by its 2nd column stays as it is",
        ),
        (
            "ROWS(SORT(SEQUENCE(3,2)))",
            Num(3.0),
            "by hand: SORT keeps every row",
        ),
        (
            "COLUMNS(SORT(SEQUENCE(3,2)))",
            Num(2.0),
            "by hand: SORT keeps every column",
        ),
        (
            "INDEX(SORT(UNIQUE({3;1;3;2})),3)",
            Num(3.0),
            "by hand: UNIQUE gives 3,1,2; SORT gives 1,2,3; third is 3",
        ),
        (
            "ROWS(UNIQUE(SORT({2;1;2;1})))",
            Num(2.0),
            "by hand: sorted 1,1,2,2, distinct rows 1,2",
        ),
        (
            "INDEX(SEQUENCE(2,3),2,1)",
            Num(4.0),
            "roadmap item 1: SEQUENCE(2,3) is 1 2 3 / 4 5 6",
        ),
        (
            "INDEX(SEQUENCE(2,3),1,3)",
            Num(3.0),
            "roadmap item 1: row 1 column 3 is 3",
        ),
        (
            "INDEX(SEQUENCE(2,3),2,3)",
            Num(6.0),
            "by hand: the last cell is 6",
        ),
        (
            "INDEX(SEQUENCE(2,3),2,4)",
            Err("#REF!"),
            "Excel INDEX: a column past the array is #REF!",
        ),
        (
            "INDEX(SEQUENCE(2,3),3,1)",
            Err("#REF!"),
            "Excel INDEX: a row past the array is #REF!",
        ),
        (
            "INDEX({1,2,3},-1)",
            Err("#VALUE!"),
            "Excel INDEX: a negative index is #VALUE!",
        ),
        (
            "SUM(INDEX(SEQUENCE(2,3),2))",
            Num(15.0),
            "Excel INDEX: a table with only row_num returns the whole row 4,5,6; sum 15",
        ),
        (
            "INDEX(SEQUENCE(1,4),3)",
            Num(3.0),
            "Excel INDEX: with one row, a single number is the column; 1,2,3,4 gives 3",
        ),
        (
            "INDEX(SEQUENCE(3,1,5,-2),3)",
            Num(1.0),
            "by hand: 5,3,1 down a column; third is 1",
        ),
        (
            "INDEX(SEQUENCE(1,4,0,0.5),4)",
            Num(1.5),
            "by hand: 0,0.5,1,1.5; fourth is 1.5",
        ),
        ("SUM(SEQUENCE(2,2,10,5))", Num(70.0), "by hand: 10+15+20+25"),
        (
            "SUM(SEQUENCE(3))",
            Num(6.0),
            "by hand: defaults give 1,2,3 down a column",
        ),
        (
            "ROWS(SEQUENCE(2.9))",
            Num(2.0),
            "Excel SEQUENCE: fractions are truncated",
        ),
        (
            "SUM(SEQUENCE(0))",
            Err("#CALC!"),
            "Excel SEQUENCE: 0 rows is #CALC!",
        ),
        (
            "SUM(SEQUENCE(2,0))",
            Err("#CALC!"),
            "Excel SEQUENCE: 0 columns is #CALC!",
        ),
        (
            "SUM(SEQUENCE(-1))",
            Err("#VALUE!"),
            "Excel SEQUENCE: a negative size is #VALUE!",
        ),
        ("COUNT(SEQUENCE(2,3))", Num(6.0), "by hand: 2x3 items"),
        (
            "ROWS(RANDARRAY(3,2))",
            Num(3.0),
            "Excel RANDARRAY: rows argument",
        ),
        (
            "COLUMNS(RANDARRAY(3,2))",
            Num(2.0),
            "Excel RANDARRAY: columns argument",
        ),
        (
            "COUNT(RANDARRAY(2,3,5,6))",
            Num(6.0),
            "Excel RANDARRAY: 2x3 numbers",
        ),
        (
            "ROWS({1,2,3})",
            Num(1.0),
            "roadmap item 2 (Excel): a row constant has one row",
        ),
        (
            "COLUMNS({1,2,3})",
            Num(3.0),
            "roadmap item 2 (Excel): a row constant has 3 columns",
        ),
        (
            "ROWS({1;2;3})",
            Num(3.0),
            "Excel: a column constant has 3 rows",
        ),
        (
            "COLUMNS({1;2;3})",
            Num(1.0),
            "Excel: a column constant has 1 column",
        ),
        ("ROWS(5)", Num(1.0), "Excel ROWS: a single value is 1x1"),
        (
            "COLUMNS(5)",
            Num(1.0),
            "Excel COLUMNS: a single value is 1x1",
        ),
        (
            "ROWS(SEQUENCE(2,3))",
            Num(2.0),
            "roadmap item 2 (Excel): 2 rows",
        ),
        (
            "COLUMNS(SEQUENCE(1,4))",
            Num(4.0),
            "roadmap item 2 (Excel): 4 columns",
        ),
        ("ROWS(SEQUENCE(1,4))", Num(1.0), "by hand: one row"),
        (
            "ROWS(SEQUENCE(4))",
            Num(4.0),
            "by hand: the default is one column of 4 rows",
        ),
        ("COLUMNS(SEQUENCE(4))", Num(1.0), "by hand: one column"),
        (
            "LET(x,SEQUENCE(2,3),COLUMNS(x))",
            Num(3.0),
            "Excel LET: the bound array keeps its shape",
        ),
        (
            "LET(x,SEQUENCE(2,3),ROWS(x))",
            Num(2.0),
            "Excel LET: the bound array keeps its shape",
        ),
        (
            "SUMPRODUCT({1,2,3},{1;2;3})",
            Err("#VALUE!"),
            "roadmap item 2 (Excel): 1x3 against 3x1 is #VALUE!",
        ),
        ("SUMPRODUCT({1,2,3},{4,5,6})", Num(32.0), "by hand: 4+10+18"),
        (
            "SUMPRODUCT(SEQUENCE(2,3),SEQUENCE(2,3))",
            Num(91.0),
            "by hand: 1+4+9+16+25+36",
        ),
        (
            "SUMPRODUCT(SEQUENCE(2,3),SEQUENCE(3,2))",
            Err("#VALUE!"),
            "Excel SUMPRODUCT: 2x3 against 3x2 is #VALUE!",
        ),
        (
            "SUMPRODUCT(SEQUENCE(2,3),SEQUENCE(6))",
            Err("#VALUE!"),
            "Excel SUMPRODUCT: 2x3 against 6x1 is #VALUE!",
        ),
        (
            "SUMPRODUCT(SEQUENCE(3,2,1,0),SEQUENCE(3,2))",
            Num(21.0),
            "by hand: all 1s times 1..6 sums to 21",
        ),
        (
            "LET(x,{1,2,3},SUMPRODUCT(x,x))",
            Num(14.0),
            "by hand: 1+4+9",
        ),
        (
            "INDEX({1,2,3}*2,1,3)",
            Num(6.0),
            "roadmap item 2 (Excel): 6",
        ),
        (
            "INDEX(-{1,2,3},1,2)",
            Num(-2.0),
            "roadmap item 2 (Excel): unary minus keeps the shape; -2",
        ),
        (
            "LET(x,{1,2,3},INDEX(x,1,3))",
            Num(3.0),
            "roadmap item 2 (Excel): 3",
        ),
        (
            "INDEX({1,2,3}*2,1,4)",
            Err("#REF!"),
            "Excel INDEX: a column past the array is #REF!",
        ),
        (
            "INDEX({1,2,3}+10,3)",
            Num(13.0),
            "Excel INDEX: with one row, a single number is the column; 11,12,13",
        ),
        (
            "INDEX({1;2;3}*{1;2;3},3,1)",
            Num(9.0),
            "by hand: items pair up as 1,4,9",
        ),
        (
            "INDEX(-SEQUENCE(2,2),2,1)",
            Num(-3.0),
            "by hand: SEQUENCE(2,2) is 1 2 / 3 4, negated, row 2 column 1 is -3",
        ),
        (
            "INDEX(SEQUENCE(2,3)*10,2,2)",
            Num(50.0),
            "by hand: row 2 column 2 is 5, times 10",
        ),
        (
            "ROWS(SEQUENCE(2,3)+1)",
            Num(2.0),
            "by hand: array op scalar keeps the shape",
        ),
        (
            "SUM(SEQUENCE(2,3)*{1,0,1})",
            Num(14.0),
            "by hand: 1,0,3 / 4,0,6 sums to 14",
        ),
        (
            "SUM(SEQUENCE(3,2)*{1;0;1})",
            Num(14.0),
            "by hand: 1 2 / 0 0 / 5 6 sums to 14",
        ),
        (
            "SUM(FILTER(SEQUENCE(2,3),{1;0}))",
            Num(6.0),
            "by hand: a row include keeps row 1, 1 2 3, sum 6",
        ),
        (
            "COLUMNS(FILTER(SEQUENCE(2,3),{1;0}))",
            Num(3.0),
            "by hand: one row of 3 columns kept",
        ),
        (
            "ROWS(FILTER(SEQUENCE(2,3),{1;0}))",
            Num(1.0),
            "by hand: one row kept",
        ),
        (
            "SUM(FILTER(SEQUENCE(2,3),{0,1,1}))",
            Num(16.0),
            "by hand: a column include keeps columns 2,3, which are 2 3 / 5 6; sum 16",
        ),
        (
            "COLUMNS(FILTER(SEQUENCE(2,3),{0,1,1}))",
            Num(2.0),
            "by hand: 2 columns kept",
        ),
        (
            "ROWS(FILTER(SEQUENCE(2,3),{0,1,1}))",
            Num(2.0),
            "by hand: both rows kept",
        ),
        (
            "INDEX(FILTER(SEQUENCE(2,3),{0,1,1}),2,1)",
            Num(5.0),
            "by hand: kept table 2 3 / 5 6, row 2 column 1 is 5",
        ),
        (
            "SUM(FILTER(SEQUENCE(2,3),{1,0}))",
            Err("#VALUE!"),
            "Excel FILTER: an include of width 2 matches neither 2 rows nor 3 columns",
        ),
        (
            "SUM(FILTER({1;2;3},{1;0;1}))",
            Num(4.0),
            "by hand: keeps 1 and 3",
        ),
        (
            "SUM(FILTER({1;2;3},{2;0;-1}))",
            Num(4.0),
            "Excel FILTER: any nonzero number is true; keeps 1 and 3",
        ),
        (
            "SUM(FILTER({1;2},{\"a\";\"b\"}))",
            Err("#VALUE!"),
            "Excel FILTER: text in include is #VALUE!",
        ),
    ];

    #[test]
    fn array_shape_blind_cases() {
        let judged: Vec<(&str, &str, bool)> = CASES
            .iter()
            .map(|(formula, expected, source)| {
                let got = eval(formula, &EvalContext::new());
                (*formula, *source, gives(expected, &got))
            })
            .collect();
        let wrong: Vec<&(&str, &str, bool)> = judged.iter().filter(|case| !case.2).collect();
        assert_eq!(wrong, Vec::<&(&str, &str, bool)>::new());
    }

    /// Whether `got` is the answer a case expects
    fn gives(expected: &Expected, got: &Result<Value, super::EvalError>) -> bool {
        match (expected, got) {
            (Num(n), Ok(Value::Number(v))) => (v - n).abs() <= 1e-12,
            (Txt(t), Ok(Value::Text(v))) => v == t,
            (Err(code), Result::Err(e)) => e.to_string().contains(code),
            _ => false,
        }
    }

    /// An answer of another kind is not the one expected
    #[test]
    fn another_kind_of_answer_is_wrong() {
        assert!(!gives(&Num(1.0), &Ok(Value::Text("1".into()))));
        assert!(!gives(&Txt("a"), &Ok(Value::Text("b".into()))));
        assert!(!gives(&Err("#N/A"), &Ok(Value::Number(1.0))));
    }
}
