### Added

- **The release carries its build provenance as a file, `forge.intoto.jsonl`.** It is the signed SLSA provenance that `gh attestation verify` already checks, one Sigstore bundle on one line, whose subjects are the five archives, so a tool that reads only the release's files (OpenSSF Scorecard among them) finds it.
