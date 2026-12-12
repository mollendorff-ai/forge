### Fixed

- **Mutants on the diff ran no shard on a pull request, so it failed every pull request that has a mutant.** The shard job sat downstream of `queue-mutants`, which a pull request skips, and GitHub skipped the shards with it. The shards now run whenever the plan found a mutant.
  <!-- test: the_mutant_shards_run_on_a_pull_request_whenever_the_plan_found_a_mutant -->
