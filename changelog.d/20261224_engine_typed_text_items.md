### Fixed

- **N, ISNUMBER, ISTEXT and ISNONTEXT read date-shaped text handed on item by
  item as text, as Excel does:
  `=INDEX(N(IF({TRUE,FALSE}, "2024-01-15", DATE(2024,1,1))), 1)` is 0, and so
  it is through IFERROR and IFNA of an array.** Forge read each such item as
  the date, 45306; the other items keep their day numbers.
  <!-- test: typed_text_is_read_item_by_item -->
