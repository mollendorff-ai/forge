### Fixed

- **`COUNTUNIQUE` keeps a number and the same digits as text apart:** `COUNTUNIQUE({1;"1"})` is 2, as Excel's `ROWS(UNIQUE({1;"1"}))`. <!-- test: countunique_keeps_a_number_and_its_text_apart -->
- **`ISFORMULA` of a name that `LET` binds answers for what it is bound to:** `LET(calc, 5, ISFORMULA(calc))` is `#VALUE!` and `LET(r, inputs.calc, ISFORMULA(r))` is TRUE, not the cell spelt like the name. <!-- test: a_let_name_bound_to_a_value_is_no_cell_with_a_formula -->
- **`IF`, `IFS`, `CHOOSE` and `SWITCH` read a volatile condition once:** a `TRUE` typed in is counted whichever way `RAND()` fell. <!-- test: a_volatile_choice_is_read_once_and_types_the_value_by_it -->
- **`UNIQUE` and `COUNTUNIQUE` take "a" and "A" as one value, as Excel does:** `COUNTUNIQUE({"a";"A"})` is 1, and `UNIQUE` keeps the first spelling. Excel gives `ROWS(UNIQUE({"a";"A"}))` 1 (maintainer's Excel on iOS, 2026-12-12). `forge export` writes `COUNTUNIQUE` of a text column as `ROWS(UNIQUE(..))`, without `EXACT`. <!-- test: unique_ignores_the_case_of_text_and_keeps_the_first -->
