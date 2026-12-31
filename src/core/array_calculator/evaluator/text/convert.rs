//! Convert functions: TEXT, VALUE

use super::super::{evaluate, require_args, EvalContext, EvalError, Expr, Value};
use super::possible_date::may_be_a_date;

/// TEXT(value, format) - a value written with an Excel format code
/// (`number_format` says which codes are read).
pub fn eval_text(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args("TEXT", args, 2)?;
    // An array is given item by item (each_item.rs)
    let value = match evaluate(&args[0], ctx)? {
        // An empty value is formatted as 0, as an empty cell is in Excel
        Value::Null => Value::Number(0.0),
        other => other,
    };
    let format = evaluate(&args[1], ctx)?.as_text();
    Ok(Value::Text(super::number_format::format_value(
        &value, &format,
    )?))
}

/// VALUE(text) - Converts text to a number, reading what Excel reads in an
/// English locale: thousands commas, a leading `$`, a trailing `%`, a negative
/// in parentheses, an exponent, a mixed fraction (`1 1/2`), a date
/// `YYYY-MM-DD` and a time `h:mm[:ss]`, with AM or PM or without.
/// Anything else (`inf`, `nan`, `TRUE`, two decimal points) is #VALUE!, or
/// refused where Excel may read a date in it ([`no_number`]).
pub fn eval_value(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args("VALUE", args, 1)?;
    let value = evaluate(&args[0], ctx)?;
    if let Some(n) = match &value {
        Value::Number(n) => Some(*n),
        Value::Null => Some(0.0),
        _ => None,
    } {
        return Ok(Value::Number(n));
    }
    let text = value.as_text();
    read_number(&text)
        .map(Value::Number)
        .ok_or_else(|| no_number(&text, format!("#VALUE!: VALUE: '{text}' is not a number")))
}

/// The error `message` of a `text` that is no number: Excel's `#VALUE!`, or
/// a refusal of Forge's own where Excel may read a date or a time in it, in
/// one of the ways Forge does not (`1/15/2024`, `15 Jan 2024`, `1:00PM`)
pub fn no_number(text: &str, message: String) -> EvalError {
    if may_be_a_date(text) {
        EvalError::refusal(message)
    } else {
        EvalError::new(message)
    }
}

/// `DATEVALUE(date_text)` - the serial of a date written `YYYY-MM-DD`, from
/// 1 January 1900 on; a time after it is ignored. A number is no text. A
/// date Excel may read and Forge does not is refused ([`no_number`]).
pub fn eval_datevalue(args: &[Expr], ctx: &EvalContext) -> Result<Value, EvalError> {
    require_args("DATEVALUE", args, 1)?;
    let value = evaluate(&args[0], ctx)?;
    if let Value::Text(text) = &value {
        if let Some(serial) = read_date_text(text) {
            return Ok(Value::Number(serial));
        }
    }
    let text = value.as_text();
    let message = format!(
        "#VALUE!: DATEVALUE: '{text}' is not a date written YYYY-MM-DD, from 1900-01-01 on"
    );
    Err(no_number(&text, message))
}

/// The serial `DATEVALUE` reads in `text`
fn read_date_text(text: &str) -> Option<f64> {
    let text = text.trim();
    let (date, time) = match text.split_once(' ') {
        Some((date, time)) => (date, Some(time.trim())),
        None => (text, None),
    };
    if time.is_some_and(|time| read_time(time).is_none()) {
        return None;
    }
    // The year is four digits: the date library takes a sign before it
    if !date.starts_with(|first: char| first.is_ascii_digit()) {
        return None;
    }
    // The 29 February 1900 that Excel counts and no calendar has
    if date == "1900-02-29" {
        return Some(60.0);
    }
    // To 9999-12-31, the last day Excel holds
    super::super::date_serial(date).filter(|serial| (1.0..=2_958_465.0).contains(serial))
}

/// The number written in `text`, as VALUE reads it
pub fn read_number(text: &str) -> Option<f64> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(serial) = super::super::date_serial(t) {
        return Some(serial);
    }
    if let Some(read) = read_time(t).or_else(|| read_fraction(t)) {
        return Some(read);
    }
    // A date and the time of that day (`2024-01-15 10:30`)
    if let Some((day, time)) = t.split_once(' ') {
        if let Some(day) = super::super::date_serial(day) {
            let time = read_time(time.trim_start()).filter(|time| *time < 1.0)?;
            return Some(day + time);
        }
    }
    let (negative, t) = t
        .strip_prefix('(')
        .and_then(|r| r.strip_suffix(')'))
        .map_or((false, t), |inner| (true, inner.trim()));
    let (percent, t) = t
        .strip_suffix('%')
        .map_or((false, t), |rest| (true, rest.trim_end()));
    // A sign before or after a `$`, or a minus at the end (`5-`)
    let (trailing_minus, t) = t.strip_suffix('-').map_or((false, t), |rest| (true, rest));
    let (sign, t) = leading_sign(t);
    let (dollar, t) = t.strip_prefix('$').map_or((false, t), |rest| (true, rest));
    let (sign, t) = if dollar && sign > 0.0 && !t.starts_with('+') {
        leading_sign(t)
    } else {
        (sign, t)
    };
    let sign = if trailing_minus { -sign } else { sign };
    if (negative || trailing_minus) && t.starts_with(['-', '+'])
        || negative && sign < 0.0
        || t.starts_with(['-', '+'])
    {
        return None;
    }
    // Digits, thousands commas before the decimal point, one point, an exponent
    let (mantissa, exponent) = t
        .find(['e', 'E'])
        .map_or((t, None), |i| (&t[..i], Some(&t[i + 1..])));
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if whole.is_empty() && fraction.is_empty()
        || !thousands_ok(whole)
        || !fraction.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let exponent: i32 = match exponent {
        Some(e) => {
            let digits = e.strip_prefix(['+', '-']).unwrap_or(e);
            if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            e.parse().ok()?
        },
        None => 0,
    };
    let whole = whole.replace(',', "");
    let whole = if whole.is_empty() { "0" } else { &whole };
    let fraction = if fraction.is_empty() { "0" } else { fraction };
    // Digits, a point, digits and a whole exponent: always a number's text
    // (were it not, NaN, which is refused below)
    // To 15 significant digits, as Excel's VALUE reads it
    let mut n: f64 = crate::core::precision::read_typed(&format!("{whole}.{fraction}e{exponent}"))
        .unwrap_or(f64::NAN);
    if percent {
        n /= 100.0;
    }
    if negative {
        n = -n;
    }
    let n = sign * n;
    n.is_finite().then_some(n)
}

