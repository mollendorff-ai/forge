### Fixed

- **An uncertain input of an included file is refused by its `@namespace.name`.** `forge calculate` and the what-if commands used to miss an `MC.*` input of a file under `_includes:` and fail later with an unknown function; they now say which input it is and that `--plan` (or a scenario that sets it) runs the model.
