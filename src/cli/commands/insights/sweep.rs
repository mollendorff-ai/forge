//! How far each input is swept (ADR-082, decision 2): the tornado's `low` and
//! `high` when the model gives them; else, for an uncertain input, the P5
//! and P95 of its distribution; else half to one and a half times its plan
//! figure. An input at 0 with neither is not swept. A sweep is 21 points,
//! evenly spaced, as `forge sensitivity --range` lays them out, so that the
//! command a finding prints calculates the same points. An input whose plan
//! figure is a whole number (a year, a count, a price of 16) is swept over
//! whole numbers when its sweep spans ten of them or more: between them, a
//! replacement in year 11.55 is no replacement at all, and the one whole
//! year in a sweep stands out. A narrower one (a multiplier of 1, a count of
//! 3 shops) has too few whole numbers to show a curve, and is swept as any
//! other.

use super::{tidy, word, Run, SWEEP_POINTS, SWEEP_SHARE};
use crate::cli::commands::analysis::parse_range;
use crate::monte_carlo::distributions::parse_distribution;
use crate::tornado::TornadoConfig;
use crate::types::ParsedModel;
use serde::Serialize;
use std::collections::BTreeMap;

/// The two ends of an input's sweep, and where they come from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Range {
    pub low: f64,
    pub high: f64,
    /// `tornado`, `distribution` (its P5 and P95) or `plan` (half to one and
    /// a half times the plan figure)
    pub from: &'static str,
}

/// The ranges the model writes, by the inputs' full names: its tornado's,
/// then its distributions' P5 and P95, read from the model before it is set
/// at plan.
pub(super) fn written(yaml: &yaml_serde::Value, model: &ParsedModel) -> BTreeMap<String, Range> {
    let tornado = yaml
        .get("tornado")
        .and_then(|t| yaml_serde::from_value::<TornadoConfig>(t.clone()).ok())
        .unwrap_or_default();
    let mut ranges: BTreeMap<String, Range> = tornado
        .inputs
        .iter()
        .filter_map(|input| {
            crate::cli::commands::input_name(model, &input.name)
                .ok()
                .map(|full| {
                    let range = Range {
                        low: input.low.min(input.high),
                        high: input.low.max(input.high),
                        from: "tornado",
                    };
                    (full, range)
                })
        })
        .collect();
    let uncertain = crate::monte_carlo::engine::plan_of(model).unwrap_or_default();
    let distributions: Vec<(String, Range)> = uncertain
        .keys()
        .filter_map(|name| {
            crate::cli::commands::scalar(model, name)
                .and_then(|s| s.formula.as_deref())
                .and_then(|f| parse_distribution(f.trim().trim_start_matches('=')).ok())
                .map(|d| {
                    let range = Range {
                        low: d.inverse_cdf(0.05),
                        high: d.inverse_cdf(0.95),
                        from: "distribution",
                    };
                    (name.clone(), range)
                })
        })
        .collect();
    for (name, range) in distributions {
        ranges.entry(name).or_insert(range);
    }
    ranges
}

/// The sweep of `input`, whose plan figure is `plan`: the range the model
/// writes, or half to one and a half times the plan; `None` for an input at
/// 0 with no range written.
pub(super) fn of(run: &Run<'_>, input: &str, plan: f64) -> Option<Range> {
    run.ranges.get(input).copied().or_else(|| {
        (plan != 0.0).then(|| {
            let (a, b) = (plan * (1.0 - SWEEP_SHARE), plan * (1.0 + SWEEP_SHARE));
            Range {
                low: a.min(b),
                high: a.max(b),
                from: "plan",
            }
        })
    })
}

/// How many whole numbers a sweep spans for it to be swept over them.
const WHOLE_SPAN: f64 = 10.0;

/// The points of a sweep of an input whose plan figure is `plan`, the
/// `--range` text that gives them as `forge sensitivity` reads it, and the
/// range they cover; `None` for a range of no width.
pub(super) fn points(range: Range, plan: f64) -> Option<(String, Vec<f64>, Range)> {
    let steps = crate::core::precision::count(SWEEP_POINTS - 1);
    let (floor, ceil) = (range.low.floor(), range.high.ceil());
    let (low, high, step) = if plan.fract() == 0.0 && ceil - floor >= WHOLE_SPAN {
        (floor, ceil, ((ceil - floor) / steps).round().max(1.0))
    } else {
        let (low, high) = (tidy(range.low), tidy(range.high));
        (low, high, tidy((high - low) / steps))
    };
    let text = format!("{low},{high},{step}");
    let covered = Range { low, high, ..range };
    (high > low)
        .then(|| parse_range(&text).ok())
        .flatten()
        .map(|values| (text, values, covered))
}

