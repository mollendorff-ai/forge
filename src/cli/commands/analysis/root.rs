//! The root finder of `forge goal-seek` and `forge break-even`, and of the
//! break-evens `forge insights` looks for: bisection on one input, from the
//! input's own value, widened until the output crosses the target.
//!
//! A point where the model does not calculate is neither an answer nor a
//! stop: the search goes on between the points that do (E-SEEK-POLE-AND-ERROR-POINTS).
//! A pair of points whose outputs straddle the target through infinity, as
//! `1 / (x - 5)` does at 5, is a pole: it is never taken as a crossing, and
//! the target is looked for on each side of it.

use std::cmp::Ordering;

mod look;

use super::sensitivity::calculate_with_override;
use crate::cli::commands::results::{GoalSeekResult, GoalSeekSide};
use crate::error::{ForgeError, ForgeResult};
use crate::types::ParsedModel;

/// [`goal_seek_core`] on a model already read and made ready, with `vary`
/// and `target` as their full names: what `forge insights` calls for each
/// break-even it looks for, so that the figure it gives is the one
/// `forge break-even` prints with the same bounds.
///
/// # Errors
///
/// Returns an error if the input is a date, the bounds are the wrong way
/// round, or no solution exists in the search range.
pub fn seek(
    base_model: &ParsedModel,
    (target, value): (&str, f64),
    vary: &str,
    bounds: (Option<f64>, Option<f64>),
    tolerance: f64,
) -> ForgeResult<GoalSeekResult> {
    let (min, max) = bounds;
    let current_value = crate::cli::commands::scalar(base_model, vary)
        .and_then(|s| s.value)
        .unwrap_or(1.0);
    let mut search = Search {
        model: base_model,
        vary,
        target,
        value,
        tolerance,
        points: Vec::new(),
        failed: Vec::new(),
        apart: Vec::new(),
        pole: None,
        unreached: None,
    };

    if let (Some(min), Some(max)) = bounds {
        match min.partial_cmp(&max) {
            Some(Ordering::Less) => {},
            // Equal bounds are one value to try: the answer when it is at
            // the target (E-SEEK-INPUT-ALREADY-AT-TARGET)
            Some(Ordering::Equal) => {
                return search
                    .hit_at(min)
                    .ok_or_else(|| ForgeError::Validation(search.only(min)));
            },
            _ => {
                return Err(ForgeError::Validation(format!(
                    "The lowest value to try ({min}) must be below the highest ({max})"
                )))
            },
        }
    }
    // The input already at the target is the answer, as in Excel's Goal Seek
    let allowed = min.unwrap_or(f64::NEG_INFINITY)..=max.unwrap_or(f64::INFINITY);
    if let Some(found) = search
        .hit_at(current_value)
        .filter(|_| allowed.contains(&current_value))
    {
        return Ok(found);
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
    search.find((lower, upper), current_value, bounds)
}

/// Bisection gives up after this many midpoints, though a float runs out
/// first on any range Forge is given (about 60 halvings from 100 to 1).
const MAX_ITERATIONS: i32 = 200;

/// How many halvings look for where the model starts to calculate, between
/// a point where it does not and one where it does.
const EDGE_STEPS: usize = 64;

/// How many points [`Search::turns`] tries between the points of the search.
const TURN_POINTS: usize = 256;

/// An input tried and the output it gave.
type Point = (f64, f64);

/// What the points tried show about the target.
enum Found {
    /// A point whose output is within the tolerance of the target
    Hit(f64, f64),
    /// Two neighbouring points with the target between their outputs
    Between((Point, Point)),
    /// Neither
    Nowhere,
}

/// How a bisection ended.
enum Ended {
    /// At a point, within the tolerance or as near as floats allow (a step),
    /// after so many midpoints
    Root(Point, i32, (Point, Point)),
    /// Between two neighbouring points whose outputs are further from the
    /// target than the ends' were: the output jumps through infinity there
    Pole(Point, Point),
    /// At a value where the model does not calculate, nor at any other value
    /// tried between the two points, with its error
    Undefined(f64, Box<ForgeError>, (Point, Point)),
}

/// One goal seek: the model, the target, and what has been found so far.
struct Search<'a> {
    model: &'a ParsedModel,
    vary: &'a str,
    target: &'a str,
    value: f64,
    tolerance: f64,
    /// The points where the output was calculated
    points: Vec<Point>,
    /// The values where it was not, each with its error
    failed: Vec<(f64, ForgeError)>,
    /// Pairs of neighbouring values never taken as a crossing: the output
    /// jumps through infinity between them, or cannot be calculated there
    apart: Vec<(f64, f64)>,
    /// Where the first pole found is
    pole: Option<(Point, Point)>,
    /// The refusal of the first crossing where the model does not
    /// calculate, said when no other pair gives an answer
    unreached: Option<String>,
}

