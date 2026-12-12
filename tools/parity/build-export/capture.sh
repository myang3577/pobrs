#!/usr/bin/env bash
# Writes the in-game build planner files (`.build`) that the pinned PathOfBuilding-PoE2 exports for
# each `<id>.xml` of a directory, via Docker. See capture.lua for the files.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source-path=SCRIPTDIR/../../data-gen
source "$SCRIPT_DIR/../../data-gen/pins.sh"
IMAGE="pobrs-lua-parity:latest"

if [[ $# -ne 3 ]]; then
  echo "Usage: $0 <pob2_repo_path> <builds_xml_dir> <out_dir>" >&2
  exit 2
fi

POB_REPO="$(cd "$1" && pwd)"
IN_DIR="$(cd "$2" && pwd)"
mkdir -p "$3"
OUT_DIR="$(cd "$3" && pwd)"

check_pinned_checkout poe2 "$POB_REPO"

shopt -s nullglob
for xml in "$IN_DIR"/*.xml; do
  id="$(basename "$xml" .xml)"
  # PoE 2 can retain state from a previous build in the same Lua process.
  docker run --rm \
    --network none \
    -v "$POB_REPO:/pob:ro" \
    -v "$SCRIPT_DIR:/tools:ro" \
    -v "$IN_DIR:/in:ro" \
    -v "$OUT_DIR:/out:rw" \
    -w /pob/src \
    -e "CI=true" \
    -e "LUA_PATH=/tools/?.lua;/pob/runtime/lua/?.lua;/pob/runtime/lua/?/init.lua;./?.lua;;" \
    "$IMAGE" \
    luajit /tools/capture.lua "$id"
done
