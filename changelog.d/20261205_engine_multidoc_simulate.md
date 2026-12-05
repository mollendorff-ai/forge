### Fixed

- **`forge simulate` and the other analysis commands read a file of several YAML documents.** `simulate`, `tornado`, `bootstrap`, `decision-tree`, `real-options`, `scenarios` and `insights` stopped on such a file with "deserializing from YAML containing more than one document is not supported". Each now reads its section from whichever document has it, so a decision in one document is made on a model laid out in several.

### Changed

- **An analysis section in two documents of one file is refused**, naming both documents, as a second Bayesian network already was. Before, which one a command read was not said.
