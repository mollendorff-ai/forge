### Fixed

- **`forge import` keeps the formulas of a budget as people write it.** A sheet of labels and amounts headed `Item`, `Amount`, whose formulas read its own amounts (`=SUM(B2:B5)`, `=B8*B6`), was read as a table of two columns, and each formula came in as its value. It is now a group of scalars whatever its header says (`budget.salary`, `budget.left_over`), its formulas translated to their names, and a range of them in `SUM`, `PRODUCT`, `AVERAGE`, `MIN`, `MAX`, `COUNT` or `MEDIAN` is read as the scalars listed.
