### Fixed

- **`forge_calculate` given `content` answers `file_updated: false`.** It used to answer `true`, though no file is written: the calculated model is in `calculated_content`. Two agents read `true` and saved no model file.
