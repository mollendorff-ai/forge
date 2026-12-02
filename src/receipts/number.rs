//! A receipt's number: the text a reader sees is its format (ADR-085,
//! question 3). Forge writes its result in that format, and the receipt is
//! right when the two texts are the same.

use crate::cli::commands::{display_number, with_thousands};
use crate::core::array_calculator::evaluator::text::number_format::{format_value, rounded_digits};
use crate::core::array_calculator::evaluator::Value;

/// How a number is written: its decimals, whether its thousands are
/// separated and whether it is a percentage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    decimals: usize,
    thousands: bool,
    percent: bool,
}

/// What a receipt's text may be: a minus sign, digits with or without `,`
/// between thousands, a `.` and decimals, and `%`: `786.32`, `-71,197`,
/// `0.2%`. `None` for anything else.
#[must_use]
pub fn shape(text: &str) -> Option<Shape> {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (number, percent) = unsigned
        .strip_suffix('%')
        .map_or((unsigned, false), |n| (n, true));
    let (whole, decimals) = match number.split_once('.') {
        Some((whole, fraction)) => (whole, digits_only(fraction)?),
        None => (number, 0),
    };
    let groups: Vec<&str> = whole.split(',').collect();
    let first_ok = (1..=3).contains(&groups[0].len()) || groups.len() == 1;
    let rest_ok = groups[1..].iter().all(|g| g.len() == 3);
    if !first_ok || !rest_ok || groups.iter().any(|g| digits_only(g).is_none()) {
        return None;
    }
    // A whole part of three digits or fewer says nothing about separators;
    // a longer one without commas says there are none
    let thousands = groups.len() > 1 || whole.len() <= 3;
    Some(Shape {
        decimals,
        thousands,
        percent,
    })
}

/// The number of digits in `text`, when it is digits alone and not empty.
fn digits_only(text: &str) -> Option<usize> {
    (!text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())).then_some(text.len())
}

/// `value` written in `shape`: rounded as a spreadsheet rounds, from its 15
/// significant digits, half away from zero. `None` for a value that is not a
/// number (infinite or NaN).
#[must_use]
pub fn write(value: f64, shape: Shape) -> Option<String> {
    let scaled = if shape.percent { value * 100.0 } else { value };
    if !scaled.is_finite() {
        return None;
    }
    let (whole, fraction) = rounded_digits(scaled.abs(), shape.decimals);
    let is_zero = whole.bytes().chain(fraction.bytes()).all(|b| b == b'0');
    let sign = if scaled < 0.0 && !is_zero { "-" } else { "" };
    let whole = if shape.thousands {
        with_thousands(&whole)
    } else {
        whole
    };
    let point = if fraction.is_empty() { "" } else { "." };
    let percent = if shape.percent { "%" } else { "" };
    Some(format!("{sign}{whole}{point}{fraction}{percent}"))
}

/// A number not yet written (`[?]`): in the result's own `format:` when it
/// has one that writes a receipt's kind of number, and otherwise as `forge
/// report` shows a number.
#[must_use]
pub fn first_written(value: f64, format: Option<&str>) -> Option<String> {
    if !value.is_finite() {
        return None;
    }
    let in_format = format
        .and_then(|f| format_value(&Value::Number(value), f).ok())
        // Kept only when it is the value written in its own shape: a format
        // may drop the minus (`#,##0;[Red]#,##0`), scale (`#,##0,`) or pad
        .filter(|text| shape(text).and_then(|s| write(value, s)).as_deref() == Some(text.as_str()));
    Some(in_format.unwrap_or_else(|| display_number(value)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(value: f64, text: &str) -> Option<String> {
        shape(text).and_then(|s| write(value, s))
    }

    #[test]
    fn the_text_is_the_format() {
        assert_eq!(
            written(786.320_361_712_362, "786.32").as_deref(),
            Some("786.32")
        );
        assert_eq!(written(786.320_361_712_362, "786").as_deref(), Some("786"));
        assert_eq!(written(786.320_361_712_362, "790").as_deref(), Some("786"));
        assert_eq!(written(-71_197.4, "-71,197").as_deref(), Some("-71,197"));
        assert_eq!(written(-71_197.4, "-71197").as_deref(), Some("-71197"));
        assert_eq!(written(0.002_032_741, "0.2%").as_deref(), Some("0.2%"));
        assert_eq!(written(0.0479, "0.0479").as_deref(), Some("0.0479"));
        assert_eq!(written(0.645, "64.0%").as_deref(), Some("64.5%"));
    }

    #[test]
    fn a_short_number_takes_separators_when_it_grows() {
        assert_eq!(written(1234.5, "786").as_deref(), Some("1,235"));
        assert_eq!(written(1_234_567.0, "1,234").as_deref(), Some("1,234,567"));
    }

    #[test]
    fn rounding_is_a_spreadsheets() {
        // 2.675 is a little under it as a double, and a spreadsheet shows 2.68
        assert_eq!(written(2.675, "2.67").as_deref(), Some("2.68"));
        assert_eq!(written(-2.5, "3").as_deref(), Some("-3"));
        // A negative number that rounds to zero has no sign
        assert_eq!(written(-0.004, "0.00").as_deref(), Some("0.00"));
    }

    #[test]
    fn other_text_is_not_a_receipts_number() {
        for text in [
            "", "-", "%", "$786", "786k", "786.", ".5", "1,23", "12,3456", "1,2345", "1.2.3",
            "about 5", "−5", "1e3", "--5", "5%%",
        ] {
            assert_eq!(shape(text), None, "{text}");
        }
        assert!(shape("1,234,567.89%").is_some());
    }

    #[test]
    fn a_value_that_is_not_a_number_is_not_written() {
        let s = shape("1").unwrap_or(Shape {
            decimals: 0,
            thousands: true,
            percent: false,
        });
        assert_eq!(write(f64::INFINITY, s), None);
        assert_eq!(write(f64::NAN, s), None);
        assert_eq!(first_written(f64::NAN, None), None);
    }

    #[test]
    fn a_number_not_yet_written_takes_the_results_format() {
        assert_eq!(
            first_written(0.002_032_741, Some("0.0%")).as_deref(),
            Some("0.2%")
        );
        assert_eq!(first_written(786.32, None).as_deref(), Some("786.32"));
        assert_eq!(first_written(0.047_93, None).as_deref(), Some("0.04793"));
        // A format a receipt cannot be written in (a currency) gives way to
        // the report's
        assert_eq!(
            first_written(786.32, Some("$#,##0")).as_deref(),
            Some("786.32")
        );
        assert_eq!(
            first_written(786.32, Some("bad\"")).as_deref(),
            Some("786.32")
        );
        // A format whose text is not the number: no minus, scaled, padded
        for (value, format, written) in [
            (-71_197.4, "#,##0;[Red]#,##0", "-71,197.40"),
            (1_234_567.0, "#,##0,", "1,234,567.00"),
            (7.0, "00", "7.00"),
            (-71_197.4, "#,##0", "-71,197"),
        ] {
            assert_eq!(
                first_written(value, Some(format)).as_deref(),
                Some(written),
                "{format}"
            );
        }
    }
}
