### Fixed

- **FILTER takes `if_empty` and SORT takes `order`, as `forge functions`
  lists them.** `SUM(FILTER(d.a, d.a > 9, 0))` is 0 and
  `INDEX(SORT(d.a, 1, -1), 1)` is 4 for `a` 1 to 4, as in Excel, where
  Forge refused both ("FILTER requires 2 argument(s), got 3"). FILTER's
  `if_empty` is the answer, as it is given, when no row passes; SORT's
  `order` is 1 (ascending) or -1 (descending, empty cells still last and
  rows that tie in their order), and any other value is #VALUE!, as in
  LibreOffice.
  <!-- test: filter_takes_if_empty -->
  <!-- test: sort_takes_its_order -->
- **`forge functions` lists what each function takes.** `COUNTUNIQUE`
  takes one array (`=COUNTUNIQUE(array)`), `SCENARIO` the scenario and the
  variable (`=SCENARIO(scenario, variable)`), and `RANK`, which Forge
  always calculated as `RANK.EQ`, is listed: 208 functions.
  <!-- test: every_function_takes_the_arguments_it_lists -->