/// A `-` or `+` at the start, as a sign
fn leading_sign(t: &str) -> (f64, &str) {
    match t.as_bytes().first() {
        Some(b'-') => (-1.0, &t[1..]),
        Some(b'+') => (1.0, &t[1..]),
        _ => (1.0, t),
    }
}

/// Digits, with commas only between groups of three (`1,234,567`)
fn thousands_ok(whole: &str) -> bool {
    let groups: Vec<&str> = whole.split(',').collect();
    groups.iter().all(|g| g.chars().all(|c| c.is_ascii_digit()))
        && (groups.len() == 1
            || (1..=3).contains(&groups[0].len()) && groups[1..].iter().all(|g| g.len() == 3))
}

/// A whole number and a fraction, `1 1/2` or `-1 1/2`; `1/2` alone is a date
/// to Excel
fn read_fraction(t: &str) -> Option<f64> {
    let (sign, t) = leading_sign(t);
    let (whole, fraction) = t.split_once(' ')?;
    let (over, under) = fraction.trim_start().split_once('/')?;
    let digits = |part: &str| {
        Some(part)
            .filter(|part| part.chars().all(|c| c.is_ascii_digit()))
            .and_then(|part| part.parse::<f64>().ok())
    };
    let (whole, over, under) = (digits(whole)?, digits(over)?, digits(under)?);
    Some(sign * (whole + over / under)).filter(|n| n.is_finite())
}

/// A time as a fraction of a day: `h:mm` or `h:mm:ss`, or of the 12-hour
/// clock, `1:00 PM` or `3 PM`, whose 12 is 0
fn read_time(t: &str) -> Option<f64> {
    let half = |suffix: &str| {
        let at = t.len().checked_sub(suffix.len())?;
        t.get(at..)
            .filter(|end| end.eq_ignore_ascii_case(suffix))
            .map(|_| t[..at].trim_end())
    };
    let (clock, afternoon) = match (half(" am"), half(" pm")) {
        (Some(clock), _) => (clock, 0.0),
        (_, Some(clock)) => (clock, 0.5),
        _ => return read_clock(t),
    };
    let minutes = if clock.contains(':') { "" } else { ":00" };
    let time = read_clock(&format!("{clock}{minutes}")).filter(|time| *time < 13.0 / 24.0)?;
    Some(time % 0.5 + afternoon)
}

/// A time `h:mm` or `h:mm:ss` as a fraction of a day
fn read_clock(t: &str) -> Option<f64> {
    let parts: Vec<&str> = t.split(':').collect();
    if !(2..=3).contains(&parts.len())
        || parts
            .iter()
            .any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_digit() || c == '.'))
    {
        return None;
    }
    let h: f64 = parts[0].parse().ok()?;
    let m: f64 = parts[1].parse().ok()?;
    let s: f64 = parts.get(2).map_or(Some(0.0), |p| p.parse().ok())?;
    if m >= 60.0 || s >= 60.0 || parts[0].contains('.') || parts[1].contains('.') {
        return None;
    }
    Some(h.mul_add(3600.0, m.mul_add(60.0, s)) / 86_400.0)
}

#[cfg(test)]
mod tests {
    use crate::core::array_calculator::ArrayCalculator;
    use crate::types::{ParsedModel, Variable};

    #[test]
    fn test_text_function_scalar() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=TEXT(1234.5, \"0.00\")".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let model = calculator.calculate_all().unwrap();
        assert_exact!(model.scalars["result"].value.unwrap(), 1234.5);
    }

    #[test]
    fn test_value_function_scalar() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=VALUE(\"123.45\")".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let model = calculator.calculate_all().unwrap();
        assert_exact!(model.scalars["result"].value.unwrap(), 123.45);
    }

    // VALUE FUNCTION TESTS

    #[test]
    fn test_value_with_thousand_separators() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=VALUE(\"1,234,567\")".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        let var = result.scalars.get("result").unwrap();
        assert_eq!(var.value, Some(1_234_567.0));
    }

