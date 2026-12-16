//! Excel's day numbers for dates written `YYYY-MM-DD` (ADR-054, ADR-060).

use crate::core::precision;
use num_traits::ToPrimitive;

/// The day number of a date written `YYYY-MM-DD`: the days since 1899-12-30,
/// which is Excel's serial number for every date from 1900-03-01 on.
///
/// # Panics
///
/// Never: 1899-12-30 is a date.
#[must_use]
pub fn date_serial(text: &str) -> Option<f64> {
    let date = chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()?;
    let base = chrono::NaiveDate::from_ymd_opt(1899, 12, 30).expect("1899-12-30 is a date");
    Some(precision::whole((date - base).num_days()))
}

/// The day number of a date Excel holds, written `YYYY-MM-DD`.
///
/// Four, two and two digits, from 1900-03-01 on: a date in a scalar, a date
/// column's cell in a workbook (ADR-054, ADR-060). `None` for any other text.
#[must_use]
pub fn excel_date_serial(text: &str) -> Option<f64> {
    let bytes = text.as_bytes();
    let shaped = bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        });
    let serial = date_serial(text).filter(|_| shaped)?;
    // 1900-03-01 is day 61: Excel counts a 29 February 1900 that never was
    (serial >= 61.0).then_some(serial)
}

/// The day Excel's serial `days` names.
///
/// From 61, 1900-03-01, on the days since 1899-12-30; before, the days since 1899-12-31, as Excel's day 1 is
/// 1900-01-01 (its DATE page), so day 0 is 1899-12-31, the 1900-01-00 Excel
/// shows. `None` for day 60, the 29 February 1900 Excel counts and the
/// calendar never had, and for a day past what chrono holds.
#[must_use]
pub fn serial_day(days: i64) -> Option<chrono::NaiveDate> {
    let from = match days {
        60 => return None,
        61.. => chrono::NaiveDate::from_ymd_opt(1899, 12, 30),
        _ => chrono::NaiveDate::from_ymd_opt(1899, 12, 31),
    }
    .unwrap_or_default();
    from.checked_add_signed(chrono::TimeDelta::try_days(days)?)
}

/// Excel's serial of `date`.
///
/// The days since 1899-12-30 from 1900-03-01 on, and a day less before, as Excel counts a 29 February 1900 that never was
/// (its day 1 is 1900-01-01). The way back from [`serial_day`].
#[must_use]
pub fn excel_serial(date: chrono::NaiveDate) -> i64 {
    let base = chrono::NaiveDate::from_ymd_opt(1899, 12, 30).unwrap_or_default();
    let first = chrono::NaiveDate::from_ymd_opt(1900, 3, 1).unwrap_or_default();
    (date - base).num_days() - i64::from(date < first)
}

/// A date a function gives: its text from 1900-03-01 on (ADR-054), and
/// before, Excel's serial, a number, as `DATE` gives it.
#[must_use]
pub fn date_result(date: chrono::NaiveDate) -> crate::core::array_calculator::evaluator::Value {
    use crate::core::array_calculator::evaluator::Value;
    let serial = excel_serial(date);
    if serial >= 61 {
        Value::Text(date.format("%Y-%m-%d").to_string())
    } else {
        Value::Number(precision::whole(serial))
    }
}

/// The text of the date with day number `serial` (`2026-10-31` for 46326),
/// the day [`serial_day`] names.
#[must_use]
pub fn serial_date_text(serial: f64) -> String {
    // Whole days on from it; one no calendar holds is shown as its number,
    // and so is one below day 0, its sign read before its fraction is cut
    Some(serial)
        .filter(|serial| *serial >= 0.0)
        .and_then(|serial| serial.to_i64())
        .and_then(serial_day)
        .map_or_else(|| serial.to_string(), |d| d.format("%Y-%m-%d").to_string())
}

