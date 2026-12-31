### Fixed

- **`XLOOKUP`, `XMATCH`, `VLOOKUP` and `HLOOKUP` look up each value of a list
  on its own, as Excel and Forge's `MATCH` do.** The list was read as one value
  that nothing equals: `=SUM(XLOOKUP({1,2}, {1,2}, {5,6}, 7))` was 7, the
  fallback, for 11, with nothing said, and
  `=IFERROR(VLOOKUP({1,3}, table, 2, FALSE), 0)` was 0.
  <!-- test: several_values_are_each_looked_up -->
- **`XLOOKUP` reads its fallback only when nothing is found**:
  `=XLOOKUP(1, {1,2}, {5,6}, NA())` is 5, and was #N/A.
  <!-- test: the_fallback_is_read_only_when_nothing_is_found -->
- **An argument in error is no number to `COUNT` and a value to `COUNTA`**:
  `=COUNT(1/0, 1)` is 1 and `=COUNTA(NA(), 1)` 2, as in Excel, where both
  failed. What only Forge refuses is still refused, and so is a name that names
  nothing: a misspelt column would be left out in silence.
  <!-- test: an_argument_in_error_is_counted_as_an_item_is -->
