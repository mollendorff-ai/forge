//! Warnings about a model's distributions that are valid but probably not
//! what their writer meant (F-LOGNORMAL-LOG-PARAMETERS-WARNING).
//!
//! `MC.Lognormal(mean, std_dev)` takes the mean and standard deviation of the
//! value itself. R's `rlnorm(n, meanlog, sdlog)` and Excel's
//! `LOGNORM.INV(p, mean, standard_dev)` take those of the value's logarithm,
//! so a reader of either who writes `MC.Lognormal(4.6, 0.47)`, meaning a
//! median near 100, gets values near 4.6 and no error.

use super::distributions::{parse_distribution, DistributionType};
use super::uncertain::uncertain_inputs;
use crate::types::ParsedModel;

/// A logarithm's mean is written under this: `exp(20)` is 485 million, so a
/// median past it is not written as its logarithm.
const LOG_MEAN_BELOW: f64 = 20.0;

/// An sd under this, on a mean under [`LOG_MEAN_BELOW`], is a logarithm's
/// whatever its mean: a logarithm's sd of 0.05 to 1 is a spread of 5% to
/// 130% of the value.
const SMALL_SD_BELOW: f64 = 1.0;

/// An sd of [`SMALL_SD_BELOW`] or more is a logarithm's only when it is under
/// this part of the mean, as a logarithm's sd is next to its mean when the
/// median is 10 or more.
const SD_PER_MEAN_BELOW: f64 = 0.5;

/// A logarithm's sd is rarely this or more: one sd of 2 is a factor of
/// `exp(2)`, 7.4. A larger sd is the value's own whatever its mean, and
/// converting it would suggest `MC.Lognormal(5.9e12, 2.1e20)`
/// (F-LOGNORMAL-SD-CAP, the maintainer's decision of 2026-12-09).
const SD_BELOW: f64 = 2.0;

/// Whether `MC.Lognormal(mean, sd)` reads as a logarithm's mean and sd: both
/// small, or the sd under half the mean, and the sd under [`SD_BELOW`].
fn looks_like_logarithms(mean: f64, sd: f64) -> bool {
    mean < LOG_MEAN_BELOW && sd < SD_BELOW && (sd < SMALL_SD_BELOW || sd < mean * SD_PER_MEAN_BELOW)
}

/// A positive number to 4 significant figures, as `111.1` and `55.24`.
fn four_figures(x: f64) -> f64 {
    format!("{x:.3e}").parse().unwrap_or(x)
}

/// The warning of the `MC.Lognormal(mean, sd)` named `name`.
fn lognormal_message(name: &str, mean: f64, sd: f64) -> String {
    // The value's own mean and sd of a logarithm with this mean and sd
    let own_mean = (mean + sd * sd / 2.0).exp();
    let own_sd = own_mean * (sd * sd).exp_m1().sqrt();
    format!(
        "{name}: MC.Lognormal({mean}, {sd}) has a mean of {mean} and an sd of {sd}: \
         these are the value's own, not its logarithm's as R's rlnorm and Excel's LOGNORM.INV \
         have them; for a logarithm with that mean and sd write MC.Lognormal({}, {})",
        four_figures(own_mean),
        four_figures(own_sd)
    )
}

