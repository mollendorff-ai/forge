### Changed

- **The MCP tools and REST write a model with no `.bak`.** `forge_calculate`, `forge_edit` and `/api/v1/calculate` on a file write it in place, as before, but no longer leave `model.yaml.bak` beside it, which agents committed with the model. `forge calculate` and `forge edit` on the command line keep the `.bak`.
