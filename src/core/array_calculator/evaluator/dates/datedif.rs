//! Date difference and fraction functions: DATEDIF, DAYS360, YEARFRAC, TIME

use super::{
    date_argument, date_of, evaluate, require_args, Datelike, EvalContext, EvalError, Expr, Value,
};
use crate::core::array_calculator::evaluator::{day_count, number_or};
use crate::core::precision;

use super::require_args_range;
use num_traits::ToPrimitive;

/// Try to evaluate a date difference function.
pub fn try_evaluate(
    name: &str,
    args: &[Expr],
    ctx: &EvalContext,
) -> Result<Option<Value>, EvalError> {
    let result = match name {
        "DATEDIF" => eval_datedif(name, args, ctx)?,
        "DAYS360" => eval_days360(name, args, ctx)?,
        "YEARFRAC" => eval_yearfrac(name, args, ctx)?,
        "TIME" => eval_time(name, args, ctx)?,
        _ => return Ok(None),
    };

    Ok(Some(result))
}

/// Evaluate `DATEDIF`.
fn eval_datedif(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args(name, args, 3)?;
    let start = evaluate(&args[0], ctx)?;
    let end = evaluate(&args[1], ctx)?;
    let unit = evaluate(&args[2], ctx)?.as_text().to_uppercase();

    let start_date = date_of(&start)?;
    let end_date = date_of(&end)?;
    if start_date > end_date {
        return Err(EvalError::new(
            "#NUM!: DATEDIF: the start date is after the end date",
        ));
    }

    let result = match unit.as_str() {
        "D" => precision::whole((end_date - start_date).num_days()),
        "M" => {
            // Complete months between dates
            // (whole numbers, exact as floats)
            let years = f64::from(end_date.year() - start_date.year());
            let months = f64::from(end_date.month()) - f64::from(start_date.month());
            let mut total_months = years.mul_add(12.0, months);
            // Adjust if end day < start day (incomplete month)
            if end_date.day() < start_date.day() {
                total_months -= 1.0;
            }
            total_months.max(0.0)
        },
        "Y" => {
            // Complete years between dates
            let mut years = end_date.year() - start_date.year();
            // Check if we've reached the anniversary date
            if end_date.month() < start_date.month()
                || (end_date.month() == start_date.month() && end_date.day() < start_date.day())
            {
                years -= 1;
            }
            f64::from(years.max(0))
        },
        "MD" => {
            // Days between dates, ignoring months and years
            let mut day_diff = f64::from(end_date.day()) - f64::from(start_date.day());
            if day_diff < 0.0 {
                // Get days in the previous month
                let prev_month_date = if end_date.month() == 1 {
                    chrono::NaiveDate::from_ymd_opt(end_date.year() - 1, 12, 1)
                } else {
                    chrono::NaiveDate::from_ymd_opt(end_date.year(), end_date.month() - 1, 1)
                };
                let days_in_prev_month = prev_month_date
                    .and_then(|d| {
                        d.checked_add_months(chrono::Months::new(1))
                            .and_then(|next| next.pred_opt())
                    })
                    .map_or(30.0, |d| f64::from(d.day()));
                day_diff += days_in_prev_month;
            }
            day_diff
        },
        "YM" => {
            // Months between dates, ignoring years
            let mut month_diff = f64::from(end_date.month()) - f64::from(start_date.month());
            // An incomplete last month does not count, also across a year
            // end: 30 January to 1 January is 11 months
            if end_date.day() < start_date.day() {
                month_diff -= 1.0;
            }
            month_diff.rem_euclid(12.0)
        },
        "YD" => {
            // Days between dates, ignoring years
            use chrono::NaiveDate;

            // Find the most recent anniversary of start_date before or on end_date
            let anniversary_year = if end_date.month() > start_date.month()
                || (end_date.month() == start_date.month() && end_date.day() >= start_date.day())
            {
                end_date.year()
            } else {
                end_date.year() - 1
            };

            // Handle Feb 29 -> Feb 28 for non-leap years
            let anniversary = if start_date.month() == 2 && start_date.day() == 29 {
                NaiveDate::from_ymd_opt(anniversary_year, 2, 29)
                    .or_else(|| NaiveDate::from_ymd_opt(anniversary_year, 2, 28))
            } else {
                NaiveDate::from_ymd_opt(anniversary_year, start_date.month(), start_date.day())
            }
            // Every year has the start's month and day but 29 February, which
            // falls back to the 28th above
            .expect("the anniversary is a day of the year");

            precision::whole((end_date - anniversary).num_days())
        },
        _ => return Err(EvalError::new(format!("DATEDIF: unknown unit '{unit}'"))),
    };
    Ok(Value::Number(result))
}

