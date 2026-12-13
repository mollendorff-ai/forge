//! `forge goal-seek` and `forge break-even`: the input that brings an output
//! to a value, or to zero, by bisection.

use crate::cli::console::outln;
use crate::cli::Console;
use crate::error::{ForgeError, ForgeResult};
use crate::parser;
use colored::Colorize;
use std::path::Path;

use super::root::seek;
use crate::cli::commands::display_number;
use crate::cli::commands::results::GoalSeekSide;

/// Run goal-seek and return structured results (no printing).
///
/// # Errors
///
/// Returns an error if the file cannot be parsed, variables are not found,
/// or no solution exists in the search range.
pub fn goal_seek_core(
    file: &Path,
    target: &str,
    value: f64,
    vary: &str,
    bounds: (Option<f64>, Option<f64>),
    tolerance: f64,
    plan: bool,
) -> ForgeResult<crate::cli::commands::results::GoalSeekResult> {
    // A tolerance below 0 is met by no output, and NaN by none either
    // (E-SEEK-NEGATIVE-TOLERANCE); 0 asks for the last float
    if tolerance.is_nan() || tolerance < 0.0 {
        return Err(ForgeError::Validation(format!(
            "The tolerance must be 0 or more, not {tolerance}"
        )));
    }
    let mut base_model = parser::parse_model(file)?;
    crate::cli::commands::plan::at_plan_or_refused(
        &mut base_model,
        plan,
        "goal-seek and break-even",
    )?;
    let vary = &crate::cli::commands::names::scalar_name(&base_model, vary, false)?;
    let target = &crate::cli::commands::names::scalar_name(&base_model, target, true)?;
    refuse_a_formula(&base_model, vary)?;
    seek(&base_model, (target, value), vary, bounds, tolerance)
}

/// A formula cannot be varied: its value is what its inputs make it. The
/// error names the inputs it reads, any of which can be.
fn refuse_a_formula(model: &crate::types::ParsedModel, vary: &str) -> ForgeResult<()> {
    if crate::cli::commands::scalar(model, vary).is_some_and(|s| s.formula.is_some()) {
        let inputs = crate::core::ArrayCalculator::new(model.clone()).inputs_of_scalar(vary);
        let instead = if inputs.is_empty() {
            "it reads no input: write it as a value to vary it".to_string()
        } else {
            format!("vary an input it reads: {}", inputs.join(", "))
        };
        return Err(ForgeError::Validation(format!(
            "'{vary}' is a formula, so it cannot be varied; {instead}"
        )));
    }
    Ok(())
}

/// Execute the goal-seek command
///
/// # Errors
///
/// Returns an error if the file cannot be parsed, variables are not found,
/// or no solution exists in the search range.
pub fn goal_seek(
    c: &mut Console<'_>,
    file: &Path,
    (target, value): (&str, f64),
    vary: &str,
    bounds: (Option<f64>, Option<f64>),
    tolerance: f64,
    (verbose, plan): (bool, bool),
) -> ForgeResult<()> {
    outln!(c, "{}", "🔥 Forge - Goal Seek".bold().green());
    outln!(c, "   File: {}", file.display());
    outln!(c, "   Target: {} = {}", target.bright_blue(), value);
    outln!(c, "   Vary: {}", vary.bright_yellow());
    outln!(c, "   Tolerance: {tolerance}\n");
    crate::cli::commands::plan::print_what_if_plan(c, plan);
    solve(
        c,
        file,
        (target, value),
        vary,
        bounds,
        (tolerance, Seeking::Target),
        (verbose, plan),
    )
}

/// Find the input, then print the solution (the part goal-seek and
/// break-even share, after their own headers).
fn solve(
    c: &mut Console<'_>,
    file: &Path,
    (target, value): (&str, f64),
    vary: &str,
    bounds: (Option<f64>, Option<f64>),
    (tolerance, kind): (f64, Seeking),
    (verbose, plan): (bool, bool),
) -> ForgeResult<()> {
    let result = goal_seek_core(file, target, value, vary, bounds, tolerance, plan)?;
    if verbose {
        outln!(
            c,
            "   Bisection stopped after {} evaluations, error {}",
            result.iterations,
            result.error
        );
    }
    if let Some(sides) = result.sides {
        return Err(ForgeError::Validation(never_reached(
            (vary, target, value),
            &sides,
            kind,
        )));
    }
    print_goal_seek_result(c, (vary, target), &result);
    Ok(())
}

/// What a search says when the output jumps over the target between two
/// neighbouring inputs: no solution, and the jump (E-BREAK-EVEN-UNCONVERGED-SAYS-FOUND).
fn never_reached(
    (vary, target, value): (&str, &str, f64),
    [low, high]: &[GoalSeekSide; 2],
    kind: Seeking,
) -> String {
    let jump = format!(
        "{target} jumps from {} to {} at {vary} {} without reaching {}",
        display_number(low.output),
        display_number(high.output),
        display_number(f64::midpoint(low.input, high.input)),
        display_number(value),
    );
    match kind {
        Seeking::BreakEven => format!("No break-even: {jump}"),
        Seeking::Target => format!("No solution found: {jump}"),
    }
}

/// Which command is looking: they word what they did not find differently.
#[derive(Clone, Copy)]
enum Seeking {
    BreakEven,
    Target,
}

