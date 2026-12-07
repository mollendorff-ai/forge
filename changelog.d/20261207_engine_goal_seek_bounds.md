### Fixed

- **`forge goal-seek` and `forge break-even` keep to the `--min` and `--max` they are given.** The search widened the range up to 1,000 times even when the user set it, so a price said to lie between 100 and 200 was answered 15.00, "within tolerance", with nothing said; `forge_goal_seek` and `forge_break_even` did the same. Now an end that is given stays where it is, and when the output does not cross the target inside the range the error says so, with the output at each end. Without bounds the search widens as before, and with one bound it widens only the other end, from the right side of the one given.
- **A formula given as `--vary` is refused, naming the inputs it reads.** Varying `result.profit` used to end in "does not cross the target value", which did not say why.
