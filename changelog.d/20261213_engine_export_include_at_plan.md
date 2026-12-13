### Fixed

- **`forge export` writes an included file with uncertain inputs at plan.**
  An included file with an `MC.*` input was written uncalculated: a value it
  read from a file it includes was left empty, and each of its formulas was
  cached as 0. `examples/bagel/bagel_simulate.yaml`'s workbook, recalculated
  by LibreOffice, gave a year's profit of 68,978.97 where
  `forge calculate --plan` gives 786.32; it now gives 786.32, and
  `costs.Scalars` holds the four prices of `costs.yaml`.
  <!-- test: an_included_file_with_an_uncertain_input_is_written_with_its_values_at_plan -->
- **A formula of an included file that reads a file it includes is written as
  its value and says why.** The list said "unknown name '@base.…'" and the
  cell was left empty; the cell holds the value, and the list says the
  workbook has sheets for the model's own includes only.
  <!-- test: the_bagel_shops_simulation_is_exported_with_the_prices_of_costs_yaml -->
