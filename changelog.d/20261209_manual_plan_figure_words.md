### Fixed

- **`--plan`'s help names the figure each distribution is planned at.** It
  said "its distribution's likeliest value", but a Normal or Lognormal is
  planned at its mean (`MC.Lognormal(100, 50)` at 100, where its mode is
  71.55) and a Uniform at its midpoint. It now says the mode for Triangular
  and PERT, the mean for Normal and Lognormal, the midpoint for Uniform and
  the likeliest value for Discrete.
  <!-- test: the_help_names_the_figure_each_distribution_is_planned_at -->

### Changed

- **The skill says how to calculate one case of an uncertain input**: a
  scenario that sets it, with `forge calculate --plan --scenario`, since
  `forge edit --set` refuses an `MC.` input; and a break-even is
  `forge break-even`, certain or not.
- **The YAML reference says what the figures under a `--vary` switch tell**,
  and what a range where two choices are worth the same looks like.
