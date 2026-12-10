### Fixed

- **Text that is no number, typed into SUM, AVERAGE, MAX, MIN, PRODUCT, MEDIAN or STDEV, is `#VALUE!`, as in Excel: `=SUM("a", 1)` was 1.** A reference's text is still left out, and COUNT and NPV still ignore such text. A formula that gave `""` to blank a value, such as `=SUM(IF(x > 0, x, ""), 1)`, is now `#VALUE!` where the `""` is chosen: write 0, or leave the cell out.
  <!-- test: typed_text_that_is_no_number_is_value_error -->
- **`VARIANCE_STATUS` refuses a third argument that is neither a number nor "cost", and reads a typed TRUE or "0.5" as the threshold.** `=VARIANCE_STATUS(80, 100, "costs")` was -1 (unfavorable) and is an error that names the two choices; `TRUE` and `"0.5"` give 0.
  <!-- test: variance_status_reads_its_third_argument_as_excel_reads_it -->
- **IF, IFS, CHOOSE and SWITCH are typed by the result they give: `=SUM(IF(TRUE, TRUE, flag), 1)` is 2, as in Excel.** It was 1 when `flag` was a name beside the TRUE.
  <!-- test: a_typed_result_chosen_beside_a_reference_is_typed -->
