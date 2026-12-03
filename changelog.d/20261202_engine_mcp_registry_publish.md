### Added

- **Each release publishes its entry in the official MCP Registry.** `release.yml` has a `mcp-registry` job that publishes `server.json` as `io.github.mollendorff-ai/forge` for the released version, signed in with the workflow's own OIDC token, so an agent that searches the registry finds the version that is out and not an old one.
