### Fixed

- **`forge bootstrap` prints a confidence level as it is.** 97.5% read 98%, and
  99.5% and 99.9% both read 100%. Its figures have
  four digits of the error where that is under 0.001, so a daily return of
  0.0000246 no longer reads 0.0000, and thousands separators.
  <!-- test: a_level_and_a_small_figure_are_printed_as_they_are -->
- **`forge sensitivity` prints the values varied as they were written.** A rate
  of 4.125% read 0.0413, which gives another payment, and steps of 0.00001 all
  read 0.0000. A loan now reads 400,000.
  <!-- test: a_varied_input_is_printed_with_all_its_digits -->
- **A rare chance is no longer printed as never, nor its opposite as certain.** A
  fire of 1 in 2,500 read 0.0% and now reads 0.04%, beside 99.96% and not 100.0%,
  in `decision-tree`, `simulate`, `scenarios` and `bayesian`.
  <!-- test: a_rare_outcome_is_not_printed_as_never -->
- **A printed chance rounds a half away from zero, as a spreadsheet does.** 0.9025
  read 90.2% and is 90.3%.
  <!-- test: a_likeliest_state_is_rounded_as_a_spreadsheet_rounds -->
