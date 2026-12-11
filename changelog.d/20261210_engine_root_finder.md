### Fixed

- **`forge goal-seek` and `forge break-even` (and their MCP tools) take a root that lies on `--min`.** With profit = 5,000 - fixed, `--vary a.fixed --min 5000 --max 6000` answered 6,000 with exit 0; it is 5,000 (hand; R's `uniroot` gives 5000). An end already at the target is the answer, in the commands, the tools and `forge insights`.
  <!-- test: a_root_on_the_lower_bound_is_the_answer -->
- **Without bounds the search uses the input's own value, and says what it tried.** A price of 10 between the roots of -50 p^2 + 1300 p - 7500 was refused as "does not cross"; the lower root, 8.64110105645933, is found, with or without `--min 0 --max 30`. When every point tried is on one side of the target the message says so and what to give, and it names a division by a result that passes zero only when the output does grow without bound.
  <!-- test: a_quadratic_is_bracketed_from_the_input_and_the_lower_root_is_found -->
  <!-- test: a_line_that_stays_below_the_target_is_not_called_a_division -->
- **`forge goal-seek` finds an answer below 0 for a positive input.** 4,000 - fixed is 5,000 at -1,000 (hand); the search stopped at 0.
  <!-- test: an_answer_below_zero_is_found_for_a_positive_input -->
- **A negative number after `--value`, `--min`, `--max`, `--range` and `--range2` is accepted** by goal-seek, break-even and sensitivity; the parser cut `-500` to `-5`.
  <!-- test: a_negative_number_follows_value_min_and_range -->
  <!-- test: the_seek_tools_find_roots_on_a_bound_between_roots_and_below_zero -->
