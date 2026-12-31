//! Date arithmetic and extraction functions: YEAR, MONTH, DAY, DATE, EDATE, EOMONTH, DAYS

use crate::core::precision;
use chrono::{Days, Months, NaiveDate};
use num_traits::ToPrimitive;

use super::{
    date_of, day_value, evaluate, require_args, Datelike, EvalContext, EvalError, Expr, Value,
};

/// Try to evaluate a date arithmetic function.
pub fn try_evaluate(
    name: &str,
    args: &[Expr],
    ctx: &EvalContext,
) -> Result<Option<Value>, EvalError> {
    let result = match name {
        "YEAR" => eval_year(name, args, ctx)?,
        "MONTH" => eval_month(name, args, ctx)?,
        "DAY" => eval_day(name, args, ctx)?,
        "DATE" => eval_date(name, args, ctx)?,
        "EDATE" => eval_edate(name, args, ctx)?,
        "EOMONTH" => eval_eomonth(name, args, ctx)?,
        "DAYS" => eval_days(name, args, ctx)?,
        _ => return Ok(None),
    };

    Ok(Some(result))
}

/// Evaluate `YEAR`.
fn eval_year(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args(name, args, 1)?;
    let val = evaluate(&args[0], ctx)?;
    Ok(Value::Number(f64::from(date_parts(&val)?.0)))
}

/// Evaluate `MONTH`.
fn eval_month(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args(name, args, 1)?;
    let val = evaluate(&args[0], ctx)?;
    Ok(Value::Number(f64::from(date_parts(&val)?.1)))
}

/// Evaluate `DAY`.
fn eval_day(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args(name, args, 1)?;
    let val = evaluate(&args[0], ctx)?;
    Ok(Value::Number(f64::from(date_parts(&val)?.2)))
}

/// Evaluate `DATE`.
fn eval_date(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args(name, args, 3)?;
    let year = evaluate(&args[0], ctx)?.number_for("DATE: year must be a number")?;
    let month = evaluate(&args[1], ctx)?.number_for("DATE: month must be a number")?;
    let day = evaluate(&args[2], ctx)?.number_for("DATE: day must be a number")?;

    // Excel cuts each to a whole number. A year from 0 to 1899 is that
    // many years after 1900 (DATE(99, 1, 1) is 1999-01-01); below 0 or
    // from 10000 is #NUM!
    let Some(whole_year) = year.to_i32().filter(|y| (0..10_000).contains(y)) else {
        return Err(EvalError::new(format!(
            "#NUM!: DATE year must be from 0 to 9999, got {year}"
        )));
    };
    let whole_year = if whole_year < 1900 {
        whole_year + 1900
    } else {
        whole_year
    };
    // The month counts on from January 1, either way: month 0 is the
    // December before and 13 runs into the next year. One past an i32 is
    // past every calendar.
    let january = NaiveDate::from_ymd_opt(whole_year, 1, 1).unwrap();
    let past = || {
        EvalError::new(format!(
            "#NUM!: DATE({year}, {month}, {day}) is past every date"
        ))
    };
    let first = month
        .to_i32()
        .and_then(|m| add_months(january, i64::from(m) - 1))
        .ok_or_else(past)?;
    // The day counts on from the month's first, in Excel's serials: day 0 is
    // the month before's last day, and February 1900 has 29 days in them
    let serial = crate::core::array_calculator::evaluator::excel_serial(first)
        + i64::from(day.to_i32().ok_or_else(past)?)
        - 1;
    if serial < 0 {
        return Err(EvalError::new(format!(
            "#NUM!: DATE({year}, {month}, {day}) is before 1900-01-00, Excel's day 0"
        )));
    }
    if serial > LAST_SERIAL {
        let base = NaiveDate::from_ymd_opt(1899, 12, 30).unwrap();
        // A serial past 9999-12-31 is positive; one past what chrono holds
        // has no date to name
        let date = u64::try_from(serial)
            .ok()
            .and_then(|days| base.checked_add_days(Days::new(days)))
            .ok_or_else(past)?;
        return Err(EvalError::new(format!(
            "#NUM!: DATE gives {date}, after 9999-12-31, the last date Excel holds"
        )));
    }
    // A date, as EDATE and EOMONTH give (ADR-060): its day number wherever a
    // number is read. Before 1900-03-01, which Forge holds as no date,
    // Excel's serial itself.
    Ok(if serial >= 61 {
        Value::Text(crate::core::array_calculator::evaluator::serial_date_text(
            precision::whole(serial),
        ))
    } else {
        Value::Number(precision::whole(serial))
    })
}