impl Search<'_> {
    /// The output at `x`, not kept.
    fn eval(&self, x: f64) -> ForgeResult<f64> {
        calculate_with_override(self.model, self.vary, x, self.target)
    }

    /// The output at `x`, kept as a point, or the error kept as a failure.
    fn at(&mut self, x: f64) -> Option<f64> {
        match self.eval(x) {
            Ok(y) => {
                self.points.push((x, y));
                Some(y)
            },
            Err(e) => {
                self.failed.push((x, e));
                None
            },
        }
    }

    /// The answer at `x`, when the output there is at the target.
    fn hit_at(&self, x: f64) -> Option<GoalSeekResult> {
        self.eval(x)
            .ok()
            .filter(|y| (y - self.value).abs() <= self.tolerance)
            .map(|y| self.solved((x, y), 0, None))
    }

    /// What equal bounds that are not at the target say: the output there.
    fn only(&self, x: f64) -> String {
        let (target, value) = (self.target, self.value);
        let there = match self.eval(x) {
            Ok(y) => format!("'{target}' is {y}, not the target value {value}"),
            Err(e) => format!("'{target}' cannot be calculated: {e}"),
        };
        format!("No solution found. --min and --max are both {x}, where {there}.")
    }

    /// The result of a search that ended at `(solution, achieved)`.
    fn solved(
        &self,
        (solution, achieved): Point,
        iterations: i32,
        ends: Option<(Point, Point)>,
    ) -> GoalSeekResult {
        let error = (achieved - self.value).abs();
        let converged = error <= self.tolerance;
        let side = |(input, output): Point| GoalSeekSide { input, output };
        let sides = ends
            .filter(|_| !converged)
            .map(|(low, high)| [side(low), side(high)]);
        GoalSeekResult {
            vary: self.vary.to_string(),
            target: self.target.to_string(),
            target_value: self.value,
            solution,
            achieved,
            error,
            iterations,
            converged,
            sides,
        }
    }

    /// The search, from the ends `lower` and `upper`: those ends, then wider
    /// ones, the input, the other side of 0, where the model starts to
    /// calculate, and each side of a pole, until the output crosses the
    /// target between two points.
    fn find(
        &mut self,
        (lower, upper): (f64, f64),
        input: f64,
        (min, max): (Option<f64>, Option<f64>),
    ) -> ForgeResult<GoalSeekResult> {
        self.at(lower);
        self.at(upper);
        if let Some(answer) = self.resolve() {
            return answer;
        }
        if let Some(answer) = self.widen((lower, upper), input, (min, max)) {
            return answer;
        }
        if let Some(answer) = self.edges() {
            return answer;
        }
        if let Some(answer) = self.poles() {
            return answer;
        }
        if let Some(answer) = self.turns() {
            return answer;
        }
        if let Some(said) = &self.unreached {
            return Err(ForgeError::Validation(said.clone()));
        }
        match (self.points.is_empty(), self.failed.first()) {
            // A refusal of the question itself (an output the model does not
            // have), the same at every value: said as it is
            (true, Some((_, ForgeError::Validation(said)))) => {
                Err(ForgeError::Validation(said.clone()))
            },
            _ => Err(ForgeError::Validation(self.nothing_found((min, max)))),
        }
    }

    /// Bisect each pair of neighbouring points that straddles the target,
    /// until one ends at a root (the answer); a pair that ends at a pole, or
    /// where the model does not calculate, is kept apart and the next pair
    /// is tried (the first of the latter is the refusal when nothing else
    /// is found).
    fn resolve(&mut self) -> Option<ForgeResult<GoalSeekResult>> {
        loop {
            let pair = match first_bracket(&self.points, &self.apart, (self.value, self.tolerance))
            {
                Found::Nowhere => return None,
                Found::Hit(x, y) => return Some(Ok(self.solved((x, y), 0, None))),
                Found::Between(pair) => pair,
            };
            let ended = bisect(&|x| self.eval(x), pair, self.value, self.tolerance);
            match ended {
                Ended::Root(point, iterations, ends) => {
                    return Some(Ok(self.solved(point, iterations, Some(ends))))
                },
                Ended::Pole(a, b) => self.pole(a, b),
                Ended::Undefined(x, e, (low, high)) => {
                    let (vary, target, value) = (self.vary, self.target, self.value);
                    let ((a, y_a), (b, y_b)) = (low, high);
                    self.unreached.get_or_insert_with(|| {
                        format!(
                        "No solution found: '{target}' crosses the target value {value} between \
                         '{vary}' = {a} ({y_a}) and {b} ({y_b}), and cannot be calculated at {x} \
                         between them: {e}"
                    )
                    });
                    self.set_apart(low, high);
                },
            }
        }
    }

    /// Keep the pole between `a` and `b`: both points, and the pair as one
    /// that is never a crossing.
    fn pole(&mut self, a: Point, b: Point) {
        self.pole.get_or_insert((a, b));
        self.set_apart(a, b);
    }

    /// Keep both points, and the pair as one that is never a crossing.
    fn set_apart(&mut self, a: Point, b: Point) {
        self.points.push(a);
        self.points.push(b);
        self.apart.push((a.0, b.0));
    }
}

