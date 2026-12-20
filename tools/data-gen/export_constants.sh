#!/usr/bin/env bash
# Export a normalized constants JSON file (game and hand-written constants) from a
# pinned PoB repo via Docker. The Misc.lua tables come from the game install when
# docs/upstream-pins.toml extracts them. The hand-written constants come from
# data-src/<game>/constants.toml and skill_stat_map.json.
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

if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
  echo "Building Docker image $IMAGE from $POB_REPO/Dockerfile..." >&2
  docker build -t "$IMAGE" -f "$POB_REPO/Dockerfile" "$POB_REPO"
fi

DATA_GEN_BIN="$REPO_ROOT/target/release/pob-data-gen"
if [[ ! -x "$DATA_GEN_BIN" ]]; then
  echo "ERROR: $DATA_GEN_BIN not found (build pob-data-gen --release --features game-files first)" >&2
  exit 1
fi

mkdir -p "$OUT_DIR_RAW"
OUT_DIR="$(cd "$OUT_DIR_RAW" && pwd)"
OUT_NAME="constants-${GAME}.json"

# The Lua export reads each `<table>.json` here in place of its upstream `Data/*.lua` file.
STAGE="$(mktemp -d "$OUT_DIR/.extracted-${GAME}.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT
"$DATA_GEN_BIN" prepare-extracted-data-files "$GAME" "$PINS_FILE" "$INSTALL" "$STAGE"

docker run --rm \
  --network none \
  -v "$POB_REPO:/pob:ro" \
  -v "$SCRIPT_DIR:/tools:ro" \
  -v "$OUT_DIR:/out:rw" \
  -v "$STAGE:/extracted:ro" \
  -w /pob/src \
  -e "LUA_PATH=/pob/runtime/lua/?.lua;;" \
  -e "EXTRACTED_DIR=/extracted" \
  -e "POB_GAME=$GAME" \
  -e "POB_COMMIT=$COMMIT" \
  -e "POB_SRC=/pob/src" \
  -e "CONSTANTS_OUT=/out/$OUT_NAME" \
  "$IMAGE" \
  luajit /tools/export_constants.lua

"$DATA_GEN_BIN" merge-skill-stat-map "$GAME" "$REPO_ROOT/data-src" "$OUT_DIR/$OUT_NAME" >/dev/null
"$DATA_GEN_BIN" merge-rule-constants "$GAME" "$REPO_ROOT/data-src" "$STAGE/misc.json" \
  "$OUT_DIR/$OUT_NAME" >/dev/null

# The engine does not load a file that lacks a constant, so check the file now.
"$DATA_GEN_BIN" inspect-constants "$OUT_DIR/$OUT_NAME" >/dev/null

echo "Wrote $OUT_DIR/$OUT_NAME" >&2
