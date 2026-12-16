### Fixed

- **Text that is no number, given where a function takes a number or a
  flag, is #VALUE!, as in Excel.** `ROUND(2.345,"x")` was 2,
  `PMT("x",12,1000)` read a rate of 0, `PMT(0.05,12,1000,100,"TRUE")` a type
  of 0, `LEFT("apple","x")` "a", `HLOOKUP(4,{1,2,4,7,9},1,"x")` 4,
  `YEARFRAC(...,"")` a basis of 0 and `TEXTJOIN(",","x",...)` ignored its
  flag; each is #VALUE! now, as is `""`. Numeric text is still its number
  (`ROUND(2.345,"1")` 2.3).
  <!-- test: text_that_is_no_number_is_value_error_where_a_number_is_taken -->
