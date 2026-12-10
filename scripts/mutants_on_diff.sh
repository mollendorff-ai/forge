#!/usr/bin/env bash
# Mutants on the lines a change makes in src/ (roadmap R-MUTANTS-ON-DIFF, ADR-090).
#
# cargo-mutants changes each line the diff touches (a < to <=, a + to -, a
# function that returns its default) and runs the tests. A mutant no test
# notices is a test that holds nothing, and fails this script. Settings,
# and the equivalent mutants with their reasons, are in .cargo/mutants.toml.
#
# Two stages, as the audit lane measured them (AU-MUTANTS-FIRST-MODULE):
# first each mutant against the tests of the files the change touches
# (about 30 s a mutant), then only the survivors against the whole suite
# (about 3 minutes a mutant). A timeout is a loop that never ends: caught.
#
# Usage: scripts/mutants_on_diff.sh [base]    (base: origin/main)
# MUTANTS_DIFF=<patch> tries the lines of that patch instead.
# MUTANTS_COUNT=1 prints how many mutants the diff has, and runs none.
# MUTANTS_SHARD=k/n tries only shard k (from 0) of n in stage one, and that
# shard's survivors in stage two: CI runs the shards side by side, one job
# each, when a diff has more mutants than one job can try (R-MUTANTS-LARGE-DIFF).
# Writes to $MUTANTS_OUT (target/mutants-diff), and to $GITHUB_STEP_SUMMARY in CI.

set -euo pipefail

base="${1:-origin/main}"
out="${MUTANTS_OUT:-target/mutants-diff}"
summary="${GITHUB_STEP_SUMMARY:-/dev/null}"
mkdir -p "$out"

# The diff of the branch against its base, or a patch given in $MUTANTS_DIFF
if [ -n "${MUTANTS_DIFF:-}" ]; then
  cp "$MUTANTS_DIFF" "$out/diff.patch"
else
  # Fixed prefixes, whatever the local git config says, for the file list below
  git diff --no-ext-diff --src-prefix=a/ --dst-prefix=b/ "$base"...HEAD -- src/ >"$out/diff.patch"
fi
if [ -n "${MUTANTS_COUNT:-}" ]; then
  if [ -s "$out/diff.patch" ]; then
    cargo mutants --list --in-diff "$out/diff.patch" | wc -l
  else
    echo 0
  fi
  exit 0
fi
if [ ! -s "$out/diff.patch" ]; then
  echo "No change in src/: no mutant to try"
  exit 0
fi

# The tests of each file the change touches, as its module path: every test
# is inline in the file it tests (AGENTS.md), so the tests of src/a/b/c.rs
# are named a::b::c::tests::..., and those of src/a/b/mod.rs a::b::tests::...
# Stage two runs a survivor against every test, so a mutant only another
# module's test catches is still caught there (R-MUTANTS-LARGE-DIFF: the
# folder's tests cost #722 about 2.5 minutes a mutant). lib.rs and main.rs
# are everyone's, so the first stage then runs every test
filters=()
for file in $(sed -n 's#^+++ [^/]*/\(src/.*\.rs\)$#\1#p' "$out/diff.patch"); do
  module="${file#src/}"
  module="${module%.rs}"
  # a/b/mod.rs is a::b, whose name would take in the whole folder: its own
  # tests are a::b::tests
  case "$module" in */mod) module="${module%/mod}/tests" ;; esac
  if [ "$module" = lib ] || [ "$module" = main ]; then
    filters=()
    break
  fi
  filters+=("${module//\//::}")
done
mapfile -t filters < <(printf '%s\n' "${filters[@]}" | sed '/^$/d' | sort -u)

# cargo-mutants exits 0 when every mutant is caught, 2 when one is missed,
# 3 when one timed out (and none missed); anything else is a failure of
# the run itself
#
# Each process gets at most 6 GB of data memory (ulimit -d): a mutant that
# stops a loop from moving on while it allocates (vary.rs:316, i += 2 made
# i *= 2, pushes a point a turn) otherwise fills the runner's 16 GB and the
# runner shuts down (#766's trial). Under the cap its test aborts on a failed
# allocation, which is caught. Two mutants run at once: 12 GB at most
# run <patch> <cargo mutants arguments>: the mutants on that patch's lines
run() {
  local patch="$1" code=0
  shift
  (ulimit -d "${MUTANTS_MEMORY_KB:-6291456}" &&
    cargo mutants --no-shuffle -j 2 --in-diff "$patch" "$@") || code=$?
  if [ "$code" -ne 0 ] && [ "$code" -ne 2 ] && [ "$code" -ne 3 ]; then
    echo "cargo mutants failed with exit code $code"
    exit "$code"
  fi
}

