### Fixed

- **`forge goal-seek` and `forge break-even` answer the input itself when
  its output is already at the target, and take `--min` equal to `--max`
  when that value is the answer.** y = x - 5 at its input 5 answered
  5.0000283 after 19 steps, and `--min 5 --max 5` was refused.
  <!-- test: an_input_already_at_the_target_is_the_answer -->
- **`forge goal-seek` and `forge break-even` find a root past a pole, and
  are not stopped by a value where the model does not calculate.**
  1 / (x - 5) = 2 from the input 3 is 5.5 (it said No solution found);
  SQRT(x) - 1 = 0 with `--min -100` is 1 (it stopped with SQRT of a
  negative number at -100); 1 / (x - 5) = 0 on 0 to 10 is No solution
  found, naming the pole near 5 (it stopped with a division by zero at the
  midpoint). A crossing where the model does not calculate is refused
  naming the value. <!-- test: a_root_past_a_pole_is_found -->
- **`forge decision-tree --vary` gives a tie region's two ends where the
  choices' values meet, to 15 digits.** They were where the values came
  within the engine's tie tolerance: 3.8e-10 off, and 7.7e-6 off with
  every value of the tree a millionth as large.
  <!-- test: a_tie_regions_ends_are_where_the_values_meet -->
- **`forge goal-seek` and `forge_goal_seek` refuse a tolerance below 0.**
  `--tolerance=-1` was taken, and an exact answer printed
  "Error: 3.5e-14 (tolerance: -1)".
  <!-- test: a_negative_tolerance_is_refused_and_zero_is_not -->
