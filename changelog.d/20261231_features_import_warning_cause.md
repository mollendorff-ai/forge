### Changed

- **`forge import` says why a whole column or a table's header or total row stays
  a value.** `COUNTA(Sales!A:A)` counts the column's header too, and `[#All]`,
  `[#Headers]` and `[#Totals]` are not read; each was reported as an
  unsupported name (`A`, `SalesTbl`).
