### Fixed

- **`COUNTUNIQUE` keeps a number and the same digits as text apart:** `COUNTUNIQUE({1;"1"})` is 2, as Excel's `ROWS(UNIQUE({1;"1"}))`. <!-- test: countunique_keeps_a_number_and_its_text_apart -->
- **`ISFORMULA` of a name that `LET` binds answers for what it is bound to:** `LET(calc, 5, ISFORMULA(calc))` is `#VALUE!` and `LET(r, inputs.calc, ISFORMULA(r))` is TRUE, not the cell spelt like the name. <!-- test: a_let_name_bound_to_a_value_is_no_cell_with_a_formula -->
- **`IF`, `IFS`, `CHOOSE` and `SWITCH` read a volatile condition once:** a `TRUE` typed in is counted whichever way `RAND()` fell. <!-- test: a_volatile_choice_is_read_once_and_types_the_value_by_it -->
