### Changed

- **The skill tells an agent to label each number it makes up** with
  `source:` and `validation_status: ESTIMATED`, and to end a model it wrote
  with an `expect:` of what it checked by hand (format 5.6.0). The guide's
  first lesson shows the two lines `forge audit` now ends with, inputs with
  no source and no `expect:`, and what each asks.
