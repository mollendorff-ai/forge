//! Check 1 of ADR-082: an output reaches 0 when an input moves by at most
//! 10% of its plan figure. One finding per output, listing each input that
//! does, nearest first, with its break-even from `forge break-even`'s own
//! bisection, searched within that 10%.

use super::{figure, flag, percent, tidy, word, Finding, Run, BREAK_EVEN_BAND};
use crate::cli::commands::analysis::{calculate_with_override, seek, BREAK_EVEN_TOLERANCE};
use crate::core::ArrayCalculator;
use crate::types::ParsedModel;
use serde::Serialize;

/// An input whose break-even is near its plan figure.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Near {
    pub input: String,
    /// The input's plan figure
    pub plan: f64,
    /// The input at which the output is 0
    pub break_even: f64,
    /// How far that is from the plan figure, as a share of it
    pub moved: f64,
    /// `forge break-even`, with the bounds searched
    pub command: String,
}

/// The figures of a near break-even.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Figures {
    /// The inputs the output reads
    pub read: usize,
    /// Those whose break-even is near, nearest first
    pub inputs: Vec<Near>,
}

impl Figures {
    /// The same inputs, each with a break-even within [`ALIKE`] of its plan
    /// figure of the other's: two outputs equal by formula, or one a
    /// multiple of the other (a margin and a return, both of a profit),
    /// whose bisections stop a little apart.
    pub(super) fn alike(&self, other: &Self) -> bool {
        self.inputs.len() == other.inputs.len()
            && self.inputs.iter().zip(&other.inputs).all(|(a, b)| {
                a.input == b.input && (a.break_even - b.break_even).abs() <= ALIKE * a.plan.abs()
            })
    }
}

/// How close two break-evens of an input are, as a share of its plan
/// figure, for two findings to say the same.
const ALIKE: f64 = 0.001;

/// The break-evens near the plan, for each of `outputs` of `model` (at plan).
pub(super) fn check(model: &ParsedModel, outputs: &[String], run: &mut Run<'_>) -> Vec<Finding> {
    outputs
        .iter()
        .filter_map(|output| on_output(model, output, run))
        .collect()
}

fn on_output(model: &ParsedModel, output: &str, run: &mut Run<'_>) -> Option<Finding> {
    let calc = ArrayCalculator::new(model.clone());
    let read = calc.inputs_of_scalar(output);
    run.calculations += 1;
    let at_plan = match calc.calculate_scalar(output) {
        Ok(0.0) => {
            run.skip(output, "is 0 at plan".to_string());
            return None;
        },
        Ok(y) => y,
        Err(e) => {
            run.skip(output, format!("is not calculated at plan: {e}"));
            return None;
        },
    };
    run.output(output);
    let mut near: Vec<Near> = read
        .iter()
        .filter_map(|input| on_input(model, (output, at_plan), input, run))
        .collect();
    if near.is_empty() {
        return None;
    }
    near.sort_by(|a, b| a.moved.total_cmp(&b.moved).then(a.input.cmp(&b.input)));
    let first = &near[0];
    let which = if near.len() == read.len() {
        format!("the {}", read.len())
    } else {
        format!("{} of the {}", near.len(), read.len())
    };
    let says = format!(
        "{output} is {} at plan and reaches 0 when any of {which} inputs it reads moves by {} \
         or less from its plan figure; nearest, {} at {} against {} ({} away).",
        figure(at_plan),
        percent(BREAK_EVEN_BAND),
        first.input,
        figure(first.break_even),
        figure(first.plan),
        percent(first.moved),
    );
    Some(Finding {
        check: "near_break_even",
        output: output.to_string(),
        also: Vec::new(),
        input: Some(first.input.clone()),
        plan: at_plan,
        command: first.command.clone(),
        says,
        weight: -first.moved,
        figures: super::Figures::BreakEven(Figures {
            read: read.len(),
            inputs: near,
        }),
    })
}

