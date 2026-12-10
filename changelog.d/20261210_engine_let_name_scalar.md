### Fixed

- **A name that `LET` binds or `LAMBDA` takes as a parameter is not a reference to the scalar or column of the same name.** `t.x: =LET(x, 2, x * 3)` and `=LAMBDA(x, x * 3)(2)` were refused as a circular dependency, a column `x: =LAMBDA(x, x * 3)(a)` as a read of the row above, and `t.y: =LET(z, 2, z * 3)` beside `t.z: =t.y + 1` as scalars that depend on each other; they are 6, 6, 3 and 6, 6 and 7.
  <!-- test: a_let_name_is_not_the_scalar_it_is_called -->
