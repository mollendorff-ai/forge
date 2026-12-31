//! Date functions: TODAY, NOW, YEAR, MONTH, DAY, WEEKDAY, HOUR, MINUTE, SECOND, DATE, EDATE, EOMONTH, DATEDIF, DAYS, TIME, WORKDAY, etc.
//!
//! Functions: TODAY, DATE, YEAR, MONTH, DAY, DATEDIF, DAYS360, EOMONTH, NOW, WEEKDAY, HOUR, MINUTE, SECOND, TIME, DAYS, WORKDAY, EDATE, NETWORKDAYS, YEARFRAC

mod arithmetic;
mod components;
mod current;
mod datedif;
mod workdays;

use super::{evaluate, parse_date_value, require_args, EvalContext, EvalError, Expr, Value};
use chrono::Datelike;

use super::require_args_range;

/// The date an argument gives; an empty cell is day 0, as Excel reads it as 0
fn date_argument(arg: &Expr, ctx: &EvalContext) -> Result<chrono::NaiveDate, EvalError> {
    date_of(&evaluate(arg, ctx)?)
}

/// The date `value` is, as [`date_argument`] reads it
fn date_of(value: &Value) -> Result<chrono::NaiveDate, EvalError> {
    match value {
        Value::Null => parse_date_value(&Value::Number(0.0)),
        date => parse_date_value(date),
    }
}

/// Try to evaluate a date function. Returns None if function not recognized.
pub fn try_evaluate(
    name: &str,
    args: &[Expr],
    ctx: &EvalContext,
) -> Result<Option<Value>, EvalError> {
    // Current date/time functions
    if let Some(result) = current::try_evaluate(name) {
        return Ok(Some(result));
    }

    // Arithmetic functions (YEAR, MONTH, DAY, DATE, EDATE, EOMONTH, DAYS)
    if let Some(result) = arithmetic::try_evaluate(name, args, ctx)? {
        return Ok(Some(result));
    }

    // DATEDIF, DAYS360, YEARFRAC, TIME functions
    if let Some(result) = datedif::try_evaluate(name, args, ctx)? {
        return Ok(Some(result));
    }

    // Date components (WEEKDAY, HOUR, MINUTE, SECOND)
    if let Some(result) = components::try_evaluate(name, args, ctx)? {
        return Ok(Some(result));
    }

    // Workday functions (WORKDAY, NETWORKDAYS)
    if let Some(result) = workdays::try_evaluate(name, args, ctx)? {
        return Ok(Some(result));
    }

    Ok(None)
}

#[cfg(test)]
mod tests {
    /// What a blind case expects
    enum Blind {
        Number(f64),
        Text(&'static str),
        Error,
    }

