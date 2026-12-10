### Fixed

- **`ISREF` and `ISFORMULA` answer for their argument, as in Excel.** Both were always FALSE. `ISREF(inputs.price)` and `ISREF(g.b)` are TRUE, `ISREF(5)` FALSE; `ISFORMULA(inputs.calc)` and `ISFORMULA(g.k)` are TRUE for a scalar and a column whose value a formula gives, `ISFORMULA(inputs.price)` FALSE.
  <!-- test: isformula_is_true_for_a_name_a_column_and_a_cell_with_a_formula -->
