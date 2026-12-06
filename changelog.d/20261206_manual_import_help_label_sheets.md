### Changed

- **`forge import --help` names the budget sheet it reads as scalars.** Besides a sheet headed `Name`, `Value`, a sheet of labels and amounts whose own formulas, or other sheets, read its amounts as scalars (`=SUM(B2:B5)`, `=B8*B6`) imports as a scalar group whatever its header.