/// Print goal-seek result summary, with the names as they were asked for
fn print_goal_seek_result(
    c: &mut Console<'_>,
    (vary, target): (&str, &str),
    result: &crate::cli::commands::results::GoalSeekResult,
) {
    let iteration = result.iterations;
    outln!(c, "{}", "─".repeat(50));
    outln!(
        c,
        "{}",
        format!("🎯 Solution found in {iteration} iterations:")
            .bold()
            .green()
    );
    outln!(
        c,
        "   {} = {} → {} = {}",
        vary.bright_yellow().bold(),
        solution_text(result.solution).bold().green(),
        target.bright_blue(),
        display_number(result.achieved).green()
    );

    outln!(c, "   {} Within tolerance", "✅".green());
    outln!(c, "{}", "─".repeat(50));
}

/// The input goal-seek found, as a report shows a number, then every digit
/// Forge keeps when the two differ: `15.97 (15.966607933396)`. The two
/// decimals read well, and the digits are the input that gives the result
/// printed beside it: 15.97 makes the bagel shop's profit 79.88, not 0.
fn solution_text(solution: f64) -> String {
    let shown = display_number(solution);
    let exact = crate::core::precision::to_15_digits(solution);
    if shown.replace(',', "").parse::<f64>() == Ok(exact) {
        shown
    } else {
        format!("{shown} ({exact})")
    }
}

/// Execute the break-even command
///
/// # Errors
///
/// Returns an error if goal-seek fails to find a zero-crossing point.
pub fn break_even(
    c: &mut Console<'_>,
    file: &Path,
    output: &str,
    vary: &str,
    bounds: (Option<f64>, Option<f64>),
    (verbose, plan): (bool, bool),
) -> ForgeResult<()> {
    outln!(c, "{}", "🔥 Forge - Break-Even Analysis".bold().green());
    outln!(c, "   File: {}", file.display());
    outln!(c, "   Finding where {} = 0", output.bright_blue());
    outln!(c, "   Vary: {}", vary.bright_yellow());
    outln!(c, "   Tolerance: {BREAK_EVEN_TOLERANCE}\n");
    crate::cli::commands::plan::print_what_if_plan(c, plan);

    // Break-even is goal-seek with value = 0
    solve(
        c,
        file,
        (output, 0.0),
        vary,
        bounds,
        (BREAK_EVEN_TOLERANCE, Seeking::BreakEven),
        (verbose, plan),
    )
}

/// How close to zero the output must be for `forge break-even`.
pub const BREAK_EVEN_TOLERANCE: f64 = 0.0001;

#[cfg(test)]
mod tests {
    /// The README's month (`examples/bagel/bagel_mini.yaml`), by hand: 16 a
    /// dozen less 2.56 of food on 55 dozen a day for 30 days, less 680.80 of
    /// staff a day and 5,750 of rent and wood, is -3,998; it breaks even at
    /// 26,174 / 403.2 dozen a day.
    #[test]
    fn the_readmes_month_loses_3998_and_breaks_even_at_64_92_dozen() {
        let model = std::path::Path::new("examples/bagel/bagel_mini.yaml");
        let result = crate::cli::calculate_core(model, true, None).unwrap();
        let margin = (16.0 - 2.56) * 55.0 * 30.0;
        let by_hand = margin - 680.80f64.mul_add(30.0, 5750.0);
        let profit = result.scalars["month.profit"].unwrap_or_default();
        assert!((profit - by_hand).abs() < 1e-9, "{profit}");
        assert!((by_hand + 3998.0).abs() < 1e-9);
        let seek = super::goal_seek_core(
            model,
            "month.profit",
            0.0,
            "month.dozens_per_day",
            (None, None),
            0.0001,
            false,
        )
        .unwrap();
        assert!(seek.converged);
        assert!(
            (seek.solution - 26_174.0 / 403.2).abs() < 1e-3,
            "{}",
            seek.solution
        );
    }

    /// A model with an `MC.*` input is refused with what to run instead
    /// (roadmap E-MC-MESSAGE)
    mod distributions {
        #[test]
        fn goal_seek_names_the_distribution_and_what_to_run() {
            crate::cli::commands::assert_distributions_refused(
                &[
                    "goal-seek",
                    "FILE",
                    "--target",
                    "outputs.profit",
                    "--value",
                    "1000",
                    "--vary",
                    "assumptions.units",
                ],
                "goal-seek and break-even",
            );
        }

        #[test]
        fn break_even_names_the_distribution_and_what_to_run() {
            crate::cli::commands::assert_distributions_refused(
                &[
                    "break-even",
                    "FILE",
                    "--output",
                    "outputs.profit",
                    "--vary",
                    "assumptions.units",
                ],
                "goal-seek and break-even",
            );
        }
    }

    mod small_models {
        //! One input `x` and one output `y`, so the answer is known by hand:
        //! `y = x` reaches 500 at x = 500.

        use super::super::{goal_seek, goal_seek_core};
        use crate::cli::Console;
        use std::path::{Path, PathBuf};

        fn model(dir: &Path, x: &str, formula: &str) -> PathBuf {
            let path = dir.join("m.yaml");
            std::fs::write(
                &path,
                format!(
                    "_forge_version: \"5.0.0\"\nx:\n  value: {x}\ny:\n  value: 0\n  formula: \"{formula}\"\n"
                ),
            )
            .unwrap();
            path
        }

