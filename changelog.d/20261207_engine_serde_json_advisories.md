### Fixed

- **Security: serde_json is updated to 1.0.157.** The version before it, 1.0.154, could overflow the stack while parsing untrusted JSON (RUSTSEC-2026-0650), which `forge serve` and `forge mcp` read from their clients, and let a `RawValue` through without validating it (RUSTSEC-2026-0649).
