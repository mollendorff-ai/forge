# ADR-097: Monte Carlo Draws on Several Threads

**Status:** Accepted (2026-12-18) by the architecture lane, from the engine lane's step 5 of E-MONTE-CARLO-SPEED; the maintainer may revise it. Built: draft PR #921
**Date:** 2026-12-18
**For:** roadmap A-MONTE-CARLO-THREADS. It supersedes ADR-017 (sequential execution) and ADR-016's neutral item 4 (single-threaded, v1)
**Written by:** Claude Sonnet 5.5 (architecture lane), from the item, E-MONTE-CARLO-SPEED's step 5 and its measures, and `src/monte_carlo/parallel.rs`

---

## Context

ADR-017 decided that Monte Carlo runs one draw after another on one thread. It gave two reasons: reproducibility ("bit-for-bit identical results") that thread scheduling would put at risk, and speed that was "already sufficient" (100,000 iterations in about 1 s). The maintainer answered the second on 2026-12-13: speed is a real bottleneck. `bagel_simulate.yaml` took 6.6 s at 100,000 draws, and a model of 1,000 rows 44.7 s.

The first reason is the one that stands. ADR-017 thought of parallel execution as nondeterministic by nature: floating-point accumulation order, a random generator's state across threads, the order of results. Each of the three can be settled by how the work is shared, not by giving up the threads.

## Decision

**`forge simulate` calculates its draws on as many threads as the machine runs at once, and every figure is the same whatever the threads.** Reproducibility is kept by these five rules, which `src/monte_carlo/parallel.rs` holds:

1. **Every input is sampled before the first draw is calculated**, by one generator, in name order, as before. No thread owns a generator, so no draw depends on how many threads there are or which one runs it. This answers ADR-017's rejected per-chunk seeding: nothing is seeded per chunk.
2. **A draw reads nothing of another.** Each draw takes its inputs from the samples and its own copy of the model. The compiler holds this: the model is shared as `Sync`, and each thread makes its own evaluator and calculation plan (the plan holds `Rc` and `RefCell`, so it cannot cross a thread).
3. **The draws are shared out in runs of neighbours**, one run to a thread, and a thread is given no fewer than 64 draws.
4. **Each output's values are put back in the order of the draws before any statistic is taken.** A mean, a percentile and a rank correlation read the same sequence as with one thread, so floating-point accumulation has the same order.
5. **The error is the first failing draw's**, as one thread would meet it: the runs are read in order, each stopping at its first failure.

A run of fewer than 128 draws uses one thread. So does the browser: `available_parallelism` is unknown on `wasm32-unknown-unknown`, which starts no thread, and the module stays free of them there.

**The proof is figures, not argument.** The output of 16 examples with a `monte_carlo:` section and of a model of 1,000 rows, both samplings (34 runs, then 68 with `--seek`), is byte for byte the single-threaded binary's: stdout, the `-o` JSON but for its time, and the `--draws` CSV. `what_simulate_writes_is_mains_draw_for_draw` holds an FNV-1a hash of that JSON at 2,000 draws on several threads, and `one_thread_and_several_give_the_same_figures_and_the_same_error` runs a model on 1, 2, 4 and 9 threads, one whose draws above 0.9 fail included.

**Measured** (E-MONTE-CARLO-SPEED step 5, 4 cores, `validation/bench/monte_carlo.py`, the single-threaded binary and the change in one sitting): at 100,000 draws, `monte-carlo.yaml` 1.371 s against 0.476 s (2.9 times), `bagel_simulate.yaml` 6.596 s against 2.223 s (3.0), a model of 1,000 rows 44.7 s against 11.2 s (4.0). The work in all threads together grows by about 4% (each thread parses the formulas again for its own plan): the speed is bought with a little more total work.

## Consequences

### Positive

- 100,000 draws of the examples in under a second on four cores, and `--seek`, which runs simulations in a loop, takes half the time.
- Reproducibility is the same one ADR-017 asked for: a seed gives the same figures on any machine and any number of threads, and STABILITY.md's promise is unchanged.
- No new crate: `std::thread::scope` only.

### Negative

- Two code paths, one thread and several, which ADR-017 rejected. They share `evaluate_run`, and the tests above hold that they agree.
- When a draw fails, the other threads finish their runs before the error is given (time only).
- `decision::on_draws` still calculates each option's draws on one thread, and so does the browser.
- The rules above are what keep the figures the same. A change that lets a draw read another's result, or a thread draw its own samples, breaks them, and the byte-for-byte tests are what catch it.

## Alternatives Considered

- **Stay sequential (ADR-017).** Its reproducibility holds under the rules above, and its speed premise was answered by the maintainer on 2026-12-13.
- **Rayon, with `par_chunks` and a generator seeded per chunk (ADR-017's rejected design).** A seed per chunk makes the figures depend on the chunk size and so on the machine. Forge needs no new crate when the draws are independent and already sampled.
- **An opt-in `parallel: true` flag (ADR-017's second rejection).** Two figures for one seed is what the flag would allow; with identical figures there is nothing to choose, and a flag would be two paths for users to know.
- **Each formula once over the vector of all draws** (the same item's other speed-up). It would cut the evaluation itself, which threads do not, and threads would still apply. It is a later step of E-MONTE-CARLO-SPEED.

## References

- [ADR-016](ADR-016-monte-carlo-architecture.md): Monte Carlo architecture
- [ADR-017](ADR-017-MONTE-CARLO-SEQUENTIAL.md): Monte Carlo Sequential Execution, superseded by this ADR
- [STABILITY.md](../STABILITY.md): what a seed promises