        /// `y` at `value`, varying `x` from its value, with tolerance 1e-9
        fn seek(x: &str, formula: &str, value: f64) -> Result<(f64, f64, bool), String> {
            let dir = tempfile::tempdir().unwrap();
            let path = model(dir.path(), x, formula);
            goal_seek_core(&path, "y", value, "x", (None, None), 1e-9, false)
                .map(|r| (r.solution, r.achieved, r.converged))
                .map_err(|e| e.to_string())
        }

        /// The search starts from x / 100 to x * 100 (x = 1: 0.01 to 100),
        /// from x * 100 to x / 100 for a negative x, and from -1,000 to 1,000
        /// for x = 0; it widens 10, 100 and 1,000 times away from zero until
        /// the target is inside.
        #[test]
        fn the_search_widens_from_the_input_until_the_target_is_inside() {
            for (x, value) in [("1", 500.0), ("-1", -500.0), ("0", 7.0), ("1", 50.0)] {
                let (solution, achieved, converged) = seek(x, "=x", value).unwrap();
                assert_eq!(
                    (
                        (solution - value).abs() <= 1e-9,
                        (achieved - value).abs() <= 1e-9,
                        converged
                    ),
                    (true, true, true),
                    "x = {x}, target {value}: {solution}, {achieved}"
                );
            }
        }

        /// `y` at `value`, varying `x` within the bounds given
        fn seek_within(
            x: &str,
            formula: &str,
            value: f64,
            bounds: (Option<f64>, Option<f64>),
        ) -> Result<f64, String> {
            let dir = tempfile::tempdir().unwrap();
            let path = model(dir.path(), x, formula);
            goal_seek_core(&path, "y", value, "x", bounds, 1e-9, false)
                .map(|r| r.solution)
                .map_err(|e| e.to_string())
        }

        /// The investigator's case of 2026-12-07 (E-GOAL-SEEK-KEEPS-ITS-BOUNDS):
        /// profit = price x 100 - 1500 is 0 at 15, and a user who says the
        /// price is between 100 and 200 is not given 15. An end given keeps
        /// its place while the other widens; with none given both widen.
        #[test]
        fn the_bounds_given_are_kept() {
            assert_eq!(
                seek_within("150", "=x * 100 - 1500", 0.0, (Some(100.0), Some(200.0))),
                Err("Validation error: No solution found. Varying 'x' from 100 to 200, the range given, 'y' is 8500 at 100 and 18500 at 200, and does not cross the target value 0. It is above 0 at every point tried, so it may cross between them: give --min and --max around a value where it is on the other side.".to_string())
            );
            assert_eq!(
                seek_within("150", "=x", 0.0, (Some(5.0), Some(5.0))),
                Err(
                    "Validation error: No solution found. --min and --max are both 5, where 'y' is 5, not the target value 0."
                        .to_string()
                )
            );
            // The review's case: x = 150 and only --max -5. The default low
            // end (1.5) is above it, so the search starts below -5 instead:
            // y = -100 is at x = -1, above the max, so there is none; -100,000
            // is at -1,000, below it. The mirror for --min
            let low = seek_within("150", "=x * 100", -100.0, (None, Some(-5.0)));
            assert_eq!(low, Err("Validation error: No solution found. Varying 'x' from -500000 to -5, the widest range tried within the bound given, 'y' is -50000000 at -500000 and -500 at -5, and does not cross the target value -100. It is below -100 at every point tried, so it may cross between them: give --min and --max around a value where it is on the other side.".to_string()));
            let low = seek_within("150", "=x * 100", -100_000.0, (None, Some(-5.0))).unwrap();
            assert!((low + 1000.0).abs() < 1e-9, "{low}");
            let high = seek_within("-150", "=x * 100", 100_000.0, (Some(5.0), None)).unwrap();
            assert!((high - 1000.0).abs() < 1e-9, "{high}");
            assert_eq!(
                seek_within("150", "=x * 100 - 1500", 0.0, (Some(100.0), None)),
                Err("Validation error: No solution found. Varying 'x' from 100 to 15000000, the widest range tried within the bound given, 'y' is 8500 at 100 and 1499998500 at 15000000, and does not cross the target value 0. It is above 0 at every point tried, so it may cross between them: give --min and --max around a value where it is on the other side.".to_string())
            );
            let below = seek_within("150", "=x * 100 - 1500", 0.0, (None, Some(200.0))).unwrap();
            assert!((below - 15.0).abs() < 1e-9, "{below}");
            let inside =
                seek_within("150", "=x * 100 - 1500", 0.0, (Some(10.0), Some(20.0))).unwrap();
            assert!((inside - 15.0).abs() < 1e-9, "{inside}");
        }

