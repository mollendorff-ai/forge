### Fixed

- **`AND`, `OR` and `XOR` leave a range's empty cells and text out, and give `#VALUE!` when a range holds no logical value, as in Excel.** `AND(g.a)` on 1, empty, 3 was FALSE (TRUE), `AND(g.t, TRUE)` over a text column FALSE (TRUE), and `AND(g.t)`, `OR(g.t)` and `XOR(g.t)` FALSE (`#VALUE!`).
  <!-- test: a_range_leaves_out_its_empty_cells -->
