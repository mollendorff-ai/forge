### Changed

- **One input given two values under two of its names is refused.** A scenario
  or a decision's option that sets `rate: 3` and `assumptions.rate: 4`, or a
  shared file's input through two includes, says that the two names are one
  input and asks to keep one of them. Which of the two values held could
  change from one run to the next. Given the same value, both are kept.
- **A file included under two names is one file to a scenario, as it already
  was to `forge tornado` and `forge simulate`.** With `region.yaml` included
  as `north` and as `south`, a scenario that sets `"@north.s.price"` sets the
  price of both. Two regions with values of their own are two files.

### Fixed

- **A scenario, or a decision's option, that changes a value of an included
  file changes it for every file that reads it.** With `rates.yaml` read by
  the model and by `costs.yaml`, a scenario that set `"@rates.fx.usd": 3` left
  the costs at the old rate: a profit of 70 for 60 in `forge calculate
  --scenario`, `forge scenarios`, `forge compare` and `expect:`, and a
  decision that recommended the worse option. `forge simulate --scenario`
  stopped with `Unknown function: MC.Uniform` when the shared rate was
  uncertain. `forge tornado`, `sensitivity` and `goal-seek` were right.
  <!-- test: a_scenario_sets_a_shared_files_input_for_each_file_that_reads_it -->