/// `forge sensitivity` of `output` over the sweep of `input`: the command
/// that shows the output at each point.
pub(super) fn command(run: &Run<'_>, input: &str, range: &str, output: &str) -> String {
    let range = if range.starts_with('-') {
        format!("--range={range}")
    } else {
        format!("--range {range}")
    };
    format!(
        "forge sensitivity {} --vary {} {range} --output-var {}{}",
        run.file(),
        word(input),
        word(output),
        if run.uncertain { " --plan" } else { "" },
    )
}

#[cfg(test)]
mod tests {
    use super::super::tests::files;
    use super::*;
    use std::path::Path;

    fn yaml(file: &Path) -> (yaml_serde::Value, ParsedModel) {
        let text = crate::parser::read_model_text(file).unwrap_or_default();
        let yaml = crate::parser::read_yaml(&text).unwrap_or_default();
        let model = crate::parser::parse_model(file);
        assert!(model.is_ok(), "{model:?}");
        (yaml, model.unwrap_or_default())
    }

    #[test]
    fn the_tornado_comes_first_then_the_distributions() {
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  price: {value: 10, formula: \"=MC.Uniform(8, 12)\"}
  units: {value: 100, formula: \"=MC.Uniform(50, 150)\"}
  cost: 4
  profit: {formula: \"=(price - cost) * units\"}
tornado:
  output: profit
  inputs:
    - {name: price, low: 12, high: 7}
    - {name: nowhere, low: 1, high: 2}
",
        )]);
        let (yaml, model) = yaml(&file);
        let ranges = written(&yaml, &model);
        assert_eq!(
            ranges.get("a.price"),
            Some(&Range {
                low: 7.0,
                high: 12.0,
                from: "tornado"
            })
        );
        let units = ranges.get("a.units").copied().unwrap_or_default();
        assert_eq!(units.from, "distribution");
        assert!((units.low - 55.0).abs() < 1e-9 && (units.high - 145.0).abs() < 1e-9);
        assert_eq!(ranges.len(), 2);
    }

    #[test]
    fn a_sweep_without_a_range_is_half_to_one_and_a_half_times_the_plan() {
        let (_dir, file) = files(&[("m.yaml", "_forge_version: \"5.1.0\"\nx: 1\n")]);
        let run = Run::new(&file);
        assert_eq!(
            of(&run, "x", -4.0),
            Some(Range {
                low: -6.0,
                high: -2.0,
                from: "plan"
            })
        );
        assert_eq!(of(&run, "x", 0.0), None);
        let range = |low, high| Range {
            low,
            high,
            from: "plan",
        };
        let (text, values, _) = points(range(0.3, 0.9), 0.6).unwrap_or_default();
        assert_eq!(text, "0.3,0.9,0.03");
        assert_eq!(values.len(), SWEEP_POINTS);
        // A whole number is swept over whole numbers, its ends rounded out
        let (text, values, covered) = points(range(5.5, 16.5), 11.0).unwrap_or_default();
        assert_eq!(text, "5,17,1");
        assert_eq!(values.len(), 13);
        assert_eq!((covered.low, covered.high), (5.0, 17.0));
        let (text, _, _) = points(range(2400.0, 7200.0), 4800.0).unwrap_or_default();
        assert_eq!(text, "2400,7200,240");
        // A whole number of a narrow sweep is swept as any other
        let (text, values, covered) = points(range(0.5, 1.5), 1.0).unwrap_or_default();
        assert_eq!(text, "0.5,1.5,0.05");
        assert_eq!(values.len(), SWEEP_POINTS);
        assert_eq!((covered.low, covered.high), (0.5, 1.5));
        assert_eq!(points(range(1.0, 1.0), 1.0), None);
        assert_eq!(points(range(0.5, 0.5), 0.5), None);
        assert_eq!(
            command(&run, "x", "-6,-2,0.2", "y"),
            format!(
                "forge sensitivity {} --vary x --range=-6,-2,0.2 --output-var y",
                run.file()
            )
        );
    }
}
