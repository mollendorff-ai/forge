#!/usr/bin/env bash
# Mutants on the lines a change makes in src/ (roadmap R-MUTANTS-ON-DIFF, ADR-090).
#
# cargo-mutants changes each line the diff touches (a < to <=, a + to -, a
# function that returns its default) and runs the tests. A mutant no test
# notices is a test that holds nothing, and fails this script. Settings,
# and the equivalent mutants with their reasons, are in .cargo/mutants.toml.
#
# Two stages, as the audit lane measured them (AU-MUTANTS-FIRST-MODULE):
# first each mutant against the tests of the folders the change touches
# (about 30 s a mutant), then only the survivors against the whole suite
# (about 3 minutes a mutant). A timeout is a loop that never ends: caught.
#
# Usage: scripts/mutants_on_diff.sh [base]    (base: origin/main)
# MUTANTS_DIFF=<patch> tries the lines of that patch instead.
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
if [ ! -s "$out/diff.patch" ]; then
  echo "No change in src/: no mutant to try"
  exit 0
fi

# The tests of each folder the change touches, as a module path: the tests
# of src/a/b/c.rs are named a::b::...; a file at the top of src/ (lib.rs,
# main.rs) is everyone's, so the first stage then runs every test
filters=()
for file in $(sed -n 's#^+++ [^/]*/\(src/.*\.rs\)$#\1#p' "$out/diff.patch"); do
  dir="$(dirname "${file#src/}")"
  if [ "$dir" = "." ]; then
    filters=()
    break
  fi
  filters+=("${dir//\//::}")
done
mapfile -t filters < <(printf '%s\n' "${filters[@]}" | sed '/^$/d' | sort -u)

# cargo-mutants exits 0 when every mutant is caught, 2 when one is missed,
# 3 when one timed out (and none missed); anything else is a failure of
# the run itself
run() {
  local code=0
  cargo mutants --no-shuffle -j 2 --in-diff "$out/diff.patch" "$@" || code=$?
  if [ "$code" -ne 0 ] && [ "$code" -ne 2 ] && [ "$code" -ne 3 ]; then
    echo "cargo mutants failed with exit code $code"
    exit "$code"
  fi
}

missed() {
  cat "$1/mutants.out/missed.txt" 2>/dev/null || true
}

# How many mutants a stage tried, whatever became of each
tried() {
  cat "$1"/mutants.out/{caught,missed,timeout,unviable}.txt 2>/dev/null | wc -l
}

echo "Stage one: the tests of ${filters[*]:-every module}"
if [ "${#filters[@]}" -gt 0 ]; then
  run --output "$out/one" -- --lib -- "${filters[@]}"
else
  run --output "$out/one"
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
run --output "$out/two" "${examine[@]}"
# Each survivor must be tried again: a name that matched nothing would
# otherwise pass as caught
if [ "$(tried "$out/two")" -ne "${#survivors[@]}" ]; then
  echo "Stage two tried $(tried "$out/two") mutants of the ${#survivors[@]} survivors: their names did not match"
  exit 1
fi
mapfile -t left < <(missed "$out/two")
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
