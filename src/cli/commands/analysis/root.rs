//! The root finder of `forge goal-seek` and `forge break-even`, and of the
//! break-evens `forge insights` looks for: bisection on one input, from the
//! input's own value, widened until the output crosses the target.

use super::sensitivity::calculate_with_override;
use crate::error::{ForgeError, ForgeResult};

/// [`goal_seek_core`] on a model already read and made ready, with `vary`
/// and `target` as their full names: what `forge insights` calls for each
/// break-even it looks for, so that the figure it gives is the one
/// `forge break-even` prints with the same bounds.
///
/// # Errors
///
/// Returns an error if a calculation fails, or no solution exists in the
/// search range.
pub fn seek(
    base_model: &crate::types::ParsedModel,
    (target, value): (&str, f64),
    vary: &str,
    bounds: (Option<f64>, Option<f64>),
    tolerance: f64,
) -> ForgeResult<crate::cli::commands::results::GoalSeekResult> {
    let (min, max) = bounds;
    let current_value = crate::cli::commands::scalar(base_model, vary)
        .and_then(|s| s.value)
        .unwrap_or(1.0);

    if let (Some(min), Some(max)) = bounds {
        if min >= max {
            return Err(ForgeError::Validation(format!(
                "The lowest value to try ({min}) must be below the highest ({max})"
            )));
        }
    }
    // An end not given starts from the input's value, or from the end that
    // is given when the input's would fall on its wrong side
    let lower = min.unwrap_or_else(|| match max {
        Some(max) if below(current_value) >= max => below(max),
        _ => below(current_value),
    });
    let upper = max.unwrap_or_else(|| match min {
        Some(min) if above(current_value) <= min => above(min),
        _ => above(current_value),
    });

    let ends = vec![
        (
            lower,
            calculate_with_override(base_model, vary, lower, target)?,
        ),
        (
            upper,
            calculate_with_override(base_model, vary, upper, target)?,
        ),
    ];
    let bracket = match first_bracket(&ends, (value, tolerance)) {
        Found::Hit(x, y) => return Ok(solved(vary, target, value, (x, y), 0, tolerance)),
        Found::Between(bracket) => bracket,
        Found::Nowhere => expand_search_range_quiet(
            base_model,
            (vary, target, value, tolerance, current_value),
            ends,
            (min, max),
        )?,
    };
    let (mut low, mut y_low) = bracket.0;
    let (mut high, mut y_high) = bracket.1;

    // Bisect until the output is within `tolerance` of the target, or the
    // interval cannot be split any further. `tolerance` is about the output,
    // so it is also what decides `converged`. The answer is the last point
    // calculated: the midpoint, or the end the interval has shrunk to.
    let max_iterations = 200;
    let (mut mid, mut final_value) = (low, y_low);
    let mut iteration = 0;

    for _ in 0..max_iterations {
        let m = f64::midpoint(low, high);
        // No float left between low and high: the midpoint is one of them
        if m <= low || m >= high {
            (mid, final_value) = if m <= low {
                (low, y_low)
            } else {
                (high, y_high)
            };
            break;
        }
        let y_mid = calculate_with_override(base_model, vary, m, target)?;
        iteration += 1;
        (mid, final_value) = (m, y_mid);

        if (y_mid - value).abs() <= tolerance {
            break;
        }

        if straddles(y_low, y_mid, value) {
            (high, y_high) = (m, y_mid);
        } else {
            (low, y_low) = (m, y_mid);
        }
    }

    Ok(solved(
        vary,
        target,
        value,
        (mid, final_value),
        iteration,
        tolerance,
    ))
}

/// The result of a search that ended at `(solution, achieved)`.
fn solved(
    vary: &str,
    target: &str,
    value: f64,
    (solution, achieved): (f64, f64),
    iterations: i32,
    tolerance: f64,
) -> crate::cli::commands::results::GoalSeekResult {
    let error = (achieved - value).abs();
    crate::cli::commands::results::GoalSeekResult {
        vary: vary.to_string(),
        target: target.to_string(),
        target_value: value,
        solution,
        achieved,
        error,
        iterations,
        converged: error <= tolerance,
    }
}

/// An input tried and the output it gave.
type Point = (f64, f64);

