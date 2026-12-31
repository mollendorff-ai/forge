//! Forge's own functions that Excel does not have (`VARIANCE`,
//! `VARIANCE_PCT`, `VARIANCE_STATUS`, `BREAKEVEN_UNITS`, `BREAKEVEN_REVENUE`),
//! written to the workbook as the Excel expression that computes the same.

use crate::core::array_calculator::tokenizer::Token;

/// Forge's own functions that are written to Excel as an expression.
pub(super) const FORGE_FUNCTIONS: [&str; 5] = [
    "VARIANCE",
    "VARIANCE_PCT",
    "VARIANCE_STATUS",
    "BREAKEVEN_UNITS",
    "BREAKEVEN_REVENUE",
];

/// The Excel expression for one of [`FORGE_FUNCTIONS`], from its translated
/// arguments. Each computes what Forge computes; where Forge returns an error
/// (a margin of zero or less), Excel returns #N/A. `third` is the third
/// argument's tokens, for `VARIANCE_STATUS`, whose meaning depends on its type.
pub(super) fn forge_function(
    name: &str,
    args: &[String],
    third: Option<&[Token]>,
) -> Result<String, String> {
    let upper = name.to_uppercase();
    let want = |n: usize| {
        if args.len() == n {
            Ok(())
        } else {
            Err(format!("{name} takes {n} arguments, not {}", args.len()))
        }
    };
    let a = |k: usize| format!("({})", args[k]);
    Ok(match upper.as_str() {
        "VARIANCE" => {
            want(2)?;
            format!("({} - {})", a(0), a(1))
        },
        "VARIANCE_PCT" => {
            want(2)?;
            format!("(({} - {}) / ABS{})", a(0), a(1), a(1))
        },
        "BREAKEVEN_UNITS" => {
            want(3)?;
            let margin = format!("({} - {})", a(1), a(2));
            format!("IF({margin} <= 0, NA(), {} / {margin})", a(0))
        },
        "BREAKEVEN_REVENUE" => {
            want(2)?;
            format!("IF(OR({r} <= 0, {r} > 1), NA(), {} / {r})", a(0), r = a(1))
        },
        // VARIANCE_STATUS, the last of FORGE_FUNCTIONS: it is only ever
        // called with one of them
        _ => {
            if !(2..=3).contains(&args.len()) {
                return Err(format!("{name} takes 2 or 3 arguments, not {}", args.len()));
            }
            // A number is the threshold, the text "cost" flips the sign and
            // "revenue" is the default; only a literal says which it is
            let (threshold, is_cost) = match third {
                None => ("0.01".to_string(), false),
                Some([Token::Text(t)]) if t.eq_ignore_ascii_case("cost") => {
                    ("0.01".to_string(), true)
                },
                Some([Token::Text(t)]) if t.eq_ignore_ascii_case("revenue") => {
                    ("0.01".to_string(), false)
                },
                Some([Token::Number(_)] | [Token::Operator(_), Token::Number(_)]) => {
                    (a(2), false)
                },
                Some(_) => {
                    return Err(format!(
                        "{name}: the third argument must be a number, \"cost\" or \"revenue\" written in the formula"
                    ))
                },
            };
            let (better, worse) = if is_cost { ("-1", "1") } else { ("1", "-1") };
            let pct = format!("(({} - {}) / ABS{})", a(0), a(1), a(1));
            format!(
                "IF({b} = 0, SIGN{x}, IF(ABS({pct}) <= {threshold}, 0, IF({pct} > 0, {better}, {worse})))",
                b = a(1),
                x = a(0),
            )
        },
    })
}

#[cfg(test)]
mod tests {
    use super::super::{Context, WorkbookRefs};

    /// A table `projections` (revenue, `total_profit`, year in columns A, B,
    /// C), translated in its third row
    fn row(f: &str) -> Result<String, String> {
        let columns = ["revenue", "total_profit", "year"]
            .map(String::from)
            .to_vec();
        WorkbookRefs::new([("projections", columns, 3)], ["assumptions.growth"])
            .to_excel(
                f,
                Context::Row {
                    table: "projections",
                    row: 3,
                },
            )
            .map(|t| t.formula)
    }

