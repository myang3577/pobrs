#!/usr/bin/env bash
# Export a normalized GameDataBundle JSON file (base items, gems, skills) from a pinned PoB repo
# via Docker. A second run loads the whole application and exports the unique item table. For poe2, the rune and soul
# core table is merged in from Data/ModRunes.lua. For poe1, the Legion and Abyss timeless jewel
# lookup tables are written to <out_dir>/timeless.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
# shellcheck source-path=SCRIPTDIR
source "$SCRIPT_DIR/pins.sh"
IMAGE="pobrs-lua-parity:latest"

GAME="${1:-}"
POB_REPO_RAW="${2:-}"
OUT_DIR_RAW="${3:-}"
INSTALL="${4:-}"

if [[ -z "$GAME" || -z "$POB_REPO_RAW" || -z "$OUT_DIR_RAW" || -z "$INSTALL" ]]; then
  echo "Usage: $0 <poe1|poe2> <pob_repo_path> <out_dir> <Content.ggpk or Steam folder>" >&2
  exit 2
fi

case "$GAME" in
  poe1 | poe2) ;;
  *)
    echo "Unknown game: $GAME (expected poe1 or poe2)" >&2
    exit 2
    ;;
esac

POB_REPO="$(cd "$POB_REPO_RAW" && pwd)"
COMMIT="$(git -C "$POB_REPO" rev-parse HEAD)"

check_pinned_checkout "$GAME" "$POB_REPO"

DATA_GEN_BIN="$REPO_ROOT/target/release/pob-data-gen"
if [[ ! -x "$DATA_GEN_BIN" ]]; then
  echo "ERROR: $DATA_GEN_BIN not found (build pob-data-gen --release --features game-files first)" >&2
  exit 1
fi

if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
  echo "Building Docker image $IMAGE from $POB_REPO/Dockerfile..." >&2
  docker build -t "$IMAGE" -f "$POB_REPO/Dockerfile" "$POB_REPO"
fi

mkdir -p "$OUT_DIR_RAW"
OUT_DIR="$(cd "$OUT_DIR_RAW" && pwd)"
OUT_NAME="game-data-${GAME}.json"

UNIQUES_DIR="$(mktemp -d)"
trap 'rm -rf "$UNIQUES_DIR"' EXIT

docker run --rm \
  --network none \
  -u "$(id -u):$(id -g)" \
  -v "$POB_REPO:/pob:ro" \
  -v "$SCRIPT_DIR:/tools:ro" \
  -v "$UNIQUES_DIR:/out:rw" \
  -w /pob/src \
  -e "CI=true" \
  -e "LUA_PATH=/pob/runtime/lua/?.lua;/pob/runtime/lua/?/init.lua;./?.lua;;" \
  -e "UNIQUES_OUT=/out/uniques.json" \
  "$IMAGE" \
  luajit /tools/export_uniques.lua >"$UNIQUES_DIR/log.txt" ||
  {
    cat "$UNIQUES_DIR/log.txt" >&2
    exit 1
  }

docker run --rm \
  --network none \
  -u "$(id -u):$(id -g)" \
  -v "$POB_REPO:/pob:ro" \
  -v "$SCRIPT_DIR:/tools:ro" \
  -v "$OUT_DIR:/out:rw" \
  -w /pob/src \
  -e CI=true \
  -e 'LUA_PATH=/pob/runtime/lua/?.lua;/pob/runtime/lua/?/init.lua;./?.lua;;' \
  -e "POB_GAME=$GAME" \
  -e "POB_COMMIT=$COMMIT" \
  -e "POB_SRC=/pob/src" \
  -e "GAME_DATA_OUT=/out/$OUT_NAME" \
  "$IMAGE" \
  luajit /tools/export_game_data.lua

# Timeless jewel lookup tables stay outside the JSON bundle. The loader reads them from the
# `timeless` directory next to the bundle. Only PoE 1 has lookup tables: the Legion jewel types
# (Glorious Vanity to Heroic Tragedy) and the Abyss jewel types (Tecrod to Zorath). Upstream
# splits the larger tables into the pieces <name>.zip.part0 to <name>.zip.part9.
if [[ "$GAME" == "poe1" ]]; then
  TIMELESS_OUT="$OUT_DIR/timeless"
  mkdir -p "$TIMELESS_OUT"
  rm -f "$TIMELESS_OUT"/*.zip*
  for name in GloriousVanity LethalPride BrutalRestraint MilitantFaith ElegantHubris HeroicTragedy \
    AbyssTecrod AbyssUlaman AbyssKurgal AbyssAmanamu AbyssZorath; do
    cat "$POB_REPO"/src/Data/TimelessJewelData/"$name".zip* >"$TIMELESS_OUT/$name.zip"
  done
fi

# export_game_data.lua does not emit runes or uniques, and bases come from the local game install.
if [[ "$GAME" == "poe2" ]]; then
  "$DATA_GEN_BIN" merge-runes "$OUT_DIR/$OUT_NAME" "$POB_REPO/src/Data/ModRunes.lua"
fi
"$DATA_GEN_BIN" merge-uniques "$OUT_DIR/$OUT_NAME" "$UNIQUES_DIR/uniques.json"
"$SCRIPT_DIR/export_bases.sh" "$GAME" "$POB_REPO" "$INSTALL" "$OUT_DIR"

echo "Wrote $OUT_DIR/$OUT_NAME" >&2