/// The break-even of `output` in `input`, when it is within the band on
/// either side of the input's plan figure: the nearer one.
fn on_input(
    model: &ParsedModel,
    (output, at_plan): (&str, f64),
    input: &str,
    run: &mut Run<'_>,
) -> Option<Near> {
    // Every input the output reads is a scalar of the model or of a file it
    // includes, with a value at plan
    let (is_date, plan) = crate::cli::commands::scalar(model, input)
        .map_or((false, 0.0), |s| (s.is_date, s.value.unwrap_or_default()));
    if is_date {
        run.skip(input, "is a date, and dates are not varied".to_string());
        return None;
    }
    if plan == 0.0 {
        run.skip(
            input,
            "is 0 at plan, so a share of it moves nothing".to_string(),
        );
        return None;
    }
    if run.spent() {
        run.skip(
            input,
            format!(
                "was not moved: the {} calculations were spent",
                super::CALCULATIONS
            ),
        );
        return None;
    }
    if !run.inputs.iter().any(|i| i == input) {
        run.inputs.push(input.to_string());
    }
    let step = plan.abs() * BREAK_EVEN_BAND;
    [tidy(plan - step), tidy(plan + step)]
        .into_iter()
        .filter_map(|end| {
            run.calculations += 1;
            let y = calculate_with_override(model, input, end, output).ok()?;
            if y * at_plan > 0.0 {
                return None;
            }
            let bounds = (end.min(plan), end.max(plan));
            let found = seek(
                model,
                (output, 0.0),
                input,
                (Some(bounds.0), Some(bounds.1)),
                BREAK_EVEN_TOLERANCE,
            );
            let found = found.ok().filter(|f| f.converged)?;
            run.calculations += usize::try_from(found.iterations).unwrap_or_default() + 2;
            Some(Near {
                input: input.to_string(),
                plan,
                break_even: found.solution,
                moved: (found.solution - plan).abs() / plan.abs(),
                command: format!(
                    "forge break-even {} --output-var {} --vary {} {} {}{}",
                    run.file(),
                    word(output),
                    word(input),
                    flag("min", bounds.0),
                    flag("max", bounds.1),
                    if run.uncertain { " --plan" } else { "" },
                ),
            })
        })
        .min_by(|a, b| a.moved.total_cmp(&b.moved))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{files, of};
    use super::super::{Figures as Any, Finding};
    use super::*;
    use crate::cli::forge;
    use std::path::Path;

    fn near(finding: &Finding) -> Option<&Figures> {
        match &finding.figures {
            Any::BreakEven(f) => Some(f),
            _ => None,
        }
    }

    /// What `command` prints, run in-process from the top of the repository
    fn printed(command: &str) -> String {
        let words: Vec<&str> = command.split_whitespace().skip(1).collect();
        let ran = forge(&words);
        assert_eq!(ran.code, 0, "{command}: {ran:?}");
        ran.out
    }

    #[test]
    fn the_bagels_price_is_within_a_tenth_of_break_even_and_so_are_fourteen_more() {
        let found = of(Path::new("examples/bagel/bagel.yaml"));
        let first = &found.findings[0];
        assert_eq!(first.check, "near_break_even");
        assert_eq!(first.output, "year.profit");
        assert_eq!(first.input.as_deref(), Some("assumptions.price_per_dozen"));
        assert!((first.plan - 786.320_361_712_362).abs() < 1e-6, "{first:?}");
        let figures = near(first).unwrap();
        assert_eq!(figures.read, 15);
        assert_eq!(figures.inputs.len(), 15);
        let price = &figures.inputs[0];
        assert!(
            (price.break_even - 15.966_607_940_197).abs() < 1e-9,
            "{price:?}"
        );
        assert_eq!(price.plan.to_bits(), 16.0_f64.to_bits());
        // The next three, as ADR-082's Context gives them
        let next: Vec<&str> = figures.inputs[1..4]
            .iter()
            .map(|n| n.input.as_str())
            .collect();
        assert_eq!(next[0], "assumptions.opening_dozens_per_day");
        assert!(
            next[1..].contains(&"assumptions.staff_hours_per_day"),
            "{next:?}"
        );
        assert!(
            next[1..].contains(&"@costs.labour.wage_per_hour"),
            "{next:?}"
        );
        assert_eq!(
            first.says,
            "year.profit is 786.32 at plan and reaches 0 when any of the 15 inputs it reads \
             moves by 10% or less from its plan figure; nearest, assumptions.price_per_dozen at \
             15.97 against 16 (0.21% away)."
        );
        assert_eq!(
            first.command,
            "forge break-even examples/bagel/bagel.yaml --output-var year.profit --vary \
             assumptions.price_per_dozen --min 14.4 --max 16"
        );
        // Run as printed, it shows the break-even
        let out = printed(&first.command);
        assert!(
            out.contains("price_per_dozen = 15.97 (15.966607940197)"),
            "{out}"
        );
        // So does each input's own command
        for n in &figures.inputs {
            let out = printed(&n.command);
            assert!(out.contains(&figure(n.break_even)), "{}: {out}", n.command);
            assert!(n.moved <= BREAK_EVEN_BAND);
        }
    }

    #[test]
    fn an_uncertain_model_is_checked_at_plan_and_its_commands_say_so() {
        let found = of(Path::new("examples/bagel/bagel_simulate.yaml"));
        let first = &found.findings[0];
        assert_eq!(first.output, "year.profit");
        assert!(first.command.ends_with(" --plan"), "{}", first.command);
        let out = printed(&first.command);
        assert!(out.contains("15.97"), "{out}");
        // The mean that follows is not a break-even
        assert!(near(&found.findings[1]).is_none());
        // The worst month is far from 0: no break-even on it
        assert!(found
            .findings
            .iter()
            .all(|f| f.check != "near_break_even" || f.output == "year.profit"));
    }

    #[test]
    fn a_loss_and_a_negative_input_are_found_from_below() {
        // At plan the result is -50; 0 at a subsidy of -10.5 (10% of it is 1)
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.4.0\"
a:
  subsidy: -10
  result: {formula: \"=-subsidy * 100 - 1050 + 0 * when\"}
  when: {value: 2026-01-01}
",
        )]);
        let found = of(&file);
        let first = &found.findings[0];
        let n = &near(first).unwrap().inputs[0];
        assert!((n.break_even + 10.5).abs() < 1e-3, "{n:?}");
        assert!(
            first.command.contains("--min=-11 --max=-10"),
            "{}",
            first.command
        );
        assert_eq!(found.not_checked[0].name, "a.when");
    }

    #[test]
    fn zero_at_plan_an_input_at_zero_and_a_failing_output_are_not_checked() {
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  x: 0
  y: 5
  flat: {formula: \"=x * y\"}
  broken: {formula: \"=y / x\"}
  odd: {formula: \"=SQRT(y - 4.6) - 0.1\"}
  p: {formula: \"=x + y\"}
  q: {formula: \"=x + 2 * y\"}
",
        )]);
        let found = of(&file);
        let why: Vec<(&str, &str)> = found
            .not_checked
            .iter()
            .map(|n| (n.name.as_str(), n.why.as_str()))
            .collect();
        assert_eq!(why[0], ("a.flat", "is 0 at plan"));
        assert!(why[1].0 == "a.broken" && why[1].1.starts_with("is not calculated at plan"));
        // odd is 0.53 at plan; at 4.5, 10% down, it fails, and 10% up it
        // stays above 0: nothing is found, and y is checked. x, at 0, is
        // listed once, though p and q both read it
        assert_eq!(
            found.not_checked.iter().filter(|n| n.name == "a.x").count(),
            1
        );
        assert!(found.findings.is_empty(), "{:?}", found.findings);
        assert_eq!(found.checked.inputs, 1);
    }

    #[test]
    fn a_pole_is_not_a_break_even() {
        // 1 / (x - 9.5) changes sign between 9 and 10 without crossing 0
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  x: 10
  y: {formula: \"=1 / (x - 9.5)\"}
",
        )]);
        assert_eq!(of(&file).findings, Vec::<Finding>::new());
    }

    #[test]
    fn an_output_that_turns_back_gives_the_nearer_side_and_alike_outputs_merge() {
        // (x - 10.2)^2 - 0.5 is -0.46 at 10, and 0 at 9.49 and 10.91: the
        // first is nearer. Written twice, it is the same finding
        let (_dir, file) = files(&[(
            "m.yaml",
            "_forge_version: \"5.1.0\"
a:
  x: 10
  y: {formula: \"=(x - 10.2) ^ 2 - 0.5\"}
  z: {formula: \"=(x - 10.2) ^ 2 - 0.5\"}
",
        )]);
        let found = of(&file);
        assert_eq!(found.findings.len(), 1, "{:?}", found.findings);
        let first = &found.findings[0];
        assert_eq!(first.also, ["a.z"]);
        let expected = 10.2 - 0.5_f64.sqrt();
        assert!((near(first).unwrap().inputs[0].break_even - expected).abs() < 1e-3);
    }

    #[test]
    fn the_calculations_run_out_and_what_is_left_is_listed() {
        // Each of 200 inputs has a break-even 7% below its plan, found in
        // about 30 steps of bisection: more than the calculations allowed.
        // The sum is in ten parts: a formula of 200 terms would nest too deep
        let names: Vec<String> = (0..200).map(|k| format!("x{k}")).collect();
        let inputs = names.iter().map(|name| format!("  {name}: 1\n"));
        let parts = names
            .chunks(20)
            .enumerate()
            .map(|(k, part)| format!("  s{k}: {{formula: \"={}\"}}\n", part.join(" + ")));
        let sum: Vec<String> = (0..10).map(|k| format!("s{k}")).collect();
        let model: String = std::iter::once("_forge_version: \"5.1.0\"\na:\n".to_string())
            .chain(inputs)
            .chain(parts)
            .chain(std::iter::once(format!(
                "  y: {{formula: \"=({} - 199.93) * 1000000\"}}\n",
                sum.join(" + ")
            )))
            .collect();
        let (_dir, file) = files(&[("m.yaml", &model)]);
        let found = of(&file);
        assert!(
            found.checked.calculations >= super::super::CALCULATIONS,
            "{:?}",
            found.checked
        );
        let left = found
            .not_checked
            .iter()
            .filter(|n| n.why.contains("calculations were spent"))
            .count();
        assert!(left > 0 && left < 200, "{left}");
        assert_eq!(found.checked.inputs + left, 200);
    }
}
