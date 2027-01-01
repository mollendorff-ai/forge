//! How `forge simulate` prints the decision made on its draws (ADR-083,
//! decision 6): the options, the best, what knowing every input first is
//! worth, and each input's value, largest first.

use crate::cli::commands::report::{chance, display_number, display_whole};
use crate::monte_carlo::decision::{DecisionFigures, InputValue};

/// Fewer runs than this lean the values low (ADR-083, decision 7)
const FIRM_RUNS: usize = 5_000;

/// A value as the report writes it: "about", with a figure of three
/// significant digits at most, since the draws do not give more
fn about(x: f64) -> String {
    if x == 0.0 {
        return "0".to_string();
    }
    let digits = 2.0 - x.abs().log10().floor();
    let step = 10_f64.powf(-digits);
    let rounded = (x / step).round() * step;
    // The report's numbers keep 6 decimals at most, and a bound of 3e-7
    // would read as 0: below 1,000 write as many as the three digits need;
    // from 1,000 the report's form, which separates the thousands
    let shown = num_traits::cast::<f64, usize>(digits)
        .filter(|_| rounded.abs() < 1000.0)
        .map_or_else(
            || display_number(rounded),
            |places| format!("{rounded:.places$}"),
        );
    // Only the zeros after a decimal point say nothing: 730 is not 73
    let shown = if shown.contains('.') {
        shown.trim_end_matches('0').trim_end_matches('.')
    } else {
        &shown
    };
    format!("about {shown}")
}

/// One input's value as the report writes it: "about" its value; or, when
/// the runs cannot tell it from 0, the most it may be worth (ADR-083's
/// addendum of 2026-12-17), since a 0 reads as "not worth finding out"
fn worth(input: &InputValue, runs: usize) -> String {
    input.under().map_or_else(
        || about(input.value),
        |under| {
            format!(
                "under {}, which {} runs cannot tell from 0",
                about(under),
                display_whole(crate::core::precision::count(runs))
            )
        },
    )
}

/// The heading line of the section
pub(super) fn decision_heading(figures: &DecisionFigures) -> String {
    let goal = if figures.minimize {
        "minimize"
    } else {
        "maximize"
    };
    format!(
        "Decision: {goal} {} ({} runs)",
        figures.objective, figures.runs
    )
}