/// A warning for each `MC.Lognormal` that looks like a logarithm's.
///
/// It covers `model` and the files it includes. A model whose distributions
/// do not parse has none: calculating it says why.
#[must_use]
pub fn lognormal_warnings(model: &ParsedModel) -> Vec<String> {
    uncertain_inputs(model)
        .unwrap_or_default()
        .iter()
        .filter_map(
            |input| match parse_distribution(&input.formula).ok()?.dist_type() {
                &DistributionType::Lognormal { mean, stdev } => looks_like_logarithms(mean, stdev)
                    .then(|| lognormal_message(&input.name, mean, stdev)),
                _ => None,
            },
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Column, ColumnValue, Table, Variable};

    fn scalar(formula: &str) -> ParsedModel {
        let mut model = ParsedModel::new();
        model.add_scalar(
            "price".to_string(),
            Variable::new("price".to_string(), Some(3.0), Some(formula.to_string())),
        );
        model
    }

    /// The boundary of each comparison, one case either side, each worked by
    /// hand from the rule: warn when mean < 20, sd < 2 and either sd < 1 or
    /// sd < mean / 2.
    #[test]
    fn the_rule_is_held_at_each_edge() {
        let cases = [
            // A logarithm's mean and sd of a median near 100 and of 10
            (4.6, 0.47, true),
            (2.3, 0.5, true),
            // The value's own, of the same shape as the docs' (2000, 500)
            (100.0, 50.0, false),
            (2000.0, 500.0, false),
            // mean < 20: 19.5 with sd .5 warns, 20 does not
            (19.5, 0.5, true),
            (20.0, 0.5, false),
            // sd < 1 (mean 1.5, so half of it is under 1): .99 warns, 1 does not
            (1.5, 0.99, true),
            (1.5, 1.0, false),
            // sd < mean / 2 on a mean of 19 (half of it 9.5), and sd < 2:
            // 9.4 is over 2 and no longer warns (F-LOGNORMAL-SD-CAP)
            (19.0, 9.4, false),
            (19.0, 9.5, false),
            // sd < 2: 1.99 warns (under half of 19), 2 does not
            (19.0, 1.99, true),
            (19.0, 2.0, false),
            // sd < mean / 2 (sd 1.5): mean 3.1 warns, 3 and 2.9 do not
            (3.1, 1.5, true),
            (3.0, 1.5, false),
            (2.9, 1.5, false),
        ];
        for (mean, sd, warns) in cases {
            let said = lognormal_warnings(&scalar(&format!("=MC.Lognormal({mean}, {sd})")));
            assert_eq!(said.len(), usize::from(warns), "MC.Lognormal({mean}, {sd})");
        }
    }

    /// `rlnorm(n, 4.6, 0.47)` is `MC.Lognormal(111.1, 55.24)`: the mean
    /// `exp(mu + sigma^2 / 2)` and that times `sqrt(exp(sigma^2) - 1)`,
    /// worked in Python: 111.10214..., 55.23896...
    #[test]
    fn the_warning_gives_the_value_with_that_mean_and_sd_of_its_logarithm() {
        let said = lognormal_warnings(&scalar("=MC.Lognormal(4.6, 0.47)"));
        assert_eq!(
            said,
            [
                "price: MC.Lognormal(4.6, 0.47) has a mean of 4.6 and an sd of 0.47: \
              these are the value's own, not its logarithm's as R's rlnorm and Excel's \
              LOGNORM.INV have them; for a logarithm with that mean and sd write \
              MC.Lognormal(111.1, 55.24)"
            ]
        );
        // exp(2.3 + 0.125) = 11.30..., times sqrt(exp(0.25) - 1) = 6.023...
        let said = lognormal_warnings(&scalar("=MC.Lognormal(2.3, 0.5)"));
        assert!(said[0].ends_with("MC.Lognormal(11.3, 6.023)"), "{said:?}");
    }

    /// Cases a fresh agent (Opus 5.5) wrote from the roadmap item alone
    /// (ADR-090), as it wrote them: its figures are worked in Python from
    /// the definitions, mean = exp(mu + sigma^2 / 2) and sd = mean *
    /// sqrt(exp(sigma^2) - 1), to 4 significant figures.
    #[test]
    fn blind_cases_of_the_rule_and_its_conversion() {
        let cases: [(&str, bool, &str); 14] = [
            ("4.6, 0.47", true, "111.1, 55.24"),
            ("100, 50", false, ""),
            // The item's rule warned of these two; the maintainer's sd cap of
            // 2 (F-LOGNORMAL-SD-CAP, 2026-12-09) changed them to no warning
            ("12, 5.9", false, ""),
            ("12, 6", false, ""),
            ("19.9, 9.9", false, ""),
            ("20, 9.9", false, ""),
            ("9.99, 0.999", true, "35920, 47010"),
            ("9.9, 1", true, "32860, 43070"),
            ("10, 0.9", true, "33020, 36890"),
            ("1, 0.9", true, "4.076, 4.553"),
            ("0.5, 0.5", true, "1.868, 0.9957"),
            ("0.05, 0.05", true, "1.053, 0.05266"),
            ("1, 1", false, ""),
            ("5, 5", false, ""),
        ];
        for (args, warns, converted) in cases {
            let said = lognormal_warnings(&scalar(&format!("=MC.Lognormal({args})")));
            assert_eq!(said.len(), usize::from(warns), "MC.Lognormal({args})");
            if !converted.is_empty() {
                let ending = format!("write MC.Lognormal({converted})");
                assert!(said[0].ends_with(&ending), "{args}: {said:?}");
            }
        }
        assert_eq!(
            lognormal_warnings(&scalar("=MC.Lognormal(2000, 0.5)")),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_column_of_lognormals_is_named_and_the_others_are_not() {
        let mut table = Table::new("t".to_string());
        table.add_column(Column::new(
            "n".to_string(),
            ColumnValue::Number(vec![1.0, 2.0]),
        ));
        table.add_row_formula("shock".to_string(), "=MC.Lognormal(1, 0.2)".to_string());
        let mut model = ParsedModel::new();
        model.add_table(table);
        let said = lognormal_warnings(&model);
        assert_eq!(said.len(), 1);
        assert!(
            said[0].starts_with("t.shock: MC.Lognormal(1, 0.2) "),
            "{said:?}"
        );
        // Another distribution with small numbers says nothing
        assert_eq!(
            lognormal_warnings(&scalar("=MC.Normal(1, 0.2)")),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_distribution_that_does_not_parse_or_nest_has_no_warning() {
        assert_eq!(
            lognormal_warnings(&scalar("=MC.Lognormal(1, -1)")),
            Vec::<String>::new()
        );
        assert_eq!(
            lognormal_warnings(&scalar("=MAX(MC.Lognormal(1, 0.2), 0)")),
            Vec::<String>::new()
        );
        assert_eq!(
            lognormal_warnings(&ParsedModel::new()),
            Vec::<String>::new()
        );
    }
}
