//! The draws of a simulation calculated on as many threads as the machine
//! runs at once (roadmap E-MONTE-CARLO-SPEED, step 5).
//!
//! Every input is sampled before the first draw is calculated, and a draw
//! reads nothing of another, so the draws are shared out in runs of
//! neighbours, one run to a thread, and their outputs put back in the order
//! of the draws: the same samples, the same outputs, whatever the threads.
//! Each thread makes its own evaluator, which holds what it caches of the
//! model's formulas to itself.

use super::engine::Evaluator;
use std::collections::HashMap;
use std::num::NonZero;
use std::ops::Range;

/// Makes, on the thread it is called on, an evaluator for a run of draws.
pub type MakeEvaluator<'a> = dyn Fn() -> Box<Evaluator<'a>> + Sync + 'a;

/// The fewest draws given to a thread: fewer are calculated in less time
/// than a thread and its evaluator take to make.
const LEAST_PER_THREAD: usize = 64;

/// The threads to share draws among: as many as this machine runs at once,
/// and one where that cannot be told (a browser, wasm32-unknown-unknown,
/// which starts no thread).
#[must_use]
pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, NonZero::get)
}

/// The draws that have no answer: how many, and what the first of them says.
struct NoAnswer {
    count: usize,
    first: String,
}

/// What a run of draws gave: its outputs, and its draws with no answer. An
/// error is a draw that gave no value for an output, which ends the run.
type Run = Result<(HashMap<String, Vec<f64>>, Option<NoAnswer>), String>;

/// The draws in `draws`, calculated with `evaluator`: a draw that fails is
/// counted and the next one calculated.
fn calculate_run(
    input_samples: &HashMap<String, Vec<f64>>,
    outputs: &[String],
    draws: Range<usize>,
    evaluator: &mut Evaluator<'_>,
) -> Run {
    let mut samples: HashMap<String, Vec<f64>> = outputs
        .iter()
        .map(|v| (v.clone(), Vec::with_capacity(draws.len())))
        .collect();
    let mut no_answer: Option<NoAnswer> = None;
    // One map of the inputs for every draw, its values set in place: no new
    // names and no new map in each draw
    let mut inputs: HashMap<String, f64> =
        input_samples.keys().map(|var| (var.clone(), 0.0)).collect();
    for i in draws {
        for (var, value) in &mut inputs {
            *value = input_samples[var]
                .get(i)
                .copied()
                .expect("each input has a sample for each iteration");
        }
        let calculated = match evaluator(&inputs) {
            Ok(calculated) => calculated,
            Err(e) => {
                no_answer
                    .get_or_insert_with(|| NoAnswer {
                        count: 0,
                        first: format!("Iteration {}: {e}", i + 1),
                    })
                    .count += 1;
                continue;
            },
        };
        for var in outputs {
            let value = calculated
                .get(var)
                .copied()
                .ok_or_else(|| format!("Iteration {}: no value for output '{var}'", i + 1))?;
            samples
                .get_mut(var)
                .expect("each output has its samples")
                .push(value);
        }
    }
    Ok((samples, no_answer))
}

/// The runs of `n` draws put together, in the order of the draws.
fn together(
    outputs: &[String],
    n: usize,
    runs: Vec<Run>,
) -> Result<HashMap<String, Vec<f64>>, String> {
    let mut samples: HashMap<String, Vec<f64>> = outputs
        .iter()
        .map(|v| (v.clone(), Vec::with_capacity(n)))
        .collect();
    let mut no_answer: Option<NoAnswer> = None;
    // Each run in the order of the draws, so the first error is the first
    // failing draw's
    for run in runs {
        let (run_samples, failed) = run?;
        for (var, values) in run_samples {
            samples
                .get_mut(&var)
                .expect("each output has its samples")
                .extend(values);
        }
        if let Some(failed) = failed {
            match &mut no_answer {
                Some(earlier) => earlier.count += failed.count,
                None => no_answer = Some(failed),
            }
        }
    }
    no_answer.map_or(Ok(samples), |failed| Err(stops(&failed, n)))
}

