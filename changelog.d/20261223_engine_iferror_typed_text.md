### Fixed

- **N, ISNUMBER, ISTEXT, ISNONTEXT and TYPE read date-shaped text handed on
  by IFERROR or IFNA as text, as Excel does: `=N(IFERROR("2024-01-15", 0))`
  is 0 and `=ISTEXT(IFERROR("2024-01-15", 0))` TRUE.** Forge read the text
  as the date, 45306, and `forge export` wrote `DATE(2024, 1, 15)` there;
  the export now keeps the text as text.
  <!-- test: iferror_and_ifna_hand_on_typed_text -->