/// What a bisection calculates: the output at one value, or why not.
type Eval<'e> = &'e dyn Fn(f64) -> ForgeResult<f64>;

/// Bisect `(low, high)`, whose outputs straddle `on`, until the output is
/// within `tolerance` of it or no float is left between the ends. A
/// midpoint where `eval` fails is replaced by another point between the
/// ends ([`between`]).
fn bisect(eval: Eval, (mut low, mut high): (Point, Point), on: f64, tolerance: f64) -> Ended {
    let worst = (low.1 - on).abs().max((high.1 - on).abs());
    let mut last = low;
    let mut iterations = 0;
    for _ in 0..MAX_ITERATIONS {
        let m = f64::midpoint(low.0, high.0);
        // No float left between low and high: the midpoint is one of them
        if m <= low.0 || m >= high.0 {
            last = if m <= low.0 { low } else { high };
            break;
        }
        let point = match between(eval, low.0, high.0) {
            Ok(point) => point,
            // Only the value that fails is left between the ends, as the
            // pole of 1 / (x - 3) is at 3: the ends are as near as floats
            // allow
            Err(_) if low.0.next_up().next_up() >= high.0 => {
                last = low;
                break;
            },
            Err((x, e)) => return Ended::Undefined(x, e, (low, high)),
        };
        iterations += 1;
        last = point;
        if (point.1 - on).abs() <= tolerance {
            break;
        }
        if straddles(low.1, point.1, on) {
            high = point;
        } else {
            low = point;
        }
    }
    // Further from `on` than either end, as no point within the tolerance
    // is (an end within it is an answer, never bisected): a pole
    if (last.1 - on).abs() > worst {
        Ended::Pole(low, high)
    } else {
        Ended::Root(last, iterations, (low, high))
    }
}

/// A point strictly between `low` and `high` where `eval` calculates: the
/// midpoint, else a quarter or an eighth of the way from either end; the
/// midpoint's error when none does.
fn between(eval: Eval, low: f64, high: f64) -> Result<Point, (f64, Box<ForgeError>)> {
    let mid = f64::midpoint(low, high);
    let error = match eval(mid) {
        Ok(y) => return Ok((mid, y)),
        Err(e) => e,
    };
    let (quarter, three) = (f64::midpoint(low, mid), f64::midpoint(mid, high));
    [
        quarter,
        three,
        f64::midpoint(low, quarter),
        f64::midpoint(three, high),
    ]
    .into_iter()
    .filter(|&x| x > low && x < high)
    .find_map(|x| eval(x).ok().map(|y| (x, y)))
    .ok_or_else(|| (mid, Box::new(error)))
}

