### Fixed

- **A formula may start a term with `+`, as in Excel: `=+5` is 5, `=+-2^2` and `=2+-+-2` are 4.** They were refused with "Unexpected token".
  <!-- test: a_plus_sign_leaves_its_operand_as_it_is -->
