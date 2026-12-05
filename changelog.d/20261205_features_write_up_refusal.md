### Changed

- **A refused write-up is an error over REST, as over MCP.** `POST /api/v1/calculate` and `/api/v1/validate` answer a write-up they refuse (a `scenario` beside it, a link outside `--root`, ...) with `422` and `{success: false, error}`, the words `forge_calculate` and `forge_validate` give, instead of `200` with `data: {write_up: true, error}`.

### Removed

- **`forge_validate` no longer lists a `verbose` argument**, which did nothing. A client that sends it is not refused.
