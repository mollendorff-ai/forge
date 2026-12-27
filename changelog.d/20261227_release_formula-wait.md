### Fixed

- **A release waits for its Homebrew formula while it is in the merge queue,
  and checks the install.** For rc.52 and rc.53 the job read a queued pull
  request as dropped and failed after five minutes, so `brew install` and
  `cargo binstall` were not checked, though the formula merged a few minutes
  later.
  <!-- test: a_pull_request_in_the_merge_queue_is_waited_for_until_it_merges -->
