### Fixed

- **A file that two includes reach is no longer refused as circular when it includes a file of its own.** A model that includes `costs.yaml` and `market.yaml`, where `costs.yaml` also includes `market.yaml` and `market.yaml` includes `leaf.yaml`, stopped with "Circular dependency detected: market.yaml is already included", though nothing included itself. It now calculates; a file that includes itself through its includes is still refused.
