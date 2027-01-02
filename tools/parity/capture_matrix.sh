#!/usr/bin/env bash
# Capture the effect matrix of a game from a pinned PathOfBuilding / PathOfBuilding-PoE2 repo via
# Docker. Needs zstd. Reads the base builds in <matrix_dir>/<game>/builds and replaces the base goldens and
# the files of the captured kinds there. Without kinds it captures every kind. It keeps the placement
# of a saved case when its change still has an effect there. With --full-search it searches the
# placement of every case again.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source-path=SCRIPTDIR
source "$SCRIPT_DIR/upstream.sh"
IMAGE="pobrs-lua-parity:latest"

MODE="replay"
if [[ "${1:-}" == "--full-search" ]]; then
  MODE="search"
  shift
fi

if [[ $# -lt 4 ]]; then
  echo "Usage: $0 [--full-search] <poe1|poe2> <pob_repo_path> <matrix_dir> <jobs> [kind...]" >&2
  exit 2
fi

GAME="$1"
POB_REPO="$(cd "$2" && pwd)"
GAME_DIR="$(cd "$3" && pwd)/$GAME"
JOBS="$4"
KINDS="${*:5}"

if [[ ! -d "$GAME_DIR/builds" ]]; then
  echo "ERROR: no base builds in $GAME_DIR/builds" >&2
  exit 1
fi

check_pinned_checkout "$GAME" "$POB_REPO"
ensure_parity_image "$IMAGE" "$POB_REPO"
mkdir -p "$GAME_DIR"/{base-golden,cases,golden,no-effect}

docker run --rm \
  --network none \
  --tmpfs /tmp \
  -v "$POB_REPO:/pob:ro" \
  -v "$SCRIPT_DIR:/tools:ro" \
  -v "$GAME_DIR:/matrix:rw" \
  -w /pob/src \
  -e "CI=true" \
  -e "LUA_PATH=/tools/?.lua;/pob/runtime/lua/?.lua;/pob/runtime/lua/?/init.lua;./?.lua;;" \
  -e "POB_GAME=$GAME" \
  -e "POB_COMMIT=$(git -C "$POB_REPO" rev-parse HEAD)" \
  -e "MATRIX_DIR=/matrix" \
  -e "MATRIX_JOBS=$JOBS" \
  -e "MATRIX_KINDS=$KINDS" \
  -e "MATRIX_MODE=$MODE" \
  "$IMAGE" \
  luajit /tools/matrix/capture.lua >/dev/null

for file in "$GAME_DIR"/golden/*.jsonl; do
  zstd -19 --quiet --force --rm "$file"
done
