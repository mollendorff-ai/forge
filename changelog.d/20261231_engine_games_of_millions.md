### Fixed

- **A two-player game with payoffs of a million or more has its equilibria.**
  `forge game` printed "0 equilibria", with no warning, for a prisoner's
  dilemma of 6,000,000, 0, 10,000,000 and 2,000,000: the equations of a mix
  held the payoffs beside a row of ones and looked unsolvable. The answer is
  one, both defect, as with 3, 0, 5 and 1. The size of a player's payoffs no
  longer matters.
  <!-- test: a_game_of_millions_has_its_equilibria -->
- **A player's millions no longer make ties of another player's small
  payoffs.** Two payoffs are a tie when they are as close as a billionth of
  the largest: of that player's own, not of the whole table's, so a game in
  which one side counts in billions and the other in units is no longer read
  as one whose strategies pay the same.
  <!-- test: a_players_unit_changes_no_equilibrium -->