/// What the points tried show about the target.
enum Found {
    /// A point whose output is within the tolerance of the target
    Hit(f64, f64),
    /// Two neighbouring points with the target between their outputs
    Between(((f64, f64), (f64, f64))),
    /// Neither
    Nowhere,
}

/// Look through `points` (x, output): a point already at the target is the
/// answer (an end that is a root is not bisected away from); else the pair of
/// neighbouring points that straddle the target, the lowest first.
fn first_bracket(points: &[(f64, f64)], (value, tolerance): (f64, f64)) -> Found {
    if let Some(&(x, y)) = points.iter().find(|p| (p.1 - value).abs() <= tolerance) {
        return Found::Hit(x, y);
    }
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    sorted
        .windows(2)
        .find(|w| straddles(w[0].1, w[1].1, value))
        .map_or(Found::Nowhere, |w| Found::Between((w[0], w[1])))
}

/// Whether `value` lies between the outputs `a` and `b`, on the sign of each
/// one's distance from it.
fn straddles(a: f64, b: f64, value: f64) -> bool {
    (a - value).is_sign_negative() != (b - value).is_sign_negative()
}

/// Where a search starts below `value` when no `--min` is given: a hundredth
/// of a positive value, a hundred times a negative one, -1,000 for zero.
fn below(value: f64) -> f64 {
    if value > 0.0 {
        value * 0.01
    } else if value < 0.0 {
        value * 100.0
    } else {
        -1000.0
    }
}

/// Where a search starts above `value` when no `--max` is given: the
/// mirror of [`below`].
fn above(value: f64) -> f64 {
    if value > 0.0 {
        value * 100.0
    } else if value < 0.0 {
        value * 0.01
    } else {
        1000.0
    }
}

/// Widen the interval 10, 100 and then 1,000 times, away from zero at each
/// end, until the output crosses the target between two points: that pair,
/// each with its output. An end the user gave (`--min`, `--max`) is kept
/// where it is, so with both given nothing is widened. Then, for an end not
/// given, the other side of 0 is tried, from minus the input's size, as far
/// as the model calculates there. When the output never crosses, the error
/// names the widest range tried and the output at each end.
fn expand_search_range_quiet(
    base_model: &crate::types::ParsedModel,
    (vary, target, value, tolerance, input): (&str, &str, f64, f64, f64),
    mut points: Vec<Point>,
    (min, max): (Option<f64>, Option<f64>),
) -> ForgeResult<((f64, f64), (f64, f64))> {
    let lower = points.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let upper = points.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let (low_given, high_given) = (min.is_some(), max.is_some());
    let factors: &[f64] = if low_given && high_given {
        &[]
    } else {
        &[10.0, 100.0, 1000.0]
    };
    for factor in factors {
        let exp_low = if low_given {
            lower
        } else if lower.is_sign_positive() {
            lower / factor
        } else {
            lower * factor
        };
        let exp_high = if high_given {
            upper
        } else if upper.is_sign_positive() {
            upper * factor
        } else {
            upper / factor
        };
        points.push((
            exp_low,
            calculate_with_override(base_model, vary, exp_low, target)?,
        ));
        points.push((
            exp_high,
            calculate_with_override(base_model, vary, exp_high, target)?,
        ));
        if let Some(found) = settled(&points, (value, tolerance)) {
            return Ok(found);
        }
    }
    // The ends, widened, bracket nothing: the input's own value may, when it
    // lies between them and the model calculates there
    if (lower..=upper).contains(&input) {
        if let Ok(y) = calculate_with_override(base_model, vary, input, target) {
            points.push((input, y));
        }
    }
    if let Some(found) = settled(&points, (value, tolerance)) {
        return Ok(found);
    }
    let widest = |points: &[(f64, f64)]| {
        let at = |pick: fn(&(f64, f64), &(f64, f64)) -> std::cmp::Ordering| {
            points.iter().copied().min_by(pick).unwrap_or_default()
        };
        (
            at(|a, b| a.0.total_cmp(&b.0)),
            at(|a, b| b.0.total_cmp(&a.0)),
        )
    };
    // The other side of 0: where the root of a straight line may be, with an
    // input that is positive and a root below it. A point where the model
    // does not calculate is no answer, and no error
    if input != 0.0 {
        let side = if input.is_sign_positive() { -1.0 } else { 1.0 };
        let wanted = if input.is_sign_positive() {
            !low_given
        } else {
            !high_given
        };
        if wanted {
            for factor in [1.0, 10.0, 100.0, 1000.0] {
                let x = side * input.abs() * factor;
                // Never past a bound the user gave
                let within =
                    (min.unwrap_or(f64::NEG_INFINITY)..=max.unwrap_or(f64::INFINITY)).contains(&x);
                if !within {
                    continue;
                }
                if let Ok(y) = calculate_with_override(base_model, vary, x, target) {
                    points.push((x, y));
                    if let Some(found) = settled(&points, (value, tolerance)) {
                        return Ok(found);
                    }
                }
            }
        }
    }
    let pole = jumps_through_infinity(base_model, (vary, target), &points);
    Err(ForgeError::Validation(no_crossing(
        (vary, target, value),
        widest(&points),
        pole,
        match (low_given, high_given) {
            (true, true) => "the range given",
            (false, false) => "the widest range tried",
            _ => "the widest range tried within the bound given",
        },
    )))
}

