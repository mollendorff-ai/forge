### Fixed

- **`forge real-options`' binomial tree values an option at a low volatility,
  a high rate or few steps.** Where the Cox-Ross-Rubinstein probability of an
  up move left 0 to 1, the tree gave 0, 5.57E101 or inf: a defer of 10 years
  at a volatility of 1% gave 0.0 where it is worth 39.35 (100 - 100 e^(-0.5)),
  a contract at a volatility of 0.01% gave 5.57E101 where it is 10.07, and a
  defer at a rate of 100% on 2 steps gave 90.99 where it is 63.21. There the
  tree is now centred on the forward, whose probability is always in 0 to 1;
  where Cox-Ross-Rubinstein's is in 0 to 1, the tree is as before.
  <!-- test: a_tree_whose_probability_would_leave_0_to_1_values_the_option -->
- **A defer of no wait (`max_deferral: 0`) by Black-Scholes is the payoff of
  investing now, not NaN.**
  <!-- test: a_defer_of_no_wait_is_the_payoff_now_never_nan -->
- **An option's impossible or missing input is refused, naming the option and
  the field, where it was valued in silence:** an `expansion_factor` below 1,
  a `contraction_factor` outside 0 to 1, a negative `exercise_cost`,
  `salvage_value` or `max_deferral`, a defer with no `exercise_cost` or
  `max_deferral`, an expand or a contract with no `exercise_cost`, an abandon
  with no `salvage_value`, and two options of one name (one was dropped).
  <!-- test: an_impossible_or_missing_input_is_refused_naming_its_field -->
- **An abandon option's rule of thumb no longer abandons a project worth more
  than its salvage.** It said to exercise below 1.2 times the salvage (`value <
  $120` for a salvage of 100); an American put is exercised only below its
  strike, so the rule is now below the salvage.
  <!-- test: the_rules_of_thumb_of_a_defer_an_expand_and_an_abandon -->
- **Real options' `monte_carlo_iterations`, which did nothing, is refused,
  saying why:** `method: monte_carlo` is a tree of 200 steps.
  <!-- test: monte_carlo_iterations_is_refused_as_it_does_nothing -->
- **A tornado's `steps` other than 2, which did nothing, is refused, saying
  why:** a tornado calculates each input at its low and its high.
  <!-- test: steps_other_than_two_are_refused_as_they_do_nothing -->
