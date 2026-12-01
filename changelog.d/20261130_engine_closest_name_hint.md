### Fixed

- **"Did you mean" prefers a name in the group written.** With `stall.open` and `season.open` in a model, the override `stall.opne` was answered "Did you mean season.open?", a name of another group. Among the closest last parts, the hint now takes the one in the group written, then the closest full name (E-CLOSEST-NAME-HINT).
