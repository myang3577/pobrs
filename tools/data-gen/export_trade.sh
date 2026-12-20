#!/usr/bin/env bash
# Export the trade search data (trade stats of mods, pseudo stats, currency names) from a pinned
# PoB repo via Docker. The PoE 1 export loads the whole application for the stat descriptions.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source-path=SCRIPTDIR
source "$SCRIPT_DIR/pins.sh"
IMAGE="pobrs-lua-parity:latest"

GAME="${1:-}"
POB_REPO_RAW="${2:-}"
OUT_DIR_RAW="${3:-}"

if [[ -z "$GAME" || -z "$POB_REPO_RAW" || -z "$OUT_DIR_RAW" ]]; then
  echo "Usage: $0 <poe1|poe2> <pob_repo_path> <out_dir>" >&2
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

mkdir -p "$OUT_DIR_RAW"
OUT_DIR="$(cd "$OUT_DIR_RAW" && pwd)"
OUT_NAME="trade-${GAME}.json"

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
  -e "TRADE_OUT=/out/$OUT_NAME" \
  "$IMAGE" \
  luajit /tools/export_trade.lua

echo "Wrote $OUT_DIR/$OUT_NAME" >&2
