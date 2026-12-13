### Fixed

- **XMATCH and XLOOKUP's next smaller and next larger no longer read TRUE and FALSE as 1 and 0:** `XMATCH(1.5, {TRUE, 0.5}, -1)` is now 2 and `XLOOKUP(1.5, {TRUE, 0.5}, {10, 20}, -9, -1)` 20, as in Excel. <!-- test: a_logical_is_not_a_number_for_the_closest -->
- **XMATCH and XLOOKUP find the next smaller or larger text:** `XMATCH("bb", {"a", "c", "b"}, -1)` is now 3, comparing text without regard to case, as Excel does. <!-- test: blind_cases_of_the_closest_text -->
- **XMATCH and XLOOKUP over an empty array give `#CALC!`:** `XMATCH(1, FILTER({1, 2}, {FALSE, FALSE}), -1)` was `#N/A` and is now `#CALC!`, as Excel for iOS gives. <!-- test: an_empty_lookup_array_is_calc_error -->
