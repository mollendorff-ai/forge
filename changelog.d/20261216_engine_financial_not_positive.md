### Fixed

- **`XIRR` reads an empty cell among its dates as day 0, as Excel does, and
  gives `#NUM!` when no rate makes the sum 0.** With flows -100, 30, 40, 50,
  20 on days 4, (empty), 9, 2, 7 it gave 25753403127471000, the root of the
  four flows left once the empty date's pair was dropped; with the empty
  cell as day 0 the sum is above 39 at every rate, and the answer is
  `#NUM!`, as in Excel, LibreOffice and Gnumeric. `XNPV` reads the empty
  date the same way. Flows that find no rate, and flows of one sign, now
  say `#NUM!` in the message, as Excel names them.
  <!-- test: xirr_reads_an_empty_date_as_day_zero -->
  <!-- test: validation/gnumeric/tests/edge/edge_financial_not_positive.yaml -->
- **`XNPV` gives `#NUM!` for TRUE or FALSE typed among its values or
  dates**, as the maintainer's Excel does and as it already did for text:
  `XNPV(0.1,{-100,TRUE,40},{45306,45366,45473})` was -60.72.
  <!-- test: xnpv_with_a_logical_value_among_its_values_or_dates_is_num_error -->
- **`DDB` gives `#NUM!` for a factor of 0 or below (FALSE and an empty cell
  among them) and for a negative cost or salvage**, as Excel's page says
  and Excel gives: `DDB(10000,1000,5,2,0)` was 0 and `DDB(10000,-1000,5,2,1.5)`
  2100. `VDB` still takes a factor of 0, as Excel does (3600).
  <!-- test: ddb_refuses_a_factor_cost_or_salvage_that_is_not_positive -->
- **`MODE` and `MODE.SNGL` leave out TRUE and FALSE typed as an argument**,
  as Excel does: `MODE(TRUE,TRUE,2)` was 1 and is `#N/A`.
  <!-- test: mode_leaves_a_typed_logical_value_out -->
