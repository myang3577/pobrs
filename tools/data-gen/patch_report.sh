#!/usr/bin/env bash
# Report what the data in data/ changes against the commit at which the branch left origin/main,
# and which new modifier lines and skill stats the engine does not support. Run it after an export
# of a new client build.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
# shellcheck source-path=SCRIPTDIR
source "$SCRIPT_DIR/pins.sh"

GAME="${1:-}"
if [[ $# -ne 1 || ( "$GAME" != poe1 && "$GAME" != poe2 ) ]]; then
  echo "Usage: $0 <poe1|poe2>" >&2
  exit 2
fi

cd "$REPO_ROOT"
OLD_DIR="$(mktemp -d)"
trap 'rm -rf "$OLD_DIR"' EXIT
BASE="$(git merge-base origin/main HEAD)"

# The newest version of a tree key of the pins. A list is in ascending order, and its entries can
# have a tag, as `3_30=3.30.0`.
newest() {
  local versions
  versions="$(read_pin "$GAME" "$1")"
  versions="${versions##* }"
  echo "${versions%%=*}"
}
NEW_TREE="$(newest target_tree)"
NEW_ATLAS="$(newest atlas_trees)"
git show "$BASE:docs/upstream-pins.toml" >"$OLD_DIR/pins.toml"
PINS_FILE="$OLD_DIR/pins.toml"
OLD_TREE="$(newest target_tree)"
OLD_ATLAS="$(newest atlas_trees)"

for name in game-data constants keywords reference; do
  git show "$BASE:data/$name-$GAME.json" >"$OLD_DIR/$name-$GAME.json"
done
# The report compares the current trees of both sides, also when a league adds a new version.
git show "$BASE:data/tree-$GAME-$OLD_TREE.json" >"$OLD_DIR/tree-$GAME-$NEW_TREE.json"
git show "$BASE:data/atlas-$GAME-$OLD_ATLAS.json" >"$OLD_DIR/atlas-$GAME-$NEW_ATLAS.json"

cargo run --quiet --locked --profile parity -p pob-parity -- \
  patch-report --game "$GAME" --old "$OLD_DIR" --new data
