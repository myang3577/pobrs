#!/usr/bin/env bash
# Capture the variations of a game from a pinned PathOfBuilding / PathOfBuilding-PoE2 repo via
# Docker. Needs zstd. Reads the real builds, the effect matrix, and the input cases of
# <parity_dir>/variations/<game>/cases. Writes the generated cases and the upstream values there.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source-path=SCRIPTDIR
source "$SCRIPT_DIR/upstream.sh"
IMAGE="pobrs-lua-parity:latest"

if [[ $# -ne 4 ]]; then
  echo "Usage: $0 <poe1|poe2> <pob_repo_path> <parity_dir> <jobs>" >&2
  exit 2
fi

GAME="$1"
POB_REPO="$(cd "$2" && pwd)"
PARITY_DIR="$(cd "$3" && pwd)"
JOBS="$4"
GAME_DIR="$PARITY_DIR/variations/$GAME"

if [[ ! -d "$GAME_DIR/cases" ]]; then
  echo "ERROR: no cases in $GAME_DIR/cases" >&2
  exit 1
fi

check_pinned_checkout "$GAME" "$POB_REPO"
ensure_parity_image "$IMAGE" "$POB_REPO"
mkdir -p "$GAME_DIR/golden"
rm -f "$GAME_DIR"/golden/*.jsonl.zst "$GAME_DIR"/base-golden.jsonl.zst

docker run --rm \
  --network none \
  --tmpfs /tmp \
  -v "$POB_REPO:/pob:ro" \
  -v "$SCRIPT_DIR:/tools:ro" \
  -v "$PARITY_DIR:/corpus:ro" \
  -v "$GAME_DIR:/corpus/variations/$GAME:rw" \
  -w /pob/src \
  -e "CI=true" \
  -e "LUA_PATH=/tools/?.lua;/pob/runtime/lua/?.lua;/pob/runtime/lua/?/init.lua;./?.lua;;" \
  -e "POB_GAME=$GAME" \
  -e "POB_COMMIT=$(git -C "$POB_REPO" rev-parse HEAD)" \
  -e "CORPUS_DIR=/corpus" \
  -e "VARIATIONS_JOBS=$JOBS" \
  "$IMAGE" \
  luajit /tools/variations/capture.lua >/dev/null

for file in "$GAME_DIR"/golden/*.jsonl "$GAME_DIR"/base-golden.jsonl; do
  zstd -19 --quiet --force --rm "$file"
done
