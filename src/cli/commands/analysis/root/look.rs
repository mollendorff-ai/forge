//! Where the search of [`super::seek`] looks when the first ends bracket
//! nothing: wider ends, the input, the other side of 0, where the model
//! starts to calculate, each side of a pole, and between points where the
//! output turns; and what it says when the output crosses the target nowhere.

use super::{bisect, no_float_between, straddles, Ended, Point, Search, EDGE_STEPS, TURN_POINTS};
use crate::cli::commands::display_number;
use crate::cli::commands::results::GoalSeekResult;
use crate::error::ForgeResult;

impl Search<'_> {
    /// Split each pair of neighbouring points whose midpoint's output lies
    /// outside theirs, again and again: the output turns or jumps through a
    /// pole between them, as `1 / (x - 5) - 2` does between 3 and 300, where
    /// both ends are below 0 and it crosses 0 at 5.5. At most
    /// [`TURN_POINTS`] points are tried.
    pub(super) fn turns(&mut self) -> Option<ForgeResult<GoalSeekResult>> {
        let mut sorted = self.points.clone();
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut pairs: Vec<(Point, Point)> = sorted.windows(2).map(|w| (w[0], w[1])).collect();
        let mut tried = 0;
        while let Some((a, b)) = pairs.pop() {
            let m = f64::midpoint(a.0, b.0);
            if tried == TURN_POINTS || no_float_between(a.0, m) {
                continue;
            }
            tried += 1;
            let Some(y) = self.at(m) else { continue };
            if let Some(answer) = self.resolve() {
                return Some(answer);
            }
            if y < a.1.min(b.1) || y > a.1.max(b.1) {
                pairs.push((a, (m, y)));
                pairs.push(((m, y), b));
            }
        }
        None
    }

    /// Widen the interval 10, 100 and then 1,000 times, away from zero at
    /// each end, until the output crosses the target between two points. An
    /// end the user gave (`--min`, `--max`) is kept where it is, so with both
    /// given nothing is widened. Then the input's own value, when it lies
    /// between the first ends; then, for an end not given, the other side of
    /// 0, from minus the input's size.
    pub(super) fn widen(
        &mut self,
        (lower, upper): (f64, f64),
        input: f64,
        (min, max): (Option<f64>, Option<f64>),
    ) -> Option<ForgeResult<GoalSeekResult>> {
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
            self.at(exp_low);
            self.at(exp_high);
            if let Some(answer) = self.resolve() {
                return Some(answer);
            }
        }
        // The ends, widened, bracket nothing: the input's own value may, when
        // it lies between them
        if (lower..=upper).contains(&input) {
            self.at(input);
            if let Some(answer) = self.resolve() {
                return Some(answer);
            }
        }
        // The other side of 0: where the root of a straight line may be, with
        // an input that is positive and a root below it
        let wanted = if input.is_sign_positive() {
            !low_given
        } else {
            !high_given
        };
        if input == 0.0 || !wanted {
            return None;
        }
        let side = if input.is_sign_positive() { -1.0 } else { 1.0 };
        let allowed = min.unwrap_or(f64::NEG_INFINITY)..=max.unwrap_or(f64::INFINITY);
        for factor in [1.0, 10.0, 100.0, 1000.0] {
            let x = side * input.abs() * factor;
            // Never past a bound the user gave
            if allowed.contains(&x) && self.at(x).is_some() {
                if let Some(answer) = self.resolve() {
                    return Some(answer);
                }
            }
        }
        None
    }

    /// Between each value where the model does not calculate and its
    /// neighbour where it does, halve towards where it starts to: each point
    /// found there may cross the target with the others.
    pub(super) fn edges(&mut self) -> Option<ForgeResult<GoalSeekResult>> {
        let mut tried: Vec<(f64, bool)> = self.points.iter().map(|p| (p.0, true)).collect();
        tried.extend(self.failed.iter().map(|f| (f.0, false)));
        tried.sort_by(|a, b| a.0.total_cmp(&b.0));
        let pairs: Vec<(f64, f64)> = tried
            .windows(2)
            .filter(|w| w[0].1 != w[1].1)
            .map(|w| {
                if w[0].1 {
                    (w[1].0, w[0].0)
                } else {
                    (w[0].0, w[1].0)
                }
            })
            .collect();
        for (mut bad, mut good) in pairs {
            for _ in 0..EDGE_STEPS {
                let m = f64::midpoint(bad, good);
                if self.at(m).is_none() {
                    bad = m;
                    continue;
                }
                good = m;
                if let Some(answer) = self.resolve() {
                    return Some(answer);
                }
            }
        }
        None
    }

    /// Where the output changes sign between two neighbouring points, see
    /// whether it does so through infinity, as `10 / (x - 5)` does at 5,
    /// and not through 0; at each such pole, look for the target on each side.
    pub(super) fn poles(&mut self) -> Option<ForgeResult<GoalSeekResult>> {
        let mut sorted = self.points.clone();
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
        let changes: Vec<(Point, Point)> = sorted
            .windows(2)
            .filter(|w| straddles(w[0].1, w[1].1, 0.0))
            .map(|w| (w[0], w[1]))
            .collect();
        for pair in changes {
            let ended = bisect(&|x| self.eval(x), pair, 0.0, 0.0);
            if let Ended::Pole(a, b) = ended {
                self.pole(a, b);
                if let Some(answer) = self.resolve() {
                    return Some(answer);
                }
            }
        }
        None
    }

    /// What the search says when the output never crosses the target: the
    /// widest range where it calculates, the output at each end, a pole
    /// found, and the first value where it does not calculate.
    pub(super) fn nothing_found(&self, (min, max): (Option<f64>, Option<f64>)) -> String {
        let (vary, target) = (self.vary, self.target);
        let failure = self
            .failed
            .first()
            .map(|(x, e)| format!("At '{vary}' = {x}, '{target}' cannot be calculated: {e}"));
        let mut sorted = self.points.clone();
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
        let range = match (min.is_some(), max.is_some()) {
            (true, true) => "the range given",
            (false, false) => "the widest range tried",
            _ => "the widest range tried within the bound given",
        };
        match (sorted.first(), sorted.last()) {
            (Some(&low), Some(&high)) => {
                let pole = self.pole;
                let said = no_crossing((vary, target, self.value), (low, high), pole, range);
                match failure {
                    Some(failure) => format!("{said} {failure}"),
                    None => said,
                }
            },
            _ => format!(
                "No solution found. '{target}' cannot be calculated at any value of '{vary}' \
                 tried. {}",
                failure.unwrap_or_default()
            ),
        }
    }
}