    /// The blind cases: the formula, what it gives, and the source as written.
    ///
    /// Four more were written and taken out by the maintainer's decision of
    /// 2026-12-15: DAYS360 by the US method ending on the last day of
    /// February, `DAYS360(DATE(1900,1,1),DATE(1900,2,28))` and
    /// `DAYS360(1,59)` 60, `DAYS360(DATE(1900,1,15),DATE(1900,2,28))` 46 and
    /// `DAYS360(DATE(1900,1,31),DATE(1900,2,28))` 30, by the wording of
    /// Excel's page, which moves such an end. Excel itself never moves a
    /// February end (measured 2026-12-02: 28 February 2011 to itself is -2,
    /// in `day_count.rs`), and `LibreOffice` agrees; where the page and a
    /// measurement differ, the measurement decides. Forge gives 57, 57, 43
    /// and 28.
    const BLIND: &[(&str, Blind, &str)] = &[
        ("DAYS360(DATE(2028,6,3),DATE(1900,2,27),FALSE)", Blind::Number(-46176.0), "roadmap item (right answer); Python US-method hand implementation gave -46176"),
        ("DAYS360(DATE(1900,1,31),DATE(1900,3,1))", Blind::Number(31.0), "NASD: start 31->30; end Mar 1 not last day; 2*30+(1-30)=31 (Python checked)"),
        ("DAYS360(DATE(1900,2,28),DATE(1900,3,31),TRUE)", Blind::Number(32.0), "European: end 31->30; 30+(30-28)=32 (Python)"),
        ("DAYS360(0,61)", Blind::Number(61.0), "1899-12-31 to 1900-03-01 by rule; start last day->30; 360+(3-12)*30+(1-30)=61"),
        ("DAYS360(DATE(1900,3,1),DATE(1900,1,1))", Blind::Number(-60.0), "antisymmetry: reverse of 1900-01-01 to 1900-03-01 (60) is -60 (hand)"),
        ("DAYS360(60,61)", Blind::Error, "serial 60 is no calendar day (item)"),
        ("DAYS360(-1,61)", Blind::Error, "negative serial is an error (item)"),
        ("DAYS360(DATE(2024,1,31),DATE(2024,3,31))", Blind::Number(60.0), "control: NASD both ->30, 2*30=60 (hand)"),
        ("DAYS(DATE(1900,3,1),DATE(1900,2,28))", Blind::Number(1.0), "real calendar (item says 1, Excel says 2); Python (date(1900,3,1)-date(1900,2,28)).days"),
        ("DAYS(61,59)", Blind::Number(1.0), "same days as bare serials"),
        ("DAYS(DATE(1900,3,1),DATE(1900,1,1))", Blind::Number(59.0), "Python: 31+28=59"),
        ("DAYS(59,1)", Blind::Number(58.0), "Python: 1900-02-28 minus 1900-01-01 = 58"),
        ("DAYS(1,0)", Blind::Number(1.0), "serial 0=1899-12-31, serial 1=1900-01-01: 1 day"),
        ("DAYS(60,59)", Blind::Error, "serial 60 not a calendar day (item)"),
        ("DAYS(-1,1)", Blind::Error, "negative serial (item)"),
        ("DAYS(DATE(2024,3,1),DATE(2024,2,1))", Blind::Number(29.0), "control: leap-year February, hand"),
        ("DATEDIF(DATE(1900,1,1),DATE(1900,2,28),\"D\")", Blind::Number(58.0), "Python day difference"),
        ("DATEDIF(DATE(1900,1,1),DATE(1900,2,28),\"M\")", Blind::Number(1.0), "Jan 1 to Feb 28: Feb 1 reached, Mar 1 not: 1 complete month (hand)"),
        ("DATEDIF(1,61,\"D\")", Blind::Number(59.0), "Python: 1900-01-01 to 1900-03-01 = 59 days"),
        ("DATEDIF(1,61,\"M\")", Blind::Number(2.0), "Jan 1 to Mar 1 is 2 complete months (hand)"),
        ("DATEDIF(1,61,\"MD\")", Blind::Number(0.0), "both on day 1 (hand)"),
        ("DATEDIF(DATE(1900,1,31),DATE(1900,3,1),\"M\")", Blind::Number(1.0), "Mar 1 is before Mar 31 so only Jan31->Feb... 1 complete month under the usual rule (hand; lowest-certainty case)"),
        ("DATEDIF(DATE(1900,1,1),DATE(1901,3,1),\"YM\")", Blind::Number(2.0), "months ignoring years: Jan->Mar (hand)"),
        ("DATEDIF(DATE(1900,1,1),DATE(2000,1,1),\"Y\")", Blind::Number(100.0), "control, hand"),
        ("DATEDIF(60,61,\"D\")", Blind::Error, "serial 60 not a calendar day (item)"),
        ("DATEDIF(61,1,\"D\")", Blind::Error, "start after end is #NUM! in Excel documentation"),
        ("YEARFRAC(DATE(1900,1,1),DATE(1900,3,1),3)", Blind::Number(0.161_643_835_616_438), "actual/365: 59/365 (Python)"),
        ("YEARFRAC(DATE(1900,1,1),DATE(1900,3,1),2)", Blind::Number(0.163_888_888_888_889), "actual/360: 59/360 (Python)"),
        ("YEARFRAC(DATE(1900,1,1),DATE(1900,3,1),0)", Blind::Number(0.166_666_666_666_667), "US 30/360: DAYS360=60, 60/360 (hand)"),
        ("YEARFRAC(DATE(1900,1,1),DATE(1900,3,1),4)", Blind::Number(0.166_666_666_666_667), "European 30/360: 60/360 (hand)"),
        ("YEARFRAC(DATE(1900,1,1),DATE(1900,3,1),1)", Blind::Number(0.161_643_835_616_438), "actual/actual inside non-leap 1900 on the real calendar: 59/365 (Python; slightly less certain)"),
        ("YEARFRAC(60,61,0)", Blind::Error, "serial 60 not a calendar day (item)"),
        ("WEEKDAY(1)", Blind::Number(2.0), "1900-01-01 was a Monday (Python isoweekday=1), type 1 Sunday=1 so Monday=2"),
        ("WEEKDAY(1,2)", Blind::Number(1.0), "Monday=1 under type 2"),
        ("WEEKDAY(1,3)", Blind::Number(0.0), "Monday=0 under type 3"),
        ("WEEKDAY(0)", Blind::Number(1.0), "serial 0=1899-12-31, a Sunday (Python), type 1 gives 1"),
        ("WEEKDAY(0,2)", Blind::Number(7.0), "Sunday=7 under type 2"),
        ("WEEKDAY(59)", Blind::Number(4.0), "1900-02-28 was a Wednesday (Python isoweekday=3), type 1 gives 4"),
        ("WEEKDAY(59.9)", Blind::Number(4.0), "fraction cut to 59 (item)"),
        ("WEEKDAY(60)", Blind::Error, "serial 60 not a calendar day (item)"),
        ("WEEKDAY(61)", Blind::Number(5.0), "1900-03-01 was a Thursday (Python), type 1 gives 5"),
        ("WEEKDAY(7,11)", Blind::Number(7.0), "1900-01-07 was a Sunday; type 11 Monday=1 so Sunday=7"),
        ("WEEKDAY(-1)", Blind::Error, "negative serial (item)"),
        ("WEEKNUM(1)", Blind::Number(1.0), "week 1 contains Jan 1 (hand)"),
        ("WEEKNUM(7)", Blind::Number(2.0), "type 1 weeks start Sunday; Jan 7 1900 is a Sunday so it starts week 2 (hand)"),
        ("WEEKNUM(7,2)", Blind::Number(1.0), "type 2 weeks start Monday; Jan 1 is a Monday so Jan 7 closes week 1 (hand)"),
        ("WEEKNUM(8,2)", Blind::Number(2.0), "Monday Jan 8 starts week 2 (hand)"),
        ("WEEKNUM(59,21)", Blind::Number(9.0), "ISO week of 1900-02-28 is 9 (Python isocalendar)"),
        ("ISOWEEKNUM(1)", Blind::Number(1.0), "Python isocalendar of 1900-01-01 is (1900,1)"),
        ("ISOWEEKNUM(59)", Blind::Number(9.0), "Python isocalendar of 1900-02-28 is week 9"),
        ("ISOWEEKNUM(61)", Blind::Number(9.0), "Python isocalendar of 1900-03-01 is week 9"),
        ("ISOWEEKNUM(0)", Blind::Number(52.0), "1899-12-31 is Sunday of ISO week 52 of 1899 (Python)"),
        ("ISOWEEKNUM(60)", Blind::Error, "serial 60 not a calendar day (item)"),
        ("EDATE(DATE(1900,1,1),1)", Blind::Number(32.0), "1900-02-01 is serial 32 by the rule (item example)"),
        ("EDATE(DATE(1900,1,31),1)", Blind::Number(59.0), "clamped to 1900-02-28, serial 59 (hand/Python)"),
        ("EDATE(DATE(1900,1,31),2)", Blind::Text("1900-03-31"), "day from 1900-03-01 on is text (item)"),
        ("EDATE(59,1)", Blind::Text("1900-03-28"), "1900-02-28 plus 1 month, text since after 1900-03-01 (item)"),
        ("EDATE(60,1)", Blind::Error, "serial 60 not a calendar day (item)"),
        ("EDATE(DATE(2024,1,31),1)", Blind::Text("2024-02-29"), "control: clamp to leap-year Feb end (hand)"),
        ("EOMONTH(DATE(1900,1,15),0)", Blind::Number(31.0), "1900-01-31 is serial 31 (Python)"),
        ("EOMONTH(DATE(1900,1,15),1)", Blind::Number(59.0), "1900-02-28 (non-leap on the real calendar) is serial 59"),
        ("EOMONTH(DATE(1900,1,15),2)", Blind::Text("1900-03-31"), "text from 1900-03-01 on (item)"),
        ("WORKDAY(DATE(1900,1,1),1)", Blind::Number(2.0), "Monday Jan 1 plus 1 workday is Tuesday Jan 2, serial 2 (Python weekday)"),
        ("WORKDAY(DATE(1900,2,26),2)", Blind::Number(59.0), "Monday Feb 26 +2 workdays is Wednesday Feb 28, serial 59 (Python)"),
        ("WORKDAY(DATE(1900,2,28),1)", Blind::Text("1900-03-01"), "Wed Feb 28 +1 is Thu Mar 1, text (item)"),
        ("WORKDAY(DATE(1900,2,23),1)", Blind::Number(57.0), "Fri Feb 23 +1 workday is Mon Feb 26, serial 57 (Python)"),
        ("WORKDAY(60,1)", Blind::Error, "serial 60 not a calendar day (item)"),
        ("NETWORKDAYS(DATE(1900,1,1),DATE(1900,1,31))", Blind::Number(23.0), "31 days starting Monday: 4 weeks (20) + Mon,Tue,Wed (3) (hand)"),
        ("NETWORKDAYS(DATE(1900,2,26),DATE(1900,3,2))", Blind::Number(5.0), "real calendar Mon Feb 26 to Fri Mar 2, no 29 Feb: 5 weekdays (Python)"),
        ("NETWORKDAYS(1,59)", Blind::Number(43.0), "59 days from a Monday: 8 weeks (40) + Mon,Tue,Wed (3) (hand)"),
        ("TEXT(DATE(1900,1,1),\"yyyy-mm-dd\")", Blind::Text("1900-01-01"), "serial 1 (hand)"),
        ("TEXT(1,\"dddd\")", Blind::Text("Monday"), "Python weekday of 1900-01-01"),
        ("TEXT(59,\"yyyy-mm-dd\")", Blind::Text("1900-02-28"), "rule: below 61 days since 1899-12-31 (Python)"),
        ("TEXT(59.9,\"yyyy-mm-dd\")", Blind::Text("1900-02-28"), "fraction cut (item)"),
        ("TEXT(59,\"dddd\")", Blind::Text("Wednesday"), "Python weekday of 1900-02-28"),
        ("TEXT(61,\"yyyy-mm-dd\")", Blind::Text("1900-03-01"), "serial 61 (item)"),
        ("TEXT(61,\"dddd\")", Blind::Text("Thursday"), "Python weekday of 1900-03-01"),
        ("TEXT(32,\"mmmm\")", Blind::Text("February"), "serial 32 is 1900-02-01"),
        ("TEXT(0,\"mmmm\")", Blind::Text("December"), "serial 0 is 1899-12-31 (item)"),
        ("TEXT(60,\"yyyy-mm-dd\")", Blind::Error, "serial 60 not a calendar day (item: functions other than YEAR/MONTH/DAY)"),
        ("TEXT(-1,\"yyyy-mm-dd\")", Blind::Error, "negative serial is an error (item)"),
        ("YEAR(60)", Blind::Number(1900.0), "item: YEAR/MONTH/DAY give Excel's values for serial 60"),
        ("MONTH(60)", Blind::Number(2.0), "item"),
        ("DAY(60)", Blind::Number(29.0), "item"),
        ("DAY(59)", Blind::Number(28.0), "serial 59 is 1900-02-28"),
        ("MONTH(61)", Blind::Number(3.0), "serial 61 is 1900-03-01"),
    ];

