//! Which arguments of a function are whole columns in a row formula (ADR-058).
//!
//! In a row formula a name is the value in the current row, except in an
//! argument that Excel reads as a range: there it is the whole column, of
//! another table (`months.revenue`) or of the row's own (`revenue`). So
//! `=SUMIFS(months.revenue, months.fiscal_quarter, quarter)` sums the months
//! of the row's quarter, and `=revenue / SUM(revenue)` is a share of the total.
//!
//! This one table is read by the evaluator (which hides the row while it
//! evaluates such an argument), by the calculation order (`PREV` groups) and by
//! the export, which writes such an argument as an absolute range.

use super::parser::{Expr, Reference};
use std::collections::HashSet;

/// Which arguments of a function are whole columns, by what they mean.
#[derive(Clone, Copy)]
enum Whole {
    /// The argument, when it is the only one and a bare name: `=AND(flags)`
    /// reads the column, `=AND(n > 1)` tests the row, as it did (the
    /// maintainer's ruling of 2026-12-17)
    AloneName,
    /// The argument after this many leading ones, when it is the only one
    /// left: with several, `=MAX(0, ebit)` works row by row, and so do
    /// `=PRODUCT(price, units)` and `=NPV(rate, a, b)`
    Alone(usize),
    /// Every argument
    Every,
    /// The arguments at these positions (0-based)
    At(&'static [usize]),
    /// The first, then every other from the second: a sum range, then pairs
    /// of criteria range and criterion
    FirstAndRanges,
    /// Every other from the first: pairs of criteria range and criterion
    Ranges,
}

impl Whole {
    fn holds(self, arg_count: usize, position: usize) -> bool {
        match self {
            Self::Alone(lead) => arg_count == lead + 1 && position == lead,
            Self::AloneName => arg_count == 1,
            Self::Every => true,
            Self::At(positions) => positions.contains(&position),
            Self::FirstAndRanges => position == 0 || !position.is_multiple_of(2),
            Self::Ranges => position.is_multiple_of(2),
        }
    }
}

/// ADR-058's table: each group of functions and which of their arguments are
/// whole columns. A function not here reads the row's value everywhere.
const TABLE: &[(&[&str], Whole)] = &[
    (
        &[
            "SUM",
            "AVERAGE",
            "AVG",
            "MAX",
            "MIN",
            "COUNT",
            "MEDIAN",
            "MODE",
            "MODE.SNGL",
            "GEOMEAN",
            // F-ROW-FORMULA-RANGE-ARGUMENTS (ADR-058's addendum of 2026-12-17)
            "COUNTA",
            "PRODUCT",
            // E-COUNTUNIQUE-IN-A-ROW-FORMULA
            "COUNTUNIQUE",
        ],
        Whole::Alone(0),
    ),
    (&["AND", "OR", "XOR", "CONCAT"], Whole::AloneName),
    // rate, then the values; delimiter, ignore_empty, then the text
    (&["NPV"], Whole::Alone(1)),
    (&["TEXTJOIN"], Whole::Alone(2)),
    // the values (array or ref), then k, a rate or a guess
    (&["LARGE", "SMALL", "IRR", "MIRR"], Whole::At(&[0])),
    // number, then the ref, then the order
    (&["RANK", "RANK.EQ"], Whole::At(&[1])),
    // XNPV(rate, values, dates) and XIRR(values, dates, [guess])
    (&["XNPV"], Whole::At(&[1, 2])),
    (&["XIRR"], Whole::At(&[0, 1])),
    // range, criterion, [sum range]
    (&["SUMIF", "COUNTIF", "AVERAGEIF"], Whole::At(&[0, 2])),
    (
        &["SUMIFS", "AVERAGEIFS", "MAXIFS", "MINIFS"],
        Whole::FirstAndRanges,
    ),
    (&["COUNTIFS"], Whole::Ranges),
    (&["COUNTBLANK"], Whole::At(&[0])),
    // start, then the end or the days, then the holidays
    (&["NETWORKDAYS", "WORKDAY"], Whole::At(&[2])),
    (
        &[
            "SUMPRODUCT",
            "VAR",
            "VAR.S",
            "VAR.P",
            "STDEV",
            "STDEV.S",
            "STDEV.P",
            "VARP",
            "STDEVP",
        ],
        Whole::Every,
    ),
    // the values, then k or the quartile (a different one in each row)
    (
        &[
            "PERCENTILE",
            "PERCENTILE.INC",
            "PERCENTILE.EXC",
            "QUARTILE",
            "QUARTILE.INC",
            "QUARTILE.EXC",
        ],
        Whole::At(&[0]),
    ),
    (
        &[
            "CORREL",
            "SLOPE",
            "INTERCEPT",
            "RSQ",
            "COVARIANCE.S",
            "COVARIANCE.P",
        ],
        Whole::At(&[0, 1]),
    ),
    // x, then the known y and x values
    (&["FORECAST", "FORECAST.LINEAR"], Whole::At(&[1, 2])),
    // the lookups that always read whole columns
    (&["INDEX", "ROWS"], Whole::At(&[0])),
    (&["MATCH", "XMATCH", "VLOOKUP", "HLOOKUP"], Whole::At(&[1])),
    (&["XLOOKUP"], Whole::At(&[1, 2])),
];

/// The row of [`TABLE`] for `function` (upper case), if it has one.
fn whole(function: &str) -> Option<Whole> {
    TABLE
        .iter()
        .find(|(names, _)| names.contains(&function))
        .map(|&(_, whole)| whole)
}

/// Whether argument `position` (0-based) of `function` (upper case), called
/// with `arg_count` arguments, is read as a whole column in a row formula.
#[must_use]
pub fn is_whole_column(function: &str, arg_count: usize, position: usize) -> bool {
    whole(function).is_some_and(|whole| whole.holds(arg_count, position))
}

/// Whether a whole column at that position must be a bare name, as in
/// `AND`, `OR`, `XOR` and `CONCAT`: an expression there is the row's value.
#[must_use]
pub fn needs_a_name(function: &str) -> bool {
    matches!(whole(function), Some(Whole::AloneName))
}

/// Whether argument `position` of a call of `function` (upper case) with
/// `args` is read as a whole column in a row formula: [`is_whole_column`],
/// and a bare name where [`needs_a_name`].
#[must_use]
pub fn is_whole_argument(function: &str, args: &[Expr], position: usize) -> bool {
    is_whole_column(function, args.len(), position)
        && (!needs_a_name(function) || matches!(args.get(position), Some(Expr::Reference(_))))
}

/// Whether some argument of `function` is a whole column with `arg_count` arguments.
#[must_use]
pub fn has_whole_column(function: &str, arg_count: usize) -> bool {
    whole(function)
        .is_some_and(|whole| (0..arg_count).any(|position| whole.holds(arg_count, position)))
}

/// The functions that read an array as one thing and are not in [`TABLE`].
///
/// A row formula gives them its row's value and a formula of no row the
/// whole column, so worked row by row they would answer something else.
const OF_AN_ARRAY: [&str; 10] = [
    "COLUMN", "COLUMNS", "FILTER", "INDIRECT", "ISREF", "OFFSET", "ROW", "SORT", "TYPE", "UNIQUE",
];

/// How a row formula reads a name where it stands
#[derive(Clone, Copy, PartialEq, Eq)]
enum Read {
    /// At its row
    ByRow,
    /// As the whole column
    Whole,
    /// At its row, where a formula of no row reads the whole column:
    /// `SUM(a, b)` is a row's sum, and one figure outside a table
    Either,
}

/// How argument `position` of `function` (upper case) with `args` is read,
/// the call itself being read as `outer`
fn read(function: &str, args: &[Expr], position: usize, outer: Read) -> Read {
    if outer == Read::Whole || is_whole_argument(function, args, position) {
        return Read::Whole;
    }
    match whole(function) {
        Some(Whole::Alone(lead)) if position >= lead => Read::Either,
        Some(Whole::AloneName) => Read::Either,
        None if OF_AN_ARRAY.contains(&function) => Read::Either,
        _ => outer,
    }
}

/// Every reference in `expr`, itself read as `how`, with how it is read
fn references<'e>(expr: &'e Expr, how: Read, found: &mut Vec<(&'e Reference, Read)>) {
    match expr {
        Expr::Reference(reference) => found.push((reference, how)),
        Expr::FunctionCall { name, args } => {
            let upper = name.to_uppercase();
            for (position, arg) in args.iter().enumerate() {
                references(arg, read(&upper, args, position, how), found);
            }
        },
        Expr::CallResult { callable, args } => {
            references(callable, how, found);
            for arg in args {
                references(arg, how, found);
            }
        },
        Expr::ArrayIndex { array, index } => {
            references(array, how, found);
            references(index, how, found);
        },
        Expr::BinaryOp { left, right, .. } => {
            references(left, how, found);
            references(right, how, found);
        },
        Expr::Range { start, end } => {
            references(start, how, found);
            references(end, how, found);
        },
        Expr::UnaryOp { operand, .. } => references(operand, how, found),
        Expr::Number(_) | Expr::Text(_) | Expr::Boolean(_) | Expr::Array { .. } => {},
    }
}

/// The names a formula reads as whole columns: `revenue` and `months.revenue`
/// as written, inside any argument that [`is_whole_column`].
#[must_use]
pub fn whole_column_names(ast: &Expr) -> HashSet<String> {
    let mut found = Vec::new();
    references(ast, Read::ByRow, &mut found);
    found
        .into_iter()
        .filter(|(_, how)| *how == Read::Whole)
        .map(|(reference, _)| match reference {
            Reference::Scalar(name) => name.clone(),
            Reference::TableColumn { table, column } => format!("{table}.{column}"),
        })
        .collect()
}

/// The references `ast` reads at a row when it is worked row by row.
///
/// `None` when that would change what it means: an aggregate of several arguments
/// (`SUM(a, b)`), or `SORT(a)`, reads whole columns outside a table,
/// and a row's values in one.
#[must_use]
pub fn references_by_row(ast: &Expr) -> Option<Vec<&Reference>> {
    let mut found = Vec::new();
    references(ast, Read::ByRow, &mut found);
    found
        .into_iter()
        .filter(|(_, how)| *how != Read::Whole)
        .map(|(reference, how)| (how == Read::ByRow).then_some(reference))
        .collect()
}

#[cfg(test)]
mod tests {

