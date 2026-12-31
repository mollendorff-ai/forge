//! Excel's day numbers for dates written `YYYY-MM-DD` (ADR-054, ADR-060).

use super::text::convert::{no_number, read_number};
use crate::core::precision;
use num_traits::ToPrimitive;

/// The day number of a date written `YYYY-MM-DD`, the day `DATE` gives it.
///
/// Excel's serial ([`excel_serial`]): the days since 1899-12-30 from
/// 1900-03-01 on, and a day less before, as Excel's day 1 is 1900-01-01.
#[must_use]
pub fn date_serial(text: &str) -> Option<f64> {
    iso_date(text).map(|date| precision::whole(excel_serial(date)))
}

/// The date written `YYYY-MM-DD` in `text`, its year in four digits or more:
/// `10-11-12` is no day of the year 10
fn iso_date(text: &str) -> Option<chrono::NaiveDate> {
    let (year, _) = text.split_once('-')?;
    (year.len() >= 4 && year.bytes().all(|b| b.is_ascii_digit()))
        .then(|| chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").ok())
        .flatten()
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

/// `date`, or `#NUM!` when it is after 9999-12-31, the last date Excel holds
/// (its DATE page): `YEAR(2958466)` and `EDATE(2958465, 1)`
pub(super) fn none_after_9999(
    date: chrono::NaiveDate,
) -> Result<chrono::NaiveDate, super::EvalError> {
    if chrono::NaiveDate::from_ymd_opt(9999, 12, 31).is_some_and(|last| date > last) {
        return Err(super::EvalError::new(format!(
            "#NUM!: {date} is after 9999-12-31, the last date Excel holds"
        )));
    }
    Ok(date)
}

/// The day `value` gives, as a number where it is written as one: an empty
/// cell is 0, as Excel reads it, `"45306"` its number, and an array of one
/// item that item. A date written as a date stays as it is, and so does what
/// gives no day, for [`parse_date_value`] to refuse.
pub fn day_value(value: &super::Value) -> super::Value {
    use super::Value;
    match value {
        Value::Null => Value::Number(0.0),
        Value::Array(items) if items.len() == 1 => day_value(&items[0]),
        Value::Text(s) if iso_date(s).is_none() => {
            read_number(s).map_or_else(|| value.clone(), Value::Number)
        },
        _ => value.clone(),
    }
}

/// Parse a Value into a `NaiveDate` (supports YYYY-MM-DD strings and Excel serial numbers)
pub fn parse_date_value(val: &super::Value) -> Result<chrono::NaiveDate, super::EvalError> {
    use super::{EvalError, Value};

    match val {
        // A date written YYYY-MM-DD, or the serial or the time VALUE reads
        Value::Text(s) => match (iso_date(s), read_number(s)) {
            (Some(date), _) => none_after_9999(date),
            (None, Some(serial)) => parse_date_value(&Value::Number(serial)),
            (None, None) => Err(no_number(s, format!("Invalid date format: '{s}'"))),
        },
        Value::Number(n) => {
            // Excel's serial, its fraction cut: the day DATE gives it (day 1
            // is 1900-01-01). A negative serial is no date, nor is 60, the
            // 29 February 1900 Excel counts and the calendar never had. The
            // sign is read before the fraction is cut: -0.5 is no day 0.
            let days = Some(*n).filter(|n| *n >= 0.0).and_then(|n| n.to_i64());
            let date = days.and_then(serial_day).ok_or_else(|| {
                if days == Some(60) {
                    // Excel answers for it (ADR-054), so it is no error to
                    // fall back from
                    EvalError::refusal(format!(
                        "#NUM!: day {n} is the 29 February 1900 that Excel counts and the calendar never had"
                    ))
                } else {
                    EvalError::new(format!("#NUM!: Invalid Excel date serial: {n}"))
                }
            })?;
            none_after_9999(date)
        },
        Value::Array(items) if items.len() == 1 => parse_date_value(&items[0]),
        _ => Err(EvalError::refusal("Expected date string or serial number")),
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

    /// E-DATE-TEXT-BEFORE-MARCH-1900, a wrong answer given in silence: date
    /// text before 1900-03-01 was read as the days since 1899-12-30, a day
    /// after the day DATE gives. Excel's DATE page makes day 1 1900-01-01 and
    /// day 59 1900-02-28 (31 days of January, 28 of February), and its
    /// 29 February 1900, day 60, puts 1900-03-01 at 61, where both readings
    /// already agreed
    #[test]
    fn date_text_before_march_1900_is_the_day_date_gives() {
        use crate::core::array_calculator::evaluator::tests::is_exactly;
        is_exactly("\"1900-01-01\" + 0", 1.0);
        is_exactly("VALUE(\"1900-01-01\")", 1.0);
        is_exactly("\"1900-02-28\" + 0", 59.0);
        is_exactly("\"1900-02-28\" - DATE(1900, 2, 28)", 0.0);
        is_exactly("\"1900-03-01\" + 0", 61.0);
        is_exactly("\"2024-01-15\" + 0", 45306.0);
        // 1899-12-31 is Excel's day 0, the 1900-01-00 it shows
        assert_eq!(date_serial("1899-12-31"), Some(0.0));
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

    /// Blind cases of E-NEGATIVE-FRACTION-SERIAL, written as they were by a
    /// fresh agent on Sonnet 5.5 from Excel's date system and pages alone
    /// (2026-12-16): day 1 is 1900-01-01, day 0 1900-01-00, nothing before
    /// it (#NUM!), a 29 February 1900 at 60, 9999-12-31 at 2958465, and a
    /// fraction cut to its day. Each source is the agent's. Three were
    /// Excel's weekday by its serial; the maintainer ruled the real
    /// calendar on 2026-12-17, so they hold Forge's figure and say what the
    /// agent wrote (see `weekdays_before_march_1900_follow_the_real_calendar`)
    #[test]
    fn blind_cases_of_serials_below_zero_and_at_the_ends() {
        use crate::core::array_calculator::evaluator::tests::{eval, fails_with};
        use crate::core::array_calculator::evaluator::{EvalContext, Value};
        let cases: [(&str, Result<f64, &str>, &str); 36] = [
            ("YEAR(-0.5)", Err("#NUM!"), "Excel date system: serials below 0 give #NUM! in date functions (the reported case)"),
            ("MONTH(-0.5)", Err("#NUM!"), "same"),
            ("DAY(-0.5)", Err("#NUM!"), "same"),
            ("WEEKDAY(-0.5)", Err("#NUM!"), "same"),
            ("EDATE(-0.5, 0)", Err("#NUM!"), "same (the reported case)"),
            ("YEAR(-0.0001)", Err("#NUM!"), "smallest fraction below 0 is still below 0"),
            ("YEAR(-1)", Err("#NUM!"), "below 0"),
            ("EDATE(-1, 1)", Err("#NUM!"), "start date below 0"),
            ("YEAR(0)", Ok(1900.0), "day 0 is 1900-01-00"),
            ("MONTH(0)", Ok(1.0), "day 0 is January 1900"),
            ("DAY(0)", Ok(0.0), "day 0 is 1900-01-00"),
            ("WEEKDAY(0)", Ok(1.0), "RULED by the maintainer 2026-12-17 (E-WEEKDAY-BEFORE-MARCH-1900): the real calendar, not Excel's; the agent wrote7: day 1 (1900-01-01) is Sunday = 1, so day 0 is Saturday = 7 (WEEKDAY(0) is documented as 7)"),
            ("YEAR(0.99999)", Ok(1900.0), "fraction cut to whole day 0"),
            ("DAY(0.99999)", Ok(0.0), "fraction cut to whole day 0"),
            ("DAY(1.9)", Ok(1.0), "fraction cut: 1.9 is day 1"),
            ("DAY(2.9)", Ok(2.0), "fraction cut (not rounded up): day 2"),
            ("EDATE(0, 0)", Ok(0.0), "day 0 plus 0 months is 0. UNSURE: Excel accepts 0 as a start; I believe 0 comes back"),
            ("EDATE(1, 1)", Ok(32.0), "1900-01-01 plus one month is 1900-02-01; 31 days of January + 1 = 32"),
            ("EDATE(40, -1)", Ok(9.0), "serial 40 is 1900-02-09; minus one month is 1900-01-09 = serial 9"),
            ("EDATE(1, -1)", Err("#NUM!"), "the result would be December 1899, before day 0"),
            ("EDATE(59, 0)", Ok(59.0), "serial 59 is 1900-02-28"),
            ("YEAR(59)", Ok(1900.0), "serial 59 is 1900-02-28"),
            ("DAY(59)", Ok(28.0), "serial 59 is 1900-02-28"),
            ("MONTH(60)", Ok(2.0), "Excel's phantom 1900-02-29"),
            ("DAY(60)", Ok(29.0), "Excel's phantom 1900-02-29"),
            ("MONTH(61)", Ok(3.0), "serial 61 is 1900-03-01"),
            ("DAY(61)", Ok(1.0), "serial 61 is 1900-03-01"),
            ("WEEKDAY(60)", Err("#NUM!"), "RULED by the maintainer 2026-12-17 (E-WEEKDAY-BEFORE-MARCH-1900): the real calendar, not Excel's; the agent wrote4: (60 - 1) mod 7 = 3 days after Sunday = Wednesday = 4 (Excel's own weekday for serial 60 is Wednesday)"),
            ("EDATE(60, 0)", Err("#NUM!"), "RULED by the maintainer 2026-12-17 (E-WEEKDAY-BEFORE-MARCH-1900): the real calendar, not Excel's; the agent wrote60: UNSURE: phantom date, I believe it comes back as 60"),
            ("YEAR(2958465)", Ok(9999.0), "largest serial is 9999-12-31"),
            ("MONTH(2958465)", Ok(12.0), "same"),
            ("DAY(2958465)", Ok(31.0), "same"),
            ("EDATE(2958465, 0)", Ok(2_958_465.0), "largest serial plus 0 months"),
            ("EDATE(2958465, 1)", Err("#NUM!"), "past 9999-12-31"),
            ("YEAR(2958466)", Err("#NUM!"), "one past the largest serial"),
            ("YEAR(N(\"2024-01-15\"))", Ok(1900.0), "N gives 0, and YEAR(0) is 1900"),
        ];
        for (formula, expected, source) in cases {
            match expected {
                // a date from 1900-03-01 on is its text: its serial is read
                Ok(serial) => {
                    let got = match eval(formula, &EvalContext::new()) {
                        Ok(Value::Text(text)) => date_serial(&text),
                        other => other.ok().and_then(|value| value.as_number()),
                    };
                    assert!(
                        got.is_some_and(|got| (got - serial).abs() < 1e-9),
                        "{formula}: {got:?}, expected {serial} ({source})"
                    );
                },
                Err(code) => fails_with(formula, code),
            }
        }
    }

    /// No date is after 9999-12-31, serial 2,958,465 (Excel's DATE page):
    /// its WEEKDAY, WEEKNUM and DAYS pages give #NUM! for a serial out of
    /// range, and Gnumeric 1.12 an error for each of the others, which gave
    /// 7, 1, 52, 1, 0, 0.0139, 5 and 4. The last date itself is one: a
    /// Friday, day 365, so in week 53 of January 1's weeks and in ISO week
    /// 52 (9999-12-31's Thursday is the 30th); figures by hand and Python's
    /// `datetime.date(9999, 12, 31)`
    #[test]
    fn no_date_function_reads_a_day_after_9999() {
        use crate::core::array_calculator::evaluator::tests::{fails_with, is_exactly};
        for formula in [
            "WEEKDAY(2958466)",
            "WEEKNUM(2958466)",
            "ISOWEEKNUM(2958466)",
            "DAYS(2958466, 2958465)",
            "DAYS(2958465, 2958466)",
            "DAYS360(2958466, 2958465)",
            "YEARFRAC(2958465, 2958470)",
            "DATEDIF(2958465, 2958470, \"d\")",
            "NETWORKDAYS(2958465, 2958470)",
            "NETWORKDAYS(1, 2, 2958466)",
            "WORKDAY(2958470, -5)",
            "EDATE(2958466, -1)",
            "EOMONTH(2958466, -1)",
        ] {
            fails_with(formula, "is after 9999-12-31, the last date Excel holds");
        }
        for (formula, expected) in [
            ("WEEKDAY(2958465)", 6.0),
            ("WEEKNUM(2958465)", 53.0),
            ("ISOWEEKNUM(2958465)", 52.0),
            ("DAYS(2958465, 2958464)", 1.0),
            ("DAYS360(2958464, 2958465)", 0.0),
            ("YEARFRAC(2958435, 2958465, 3)", 30.0 / 365.0),
            ("DATEDIF(2958464, 2958465, \"d\")", 1.0),
            ("NETWORKDAYS(2958464, 2958465)", 2.0),
        ] {
            is_exactly(formula, expected);
        }
    }

    /// E-WEEKDAY-BEFORE-MARCH-1900, ruled by the maintainer on 2026-12-17:
    /// before 1900-03-01 Forge answers by the real calendar, as `LibreOffice`
    /// and Google Sheets do, not by Excel's 29 February 1900 that never was
    /// (correctness first, Excel second). A documented difference from
    /// Excel, which takes 1900-01-01 for a Sunday and gives WEEKDAY(0) 7,
    /// WEEKDAY(60) 4 and EDATE(60, 0) 60. Day 0 is 1899-12-31, a Sunday in
    /// the calendar (1900-01-01 was a Monday, ISO 8601), so WEEKDAY 1; day
    /// 60 names no day of the calendar, so #NUM!
    #[test]
    fn weekdays_before_march_1900_follow_the_real_calendar() {
        use crate::core::array_calculator::evaluator::tests::{fails_with, is_exactly};
        is_exactly("WEEKDAY(0)", 1.0);
        is_exactly("WEEKDAY(1)", 2.0);
        is_exactly("WEEKDAY(0, 2)", 7.0);
        fails_with("WEEKDAY(60)", "#NUM!");
        fails_with("EDATE(60, 0)", "#NUM!");
    }
}
