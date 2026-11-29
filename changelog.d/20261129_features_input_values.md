### Added

- **What knowing each uncertain input before choosing would be worth** (ADR-083, step 2). Beside a decision's best choice and its EVPI, each uncertain input is valued on the simulation's draws by cross-fitted groups: grouped by value when it takes at most 20 values, so a rare state keeps its value, and in 20 blocks of its ranks otherwise. A value under three standard errors is reported as 0. An input the objective does not read is worth 0 without an estimate unless a correlation joins it to one it reads, and an uncertain column is listed as not checked. `forge simulate` and its MCP tool show the figures from a later step of ADR-083.

### Fixed

- **`forge insights` finds the inputs an included file's calculated column reads.** A formula reading `@prices.list.with_tax`, a column of the file included as `prices`, now leads to that file's inputs (`@prices.tax.rate`), as `@prices.name` of a scalar already did, so the break-even and turning-point checks sweep them. They were left out.
