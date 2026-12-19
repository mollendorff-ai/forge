### Fixed

- **The release's homebrew job sees the formula's pull request merge.** Its
  wait step asked `gh pr view` for a field `gh` does not have
  (`isInMergeQueue`), so it read the state as unknown for 140 minutes and
  skipped the install check after rc.51. It now reads the pull request with
  `gh api`, and a check fails on any `--json` field of `gh pr view` that
  `gh` does not list.
  <!-- test: the_field_that_failed_rc51_is_unknown -->