    #[test]
    fn test_value_with_whitespace() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=VALUE(\"   100.5   \")".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        let var = result.scalars.get("result").unwrap();
        assert_eq!(var.value, Some(100.5));
    }

    #[test]
    fn test_value_invalid_text() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=VALUE(\"not a number\")".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all();
        // Should return error for invalid number text
        assert!(result.is_err());
    }

    // TEXT FUNCTION TESTS

    #[test]
    fn test_text_percentage_format() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=LEN(TEXT(0.5, \"0%\"))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        let var = result.scalars.get("result").unwrap();
        assert_eq!(var.value, Some(3.0)); // "50%"
    }

    #[test]
    fn test_text_decimal_format() {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "result".to_string(),
            Variable::new(
                "result".to_string(),
                None,
                Some("=LEN(TEXT(123.456, \"0.00\"))".to_string()),
            ),
        );
        let calculator = ArrayCalculator::new(model);
        let result = calculator.calculate_all().expect("Should calculate");
        let var = result.scalars.get("result").unwrap();
        assert_eq!(var.value, Some(6.0)); // "123.46"
    }

    /// A date is a date (ADR-054): the text `2026-01-31` in a model, and its day
    /// number wherever a formula reads a number. `+` adds and `&` joins, as in
    /// Excel. Each result here is what Gnumeric and `LibreOffice` give for the
    /// exported formula over a real date (forge-e2e-gnumeric,
    /// `edge_real_dates.yaml`).
    mod dates_as_dates {
        use crate::core::array_calculator::evaluator::tests as h;
        use crate::core::array_calculator::evaluator::EvalContext;

        /// `TEXT(d, "yyyy")` was the day number as text ("46053").
        #[test]
        fn text_formats_a_date() {
            assert_eq!(h::text("TEXT(\"2026-01-31\", \"yyyy\")"), "2026");
            assert_eq!(
                h::text("TEXT(DATE(2026, 1, 31), \"mmm d, yyyy\")"),
                "Jan 31, 2026"
            );
            assert_eq!(h::text("TEXT(1234.5, \"#,##0.00\")"), "1,234.50");
            let error = h::eval("TEXT(1, \"h:mm\")", &EvalContext::new())
                .unwrap_err()
                .to_string();
            assert!(error.contains("is not one Forge reads"), "{error}");
        }
    }

    /// The five answers Excel gave differently from Forge when 40 formulas were
    /// checked in Excel on 2026-11-14
    /// (`validation/gnumeric/tests/edge/edge_excel_checks.yaml`), and what
    /// follows from each rule.
    mod checked_in_excel {
        use crate::core::array_calculator::evaluator::tests as h;

        #[test]
        fn text_writes_no_minus_on_a_number_that_rounds_to_zero() {
            assert_eq!(h::text("TEXT(-0.004, \"0.00\")"), "0.00"); // Excel
            assert_eq!(h::text("TEXT(-0.006, \"0.00\")"), "-0.01");
            assert_eq!(h::text("TEXT(-0.4, \"0\")"), "0");
        }
    }

    /// Wrong answers found by sweeping the statistical, lookup, math and text
    /// functions against Gnumeric and `LibreOffice` (`validation/sweep`), each pinned
    /// to what both engines give, or to Excel's documentation where they differ.
    mod sweep {
        use crate::core::array_calculator::evaluator::tests as h;

        #[test]
        fn value_reads_what_excel_reads() {
            h::sweep_is_exactly("VALUE(\"50%\")", 0.5);
            h::sweep_is_exactly("VALUE(\"$1,000\")", 1000.0);
            h::sweep_is_exactly("VALUE(\"(5)\")", -5.0);
            h::sweep_is_exactly("VALUE(\"5-\")", -5.0);
            h::sweep_is_exactly("VALUE(\"$-5\")", -5.0);
            h::sweep_is_exactly("VALUE(\"2024-01-15\")", 45306.0);
            assert!((h::sweep_number("VALUE(\"12:30\")") - 12.5 / 24.0).abs() < 1e-15);
            for bad in ["inf", "nan", "1,2,3", "", "TRUE", "1.2.3"] {
                h::sweep_fails(&format!("VALUE(\"{bad}\")"), "#VALUE!");
            }
        }

        /// Excel reads a number typed in a formula, or turned from text, to
        /// its first 15 significant digits and drops the rest (Excel for
        /// iPhone, 2026-11-24, T1-EXCEL-LITERAL-DIGITS): rounding would give
        /// 10 for the first and the third
        #[test]
        fn a_number_from_text_keeps_fifteen_digits_as_excel() {
            for (formula, excel) in [
                ("1234567890123456 - 1234567890123450", 0.0),
                ("1234567890123454 - 1234567890123450", 0.0),
                ("(0.1234567890123456 - 0.123456789012345) * 1E16", 0.0),
                ("(1.2345678901234567E20 - 1.23456789012345E20) / 1E5", 0.0),
                ("1E15 + 1 - 1000000000000000.5", 1.0),
                ("VALUE(\"1234567890123456\") - 1234567890123450", 0.0),
                ("VALUE(\"1,234,567,890,123,456\") - 1234567890123450", 0.0),
                ("(\"1234567890123456\" + 0) - 1234567890123450", 0.0),
            ] {
                h::sweep_is_exactly(formula, excel);
            }
        }
    }