/// The pair `widen` stops at: a point at the target (the pair of it with
/// itself), or the neighbours that straddle it.
fn settled(
    points: &[(f64, f64)],
    (value, tolerance): (f64, f64),
) -> Option<((f64, f64), (f64, f64))> {
    match first_bracket(points, (value, tolerance)) {
        Found::Hit(x, y) => Some(((x, y), (x, y))),
        Found::Between(pair) => Some(pair),
        Found::Nowhere => None,
    }
}

/// What a goal seek says when the output never crosses the target: the
/// widest range tried with the output at each end and, when the output
/// changes sign between the ends without reaching the target, that it may
/// jump through a pole.
fn no_crossing(
    (vary, target, value): (&str, &str, f64),
    ((low, y_low), (high, y_high)): ((f64, f64), (f64, f64)),
    pole: bool,
    range: &str,
) -> String {
    let said = format!(
        "No solution found. Varying '{vary}' from {low} to {high}, {range}, \
         '{target}' is {y_low} at {low} and {y_high} at {high}, and does not cross the target \
         value {value}."
    );
    if pole {
        format!(
            "{said} The output changes sign between the ends without crossing {value}, as a \
             division by a result that passes zero does (it jumps through infinity): seek a \
             target on that result instead."
        )
    } else {
        let side = if y_low.total_cmp(&value).is_lt() {
            "below"
        } else {
            "above"
        };
        format!(
            "{said} It is {side} {value} at every point tried, so it may cross between them: \
             give --min and --max around a value where it is on the other side."
        )
    }
}

/// Whether the output changes sign between two neighbouring points by going
/// through infinity, as `10 / (x - 5)` does, and not through 0: narrow the
/// pair down to where the sign changes, and see whether the output there is
/// larger than at either point.
fn jumps_through_infinity(
    base_model: &crate::types::ParsedModel,
    (vary, target): (&str, &str),
    points: &[(f64, f64)],
) -> bool {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    sorted
        .windows(2)
        .filter(|w| straddles(w[0].1, w[1].1, 0.0))
        .any(|w| {
            let ((mut a, ya), (mut b, yb)) = (w[0], w[1]);
            let bigger = ya.abs().max(yb.abs());
            let mut last = bigger;
            for _ in 0..40 {
                let m = f64::midpoint(a, b);
                let Ok(y) = calculate_with_override(base_model, vary, m, target) else {
                    return false;
                };
                last = y.abs();
                if straddles(y, ya, 0.0) {
                    b = m;
                } else {
                    a = m;
                }
            }
            last.total_cmp(&bigger).is_gt()
        })
}

#[cfg(test)]
mod tests {
    /// The audit lane's cases (validation/sweep/analyses.py), each figure by
    /// hand or from R's `uniroot`, written in the comment beside it.
    mod audited_roots {
        use crate::cli::commands::analysis::goal_seek_core;
        use std::path::{Path, PathBuf};