/// Excel's serial of 9999-12-31, the last date it holds
const LAST_SERIAL: i64 = 2_958_465;

/// The year, month and day of a date or of Excel's serial, as Excel's YEAR,
/// MONTH and DAY give them: a serial below 61 is in Excel's 1900, whose
/// serial 0 is 1900-01-00 and 60 the 29 February 1900 that never was. An
/// empty cell is its 0 (ADR-059)
fn date_parts(value: &Value) -> Result<(i32, u32, u32), EvalError> {
    match day_value(value) {
        Value::Number(n) if (0.0..61.0).contains(&n) => {
            // Cut to whole days, as Excel cuts a serial
            let whole = n.to_u32().unwrap_or_default();
            Ok(match whole {
                0 => (1900, 1, 0),
                60 => (1900, 2, 29),
                _ => {
                    let date = NaiveDate::from_ymd_opt(1899, 12, 31).unwrap()
                        + chrono::TimeDelta::days(i64::from(whole));
                    (date.year(), date.month(), date.day())
                },
            })
        },
        other => {
            let date = date_of(&other)?;
            Ok((date.year(), date.month(), date.day()))
        },
    }
}

/// Evaluate `EDATE`.
fn eval_edate(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args(name, args, 2)?;
    let start_date = evaluate(&args[0], ctx)?;
    let months = evaluate(&args[1], ctx)?.number_for("EDATE requires months as number")?;

    let date = date_of(&start_date)?;

    // Whole months, as Excel cuts them
    let result = months
        .to_i64()
        .and_then(|months| add_months(date, months))
        .ok_or_else(|| {
            EvalError::new(format!("#NUM!: EDATE: {months} months is past every date"))
        })?;

    from_day_0(name, result)
}

/// Evaluate `EOMONTH`.
fn eval_eomonth(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args(name, args, 2)?;
    let start_date = evaluate(&args[0], ctx)?;
    let months = evaluate(&args[1], ctx)?.number_for("EOMONTH requires months as number")?;

    // Day 0 is 1900-01-00, a day of January to YEAR and MONTH, and 1899-12-31
    // in the calendar: its month is that of day 1
    let date = match day_value(&start_date) {
        Value::Number(n) if (0.0..1.0).contains(&n) => date_of(&Value::Number(1.0)),
        date => date_of(&date),
    }?;

    // The first of the month after, less a day
    let last_day = months
        .to_i64()
        .and_then(|months| add_months(date, months))
        .and_then(|day| add_months(day - Days::new(u64::from(day.day0())), 1))
        .and_then(|first| first.pred_opt())
        .ok_or_else(|| {
            EvalError::new(format!(
                "#NUM!: EOMONTH: {months} months is past every date"
            ))
        })?;

    from_day_0(name, last_day)
}

/// The date EDATE or EOMONTH gives, as `DATE` gives it; `#NUM!` before
/// 1900-01-00, Excel's day 0 (1899-12-31), whose serials have no negative
/// days, as Gnumeric gives and as `DATE` refuses one
fn from_day_0(name: &str, date: NaiveDate) -> Result<Value, EvalError> {
    if date < NaiveDate::from_ymd_opt(1899, 12, 31).unwrap() {
        return Err(EvalError::new(format!(
            "#NUM!: {name} gives {date}, before 1900-01-00, Excel's day 0"
        )));
    }
    super::super::serial::none_after_9999(date)
        .map(crate::core::array_calculator::evaluator::date_result)
}

/// Evaluate `DAYS`.
fn eval_days(name: &str, args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args(name, args, 2)?;
    let end = evaluate(&args[0], ctx)?;
    let start = evaluate(&args[1], ctx)?;

    let end_date = date_of(&end)?;
    let start_date = date_of(&start)?;

    Ok(Value::Number(precision::whole(
        (end_date - start_date).num_days(),
    )))
}