    /// An error in an argument is passed on
    #[test]
    fn each_argument_is_checked() {
        use crate::core::array_calculator::evaluator::tests::each_argument;
        each_argument("TEXT", &[("1", None), ("\"0\"", None)]);
        each_argument("VALUE", &[("\"5\"", None)]);
    }

    /// F-EXACT-AND-DATEVALUE, from Excel's DATEVALUE page: a date from 1
    /// January 1900 on as its serial, time of day ignored, anything else
    /// #VALUE!; 29 February 1900 is the day Excel counts
    #[test]
    fn datevalue_gives_the_serial_of_date_text() {
        use crate::core::array_calculator::evaluator::tests as h;
        // An error in the text is DATEVALUE's answer
        h::is_exactly("IFERROR(DATEVALUE(1/0), 7)", 7.0);
        for (formula, want) in [
            ("DATEVALUE(\"2024-01-15\")", 45306.0),
            ("DATEVALUE(\"1900-01-01\")", 1.0),
            ("DATEVALUE(\"1900-02-29\")", 60.0),
            ("DATEVALUE(\"1900-03-01\")", 61.0),
            ("DATEVALUE(\"9999-12-31\")", 2_958_465.0),
            ("DATEVALUE(\" 2024-01-15 \")", 45306.0),
            ("DATEVALUE(\"2024-01-15 10:30\")", 45306.0),
            ("SUM(DATEVALUE({\"2024-01-15\";\"1900-01-01\"}))", 45307.0),
        ] {
            h::is_exactly(formula, want);
        }
        for refused in [
            // A sign is no part of a date written YYYY-MM-DD
            "DATEVALUE(\"+2024-01-15\")",
            "DATEVALUE(\"+002024-01-15\")",
            "DATEVALUE(45306)",
            "DATEVALUE(TRUE)",
            "DATEVALUE(\"abc\")",
            "DATEVALUE(\"\")",
            "DATEVALUE(\"1899-12-31\")",
            "DATEVALUE(\"2023-02-29\")",
            "DATEVALUE(\"2024-01-15 noon\")",
        ] {
            h::sweep_fails(refused, "#VALUE!");
        }
    }

    /// Blind cases for F-EXACT-AND-DATEVALUE (ADR-090), as a fresh agent on
    /// another model wrote them from Excel's EXACT and DATEVALUE pages
    #[test]
    fn blind_cases_of_exact_and_datevalue() {
        use crate::core::array_calculator::evaluator::tests as h;
        // The formula, what it gives, and the agent's source
        for (formula, want) in [
            ("IF(EXACT(\"\",\"\"),1,0)", 1.0), // 1: two empty strings are identical
            ("IF(EXACT(\"\",\" \"),1,0)", 0.0), // 2: by the definition
            ("IF(EXACT(1,\"1\"),1,0)", 1.0),   // 3: EXACT converts to text
            ("IF(EXACT(TRUE,\"TRUE\"),1,0)", 1.0), // 4: the same conversion
            ("IF(EXACT(\"Word\",\"word\"),1,0)", 0.0), // 5: the page's example
            ("IF(EXACT(\"w ord\",\"word\"),1,0)", 0.0), // 6: the page's example
            ("IF(EXACT(\"\u{e9}\",\"e\u{301}\"),1,0)", 0.0), // 7: compares code units
            ("IF(EXACT(\"假设\",\"假设\"),1,0)", 1.0), // 8: identical strings
            ("IF(EXACT(\"ß\",\"SS\"),1,0)", 0.0), // 9: no case folding
            // 10: item by item, {TRUE;FALSE}
            ("IF(INDEX(EXACT({\"a\";\"A\"},\"a\"),1),1,0)", 1.0),
            ("IF(INDEX(EXACT({\"a\";\"A\"},\"a\"),2),1,0)", 0.0),
            ("ROWS(EXACT({\"a\";\"A\"},\"a\"))", 2.0),
            ("DATEVALUE(\"1900-01-01\")", 1.0), // 11: the page
            ("DATEVALUE(\"9999-12-31\")", 2_958_465.0), // 12: the page's last date
            ("DATEVALUE(\"2008-02-29\")", 39507.0), // 15: 39448 + 59 by hand
            ("DATEVALUE(\"2011-05-22 13:45\")", 40685.0), // 17: time is ignored
        ] {
            h::is_exactly(formula, want);
        }
        for refused in [
            "DATEVALUE(\"10000-01-01\")", // 13: outside the page's range
            "DATEVALUE(\"1899-12-31\")",  // 14: before the page's range
            "DATEVALUE(\"2100-02-29\")",  // 16: 2100 is no leap year
            "DATEVALUE(\"\")",            // 18: no date
        ] {
            h::sweep_fails(refused, "#VALUE!");
        }
    }

    /// An array of one value is that value, and an empty cell is 0, to TEXT
    /// and to VALUE; a number is itself to VALUE
    #[test]
    fn one_value_an_empty_cell_and_a_number() {
        use crate::core::array_calculator::evaluator::tests as h;
        assert_eq!(h::text("TEXT({5}, \"0\")"), "5");
        let ctx = h::empty_cells();
        assert_eq!(h::text_in("TEXT(blank, \"0\")", &ctx), "0");
        h::is_exactly_in("VALUE(blank)", &ctx, 0.0);
        h::is_exactly("VALUE(5)", 5.0);
    }

