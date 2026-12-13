### Changed

- **`forge import` reads an Excel table's structured references and a whole column of a table's sheet.**
  A sheet `Sales` holding the table `SalesTbl` (A1:D4) and a Summary sheet with
  `=SUM(SalesTbl[revenue])` was imported with the total as a value, 165, listed
  as `unsupported name 'SalesTbl'`, so the model stopped following its inputs.
  It is now `=SUM(sales.revenue)`. `Table[column]`, `Table[[#Data],[column]]`
  and, in a row of the table, `Table[[#This Row],[column]]` and `Table[@column]`
  are read; so is a whole column (`Sales!D:D`, `D:D` on the table's own sheet)
  inside `SUM`, `AVERAGE`, `MIN`, `MAX`, `COUNT`, `PRODUCT` and `MEDIAN`, which
  leave out the header's text. `COUNTA(Sales!A:A)` counts the header too, so it
  stays a value with its warning, as do `[#All]`, `[#Headers]` and `[#Totals]`.
