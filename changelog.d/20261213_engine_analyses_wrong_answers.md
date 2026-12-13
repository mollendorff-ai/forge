### Fixed

- **`forge simulate`'s Std Dev (and the same figure in `-o`, the workbook's
  Summary sheet and `forge_simulate`) is the sample standard deviation,
  n - 1, as Excel's STDEV.S and R's `sd()` give it.** It divided by n: two
  draws 2162.3353543389 and 5131.1820183991 gave 1484.42, and STDEV.S gives
  2099.29 (the gap over the square root of 2). One draw has no standard
  deviation and prints as not a number, where it printed 0.
  <!-- test: the_std_dev_of_two_draws_is_their_gap_over_root_two -->
- **`forge break-even`, `forge goal-seek` and their MCP tools no longer say
  "Solution found" for an output that jumps over the target.** A machine of
  1,000 for each 300 units makes the profit +200 at 300 units and -800 just
  above it: the command printed a break-even of 300 and exited 0. It now says
  the output jumps from 200.00 to -800.00 near 300, and exits 1; the tools
  answer `converged: false` with the input and output on each side
  (`sides`). <!-- test: an_if_that_steps_over_zero_has_no_break_even -->
- **`forge decision-tree` refuses a probability outside 0 to 1, and a branch
  with both `value:` and `next:`, and names an unnamed node by its id.**
  Probabilities of -0.4 and 1.4 sum to 1 and were rolled back to 140; a
  branch with a value and a next dropped its subtree; an unnamed node was
  printed as nothing.
  <!-- test: a_probability_outside_0_to_1_and_a_branch_with_value_and_next_are_refused -->
- **`forge sensitivity` and `forge tornado` refuse one input named twice,
  and `--vary2` without `--range2` (or the other way round).** `--vary x
  --vary2 inp.x` printed a grid whose rows were equal, and a tornado of `x`
  and `inp.x` drew two bars for one input.
  <!-- test: one_input_under_two_names_is_refused_naming_both -->
