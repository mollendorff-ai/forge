//! A number as a report shows it: two decimals and thousands separators, four
//! significant digits under 1, an input as it was written.

pub use crate::core::precision::{display_number, with_thousands};

/// The same number with no decimals, for a column of whole numbers
/// (`1,700`, `3`, `0`).
pub fn display_whole(x: f64) -> String {
    display_number(x).trim_end_matches(".00").to_string()
}

/// An input is shown as written when the column's rule would round it:
/// `0.14975` is not `0.1498`.
pub fn shown_input(x: f64, shown: String) -> String {
    let same = shown
        .replace(',', "")
        .parse::<f64>()
        .is_ok_and(|p| p.to_bits() == x.to_bits());
    if same || !x.is_finite() {
        return shown;
    }
    let text = x.abs().to_string();
    let (whole, fraction) = text.split_once('.').unwrap_or((text.as_str(), ""));
    let sign = if x < 0.0 { "-" } else { "" };
    if fraction.is_empty() {
        format!("{sign}{}", with_thousands(whole))
    } else {
        format!("{sign}{}.{fraction}", with_thousands(whole))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_residue_near_zero_is_zero_without_a_sign() {
        assert_eq!(display_number(-1.2e-10), "0.00");
        assert_eq!(display_number(4e-9), "0.00");
        assert_eq!(display_number(-0.0), "0.00");
    }

    #[test]
    fn numbers_that_are_not_finite_say_so() {
        assert_eq!(display_number(f64::NAN), "NaN");
        assert_eq!(display_number(f64::INFINITY), "inf");
    }

    /// An input the column's rule would round is shown as it was written, a
    /// whole one too, and a number that is not finite as it is.
    #[test]
    fn an_input_is_shown_as_written_where_rounding_would_change_it() {
        let shown = |x: f64| shown_input(x, display_number(x));
        assert_eq!(shown(0.14975), "0.14975");
        assert_eq!(shown(-0.14975), "-0.14975");
        assert_eq!(shown(1450.0), "1,450.00");
        assert_eq!(
            shown(1_234_567_890_123_456_789.0),
            "1,234,567,890,123,456,800"
        );
        assert_eq!(
            shown(-1_234_567_890_123_456_789.0),
            "-1,234,567,890,123,456,800"
        );
        assert_eq!(shown(f64::INFINITY), "inf");
    }
}
