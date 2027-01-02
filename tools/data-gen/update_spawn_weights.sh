#!/usr/bin/env bash
# Update the estimated PoE 2 spawn weights in data-src/spawn_weights_poe2.json from the data file
# of Craft of Exile, and print what changes. The PoE 2 client has only 0 and 1 as weights.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SITE="https://beta.craftofexile.com"
DATA_GEN_BIN="$REPO_ROOT/target/release/pob-data-gen"
if [[ ! -x "$DATA_GEN_BIN" ]]; then
  echo "ERROR: $DATA_GEN_BIN not found (build pob-data-gen --release first)" >&2
  exit 1
fi

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

fetch() {
  curl --fail --silent --show-error --location --max-time 60 --user-agent "Mozilla/5.0" \
    --output "$2" "$1"
}

# The page names the patch of the data that it loads.
fetch "$SITE/?game=poe2" "$STAGE/page.html"
if [[ ! "$(<"$STAGE/page.html")" =~ json/poe2/([0-9]+(\.[0-9]+)+)/ ]]; then
  echo "ERROR: the Craft of Exile page names no PoE 2 patch" >&2
  exit 1
fi
PATCH="${BASH_REMATCH[1]}"
fetch "$SITE/json/poe2/$PATCH/data.json" "$STAGE/data.json"

"$DATA_GEN_BIN" update-spawn-weights "$STAGE/data.json" "$PATCH" \
  "$REPO_ROOT/data/game-data-poe2.json" "$REPO_ROOT/data-src"