/// Parse a Value into a `NaiveDate` (supports YYYY-MM-DD strings and Excel serial numbers)
pub fn parse_date_value(val: &super::Value) -> Result<chrono::NaiveDate, super::EvalError> {
    use super::{EvalError, Value};
    use chrono::NaiveDate;

    match val {
        Value::Text(s) => {
            // Try YYYY-MM-DD format
            NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .map_err(|_| EvalError::new(format!("Invalid date format: '{s}'")))
        },
        Value::Number(n) => {
            // Excel's serial, its fraction cut: the day DATE gives it (day 1
            // is 1900-01-01). A negative serial is no date, nor is 60, the
            // 29 February 1900 Excel counts and the calendar never had. The
            // sign is read before the fraction is cut: -0.5 is no day 0.
            let days = Some(*n).filter(|n| *n >= 0.0).and_then(|n| n.to_i64());
            days.and_then(serial_day).ok_or_else(|| {
                EvalError::new(if days == Some(60) {
                    format!("#NUM!: day {n} is the 29 February 1900 that Excel counts and the calendar never had")
                } else {
                    format!("Invalid Excel date serial: {n}")
                })
            })
        },
        _ => Err(EvalError::new("Expected date string or serial number")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whole days on from 1899-12-30 from 1900-03-01 on, the fraction cut; a number no calendar
    /// holds is shown as its number, where `TimeDelta::days` panicked
    #[test]
    fn a_serial_is_shown_as_its_date_or_its_number() {
        assert_eq!(serial_date_text(46326.0), "2026-10-31");
        assert_eq!(serial_date_text(46326.9), "2026-10-31");
        // Below 61, Excel's day 1 is 1900-01-01 (its DATE page), so day 0 is
        // 1899-12-31 and day 59 1900-02-28 (31 days of January, 28 of
        // February); they were the days since 1899-12-30, a day early
        assert_eq!(serial_date_text(1.0), "1900-01-01");
        assert_eq!(serial_date_text(59.0), "1900-02-28");
        assert_eq!(serial_date_text(61.0), "1900-03-01");
        // Excel has no day before day 0 (its DATE page), so a serial below 0
        // is shown as its number, -0.5 as -1 is
        assert_eq!(serial_date_text(-0.5), "-0.5");
        assert_eq!(serial_date_text(-1.0), "-1");
        assert_eq!(serial_date_text(0.0), "1899-12-31");
        // Excel's 29 February 1900 is no day of the calendar
        assert_eq!(serial_date_text(60.0), "60");
        assert_eq!(serial_date_text(1e300), 1e300.to_string());
        assert_eq!(serial_date_text(1e15), "1000000000000000");
    }

    /// Excel's serials both ways, by hand: 1900-01-01 is 1, 1900-02-28 59,
    /// 1900-03-01 61 (Excel's DATE page and its 29 February 1900, 60), and
    /// 1899-12-31 is day 0. A date before 1900-03-01 is the serial, a number
    #[test]
    fn excel_serials_both_ways() {
        use crate::core::array_calculator::evaluator::Value;
        let day = |y, m, d| chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap_or_default();
        for (date, serial) in [
            (day(1899, 12, 31), 0),
            (day(1900, 1, 1), 1),
            (day(1900, 2, 28), 59),
            (day(1900, 3, 1), 61),
            (day(2026, 10, 31), 46326),
        ] {
            assert_eq!(excel_serial(date), serial);
            assert_eq!(serial_day(serial), Some(date));
        }
        assert_eq!(serial_day(60), None);
        assert_eq!(serial_day(i64::MAX), None);
        assert_eq!(date_result(day(1900, 2, 28)), Value::Number(59.0));
        assert_eq!(
            date_result(day(1900, 3, 1)),
            Value::Text("1900-03-01".to_string())
        );
    }

    /// A serial below 0, a fraction of a day before day 0 included, is no
    /// date: Excel's day 1 is 1900-01-01 (its DATE page), so day 0 is
    /// 1900-01-00 and nothing is before it, and its date functions give
    /// #NUM!. -0.5 was cut to 0 before its sign was read, and taken for day 0
    #[test]
    fn a_serial_below_zero_is_no_date() {
        use crate::core::array_calculator::evaluator::tests::{fails_with, is_exactly};
        for formula in [
            "YEAR(-0.5)",
            "MONTH(-0.5)",
            "DAY(-0.5)",
            "EDATE(-0.5, 0)",
            "YEAR(-1E-9)",
        ] {
            fails_with(formula, "Invalid Excel date serial");
        }
        fails_with("YEAR(-1)", "Invalid Excel date serial");
        assert!(parse_date_value(&super::super::Value::Number(-0.5)).is_err());
        // Day 0 is 1900-01-00, as before (PR 874)
        is_exactly("YEAR(0)", 1900.0);
        is_exactly("EDATE(0, 0)", 0.0);
    }
}