/// Evaluate `YEARFRAC`.
fn eval_yearfrac(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args_range(name, args, 2, 3)?;
    let start = date_argument(&args[0], ctx)?;
    let end = date_argument(&args[1], ctx)?;
    let basis = if args.len() > 2 {
        number_or(&args[2], ctx, 0.0)?
    } else {
        0.0
    };
    let basis = day_count::Basis::from_number(basis, "YEARFRAC")?;
    Ok(Value::Number(day_count::yearfrac(start, end, basis)))
}

/// Evaluate `DAYS360(start, end, [method])`: FALSE or left out is the US
/// method, TRUE the European one.
fn eval_days360(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args_range(name, args, 2, 3)?;
    let start = date_argument(&args[0], ctx)?;
    let end = date_argument(&args[1], ctx)?;
    // Left out, or an empty cell (ADR-059), is FALSE: the US method
    let european = match args
        .get(2)
        .map(|method| evaluate(method, ctx))
        .transpose()?
    {
        None | Some(Value::Null) => false,
        // A date is its day number, which is TRUE
        Some(method) => method.argument_flag().map_err(|e| EvalError {
            message: "#VALUE!: DAYS360's method must be TRUE (European) or FALSE (US)".to_string(),
            ..e
        })?,
    };
    Ok(Value::Number(day_count::days360(start, end, european)))
}

