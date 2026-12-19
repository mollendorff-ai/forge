# Forge simulation speed research

2026-12-18. Written by Claude (Opus 5.5); Louis, the maintainer, agreed with it. Moved into the repository on 2026-12-19 by Claude Opus 5.5 (architecture lane), from the Claude Doc of the same title, trimmed and with its findings and sources kept. It informs roadmap A-MC-VARIANCE-REDUCTION-ADR and the engine lane's E-MONTE-CARLO-SPEED; it decides nothing ([README](README.md)).

## The short answer

The engine lane's planned step, each formula calculated once over all the draws, is the right one and the only technique with order-of-magnitude evidence behind it. The commercial tools that claim "up to 100 times faster" (Crystal Ball Extreme Speed, Frontline's PSI) get it exactly this way. Nothing newer online beats it for a tool with Forge's rules.

Three picks, in order:

1. **Calculate each formula once over the draws**, in chunks of a few thousand draws inside each thread's run, with the present per-draw path kept as the fallback for formulas that cannot be done that way. After the thread work (ADR-097) Forge is still about 12 to 48 times slower than the NumPy script on 4 cores (calculated from the roadmap's own timings), and this step is where that gap closes.
2. **Calculate the part of the model that no random input reaches only once, and give the other analyses the shared plan `simulate` already has.** Tornado, sensitivity, goal seek and break-even still parse and order the whole model again at every step. Neither was on the lanes' lists.
3. **Print how precise each figure is, then offer an opt-in "stop when precise enough".** The cheapest draw is the one not run. Crystal Ball and @RISK both have this; Forge prints no standard error for its simulation figures today.

The sampling ideas (Sobol, antithetic and the rest) save little for Forge. Its headline figures are percentiles and threshold chances, which is where those methods gain least.

Pick 1 holds wherever the time goes, because it removes both the cell evaluation and the per-draw overhead. Picks 2 and 3 depend on the engine lane's timings: pick 2 on how much of a real model is not random, pick 3 on how many draws people really ask for.

## Where the time goes today