        /// A formula is not varied: the error names the inputs it reads
        #[test]
        fn a_formula_as_vary_is_refused_naming_its_inputs() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("m.yaml");
            std::fs::write(
                &path,
                "_forge_version: \"5.0.0\"\nassumptions:\n  price:\n    value: 20\n  units:\n    value: 100\nresult:\n  profit:\n    value: 0\n    formula: \"=assumptions.price * assumptions.units - 1500\"\n",
            )
            .unwrap();
            let constant = dir.path().join("c.yaml");
            std::fs::write(
                &constant,
                "_forge_version: \"5.0.0\"\nrate:\n  value: 0.05\n  formula: \"=0.05\"\ny:\n  value: 0\n  formula: \"=rate * 2\"\n",
            )
            .unwrap();
            let said = super::super::goal_seek_core(
                &constant,
                "y",
                1.0,
                "rate",
                (None, None),
                1e-9,
                false,
            );
            assert_eq!(
                said.map(|_| ()).unwrap_err().to_string(),
                "Validation error: 'rate' is a formula, so it cannot be varied; it reads no input: write it as a value to vary it"
            );
            for vary in ["result.profit", "profit"] {
                let ran = crate::cli::forge(&[
                    "goal-seek",
                    path.to_str().unwrap(),
                    "--target",
                    "profit",
                    "--value",
                    "0",
                    "--vary",
                    vary,
                ]);
                assert!(!ran.success(), "{}", ran.both());
                assert!(
                    ran.both().contains("'result.profit' is a formula, so it cannot be varied; vary an input it reads: assumptions.price, assumptions.units"),
                    "{}",
                    ran.both()
                );
            }
        }

        /// break-even is a goal seek for 0, and gives the same error.
        #[test]
        fn break_even_without_a_crossing_names_the_range_too() {
            let dir = tempfile::tempdir().unwrap();
            let path = model(dir.path(), "1", "=x * x + 1");
            let ran = crate::cli::forge(&[
                "break-even",
                path.to_str().unwrap(),
                "--output",
                "y",
                "--vary",
                "x",
            ]);
            assert!(!ran.success(), "{}", ran.both());
            assert!(
                ran.both().contains(
                    "No solution found. Varying 'x' from -1000 to 100000, the widest range \
                     tried, 'y' is 1000001 at -1000 and 10000000001 at 100000"
                ),
                "{}",
                ran.both()
            );
        }

        /// The error names the widest range tried (x from 1e-5 to 100,000,
        /// the first range 0.01 to 100 widened 1,000 times) and the output at
        /// each end.
        #[test]
        fn a_target_out_of_reach_is_refused_with_the_range_and_the_output_at_its_ends() {
            assert_eq!(
                seek("1", "=x * x + 1", 0.0),
                Err("Validation error: No solution found. Varying 'x' from -1000 to 100000, the widest range tried, 'y' is 1000001 at -1000 and 10000000001 at 100000, and does not cross the target value 0.".to_string() + " It is above 0 at every point tried, so it may cross between them: give --min and --max around a value where it is on the other side.")
            );
        }

        /// A reciprocal passes through infinity at x = 5 and is never 0
        /// (hand), and no pair of ends brackets 0: below zero at the low end,
        /// just above at the high end. The error says the output changes
        /// sign, where, and what that means; a plain miss does not say it.
        /// (10 / (x - 5) = 5 at 7, past the pole, is found: root.rs)
        #[test]
        fn a_jump_through_a_pole_is_named() {
            let said = seek("1", "=10 / (x - 5)", 0.0).unwrap_err();
            assert!(
                said.starts_with(
                    "Validation error: No solution found. Varying 'x' from -1000 to 100000, \
                     the widest range tried, 'y' is -0.0099"
                ),
                "{said}"
            );
            assert!(
                said.ends_with(
                    "does not cross the target value 0. The output changes sign between the \
                     ends without crossing 0: it jumps from -11,258,999,068,426,200.00 to \
                     11,258,999,068,426,200.00 near 5, as a division by a result that passes \
                     zero does, or a step: seek a target on that result instead."
                ),
                "{said}"
            );
            assert!(!seek("1", "=x * x + 1", 0.0)
                .unwrap_err()
                .contains("changes sign"));
        }

        /// E-SEEK-POLE-AND-ERROR-POINTS: the output cannot be calculated at an
        /// end of the first range (x = 0.01 or 100), at a widened end (x =
        /// 10,000, or -10,000 for a negative x), or at the first midpoint
        /// (50.005). The search goes on where it does, and finds each root,
        /// by hand: SQRT(x - 1) = 5 at 26, SQRT(50 - x) = 5 at 25, x - 75 =
        /// 0 at 75. SQRT(5000 - x) = 100 at -5000 and SQRT(x + 5000) = 100
        /// at 5000 lie past the range tried, and the refusal names the first
        /// value where the model does not calculate.
        #[test]
        fn an_output_that_cannot_be_calculated_does_not_stop_the_search() {
            for (formula, value, root) in [
                ("=SQRT(x - 1)", 5.0, 26.0),
                ("=SQRT(50 - x)", 5.0, 25.0),
                ("=IF(AND(x > 49, x < 51), SQRT(-1), x - 75)", 0.0, 75.0),
            ] {
                let (solution, _, converged) = seek("1", formula, value).unwrap();
                assert!(
                    converged && (solution - root).abs() < 1e-6,
                    "{formula}: {solution}"
                );
            }
            for (x, formula, beyond) in [
                ("1", "=SQRT(5000 - x)", "At 'x' = 10000,"),
                ("-1", "=SQRT(x + 5000)", "At 'x' = -10000,"),
            ] {
                let said = seek(x, formula, 100.0).unwrap_err();
                assert!(
                    said.starts_with("Validation error: No solution found. Varying 'x' from"),
                    "{said}"
                );
                assert!(
                    said.ends_with(&format!(
                        "{beyond} 'y' cannot be calculated: Formula evaluation error: y: SQRT \
                         of negative number (formula: {formula})"
                    )),
                    "{said}"
                );
            }
        }