/// Evaluate `TIME`.
fn eval_time(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args(name, args, 3)?;
    let hour = evaluate(&args[0], ctx)?.number_for("TIME: hour must be a number")?;
    let minute = evaluate(&args[1], ctx)?.number_for("TIME: minute must be a number")?;
    let second = evaluate(&args[2], ctx)?.number_for("TIME: second must be a number")?;

    // A fraction of a day, as Excel gives: each part cut to a whole
    // number, and past 24 hours it starts the day again (TIME(27, 0,
    // 0) is TIME(3, 0, 0)); a negative time is #NUM!
    let seconds = |part: f64, size: i64| part.to_i32().map(|n| i64::from(n) * size);
    let Some(total_seconds) = seconds(hour, 3600)
        .zip(seconds(minute, 60))
        .zip(seconds(second, 1))
        .map(|((h, m), s)| h + m + s)
    else {
        return Err(EvalError::new(format!(
            "#NUM!: TIME({hour}, {minute}, {second}) is past every time"
        )));
    };
    if total_seconds < 0 {
        return Err(EvalError::new(format!(
            "#NUM!: TIME({hour}, {minute}, {second}) is before midnight"
        )));
    }
    Ok(Value::Number(
        u32::try_from(total_seconds % 86_400).map_or(0.0, f64::from) / 86400.0,
    ))
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::eval;
    use super::super::{EvalContext, Value};
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{ParsedModel, Variable};

    /// A date as DAYS360's method is its day number, which is not 0, so TRUE:
    /// the European 75 days, not the 76 of FALSE (`LibreOffice` 26.2)
    #[test]
    fn a_date_as_the_method_is_true() {
        for (method, days) in [
            ("\"2024-01-15\"", 75.0),
            ("DATE(2024,1,15)", 75.0),
            ("FALSE", 76.0),
        ] {
            let formula = format!("DAYS360(DATE(2024,1,15), DATE(2024,3,31), {method})");
            crate::core::array_calculator::evaluator::tests::is_exactly(&formula, days);
        }
    }

    #[test]
    fn test_datedif() {
        let ctx = EvalContext::new();
        // Days between Jan 1 and Jan 31 = 30
        assert_eq!(
            eval("DATEDIF(\"2024-01-01\", \"2024-01-31\", \"D\")", &ctx).unwrap(),
            Value::Number(30.0)
        );
    }

    #[test]
    fn test_datedif_all_units() {
        let ctx = EvalContext::new();
        // Test M (months)
        assert_eq!(
            eval("DATEDIF(\"2024-01-15\", \"2024-06-20\", \"M\")", &ctx).unwrap(),
            Value::Number(5.0)
        );
        // Test Y (years)
        assert_eq!(
            eval("DATEDIF(\"2022-01-01\", \"2024-01-01\", \"Y\")", &ctx).unwrap(),
            Value::Number(2.0)
        );
        // Test MD (day difference ignoring months)
        assert_eq!(
            eval("DATEDIF(\"2024-01-10\", \"2024-02-15\", \"MD\")", &ctx).unwrap(),
            Value::Number(5.0)
        );
        // Test YM (month difference ignoring years)
        assert_eq!(
            eval("DATEDIF(\"2022-03-01\", \"2024-08-01\", \"YM\")", &ctx).unwrap(),
            Value::Number(5.0)
        );
        // Test YD (day difference ignoring years)
        assert_eq!(
            eval("DATEDIF(\"2022-01-01\", \"2024-02-01\", \"YD\")", &ctx).unwrap(),
            Value::Number(31.0)
        );
    }

    #[test]
    fn test_datedif_negative_day_diff() {
        let ctx = EvalContext::new();
        // MD where end day < start day (uses actual days in previous month)
        assert_eq!(
            eval("DATEDIF(\"2024-01-20\", \"2024-02-10\", \"MD\")", &ctx).unwrap(),
            Value::Number(21.0)
        );
    }

    #[test]
    fn test_datedif_negative_month_diff() {
        let ctx = EvalContext::new();
        // YM where end month < start month
        assert_eq!(
            eval("DATEDIF(\"2022-10-01\", \"2024-03-01\", \"YM\")", &ctx).unwrap(),
            Value::Number(5.0)
        );
    }

    #[test]
    fn test_datedif_unknown_unit() {
        let ctx = EvalContext::new();
        let result = eval("DATEDIF(\"2024-01-01\", \"2024-12-31\", \"X\")", &ctx);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("unknown unit"));
    }

    #[test]
    fn test_yearfrac_all_bases() {
        use super::super::super::tests::{near, number};
        // 182 days from 1 January to 1 July 2024, a leap year; 180 days by 30/360
        for (basis, expected) in [
            ("", 0.5),
            (", 0", 0.5),
            (", 1", 182.0 / 366.0),
            (", 2", 182.0 / 360.0),
            (", 3", 182.0 / 365.0),
            (", 4", 0.5),
        ] {
            let got = number(&format!("YEARFRAC(\"2024-01-01\", \"2024-07-01\"{basis})"));
            assert!(near(got, expected), "basis{basis}: {got}");
        }
    }

    #[test]
    fn an_error_in_any_argument_is_the_error() {
        use super::super::super::tests::each_argument;
        let (start, end) = ("\"2024-01-01\"", "\"2024-07-01\"");
        let no_date = Some("Invalid date format");
        each_argument("YEARFRAC", &[(start, no_date), (end, no_date), ("1", None)]);
        each_argument(
            "DAYS360",
            &[(start, no_date), (end, no_date), ("TRUE", None)],
        );
        each_argument("TIME", &[("1", None), ("2", None), ("3", None)]);
    }

    #[test]
    fn days360_takes_the_us_or_the_european_method() {
        use super::super::super::tests::number;
        let (start, end) = ("DATE(2011, 2, 28)", "DATE(2011, 3, 31)");
        for (method, expected) in [
            ("", 30.0),
            (", FALSE", 30.0),
            (", TRUE", 32.0),
            (", 1", 32.0),
        ] {
            let got = number(&format!("DAYS360({start}, {end}{method})"));
            assert_eq!(got.to_bits(), f64::to_bits(expected), "method{method}");
        }
        let mut ctx = EvalContext::new();
        ctx.scalars.insert("blank".into(), Value::Null);
        let empty = eval(&format!("DAYS360({start}, {end}, blank)"), &ctx);
        assert_eq!(
            empty.ok(),
            Some(Value::Number(30.0)),
            "an empty cell is FALSE"
        );
        let refused = eval(
            &format!("DAYS360({start}, {end}, \"x\")"),
            &EvalContext::new(),
        );
        assert!(refused.unwrap_err().message.contains("DAYS360's method"));
    }

    #[test]
    fn test_yearfrac_unknown_basis() {
        let ctx = EvalContext::new();
        let result = eval("YEARFRAC(\"2024-01-01\", \"2024-07-01\", 5)", &ctx);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("basis must be 0, 1, 2, 3 or 4"));
    }

    #[test]
    fn test_time() {
        let ctx = EvalContext::new();
        // TIME(12, 0, 0) = 0.5 (noon is half a day)
        assert_eq!(eval("TIME(12, 0, 0)", &ctx).unwrap(), Value::Number(0.5));
    }

    #[test]
    fn test_datedif_function_basic() {
        let mut model = ParsedModel::new();

        model.add_scalar(
            "years_diff".to_string(),
            Variable::new(
                "years_diff".to_string(),
                None,
                Some("=DATEDIF(\"2024-01-15\", \"2025-01-15\", \"Y\")".to_string()),
            ),
        );
        model.add_scalar(
            "months_diff".to_string(),
            Variable::new(
                "months_diff".to_string(),
                None,
                Some("=DATEDIF(\"2024-01-15\", \"2025-01-15\", \"M\")".to_string()),
            ),
        );

        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");

        let years = result.scalars.get("years_diff").unwrap().value.unwrap();
        assert_exact!(years, 1.0);

        let months = result.scalars.get("months_diff").unwrap().value.unwrap();
        assert_exact!(months, 12.0);
    }

    #[test]
    fn test_datedif_yd_unit() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "diff".to_string(),
            Variable::new(
                "diff".to_string(),
                None,
                Some("=DATEDIF(DATE(2024,1,1), DATE(2024,3,1), \"YD\")".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        let diff = result.scalars.get("diff").unwrap().value.unwrap();
        assert!((diff - 60.0).abs() < 1.0);
    }

    #[test]
    fn test_time_function_datedif() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "noon".to_string(),
            Variable::new(
                "noon".to_string(),
                None,
                Some("=TIME(12, 0, 0)".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        let noon_val = result.scalars.get("noon").unwrap().value.unwrap();
        assert!((noon_val - 0.5).abs() < 0.001);
    }

    /// An hour, minute or second is cut to a whole number (TIME(1.9, 0, 0)
    /// is 1:00, as in Excel; Gnumeric keeps the fraction). Their sum was an
    /// i32, which a million hours overflowed: Gnumeric gives the time of day
    /// it lands on. One no i32 holds is #NUM!, as in Excel (whose hours stop
    /// at 32767).
    #[test]
    fn a_time_counts_whole_parts_past_any_day() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("TIME(1.9, 0, 0)", 3_600.0 / 86_400.0);
        h::is_exactly("TIME(1000000, 0, 0)", 57_600.0 / 86_400.0);
        h::is_exactly("TIME(0, 0, 2147483647)", 11_647.0 / 86_400.0);
        h::fails_with("TIME(1E+10, 0, 0)", "#NUM!");
        h::fails_with("TIME(0, -1E+10, 0)", "#NUM!");
        h::fails_with("TIME(0, 0, -1)", "before midnight");
    }

    /// Text where a number goes, or an argument that is an error, is an error
    #[test]
    fn an_argument_that_is_no_number_fails() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::fails_with("TIME(\"x\", 0, 0)", "hour must be a number");
        h::fails_with("TIME(0, \"x\", 0)", "minute must be a number");
        h::fails_with("TIME(0, 0, \"x\")", "second must be a number");
        // An incomplete last month does not count (M), also across a year end (YM)
        h::is_exactly("DATEDIF(\"2020-01-31\", \"2020-03-01\", \"M\")", 1.0);
        h::is_exactly("DATEDIF(\"2020-01-30\", \"2021-01-01\", \"YM\")", 11.0);
    }

    /// An error in an argument is passed on, text that is no date is
    /// refused, and the start must not be after the end
    #[test]
    fn each_argument_is_checked() {
        use crate::core::array_calculator::evaluator::tests::{each_argument, fails_with};
        each_argument(
            "DATEDIF",
            &[
                ("\"2020-01-01\"", Some("Invalid date format")),
                ("\"2021-06-01\"", Some("Invalid date format")),
                ("\"D\"", None),
            ],
        );
        fails_with(
            "DATEDIF(\"2021-01-01\", \"2020-01-01\", \"D\")",
            "#NUM!: DATEDIF: the start date is after the end date",
        );
    }

    /// Before the anniversary a year is not complete, and the days since
    /// the last anniversary or the last month's day count across the turn
    /// of a year (`LibreOffice` Calc 24.2 gives each of these). From 29
    /// February the anniversary in a year without one is 28 February, as in
    /// Excel (`edge_excel_checks.yaml`), where `LibreOffice` takes 1 March
    #[test]
    fn anniversaries() {
        use crate::core::array_calculator::evaluator::tests as h;
        let datedif = |start: &str, end: &str, unit: &str| {
            h::number(&format!("DATEDIF(\"{start}\", \"{end}\", \"{unit}\")"))
        };
        assert_exact!(datedif("2020-06-15", "2023-03-01", "Y"), 2.0);
        assert_exact!(datedif("2022-12-20", "2023-01-05", "MD"), 16.0);
        assert_exact!(datedif("2020-03-10", "2023-03-15", "YD"), 5.0);
        assert_exact!(datedif("2020-06-15", "2023-03-01", "YD"), 259.0);
        assert_exact!(datedif("2020-02-29", "2024-03-01", "YD"), 1.0);
        assert_exact!(datedif("2020-02-29", "2023-03-01", "YD"), 1.0);
    }

    /// A DATE before 1900-03-01 is Excel's serial, whose day 1 is 1900-01-01
    /// (#833), and DAYS360 read it as the days since 1899-12-30, a day early:
    /// `DAYS360(DATE(2028,6,3), DATE(1900,2,27), FALSE)` was -46177. By hand,
    /// 30/360: (1900 - 2028) * 360 + (2 - 6) * 30 + (27 - 3) = -46176, as
    /// `LibreOffice` and Gnumeric give (the Validation sweep, seed 202651,
    /// `days360_202651_9`). The European method, by hand: 31 December is the
    /// 30th, (1900 - 2000) * 360 + (2 - 12) * 30 + (27 - 30) = -36303, and
    /// from 28 February 1900, (2020 - 1900) * 360 + (11 - 2) * 30 + (6 - 28)
    /// = 43448 (both engines, `days360_202651_101` and `_68`).
    #[test]
    fn days360_reads_a_date_before_march_1900_as_its_day() {
        use super::super::super::tests::is_exactly;
        is_exactly("DAYS360(DATE(2028,6,3),DATE(1900,2,27),FALSE)", -46176.0);
        is_exactly("DAYS360(DATE(2000,12,31),DATE(1900,2,27),TRUE)", -36303.0);
        is_exactly("DAYS360(DATE(1900,2,28),DATE(2020,11,6),TRUE)", 43448.0);
        // E-DAYS360-BEFORE-MARCH-1900 (the audit lane): 120 years of 360,
        // January against February -30, day 31 as 30 against 28 +2, so
        // -43172 (LibreOffice 26.2 -43172); Forge gave -43173
        is_exactly("DAYS360(DATE(2020,1,31),DATE(1900,2,28))", -43172.0);
        // DATEDIF's months and years read the same days: 1900-01-31 to
        // 1900-03-31 is two whole months, 1900-01-01 to 1901-01-01 a year,
        // and 15 January to 10 February 1900 is 26 days past a month (16
        // days to the end of January, then 10)
        is_exactly("DATEDIF(DATE(1900,1,31),DATE(1900,3,31),\"M\")", 2.0);
        is_exactly("DATEDIF(DATE(1900,1,1),DATE(1901,1,1),\"Y\")", 1.0);
        is_exactly("DATEDIF(DATE(1900,1,15),DATE(1900,2,10),\"MD\")", 26.0);
    }
}
