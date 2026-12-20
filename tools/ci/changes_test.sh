#!/usr/bin/env bash
# Tests changes.sh with commits in a temporary repository.
set -euo pipefail

script="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/changes.sh"
repo="$(mktemp -d)"
trap 'rm -rf "$repo"' EXIT
cd "$repo"

export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
git() {
  command git -c user.name=test -c user.email=test@example.com "$@"
}

git init --quiet
mkdir -p crates/pob-core/src
echo base >README.md
echo base >crates/pob-core/src/lib.rs
git add --all
git commit --quiet -m base
base="$(git rev-parse HEAD)"

failures=0

# Checks that the script prints `expected` for the event and the commits.
check() {
  local name="$1" expected="$2" actual
  shift 2
  actual="$("$script" "$@" 2>/dev/null)" || actual="exit status $?"
  if [[ "$actual" == "$expected" ]]; then
    echo "ok: $name"
  else
    echo "FAIL: $name: expected $expected, got $actual"
    failures=$((failures + 1))
  fi
}

# Commits a change on the base, then checks the scope of the pull request.
check_change() {
  local name="$1" expected="$2"
  shift 2
  git checkout --quiet --detach "$base"
  "$@"
  git add --all
  git commit --quiet --allow-empty -m "$name"
  head="$(git rev-parse HEAD)"
  check "$name" "$expected" pull_request "$base" "$head"
}

change_docs() {
  mkdir -p docs/images .agents/skills/build crates/pob-core
  echo change >>README.md
  echo change >docs/guide.md
  echo change >docs/images/tree.png
  echo change >.agents/skills/build/SKILL.md
  echo change >crates/pob-core/README.md
  echo change >LICENSE-MIT
}
change_rust() {
  mkdir -p docs
  echo change >docs/guide.md
  echo change >>crates/pob-core/src/lib.rs
}
change_new_folder() {
  mkdir -p scripts
  echo change >scripts/run.txt
}
change_nothing() { :; }
move_rust_to_docs() {
  mkdir -p docs
  git mv crates/pob-core/src/lib.rs docs/lib.md
}

check_change "documentation only" docs-only change_docs
docs="$head"
check_change "one Rust file" full change_rust
check_change "a file in a new top-level folder" full change_new_folder
check_change "no changed files" full change_nothing
check_change "a Rust file moved into docs" full move_rust_to_docs
check "a diff that fails" full pull_request "$base" 0000000000000000000000000000000000000000
check "a push of documentation" full push "$base" "$docs"
check "a pull request without base and head" full pull_request "" ""

if ((failures > 0)); then
  echo "$failures failed" >&2
  exit 1
fi