/// What a goal seek says when the output never crosses the target: the
/// widest range tried with the output at each end and, when the output
/// changes sign through a pole without reaching the target, where.
fn no_crossing(
    (vary, target, value): (&str, &str, f64),
    ((low, y_low), (high, y_high)): (Point, Point),
    pole: Option<(Point, Point)>,
    range: &str,
) -> String {
    let said = format!(
        "No solution found. Varying '{vary}' from {low} to {high}, {range}, \
         '{target}' is {y_low} at {low} and {y_high} at {high}, and does not cross the target \
         value {value}."
    );
    pole.map_or_else(
        || {
            let side = if y_low.total_cmp(&value).is_lt() {
                "below"
            } else {
                "above"
            };
            format!(
                "{said} It is {side} {value} at every point tried, so it may cross between them: \
                 give --min and --max around a value where it is on the other side."
            )
        },
        |((a, y_a), (b, y_b))| {
            let near = crate::core::precision::to_15_digits(f64::midpoint(a, b));
            format!(
                "{said} The output changes sign between the ends without crossing {value}: it \
                 jumps from {} to {} near {near}, as a division by a result that passes \
                 zero does, or a step: seek a target on that result instead.",
                display_number(y_a),
                display_number(y_b),
            )
        },
    )
}

#[cfg(test)]
mod tests {
    use super::super::tests::{found, model, seek};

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
        // No value calculates at all: the refusal names the first tried
        let said = seek("1", "=SQRT(-1) + x", 0.0, (None, None)).unwrap_err();
        assert_eq!(
            said,
            "Validation error: No solution found. 'y' cannot be calculated at any value of 'x' \
             tried. At 'x' = 0.01, 'y' cannot be calculated: Formula evaluation error: y: SQRT \
             of negative number (formula: =SQRT(-1) + x)"
        );
    }

    /// E-SEEK-POLE-AND-ERROR-POINTS, case 1: 1 / (x - 5) = 2 at x = 5.5 (hand:
    /// x - 5 = 1/2), past the pole at 5 from the input 3, with and without
    /// bounds; and 1 / (x - 5) = -2 at 4.5, on the pole's other side
    #[test]
    fn a_root_past_a_pole_is_found() {
        for bounds in [(None, None), (Some(0.0), Some(10.0))] {
            let at = found("3", "=1 / (x - 5)", 2.0, bounds).unwrap();
            assert!(
                at.converged && (at.solution - 5.5).abs() < 1e-4,
                "{bounds:?}: {}",
                at.solution
            );
            let at = found("8", "=1 / (x - 5)", -2.0, bounds).unwrap();
            assert!(
                at.converged && (at.solution - 4.5).abs() < 1e-4,
                "{bounds:?}: {}",
                at.solution
            );
        }
        // 10 / (x - 5) = 5 at 7 (hand), from the input 1
        let at = found("1", "=10 / (x - 5)", 5.0, (None, None)).unwrap();
        assert!(
            at.converged && (at.solution - 7.0).abs() < 1e-4,
            "{}",
            at.solution
        );
    }

    /// E-SEEK-POLE-AND-ERROR-POINTS, case 2: SQRT(x) - 1 = 0 at x = 1 (hand),
    /// where --min -100 is a point the model does not calculate at: it is
    /// skipped, and the search goes on between it and the points that do
    #[test]
    fn a_bound_where_the_model_does_not_calculate_is_skipped() {
        for bounds in [(Some(-100.0), Some(100.0)), (None, None)] {
            // The slope at 1 is 1/2, so within 1e-4 of 0 is within 2e-4 of 1
            let at = found("10", "=SQRT(x) - 1", 0.0, bounds).unwrap();
            assert!(
                at.converged && (at.solution - 1.0).abs() <= 2e-4,
                "{bounds:?}: {}",
                at.solution
            );
        }
    }

    /// 1000 |x| is 0.5 at x = 0.0005 and -0.0005 (hand), and everywhere
    /// else it calculates, so only widening the end nearest 0 towards it
    /// (0.001 and 0.0001 from the input 1; -0.001 and -0.0001 from -1)
    /// brackets it: the other side of 0 is as far from it as this side
    #[test]
    fn the_end_nearest_zero_widens_towards_it() {
        for (x, root) in [("1", 0.0005), ("-1", -0.0005)] {
            let at = found(x, "=1000 * ABS(x)", 0.5, (None, None)).unwrap();
            assert!(
                at.converged && (at.solution - root).abs() <= 1e-7,
                "{x}: {}",
                at.solution
            );
        }
    }

    /// The model of `y` = `formula` on `x`
    fn parsed(dir: &std::path::Path, formula: &str) -> crate::types::ParsedModel {
        let path = dir.join("m.yaml");
        std::fs::write(&path, model("1", formula)).unwrap();
        crate::parser::parse_model(&path).unwrap()
    }

    /// Between points whose outputs are the same, a midpoint with that
    /// output too is no turn: y = 3 everywhere, so the pairs of 0, 10 and
    /// 20 are each tried once, at 5 and 15. A sawtooth of an odd period,
    /// MOD(7919.123 x, 1), below 1 everywhere so never 2, turns between
    /// most pairs at every scale: the pairs are split until `TURN_POINTS`
    /// points are tried, and no more
    #[test]
    fn turns_split_only_where_the_output_turns_and_stop_at_their_budget() {
        const SAW: [f64; 21] = [
            0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0,
            16.0, 17.0, 18.0, 19.0, 20.0,
        ];
        let dir = tempfile::tempdir().unwrap();
        for (formula, xs, added) in [
            ("=3 + 0 * x", &[0.0, 10.0, 20.0][..], 2),
            ("=MOD(7919.123 * x, 1)", &SAW[..], super::TURN_POINTS),
        ] {
            let model = parsed(dir.path(), formula);
            let mut search = super::Search {
                model: &model,
                vary: "x",
                target: "y",
                value: 2.0,
                tolerance: 1e-4,
                points: Vec::new(),
                failed: Vec::new(),
                apart: Vec::new(),
                pole: None,
                unreached: None,
            };
            for &x in xs {
                search.at(x);
            }
            assert!(search.turns().is_none(), "{formula}");
            assert_eq!(search.points.len() - xs.len(), added, "{formula}");
        }
    }

    /// IF(x > 50, 1, -1) IF(|x - 50| < 1, 15, 0.02) is only ever 0.02,
    /// -0.02, 15 or -15 (hand), so never 100. Its sign changes at 50 by a
    /// jump further from 0 than the ends 0 and 100 (-0.02 and 0.02), with no
    /// value where it does not calculate: the search for poles finds that
    /// one, neither side of it reaches 100, and the refusal names it
    #[test]
    fn a_pole_found_last_with_the_target_on_neither_side_is_named() {
        let formula = "=IF(x > 50, 1, -1) * IF(ABS(x - 50) < 1, 15, 0.02)";
        let said = found("20", formula, 100.0, (Some(0.0), Some(100.0))).unwrap_err();
        assert!(
            said.starts_with("Validation error: No solution found."),
            "{said}"
        );
        assert!(said.contains("near 50"), "{said}");
    }

    /// x - 5 is 100 only at x = 105 (hand), outside --min 0 --max 10; it
    /// changes sign at 5, through 0 and not through a pole, so the search
    /// for poles finds none and the refusal names no division
    #[test]
    fn a_sign_change_through_zero_is_no_pole() {
        let said = found("3", "=x - 5", 100.0, (Some(0.0), Some(10.0))).unwrap_err();
        assert!(
            said.starts_with("Validation error: No solution found."),
            "{said}"
        );
        assert!(
            said.contains("It is below 100 at every point tried"),
            "{said}"
        );
    }

    /// 1 / (x - 5) is 0.1 only at x = 15 (hand), outside --min 0 --max 10:
    /// the pole near 5 is found, neither side of it reaches 0.1, and the
    /// refusal names the pole
    #[test]
    fn a_pole_with_the_target_on_neither_side_is_no_solution() {
        let said = found("3", "=1 / (x - 5)", 0.1, (Some(0.0), Some(10.0))).unwrap_err();
        assert!(
            said.starts_with("Validation error: No solution found."),
            "{said}"
        );
        assert!(said.contains("near 5"), "{said}");
    }

    /// E-SEEK-POLE-AND-ERROR-POINTS, case 3: 1 / (x - 5) is never 0 (hand), and
    /// its midpoint on --min 0 --max 10 is the pole itself: the answer is no
    /// solution, naming the pole, not the division by zero there
    #[test]
    fn a_pole_at_the_midpoint_is_no_solution_and_not_an_error() {
        let said = found("3", "=1 / (x - 5)", 0.0, (Some(0.0), Some(10.0))).unwrap_err();
        assert!(
            said.starts_with("Validation error: No solution found."),
            "{said}"
        );
        assert!(said.contains("near 5"), "{said}");
    }

    /// Blind cases (ADR-090) of E-SEEK-INPUT-ALREADY-AT-TARGET and
    /// E-SEEK-POLE-AND-ERROR-POINTS, as a fresh agent wrote them from the
    /// items and --help alone. Each root's figure is its algebra by hand,
    /// beside it, and how near it must be is the tolerance on the output
    /// over the slope there. A break-even is a goal seek for 0. Case 10
    /// without bounds was moved, word for word, on the maintainer's word,
    /// into the acceptance of E-SEEK-ASYMPTOTE-WITHIN-TOLERANCE (engine).
    mod blind {
        use super::found;

        /// (case, input, formula, target, bounds, tolerance, root, how near)
        type Root = (
            &'static str,
            &'static str,
            &'static str,
            f64,
            (Option<f64>, Option<f64>),
            f64,
            f64,
            f64,
        );

        const ROOTS: &[Root] = &[
            // y(5) = 0: the input is the answer
            (
                "1 input_already_at_target",
                "5",
                "=x - 5",
                0.0,
                (None, None),
                1e-4,
                5.0,
                1e-12,
            ),
            // y(5) = 0
            (
                "2 equal_bounds_on_root",
                "3",
                "=x - 5",
                0.0,
                (Some(5.0), Some(5.0)),
                1e-4,
                5.0,
                0.0,
            ),
            // y(5) = 0, slope 1
            (
                "5 root_exactly_at_bound",
                "1",
                "=x - 5",
                0.0,
                (Some(0.0), Some(5.0)),
                1e-4,
                5.0,
                1e-4,
            ),
            // 1/(x-5) = 2: x = 5.5; slope -1/(x-5)^2 = -4, so 1e-4/4
            (
                "6 pole_target_past_pole_no_bounds",
                "3",
                "=1 / (x - 5)",
                2.0,
                (None, None),
                1e-4,
                5.5,
                2.5e-5,
            ),
            (
                "7 pole_target_past_pole_with_bounds",
                "3",
                "=1 / (x - 5)",
                2.0,
                (Some(0.0), Some(10.0)),
                1e-4,
                5.5,
                2.5e-5,
            ),
            // 1/(x-5) = -2: x = 4.5; slope -4
            (
                "8 pole_target_same_side",
                "3",
                "=1 / (x - 5)",
                -2.0,
                (None, None),
                1e-4,
                4.5,
                2.5e-5,
            ),
            (
                "9 pole_target_other_side_input_right",
                "8",
                "=1 / (x - 5)",
                -2.0,
                (None, None),
                1e-4,
                4.5,
                2.5e-5,
            ),
            // break-even: 1/(x-5) = 2 => x = 5.5; slope -4
            (
                "11 reciprocal_break_even_with_offset",
                "3",
                "=1 / (x - 5) - 2",
                0.0,
                (None, None),
                1e-4,
                5.5,
                2.5e-5,
            ),
            // SQRT(x) = 1 => x = 1; slope 1/(2 sqrt 1) = 0.5, so 1e-4/0.5
            (
                "12 sqrt_negative_at_bound",
                "10",
                "=SQRT(x) - 1",
                0.0,
                (Some(-100.0), Some(100.0)),
                1e-4,
                1.0,
                2e-4,
            ),
            (
                "13 sqrt_without_bounds",
                "10",
                "=SQRT(x) - 1",
                0.0,
                (None, None),
                1e-4,
                1.0,
                2e-4,
            ),
            // LN(1) = 0; slope 1/x = 1
            (
                "14 ln_zero_at_bound",
                "5",
                "=LN(x)",
                0.0,
                (Some(0.0), Some(10.0)),
                1e-4,
                1.0,
                1e-4,
            ),
            // e^2, python math.exp(2) = 7.38905609893065; slope 1/x = 0.13534
            (
                "15 ln_negative_bound",
                "1",
                "=LN(x) - 2",
                0.0,
                (Some(-10.0), Some(100.0)),
                1e-4,
                7.389_056_098_930_65,
                7.4e-4,
            ),
            // 1/x = 0.5 => x = 2; slope -1/x^2 = -0.25
            (
                "16 error_at_midpoint_division",
                "3",
                "=1 / x - 0.5",
                0.0,
                (Some(-10.0), Some(10.0)),
                1e-4,
                2.0,
                4e-4,
            ),
            // (-2)^3 + 8 = 0; slope 3 x^2 = 12
            (
                "19 negative_input_cubic",
                "-5",
                "=x^3 + 8",
                0.0,
                (None, None),
                1e-4,
                -2.0,
                8.4e-6,
            ),
            // 2x + 1 = 5 => x = 2; slope 2
            (
                "20 input_zero_target_nonzero",
                "0",
                "=2*x + 1",
                5.0,
                (None, None),
                1e-4,
                2.0,
                5e-5,
            ),
            // x/1e9 = 3; slope 1e-9, so 1e-4/1e-9
            (
                "21 large_scale",
                "1000000000",
                "=x / 1000000000 - 3",
                0.0,
                (None, None),
                1e-4,
                3e9,
                1e5,
            ),
            // 1e6 x = 3e-6 => 3e-12; slope 1e6, so 1e-12/1e6
            (
                "22 tiny_scale_tight_tolerance",
                "1",
                "=1000000 * x - 0.000003",
                0.0,
                (None, None),
                1e-12,
                3e-12,
                1e-18,
            ),
            // slope -4 at the root, 1e-9/4
            (
                "23 tight_tolerance_near_pole",
                "3",
                "=1 / (x - 5)",
                2.0,
                (None, None),
                1e-9,
                5.5,
                2.5e-10,
            ),
        ];

        #[test]
        fn each_root_is_found_within_the_tolerance_over_the_slope() {
            for &(case, x, formula, value, bounds, tolerance, root, near) in ROOTS {
                let dir = tempfile::tempdir().unwrap();
                let path = dir.path().join("m.yaml");
                std::fs::write(&path, super::model(x, formula)).unwrap();
                let got = crate::cli::commands::analysis::goal_seek_core(
                    &path, "y", value, "x", bounds, tolerance, false,
                );
                let at = got
                    .as_ref()
                    .map(|r| (r.solution, r.converged, r.iterations));
                assert!(
                    at.as_ref().is_ok_and(|a| a.1 && (a.0 - root).abs() <= near),
                    "{case}: {at:?}, by hand {root}"
                );
            }
            // Case 1: 0 iterations, or at most 1
            let one = found("5", "=x - 5", 0.0, (None, None)).map(|r| r.iterations);
            assert!(one.as_ref().is_ok_and(|i| *i <= 1), "{one:?}");
        }

        /// (case, input, formula, target, bounds, what the refusal says)
        type Refused = (
            &'static str,
            &'static str,
            &'static str,
            f64,
            Bounds,
            &'static str,
        );

        /// A goal seek's --min and --max
        type Bounds = (Option<f64>, Option<f64>);

        const REFUSED: &[Refused] = &[
            // y(7) = 2, and no other x is allowed
            (
                "3 equal_bounds_not_root",
                "3",
                "=x - 5",
                0.0,
                (Some(7.0), Some(7.0)),
                "No solution found",
            ),
            // x - 5 is 1 to 5 on [6, 10]
            (
                "4 root_not_in_bounds",
                "3",
                "=x - 5",
                0.0,
                (Some(6.0), Some(10.0)),
                "No solution found",
            ),
            // 1/(x-5) is never 0; the midpoint 5 is the pole
            (
                "10 reciprocal_never_zero",
                "3",
                "=1 / (x - 5)",
                0.0,
                (Some(0.0), Some(10.0)),
                "No solution found",
            ),
            // -1 - x^2 <= -1 < 0 everywhere
            (
                "17 all_points_fail",
                "3",
                "=SQRT(-1 - x*x)",
                1.0,
                (None, None),
                "No solution found",
            ),
            // x^2 + 1 >= 1 > 0
            (
                "18 no_real_root",
                "3",
                "=x^2 + 1",
                0.0,
                (None, None),
                "No solution found",
            ),
        ];

        #[test]
        fn each_target_out_of_reach_is_refused_with_no_solution() {
            for &(case, x, formula, value, bounds, said) in REFUSED {
                let got = found(x, formula, value, bounds);
                assert!(
                    got.as_ref()
                        .is_err_and(|e| e.starts_with(&format!("Validation error: {said}"))),
                    "{case}: {got:?}"
                );
            }
            // 10 must not be a division by zero; 17 says what cannot be
            // calculated, with a value of x
            let ten = found("3", "=1 / (x - 5)", 0.0, (Some(0.0), Some(10.0)));
            assert!(
                ten.as_ref().is_err_and(|e| !e.contains("Division by zero")),
                "{ten:?}"
            );
            let all = found("3", "=SQRT(-1 - x*x)", 1.0, (None, None));
            assert!(
                all.as_ref()
                    .is_err_and(|e| e.contains("cannot be calculated")
                        && e.contains("SQRT of negative number")
                        && e.contains("At 'x' = ")),
                "{all:?}"
            );
        }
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
