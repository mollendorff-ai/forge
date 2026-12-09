#!/bin/bash
#
# What a change holds, for the git hooks (.cargo-husky/hooks/): prints
# "pages" when every file it names is a page, a roadmap or a changelog
# fragment that no test of the code reads, and "code" otherwise. The hooks
# then run the checks such a change can fail. CI runs every check on every
# pull request whatever this prints.
#
# Usage: scripts/hook_changes.sh < list-of-paths   (one path a line)

set -euo pipefail

kind=pages
while IFS= read -r path; do
    [ -z "$path" ] && continue
    case "$path" in
        .asimov/* | changelog.d/*.md | *.md) ;;
        *)
            kind=code
            break
            ;;
    esac
    # A page that a test of the code names (docs/MCP.md, docs/REPORT.md) is
    # checked by that test, so it counts as code.
    escaped=$(printf '%s' "$path" | sed 's/[][\.*^$()+?{}|]/\\&/g')
    if git grep -q -E "(^|[^A-Za-z0-9_/.-])${escaped}" -- src forge-wasm/src validation/gnumeric/src validation/r/src; then
        kind=code
        break
    fi
done
echo "$kind"