        /// units 1000, price 12.5, vc 7.5, fixed 10000: the profit is
        /// 1000 * (12.5 - 7.5) - fixed = 5,000 - fixed, and 5 units - 10,000
        const LINE: &str = "_forge_version: \"5.0.0\"\na:\n  units: {value: 1000}\n  price: {value: 12.5}\n  vc: {value: 7.5}\n  fixed: {value: 10000}\nr:\n  profit: {value: 0, formula: \"=a.units * (a.price - a.vc) - a.fixed\"}\n";
        /// profit = 1000 (price - 6) - 3000 = 4,000 - fixed at price 10
        const SHOP: &str = "_forge_version: \"5.0.0\"\na:\n  units: {value: 1000}\n  price: {value: 10}\n  vc: {value: 6}\n  fixed: {value: 3000}\nr:\n  profit: {value: 0, formula: \"=a.units * (a.price - a.vc) - a.fixed\"}\n";
        /// profit = -50 p^2 + 1300 p - 7500: 8.64110105645933 and
        /// 17.3588989435405 (closed form (1300 -+ sqrt(190000)) / 100, and
        /// R's uniroot on [0, 13] and [13, 30]), +500 at the plan price 10
        const QUAD: &str = "_forge_version: \"5.0.0\"\na:\n  price: {value: 10}\nr:\n  demand: {value: 0, formula: \"=1000 - 50 * a.price\"}\n  profit: {value: 0, formula: \"=(a.price - 6) * r.demand - 1500\"}\n";

        fn file(dir: &Path, model: &str) -> PathBuf {
            let path = dir.join("m.yaml");
            std::fs::write(&path, model).unwrap();
            path
        }

        /// The answer of goal-seek on `model` (tolerance 1e-4, as break-even)
        fn seek(
            model: &str,
            (target, value): (&str, f64),
            vary: &str,
            bounds: (Option<f64>, Option<f64>),
        ) -> Result<(f64, bool), String> {
            let dir = tempfile::tempdir().unwrap();
            goal_seek_core(
                &file(dir.path(), model),
                target,
                value,
                vary,
                bounds,
                0.0001,
                false,
            )
            .map(|r| (r.solution, r.converged))
            .map_err(|e| e.to_string())
        }

        fn near(got: Result<(f64, bool), String>, want: f64) {
            let (x, converged) = got.unwrap();
            assert!(converged && (x - want).abs() < 1e-3, "{x}, by hand {want}");
        }

        /// E-BREAK-EVEN-ROOT-AT-A-BOUND: 5,000 - fixed is 0 on --min 5000
        /// (R: uniroot(function(x) 5000 - x, c(5000, 6000)) is 5000), and
        /// 5 units - 10,000 is 0 at 2,000; an end at the target is the answer
        #[test]
        fn a_root_on_the_lower_bound_is_the_answer() {
            near(
                seek(
                    LINE,
                    ("r.profit", 0.0),
                    "a.fixed",
                    (Some(5000.0), Some(6000.0)),
                ),
                5000.0,
            );
            near(
                seek(
                    LINE,
                    ("r.profit", 0.0),
                    "a.units",
                    (Some(2000.0), Some(3000.0)),
                ),
                2000.0,
            );
            // profit is 1,000 at fixed 4,000 (5,000 - 4,000)
            near(
                seek(
                    LINE,
                    ("r.profit", 1000.0),
                    "a.fixed",
                    (Some(4000.0), Some(6000.0)),
                ),
                4000.0,
            );
            // and on the upper bound, as before
            near(
                seek(
                    LINE,
                    ("r.profit", 0.0),
                    "a.fixed",
                    (Some(4000.0), Some(5000.0)),
                ),
                5000.0,
            );
        }

        /// E-BREAK-EVEN-SEARCH-FROM-THE-INPUT: the plan price 10 is between
        /// the roots, so the nearer one below is found without bounds and
        /// with --min 0 --max 30, which the message called "does not cross"
        #[test]
        fn a_quadratic_is_bracketed_from_the_input_and_the_lower_root_is_found() {
            for bounds in [(None, None), (Some(0.0), Some(30.0))] {
                near(
                    seek(QUAD, ("r.profit", 0.0), "a.price", bounds),
                    8.641_101_056_459_33,
                );
            }
            near(
                seek(QUAD, ("r.profit", 0.0), "a.price", (Some(13.0), Some(30.0))),
                17.358_898_943_540_5,
            );
        }

