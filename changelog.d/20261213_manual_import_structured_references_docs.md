### Changed

- **The Excel lesson and `docs/FEATURES.md` say what `forge import` reads of an Excel table.** `docs/guide/excel.md` has a section on a workbook with tables: the structured references and whole columns read as formulas of the model, and the ones that stay a value with a warning (`[#All]`, `[#Headers]`, `[#Totals]`, `COUNTA` of a column, a bare column, a totals row). Both pages say it needs the release after 10.0.0-rc.50.