    use super::is_whole_column;

    #[test]
    fn criteria_are_the_rows_value_and_ranges_are_whole() {
        // SUMIFS(sum, range1, crit1, range2, crit2)
        let sumifs: Vec<bool> = (0..5).map(|p| is_whole_column("SUMIFS", 5, p)).collect();
        assert_eq!(sumifs, [true, true, false, true, false]);
        // COUNTIFS(range1, crit1, range2, crit2)
        let countifs: Vec<bool> = (0..4).map(|p| is_whole_column("COUNTIFS", 4, p)).collect();
        assert_eq!(countifs, [true, false, true, false]);
        let sumif: Vec<bool> = (0..3).map(|p| is_whole_column("SUMIF", 3, p)).collect();
        assert_eq!(sumif, [true, false, true]);
        assert!(is_whole_column("PERCENTILE.INC", 2, 0));
        assert!(!is_whole_column("PERCENTILE.INC", 2, 1));
        assert!(!is_whole_column("FORECAST", 3, 0));
        assert!(is_whole_column("FORECAST", 3, 2));
    }

    /// What a formula reads at its row, and `None` where a formula of no row
    /// reads the whole column in the same place (ADR-058)
    #[test]
    fn the_references_read_at_a_row() {
        use crate::core::array_calculator::{parser::parse, tokenizer::tokenize};
        let by_row = |formula: &str| {
            let ast = parse(tokenize(formula).unwrap()).unwrap();
            super::references_by_row(&ast).map(|references| {
                references
                    .iter()
                    .map(|r| format!("{r:?}"))
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(
            by_row("PMT(rate, -n, SUM(cost)) + f(x)[i]").map(|names| names.len()),
            Some(4)
        );
        assert_eq!(by_row("MATCH(1, t.a, 0)"), Some(Vec::new()));
        // the rate is the row's, the values after it a whole column
        assert_eq!(by_row("NPV(rate, cost)").map(|names| names.len()), Some(1));
        for aggregate in [
            "SUM(a, b)",
            "NPV(r, a, b)",
            "AND(a > 1)",
            "ISEVEN(OR(a, b))",
            "PMT(r, 10, SORT(a))",
        ] {
            assert_eq!(by_row(aggregate), None, "{aggregate}");
        }
    }

    /// Every registered function, called with 1 to 7 arguments: the
    /// positions read whole, one group per argument count. Written from the
    /// `match` this table replaced, which gave the same answers for every
    /// function, argument count and position; a function not listed reads
    /// the row's value everywhere.
    #[test]
    fn every_function_reads_whole_what_adr_058_says() {
        let expected = "\
            AND 0 - - - - - -\n\
            AVERAGE 0 - - - - - -\n\
            AVERAGEIF 0 0 02 02 02 02 02\n\
            AVERAGEIFS 0 01 01 013 013 0135 0135\n\
            AVG 0 - - - - - -\n\
            CONCAT 0 - - - - - -\n\
            CORREL 0 01 01 01 01 01 01\n\
            COUNT 0 - - - - - -\n\
            COUNTA 0 - - - - - -\n\
            COUNTBLANK 0 0 0 0 0 0 0\n\
            COUNTIF 0 0 02 02 02 02 02\n\
            COUNTIFS 0 0 02 02 024 024 0246\n\
            COUNTUNIQUE 0 - - - - - -\n\
            COVARIANCE.P 0 01 01 01 01 01 01\n\
            COVARIANCE.S 0 01 01 01 01 01 01\n\
            FORECAST - 1 12 12 12 12 12\n\
            FORECAST.LINEAR - 1 12 12 12 12 12\n\
            GEOMEAN 0 - - - - - -\n\
            HLOOKUP - 1 1 1 1 1 1\n\
            INDEX 0 0 0 0 0 0 0\n\
            INTERCEPT 0 01 01 01 01 01 01\n\
            IRR 0 0 0 0 0 0 0\n\
            LARGE 0 0 0 0 0 0 0\n\
            MATCH - 1 1 1 1 1 1\n\
            MAX 0 - - - - - -\n\
            MAXIFS 0 01 01 013 013 0135 0135\n\
            MEDIAN 0 - - - - - -\n\
            MIN 0 - - - - - -\n\
            MINIFS 0 01 01 013 013 0135 0135\n\
            MIRR 0 0 0 0 0 0 0\n\
            MODE 0 - - - - - -\n\
            MODE.SNGL 0 - - - - - -\n\
            NETWORKDAYS - - 2 2 2 2 2\n\
            NPV - 1 - - - - -\n\
            OR 0 - - - - - -\n\
            PERCENTILE 0 0 0 0 0 0 0\n\
            PERCENTILE.EXC 0 0 0 0 0 0 0\n\
            PERCENTILE.INC 0 0 0 0 0 0 0\n\
            PRODUCT 0 - - - - - -\n\
            QUARTILE 0 0 0 0 0 0 0\n\
            QUARTILE.EXC 0 0 0 0 0 0 0\n\
            QUARTILE.INC 0 0 0 0 0 0 0\n\
            RANK.EQ - 1 1 1 1 1 1\n\
            ROWS 0 0 0 0 0 0 0\n\
            RSQ 0 01 01 01 01 01 01\n\
            SLOPE 0 01 01 01 01 01 01\n\
            SMALL 0 0 0 0 0 0 0\n\
            STDEV 0 01 012 0123 01234 012345 0123456\n\
            STDEV.P 0 01 012 0123 01234 012345 0123456\n\
            STDEV.S 0 01 012 0123 01234 012345 0123456\n\
            STDEVP 0 01 012 0123 01234 012345 0123456\n\
            SUM 0 - - - - - -\n\
            SUMIF 0 0 02 02 02 02 02\n\
            SUMIFS 0 01 01 013 013 0135 0135\n\
            SUMPRODUCT 0 01 012 0123 01234 012345 0123456\n\
            TEXTJOIN - - 2 - - - -\n\
            VAR 0 01 012 0123 01234 012345 0123456\n\
            VAR.P 0 01 012 0123 01234 012345 0123456\n\
            VAR.S 0 01 012 0123 01234 012345 0123456\n\
            VARP 0 01 012 0123 01234 012345 0123456\n\
            VLOOKUP - 1 1 1 1 1 1\n\
            WORKDAY - - 2 2 2 2 2\n\
            XIRR 0 01 01 01 01 01 01\n\
            XLOOKUP - 1 12 12 12 12 12\n\
            XMATCH - 1 1 1 1 1 1\n\
            XNPV - 1 12 12 12 12 12\n\
            XOR 0 - - - - - -\n";
        let mut names: Vec<&str> = crate::functions::all_functions().map(|f| f.name).collect();
        names.sort_unstable();
        let mut got = String::new();
        for name in names {
            let groups: Vec<String> = (1..=7)
                .map(|count| {
                    let whole: String = (0..count)
                        .filter(|&position| is_whole_column(name, count, position))
                        .map(|position| position.to_string())
                        .collect();
                    assert_eq!(super::has_whole_column(name, count), !whole.is_empty());
                    if whole.is_empty() {
                        "-".to_string()
                    } else {
                        whole
                    }
                })
                .collect();
            if groups.iter().any(|group| group != "-") {
                got.extend([name, " ", &groups.join(" "), "\n"]);
            }
        }
        assert_eq!(got, expected);
    }

    /// Each name in the table is a registered function, in one group only,
    /// so none is misspelt or shadowed by an earlier group
    #[test]
    fn the_table_names_each_registered_function_once() {
        let names: Vec<&str> = super::TABLE
            .iter()
            .flat_map(|(names, _)| names.iter().copied())
            .collect();
        for name in &names {
            // RANK is RANK.EQ's older name, which the evaluator takes and the
            // registry does not list
            assert!(
                *name == "RANK" || crate::functions::find_function(name).is_some(),
                "{name}"
            );
            assert_eq!(
                names.iter().filter(|other| *other == name).count(),
                1,
                "{name}"
            );
        }
        assert_eq!(names.len(), 68);
    }

    #[test]
    fn one_argument_aggregates_and_several_work_row_by_row() {
        assert!(is_whole_column("SUM", 1, 0));
        assert!(!is_whole_column("SUM", 2, 0));
        assert!(!is_whole_column("MAX", 2, 1));
        assert!(is_whole_column("GEOMEAN", 1, 0));
        // NPV's values are whole when they are one argument, after the rate
        assert!(is_whole_column("NPV", 2, 1));
        assert!(!is_whole_column("NPV", 2, 0));
        assert!(!is_whole_column("NPV", 3, 1));
        // Functions not in the table keep reading the row's value
        assert!(!is_whole_column("IF", 3, 0));
    }

    /// The names inside an argument read whole, wherever they stand in it:
    /// a column of a table, an indexed array, both ends of a range, the
    /// callable and the arguments of a call of a call's result
    #[test]
    fn the_names_read_whole_inside_any_expression() {
        use super::super::{parser::parse, tokenizer::tokenize};
        let ast = parse(
            tokenize("t.v[i] + SUM(t.w[i]) + SUM(a:b) + SUM(LAMBDA(x, x)(c)) + COUNTBLANK(d)")
                .unwrap(),
        )
        .unwrap();
        let mut names: Vec<String> = super::whole_column_names(&ast).into_iter().collect();
        names.sort();
        assert_eq!(names, ["a", "b", "c", "d", "i", "t.w", "x"]);
    }

    mod row_aggregates {
        //! Aggregates in a row formula (ADR-058): one case per row of the ADR's
        //! table, with the numbers worked by hand.
        //!
        //! `months` has quarters 1, 1, 2, 2, 3 and revenue 10, 20, 30, 40, 50, so the
        //! quarters sum to 30, 70 and 50. The revenue's mean is 30, its squared
        //! deviations 400, 100, 0, 100, 400; against the quarters (mean 1.8) the sum
        //! of products of deviations is 50 and of squared quarter deviations 2.8, so
        //! the slope is 50 / 2.8 and the correlation 50 / sqrt(2.8 * 1000).

        use crate::cli::calculate_core;

        const MODEL: &str = r#"_forge_version: "5.1.0"
months:
  q: [1, 1, 2, 2, 3]
  cat: ["a", "b", "a", "b", "a"]
  revenue: [10, 20, 30, 40, 50]
  share: "=revenue / SUM(revenue)"
  rank: "=COUNTIF(revenue, \">\" & revenue) + 1"
  clipped: "=MAX(25, revenue)"
  weighted: "=SUM(revenue * q)"
quarters:
  quarter: [1, 2, 3]
  p: [0.25, 0.5, 0.75]
  sumifs: "=SUMIFS(months.revenue, months.q, quarter)"
  sumifs_two: "=SUMIFS(months.revenue, months.q, quarter, months.cat, \"a\")"
  averageifs: "=AVERAGEIFS(months.revenue, months.q, quarter)"
  maxifs: "=MAXIFS(months.revenue, months.q, quarter)"
  minifs: "=MINIFS(months.revenue, months.q, quarter)"
  countifs: "=COUNTIFS(months.q, quarter)"
  sumif: "=SUMIF(months.q, quarter, months.revenue)"
  countif: "=COUNTIF(months.q, quarter)"
  averageif: "=AVERAGEIF(months.q, quarter, months.revenue)"
  percentile: "=PERCENTILE.INC(months.revenue, p)"
  percentile_exc: "=PERCENTILE.EXC(months.revenue, p)"
  quartile: "=QUARTILE.INC(months.revenue, quarter)"
  forecast: "=FORECAST(quarter, months.revenue, months.q)"
  with_let: "=LET(k, quarter, SUMPRODUCT((months.q = k) * months.revenue))"
  sum: "=SUM(months.revenue)"
  average: "=AVERAGE(months.revenue)"
  max: "=MAX(months.revenue)"
  min: "=MIN(months.revenue)"
  count: "=COUNT(months.revenue)"
  median: "=MEDIAN(months.revenue)"
  mode: "=MODE(months.q)"
  geomean: "=GEOMEAN(months.revenue)"
  sumproduct: "=SUMPRODUCT(months.revenue, months.q)"
  var: "=VAR.S(months.revenue)"
  stdev: "=STDEV.P(months.revenue)"
  correl: "=CORREL(months.revenue, months.q)"
  slope: "=SLOPE(months.revenue, months.q)"
  intercept: "=INTERCEPT(months.revenue, months.q)"
"#;

        fn calculate(yaml: &str) -> crate::cli::commands::results::CalculationResult {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("model.yaml");
            std::fs::write(&path, yaml).unwrap();
            calculate_core(&path, true, None).unwrap()
        }

        fn column(
            result: &crate::cli::commands::results::CalculationResult,
            table: &str,
            name: &str,
        ) -> Vec<f64> {
            result.tables[table].values[name]
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect()
        }

        fn assert_close(got: &[f64], expected: &[f64], what: &str) {
            assert_eq!(got.len(), expected.len(), "{what}: {got:?}");
            for (g, e) in got.iter().zip(expected) {
                assert!(
                    (g - e).abs() <= 1e-12 * e.abs().max(1.0),
                    "{what}: {got:?}, expected {expected:?}"
                );
            }
        }

        #[test]
        fn each_function_reads_its_ranges_whole_and_its_criteria_in_the_row() {
            let result = calculate(MODEL);
            let slope: f64 = 50.0 / 2.8;
            let row = |v: f64| [v, v, v];
            for (name, expected) in [
                ("sumifs", [30.0, 70.0, 50.0]),
                ("sumifs_two", [10.0, 30.0, 50.0]),
                ("averageifs", [15.0, 35.0, 50.0]),
                ("maxifs", [20.0, 40.0, 50.0]),
                ("minifs", [10.0, 30.0, 50.0]),
                ("countifs", [2.0, 2.0, 1.0]),
                ("sumif", [30.0, 70.0, 50.0]),
                ("countif", [2.0, 2.0, 1.0]),
                ("averageif", [15.0, 35.0, 50.0]),
                // (n - 1) p and (n + 1) p into 10, 20, 30, 40, 50
                ("percentile", [20.0, 30.0, 40.0]),
                ("percentile_exc", [15.0, 30.0, 45.0]),
                ("quartile", [20.0, 30.0, 40.0]),
                (
                    "forecast",
                    [
                        slope.mul_add(1.0 - 1.8, 30.0),
                        slope.mul_add(2.0 - 1.8, 30.0),
                        slope.mul_add(3.0 - 1.8, 30.0),
                    ],
                ),
                ("with_let", [30.0, 70.0, 50.0]),
                ("sum", row(150.0)),
                ("average", row(30.0)),
                ("max", row(50.0)),
                ("min", row(10.0)),
                ("count", row(5.0)),
                ("median", row(30.0)),
                // 1 and 2 are both twice; the first met
                ("mode", row(1.0)),
                ("geomean", row(12_000_000f64.powf(0.2))),
                ("sumproduct", row(320.0)),
                ("var", row(250.0)),
                ("stdev", row(200f64.sqrt())),
                ("correl", row(50.0 / (2.8f64 * 1000.0).sqrt())),
                ("slope", row(slope)),
                ("intercept", row(slope.mul_add(-1.8, 30.0))),
            ] {
                assert_close(&column(&result, "quarters", name), &expected, name);
            }
        }

        #[test]
        fn a_column_reads_its_own_table_whole_and_several_arguments_stay_in_the_row() {
            let result = calculate(MODEL);
            let share: Vec<f64> = [10.0, 20.0, 30.0, 40.0, 50.0]
                .iter()
                .map(|r| r / 150.0)
                .collect();
            assert_close(&column(&result, "months", "share"), &share, "share");
            assert_close(
                &column(&result, "months", "rank"),
                &[5.0, 4.0, 3.0, 2.0, 1.0],
                "rank",
            );
            assert_close(
                &column(&result, "months", "clipped"),
                &[25.0, 25.0, 30.0, 40.0, 50.0],
                "clipped",
            );
            assert_close(
                &column(&result, "months", "weighted"),
                &[320.0; 5],
                "weighted",
            );
        }

        /// One table aggregating another of `rows` rows, `rows` times
        fn sumifs_model(rows: usize) -> String {
            let keys: Vec<String> = (0..rows).map(|i| (i % 50).to_string()).collect();
            let values: Vec<String> = (0..rows).map(|i| i.to_string()).collect();
            format!(
                "_forge_version: \"5.1.0\"\na:\n  k: [{keys}]\n  v: [{values}]\nb:\n  k: [{keys}]\n  total: \"=SUMIFS(a.v, a.k, k)\"\n",
                keys = keys.join(", "),
                values = values.join(", ")
            )
        }

        #[test]
        fn a_thousand_rows_aggregating_a_thousand_rows_take_under_a_second() {
            let start = std::time::Instant::now();
            let result = calculate(&sumifs_model(1_000));
            let took = start.elapsed();
            // Key 0 is in rows 0, 50, ..., 950: 0 + 50 + ... + 950 = 9,500
            assert_exact!(column(&result, "b", "total")[0], 9_500.0);
            assert!(took.as_secs_f64() < 1.0, "{took:?}");
        }

        /// ADR-058's target in every build. A wall-clock limit cannot hold in
        /// all of them (1.4 s in debug, 12 s under the coverage run beside
        /// 2,000 other tests, a few tenths in release), so the calculation is
        /// timed against a plain nested loop doing the same 25 million
        /// comparisons in the same process: build mode and load slow both
        /// alike. It takes about 7 times the loop in debug and in release
        /// alike (measured), so 100 times is a margin of 14 for a slow machine, and still fails for a
        /// calculation that does the work again for each cell.
        #[test]
        fn five_thousand_rows_aggregating_five_thousand_rows_stay_near_a_plain_loop() {
            let rows = 5_000_u64;
            let model = sumifs_model(5_000);
            let start = std::time::Instant::now();
            let mut by_loop = 0_u64;
            for row in 0..rows {
                for other in 0..rows {
                    if std::hint::black_box(other % 50) == row % 50 {
                        by_loop += other;
                    }
                }
            }
            let loop_took = start.elapsed();
            let start = std::time::Instant::now();
            let result = calculate(&model);
            let took = start.elapsed();
            assert_eq!(by_loop, 100 * 12_497_500);
            // Key 0 is in rows 0, 50, ..., 4,950: 50 * (0 + 99) * 100 / 2 = 247,500
            assert_exact!(column(&result, "b", "total")[0], 247_500.0);
            assert!(
                took < loop_took * 100,
                "{took:?} against a loop's {loop_took:?}"
            );
        }
    }

    mod range_arguments {
        //! F-ROW-FORMULA-RANGE-ARGUMENTS: every argument that Excel reads as a
        //! range is a whole column in a row formula (ADR-058's addendum of
        //! 2026-12-17). Each figure is the function's Excel page applied to
        //! the column by hand: n is 1, 2, 3, 4, its product 24; NPV(0.1, n)
        //! is 1/1.1 + 2/1.1^2 + 3/1.1^3 + 4/1.1^4 = 7.547981695239394 and
        //! IRR(c) of -10, 3, 4, 5 is 0.08896339469335 (both worked in Python
        //! from the definitions, IRR by bisection).

        use crate::cli::calculate_core;
        use serde_json::{json, Value};

        const NPV: f64 = 7.547_981_695_239_394;
        const IRR: f64 = 0.088_963_394_693_35;

        const MODEL: &str = r#"_forge_version: "5.1.0"
d:
  n: [1, 2, 3, 4]
  t: ["a", "b", "c", "d"]
  c: [-10, 3, 4, 5]
  share: "=n / PRODUCT(n)"
  large: "=LARGE(n, 1)"
  small: "=SMALL(n, 1)"
  counta: "=COUNTA(n)"
  rank: "=RANK(n, n)"
  rank_eq: "=RANK.EQ(n, n, 1)"
  npv: "=NPV(0.1, n)"
  irr: "=IRR(c)"
  joined: "=TEXTJOIN(\"-\", TRUE, t)"
  above_one: "=AND(n > 1)"
  any_above_three: "=OR(n > 3)"
  odd_above_two: "=XOR(n > 2)"
  shouted: "=CONCAT(t & \"!\")"
  flags: [true, true, false, true]
  all_flags: "=AND(flags)"
  compounded: "=PRODUCT(1 + n / 10)"
  per_row_product: "=PRODUCT(n, 2)"
  per_row_concat: "=CONCAT(t, \"!\")"
  per_row_and: "=AND(n > 1, n < 4)"
  per_row_npv: "=NPV(0.1, n, n)"
  per_row_counta: "=COUNTA(n, t)"
s:
  k: [1]
  counta: "=COUNTA(d.n)"
  product: "=PRODUCT(d.n)"
  large: "=LARGE(d.n, 1)"
  small: "=SMALL(d.n, 1)"
  rank: "=RANK(3, d.n)"
  and: "=AND(d.n)"
  or: "=OR(d.n)"
  xor: "=XOR(d.n)"
  npv: "=NPV(0.1, d.n)"
  irr: "=IRR(d.c)"
  mirr: "=MIRR(d.c, 0.1, 0.1)"
  concat: "=CONCAT(d.t)"
  textjoin: "=TEXTJOIN(\"-\", TRUE, d.t)"
"#;

        fn calculate() -> crate::cli::commands::results::CalculationResult {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("model.yaml");
            std::fs::write(&path, MODEL).unwrap();
            calculate_core(&path, true, None).unwrap()
        }

        fn close(got: &[Value], expected: &[f64], what: &str) {
            assert_eq!(got.len(), expected.len(), "{what}: {got:?}");
            for (g, e) in got.iter().zip(expected) {
                assert!(
                    g.as_f64()
                        .is_some_and(|g| (g - e).abs() <= 1e-9 * e.abs().max(1.0)),
                    "{what}: {got:?}, expected {expected:?}"
                );
            }
        }

        #[test]
        fn a_row_formula_reads_its_own_column_whole_where_excel_reads_a_range() {
            let result = calculate();
            let d = &result.tables["d"].values;
            close(
                &d["share"],
                &[1.0 / 24.0, 2.0 / 24.0, 3.0 / 24.0, 4.0 / 24.0],
                "share",
            );
            close(&d["large"], &[4.0; 4], "large");
            close(&d["small"], &[1.0; 4], "small");
            close(&d["counta"], &[4.0; 4], "counta");
            // Excel's RANK page: descending when order is left out
            close(&d["rank"], &[4.0, 3.0, 2.0, 1.0], "rank");
            close(&d["rank_eq"], &[1.0, 2.0, 3.0, 4.0], "rank_eq");
            close(&d["npv"], &[NPV; 4], "npv");
            close(&d["irr"], &[IRR; 4], "irr");
            assert_eq!(d["joined"], vec![json!("a-b-c-d"); 4]);
            // The maintainer's ruling (2026-12-17): in AND, OR, XOR and CONCAT
            // only a bare name is the whole column; an expression stays the
            // row's, as it was, so =AND(n > 1) tests each row
            assert_eq!(
                d["above_one"],
                [json!(false), json!(true), json!(true), json!(true)]
            );
            assert_eq!(
                d["any_above_three"],
                [json!(false), json!(false), json!(false), json!(true)]
            );
            assert_eq!(
                d["odd_above_two"],
                [json!(false), json!(false), json!(true), json!(true)]
            );
            assert_eq!(
                d["shouted"],
                [json!("a!"), json!("b!"), json!("c!"), json!("d!")]
            );
            // A bare name is the column: one FALSE among the flags
            assert_eq!(d["all_flags"], vec![json!(false); 4]);
            // PRODUCT, as SUM(revenue * q), reads a lone expression whole
            close(&d["compounded"], &[1.1 * 1.2 * 1.3 * 1.4; 4], "compounded");
        }

        /// With several arguments each is the row's value, as `=MAX(0, ebit)`
        /// is (ADR-058 decision 2): only a lone range argument is the column
        #[test]
        fn several_arguments_stay_in_the_row() {
            let result = calculate();
            let d = &result.tables["d"].values;
            close(
                &d["per_row_product"],
                &[2.0, 4.0, 6.0, 8.0],
                "per_row_product",
            );
            assert_eq!(
                d["per_row_concat"],
                [json!("a!"), json!("b!"), json!("c!"), json!("d!")]
            );
            assert_eq!(
                d["per_row_and"],
                [json!(false), json!(true), json!(true), json!(false)]
            );
            let npv: Vec<f64> = [1.0, 2.0, 3.0, 4.0]
                .iter()
                .map(|n| n / 1.1 + n / 1.21)
                .collect();
            close(&d["per_row_npv"], &npv, "per_row_npv");
            close(&d["per_row_counta"], &[2.0; 4], "per_row_counta");
        }

        #[test]
        fn a_one_row_table_reads_another_tables_column_whole() {
            let result = calculate();
            let s = &result.tables["s"].values;
            close(&s["counta"], &[4.0], "counta");
            close(&s["product"], &[24.0], "product");
            close(&s["large"], &[4.0], "large");
            close(&s["small"], &[1.0], "small");
            close(&s["rank"], &[2.0], "rank");
            assert_eq!(s["and"], [json!(true)]);
            assert_eq!(s["or"], [json!(true)]);
            // four TRUE: an even count
            assert_eq!(s["xor"], [json!(false)]);
            close(&s["npv"], &[NPV], "npv");
            close(&s["irr"], &[IRR], "irr");
            // MIRR at 10% both ways: ((3*1.1^2 + 4*1.1 + 5) / 10)^(1/3) - 1, in Python
            close(&s["mirr"], &[0.092_231_771_080_140_8], "mirr");
            assert_eq!(s["concat"], [json!("abcd")]);
            assert_eq!(s["textjoin"], [json!("a-b-c-d")]);
        }
    }

    mod blind_cases {
        //! F-ROW-FORMULA-RANGE-ARGUMENTS's blind cases (ADR-090): written by a
        //! fresh Sonnet 5.5 agent from the roadmap item and ADR-058's addendum
        //! alone, never the code, and put here as it wrote them. Each figure is
        //! the function's Excel page applied by hand, or Python (IRR, XIRR, XNPV
        //! and MIRR by bisection), given to as many decimals as the agent gave
        //! it. Where Excel's page gives an error, Forge refuses the model and
        //! names the column. Two were held as questions and settled by the
        //! maintainer's Excel (iOS, 2026-12-17): C05b, RANK(z, z, 1) of 0
        //! among 0, -2, 3, -2, is 3 (the agent wrote 2), as Forge gives; C46,
        //! NPV(0.1, t) over a column of text, is 0 (the agent was unsure
        //! between 0 and #VALUE!), as Forge gives.

        use crate::cli::calculate_core;

        enum Want {
            Numbers(&'static [&'static str]),
            Texts(&'static [&'static str]),
            Flags(&'static [bool]),
            /// Excel's error, which Forge gives by refusing the model
            Refused(&'static str),
        }

        /// (case, table, model with its column `out`, what `out` holds)
        const CASES: &[(&str, &str, &str, Want)] = &[
            ("C01", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=RANK(n, n)\"\n", Want::Numbers(&["4", "3", "2", "1"])),
            ("C02", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=RANK(n, n, 1)\"\n", Want::Numbers(&["1", "2", "3", "4"])),
            ("C03a", "d", "_forge_version: \"5.1.0\"\nd:\n  m: [5, 3, 5, 1]\n  out: \"=RANK(m, m)\"\n", Want::Numbers(&["1", "3", "1", "4"])),
            ("C03b", "d", "_forge_version: \"5.1.0\"\nd:\n  m: [5, 3, 5, 1]\n  out: \"=RANK(m, m, 1)\"\n", Want::Numbers(&["3", "2", "3", "1"])),
            ("C04", "d", "_forge_version: \"5.1.0\"\nd:\n  m: [7]\n  out: \"=RANK(m, m)\"\n", Want::Numbers(&["1"])),
            ("C05a", "d", "_forge_version: \"5.1.0\"\nd:\n  z: [0, -2, 3, -2]\n  out: \"=RANK(z, z)\"\n", Want::Numbers(&["2", "3", "1", "3"])),
            ("C05b", "d", "_forge_version: \"5.1.0\"\nd:\n  z: [0, -2, 3, -2]\n  out: \"=RANK(z, z, 1)\"\n", Want::Numbers(&["3", "1", "4", "1"])),
            ("C06", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=RANK(n + 10, n)\"\n", Want::Refused("#N/A")),
            ("C07", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=RANK.EQ(n, n)\"\n", Want::Numbers(&["4", "3", "2", "1"])),
            ("C08", "s", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\ns:\n  k: [3]\n  out: \"=RANK(k, d.n)\"\n", Want::Numbers(&["2"])),
            ("C09", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=LARGE(n, 1)\"\n", Want::Numbers(&["4", "4", "4", "4"])),
            ("C10", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=LARGE(n, n)\"\n", Want::Numbers(&["4", "3", "2", "1"])),
            ("C11", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=LARGE(n, 5)\"\n", Want::Refused("#NUM!")),
            ("C12a", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=SMALL(n, 2)\"\n", Want::Numbers(&["2", "2", "2", "2"])),
            ("C12b", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=SMALL(n, 0)\"\n", Want::Refused("#NUM!")),
            ("C13a", "d", "_forge_version: \"5.1.0\"\nd:\n  m: [5]\n  out: \"=LARGE(m, 1)\"\n", Want::Numbers(&["5"])),
            ("C13b", "d", "_forge_version: \"5.1.0\"\nd:\n  m: [5]\n  out: \"=LARGE(m, 2)\"\n", Want::Refused("#NUM!")),
            ("C14", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=SMALL(n, n)\"\n", Want::Numbers(&["1", "2", "3", "4"])),
            ("C15", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=LARGE(c, 2)\"\n", Want::Numbers(&["4", "4", "4", "4"])),
            ("C16", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=LARGE(t, 1)\"\n", Want::Refused("#NUM! (UNSURE)")),
            ("C17", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=n / PRODUCT(n)\"\n", Want::Numbers(&["0.041667", "0.083333", "0.125", "0.166667"])),
            ("C18", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=PRODUCT(n)\"\n", Want::Numbers(&["24", "24", "24", "24"])),
            ("C19a", "d", "_forge_version: \"5.1.0\"\nd:\n  z: [0, 2, 3]\n  out: \"=PRODUCT(z)\"\n", Want::Numbers(&["0", "0", "0"])),
            ("C19b", "d", "_forge_version: \"5.1.0\"\nd:\n  m: [-1, 2, 3]\n  out: \"=PRODUCT(m)\"\n", Want::Numbers(&["-6", "-6", "-6"])),
            ("C20", "d", "_forge_version: \"5.1.0\"\nd:\n  m: [9]\n  out: \"=PRODUCT(m)\"\n", Want::Numbers(&["9"])),
            ("C21", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=PRODUCT(n, 2)\"\n", Want::Numbers(&["2", "4", "6", "8"])),
            ("C22", "d", "_forge_version: \"5.1.0\"\nd:\n  t: [\"a\", \"b\"]\n  out: \"=PRODUCT(t)\"\n", Want::Numbers(&["0", "0"])),
            ("C23a", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=COUNTA(n)\"\n", Want::Numbers(&["4", "4", "4", "4"])),
            ("C23b", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=COUNTA(t)\"\n", Want::Numbers(&["4", "4", "4", "4"])),
            ("C24", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=COUNTA(n, t)\"\n", Want::Numbers(&["2", "2", "2", "2"])),
            ("C25a", "d", "_forge_version: \"5.1.0\"\nd:\n  b: [true, false, true]\n  out: \"=COUNTA(b)\"\n", Want::Numbers(&["3", "3", "3"])),
            ("C25b", "d", "_forge_version: \"5.1.0\"\nd:\n  m: [1]\n  out: \"=COUNTA(m)\"\n", Want::Numbers(&["1"])),
            ("C26and", "d", "_forge_version: \"5.1.0\"\nd:\n  b: [1, 1, 0, 1]\n  out: \"=AND(b)\"\n", Want::Flags(&[false, false, false, false])),
            ("C26or", "d", "_forge_version: \"5.1.0\"\nd:\n  b: [1, 1, 0, 1]\n  out: \"=OR(b)\"\n", Want::Flags(&[true, true, true, true])),
            ("C26xor", "d", "_forge_version: \"5.1.0\"\nd:\n  b: [1, 1, 0, 1]\n  out: \"=XOR(b)\"\n", Want::Flags(&[true, true, true, true])),
            ("C27and", "d", "_forge_version: \"5.1.0\"\nd:\n  a: [1, 1, 1, 1]\n  out: \"=AND(a)\"\n", Want::Flags(&[true, true, true, true])),
            ("C27or", "d", "_forge_version: \"5.1.0\"\nd:\n  a: [1, 1, 1, 1]\n  out: \"=OR(a)\"\n", Want::Flags(&[true, true, true, true])),
            ("C27xor", "d", "_forge_version: \"5.1.0\"\nd:\n  a: [1, 1, 1, 1]\n  out: \"=XOR(a)\"\n", Want::Flags(&[false, false, false, false])),
            ("C28and", "d", "_forge_version: \"5.1.0\"\nd:\n  z: [0, 0, 0, 0]\n  out: \"=AND(z)\"\n", Want::Flags(&[false, false, false, false])),
            ("C28or", "d", "_forge_version: \"5.1.0\"\nd:\n  z: [0, 0, 0, 0]\n  out: \"=OR(z)\"\n", Want::Flags(&[false, false, false, false])),
            ("C28xor", "d", "_forge_version: \"5.1.0\"\nd:\n  z: [0, 0, 0, 0]\n  out: \"=XOR(z)\"\n", Want::Flags(&[false, false, false, false])),
            ("C29and", "d", "_forge_version: \"5.1.0\"\nd:\n  p: [1]\n  out: \"=AND(p)\"\n", Want::Flags(&[true])),
            ("C29or", "d", "_forge_version: \"5.1.0\"\nd:\n  p: [1]\n  out: \"=OR(p)\"\n", Want::Flags(&[true])),
            ("C29xor", "d", "_forge_version: \"5.1.0\"\nd:\n  p: [1]\n  out: \"=XOR(p)\"\n", Want::Flags(&[true])),
            ("C30and", "d", "_forge_version: \"5.1.0\"\nd:\n  q: [true, false, true]\n  out: \"=AND(q)\"\n", Want::Flags(&[false, false, false])),
            ("C30or", "d", "_forge_version: \"5.1.0\"\nd:\n  q: [true, false, true]\n  out: \"=OR(q)\"\n", Want::Flags(&[true, true, true])),
            ("C30xor", "d", "_forge_version: \"5.1.0\"\nd:\n  q: [true, false, true]\n  out: \"=XOR(q)\"\n", Want::Flags(&[false, false, false])),
            ("C31", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=AND(t)\"\n", Want::Refused("#VALUE!")),
            ("C32a", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=AND(n > 1, n < 4)\"\n", Want::Flags(&[false, true, true, false])),
            ("C32b", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=OR(n < 2, n > 3)\"\n", Want::Flags(&[true, false, false, true])),
            ("C33a", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=CONCAT(t)\"\n", Want::Texts(&["abcd", "abcd", "abcd", "abcd"])),
            ("C33b", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=CONCAT(n)\"\n", Want::Texts(&["1234", "1234", "1234", "1234"])),
            ("C33c", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=CONCAT(c)\"\n", Want::Texts(&["-10345", "-10345", "-10345", "-10345"])),
            ("C34", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=CONCAT(t, \\\"!\\\")\"\n", Want::Texts(&["a!", "b!", "c!", "d!"])),
            ("C35a", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=TEXTJOIN(\\\"-\\\", TRUE, t)\"\n", Want::Texts(&["a-b-c-d", "a-b-c-d", "a-b-c-d", "a-b-c-d"])),
            ("C35b", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=TEXTJOIN(\\\", \\\", TRUE, n)\"\n", Want::Texts(&["1, 2, 3, 4", "1, 2, 3, 4", "1, 2, 3, 4", "1, 2, 3, 4"])),
            ("C36", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=TEXTJOIN(\\\"-\\\", TRUE, t, \\\"x\\\")\"\n", Want::Texts(&["a-x", "b-x", "c-x", "d-x"])),
            ("C37a", "d", "_forge_version: \"5.1.0\"\nd:\n  e: [\"a\", \"\", \"c\"]\n  out: \"=TEXTJOIN(\\\"-\\\", TRUE, e)\"\n", Want::Texts(&["a-c", "a-c", "a-c"])),
            ("C37b", "d", "_forge_version: \"5.1.0\"\nd:\n  e: [\"a\", \"\", \"c\"]\n  out: \"=TEXTJOIN(\\\"-\\\", FALSE, e)\"\n", Want::Texts(&["a--c", "a--c", "a--c"])),
            ("C38a", "d", "_forge_version: \"5.1.0\"\nd:\n  e: [\"a\"]\n  out: \"=TEXTJOIN(\\\"-\\\", TRUE, e)\"\n", Want::Texts(&["a"])),
            ("C38b", "d", "_forge_version: \"5.1.0\"\nd:\n  e: [\"a\"]\n  out: \"=CONCAT(e)\"\n", Want::Texts(&["a"])),
            ("C39", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=CONCATENATE(t)\"\n", Want::Texts(&["a", "b", "c", "d"])),
            ("C40", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=NPV(0.1, n)\"\n", Want::Numbers(&["7.5480", "7.5480", "7.5480", "7.5480"])),
            ("C41", "d", "_forge_version: \"5.1.0\"\nd:\n  m: [100]\n  out: \"=NPV(0.1, m)\"\n", Want::Numbers(&["90.9091"])),
            ("C42", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=NPV(0.1, c)\"\n", Want::Numbers(&["-0.1912", "-0.1912", "-0.1912", "-0.1912"])),
            ("C43", "d", "_forge_version: \"5.1.0\"\nd:\n  z: [0, 0]\n  out: \"=NPV(0.1, z)\"\n", Want::Numbers(&["0", "0"])),
            ("C44", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=NPV(0.1, n, n)\"\n", Want::Numbers(&["1.7355", "3.4711", "5.2066", "6.9421"])),
            ("C45", "s", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\ns:\n  k: [1]\n  out: \"=NPV(0.1, d.n)\"\n", Want::Numbers(&["7.5480"])),
            ("C46", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=NPV(0.1, t)\"\n", Want::Numbers(&["0", "0", "0", "0"])),
            ("C47", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=IRR(c)\"\n", Want::Numbers(&["0.088963", "0.088963", "0.088963", "0.088963"])),
            ("C48", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=IRR(n)\"\n", Want::Refused("#NUM!")),
            ("C49", "d", "_forge_version: \"5.1.0\"\nd:\n  m: [-10]\n  out: \"=IRR(m)\"\n", Want::Refused("#NUM!")),
            ("C50", "d", "_forge_version: \"5.1.0\"\nd:\n  f: [-100, 110]\n  out: \"=IRR(f)\"\n", Want::Numbers(&["0.1", "0.1"])),
            ("C51", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=IRR(c, 0.2)\"\n", Want::Numbers(&["0.088963", "0.088963", "0.088963", "0.088963"])),
            ("C52", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=MIRR(c, 0.1, 0.12)\"\n", Want::Numbers(&["0.098157", "0.098157", "0.098157", "0.098157"])),
            ("C53", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=MIRR(n, 0.1, 0.12)\"\n", Want::Refused("#DIV/0!")),
            ("C54", "x", "_forge_version: \"5.1.0\"\nx:\n  c: [-10, 3, 4, 5]\n  dt: [2024-01-01, 2024-07-01, 2025-01-01, 2025-07-01]\n  out: \"=XNPV(0.1, c, dt)\"\n", Want::Numbers(&["0.830662", "0.830662", "0.830662", "0.830662"])),
            ("C55", "x", "_forge_version: \"5.1.0\"\nx:\n  c: [-10, 3, 4, 5]\n  dt: [2024-01-01, 2024-07-01, 2025-01-01, 2025-07-01]\n  out: \"=XIRR(c, dt)\"\n", Want::Numbers(&["0.185838", "0.185838", "0.185838", "0.185838"])),
            ("C56", "x", "_forge_version: \"5.1.0\"\nx:\n  c: [1, 2, 3, 4]\n  dt: [2024-01-01, 2024-07-01, 2025-01-01, 2025-07-01]\n  out: \"=XIRR(c, dt)\"\n", Want::Refused("#NUM!")),
            ("C57a", "x", "_forge_version: \"5.1.0\"\nx:\n  c: [-100, 0, 0, 121]\n  dt: [2024-01-01, 2024-07-01, 2025-01-01, 2025-07-01]\n  out: \"=XIRR(c, dt)\"\n", Want::Numbers(&["0.135640", "0.135640", "0.135640", "0.135640"])),
            ("C57b", "x", "_forge_version: \"5.1.0\"\nx:\n  c: [-100, 0, 0, 121]\n  dt: [2024-01-01, 2024-07-01, 2025-01-01, 2025-07-01]\n  out: \"=XNPV(0.1, c, dt)\"\n", Want::Numbers(&["4.894579", "4.894579", "4.894579", "4.894579"])),
            ("C58", "s", "_forge_version: \"5.1.0\"\nx:\n  c: [-10, 3, 4, 5]\n  dt: [2024-01-01, 2024-07-01, 2025-01-01, 2025-07-01]\ns:\n  k: [1]\n  out: \"=XNPV(0.1, x.c, x.dt)\"\n", Want::Numbers(&["0.830662"])),
            ("C59", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=n / PRODUCT(n) + RANK(n, n)\"\n", Want::Numbers(&["4.041667", "3.083333", "2.125", "1.166667"])),
            ("C60", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=LARGE(n, RANK(n, n))\"\n", Want::Numbers(&["1", "2", "3", "4"])),
            ("C61", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=LARGE(n, n) - SMALL(n, n)\"\n", Want::Numbers(&["3", "1", "-1", "-3"])),
            ("C62", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=NPV(0.1, n) / COUNTA(n)\"\n", Want::Numbers(&["1.8870", "1.8870", "1.8870", "1.8870"])),
            ("C63", "d", "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2, 3, 4]\n  t: [\"a\", \"b\", \"c\", \"d\"]\n  c: [-10, 3, 4, 5]\n  out: \"=IF(AND(n > 1, n < 4), RANK(n, n, 1), 0)\"\n", Want::Numbers(&["0", "2", "3", "0"])),
        ];

        /// Whether `got` is `want` to the decimals `want` is written to
        fn agrees(got: f64, want: &str) -> bool {
            let decimals = want.split_once('.').map_or(0, |(_, d)| d.len());
            let want: f64 = want.parse().unwrap();
            let decimals = i32::try_from(decimals).unwrap();
            (got - want).abs() <= 0.5f64.mul_add(10f64.powi(-decimals), 1e-12)
        }

        fn check(table: &str, yaml: &str, want: &Want) -> Result<(), String> {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("model.yaml");
            std::fs::write(&path, yaml).unwrap();
            let result = calculate_core(&path, true, None);
            if let Want::Refused(error) = want {
                return match result {
                    Err(e) if e.to_string().contains(&format!("{table}.out")) => Ok(()),
                    Err(e) => Err(format!("{error}: refused, but not for out: {e}")),
                    Ok(r) => Err(format!(
                        "{error}: calculated {:?}",
                        r.tables[table].values["out"]
                    )),
                };
            }
            let result = result.map_err(|e| e.to_string())?;
            let got = &result.tables[table].values["out"];
            if holds(want, got) {
                Ok(())
            } else {
                Err(format!("got {got:?}"))
            }
        }

        /// Whether a calculated column is what a case wants; a refusal is
        /// never a column
        fn holds(want: &Want, got: &[serde_json::Value]) -> bool {
            match want {
                Want::Numbers(n) => {
                    got.len() == n.len()
                        && got
                            .iter()
                            .zip(*n)
                            .all(|(g, w)| g.as_f64().is_some_and(|g| agrees(g, w)))
                },
                Want::Texts(t) => {
                    got.len() == t.len() && got.iter().zip(*t).all(|(g, w)| g.as_str() == Some(w))
                },
                Want::Flags(b) => {
                    got.len() == b.len() && got.iter().zip(*b).all(|(g, w)| g.as_bool() == Some(*w))
                },
                Want::Refused(_) => false,
            }
        }

        /// Each case that does not agree, said with its id
        fn disagreements(cases: &[(&str, &str, &str, Want)]) -> Vec<String> {
            cases
                .iter()
                .filter_map(|(case, table, yaml, want)| {
                    check(table, yaml, want)
                        .err()
                        .map(|why| format!("{case}: {why}"))
                })
                .collect()
        }

        #[test]
        fn every_blind_case_agrees() {
            assert_eq!(disagreements(CASES), Vec::<String>::new());
        }

        /// How a disagreement is said, for each kind of case
        #[test]
        fn a_disagreement_says_what_forge_gave() {
            const OK: &str = "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2]\n  out: \"=n\"\n";
            const BAD: &str =
                "_forge_version: \"5.1.0\"\nd:\n  n: [1, 2]\n  out: \"=n\"\n  bad: \"=1 / 0\"\n";
            let cases = [
                ("a", "d", OK, Want::Numbers(&["1", "3"])),
                ("b", "d", OK, Want::Texts(&["1", "2"])),
                ("c", "d", OK, Want::Flags(&[true, true])),
                ("d", "d", BAD, Want::Refused("#DIV/0!")),
                ("e", "d", OK, Want::Refused("#N/A")),
                ("f", "d", OK, Want::Numbers(&["1", "2"])),
                ("g", "d", BAD, Want::Numbers(&["1", "2"])),
            ];
            let said = disagreements(&cases);
            assert_eq!(said.len(), 6, "{said:?}");
            assert!(
                said[0].starts_with("a: got [Number(1.0), Number(2.0)]"),
                "{}",
                said[0]
            );
            assert!(said[1].starts_with("b: got"), "{}", said[1]);
            assert!(said[2].starts_with("c: got"), "{}", said[2]);
            assert!(
                said[3].starts_with("d: #DIV/0!: refused, but not for out"),
                "{}",
                said[3]
            );
            assert!(
                said[4].starts_with("e: #N/A: calculated [Number(1.0), Number(2.0)]"),
                "{}",
                said[4]
            );
            assert!(!holds(&Want::Refused("#N/A"), &[]));
            assert!(said[5].contains("d.bad"), "{}", said[5]);
        }
    }
}