missed() {
  cat "$1/mutants.out/missed.txt" 2>/dev/null || true
}

# The mutants a stage tried, whatever became of each
tried() {
  cat "$1"/mutants.out/{caught,missed,timeout,unviable}.txt 2>/dev/null || true
}

# Stage one takes only its shard's mutants; stage two names its survivors,
# so it needs no shard
shard=()
if [ -n "${MUTANTS_SHARD:-}" ]; then
  shard=(--shard "$MUTANTS_SHARD")
fi

echo "Stage one${MUTANTS_SHARD:+, shard $MUTANTS_SHARD}: the tests of ${filters[*]:-every module}"
if [ "${#filters[@]}" -gt 0 ]; then
  run "$out/diff.patch" --output "$out/one" "${shard[@]}" -- --lib -- "${filters[@]}"
else
  run "$out/diff.patch" --output "$out/one" "${shard[@]}"
fi
mapfile -t survivors < <(missed "$out/one")
if [ "${#survivors[@]}" -eq 0 ]; then
  echo "Every mutant on the diff is caught"
  echo "Mutants on the diff: every one caught" >>"$summary"
  exit 0
fi

echo "Stage two: ${#survivors[@]} survivors against the whole suite"
examine=()
for mutant in "${survivors[@]}"; do
  # The mutant's full name, as a regular expression that matches only it
  examine+=(--re "^$(printf '%s' "$mutant" | sed 's/[][\.*^$+?(){}|]/\\&/g')\$")
done
# No baseline: the unmutated tree's whole suite is the Test job's, and its
# run here cost #722's trial 3 minutes before the first survivor. Without
# one cargo-mutants has no test time to scale its timeout from, so it is
# given: the whole suite took 185 s there, and a mutant that runs past 600 s
# is a loop that never ends, which counts as caught
#
# A patch of the survivors' own lines, so --in-diff leaves out the "delete
# field" mutants, which ignore --re (#766's trial on #722 tried 4 of them
# beside 1 survivor, 4 minutes each against every test): one hunk a line,
# the line unchanged, grouped by file
printf '%s\n' "${survivors[@]}" | cut -d: -f1,2 | sort -t: -k1,1 -k2,2n -u |
  while IFS=: read -r file line; do
    if [ "$file" != "${last:-}" ]; then
      printf -- '--- a/%s\n+++ b/%s\n' "$file" "$file"
      last="$file"
    fi
    text="$(sed -n "${line}p" "$file")"
    printf -- '@@ -%s,1 +%s,1 @@\n-%s\n+%s\n' "$line" "$line" "$text" "$text"
  done >"$out/survivors.patch"
run "$out/survivors.patch" --output "$out/two" --baseline=skip --timeout 600 "${examine[@]}"
# Each survivor must be tried again: a name that matched nothing would
# otherwise pass as caught. Stage two may try more than the survivors:
# cargo-mutants 27.1.0's "delete field" mutants ignore --re, and only
# --in-diff limits them (#766's trial on #722 tried 5 for 1 survivor), so a
# survivor is left when stage two missed it too, whatever else it tried
mapfile -t again < <(tried "$out/two")
mapfile -t missed_two < <(missed "$out/two")
left=()
for mutant in "${survivors[@]}"; do
  if ! printf '%s\n' "${again[@]}" | grep -Fxq -- "$mutant"; then
    echo "Stage two did not try $mutant: its name did not match"
    exit 1
  fi
  if printf '%s\n' "${missed_two[@]}" | grep -Fxq -- "$mutant"; then
    left+=("$mutant")
  fi
done
if [ "${#left[@]}" -eq 0 ]; then
  echo "Every mutant on the diff is caught"
  echo "Mutants on the diff: every one caught" >>"$summary"
  exit 0
fi

{
  echo "Mutants on the diff: ${#left[@]} survived, each a test that holds nothing."
  echo "Write the test that tells each apart from the code, its figure from"
  echo "outside Forge. An equivalent mutant (no input tells it apart) is"
  echo "rewritten so the line has none (docs/SESSIONS.md)."
  echo
  printf -- '- `%s`\n' "${left[@]}"
} | tee -a "$summary"
exit 1
