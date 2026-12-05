### Added

- **`POST /api/v1/export` takes the model inline and answers the workbook.** It takes `content` (with `includes`) instead of `yaml_path`, and with no `excel_path` answers the workbook as base64 in `excel_base64`, as the MCP tool `forge_export` does, so a client with no folder shared with `forge serve` can export. A request that names both files is answered as before.
