//! Check 2 of ADR-082: near a turning point. The swept output is not
//! monotonic in an input, its worst point is inside the sweep (not at an
//! end), and that point is within a quarter of the swept width of the plan.
//! "Worst" follows the output's direction, as `forge variance` decides it;
//! when the direction is unknown, the turning point nearest the plan is
//! named as the lowest or the highest. A turning point that is the best one
//! is what a modeller sets a plan at, and is not reported.

use super::{figure, sweep, Finding, Run, TURNING_POINT_NEAR};
use crate::cli::commands::analysis::{better_direction, calculate_with_override};
use crate::core::ArrayCalculator;
use crate::types::ParsedModel;
use serde::Serialize;

/// The figures of a turning point near the plan.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Figures {
    /// The input swept, its plan figure and the sweep's ends
    pub input: String,
    pub input_plan: f64,
    pub range: sweep::Range,
    /// `higher`, `lower` or `unknown`: which way is good for the output
    pub direction: &'static str,
    /// `lowest` or `highest`: the turning point
    pub kind: &'static str,
    /// Where the turning point is, and the output there
    pub at: f64,
    pub value: f64,
    /// The output at the two ends of the sweep
    pub ends: [f64; 2],
}

impl Figures {
    /// The same input, turning at the same point to the same value.
    pub(super) fn alike(&self, other: &Self) -> bool {
        self.input == other.input
            && self.at.to_bits() == other.at.to_bits()
            && self.value.to_bits() == other.value.to_bits()
    }
}

/// The turning points near the plan, for each of `outputs` of `model` (at
/// plan) and each input it reads.
pub(super) fn check(model: &ParsedModel, outputs: &[String], run: &mut Run<'_>) -> Vec<Finding> {
    let mut findings = Vec::new();
    for output in outputs {
        let calc = ArrayCalculator::new(model.clone());
        let read = calc.inputs_of_scalar(output);
        run.calculations += 1;
        // An output that fails at plan is listed by the break-even check
        let Ok(at_plan) = calc.calculate_scalar(output) else {
            continue;
        };
        let direction = crate::cli::commands::scalar(model, output)
            .map_or("unknown", |v| better_direction(output, v, v));
        for input in &read {
            findings.extend(on_input(model, (output, at_plan, direction), input, run));
        }
    }
    findings
}

