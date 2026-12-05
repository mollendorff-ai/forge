### Fixed

- **A file that two includes reach is no longer refused as circular when it includes a file of its own.** A model that includes `costs.yaml` and `market.yaml`, where `costs.yaml` also includes `market.yaml` and `market.yaml` includes `leaf.yaml`, stopped with "Circular dependency detected: market.yaml is already included", though nothing included itself. It now calculates; a file that includes itself through its includes is still refused.

### Changed

- **A model reads at most 1,000 included files**, counting a file once for each include that reaches it. A file included under several names at several depths is read for each, so a few files could ask for millions of reads; past 1,000 the model is refused, naming the include where it stopped.
