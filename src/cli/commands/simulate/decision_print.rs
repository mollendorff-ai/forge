//! How `forge simulate` prints the decision made on its draws (ADR-083,
//! decision 6): the options, the best, what knowing every input first is
//! worth, and each input's value, largest first.

use crate::cli::commands::report::{display_number, display_whole};
use crate::monte_carlo::decision::DecisionFigures;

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
    let shown = display_number(rounded);
    format!(
        "about {}",
        shown.trim_end_matches('0').trim_end_matches('.')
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
            "   {:<width$}  {}  best in {:.1}% of runs",
            option.name,
            display_number(option.mean),
            option.best_share * 100.0,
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
                about(input.value)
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
                "   cost     0",
                "Not read by season.profit, worth 0: mood",
                "Columns not valued (each is many inputs): months.demand",
            ]
        );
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
