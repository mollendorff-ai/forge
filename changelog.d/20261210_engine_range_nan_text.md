### Fixed

- **The text `NaN`, `inf` or `infinity` is a word, not a number, as in
  Excel.** A range that held one, as `=IF(n > 3, "NaN", n)` on 4, 1, 2 does,
  made `SUM` refuse with `#NUM!: SUM has no result for these arguments`; it
  now leaves the word out, as Excel's SUM page says of text in a range, and
  gives 3. A criterion or a number read from text does not take them for
  numbers either; `VALUE("NaN")`, which reads text its own way, was already
  `#VALUE!`.
  <!-- test: nan_and_inf_in_a_range_are_text_not_numbers -->
  <!-- test: a_word_is_not_a_number -->