        /// E-GOAL-SEEK-ROOT-OF-THE-OTHER-SIGN: 4,000 - fixed is 5,000 at
        /// -1,000, below 0 for a positive input; an answer where the model
        /// does not calculate is not an error (SQRT of a negative)
        #[test]
        fn an_answer_below_zero_is_found_for_a_positive_input() {
            near(
                seek(SHOP, ("r.profit", 5000.0), "a.fixed", (None, None)),
                -1000.0,
            );
            // Above 0 for a negative input, the mirror: 100 x is 1,000 at 10
            let negative =
                "_forge_version: \"5.0.0\"\nx: {value: -1}\ny: {value: 0, formula: \"=100 * x\"}\n";
            near(seek(negative, ("y", 1000.0), "x", (None, None)), 10.0);
            let root =
                "_forge_version: \"5.0.0\"\nx: {value: 4}\ny: {value: 0, formula: \"=SQRT(x)\"}\n";
            let said = seek(root, ("y", -3.0), "x", (None, None)).unwrap_err();
            assert!(
                said.starts_with("Validation error: No solution found."),
                "{said}"
            );
        }

        /// A line below 5,000 at both ends is no division: the message says
        /// so, and what to give instead (`gs_no_root_in_bounds`: 1000 (price
        /// - 6) - 3000 is -9,000 at 0 and 2,000 at 11)
        #[test]
        fn a_line_that_stays_below_the_target_is_not_called_a_division() {
            let said = seek(
                SHOP,
                ("r.profit", 5000.0),
                "a.price",
                (Some(0.0), Some(11.0)),
            )
            .unwrap_err();
            assert!(!said.contains("division"), "{said}");
            assert!(
                said.contains("It is above 5000 at every point tried")
                    || said.contains("It is below 5000 at every point tried"),
                "{said}"
            );
        }

        /// E-NEGATIVE-OPTION-VALUES: a minus sign after --value, --min, --max
        /// and --range is a number. 4,000 - fixed is -500 at 4,500; 0 at
        /// 4,000; 5,000 at -1,000 (hand)
        #[test]
        fn a_negative_number_follows_value_min_and_range() {
            let dir = tempfile::tempdir().unwrap();
            let path = file(dir.path(), SHOP);
            let path = path.to_str().unwrap();
            let seek = crate::cli::forge(&[
                "goal-seek",
                path,
                "--target",
                "r.profit",
                "--value",
                "-500",
                "--vary",
                "a.fixed",
            ]);
            assert!(
                seek.success() && seek.both().contains("a.fixed = 4,500.00"),
                "{}",
                seek.both()
            );
            let bounded = crate::cli::forge(&[
                "goal-seek",
                path,
                "--target",
                "r.profit",
                "--value",
                "5000",
                "--vary",
                "a.fixed",
                "--min",
                "-10000",
                "--max",
                "3000",
            ]);
            assert!(
                bounded.success() && bounded.both().contains("a.fixed = -1,000.00"),
                "{}",
                bounded.both()
            );
            let even = crate::cli::forge(&[
                "break-even",
                path,
                "--output",
                "r.profit",
                "--vary",
                "a.fixed",
                "--min",
                "-5000",
                "--max",
                "6000",
            ]);
            assert!(
                even.success() && even.both().contains("a.fixed = 4,000.00"),
                "{}",
                even.both()
            );
            let sensitivity = crate::cli::forge(&[
                "sensitivity",
                path,
                "--vary",
                "a.fixed",
                "--range",
                "-1000,1000,500",
                "--output",
                "r.profit",
            ]);
            assert!(
                sensitivity.success() && sensitivity.both().contains("-1000.0000 5,000.00"),
                "{}",
                sensitivity.both()
            );
            let two = crate::cli::forge(&[
                "sensitivity",
                path,
                "--vary",
                "a.fixed",
                "--range",
                "0,1000,500",
                "--vary2",
                "a.units",
                "--range2",
                "-1000,1000,1000",
                "--output",
                "r.profit",
            ]);
            assert!(two.success(), "{}", two.both());
        }
    }

    /// Where the search starts when an end is not given, by hand: a hundredth
    /// and a hundred times a positive input, the mirror for a negative one,
    /// and -1,000 and 1,000 for 0
    #[test]
    fn the_first_ends_are_a_hundredth_and_a_hundred_times_the_input() {
        let near = |got: f64, want: f64| assert!((got - want).abs() < 1e-12, "{got}, {want}");
        near(super::below(2.0), 0.02);
        near(super::below(-2.0), -200.0);
        near(super::below(0.0), -1000.0);
        near(super::above(2.0), 200.0);
        near(super::above(-2.0), -0.02);
        near(super::above(0.0), 1000.0);
    }

