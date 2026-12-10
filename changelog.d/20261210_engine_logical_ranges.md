### Fixed

- **`AND`, `OR` and `XOR` leave a range's empty cells and text out, and give `#VALUE!` when a range holds no logical value, as in Excel.** `AND(g.a)` on 1, empty, 3 was FALSE (TRUE), `AND(g.t, TRUE)` over a text column FALSE (TRUE), and `AND(g.t)`, `OR(g.t)` and `XOR(g.t)` FALSE (`#VALUE!`).
  <!-- test: a_range_leaves_out_its_empty_cells -->

### Changed

- **A row where every argument of `AND`, `OR` or `XOR` is empty or text is now `#VALUE!`, as in Excel, where it was FALSE.** `=IF(OR(opt_a, opt_b), 1, 0)` over a row with both cells empty fails that column; wrap the arguments in `N()` or fill the cells to keep the old answer. A text typed into the call is read as before.