        /// E-SEEK-POLE-AND-ERROR-POINTS: x - 50 crosses 0 at 50, inside the
        /// region 49 to 51 where the model does not calculate: the refusal
        /// names the crossing and a value it could not calculate at
        #[test]
        fn a_crossing_where_the_model_does_not_calculate_is_named() {
            let said = seek("1", "=IF(AND(x > 49, x < 51), SQRT(-1), x - 50)", 0.0).unwrap_err();
            assert!(
                said.starts_with(
                    "Validation error: No solution found: 'y' crosses the target value 0 \
                     between 'x' = 4"
                ),
                "{said}"
            );
            assert!(said.contains("and cannot be calculated at "), "{said}");
            assert!(
                said.ends_with(
                    "SQRT of negative number (formula: =IF(AND(x > 49, x < 51), SQRT(-1), x - 50))"
                ),
                "{said}"
            );
        }

        /// A step from -1 to 1 never comes within the tolerance of 0: the
        /// search closes in on the step until no float is left between the
        /// ends, and says it did not converge. The last midpoint is one end
        /// or the other (the midpoint of two neighbouring floats rounds to the
        /// even one): the top one for a step at 50, where the output is 1,
        /// and the bottom one for a step at 10, where it is -1. (Forge compares
        /// to 15 significant digits, as Excel does (ADR-065), so `x > 10` is
        /// false just above 10.)
        #[test]
        fn a_step_the_target_falls_inside_does_not_converge() {
            for (step, output) in [(50.0, 1.0), (10.0, -1.0)] {
                let (solution, achieved, converged) =
                    seek("1", &format!("=IF(x > {step}, 1, -1)"), 0.0).unwrap();
                assert_eq!(
                    (
                        solution > step && solution - step < 1e-12,
                        achieved,
                        converged
                    ),
                    (true, output, false),
                    "{step}: {solution}"
                );
            }
        }

        /// `forge goal-seek` refuses an output that jumps over the target, naming
        /// the jump, and with `--verbose` says how the bisection stopped
        #[test]
        fn goal_seek_refuses_a_jump_over_the_target_and_with_verbose_says_the_steps() {
            let dir = tempfile::tempdir().unwrap();
            let path = model(dir.path(), "1", "=IF(x > 50, 1, -1)");
            let mut out = Vec::new();
            let mut err = Vec::new();
            let mut input = std::io::empty();
            let mut console = Console::new(&mut out, &mut err, &mut input);
            let ran = goal_seek(
                &mut console,
                &path,
                ("y", 0.0),
                "x",
                (None, None),
                0.0001,
                (true, false),
            );
            let text = String::from_utf8(out).unwrap();
            let after_file = text.split_once("m.yaml\n").unwrap().1;
            assert_eq!(
                after_file,
                "   Target: y = 0\n   Vary: x\n   Tolerance: 0.0001\n\n   Bisection stopped after 54 evaluations, error 1\n"
            );
            assert_eq!(
                ran.unwrap_err().to_string(),
                "Validation error: No solution found: y jumps from -1.00 to 1.00 at x 50.00 without reaching 0.00"
            );
        }

        /// E-SEEK-NEGATIVE-TOLERANCE: --tolerance=-1 was taken, and printed
        /// "Error: 3.5e-14 (tolerance: -1)" for an exact answer. Below 0, and
        /// NaN, are refused, by the command and by `forge_goal_seek`; 0 stays
        /// valid, and y = x - 5 from the input 1 ends at 5 (hand), the
        /// bisection running to the last float
        #[test]
        fn a_negative_tolerance_is_refused_and_zero_is_not() {
            let dir = tempfile::tempdir().unwrap();
            let path = model(dir.path(), "1", "=x - 5");
            let said = "The tolerance must be 0 or more, not -1";
            let refused = goal_seek_core(&path, "y", 0.0, "x", (None, None), -1.0, false);
            assert_eq!(
                refused.err().map(|e| e.to_string()),
                Some(format!("Validation error: {said}"))
            );
            let nan = goal_seek_core(&path, "y", 0.0, "x", (None, None), f64::NAN, false);
            assert!(nan.is_err_and(|e| e.to_string().contains("must be 0 or more, not NaN")));
            let file = path.to_str().unwrap();
            let ran = crate::cli::forge(&[
                "goal-seek",
                file,
                "--target",
                "y",
                "--value",
                "0",
                "--vary",
                "x",
                "--tolerance=-1",
            ]);
            assert!(
                !ran.success() && ran.both().contains(said),
                "{}",
                ran.both()
            );
            let server = crate::mcp::ForgeMcpServer::new();
            let args = |tolerance: f64| serde_json::json!({"file_path": file, "target": "y", "value": 0.0, "vary": "x", "tolerance": tolerance});
            let tool = server.call("forge_goal_seek", args(-1.0));
            assert!(tool.as_ref().is_err_and(|e| e.contains(said)), "{tool:?}");
            let zero: serde_json::Value = server
                .call("forge_goal_seek", args(0.0))
                .ok()
                .and_then(|j| serde_json::from_str(&j).ok())
                .unwrap_or_default();
            let solution = zero["solution"].as_f64().unwrap_or_default();
            assert!(
                zero["converged"] == true && (solution - 5.0).abs() <= 1e-12,
                "{zero}"
            );
            let exact = goal_seek_core(&path, "y", 0.0, "x", (None, None), 0.0, false).unwrap();
            assert!((exact.solution - 5.0).abs() <= 1e-12, "{}", exact.solution);
        }