Read on main `ed1d423a` (before draft PR #921). Timings are the engine lane's, from E-MONTE-CARLO-SPEED and ADR-097; no benchmark was run for this note.

- **Every input is sampled before the first draw**, one vector per input, by one generator in name order (`MonteCarloEngine::sample_inputs`). So a columnar calculation changes nothing in the order of the random numbers, and the thread count cannot change a draw. This removes the main risk the literature warns about.
- **Each draw clones the model and calculates all of it** (`evaluate_iteration`: `model.clone()`, then `calculate_all`). Plain `simulate` calculates every formula, random or not, so that a failure anywhere is reported.
- **One plan is shared** across draws (`CalcPlan`: parsed formulas, order, name resolution). Values are never cached.
- **The latest profile** (bagel, 500 draws, step 3): cell evaluation 32%, laying and restoring column names 17%, the clone 9%, the rest spread over context set-up, the included model and the drivers' ranks. Step 4 removed most of the 17%.
- **Distance to NumPy, calculated from those timings.** At 100,000 draws the NumPy script takes about 0.03 s (monte-carlo), 0.05 s (bagel) and 0.95 s (1,000 rows). With #921 on 4 cores Forge takes 0.48 s, 2.22 s and 11.2 s: about 17, 48 and 12 times slower.

Only a third of a draw is the arithmetic. The rest is work repeated per draw that a columnar calculation does once per formula, so the planned step addresses nearly the whole profile, not the 32%.

## Ranked techniques

Ranked by expected gain for Forge against what each costs under its rules: byte-identical figures per seed, outside oracles, the wasm build, sound math first. "General knowledge" marks a claim with no page opened for it.

1. **Columnar calculation over the draws (the planned step).** Each formula is interpreted once and its operators loop over an array of draws.
   - Gain: an order of magnitude or more. The [MonetDB/X100 paper](https://cs.brown.edu/courses/cs227/archives/2008/Papers/ColumnStores/MonetDB.pdf) found the real work was about 10% of a per-row interpreter's time and reports up to two orders of magnitude. [Frontline](https://www.solver.com/node/280) and [Oracle](https://docs.oracle.com/cd/E36352_01/epm.1112/cb_user/apbs05.html) claim "up to 100 times" for the same design, with no benchmark method given.
   - Cost: none on the figures if each draw keeps its own order of operations and each element goes through the same scalar function as today. IF must mask, so an untaken branch raises no error. The first failing draw must still be the error (ADR-097, rule 5). No crate; works in wasm.
   - Design notes: chunks of about 1,000 to 4,000 draws stay in cache and fit inside each thread's run ([X100](https://cs.brown.edu/courses/cs227/archives/2008/Papers/ColumnStores/MonetDB.pdf), [Kersten et al.](https://ir.cwi.nl/pub/28470/28470.pdf)); a cell that is not random is one value, not a column ([DuckDB](https://duckdb.org/docs/2.0/internals/vector.html)); Crystal Ball keeps a per-draw path for what it cannot vectorise ([Oracle](https://docs.oracle.com/cd/E36352_01/epm.1112/cb_user/extreme_speed_issues.htm)).
   - Difficulty: hard. PREV groups, LET and LAMBDA, OFFSET and text results are where it will bite.
2. **Calculate the non-random part once (dependency pruning).** Mark every cell a random input can reach; calculate everything else one time before the draws.
   - Gain: the share of the model that is not random; no source gives a Monte Carlo figure. Excel recalculates only cells downstream of changed inputs ([Microsoft](https://learn.microsoft.com/en-us/office/client-developer/excel/excel-recalculation)); @RISK traces precedents the same way ([Lumivero](https://help-risk.lumivero.com/v8/en/@RISK/Analysis/Smart-Sensitivity-Analysis.htm)).
   - Cost: none on the figures or on error reporting, since the constant part is still calculated, once. References decided at run time (OFFSET, INDIRECT style) must count as random.
   - Difficulty: medium. The plan already holds each cell's dependencies. It falls out of pick 1, but can land sooner alone.
3. **A shared plan for the other analyses.** Tornado, sensitivity, goal seek, break-even and the insights sweeps reuse one `CalcPlan` across their steps, as `simulate` does.
   - Gain: not measured. Forge's own architecture page says each of their steps "parses and orders the model afresh".
   - Cost: none; `with_plan` is documented to give the same answers as `new`. Difficulty: easy to medium.
4. **Say how precise each figure is, then stop when precise enough (opt-in).** Print a standard error or interval per figure; later, an optional target precision that ends the run early.
   - Gain: every draw not run. Error falls with the square root of the draws, so 100,000 draws buy about 3 times the precision of 10,000 for 10 times the time (general knowledge). Crystal Ball's [precision control](https://docs.oracle.com/cd/E36352_01/epm.1112/cb_user/apes02s01.html) and @RISK's [convergence settings](https://help-risk.lumivero.com/v8/en/@RISK/2-Simulation/1-Settings/Convergence-Settings.htm) do this.
   - Cost: printing precision moves no existing figure. Stopping early does: a Latin hypercube needs its size fixed in advance, so the run becomes independent blocks, and block figures differ from today's. Stopping rules also tend to stop too soon and overstate confidence ([a 2025 review](https://arxiv.org/pdf/2510.22688)). So opt-in, behind an ADR, with the interval taken across blocks, which R can check.
   - Difficulty: easy for the printing, medium for the stopping.
5. **A result cache keyed by content.** Keep a run's results under a hash of the model, its includes, the seed, the draws, the sampling and Forge's version.
   - Gain: repeat runs become instant; first runs gain nothing. Analytica caches every result it computes ([docs](https://docs.analytica.com/index.php/Probabilistic_calculation)); the keying is build-cache practice ([Bazel](https://bazel.build/versions/8.4.2/remote/caching.md)).
   - Cost: none on the figures. Worth it only if Studio, agents over MCP or `--seek` re-ask the same question often. Difficulty: easy to medium.
6. **Scrambled Sobol as an opt-in sampling.** Points that fill the space more evenly than random or Latin hypercube ones.
   - Gain: real for means of smooth models with few inputs; "usually very small" for percentiles ([Nakayama et al.](https://informs-sim.org/wsc20papers/025.pdf)) and weak for IF and threshold logic ([Owen 2026](https://arxiv.org/pdf/2608.17143)). Latin hypercube already removes the additive part of the variance.
   - Cost: no Rust crate fits ([sobol_burley](https://docs.rs/sobol_burley) stops at 65,536 points in f32; the others do not scramble), so it is code of our own from the Joe-Kuo numbers. Draws must be a power of two: 100,000 "could be much worse" than 131,072 ([Owen](https://arxiv.org/abs/2008.08051)). Scrambled points differ between implementations, so only unscrambled points can be checked bit for bit against R or SciPy.
   - Difficulty: medium to hard.
7. **Names as slots, formulas as closures or bytecode.** Resolve every name to an array position in the plan, and turn each syntax tree into a cheaper form once.
   - Gain: 1.5 to 5 times on per-value loops in Rust write-ups ([Mitchell](https://neilmitchell.blogspot.com/2020/04/writing-fast-interpreter.html?m=1), [van Kooten](https://www.dannyvankooten.com/blog/2022-12-rewriting-interpreter-rust/)); well under 2 times once the calculation is columnar ([Kersten et al.](https://ir.cwi.nl/pub/28470/28470.pdf)).
   - Cost: none on the figures; pure Rust, works in wasm. A JIT is out: Cranelift does not run inside wasm ([Wasmtime](https://docs.wasmtime.dev/stability-platform-support.html)). Only if a profile after pick 1 still shows dispatch or lookups.
8. **SIMD.** About 1.1 to 1.4 times on whole workloads ([Kersten et al.](https://ir.cwi.nl/pub/28470/28470.pdf)), 2 lanes at most in wasm. Vector versions of exp, ln and pow are not bit-identical to scalar ones (up to 4 ulp in [glibc](https://snapshots.sourceware.org/glibc/trunk/2024-06-17_14-18_1718633881/manual/html_node/Errors-in-Math-Functions.html)), so arithmetic only. After pick 1, if at all.
9. **Counter-based random generators.** Not needed: ADR-097's rule 1 already makes the figures independent of the threads, and sampling is not in the profile. Worth a look only if draws are ever streamed instead of held in memory ([Salmon et al.](https://users.cs.utah.edu/~hari/teaching/bigdata/random123sc11.pdf)).
10. **Not worth doing.** Antithetic variates on top of Latin hypercube; importance sampling, control variates and conditional Monte Carlo (each needs knowledge of the model); multilevel Monte Carlo (a spreadsheet has no coarse-to-fine hierarchy); GPUs (fused multiply-add and reordered sums change the bits, per [NVIDIA](https://docs.nvidia.com/cuda/floating-point/)); starting a root finder from the previous draw's answer (couples the draws).

## The other analyses

Monte Carlo is the one that costs real time; the others are small unless the model is large. From reading the code, not from timings:

| Analysis | How it runs today | What would speed it up |
| --- | --- | --- |
| `simulate --seek` | Up to about 20 full simulations in a bisection, the same draws each time, one shared plan | Everything that speeds one simulation; a result cache helps repeats |
| A `decision:` on the draws | Every option at every draw, from the same input samples, on one thread (ADR-097) | The columnar step and the threads, applied to `decision::on_draws` |
| Tornado | Two calculations per input; each clones the model twice and builds a new calculator | A shared plan; calculate only what the output reads, as it already does |
| Sensitivity, goal seek, break-even, insights sweeps | A new calculator at every step, so the model is parsed and ordered again each time | A shared plan |
| Bootstrap | Resamples one after another; a full sort per resample for a median or a percentile | Selection instead of a full sort gives the same order statistics; small gain |
| Real options | A binomial lattice, work growing with the square of the steps | Nothing worth doing at these sizes |
| Decision tree | Works on the numbers in its own section | Nothing |
| Bayesian network | One elimination per node; 43 s at 2,000 nodes | Already filed as E-BAYESIAN-COST |

**Common random numbers are already in place.** `--seek` reuses the same draws for every simulation it compares, and a `decision:` evaluates every option on the same draws. Tornado and sensitivity move inputs to fixed values and use no random numbers, so the technique does not apply to them.

## What comparable tools do

Every fast tool calculates over arrays of draws; the ones that recalculate a spreadsheet draw by draw are the slow ones.

| Tool | How it gets its speed | Limit it documents |
| --- | --- | --- |
| [Crystal Ball Extreme Speed](https://docs.oracle.com/cd/E36352_01/epm.1112/cb_user/apbs05.html) | Converts the model and processes batches of formula results together (Frontline's PSI); "up to 100 times faster than Normal speed" | Falls back to draw by draw for text results, user functions and some Excel functions; results "may" differ slightly from Excel at extreme values |
| [Frontline PSI](https://www.solver.com/node/280) | "Processes the encoded formula once, fetches 1,000 data values at once" | No benchmark method published |
| [@RISK](https://help-risk.lumivero.com/v8/en/@RISK/2-Simulation/1-Settings/Multiple-CPU-Simulations.htm) | One copy of Excel per core; convergence monitoring; precedent tracing for sensitivity | Multi-CPU is off by default in version 8 because start-up can cost more than it saves |
| [Analytica](https://docs.analytica.com/index.php/Probabilistic_calculation) | Every uncertain value is an array indexed by Run; the model is calculated once over it; every result cached | Memory: the documented escape is to [loop over the model in batches](https://docs.analytica.com/index.php/Looping_over_a_model) |
| [Causal](https://sirupsen.com/causal) | Went from maps of cells to flat arrays of numbers: 30 million cells from almost 6 s to about 20 ms | "Memory bandwidth is precious, and you can't just parallelize your way out of it" |
| [Guesstimate](https://guesstimate-docs.vercel.app/docs/theory/monte_carlo_simulations) | A fixed 5,000 samples per expression | Precision is whatever 5,000 gives |
| [Squiggle](https://www.lesswrong.com/posts/i5BWqSzuLbpTSoTc4/squiggle-an-overview) | A closed form where one exists, and samples (1,000 by default) only where it must | "Much slower than serious probabilistic programming languages on sizeable models" |
| NumPy scripts | One array operation per formula; the benchmark Forge already measures against | The model is hand-written code, with no error per cell |
| [SIPmath](https://www.informs-sim.org/wsc15papers/467.pdf) | Stores the sampled inputs as arrays and runs all trials in one pass | Fixed trial count |

Squiggle's closed forms are the one idea here the ranked list leaves out: they fit a tool whose values are distributions, not a spreadsheet of formulas.

## The lanes' claims, checked

| Claim | Verdict | What the sources add |
| --- | --- | --- |
| Draws on every core: bagel 6.60 s to 2.22 s on 4 cores | Matches ADR-097 on main (6.596 s and 2.223 s); not re-run | Threads multiply with the columnar step if each thread's run is calculated in chunks |
| About 36% of the time is evaluating cells | The roadmap on main says 32% (step 3); a later profile may say 36% | The rest is per-draw overhead that the columnar step also removes |
| Antithetic variates clash with Latin hypercube and can hurt percentiles | Right to reject; the reason needs tightening | No source calls them incompatible. Antithetics cancel the odd part of a model and double the even part ([Owen](https://artowen.su.domains/mc/Ch-var-basic.pdf)); Latin hypercube has already removed the additive part, and what is left (price times volume) is largely even. For a 5% or 95% tail the best possible gain is about 5% (a derivation of this note's, not a quoted result). "Nearly useless for tails, sometimes worse" is the accurate wording |
| Scrambled Sobol is worth an opt-in sampling value | Agreed, with a smaller prize than it sounds | Small gain on percentiles and thresholds; no crate fits; power-of-two draws; scrambled points cannot be matched bit for bit against R (technique 6) |
| SIMD only after the vectorised step | Agreed | And never through vector exp, ln or pow |
| GPUs parked | Agreed | They cannot give the same bits as the CPU |

## What the lanes had not filed (2026-12-18)

- **The non-random part once** (technique 2) and **a shared plan for the other analyses** (technique 3): no roadmap item on main for either.
- **Precision printed per figure** (technique 4). `simulate` prints no standard error today except inside a `decision:`.
- **Chunks inside each thread's run, and a per-draw fallback**, as design rules for the columnar step.
- **If runs ever become blocks**, percentiles come from the pooled draws; averaging each block's percentile "does not converge to the true quantile" (Kaplan et al., abstract only).
- **A comment in `src/monte_carlo/sampler.rs` says Latin hypercube converges "5x faster".** No source supports a general figure: it removes the additive part of the variance only ([Owen](https://artowen.su.domains/mc/Ch-var-adv.pdf)), and one 2026 guide measured no gain on a model that was 98% interactions ([arXiv 2611.04045](https://arxiv.org/pdf/2611.04045)).
- **One check for the audit lane.** Rust documents that exp, ln and powf may differ by platform and Rust version ([f64 docs](https://doc.rust-lang.org/std/primitive.f64.html)). ADR-097 says a seed gives the same figures "on any machine"; STABILITY.md promises only the same version. A native-against-browser run of one model with EXP, LN and a power would show which holds.

## How far to trust this

- **Read in the repository** (main `ed1d423a`): how inputs are sampled, how a draw is calculated, the shared plan, how tornado, sensitivity, goal seek, bootstrap, real options and `--seek` loop, ADR-097, E-MONTE-CARLO-SPEED, STABILITY.md, the crates. Draft PR #921 and PR #925 were not on main and were not read.
- **Read on the web**: about 110 pages opened by two research helpers; every link in this note was opened. Pages were read through a text extract, long PDFs only to their first 100,000 characters, so a quoted sentence is as the extract gave it.
- **Vendor claims, not measurements**: the "up to 100 times" of Crystal Ball and Frontline. Neither page gives a method.
- **Read only as an abstract or a summary**: the AST-against-bytecode paper (Larose et al. 2023, through a co-author's post), Weld, Avramidis and Wilson 1998, Kaplan et al. 2019, Glynn and Whitt 1992, Stein 1987 (through Owen).
- **Reasoning with no source**: that antithetic variates can double the remaining variance under Latin hypercube and gain at most about 5% on a 5% tail; that a result cache suits Forge; the distance to NumPy, calculated from the roadmap's timings; every statement about what a technique costs under Forge's rules.
- **Not measured by anyone yet**: the gain of techniques 2, 3 and 5 on Forge's own models. The engine lane's timings decide those.
- **Could not open**: the glibc libmvec wiki, the US patent on Monte Carlo on GPUs, the third-party benchmark of Crystal Ball, ModelRisk, @RISK and Risk Solver (its figures sit in a download), Squiggle's own documentation, any technical page on ModelRisk, and the formulas Crystal Ball and @RISK use for the interval of a standard deviation or a percentile.
