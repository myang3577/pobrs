#!/usr/bin/env bash
# Prints the scope of the CI checks for a change: `docs-only` when a pull request changes only
# documentation, and `full` in all other cases. When the changed files are unknown, the scope is
# `full`, so an error can only make CI run more checks. Run it in the repository.
#
# Usage: changes.sh <event name> <base commit> <head commit>
set -euo pipefail

if [[ $# -ne 3 ]]; then
  echo "usage: changes.sh <event name> <base commit> <head commit>" >&2
  exit 2
fi

full() {
  echo full
  exit 0
}

[[ "$1" == pull_request && -n "$2" && -n "$3" ]] || full
# Without --no-renames, a file moved into docs/ would hide the deletion of the source file.
files="$(git diff --name-only --no-renames "$2...$3")" || full
[[ -n "$files" ]] || full
while IFS= read -r file; do
  case "$file" in
    *.md | docs/* | .agents/* | LICENSE*) ;;
    *) full ;;
  esac
done <<<"$files"
echo docs-only
