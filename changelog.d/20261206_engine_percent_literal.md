### Added

- **A formula reads `10%` as 0.1, as Excel does.** `=price * 10%` and `=profit / revenue * 100%` were refused with `syntax error: Unexpected character: '%'`. `%` now follows any value (`price%`, `(a + b)%`) and gives a hundredth of it, binding as in Excel: tighter than `^` and less than a sign, so `-50%` is -0.5 and `5%^2` is 0.0025. `forge export` writes it as Excel reads it and `forge import` reads it back. 6 Gnumeric cases check it (`edge_percent.yaml`); the suite has 2,213.