/// Look through `points` (x, output): a point already at the target is the
/// answer (an end that is a root is not bisected away from); else the pair of
/// neighbouring points that straddle the target, the lowest first, but never
/// a pair across a pole.
fn first_bracket(points: &[Point], apart: &[(f64, f64)], (value, tolerance): (f64, f64)) -> Found {
    if let Some(&(x, y)) = points.iter().find(|p| (p.1 - value).abs() <= tolerance) {
        return Found::Hit(x, y);
    }
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    sorted
        .windows(2)
        .filter(|w| {
            let pair = (w[0].0.to_bits(), w[1].0.to_bits());
            !apart.iter().any(|p| (p.0.to_bits(), p.1.to_bits()) == pair)
        })
        .find(|w| straddles(w[0].1, w[1].1, value))
        .map_or(Found::Nowhere, |w| Found::Between((w[0], w[1])))
}

/// Whether no float lies strictly between `a` and `b` (`a` below `b`).
fn no_float_between(a: f64, b: f64) -> bool {
    let m = f64::midpoint(a, b);
    m <= a || m >= b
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

#[cfg(test)]
mod tests {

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

    pub(super) fn model(x: &str, formula: &str) -> String {
        format!(
            "_forge_version: \"5.0.0\"\nx: {{value: {x}}}\ny: {{value: 0, formula: \"{formula}\"}}\n"
        )
    }

    pub(super) fn seek(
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

    /// E-SEEK-POLE-AND-ERROR-POINTS: 1 / (x - 5) is -0.2 at 0 and 0.2 at 10,
    /// and the midpoint 5 is the pole itself; it is 100 at 5.01 (hand: x - 5
    /// = 1/100), on the pole's right, which was refused before
    #[test]
    fn a_root_beside_a_pole_at_the_midpoint_is_found() {
        let at = found("20", "=1 / (x - 5)", 100.0, (Some(0.0), Some(10.0))).unwrap();
        assert!(
            at.converged && (at.solution - 5.01).abs() < 1e-6,
            "{}",
            at.solution
        );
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

    /// The full result of a goal seek of `y` on `x`, tolerance 1e-4
    pub(super) fn found(
        x: &str,
        formula: &str,
        value: f64,
        bounds: (Option<f64>, Option<f64>),
    ) -> Result<crate::cli::commands::results::GoalSeekResult, String> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m.yaml");
        std::fs::write(&path, model(x, formula)).unwrap();
        crate::cli::commands::analysis::goal_seek_core(&path, "y", value, "x", bounds, 1e-4, false)
            .map_err(|e| e.to_string())
    }

    /// E-SEEK-INPUT-ALREADY-AT-TARGET: y = x - 5 is 0 at its input 5 (hand),
    /// so the answer is the input itself, as Excel's Goal Seek returns at once,
    /// and not 5.0000283 after 19 steps from the ends 0.05 and 500
    #[test]
    fn an_input_already_at_the_target_is_the_answer() {
        let at = found("5", "=x - 5", 0.0, (None, None)).unwrap();
        assert_eq!(
            (at.solution.to_bits(), at.iterations, at.converged),
            (5.0f64.to_bits(), 0, true)
        );
        // Within bounds the same; outside them the input is not looked at:
        // x - 5 is 0 at 5, which --min 6 leaves out (hand)
        // A target other than 0: y = x is 5 at its input 5 (hand)
        let five = found("5", "=x", 5.0, (None, None)).unwrap();
        assert_eq!(
            (five.solution.to_bits(), five.iterations),
            (5.0f64.to_bits(), 0)
        );
        let within = found("5", "=x - 5", 0.0, (Some(0.0), Some(10.0))).unwrap();
        assert_eq!(
            (within.solution.to_bits(), within.iterations),
            (5.0f64.to_bits(), 0)
        );
        let outside = found("5", "=x - 5", 0.0, (Some(6.0), Some(10.0))).unwrap_err();
        assert!(
            outside.starts_with("Validation error: No solution found."),
            "{outside}"
        );
    }

    /// E-SEEK-INPUT-ALREADY-AT-TARGET: --min 5 --max 5 on a root at 5 (x - 5
    /// is 0 there, hand) is the answer; equal bounds that are not a root are
    /// still refused (x - 5 is 1 at 6)
    #[test]
    fn equal_bounds_on_a_root_are_the_answer() {
        for input in ["5", "100"] {
            let at = found(input, "=x - 5", 0.0, (Some(5.0), Some(5.0))).unwrap();
            assert_eq!(
                (at.solution.to_bits(), at.iterations, at.converged),
                (5.0f64.to_bits(), 0, true)
            );
        }
        assert_eq!(
            found("5", "=x - 5", 0.0, (Some(6.0), Some(6.0))).err(),
            Some("Validation error: No solution found. --min and --max are both 6, where 'y' is 1, not the target value 0.".to_string())
        );
        assert_eq!(
            found("5", "=SQRT(x - 7)", 0.0, (Some(6.0), Some(6.0))).err(),
            Some("Validation error: No solution found. --min and --max are both 6, where 'y' cannot be calculated: Formula evaluation error: y: SQRT of negative number (formula: =SQRT(x - 7)).".to_string())
        );
        assert_eq!(
            found("5", "=x - 5", 0.0, (Some(7.0), Some(6.0))).err(),
            Some(
                "Validation error: The lowest value to try (7) must be below the highest (6)"
                    .to_string()
            )
        );
    }

    /// End to end, the commands run in-process on the items' cases: 1 / (x -
    /// 5) = 2 at 5.5 past the pole, SQRT(x) - 1 = 0 at 1 with --min -100,
    /// and x - 5 already 0 at its input 5, in 0 iterations (hand)
    #[test]
    fn the_commands_find_a_root_past_a_pole_or_a_bad_bound_and_at_the_input() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str, x: &str, formula: &str| {
            let path = dir.path().join(name);
            std::fs::write(&path, model(x, formula)).unwrap();
            path.to_str().unwrap().to_string()
        };
        let pole = file("pole.yaml", "3", "=1 / (x - 5)");
        let ran = crate::cli::forge(&[
            "goal-seek",
            &pole,
            "--target",
            "y",
            "--value",
            "2",
            "--vary",
            "x",
        ]);
        assert!(
            ran.success() && ran.both().contains("x = 5.50"),
            "{}",
            ran.both()
        );
        let root = file("root.yaml", "10", "=SQRT(x) - 1");
        let ran = crate::cli::forge(&[
            "break-even",
            &root,
            "--output",
            "y",
            "--vary",
            "x",
            "--min",
            "-100",
            "--max",
            "100",
        ]);
        assert!(
            ran.success() && ran.both().contains("x = 1.00"),
            "{}",
            ran.both()
        );
        let at = file("at.yaml", "5", "=x - 5");
        let ran = crate::cli::forge(&["break-even", &at, "--output", "y", "--vary", "x"]);
        assert!(
            ran.success()
                && ran.both().contains("Solution found in 0 iterations")
                && ran.both().contains("x = 5.00 →"),
            "{}",
            ran.both()
        );
    }

    /// The code review's case: (x - 50) / (x - 5) does not calculate from 4
    /// to 6, and the first ends 0.03 and 300 straddle 5 only through the
    /// pole there, where the bisection ends in the failing region. That pair
    /// is set aside and the search goes on: (x - 50) / (x - 5) = 5 at x =
    /// -6.25 (hand: x - 50 = 5 x - 25); the slope there is 45 / (x - 5)^2 =
    /// 0.356, so within 1e-4 of 5 is within 2.8e-4 of -6.25
    #[test]
    fn a_crossing_inside_a_failing_region_does_not_stop_the_search() {
        let at = found(
            "3",
            "=IF(ABS(x - 5) < 1, SQRT(-1), (x - 50) / (x - 5))",
            5.0,
            (None, None),
        )
        .unwrap();
        assert!(
            at.converged && (at.solution + 6.25).abs() <= 2.81e-4,
            "{}",
            at.solution
        );
    }

    /// 10 + SIGN(x - 50) MIN(15, 1 / |x - 50|) is never 10 (hand: the second
    /// term is 0 nowhere, and at 50 it does not calculate), and it jumps from
    /// -5 to 25 at 50, further from 10 than either end (9.98 and 10.02): a
    /// pole for a target other than 0, not an answer there
    #[test]
    fn a_jump_further_from_a_target_than_the_ends_is_a_pole() {
        let said = found(
            "20",
            "=10 + SIGN(x - 50) * MIN(15, 1 / ABS(x - 50))",
            10.0,
            (Some(0.0), Some(100.0)),
        )
        .unwrap_err();
        assert!(
            said.starts_with("Validation error: No solution found."),
            "{said}"
        );
        assert!(said.contains("near 50"), "{said}");
    }

    /// Between 3 and the float two above it, only the one float in the
    /// middle is left: where it fails, a quarter of the way rounds to 3 and
    /// three quarters to the top end, which are the ends, not points
    /// between them; on a wide range, a quarter of the way is taken
    #[test]
    fn between_takes_only_a_point_strictly_inside_the_ends() {
        let middle = 3.0f64.next_up();
        let narrow = super::between(&fails_at(middle), 3.0, middle.next_up());
        assert_eq!(narrow.map_err(|(x, _)| x.to_bits()), Err(middle.to_bits()));
        let wide = super::between(&fails_at(3.0), 1.0, 5.0);
        assert_eq!(wide.ok().map(|p| p.0.to_bits()), Some(2.0f64.to_bits()));
    }

    /// x, not calculated at `bad` alone
    fn fails_at(bad: f64) -> impl Fn(f64) -> crate::error::ForgeResult<f64> {
        move |x: f64| {
            if x.to_bits() == bad.to_bits() {
                Err(crate::error::ForgeError::Eval("bad".into()))
            } else {
                Ok(x)
            }
        }
    }

    /// The ends of a bisection that ended at a pole, as bits
    fn pole_of(ended: &super::Ended) -> Option<(u64, u64)> {
        match ended {
            super::Ended::Pole(a, b) => Some((a.0.to_bits(), b.0.to_bits())),
            _ => None,
        }
    }

    /// 1 / (x - 3), not calculated at 3 itself, in exact floats: bisected
    /// on 0 from 1 (-0.5) to 5 (0.5), it closes in on 3 until 3 is the
    /// only float between the ends, and that is a pole, not a value where it
    /// cannot be calculated
    #[test]
    fn a_pole_at_one_float_ends_the_bisection_as_a_pole() {
        let reciprocal = |x: f64| {
            if x.to_bits() == 3.0f64.to_bits() {
                Err(crate::error::ForgeError::Eval("Division by zero".into()))
            } else {
                Ok(1.0 / (x - 3.0))
            }
        };
        let ended = super::bisect(&reciprocal, ((1.0, -0.5), (5.0, 0.5)), 0.0, 0.0);
        assert_eq!(
            pole_of(&ended),
            Some((3.0f64.next_down().to_bits(), 3.0f64.next_up().to_bits()))
        );
        // x - 3 crosses 0 at 3 (hand): a root, not a pole
        let line = super::bisect(&|x| Ok(x - 3.0), ((1.0, -2.0), (5.0, 2.0)), 0.0, 0.0);
        assert_eq!(pole_of(&line), None);
    }

    /// A date input is refused before any value is tried (ADR-060)
    #[test]
    fn a_date_input_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m.yaml");
        std::fs::write(
            &path,
            "_forge_version: \"5.0.0\"\nx: {value: 2024-01-15}\ny: {value: 0, formula: \"=x + 1\"}\n",
        )
        .unwrap();
        let said = crate::cli::commands::analysis::goal_seek_core(
            &path,
            "y",
            0.0,
            "x",
            (None, None),
            1e-4,
            false,
        )
        .unwrap_err()
        .to_string();
        assert!(said.contains("date"), "{said}");
    }
}
