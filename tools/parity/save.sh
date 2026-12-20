#!/usr/bin/env bash
# Writes the file that a save of upstream writes for each build of a directory, via Docker.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source-path=SCRIPTDIR
source "$SCRIPT_DIR/upstream.sh"
IMAGE="pobrs-lua-parity:latest"

if [[ $# -ne 4 || ! "$1" =~ ^(poe1|poe2)$ ]]; then
  echo "Usage: $0 <poe1|poe2> <pob_repo_path> <builds_xml_dir> <saved_xml_dir>" >&2
  exit 2
fi
GAME="$1"
POB_REPO="$(cd "$2" && pwd)"
IN_DIR="$(cd "$3" && pwd)"
mkdir -p "$4"
OUT_DIR="$(cd "$4" && pwd)"

check_pinned_checkout "$GAME" "$POB_REPO"
ensure_parity_image "$IMAGE" "$POB_REPO"

docker run --rm \
  --network none \
  -v "$POB_REPO:/pob:ro" \
  -v "$SCRIPT_DIR:/tools:ro" \
  -v "$IN_DIR:/in:ro" \
  -v "$OUT_DIR:/out:rw" \
  -w /pob/src \
  -e "CI=true" \
  -e "LUA_PATH=/tools/?.lua;/pob/runtime/lua/?.lua;/pob/runtime/lua/?/init.lua;./?.lua;;" \
  -e "PARITY_IN_DIR=/in" \
  -e "PARITY_OUT_DIR=/out" \
  "$IMAGE" \
  luajit /tools/save.lua
