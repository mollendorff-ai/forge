### Fixed

- **Forge Studio shows the results of an included file.** On the bagel
  shop, the Model tab's `costs.yaml` line showed the loaded wage as "—";
  it now shows 21.28 (18.50 × 1.15). A scenario that sets an included
  input (the bagel's `flour_shock`) now shows its figure on that input's
  card, 1.70 and not the file's 1.15.
  <!-- test: an_included_files_results_are_in_the_answer -->

### Changed

- **`forge calculate`, `forge_calculate` over MCP and REST answer an
  included file's scalars too**, after the model's own, under their
  `@namespace` paths (`@costs.labour.loaded_wage = 21.275`).