/// The section's lines, under its heading
pub(super) fn decision_lines(figures: &DecisionFigures) -> Vec<String> {
    let width = figures
        .options
        .iter()
        .map(|o| o.name.chars().count())
        .max()
        .unwrap_or(0);
    let mut lines = vec!["Options (mean, and the share of runs it is best in):".to_string()];
    for option in &figures.options {
        lines.push(format!(
            "   {:<width$}  {}  best in {} of runs",
            option.name,
            display_number(option.mean),
            chance(option.best_share, 1),
        ));
    }
    let runner_up = &figures.runner_up;
    let ahead = format!(
        "Best: {}, ahead of {} by {}",
        figures.best,
        runner_up.name,
        about(runner_up.difference)
    );
    lines.push(if runner_up.told_apart {
        format!("{ahead}; the simulation tells the two apart")
    } else {
        format!("{ahead}; the simulation cannot tell the two apart, and more runs would")
    });
    lines.push(format!(
        "Knowing every uncertain input before choosing (EVPI) is worth {}; a study that costs more is not worth buying",
        about(figures.evpi)
    ));
    if !figures.inputs.is_empty() {
        lines.push("Knowing one input before choosing is worth, largest first:".to_string());
        let named = figures
            .inputs
            .iter()
            .map(|i| i.input.chars().count())
            .max()
            .unwrap_or(0);
        for input in &figures.inputs {
            lines.push(format!(
                "   {:<named$}  {}",
                input.input,
                worth(input, figures.runs)
            ));
        }
    }
    if !figures.not_read.is_empty() {
        lines.push(format!(
            "Not read by {}, worth 0: {}",
            figures.objective,
            figures.not_read.join(", ")
        ));
    }
    if !figures.not_checked.is_empty() {
        lines.push(format!(
            "Columns not valued (each is many inputs): {}",
            figures.not_checked.join(", ")
        ));
    }
    if figures.runs < FIRM_RUNS {
        lines.push(format!(
            "With fewer than {} runs the values lean low; more runs would firm them up",
            display_whole(5_000.0)
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monte_carlo::decision::{InputValue, OptionFigures, RunnerUp};

    fn stall(runs: usize, told_apart: bool) -> DecisionFigures {
        let option = |name: &str, mean: f64, best_share: f64| OptionFigures {
            name: name.to_string(),
            mean,
            best_share,
            draws: Vec::new(),
        };
        DecisionFigures {
            objective: "season.profit".to_string(),
            minimize: false,
            options: vec![option("open", -500.0, 0.5), option("closed", -2000.0, 0.5)],
            best: "open".to_string(),
            runner_up: RunnerUp {
                name: "closed".to_string(),
                difference: 1500.0,
                standard_error: 10.0,
                told_apart,
            },
            evpi: 1500.0,
            evpi_standard_error: 5.0,
            runs,
            inputs: vec![
                InputValue {
                    input: "weather".to_string(),
                    value: 1500.4,
                    estimate: 1500.4,
                    standard_error: 3.0,
                    by_value: true,
                    groups: 2,
                },
                InputValue {
                    input: "cost".to_string(),
                    value: 0.0,
                    estimate: -24.0,
                    standard_error: 22.8,
                    by_value: false,
                    groups: 20,
                },
            ],
            not_read: vec!["mood".to_string()],
            not_checked: vec!["months.demand".to_string()],
        }
    }

    #[test]
    fn values_are_about_three_digits() {
        assert_eq!(about(0.0), "0");
        assert_eq!(about(1500.4), "about 1,500");
        assert_eq!(about(2956.38), "about 2,960");
        assert_eq!(about(-1234.5), "about -1,230");
        assert_eq!(about(51.234), "about 51.2");
        assert_eq!(about(0.30631), "about 0.306");
    }

    /// E-SIMULATE-ABOUT-DROPS-ZEROS: a figure from 100 to 999 has no
    /// decimals, and its zeros are its own. The food truck's EVPI at 500
    /// draws and seed 3, 729.97 (its draws summed in Python), was printed as
    /// "about 73". The others are rounded to three digits by hand
    #[test]
    fn a_whole_number_keeps_its_zeros() {
        for (value, shown) in [
            (729.97, "about 730"),
            (100.0, "about 100"),
            (150.0, "about 150"),
            (700.0, "about 700"),
            (-990.0, "about -990"),
            (99.96, "about 100"),
            (999.6, "about 1,000"),
            (20.04, "about 20"),
            (0.5, "about 0.5"),
        ] {
            assert_eq!(about(value), shown, "{value}");
        }
    }

    #[test]
    fn the_section_gives_the_best_the_evpi_and_each_input_largest_first() {
        let figures = stall(10_000, true);
        assert_eq!(
            decision_heading(&figures),
            "Decision: maximize season.profit (10000 runs)"
        );
        assert_eq!(
            decision_lines(&figures),
            vec![
                "Options (mean, and the share of runs it is best in):",
                "   open    -500.00  best in 50.0% of runs",
                "   closed  -2,000.00  best in 50.0% of runs",
                "Best: open, ahead of closed by about 1,500; the simulation tells the two apart",
                "Knowing every uncertain input before choosing (EVPI) is worth about 1,500; a study that costs more is not worth buying",
                "Knowing one input before choosing is worth, largest first:",
                "   weather  about 1,500",
                "   cost     under about 68.4, which 10,000 runs cannot tell from 0",
                "Not read by season.profit, worth 0: mood",
                "Columns not valued (each is many inputs): months.demand",
            ]
        );
    }

    /// F-VALUE-OF-INFORMATION-UNSURE-ZERO's case: `unknown.monday_recapture`,
    /// estimate 155, standard error 119 at 5,000 runs, worth 262 at
    /// 200,000 (272 to 277 by a fine-binned reference), was printed as 0.
    /// The most it may be worth is 155 + 3 x 119 = 512, by hand; an input
    /// whose standard error is 0 never changes the choice, and is 0
    #[test]
    fn a_value_the_runs_cannot_tell_from_0_is_printed_as_a_bound() {
        let unsure = |estimate: f64, standard_error: f64| InputValue {
            input: "unknown.monday_recapture".to_string(),
            estimate,
            standard_error,
            ..InputValue::default()
        };
        assert_eq!(
            worth(&unsure(155.0, 119.0), 5_000),
            "under about 512, which 5,000 runs cannot tell from 0"
        );
        // An estimate below 0 is the estimator's lean: floored at 0
        assert_eq!(
            worth(&unsure(-40.0, 119.0), 5_000),
            "under about 357, which 5,000 runs cannot tell from 0"
        );
        assert_eq!(worth(&unsure(0.0, 0.0), 5_000), "0");
    }

    /// The blind cases' lines: (estimate, standard error, runs, the line,
    /// `under`), each worked by hand by the agent that wrote them
    const BLIND_LINES: [(f64, f64, usize, &str, Option<f64>); 15] = [
        (
            155.0,
            119.0,
            5_000,
            "under about 512, which 5,000 runs cannot tell from 0",
            Some(512.0),
        ),
        // 3 > 3 is false: not reported
        (
            3.0,
            1.0,
            5_000,
            "under about 6, which 5,000 runs cannot tell from 0",
            Some(6.0),
        ),
        (3.001, 1.0, 5_000, "about 3", None),
        (3.01, 1.0, 5_000, "about 3.01", None),
        (
            0.0,
            1.0,
            5_000,
            "under about 3, which 5,000 runs cannot tell from 0",
            Some(3.0),
        ),
        (
            -50.0,
            20.0,
            5_000,
            "under about 60, which 5,000 runs cannot tell from 0",
            Some(60.0),
        ),
        (0.0, 0.0, 5_000, "0", None),
        (
            0.000_030,
            0.000_031,
            5_000,
            "under about 0.000123, which 5,000 runs cannot tell from 0",
            Some(0.000_123),
        ),
        (
            1_234_567.0,
            600_000.0,
            5_000,
            "under about 3,030,000, which 5,000 runs cannot tell from 0",
            Some(3_034_567.0),
        ),
        (
            1_200_000.0,
            500_000.0,
            5_000,
            "under about 2,700,000, which 5,000 runs cannot tell from 0",
            Some(2_700_000.0),
        ),
        // 999.6 rounds up across the power of ten
        (
            0.0,
            333.2,
            5_000,
            "under about 1,000, which 5,000 runs cannot tell from 0",
            Some(999.6),
        ),
        (
            0.0,
            2.0,
            1,
            "under about 6, which 1 runs cannot tell from 0",
            Some(6.0),
        ),
        (
            0.0,
            2.0,
            1_000_000,
            "under about 6, which 1,000,000 runs cannot tell from 0",
            Some(6.0),
        ),
        (
            0.0,
            2.0,
            999,
            "under about 6, which 999 runs cannot tell from 0",
            Some(6.0),
        ),
        (
            0.0,
            0.000_000_1,
            5_000,
            "under about 0.0000003, which 5,000 runs cannot tell from 0",
            Some(3e-7),
        ),
    ];

    /// Blind cases (ADR-090), written by a fresh agent from ADR-083's
    /// addendum of 2026-12-17 alone, each figure worked by hand there:
    /// (estimate, standard error, runs, the line, `under`)
    #[test]
    fn blind_cases_of_the_printed_line() {
        for (estimate, standard_error, runs, line, under) in BLIND_LINES {
            let value = if estimate > 3.0 * standard_error {
                estimate
            } else {
                0.0
            };
            let input = InputValue {
                input: "x".to_string(),
                value,
                estimate,
                standard_error,
                ..InputValue::default()
            };
            assert_eq!(worth(&input, runs), line, "{estimate} {standard_error}");
            match (input.under(), under) {
                (Some(got), Some(want)) => {
                    assert!((got - want).abs() <= 1e-9 * want.abs(), "{got} {want}");
                },
                (got, want) => assert_eq!(got, want),
            }
        }
    }

    /// Blind cases (ADR-090), as above: reported values, and a standard
    /// error of 0
    #[test]
    fn blind_cases_of_a_reported_value() {
        for (value, standard_error, line) in [
            (1500.4, 1.0, "about 1,500"),
            (51.234, 1.0, "about 51.2"),
            (0.30631, 0.01, "about 0.306"),
            (1_234_567.0, 1.0, "about 1,230,000"),
            (999.6, 1.0, "about 1,000"),
            (0.099_999_6, 0.001, "about 0.1"),
            (5.0, 0.0, "about 5"),
        ] {
            let input = InputValue {
                value,
                estimate: value,
                standard_error,
                ..InputValue::default()
            };
            assert_eq!(worth(&input, 5_000), line);
            assert_eq!(input.under(), None);
        }
        let below = InputValue {
            estimate: -1.0,
            ..InputValue::default()
        };
        assert_eq!((worth(&below, 5_000).as_str(), below.under()), ("0", None));
    }

    #[test]
    fn few_runs_and_close_options_say_so() {
        let mut figures = stall(1_000, false);
        figures.minimize = true;
        figures.inputs.clear();
        figures.not_read.clear();
        figures.not_checked.clear();
        assert_eq!(
            decision_heading(&figures),
            "Decision: minimize season.profit (1000 runs)"
        );
        let lines = decision_lines(&figures);
        assert_eq!(
            lines[3],
            "Best: open, ahead of closed by about 1,500; the simulation cannot tell the two apart, and more runs would"
        );
        assert_eq!(
            lines.last().map(String::as_str),
            Some("With fewer than 5,000 runs the values lean low; more runs would firm them up")
        );
        assert_eq!(lines.len(), 6);
    }
}
