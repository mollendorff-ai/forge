### Changed

- **`forge audit` on a file of a model format before 5.6.0 says that `expect:` needs 5.6.0.**
  The line "No expect: in this file; forge validate cannot say the results are the
  ones you meant" sent a user to write an `expect:` that, before 5.6.0, is only a
  group named expect. It now says `expect: needs model format 5.6.0 (forge upgrade --to 5.6.0)`;
  the audit's JSON has `expect_needs_upgrade: true` there.