/// The message of a run that `failed` draws of `n` stop. Where some draws
/// have an answer and it is a formula that fails, it says how to count the
/// others; where none has, the model is at fault, and `IFERROR` would hide it.
fn stops(NoAnswer { count, first }: &NoAnswer, n: usize) -> String {
    if *count == n {
        return format!(
            "Every draw ({n} of {n}) has no answer, so the run stops. The first is {first}"
        );
    }
    let have = if *count == 1 { "has" } else { "have" };
    let message =
        format!("{count} of {n} draws {have} no answer, so the run stops. The first is {first}");
    // A formula that gives text at a draw does not fail: IFERROR would give
    // the same text
    if first.contains("result is not a number") {
        return message;
    }
    format!(
        "{message}. To count such draws, wrap the formula that fails in IFERROR with the value \
         they stand for: =IFERROR(IRR(...), -1) counts a rate that does not exist as a total loss"
    )
}

/// The outputs of the draws in `draws`, each output's in the order of the
/// draws, with `evaluator`.
///
/// # Errors
///
/// How many draws fail and the first one's error, or that a draw gave no
/// value for an output, the draw counted from 1.
pub(super) fn evaluate_run(
    input_samples: &HashMap<String, Vec<f64>>,
    outputs: &[String],
    draws: Range<usize>,
    evaluator: &mut Evaluator<'_>,
) -> Result<HashMap<String, Vec<f64>>, String> {
    let n = draws.len();
    let run = calculate_run(input_samples, outputs, draws, evaluator);
    together(outputs, n, vec![run])
}

/// The outputs of the first `n` draws, shared among at most `threads`
/// threads: the first run calculated by `evaluator` on this thread, each
/// other by an evaluator `make` gives on its own thread.
///
/// # Errors
///
/// As [`evaluate_run`]: the count over every thread's draws, and the first
/// failing draw in the order of the draws, as one thread would have met it.
///
/// # Panics
///
/// Panics if an evaluator panics on a thread of its own.
pub(super) fn evaluate_shared(
    input_samples: &HashMap<String, Vec<f64>>,
    outputs: &[String],
    n: usize,
    (evaluator, make): (&mut Evaluator<'_>, &MakeEvaluator<'_>),
    threads: usize,
) -> Result<HashMap<String, Vec<f64>>, String> {
    let threads = threads.min(n / LEAST_PER_THREAD).max(1);
    if threads == 1 {
        return evaluate_run(input_samples, outputs, 0..n, evaluator);
    }
    let run = |t: usize| n * t / threads..n * (t + 1) / threads;
    let runs = std::thread::scope(|scope| {
        // Every other thread started before this one calculates its own run
        let mut others = Vec::with_capacity(threads - 1);
        for t in 1..threads {
            others.push(
                scope.spawn(move || calculate_run(input_samples, outputs, run(t), &mut *make())),
            );
        }
        let mut runs = vec![calculate_run(input_samples, outputs, run(0), evaluator)];
        runs.extend(
            others
                .into_iter()
                .map(|other| other.join().expect("an evaluator does not panic")),
        );
        runs
    });
    together(outputs, n, runs)
}

