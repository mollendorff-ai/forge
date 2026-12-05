### Fixed

- **`POST /api/v1/calculate` under a scenario says nothing was written.** It answered the unchanged model as `calculated_content` for inline content, and said "Calculation completed and file updated" for a `file_path` it had not written. Under a scenario it now answers no `calculated_content` and the message `Calculated under scenario <name>; nothing was written`, as `forge_calculate` does (ADR-074). With a `file_path` whose values were already current it says so, rather than that the file was updated.