    /// Signs, points, exponents and times VALUE reads, and the ones it
    /// refuses as #VALUE!
    #[test]
    fn value_reads_and_refuses() {
        use crate::core::array_calculator::evaluator::tests as h;
        h::is_exactly("VALUE(\"+5\")", 5.0);
        h::is_exactly("VALUE(\".5\")", 0.5);
        h::is_exactly("VALUE(\"1e5\")", 100_000.0);
        assert!(h::near(
            h::number("VALUE(\"12:30:15.5\")"),
            45_015.5 / 86_400.0
        ));
        for text in [
            "--5",
            "(-5)",
            ".",
            "1e",
            "1ex",
            "1e99999999999",
            ".:30",
            "1:.",
            "1:30:.",
            "1:60",
        ] {
            h::fails_with(
                &format!("VALUE(\"{text}\")"),
                &format!("#VALUE!: VALUE: '{text}' is not a number"),
            );
        }
    }

    /// Times of the 12-hour clock and mixed fractions, as `LibreOffice` 24.2
    /// reads them (the fractions of a day are hours over 24), which Forge
    /// refused; the first and the fraction are a blind agent's cases
    #[test]
    fn value_reads_a_twelve_hour_time_and_a_mixed_fraction() {
        use crate::core::array_calculator::evaluator::tests as h;
        for (text, expected) in [
            ("1:00 PM", 13.0 / 24.0),
            ("12:30 AM", 0.5 / 24.0),
            ("12:30 PM", 12.5 / 24.0),
            ("0:30 PM", 12.5 / 24.0),
            ("3 PM", 15.0 / 24.0),
            ("1:00:30 pm", 0.542_013_888_888_889),
            ("1 1/2", 1.5),
            ("-1 1/2", -1.5),
            ("0 3/4", 0.75),
            ("2 5/4", 3.25),
            ("1  1/2", 1.5),
        ] {
            let got = h::number(&format!("VALUE(\"{text}\")"));
            assert!((got - expected).abs() < 1e-14, "{text}: {got}");
        }
        for text in [
            "13:00 PM", "1 1/0", "3 a", "1 1/2%", "é PM", "x 1/2", "1 1/x", "1 x/2",
        ] {
            h::fails_with(&format!("VALUE(\"{text}\")"), "is not a number");
        }
    }

    /// Text Excel may read a date or a time in is refused, IFERROR's answer
    /// or not: Excel in English gives 45306 for `1/15/2024` (15 January
    /// 2024). What it reads nothing in is `#VALUE!`, which IFERROR answers
    #[test]
    fn a_date_forge_does_not_read_is_no_error_to_answer_for() {
        use crate::core::array_calculator::evaluator::tests as h;
        for text in [
            "1/15/2024",
            "15 Jan 2024",
            "January 15, 2024",
            "1/2",
            "3-mar",
            "1:00PM",
        ] {
            for formula in [
                format!("IFERROR(VALUE(\"{text}\"), 0)"),
                format!("IFERROR(\"{text}\" + 0, 0)"),
                format!("IFERROR(\"{text}\" * 1, 0)"),
                format!("IFERROR(-\"{text}\", 0)"),
                format!("IFERROR(SQRT(\"{text}\"), 0)"),
                format!("IFERROR(PMT(\"{text}\", 1, 1), 0)"),
                format!("IFERROR(DATEVALUE(\"{text}\"), 0)"),
            ] {
                let got = h::eval(&formula, &h::table(&[]));
                assert!(got.is_err(), "{formula}: {got:?}");
            }
        }
        for text in [
            "abc",
            "5 apples",
            "1,00",
            "2024-13-45",
            "1/2/3/4",
            "may",
            "555-1234",
            "--5",
        ] {
            for formula in [
                "VALUE(\"_\")",
                "DATEVALUE(\"_\")",
                "\"_\" + 0",
                "\"_\" * 1",
                "SQRT(\"_\")",
            ] {
                h::is_exactly(&format!("IFERROR({}, 7)", formula.replace('_', text)), 7.0);
            }
        }
    }