        #[test]
        fn a_file_or_a_name_that_is_not_there_is_refused() {
            let dir = tempfile::tempdir().unwrap();
            let missing = dir.path().join("none.yaml");
            assert!(goal_seek_core(&missing, "y", 1.0, "x", (None, None), 1e-9, false).is_err());
            let path = model(dir.path(), "1", "=x");
            for (target, vary) in [("y", "nope"), ("@nope.y", "x")] {
                let err = goal_seek_core(&path, target, 1.0, vary, (None, None), 1e-9, false)
                    .unwrap_err()
                    .to_string();
                assert!(err.contains("nope"), "{target}, {vary}: {err}");
            }
        }
    }

    mod printed_numbers {
        //! The solution `forge goal-seek` prints and the numbers beside it
        //! follow `forge report`'s rule (Session Prompt part 1, item 5): two decimals
        //! and thousands separators, four significant digits under 1, and money with
        //! the sign before the `$`. JSON and files keep the raw numbers.

        use crate::cli::forge;

        #[test]
        fn goal_seek_prints_the_solution_with_two_decimals_and_every_digit() {
            // examples/mortgage: 397.04 a month saves 80,000 of interest
            // (README), and the input that gives exactly 80,000 is beside it:
            // two decimals alone hide that 397.04 is not it (agents, 2026-11-24)
            let text = forge(&[
                "goal-seek",
                "examples/mortgage/mortgage.yaml",
                "--target",
                "saved.interest",
                "--value",
                "80000",
                "--vary",
                "loan.extra_per_month",
            ])
            .printed();
            assert!(
                text.contains(
                    "loan.extra_per_month = 397.04 (397.044207903935) → saved.interest = 80,000.00"
                ),
                "{text}"
            );
        }
    }

    /// Every digit beside the two decimals only where they differ
    #[test]
    fn a_solution_shows_its_digits_only_where_two_decimals_hide_them() {
        assert_eq!(super::solution_text(12.0), "12.00");
        assert_eq!(super::solution_text(1_450.5), "1,450.50");
        assert_eq!(super::solution_text(0.0479), "0.0479");
        assert_eq!(
            super::solution_text(15.966_607_933_396),
            "15.97 (15.966607933396)"
        );
        assert_eq!(super::solution_text(1_234.567), "1,234.57 (1234.567)");
    }

    mod break_even_header {
        //! `forge break-even` said it was goal-seek (the end-to-end pass of 2026-11-12).

        use crate::cli::forge;

        #[test]
        fn break_even_has_a_header_of_its_own() {
            let text = forge(&[
                "break-even",
                "examples/bagel/bagel.yaml",
                "--output",
                "year.profit",
                "--vary",
                "assumptions.price_per_dozen",
            ])
            .printed();
            assert!(text.contains("Break-Even Analysis"), "{text}");
            assert!(text.contains("Finding where year.profit = 0"), "{text}");
            assert!(!text.contains("Goal Seek"), "{text}");
            assert!(
                text.contains("assumptions.price_per_dozen = 15.97"),
                "{text}"
            );
        }
    }

    mod microgrid_break_even {
        //! examples/microgrid: the diesel price at which the island's microgrid
        //! is worth nothing. The `run` of the Python in prediction/scenarios.rs
        //! (`microgrid_example`), bisected on the price: 0.5840419536912178.

        use crate::cli::goal_seek_core;
        use std::path::Path;

        #[test]
        fn diesel_would_have_to_fall_to_58_cents() {
            let result = goal_seek_core(
                Path::new("examples/microgrid/microgrid.yaml"),
                "verdict.project_npv",
                0.0,
                "fuel.diesel_price",
                (Some(0.1), Some(1.45)),
                0.0001,
                true,
            )
            .unwrap();
            assert!(result.converged);
            assert!(
                (result.solution - 0.584_041_953_691_217_8).abs() <= 1e-6,
                "{}",
                result.solution
            );
        }
    }

    mod fund_goal_seek {
        //! examples/fund: how much better every exit must be for the investors
        //! to earn 15% after fees and carry. The `flows` of the Python in
        //! prediction/scenarios.rs (`fund_example`), solved with brentq on the
        //! factor: 1.2323832625047246.

        use crate::cli::goal_seek_core;
        use std::path::Path;

        #[test]
        fn exits_a_quarter_better_give_the_investors_15_percent() {
            let result = goal_seek_core(
                Path::new("examples/fund/fund.yaml"),
                "fund.net_irr",
                0.15,
                "market.multiple_factor",
                (Some(0.5), Some(3.0)),
                1e-12,
                false,
            )
            .unwrap();
            assert!(result.converged);
            assert!(
                (result.solution - 1.232_383_262_504_724_6).abs() <= 1e-9,
                "{}",
                result.solution
            );
        }
    }

    mod vineyard_break_even {
        //! examples/vineyard: the price a tonne at which the season breaks even.
        //! The `season` of the Python in prediction/scenarios.rs
        //! (`vineyard_example`), bisected on the price: 1593.8063063063057, the
        //! costs 283,060 over the 177.6 price-weighted tonnes.

        use crate::cli::goal_seek_core;
        use std::path::Path;

        #[test]
        fn the_season_breaks_even_at_1_593_81_a_tonne() {
            let result = goal_seek_core(
                Path::new("examples/vineyard/vineyard.yaml"),
                "season.profit",
                0.0,
                "harvest.price_per_tonne",
                (None, None),
                0.0001,
                false,
            )
            .unwrap();
            assert!(result.converged);
            assert!(
                (result.solution - 1_593.806_306_306_305_7).abs() <= 1e-6,
                "{}",
                result.solution
            );
        }
    }

    mod realestate_break_even {
        //! examples/realestate: the price at which Linden Court is worth what it
        //! costs. The `run` of the Python in prediction/scenarios.rs
        //! (`realestate_example`), bisected on the price: 4753414.102522027.

        use crate::cli::goal_seek_core;
        use std::path::Path;

        #[test]
        fn the_building_is_worth_its_cost_at_4_75_million() {
            let result = goal_seek_core(
                Path::new("examples/realestate/realestate.yaml"),
                "valuation.npv",
                0.0,
                "deal.price",
                (Some(4_000_000.0), Some(5_500_000.0)),
                0.0001,
                true,
            )
            .unwrap();
            assert!(result.converged);
            assert!(
                (result.solution - 4_753_414.102_522_027).abs() <= 1e-3,
                "{}",
                result.solution
            );
        }

        /// Without bounds the search tries 1% and 100 times the price, where
        /// the equity return has no answer (IRR needs a cash flow of each
        /// sign). The value does not use it, so the search finds the same
        /// price; it failed with the IRR's error.
        #[test]
        fn a_formula_the_value_does_not_use_does_not_stop_the_search() {
            let result = goal_seek_core(
                Path::new("examples/realestate/realestate.yaml"),
                "valuation.npv",
                0.0,
                "deal.price",
                (None, None),
                0.0001,
                true,
            )
            .unwrap();
            assert!(result.converged);
            assert!(
                (result.solution - 4_753_414.102_522_027).abs() <= 1e-3,
                "{}",
                result.solution
            );
        }
    }

    mod acquisition_example {
        //! examples/acquisition: the most Valdane can pay, and the synergies or
        //! the cash it needs for earnings a share not to fall in year 3. The `run`
        //! of the Python in prediction/scenarios.rs (`acquisition_example`),
        //! bisected: a premium of 0.4834215142306294 (35.60 a share), cost synergies
        //! of 49.4216 a year, or 79.77% of the price in cash.

        use crate::cli::goal_seek_core;
        use std::path::Path;

        const MODEL: &str = "examples/acquisition/deal.yaml";

        #[test]
        fn valdane_walks_away_above_35_60_a_share() {
            let result = goal_seek_core(
                Path::new(MODEL),
                "valuation.value_created",
                0.0,
                "offer.premium",
                (Some(0.3), Some(0.6)),
                1e-9,
                false,
            )
            .unwrap();
            assert!(result.converged);
            assert!(
                (result.solution - 0.483_421_514_230_629_4).abs() <= 1e-9,
                "{}",
                result.solution
            );
        }

        #[test]
        fn earnings_a_share_hold_in_year_3_with_more_synergies_or_more_cash() {
            let seek = |vary: &str, bounds: (f64, f64)| {
                let result = goal_seek_core(
                    Path::new(MODEL),
                    "eps.year_3_accretion",
                    0.0,
                    vary,
                    (Some(bounds.0), Some(bounds.1)),
                    1e-12,
                    false,
                )
                .unwrap();
                assert!(result.converged, "{vary}");
                result.solution
            };
            let cost = seek("synergies.cost_run_rate", (0.0, 200.0));
            assert!((cost - 49.421_6).abs() <= 1e-3, "{cost}");
            let cash = seek("financing.cash_share", (0.0, 1.0));
            assert!((cash - 0.797_691_888).abs() <= 1e-6, "{cash}");
        }
    }

    mod included_inputs {
        //! Roadmap T1-VARY-INCLUDED: goal-seek and break-even move an input of
        //! a file the model includes, written as a scenario override writes it.
        //! examples/acquisition/deal.yaml includes target.yaml as `target`; the
        //! deal creates no value once Quillon's free cash flow falls far enough,
        //! and the plain model with that cash flow says so.

        use crate::cli::{forge, goal_seek_core};
        use crate::core::ArrayCalculator;
        use std::path::Path;

        const MODEL: &str = "examples/acquisition/deal.yaml";
        const CASH: &str = "@target.company.free_cash_flow_next_year";

        fn value_created(cash: f64) -> f64 {
            let mut model = crate::parser::parse_model(Path::new(MODEL)).unwrap();
            model.override_scalar(CASH, Some(cash), None).unwrap();
            let result = ArrayCalculator::new(model).calculate_all().unwrap();
            result.scalars["valuation.value_created"].value.unwrap()
        }

        #[test]
        fn goal_seek_moves_an_input_of_an_included_file() {
            // No bounds: the search starts around the included value, 62
            let result = goal_seek_core(
                Path::new(MODEL),
                "valuation.value_created",
                0.0,
                CASH,
                (None, None),
                1e-9,
                false,
            )
            .unwrap();
            assert!(result.converged);
            assert_eq!(result.vary, CASH);
            assert!(
                result.solution > 40.0 && result.solution < 62.0,
                "{}",
                result.solution
            );
            assert!(value_created(result.solution).abs() <= 1e-6);
            // A bare name inside the included file is found there
            let bare = goal_seek_core(
                Path::new(MODEL),
                "valuation.value_created",
                0.0,
                "@target.free_cash_flow_next_year",
                (Some(40.0), Some(62.0)),
                1e-9,
                false,
            )
            .unwrap();
            assert_eq!(bare.vary, CASH);
        }

        #[test]
        fn break_even_prints_the_included_input() {
            let text = forge(&[
                "break-even",
                MODEL,
                "--output",
                "valuation.value_created",
                "--vary",
                CASH,
            ])
            .printed();
            assert!(text.contains(&format!("{CASH} = ")), "{text}");
        }

        #[test]
        fn an_include_that_is_not_there_is_refused_with_the_includes_listed() {
            let err = goal_seek_core(
                Path::new(MODEL),
                "valuation.value_created",
                0.0,
                "@seller.company.free_cash_flow_next_year",
                (None, None),
                1e-9,
                false,
            )
            .unwrap_err()
            .to_string();
            assert!(
                err.contains("as 'seller'") && err.contains("buyer, target"),
                "{err}"
            );
        }

        /// E-BREAK-EVEN-UNCONVERGED-SAYS-FOUND: an output that jumps over 0 has
        /// no break-even, and the command says so and fails. By hand, r.profit =
        /// 4 units - 1,000 CEILING(units / 300): 40 at 260, +200 at 300, -796 at
        /// 301, -200 at 450; and IF(units >= 1000, 500, -500) jumps at 1,000.
        mod jumps {
            use crate::cli::commands::analysis::{break_even, goal_seek_core};
            use crate::cli::Console;
            use std::path::PathBuf;

            fn write(dir: &std::path::Path, formula: &str) -> PathBuf {
                let path = dir.join("m.yaml");
                std::fs::write(
                &path,
                format!(
                    "_forge_version: \"5.1.0\"\na:\n  units: 100\nr:\n  profit: {{formula: \"{formula}\"}}\n"
                ),
            )
            .unwrap();
                path
            }

            fn run(formula: &str, (min, max): (f64, f64)) -> (String, String) {
                let dir = tempfile::tempdir().unwrap();
                let path = write(dir.path(), formula);
                let (mut out, mut err) = (Vec::new(), Vec::new());
                let mut input = std::io::empty();
                let mut console = Console::new(&mut out, &mut err, &mut input);
                let ran = break_even(
                    &mut console,
                    &path,
                    "r.profit",
                    "a.units",
                    (Some(min), Some(max)),
                    (false, false),
                );
                (
                    String::from_utf8(out).unwrap(),
                    ran.unwrap_err().to_string(),
                )
            }

            #[test]
            fn a_machine_bought_at_300_units_has_no_break_even() {
                let (out, said) = run(
                    "=4 * a.units - 1000 * CEILING(a.units / 300, 1)",
                    (260.0, 450.0),
                );
                assert!(!out.contains("Solution found"), "{out}");
                assert_eq!(
                said,
                "Validation error: No solution found. Varying 'a.units' from 260 to 450, the range given, 'r.profit' is 40 at 260 and -200 at 450, and does not cross the target value 0. The output changes sign between the ends without crossing 0: it jumps from 200.00 to -800.00 near 300.000000000001, as a division by a result that passes zero does, or a step: seek a target on that result instead."
            );
            }

            #[test]
            fn an_if_that_steps_over_zero_has_no_break_even() {
                let (out, said) = run("=IF(a.units >= 1000, 500, -500)", (1.0, 2000.0));
                assert!(!out.contains("Solution found"), "{out}");
                assert_eq!(
                said,
                "Validation error: No break-even: r.profit jumps from -500.00 to 500.00 at a.units 1,000.00 without reaching 0.00"
            );
            }

            /// The tool's answer: converged false, the output on each side
            #[test]
            fn the_core_gives_the_two_sides_of_the_jump() {
                let dir = tempfile::tempdir().unwrap();
                let path = write(dir.path(), "=IF(a.units >= 1000, 500, -500)");
                let r = goal_seek_core(
                    &path,
                    "r.profit",
                    0.0,
                    "a.units",
                    (Some(1.0), Some(2000.0)),
                    0.0001,
                    false,
                )
                .unwrap();
                assert!(!r.converged);
                let [low, high] = r.sides.unwrap();
                // Forge compares to 15 digits: the step is at 1,000 to within 1e-9
                assert!(low.input < high.input && (high.input - 1000.0).abs() < 1e-9);
                assert!((low.output + 500.0).abs() < 1e-9 && (high.output - 500.0).abs() < 1e-9);
                let json = serde_json::to_value(&r).unwrap();
                assert_eq!(json["sides"][1]["output"], 500.0);
            }
        }
    }
}
