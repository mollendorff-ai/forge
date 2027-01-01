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

/// An input with every digit it has, to 15, and thousands separators:
/// `0.04125`, `400,000`.
pub fn written_input(x: f64) -> String {
    shown_input(crate::core::precision::to_15_digits(x), String::new())
}

/// A chance as a percentage of `decimals` places, a half rounded away from
/// zero as a spreadsheet rounds it. One that is not 0 never reads 0%, nor
/// one that is not 1 100%: it takes the places it needs, to 8 (`0.04%`,
/// `99.997%`), and past them it is `<0.00000001%` or `>99.99999999%`.
pub fn chance(p: f64, decimals: usize) -> String {
    use crate::core::array_calculator::evaluator::text::number_format::rounded_digits;
    let percent = crate::core::precision::to_15_digits(p.max(0.0) * 100.0);
    let places = |places: usize| {
        let (whole, fraction) = rounded_digits(percent, places);
        format!("{whole}.{fraction}%")
    };
    let certain = |x: f64| x == 0.0 || x.to_bits() == 100_f64.to_bits();
    let reads_certain = |text: &str| text.trim_end_matches('%').parse().is_ok_and(certain);
    if certain(percent) {
        return places(decimals);
    }
    (decimals..=8)
        .map(places)
        .find(|text| !reads_certain(text))
        .unwrap_or_else(|| {
            if percent < 50.0 {
                "<0.00000001%".to_string()
            } else {
                ">99.99999999%".to_string()
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// By hand: a half away from zero, and the places a rare chance needs
    #[test]
    fn a_chance_is_never_printed_as_certain_unless_it_is() {
        for (p, decimals, shown) in [
            (0.0, 1, "0.0%"),
            (-0.0, 1, "0.0%"),
            (1.0, 2, "100.00%"),
            // 1 but for the noise of a sum
            (0.1 + 0.2 + 0.7, 1, "100.0%"),
            (0.5, 1, "50.0%"),
            (0.9025, 1, "90.3%"),
            (0.5925, 1, "59.3%"),
            (0.26825, 2, "26.83%"),
            (0.73175, 2, "73.18%"),
            (0.0004, 1, "0.04%"),
            (0.9996, 1, "99.96%"),
            (0.000_03, 2, "0.003%"),
            (0.999_97, 2, "99.997%"),
            (0.000_031_2, 2, "0.003%"),
            (1e-10, 1, "0.00000001%"),
            (1e-12, 1, "<0.00000001%"),
            (1.0 - 1e-12, 1, ">99.99999999%"),
        ] {
            assert_eq!(chance(p, decimals), shown, "{p}");
        }
    }

    #[test]
    fn an_input_is_written_with_its_digits() {
        for (x, written) in [
            (0.041_25, "0.04125"),
            (0.1 + 0.2, "0.3"),
            (400_000.0, "400,000"),
            (-1234.5, "-1,234.5"),
            (0.0, "0"),
        ] {
            assert_eq!(written_input(x), written);
        }
    }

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