    /// Blind cases (ADR-090) of text that a number is written in and of
    /// Excel's errors under IFERROR, the IS functions, TYPE and COUNT, as a
    /// fresh agent of another model wrote them from Excel's documented
    /// behaviour, by hand, with `LibreOffice` 24.2 a second judge: a formula
    /// over the columns below, its figure or its error, and why
    const BLIND: &[(&str, Result<f64, &str>, &str)] = &[
        ("\"50%\"+0", Ok(0.5), "percent text"),
        ("\"$16\"*2", Ok(32.0), "currency text"),
        ("\"1,000\"+1", Ok(1001.0), "thousands separator"),
        ("\"1,000.4\"-0.4", Ok(1000.0), "thousands and decimals"),
        ("\"(5)\"+0", Ok(-5.0), "parentheses negative"),
        ("\" 7 \"*3", Ok(21.0), "surrounding spaces"),
        ("\"1e3\"/10", Ok(100.0), "scientific text"),
        ("\"-3\"^2", Ok(9.0), "negative text squared"),
        ("-\"3\"", Ok(-3.0), "unary minus on text"),
        ("-\"(5)\"", Ok(5.0), "unary minus on parenthesised text"),
        ("\"50\"%", Ok(0.5), "percent sign on text"),
        ("\"50%\"%", Ok(0.005), "percent sign on percent text"),
        ("\"12:00\"*24", Ok(12.0), "time text is day fraction"),
        ("\"1:00 PM\"+0", Ok(0.541_666_666_667), "12-hour time text"),
        ("\"2024-01-01\"+1", Ok(45293.0), "ISO date text is a serial"),
        ("\"$1,000.50\"*2", Ok(2001.0), "currency with thousands"),
        ("\"-$5\"+0", Ok(-5.0), "negative currency"),
        ("\"+4\"+\".5\"", Ok(4.5), "leading plus and leading dot"),
        (
            "\"1 1/2\"*2",
            Ok(3.0),
            "Excel reads a mixed fraction; LibreOffice agrees",
        ),
        ("\"3\"^\"2\"", Ok(9.0), "both operands text"),
        ("\"abc\"+1", Err("#VALUE!"), "not a number"),
        ("\"\"+1", Err("#VALUE!"), "empty string is not a number"),
        ("\"5 apples\"*1", Err("#VALUE!"), "not a number"),
        ("\"1,00\"+0", Err("#VALUE!"), "bad group size"),
        ("\"--5\"+0", Err("#VALUE!"), "double sign"),
        (
            "\"TRUE\"+0",
            Err("#VALUE!"),
            "operators do not read logical text; LibreOffice gives 1",
        ),
        ("-\"abc\"", Err("#VALUE!"), "unary minus on non-number"),
        (
            "ROUND(\"2.567\",\"2\")",
            Ok(2.57),
            "ROUND takes numeric text",
        ),
        ("SQRT(\"16\")", Ok(4.0), "SQRT numeric text"),
        ("MOD(\"10\",\"3\")", Ok(1.0), "MOD numeric text"),
        ("INT(\"-3.5\")", Ok(-4.0), "INT floors"),
        ("ABS(\"(5)\")", Ok(5.0), "(5) is -5"),
        ("POWER(\"200%\",\"3\")", Ok(8.0), "200% is 2"),
        ("LOG(\"1,000\",\"10\")", Ok(3.0), "thousands text"),
        ("EXP(\"0\")", Ok(1.0), "EXP of zero text"),
        (
            "ROUND(\"\",0)",
            Err("#VALUE!"),
            "empty string is not a number",
        ),
        ("SQRT(\"5 apples\")", Err("#VALUE!"), "not a number"),
        ("LEN(LEFT(\"hello\",\"2\"))", Ok(2.0), "count as text"),
        (
            "LEN(LEFT(\"hello\",\"50%\"))",
            Ok(0.0),
            "0.5 truncates to 0",
        ),
        ("LEN(REPT(\"ab\",\"3\"))", Ok(6.0), "repeat count as text"),
        (
            "IF(MID(\"abcdef\",\"2\",\"3\")=\"bcd\",1,0)",
            Ok(1.0),
            "MID positions as text",
        ),
        (
            "PMT(\"1%\",12,-1000)",
            Ok(88.848_788_678_3),
            "rate as percent text",
        ),
        ("FV(\"10%\",2,-100)", Ok(210.0), "rate as percent text"),
        ("NPV(\"10%\",110,121)", Ok(200.0), "rate as percent text"),
        (
            "LARGE(t.v,\"2\")",
            Ok(20.0),
            "k as text; LibreOffice gives Err:504",
        ),
        ("INDEX(t.v,\"2\")", Ok(20.0), "row as text"),
        (
            "DATE(\"2024\",\"1\",\"1\")",
            Ok(45292.0),
            "date parts as text",
        ),
        ("CHOOSE(\"2\",10,20,30)", Ok(20.0), "index as text"),
        ("IF(\"TRUE\",1,0)", Ok(1.0), "IF reads logical text"),
        ("IF(\"abc\",1,0)", Err("#VALUE!"), "not logical"),
        (
            "NORM.DIST(1,0,1,\"TRUE\")",
            Ok(0.841_344_746_069),
            "cumulative flag as text",
        ),
        (
            "NORM.DIST(1,0,1,\"FALSE\")",
            Ok(0.241_970_724_519),
            "density flag as text",
        ),
        ("IF(\"50%\"=0.5,1,0)", Ok(0.0), "comparison does not coerce"),
        ("IF(\"7\">100,1,0)", Ok(1.0), "text sorts after numbers"),
        ("SUM(t.w)", Ok(0.0), "text in range skipped"),
        ("COUNT(t.w)", Ok(0.0), "text in range not counted"),
        (
            "SUM(t.w,\"7\")",
            Ok(7.0),
            "typed text counts, range text does not; LibreOffice gives #VALUE!",
        ),
        (
            "SUM(\"7\",1)",
            Ok(8.0),
            "typed argument is read; LibreOffice gives #VALUE!",
        ),
        (
            "SUM(\"50%\",\"$16\")",
            Ok(16.5),
            "typed numeric text; LibreOffice gives #VALUE!",
        ),
        (
            "COUNT(\"7\",\"abc\")",
            Ok(1.0),
            "COUNT reads typed numeric text",
        ),
        ("COUNTIF(t.w,\"7\")", Ok(1.0), "text key matches text 7"),
        ("MATCH(\"7\",t.w,0)", Ok(3.0), "text key"),
        (
            "MATCH(7,t.w,0)",
            Err("#N/A"),
            "number key does not match text",
        ),
        (
            "XLOOKUP(0.5,t.w,t.v,-1)",
            Ok(-1.0),
            "number key does not match '50%'; LibreOffice 24.2 lacks XLOOKUP",
        ),
        ("IF(ISNUMBER(\"50%\"),1,0)", Ok(0.0), "IS does not coerce"),
        ("IF(ISTEXT(\"50%\"),1,0)", Ok(1.0), "still text"),
        ("N(\"7\")", Ok(0.0), "N of text is 0"),
        ("TYPE(\"7\")", Ok(2.0), "text type"),
        ("IFERROR(1/0,7)", Ok(7.0), "div zero is trapped"),
        ("IFERROR(MOD(1,0),7)", Ok(7.0), "MOD zero is trapped"),
        ("IFERROR(SQRT(-1),7)", Ok(7.0), "sqrt negative is trapped"),
        ("IFERROR(LN(0),7)", Ok(7.0), "ln zero is trapped"),
        ("IFERROR(LOG(-1),7)", Ok(7.0), "log negative is trapped"),
        ("IFERROR(ACOS(2),7)", Ok(7.0), "acos domain is trapped"),
        ("IFERROR(LARGE(t.v,5),7)", Ok(7.0), "past end is trapped"),
        (
            "IFERROR(MATCH(99,t.v,0),7)",
            Ok(7.0),
            "not found is trapped",
        ),
        (
            "IFERROR(CHOOSE(4,1,2,3),7)",
            Ok(7.0),
            "index out of range is trapped",
        ),
        ("IFERROR(INDEX(t.v,9),7)", Ok(7.0), "past end is trapped"),
        (
            "IFERROR(FIND(\"z\",\"abc\"),7)",
            Ok(7.0),
            "not found is trapped",
        ),
        (
            "IFERROR(VALUE(\"abc\"),7)",
            Ok(7.0),
            "not a number is trapped",
        ),
        (
            "IFERROR(YEAR(\"abc\"),7)",
            Ok(7.0),
            "bad date text is trapped",
        ),
        ("IFERROR(STDEV(5),7)", Ok(7.0), "one value is trapped"),
        (
            "IFERROR(PERCENTILE(t.v,2),7)",
            Ok(7.0),
            "k above 1 is trapped",
        ),
        ("IFERROR(IRR(t.n),7)", Ok(7.0), "flows one sign is trapped"),
        ("IFERROR(10^400,7)", Ok(7.0), "overflow is trapped"),
        ("TYPE(ASIN(-2))", Ok(16.0), "asin domain is an error value"),
        ("ASIN(-2)", Err("#NUM!"), "asin domain error code"),
        ("TYPE(SMALL(t.v,0))", Ok(16.0), "k zero is an error value"),
        (
            "TYPE(VLOOKUP(99,t.v,1,FALSE))",
            Ok(16.0),
            "not found is an error value",
        ),
        (
            "VLOOKUP(99,t.v,1,FALSE)",
            Err("#N/A"),
            "not found error code",
        ),
        (
            "TYPE(XLOOKUP(99,t.v,t.k))",
            Ok(16.0),
            "not found is an error value",
        ),
        (
            "TYPE(DATE(-1,1,1))",
            Ok(16.0),
            "negative year is an error value",
        ),
        (
            "DATE(-1,1,1)",
            Err("#NUM!"),
            "negative year error code; LibreOffice gives Err:502",
        ),
        (
            "TYPE(YEAR(-1))",
            Ok(16.0),
            "negative serial is an error value; LibreOffice allows negative serials",
        ),
        (
            "TYPE(AVERAGE(t.w))",
            Ok(16.0),
            "no numbers is an error value",
        ),
        ("AVERAGE(t.w)", Err("#DIV/0!"), "no numbers error code"),
        (
            "TYPE(AVERAGEIF(t.v,\">100\"))",
            Ok(16.0),
            "no match is an error value",
        ),
        ("TYPE(VAR(5))", Ok(16.0), "one value is an error value"),
        (
            "TYPE(QUARTILE(t.v,9))",
            Ok(16.0),
            "quart 9 is an error value",
        ),
        (
            "TYPE(MEDIAN(t.w))",
            Ok(16.0),
            "no numbers is an error value",
        ),
        (
            "MEDIAN(t.w)",
            Err("#NUM!"),
            "no numbers error code; LibreOffice gives #VALUE!",
        ),
        (
            "TYPE(CORREL({1,1,1},{1,2,3}))",
            Ok(16.0),
            "constant list is an error value",
        ),
        (
            "TYPE(SLOPE({1,2,3},{4,4,4}))",
            Ok(16.0),
            "constant x is an error value",
        ),
        (
            "TYPE(MID(\"abc\",0,1))",
            Ok(16.0),
            "start 0 is an error value",
        ),
        (
            "TYPE(REPT(\"a\",-1))",
            Ok(16.0),
            "negative count is an error value",
        ),
        (
            "REPT(\"a\",-1)",
            Err("#VALUE!"),
            "negative count error code; LibreOffice gives Err:502",
        ),
        (
            "TYPE(DATEDIF(DATE(2024,2,1),DATE(2024,1,1),\"d\"))",
            Ok(16.0),
            "start after end is an error value",
        ),
        (
            "DATEDIF(DATE(2024,2,1),DATE(2024,1,1),\"d\")",
            Err("#NUM!"),
            "start after end error code; LibreOffice gives Err:502",
        ),
        (
            "TYPE(PMT(\"a\",12,100))",
            Ok(16.0),
            "text rate is an error value",
        ),
        (
            "TYPE(IFS(FALSE,1))",
            Ok(16.0),
            "none true is an error value",
        ),
        ("IFS(FALSE,1)", Err("#N/A"), "none true error code"),
        (
            "TYPE(SWITCH(3,1,10,2,20))",
            Ok(16.0),
            "no match is an error value",
        ),
        ("TYPE(SQRT(\"a\"))", Ok(16.0), "text is an error value"),
        ("TYPE(\"a\"+1)", Ok(16.0), "text operand is an error value"),
        ("INDEX(t.v,9)", Err("#REF!"), "row past end"),
        ("IFNA(1/0,7)", Err("#DIV/0!"), "IFNA passes other errors"),
        ("IFNA(NA(),7)", Ok(7.0), "IFNA traps #N/A"),
        ("IFNA(MATCH(99,t.v,0),7)", Ok(7.0), "MATCH miss is #N/A"),
        ("IFNA(INDEX(t.v,9),7)", Err("#REF!"), "#REF! is not #N/A"),
        ("IF(ISERR(NA()),1,0)", Ok(0.0), "ISERR excludes #N/A"),
        ("IF(ISERR(SQRT(-1)),1,0)", Ok(1.0), "ISERR true for #NUM!"),
        (
            "IF(ISNA(XLOOKUP(99,t.v,t.k)),1,0)",
            Ok(1.0),
            "not found is #N/A; LibreOffice 24.2 lacks XLOOKUP",
        ),
        (
            "IF(ISNA(VALUE(\"abc\")),1,0)",
            Ok(0.0),
            "#VALUE! is not #N/A",
        ),
        ("IF(ISERROR(INDEX(t.v,9)),1,0)", Ok(1.0), "#REF!"),
        ("IF(ISNUMBER(1/0),1,0)", Ok(0.0), "error is not a number"),
        (
            "IF(ISNUMBER(FIND(\"z\",\"abc\")),1,0)",
            Ok(0.0),
            "common not-found idiom",
        ),
        ("TYPE(NA())", Ok(16.0), "TYPE of error"),
        ("COUNT(1/0)", Ok(0.0), "COUNT ignores typed error"),
        ("COUNT(1,SQRT(-1),2)", Ok(2.0), "COUNT skips error"),
        ("COUNTA(1/0)", Ok(1.0), "COUNTA counts errors"),
        (
            "COUNTA(NA(),\"\",SQRT(-1))",
            Ok(3.0),
            "COUNTA counts errors and typed empty text",
        ),
        ("IFERROR(LET(x,1/0,x+1),7)", Ok(7.0), "error through LET"),
        ("IFNA(NA()+1/0,7)", Ok(7.0), "left operand's error wins"),
        (
            "IFNA(1/0+NA(),7)",
            Err("#DIV/0!"),
            "left operand's error wins",
        ),
        ("SUM(IFERROR(SQRT({4,-1}),0))", Ok(2.0), "per item"),
        ("SUM(IFERROR(1/{1,0,2},0))", Ok(1.5), "per item"),
        ("SUM(IFERROR({1,2}/{1,0},10))", Ok(11.0), "per item"),
        (
            "SUM(SQRT({4,-1}))",
            Err("#NUM!"),
            "error in one item propagates",
        ),
        ("COUNT(SQRT({4,-1,9}))", Ok(2.0), "COUNT skips error item"),
        ("COUNTA(SQRT({4,-1}))", Ok(2.0), "COUNTA counts error item"),
        ("SUM(--ISERROR(SQRT({4,-1,-9})))", Ok(2.0), "IS per item"),
        (
            "SUM(IFERROR(LARGE(t.v,{1,9}),0))",
            Ok(30.0),
            "one k past end",
        ),
    ];

    #[test]
    fn blind_cases_of_number_text_and_of_excels_errors() {
        use crate::core::array_calculator::evaluator::tests as h;
        let ctx = h::table(&[
            ("k", h::numbers(&[1.0, 1.0, 2.0, 3.0])),
            ("n", h::numbers(&[3.0, 1.0, 2.0, 0.0])),
            ("v", h::numbers(&[10.0, 20.0, 30.0, -5.0])),
            ("w", h::texts(&["a", "50%", "7", ""])),
        ]);
        for (formula, expected, why) in BLIND {
            // a date as its day number, a logical value as 1 or 0
            let got = h::eval(&format!("({formula}) * 1"), &ctx);
            let agrees = match expected {
                Ok(expected) => got.as_ref().is_ok_and(|got| {
                    (got.as_number().unwrap() - expected).abs() <= 1e-9 * expected.abs().max(1.0)
                }),
                // the case's code, where Forge's message has one
                Err(code) => got.as_ref().is_err_and(|e| {
                    !e.refused && (e.message.contains(code) || !e.message.contains('#'))
                }),
            };
            assert!(agrees, "{formula}: {got:?}, not {expected:?} ({why})");
        }
    }
}