#[cfg(test)]
mod tests {
    use super::{evaluate_run, evaluate_shared, threads, MakeEvaluator, LEAST_PER_THREAD};
    use crate::monte_carlo::engine::Evaluator;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Draw `i` has `x = i`; its output `y` is `x * x + 1`, written by hand,
    /// and it fails at the draws in `failing`.
    fn square(
        failing: &[f64],
    ) -> impl FnMut(&HashMap<String, f64>) -> Result<HashMap<String, f64>, String> + '_ {
        move |inputs| {
            let x = inputs["x"];
            if failing.contains(&x) {
                return Err(format!("x is {x}"));
            }
            Ok(HashMap::from([("y".to_string(), x.mul_add(x, 1.0))]))
        }
    }

    fn draws(n: usize) -> HashMap<String, Vec<f64>> {
        let n = u32::try_from(n).expect("a test's draws are few");
        HashMap::from([("x".to_string(), (0..n).map(f64::from).collect())])
    }

    fn outputs() -> Vec<String> {
        vec!["y".to_string()]
    }

    /// The draws shared among `threads` threads, with how many evaluators
    /// were made on threads of their own
    fn shared(n: usize, threads: usize, failing: &[f64]) -> (Result<Vec<f64>, String>, usize) {
        let evaluators = AtomicUsize::new(0);
        let make = || -> Box<Evaluator<'_>> {
            evaluators.fetch_add(1, Ordering::SeqCst);
            Box::new(square(failing))
        };
        let make: &MakeEvaluator<'_> = &make;
        let result = evaluate_shared(
            &draws(n),
            &outputs(),
            n,
            (&mut square(failing), make),
            threads,
        )
        .map(|mut samples| samples.remove("y").expect("y"));
        (result, evaluators.load(Ordering::SeqCst))
    }

    #[test]
    fn each_draws_output_is_in_its_place_whatever_the_threads() {
        let n = 1_000;
        let by_hand: Vec<f64> = (0..1_000_u32).map(|i| f64::from(i * i + 1)).collect();
        for threads in 1..=7 {
            let (samples, made) = shared(n, threads, &[]);
            assert_eq!(
                samples.expect("no draw fails"),
                by_hand,
                "{threads} threads"
            );
            // Every thread but this one made its own evaluator
            assert_eq!(made, threads - 1, "{threads} threads");
        }
    }

    #[test]
    fn a_thread_is_given_no_fewer_than_its_least_draws() {
        // 3 times the least: three threads of the eight asked for
        let n = 3 * LEAST_PER_THREAD;
        let (samples, made) = shared(n, 8, &[]);
        assert_eq!(samples.expect("no draw fails").len(), n);
        assert_eq!(made, 2);
        // Fewer than twice the least: this thread alone, no evaluator made
        let (samples, made) = shared(2 * LEAST_PER_THREAD - 1, 8, &[]);
        assert_eq!(
            samples.expect("no draw fails")[126..],
            [f64::from(126 * 126 + 1)]
        );
        assert_eq!(made, 0);
        assert_eq!(shared(0, 8, &[]), (Ok(vec![]), 0));
    }

    #[test]
    fn the_error_counts_the_failing_draws_and_names_the_first() {
        // 400 draws on 4 threads: runs of 100, draws 150 and 350 fail in the
        // second and the fourth, 30 in the first
        let error = |threads, failing: &[f64]| shared(400, threads, failing).0.unwrap_err();
        for threads in [1, 4] {
            let two = error(threads, &[350.0, 150.0]);
            assert!(
                two.starts_with(
                    "2 of 400 draws have no answer, so the run stops. The first is Iteration \
                     151: x is 150. To count"
                ),
                "{two}"
            );
            let three = error(threads, &[350.0, 150.0, 30.0]);
            assert!(
                three.starts_with(
                    "3 of 400 draws have no answer, so the run stops. The first is Iteration \
                     31: x is 30. To count"
                ),
                "{three}"
            );
            let last = error(threads, &[399.0]);
            assert!(
                last.starts_with(
                    "1 of 400 draws has no answer, so the run stops. The first is Iteration \
                     400: x is 399. To count"
                ),
                "{last}"
            );
        }
    }

    #[test]
    fn an_output_a_draw_does_not_give_is_an_error_not_a_zero() {
        let outputs = vec!["y".to_string(), "z".to_string()];
        assert_eq!(
            evaluate_run(&draws(3), &outputs, 0..3, &mut square(&[])),
            Err("Iteration 1: no value for output 'z'".to_string())
        );
        // A run that starts later counts its draws from the first of all
        assert_eq!(
            evaluate_run(&draws(3), &outputs, 2..3, &mut square(&[])),
            Err("Iteration 3: no value for output 'z'".to_string())
        );
    }

    #[test]
    fn a_machine_runs_one_thread_at_least() {
        let available = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        assert_eq!(threads(), available);
        assert!(threads() >= 1);
    }

    #[test]
    fn a_sampling_that_fails_is_the_error_on_one_thread_or_several() {
        use crate::monte_carlo::config::{CorrelationConfig, MonteCarloConfig};
        use crate::monte_carlo::distributions::Distribution;
        use crate::monte_carlo::MonteCarloEngine;
        let engine = || {
            let mut engine = MonteCarloEngine::new(MonteCarloConfig {
                correlations: vec![CorrelationConfig {
                    variables: vec!["a".to_string(), "a".to_string()],
                    coefficient: 0.5,
                }],
                ..MonteCarloConfig::default()
            })
            .expect("a configuration");
            engine.add_distribution("a", Distribution::uniform(0.0, 1.0).expect("uniform"));
            engine
        };
        let refused = Some("correlation: 'a' is paired with itself".to_string());
        let evaluator = || -> Box<Evaluator<'_>> { Box::new(square(&[])) };
        let make: &MakeEvaluator<'_> = &evaluator;
        // What it makes is an evaluator, which the refused run never calls
        assert_eq!(
            make()(&HashMap::from([("x".to_string(), 2.0)])),
            Ok(HashMap::from([("y".to_string(), 5.0)]))
        );
        assert_eq!(engine().run_with_evaluator(&mut square(&[])).err(), refused);
        assert_eq!(
            engine().run_in_parallel(&mut square(&[]), make, 4).err(),
            refused
        );
    }
}
