#!/bin/bash
#
# What a change holds, for the git hooks (.cargo-husky/hooks/) and CI's
# changes job: prints "pages" when every file it names is Markdown at the top
# of the repository or under docs/, a roadmap, a changelog fragment or the
# Homebrew formula (install.yml checks that, not a job of ci.yml), and
# no test of the code names it; "code" otherwise. The hooks and CI then run
# the checks such a change can fail. A push to main runs every check.
#
# Usage: scripts/hook_changes.sh < list-of-paths   (one path a line)

set -euo pipefail

kind=pages
while IFS= read -r path; do
    [ -z "$path" ] && continue
    # Markdown at the top or under docs/, a roadmap, a changelog fragment, the
    # formula the release's pull request carries.
    # Markdown elsewhere (examples/, skills/, studio/) is read by tests that
    # walk those folders, so it counts as code.
    case "$path" in
        .asimov/* | changelog.d/*.md | docs/*.md | Formula/forge.rb) ;;
        */*) kind=code; break ;;
        *.md) ;;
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