    /// What a case gave when it is not what it expects, `None` when it is
    fn mismatch(
        formula: &str,
        expected: &Blind,
        got: &Result<super::Value, super::EvalError>,
        source: &str,
    ) -> Option<String> {
        use super::Value;
        let right = match (expected, got) {
            (Blind::Number(n), Ok(Value::Number(v))) => (v - n).abs() <= 1e-12 * n.abs().max(1.0),
            (Blind::Text(t), Ok(Value::Text(v))) => v == t,
            (Blind::Error, Err(_)) => true,
            _ => false,
        };
        (!right).then(|| format!("{formula}: {got:?} ({source})"))
    }

    /// A case is wrong when its kind or its figure differs from what it
    /// expects
    #[test]
    fn a_blind_case_that_differs_is_named() {
        use super::Value;
        let wrong = mismatch("X", &Blind::Number(1.0), &Ok(Value::Text("1".into())), "s");
        assert_eq!(wrong, Some("X: Ok(Text(\"1\")) (s)".to_string()));
        assert!(mismatch("X", &Blind::Number(1.0), &Ok(Value::Number(2.0)), "s").is_some());
        assert_eq!(
            mismatch("X", &Blind::Number(1.0), &Ok(Value::Number(1.0)), "s"),
            None
        );
    }

    /// Blind cases (ADR-090) for E-SERIALS-BEFORE-MARCH-1900-ELSEWHERE, as a
    /// fresh agent on Sonnet 5.5 wrote them on 2026-12-15 from the roadmap
    /// item and Excel's documented rules alone, each with its source as it
    /// wrote it. YEARFRAC's figures are given to 15 digits.
    #[test]
    fn serials_before_march_1900_blind() {
        use super::super::tests::eval;
        use super::EvalContext;
        let ctx = EvalContext::new();
        let wrong: Vec<String> = BLIND
            .iter()
            .filter_map(|(formula, expected, source)| {
                mismatch(formula, expected, &eval(formula, &ctx), source)
            })
            .collect();
        assert_eq!(wrong, Vec::<String>::new());
    }
}