/// `date` moved on by `months`, back for a negative count; `None` past the
/// calendar chrono holds.
fn add_months(date: NaiveDate, months: i64) -> Option<NaiveDate> {
    let count = Months::new(u32::try_from(months.unsigned_abs()).ok()?);
    if months < 0 {
        date.checked_sub_months(count)
    } else {
        date.checked_add_months(count)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::eval;
    use super::super::{EvalContext, Value};
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{Column, ColumnValue, ParsedModel, Table};

    #[test]
    fn test_date_parts() {
        let ctx = EvalContext::new();
        assert_eq!(
            eval("YEAR(\"2024-06-15\")", &ctx).unwrap(),
            Value::Number(2024.0)
        );
        assert_eq!(
            eval("MONTH(\"2024-06-15\")", &ctx).unwrap(),
            Value::Number(6.0)
        );
        assert_eq!(
            eval("DAY(\"2024-06-15\")", &ctx).unwrap(),
            Value::Number(15.0)
        );
    }

    #[test]
    fn test_date_construction() {
        let ctx = EvalContext::new();
        // DATE returns a date (ADR-060), whose day number (days since
        // 1899-12-30) is 45458 for 2024-06-15
        let date = eval("DATE(2024, 6, 15)", &ctx).unwrap();
        assert_eq!(date, Value::Text("2024-06-15".to_string()));
        assert_eq!(date.as_number(), Some(45458.0));
        // Before 1900-03-01 Forge holds no date: Excel's serial, whose day 1
        // is 1900-01-01 (Excel's DATE page), so 1900-01-15 is 15
        assert_eq!(
            eval("DATE(1900, 1, 15)", &ctx).unwrap(),
            Value::Number(15.0)
        );
    }

    #[test]
    fn test_date_subtraction() {
        let ctx = EvalContext::new();
        // Full year (leap year 2024)
        assert_eq!(
            eval("DATE(2024, 12, 31) - DATE(2024, 1, 1)", &ctx).unwrap(),
            Value::Number(365.0)
        );
        // 30 days in January
        assert_eq!(
            eval("DATE(2024, 1, 31) - DATE(2024, 1, 1)", &ctx).unwrap(),
            Value::Number(30.0)
        );
    }

    #[test]
    fn test_date_month_overflow() {
        let ctx = EvalContext::new();
        // Month 14 = February of next year (2025-02-15 = serial 45703)
        assert_eq!(
            eval("DATE(2024, 14, 15)", &ctx).unwrap().as_number(),
            Some(45703.0)
        );
    }

    #[test]
    fn test_edate() {
        let ctx = EvalContext::new();
        assert_eq!(
            eval("EDATE(\"2024-01-15\", 3)", &ctx).unwrap(),
            Value::Text("2024-04-15".to_string())
        );
    }

    #[test]
    fn test_edate_negative_months() {
        let ctx = EvalContext::new();
        assert_eq!(
            eval("EDATE(\"2024-04-15\", -3)", &ctx).unwrap(),
            Value::Text("2024-01-15".to_string())
        );
    }

    #[test]
    fn test_eomonth() {
        let ctx = EvalContext::new();
        assert_eq!(
            eval("EOMONTH(\"2024-01-15\", 0)", &ctx).unwrap(),
            Value::Text("2024-01-31".to_string())
        );
    }

    #[test]
    fn test_eomonth_december() {
        let ctx = EvalContext::new();
        // End of December (exercises month == 12 branch)
        assert_eq!(
            eval("EOMONTH(\"2024-12-15\", 0)", &ctx).unwrap(),
            Value::Text("2024-12-31".to_string())
        );
    }

    #[test]
    fn test_days() {
        let ctx = EvalContext::new();
        // DAYS(end, start) returns end - start
        assert_eq!(
            eval("DAYS(\"2024-01-31\", \"2024-01-01\")", &ctx).unwrap(),
            Value::Number(30.0)
        );
    }

    #[test]
    fn test_date_function_basic() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());

        table.add_column(Column::new(
            "year".to_string(),
            ColumnValue::Number(vec![2025.0, 2024.0, 2023.0]),
        ));
        table.add_column(Column::new(
            "month".to_string(),
            ColumnValue::Number(vec![1.0, 6.0, 12.0]),
        ));
        table.add_column(Column::new(
            "day".to_string(),
            ColumnValue::Number(vec![15.0, 20.0, 31.0]),
        ));
        table.add_row_formula(
            "full_date".to_string(),
            "=DATE(year, month, day)".to_string(),
        );

        model.add_table(table);
        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");
        let result_table = result.tables.get("data").unwrap();

        let full_date = result_table.columns.get("full_date").unwrap();
        // A column of DATE is a column of dates, written as text (ADR-060)
        assert_eq!(
            full_date.values,
            ColumnValue::Text(
                ["2025-01-15", "2024-06-20", "2023-12-31"]
                    .map(String::from)
                    .to_vec()
            )
        );
    }

    #[test]
    fn test_year_function_basic() {
        let mut model = ParsedModel::new();
        let mut table = Table::new("data".to_string());

        table.add_column(Column::new(
            "date".to_string(),
            ColumnValue::Date(vec![
                "2025-01-15".to_string(),
                "2024-06-20".to_string(),
                "2023-12-31".to_string(),
            ]),
        ));
        table.add_row_formula("year_val".to_string(), "=YEAR(date)".to_string());

        model.add_table(table);
        let calculator = ArrayCalculator::new(model);
        let result = calculator
            .calculate_all()
            .expect("Calculation should succeed");
        let result_table = result.tables.get("data").unwrap();

        let year_val = result_table.columns.get("year_val").unwrap();
        let nums = year_val.values.numbers().unwrap();
        assert_exact!(nums[0], 2025.0);
        assert_exact!(nums[1], 2024.0);
        assert_exact!(nums[2], 2023.0);
    }

    #[test]
    fn test_date_leap_year_feb_29() {
        let ctx = EvalContext::new();
        // Leap year: DATE(2024, 2, 29) should be valid
        let result = eval("DATE(2024, 2, 29)", &ctx).unwrap();
        assert_exact!(result.as_number().unwrap(), 45351.0);
    }

    #[test]
    fn test_date_non_leap_year_feb_29_rollover() {
        let ctx = EvalContext::new();
        // Non-leap year: DATE(2023, 2, 29) should roll to March 1
        let result = eval("DATE(2023, 2, 29)", &ctx).unwrap();
        assert_exact!(result.as_number().unwrap(), 44986.0);
    }

    #[test]
    fn test_date_month_zero_previous_year() {
        let ctx = EvalContext::new();
        // Month zero: DATE(2024, 0, 1) should go to previous year December
        let result = eval("DATE(2024, 0, 1)", &ctx).unwrap();
        assert_exact!(result.as_number().unwrap(), 45261.0);
    }

    #[test]
    fn test_date_day_zero_previous_month_last_day() {
        let ctx = EvalContext::new();
        // Day zero: DATE(2024, 1, 0) should go to previous month's last day
        let result = eval("DATE(2024, 1, 0)", &ctx).unwrap();
        assert_exact!(result.as_number().unwrap(), 45291.0);
    }

    #[test]
    fn test_eomonth_subtraction() {
        let ctx = EvalContext::new();
        let result = eval("EOMONTH(\"2024-01-15\", 0) - DATE(2024, 1, 1)", &ctx).unwrap();
        assert_eq!(result, Value::Number(30.0));
    }

    /// A month or a day count so far that no date has it was cut to the
    /// largest `i32`, then added to the year's months or negated, which
    /// overflowed: a crash in a debug build, a wrong date in a release one.
    /// Excel gives #NUM! for a date outside its calendar.
    #[test]
    fn a_month_or_a_day_past_every_calendar_is_num() {
        use crate::core::array_calculator::evaluator::tests as h;
        for formula in [
            "DATE(2020, 1E+10, 1)",
            "DATE(2020, -1E+10, 1)",
            "DATE(2020, 1, 1E+10)",
            "DATE(2020, 1, -1E+10)",
            // A day an i32 holds, but past every calendar
            "DATE(2020, 1, 2E+9)",
            "EDATE(\"2020-01-31\", 1E+10)",
            "EDATE(\"2020-01-31\", -1E+10)",
            "EOMONTH(\"2020-01-31\", 1E+10)",
            "EOMONTH(\"2020-01-31\", -1E+10)",
        ] {
            h::fails_with(formula, "#NUM!");
        }
    }

    /// A year, month, day or count of months is cut to a whole number, as
    /// Excel cuts it; month 13 and day 0 run into the next year and back.
    #[test]
    fn date_parts_are_whole_numbers() {
        use crate::core::array_calculator::evaluator::tests as h;
        assert_eq!(h::text("DATE(2020.9, 1.9, 1.9)"), "2020-01-01");
        assert_eq!(h::text("DATE(2020, 13, 0)"), "2020-12-31");
        assert_eq!(h::text("DATE(2020, 0, 1)"), "2019-12-01");
        assert_eq!(h::text("DATE(2020, 1, -0.5)"), "2019-12-31");
        // Year 0 is 1900, whose 1 January is before 1900-03-01: Excel's
        // serial 1 (Excel's DATE page: January 1, 1900 is serial number 1)
        h::is_exactly("DATE(-0.5, 1, 1)", 1.0);
        h::fails_with("DATE(1E+10, 1, 1)", "got 10000000000");
        h::fails_with("DATE(10000, 1, 1)", "#NUM!");
        assert_eq!(h::text("EDATE(\"2020-01-31\", 1.9)"), "2020-02-29");
        assert_eq!(h::text("EDATE(\"2020-03-31\", -1.9)"), "2020-02-29");
        assert_eq!(h::text("EOMONTH(\"2020-01-15\", 1.9)"), "2020-02-29");
        // Past what a u32 counts, and inside it but past the calendar
        h::fails_with("EDATE(\"2020-01-31\", 5E+9)", "#NUM!");
        h::fails_with("EDATE(\"2020-01-31\", 4E+9)", "#NUM!");
        h::fails_with("EOMONTH(\"2020-01-31\", 5E+9)", "#NUM!");
    }

    /// Text where a number goes, or an argument that is an error, is an error
    #[test]
    fn an_argument_that_is_no_number_fails() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::fails_with("DATE(\"x\", 1, 1)", "year must be a number");
        h::fails_with("DATE(2020, \"x\", 1)", "month must be a number");
        h::fails_with("DATE(2020, 1, \"x\")", "day must be a number");
        h::fails_with("EDATE(\"2020-01-31\", \"x\")", "months as number");
        h::fails_with("EOMONTH(\"2020-01-31\", \"x\")", "months as number");
    }

    /// An error in any argument is passed on, and what is neither a date nor
    /// a number is refused
    #[test]
    fn each_argument_is_checked() {
        use crate::core::array_calculator::evaluator::tests::each_argument;
        let date = ("\"2024-01-31\"", Some("Invalid date format"));
        for name in ["YEAR", "MONTH", "DAY"] {
            each_argument(name, &[date]);
        }
        each_argument("DAYS", &[date, date]);
        each_argument(
            "DATE",
            &[
                ("2024", Some("DATE: year must be a number")),
                ("1", Some("DATE: month must be a number")),
                ("31", Some("DATE: day must be a number")),
            ],
        );
        each_argument(
            "EDATE",
            &[date, ("1", Some("EDATE requires months as number"))],
        );
        each_argument(
            "EOMONTH",
            &[date, ("1", Some("EOMONTH requires months as number"))],
        );
    }

    /// A date past 9999-12-31 is #NUM! from DATE, and the end of a month
    /// past the last date there is cannot be found
    #[test]
    fn past_the_last_date() {
        use crate::core::array_calculator::evaluator::tests::fails_with;
        use chrono::{Datelike, NaiveDate};
        fails_with(
            "DATE(9999, 13, 1)",
            "#NUM!: DATE gives +10000-01-01, after 9999-12-31, the last date Excel holds",
        );
        // To the last month the calendar of the library holds, which has no
        // month after it
        let months = (NaiveDate::MAX.year() - 9999) * 12;
        fails_with(
            &format!("EOMONTH(2958465, {months})"),
            &format!("#NUM!: EOMONTH: {months} months is past every date"),
        );
    }

    /// Nothing is after 9999-12-31, serial 2,958,465 (Excel's DATE page), so
    /// YEAR, MONTH and DAY of a serial past it, and EDATE and EOMONTH to a
    /// day past it, are #NUM!: YEAR(2958466) gave 10000 and
    /// EDATE(2958465, 1) the text +10000-01-31 (the blind cases of
    /// E-NEGATIVE-FRACTION-SERIAL). The last day itself is a date
    #[test]
    fn nothing_is_after_9999_12_31() {
        use crate::core::array_calculator::evaluator::tests::{fails_with, is_exactly};
        for formula in [
            "YEAR(2958466)",
            "MONTH(2958466)",
            "DAY(2958466.5)",
            "EDATE(2958465, 1)",
            "EOMONTH(2958435, 1)",
        ] {
            fails_with(formula, "#NUM!");
        }
        is_exactly("YEAR(2958465)", 9999.0);
        is_exactly("DAY(2958465)", 31.0);
        is_exactly("EOMONTH(2958435, 0) - 2958465", 0.0);
    }

    /// Before 1900-03-01 a date is Excel's serial, a number, whose day 1 is
    /// 1900-01-01 (Excel's DATE page: "January 1, 1900 is serial number 1"),
    /// and whose calendar has a 29 February 1900 that never was (Microsoft's
    /// note "Excel incorrectly assumes that the year 1900 is a leap year"):
    /// serial 60 is 1900-02-29 and 61 is 1900-03-01. Counted by hand: 59 is
    /// 1900-02-28 (31 days of January and 28 of February), and serial 0 is
    /// the day before day 1, which Excel shows as 1900-01-00; a serial below
    /// 0 is #NUM!. Forge counted from 1899-12-30, a day more: `DATE(1900,
    /// 1, 1)` was 2, and YEAR, MONTH and DAY of a serial below 61 a day
    /// early (`DAY(1)` was 31). Gnumeric 1.12 gives these figures but for
    /// serial 0 and 60, which it does not have
    /// (`validation/gnumeric/tests/functions/dates_as_conditions.yaml`).
    #[test]
    fn dates_before_march_1900_are_excels_serials() {
        use crate::core::array_calculator::evaluator::tests as h;
        for (formula, serial) in [
            ("DATE(1900, 1, 1)", 1.0),
            ("DATE(1900, 1, 31)", 31.0),
            ("DATE(1900, 2, 1)", 32.0),
            ("DATE(1900, 2, 28)", 59.0),
            ("DATE(1900, 1, 0)", 0.0),
            ("DATE(1900, 2, 29)", 60.0),
            ("DATE(1900, 3, 0)", 60.0),
            ("DATE(1900, 3, -1)", 59.0),
            ("DATE(0, 1, 1)", 1.0),
        ] {
            h::is_exactly(formula, serial);
        }
        // From 61 on a date: 1900-03-01, also after the 29th of February
        assert_eq!(h::text("DATE(1900, 3, 1)"), "1900-03-01");
        assert_eq!(h::text("DATE(1900, 2, 30)"), "1900-03-01");
        assert_eq!(h::text("DATE(1900, 1, 61)"), "1900-03-01");
        for formula in ["DATE(1900, 1, -1)", "DATE(1900, -5, 1)", "DATE(0, 0, 0)"] {
            h::fails_with(formula, "#NUM!");
        }
        // The way back: YEAR, MONTH and DAY of a serial
        for (serial, year, month, day) in [
            (0, 1900.0, 1.0, 0.0),
            (1, 1900.0, 1.0, 1.0),
            (31, 1900.0, 1.0, 31.0),
            (32, 1900.0, 2.0, 1.0),
            (59, 1900.0, 2.0, 28.0),
            (60, 1900.0, 2.0, 29.0),
            (61, 1900.0, 3.0, 1.0),
        ] {
            h::is_exactly(&format!("YEAR({serial})"), year);
            h::is_exactly(&format!("MONTH({serial})"), month);
            h::is_exactly(&format!("DAY({serial})"), day);
        }
        h::is_exactly("DAY(59.9)", 28.0);
        h::is_exactly("DAY(DATE(1900, 2, 29))", 29.0);
        h::is_exactly("MONTH(DATE(1900, 2, 29))", 2.0);
    }

    /// EDATE, EOMONTH and DAYS read a serial below 61 as the day Excel's DATE
    /// gives it (day 1 is 1900-01-01, Excel's DATE page), where they read the
    /// days since 1899-12-30, a day early; a day they give before 1900-03-01
    /// is Excel's serial, as DATE's is. By hand: a month after 1900-01-01 is
    /// 1900-02-01, serial 32 (31 days of January, then 1); the end of
    /// January 1900 is 31, and a month after 31 January is the last day of
    /// February, 28 (1900 is no leap year), serial 59. Excel gives 32, 31 and
    /// 59 by its serials (EDATE(1, 1), EOMONTH(31, 0); EDATE(31, 1) is 60 in
    /// Excel, its 29 February that never was). From 1900-02-28 to 1900-03-01
    /// is one day in the calendar, as `LibreOffice` and Gnumeric count it
    /// (Excel's 2 counts its 29 February: sound arithmetic before Excel).
    #[test]
    fn edate_eomonth_and_days_read_serials_before_march_1900() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("EDATE(DATE(1900, 1, 1), 1)", 32.0);
        h::is_exactly("EDATE(DATE(1900, 1, 1), 0)", 1.0);
        h::is_exactly("EOMONTH(DATE(1900, 1, 15), 0)", 31.0);
        h::is_exactly("EDATE(DATE(1900, 1, 31), 1)", 59.0);
        h::is_exactly("EOMONTH(DATE(1900, 1, 1), 1)", 59.0);
        assert_eq!(h::text("EDATE(DATE(1900, 1, 31), 2)"), "1900-03-31");
        h::is_exactly("EDATE(\"1900-03-31\", -1)", 59.0);
        h::is_exactly("DAYS(DATE(1900, 3, 1), DATE(1900, 2, 28))", 1.0);
        h::is_exactly("DAYS(DATE(1900, 2, 1), DATE(1900, 1, 1))", 31.0);
        // Serial 0 is 1900-01-00, which is 1899-12-31, the day before day 1
        h::is_exactly("DAYS(1, 0)", 1.0);
        // Serial 60 is the 29 February 1900 that Excel counts and the
        // calendar never had: no day to count from
        h::fails_with("DAYS(61, 60)", "29 February 1900");
        h::fails_with("EDATE(60, 1)", "29 February 1900");
        // A month back from 1900-01-31 is 1899-12-31, Excel's day 0, which
        // is 1900-01-00; one day further back has no serial: #NUM!, as
        // Gnumeric gives (the Validation sweep of #874, seed 1, edate_1_11:
        // EDATE(DATE(1900,8,27), -8) is 1899-12-27, which Forge gave as -4)
        h::is_exactly("EDATE(DATE(1900, 1, 31), -1)", 0.0);
        h::is_exactly("EOMONTH(DATE(1900, 1, 15), -1)", 0.0);
        h::fails_with("EDATE(DATE(1900, 8, 27), -8)", "before 1900-01-00");
        h::fails_with("EDATE(DATE(1900, 3, 31), -7.5)", "#NUM!");
        h::fails_with("EOMONTH(DATE(1900, 3, 1), -4)", "before 1900-01-00");
    }

    /// Day 0 is 1900-01-00, a day of January (YEAR(0) is 1900 and MONTH(0) 1
    /// in Excel and here), so its month ends on day 31, and the next month on
    /// 31 + 28 = 59 (roadmap E-MONTH-END-OF-DAY-ZERO). They were 0 and 31.
    #[test]
    fn the_month_of_day_0_is_january_1900() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("EOMONTH(0, 0)", 31.0);
        h::is_exactly("EOMONTH(0.7, 0)", 31.0);
        h::is_exactly("EOMONTH(0, 1)", 59.0);
        h::is_exactly("EOMONTH(0, -1)", 0.0);
        h::is_exactly("EOMONTH(1, 0)", 31.0);
        // The same day as text or alone in an array, to YEAR and MONTH too
        for day_0 in ["0", "\"0\"", "{0}", "{\"0\"}"] {
            h::is_exactly(&format!("EOMONTH({day_0}, 0)"), 31.0);
            h::is_exactly(&format!("YEAR({day_0})"), 1900.0);
            h::is_exactly(&format!("MONTH({day_0})"), 1.0);
            h::is_exactly(&format!("DAY({day_0})"), 0.0);
        }
        // 31 December 1899 written as a date is a day of its December, whose
        // end is itself, the day before 1 January 1900 (day 1): 0
        h::is_exactly("EOMONTH(\"1899-12-31\", 0)", 0.0);
        h::is_exactly("EOMONTH(\"1899-12-30\", 0)", 0.0);
        h::is_exactly("MONTH(\"1899-12-31\")", 12.0);
        // Several days are not their first
        h::fails_with("EOMONTH({45306, 45361}, 0)", "Expected date string");
        h::fails_with("EDATE({0, 1}, 1)", "Expected date string");
        h::fails_with("EOMONTH(\"soon\", 0)", "soon");
        h::fails_with("YEAR(\"soon\")", "soon");
    }

    /// An empty cell is day 0 to every date function, as Excel reads it as 0.
    /// By hand, day 0 being Sunday 1899-12-31 in the calendar (ADR-054): a
    /// month on is 1900-01-31, day 31; Sunday is weekday 1, in the 53rd week
    /// from Sunday 1 January 1899 and in ISO week 52 (its Thursday is 28
    /// December); 1901-01-30 is 365 + 30 = 395 days on, 12 whole months, 390
    /// days of 30-day months and 390/360 years. Gnumeric 1.12 gives 45379,
    /// 390, 390/360, 31 and 1 for DAYS, DAYS360, YEARFRAC, EDATE and WEEKDAY.
    #[test]
    fn an_empty_cell_is_day_0_to_each_date_function() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[("e", vec![Value::Null, Value::Number(1.0)])]);
        for (formula, expected) in [
            ("EOMONTH(INDEX(t.e, 1), 0)", 31.0),
            ("EOMONTH(INDEX(t.e, 1), 1)", 59.0),
            ("EDATE(INDEX(t.e, 1), 1)", 31.0),
            ("WEEKDAY(INDEX(t.e, 1))", 1.0),
            ("WEEKNUM(INDEX(t.e, 1))", 53.0),
            ("ISOWEEKNUM(INDEX(t.e, 1))", 52.0),
            ("DAYS(DATE(2024, 3, 29), INDEX(t.e, 1))", 45_379.0),
            ("DAYS(INDEX(t.e, 1), DATE(2024, 3, 29))", -45_379.0),
            ("DAYS360(INDEX(t.e, 1), DATE(1901, 1, 30))", 390.0),
            ("DAYS360(DATE(1901, 1, 30), INDEX(t.e, 1))", -390.0),
            ("YEARFRAC(INDEX(t.e, 1), DATE(1901, 1, 30))", 390.0 / 360.0),
            ("YEARFRAC(DATE(1901, 1, 30), INDEX(t.e, 1))", 390.0 / 360.0),
            ("DATEDIF(INDEX(t.e, 1), DATE(1901, 1, 30), \"D\")", 395.0),
            ("DATEDIF(INDEX(t.e, 1), DATE(1901, 1, 30), \"M\")", 12.0),
            ("DATEDIF(INDEX(t.e, 1), INDEX(t.e, 1), \"D\")", 0.0),
            // Alone in an array, as FILTER gives one row of a column
            ("EOMONTH(FILTER(t.e, t.e = 0), 0)", 31.0),
            ("EDATE(FILTER(t.e, t.e = 0), 1)", 31.0),
            ("WEEKNUM(FILTER(t.e, t.e = 0))", 53.0),
            ("ISOWEEKNUM(FILTER(t.e, t.e = 0))", 52.0),
            (
                "YEARFRAC(FILTER(t.e, t.e = 0), DATE(1901, 1, 30))",
                390.0 / 360.0,
            ),
            ("WORKDAY(FILTER(t.e, t.e = 0), 10) * 1", 12.0),
        ] {
            h::is_exactly_in(formula, &ctx, expected);
        }
    }
}
