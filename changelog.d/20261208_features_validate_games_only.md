### Fixed

- **`forge validate` checks a file of games alone.** It printed "No tables or scalars found in YAML file" and passed, so a game whose payoff names nothing passed too; now it solves the games, fails one that does not solve, and says what it found (`Found 0 tables, 0 scalars, 1 game`, then `Solved 1 game: forge game FILE shows each`). A file of a Bayesian network alone is checked the same way. A file with nothing in it still warns.
  <!-- test: a_file_of_games_alone_is_checked_and_says_what_it_found -->

### Changed

- **A symmetric game of two players written with a list for each strategy (`cooperate: [3, 0]`) is refused with the form that works**: `as cooperate: {cooperate: ..., defect: ...}`, a mapping of the other player's strategies to the payoff, since a list does not say which payoff is against which. The message spoke only of the count form.