    fn model(x: &str, formula: &str) -> String {
        format!(
            "_forge_version: \"5.0.0\"\nx: {{value: {x}}}\ny: {{value: 0, formula: \"{formula}\"}}\n"
        )
    }

    fn seek(
        x: &str,
        formula: &str,
        value: f64,
        bounds: (Option<f64>, Option<f64>),
    ) -> Result<f64, String> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m.yaml");
        std::fs::write(&path, model(x, formula)).unwrap();
        crate::cli::commands::analysis::goal_seek_core(&path, "y", value, "x", bounds, 1e-4, false)
            .map(|r| r.solution)
            .map_err(|e| e.to_string())
    }

    /// A root close to 0 is reached by widening the low end of a positive
    /// input (0.01, 0.001, 0.0001) and the high end of a negative one, where
    /// the model does not calculate on the other side of 0 (the SQRT term is
    /// 0, and an error there): 1000 x is 0.5 at 0.0005 (hand)
    #[test]
    fn a_root_near_zero_is_found_by_widening_towards_it() {
        for (x, formula, value, want) in [
            ("1", "=1000 * x + 0 * SQRT(x)", 0.5, 0.0005),
            ("-1", "=1000 * x + 0 * SQRT(-x)", -0.5, -0.0005),
        ] {
            let got = seek(x, formula, value, (None, None)).unwrap();
            assert!((got - want).abs() < 1e-6, "{got}, by hand {want}");
        }
    }

    /// A model that does not calculate at the input's own value, or an input
    /// of 0, or a pole at the midpoint, ends in the plain refusal
    #[test]
    fn a_search_that_finds_nothing_says_so_wherever_the_model_does_not_calculate() {
        let refused = |x: &str, formula: &str, value: f64, bounds| {
            let said = seek(x, formula, value, bounds).unwrap_err();
            assert!(
                said.starts_with("Validation error: No solution found."),
                "{said}"
            );
            said
        };
        refused("1", "=IF(x = 1, SQRT(-1), x * x + 1)", 0.0, (None, None));
        refused("0", "=x * x + 1", 0.0, (None, None));
        // 1 / (x - 5) is -0.2 at 0 and 0.2 at 10, and the midpoint 5 is the
        // pole itself: the pole is not named, as it cannot be looked at
        let said = refused("20", "=1 / (x - 5)", 100.0, (Some(0.0), Some(10.0)));
        assert!(!said.contains("division"), "{said}");
    }

    /// An end not given starts from the input unless the other end given
    /// would fall on its wrong side, and then from that end: each case is
    /// bracketed from the ends named, so the bisection takes the steps it does
    /// from them (15 from [1.5, 200] for 1.7, 12 from [0.01, 1] for 0.5, and
    /// the mirrors); y = x, so the root is the target itself
    #[test]
    fn an_end_given_decides_where_the_other_starts() {
        let run = |x: &str, value: f64, bounds| {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("m.yaml");
            std::fs::write(&path, model(x, "=x")).unwrap();
            let found = crate::cli::commands::analysis::goal_seek_core(
                &path, "y", value, "x", bounds, 1e-4, false,
            )
            .unwrap();
            assert!((found.solution - value).abs() < 1e-3, "{}", found.solution);
            found.iterations
        };
        assert_eq!(run("150", 1.7, (None, Some(200.0))), 15);
        assert_eq!(run("-150", -1.7, (Some(-200.0), None)), 15);
        assert_eq!(run("150", 0.5, (None, Some(1.0))), 12);
        assert_eq!(run("-150", -0.5, (Some(-1.0), None)), 12);
    }

    /// The other side of 0 is searched only inside a bound given: y = 100 x
    /// is -100 at -1, which is above --max -5; and y = 100 x is 100 at 1,
    /// below --min 50 (the review's cases)
    #[test]
    fn the_other_side_of_zero_stays_inside_a_bound_given() {
        for (x, value, bounds) in [
            ("1", -100.0, (None, Some(-5.0))),
            ("-1", 100.0, (Some(50.0), None)),
        ] {
            let said = seek(x, "=100 * x", value, bounds).unwrap_err();
            assert!(
                said.starts_with("Validation error: No solution found."),
                "{said}"
            );
            assert!(said.contains("within the bound given"), "{said}");
        }
    }
}