fn on_input(
    model: &ParsedModel,
    (output, at_plan, direction): (&str, f64, &'static str),
    input: &str,
    run: &mut Run<'_>,
) -> Option<Finding> {
    let plan = run.input(model, input, "for a turning point")?;
    let Some((text, values, range)) =
        sweep::of(run, input, plan).and_then(|r| sweep::points(r, plan))
    else {
        run.skip(
            input,
            "was not swept: it is 0 at plan, with no tornado range or distribution".to_string(),
        );
        return None;
    };
    run.calculations += values.len();
    let swept: Result<Vec<(f64, f64)>, _> = values
        .iter()
        .map(|x| calculate_with_override(model, input, *x, output).map(|y| (*x, y)))
        .collect();
    let mut points = match swept {
        Ok(points) => points,
        Err(e) => {
            run.skip(
                input,
                format!(
                    "was not swept: {output} fails somewhere from {} to {}: {e}",
                    figure(range.low),
                    figure(range.high)
                ),
            );
            return None;
        },
    };
    run.moved(input);
    if !values.iter().any(|x| x.to_bits() == plan.to_bits()) {
        points.push((plan, at_plan));
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    let width = range.high - range.low;
    let (k, kind) = turning(&points, plan, width, direction)?;
    let (at, value) = points[k];
    let ends = [points[0].1, points[points.len() - 1].1];
    let worst = if direction == "unknown" {
        "a turning point".to_string()
    } else {
        "its worst point".to_string()
    };
    let says = format!(
        "{output} is {} at plan, and across {input} from {} to {} it is {kind}, {}, at {}, {} \
         from the plan figure of {}: the plan sits near {worst}. It is {} at {} and {} at {}.",
        figure(at_plan),
        figure(range.low),
        figure(range.high),
        figure(value),
        figure(at),
        figure((at - plan).abs()),
        figure(plan),
        figure(ends[0]),
        figure(points[0].0),
        figure(ends[1]),
        figure(points[points.len() - 1].0),
    );
    Some(Finding {
        check: "near_turning_point",
        output: output.to_string(),
        also: Vec::new(),
        input: Some(input.to_string()),
        plan: at_plan,
        command: sweep::command(run, input, &text, output),
        says,
        weight: -(at - plan).abs() / width,
        figures: super::Figures::Turning(Figures {
            input: input.to_string(),
            input_plan: plan,
            range,
            direction,
            kind,
            at,
            value,
            ends,
        }),
    })
}

/// The turning point of `points` (sorted by the input) to report: the
/// worst, for an output whose direction is known, or the lowest or highest
/// nearest the plan for one whose direction is not; inside the sweep, lower
/// (or higher) than both its ends, and within a quarter of `width` of
/// `plan`. Its index and whether it is the lowest or the highest. A sweep
/// in which two neighbouring points give the same output is a step or a
/// plateau (a year, a month, a count of something), not a curve: none. And
/// the output moves toward the point on both sides, over the two points
/// before it and the two after: a jump through a pole (`1 / (x - 9.5)`,
/// from -2 to 2) is not a turning point.
fn turning(
    points: &[(f64, f64)],
    plan: f64,
    width: f64,
    direction: &str,
) -> Option<(usize, &'static str)> {
    if points
        .windows(2)
        .any(|w| w[0].1.to_bits() == w[1].1.to_bits())
    {
        return None;
    }
    let last = points.len() - 1;
    let largest = points.iter().fold(0.0_f64, |m, p| m.max(p.1.abs()));
    let tiny = 1e-9 * largest;
    let (y_first, y_last) = (points[0].1, points[last].1);
    let lowest = (0..=last).fold(0, |k, j| if points[j].1 < points[k].1 { j } else { k });
    let highest = (0..=last).fold(0, |k, j| if points[j].1 > points[k].1 { j } else { k });
    let candidates: &[(usize, &'static str)] = match direction {
        "higher" => &[(lowest, "lowest")],
        "lower" => &[(highest, "highest")],
        _ => &[(lowest, "lowest"), (highest, "highest")],
    };
    candidates
        .iter()
        .copied()
        .filter(|&(k, kind)| {
            let y = points[k].1;
            let sign = if kind == "lowest" { 1.0 } else { -1.0 };
            let inside = sign * (y_first - y) > tiny && sign * (y_last - y) > tiny;
            // Toward the point: each of the two before it and the two after
            // is further from it than the next one in
            let toward = (k.saturating_sub(2)..k)
                .all(|j| sign * (points[j].1 - points[j + 1].1) > 0.0)
                && (k..(k + 2).min(last)).all(|j| sign * (points[j + 1].1 - points[j].1) > 0.0);
            inside && toward && (points[k].0 - plan).abs() <= TURNING_POINT_NEAR * width
        })
        .min_by(|a, b| {
            (points[a.0].0 - plan)
                .abs()
                .total_cmp(&(points[b.0].0 - plan).abs())
        })
}

#[cfg(test)]
mod tests {
    use super::super::tests::{files, of};
    use super::super::{Figures as Any, Finding};
    use super::*;
    use crate::cli::forge;

    fn turned(finding: &Finding) -> Option<&Figures> {
        match &finding.figures {
            Any::Turning(f) => Some(f),
            _ => None,
        }
    }

    fn turns(found: &super::super::Insights) -> Vec<&Finding> {
        found
            .findings
            .iter()
            .filter(|f| f.check == "near_turning_point")
            .collect()
    }

    /// A floating sauna (roadmap F-INSIGHTS): its first members are its
    /// regulars, each of whom spent more as a drop-in than a membership
    /// brings; later members are new people. So the year's profit falls
    /// with the first members and rises again: 30,000 with none, lowest
    /// near 10 a month and 20,640 at the plan's 12.
    const SAUNA: &str = "_forge_version: \"5.1.0\"
sauna:
  members: 12               # new members a month, at the fee for three visits
  fee: 79
  dropin_price: 30
  regular_visits: 8         # drop-in visits a month the first members made
  regulars: 30              # members after whom none is a former regular
  other_profit: 30000       # the rest of the year
year:
  lost_per_member:
    formula: \"=sauna.dropin_price * sauna.regular_visits * MAX(0, 1 - sauna.members / sauna.regulars)\"
  profit:
    formula: \"=sauna.other_profit + 12 * sauna.members * (sauna.fee - lost_per_member)\"
";

    #[test]
    fn the_saunas_plan_of_twelve_members_sits_near_its_worst_point() {
        let (_dir, file) = files(&[("sauna.yaml", SAUNA)]);
        let found = of(&file);
        let all = turns(&found);
        // The members, and nothing else: the rest move the profit one way
        assert_eq!(all.len(), 1, "{:?}", found.findings);
        let members = all[0];
        assert_eq!(members.input.as_deref(), Some("sauna.members"));
        let f = turned(members).unwrap();
        assert_eq!((f.direction, f.kind), ("higher", "lowest"));
        assert_eq!(f.range.from, "plan");
        assert_eq!(figure(f.at), "10");
        assert_eq!(figure(members.plan), "20,640");
        assert_eq!(
            members.says,
            "year.profit is 20,640 at plan, and across sauna.members from 6 to 18 it is \
             lowest, 20,280, at 10, 2 from the plan figure of 12: the plan sits near its worst \
             point. It is 21,864 at 6 and 26,328 at 18."
        );
        let path = file.display().to_string();
        assert_eq!(
            members.command,
            format!(
                "forge sensitivity {path} --vary sauna.members --range 6,18,1 --output-var \
                 year.profit"
            )
        );
        let words: Vec<&str> = members.command.split_whitespace().skip(1).collect();
        let out = forge(&words).printed();
        assert!(out.contains("20,280"), "{out}");
        assert!(out.contains("21,864"), "{out}");
        // A break-even is not a turning point
        let bagel = of(std::path::Path::new("examples/bagel/bagel.yaml"));
        assert!(turned(&bagel.findings[0]).is_none());
        assert_eq!(turns(&bagel).len(), 0, "{:?}", bagel.findings);
    }

    #[test]
    fn a_best_point_far_points_and_ends_are_not_turning_points() {
        let up = |x: f64| -(x - 10.0).powi(2);
        let points: Vec<(f64, f64)> = (0..=20)
            .map(|k| {
                let x = 0.5f64.mul_add(f64::from(k), 5.0);
                (x, up(x))
            })
            .collect();
        // A profit at its best near the plan: what the modeller meant
        assert_eq!(turning(&points, 10.0, 10.0, "higher"), None);
        // A cost at its highest is its worst
        assert_eq!(turning(&points, 10.0, 10.0, "lower"), Some((10, "highest")));
        // With no direction, named as it is
        assert_eq!(
            turning(&points, 10.0, 10.0, "unknown"),
            Some((10, "highest"))
        );
        // Far from the plan: nothing
        assert_eq!(turning(&points, 5.0, 10.0, "lower"), None);
        // A slope has its extremes at the ends
        let slope: Vec<(f64, f64)> = points.iter().map(|p| (p.0, p.0 * 3.0)).collect();
        assert_eq!(turning(&slope, 10.0, 10.0, "unknown"), None);
        // Flat: no point is lower than the ends
        let flat: Vec<(f64, f64)> = points.iter().map(|p| (p.0, 1.0)).collect();
        assert_eq!(turning(&flat, 10.0, 10.0, "higher"), None);
        // A step, as a year or a count goes: up by one, then down
        let step: Vec<(f64, f64)> = points
            .iter()
            .map(|p| (p.0, if (9.0..11.0).contains(&p.0) { 5.0 } else { 4.0 }))
            .collect();
        assert_eq!(turning(&step, 10.0, 10.0, "unknown"), None);
        // Of a lowest and a highest, the one nearer the plan
        let wave: Vec<(f64, f64)> = points.iter().map(|p| (p.0, (p.0 - 5.0).sin())).collect();
        let found = turning(&wave, 7.0, 10.0, "unknown");
        assert_eq!(found.map(|(_, kind)| kind), Some("highest"));
    }

    #[test]
    fn a_tornado_range_and_a_distribution_set_the_sweep_and_an_input_at_zero_has_none() {
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  x: {value: 10, formula: \"=MC.Uniform(5, 15)\"}
  k: 0
  w: 3.2
  y: {formula: \"=(x - 9) ^ 2 + k + (w - 3.5) ^ 2\"}
tornado:
  output: y
  inputs:
    - {name: w, low: 2, high: 5}
",
        )]);
        let found = of(&file);
        let all = turns(&found);
        let inputs: Vec<(&str, &str)> = all
            .iter()
            .map(|f| {
                let t = turned(f).unwrap();
                (t.input.as_str(), t.range.from)
            })
            .collect();
        // y has no direction: its lowest is named, near the plan for both,
        // each a tenth of its sweep away, in the order y reads them
        assert_eq!(
            inputs,
            [("a.w", "tornado"), ("a.x", "distribution")],
            "{all:?}"
        );
        assert!(
            all[0].says.contains("near a turning point"),
            "{}",
            all[0].says
        );
        assert!(all[1].command.ends_with(" --plan"), "{}", all[1].command);
        assert!(found
            .not_checked
            .iter()
            .any(|n| n.name == "a.k" && n.why.contains("was not swept")));
    }

    #[test]
    fn a_sweep_that_fails_somewhere_and_an_output_that_fails_at_plan_say_nothing() {
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  x: 10
  y: {formula: \"=SQRT(x - 6) + (x - 10) ^ 2\"}
  z: {formula: \"=1 / (x - 10)\"}
",
        )]);
        let found = of(&file);
        assert_eq!(turns(&found).len(), 0, "{:?}", found.findings);
    }

    #[test]
    fn an_input_whose_sweep_or_end_fails_is_listed_with_why_and_not_counted() {
        // Plan 11: swept over 5 to 17, which holds 10, where z divides by 0;
        // a tenth below the plan is 9.9, where y does
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  x: 11
  y: {formula: \"=1 / (x - 9.9)\"}
  z: {formula: \"=1 / (x - 10)\"}
",
        )]);
        let found = of(&file);
        let why: Vec<&str> = found.not_checked.iter().map(|n| n.why.as_str()).collect();
        assert!(
            why.iter()
                .any(|w| w.starts_with("was not moved to 9.90: a.y fails there")),
            "{why:?}"
        );
        assert!(
            why.iter()
                .any(|w| w.starts_with("was not swept: a.z fails somewhere from 5 to 17")),
            "{why:?}"
        );
        // The sweep of y, which fails nowhere in it, was made
        assert_eq!(found.checked.inputs, 1);
    }

    #[test]
    fn two_outputs_alike_are_one_turning_point() {
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  x: 10
  y: {formula: \"=(x - 9) ^ 2\"}
  z: {formula: \"=(x - 9) ^ 2\"}
",
        )]);
        let found = of(&file);
        let all = turns(&found);
        assert_eq!(all.len(), 1, "{:?}", found.findings);
        assert_eq!(all[0].also, ["a.z"]);
    }
}
