### Fixed

- **`forge simulate` no longer prints an input's value as 0 when its runs
  cannot tell it from 0.** An input whose estimate was under three standard
  errors was printed as 0, which reads as "not worth finding out": on a
  rescue plan at 5,000 runs an input worth about 262 was printed as 0. It
  now prints the most it may be worth, "under about 512, which 5,000 runs
  cannot tell from 0" (its estimate plus three standard errors), and the
  JSON, the MCP tool and Studio give the same as `under`. An input the
  objective does not read, or one that never changes the choice, is still
  worth 0 (ADR-083's addendum of 2026-12-17).
  <!-- test: an_input_the_runs_cannot_tell_from_0_is_not_printed_as_0 -->