    #[test]
    fn forge_functions_with_the_wrong_arguments_are_refused() {
        for (f, error) in [
            ("=VARIANCE(revenue)", "VARIANCE takes 2 arguments, not 1"),
            (
                "=VARIANCE_PCT(revenue)",
                "VARIANCE_PCT takes 2 arguments, not 1",
            ),
            (
                "=BREAKEVEN_UNITS(revenue, 1)",
                "BREAKEVEN_UNITS takes 3 arguments, not 2",
            ),
            (
                "=BREAKEVEN_REVENUE(revenue)",
                "BREAKEVEN_REVENUE takes 2 arguments, not 1",
            ),
            (
                "=VARIANCE_STATUS(revenue)",
                "VARIANCE_STATUS takes 2 or 3 arguments, not 1",
            ),
            (
                "=VARIANCE_STATUS(revenue, 2, \"costs\")",
                "VARIANCE_STATUS: the third argument must be a number, \"cost\" or \"revenue\" written in the formula",
            ),
            (
                "=VARIANCE_STATUS(revenue, 2, \"0.5\")",
                "VARIANCE_STATUS: the third argument must be a number, \"cost\" or \"revenue\" written in the formula",
            ),
            (
                "=VARIANCE_STATUS(revenue, 2, TRUE)",
                "VARIANCE_STATUS: the third argument must be a number, \"cost\" or \"revenue\" written in the formula",
            ),
            ("=VARIANCE(revenue, 2", "VARIANCE: missing )"),
            ("=VARIANCE(revenue, )", "VARIANCE: an argument is empty"),
            ("=VARIANCE(nothing, 1)", "unknown name 'nothing'"),
        ] {
            assert_eq!(row(f), Err(error.to_string()), "{f}");
        }
    }

    #[test]
    fn variance_status_revenue_is_the_default_written_out() {
        assert_eq!(
            row("=VARIANCE_STATUS(revenue, 2, \"Revenue\")").unwrap(),
            row("=VARIANCE_STATUS(revenue, 2)").unwrap()
        );
        assert_eq!(
            row("=VARIANCE_STATUS(revenue, 2, \"COST\")").unwrap(),
            row("=VARIANCE_STATUS(revenue, 2, \"cost\")").unwrap()
        );
    }

    #[test]
    fn variance_status_without_a_threshold_uses_one_percent() {
        assert_eq!(
            row("=VARIANCE_STATUS(revenue, 2)").unwrap(),
            "=IF((2) = 0, SIGN(A3), IF(ABS((((A3) - (2)) / ABS(2))) <= 0.01, 0, \
             IF((((A3) - (2)) / ABS(2)) > 0, 1, -1)))"
        );
    }

    /// Forge's own functions become the Excel expression that computes the
    /// same (forge-e2e-gnumeric recalculates each one in Gnumeric).
    #[test]
    fn forge_functions_as_excel_expressions() {
        for (forge, excel) in [
            ("=VARIANCE(revenue, 100)", "=((A3) - (100))"),
            ("=VARIANCE_PCT(revenue, year)", "=(((A3) - (C3)) / ABS(C3))"),
            (
                "=BREAKEVEN_UNITS(1000, revenue, 20)",
                "=IF(((A3) - (20)) <= 0, NA(), (1000) / ((A3) - (20)))",
            ),
            (
                "=BREAKEVEN_REVENUE(1000, 0.4)",
                "=IF(OR((0.4) <= 0, (0.4) > 1), NA(), (1000) / (0.4))",
            ),
            (
                "=VARIANCE_STATUS(revenue, 100, \"cost\")",
                "=IF((100) = 0, SIGN(A3), IF(ABS((((A3) - (100)) / ABS(100))) <= 0.01, 0, IF((((A3) - (100)) / ABS(100)) > 0, -1, 1)))",
            ),
            (
                "=VARIANCE_STATUS(revenue, 100, 0.05)",
                "=IF((100) = 0, SIGN(A3), IF(ABS((((A3) - (100)) / ABS(100))) <= (0.05), 0, IF((((A3) - (100)) / ABS(100)) > 0, 1, -1)))",
            ),
            (
                "=VARIANCE_STATUS(revenue, 100, -0.05)",
                "=IF((100) = 0, SIGN(A3), IF(ABS((((A3) - (100)) / ABS(100))) <= (-0.05), 0, IF((((A3) - (100)) / ABS(100)) > 0, 1, -1)))",
            ),
            (
                "=ROUND(VARIANCE(MAX(revenue, 1), 2) * 3, 0)",
                "=ROUND(((MAX(A3, 1)) - (2)) * 3, 0)",
            ),
        ] {
            assert_eq!(row(forge).unwrap(), excel, "{forge}");
        }
        assert!(row("=VARIANCE(revenue)").unwrap_err().contains("takes 2"));
        assert!(row("=VARIANCE_STATUS(revenue, 100, year)")
            .unwrap_err()
            .contains("number, \"cost\" or \"revenue\""));
    }
}
