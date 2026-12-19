#!/bin/sh
# The open items of a lane's roadmap, one line each: id, model, title.
# A few KB, so that no session reads a roadmap to choose (ADR-098).
#   scripts/roadmap-ids.sh <lane>
set -eu
lane=${1:?usage: scripts/roadmap-ids.sh <lane>}
root=${ROADMAP_ROOT:-.}
awk '
  /^done:/ { exit }
  /^  - id: / { if (id != "") print id "\t" model "\t" title; id = $3; gsub(/"/, "", id); title = ""; model = "" }
  /^    title: / { title = substr($0, 12); gsub(/^"|"$/, "", title) }
  /^    model: / { model = substr($0, 12); gsub(/^"|"$/, "", model) }
  END { if (id != "") print id "\t" model "\t" title }
' "$root/.asimov/roadmap/$lane.yaml"
