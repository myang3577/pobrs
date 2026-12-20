#!/usr/bin/env bash
# Writes the in-game build planner files (`.build`) that the pinned PathOfBuilding-PoE2 exports for
# the PoE 2 builds of the parity corpus (`poe2/builds/`) and their edited copies
# (`build-export/poe2/edited/`), via Docker. Writes them to `build-export/poe2/upstream/<case>/`.
# See build-export/capture.lua for the files.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source-path=SCRIPTDIR
source "$SCRIPT_DIR/upstream.sh"
IMAGE="pobrs-lua-parity:latest"

if [[ $# -ne 2 ]]; then
  echo "Usage: $0 <pob2_repo_path> <parity_dir>" >&2
  exit 2
fi

POB_REPO="$(cd "$1" && pwd)"
PARITY_DIR="$(cd "$2" && pwd)"
EXPORT_DIR="$PARITY_DIR/build-export/poe2"
OUT_DIR="$EXPORT_DIR/upstream"

check_pinned_checkout poe2 "$POB_REPO"
ensure_parity_image "$IMAGE" "$POB_REPO"
rm -rf "$OUT_DIR"
mkdir -p "$OUT_DIR"

shopt -s nullglob
for xml in "$PARITY_DIR"/poe2/builds/*.xml "$EXPORT_DIR"/edited/*.xml; do
  id="$(basename "$xml" .xml)"
  input="${xml#"$PARITY_DIR"/}"
  # PoE 2 can retain state from a previous build in the same Lua process.
  docker run --rm \
    --network none \
    -v "$POB_REPO:/pob:ro" \
    -v "$SCRIPT_DIR/build-export:/tools:ro" \
    -v "$PARITY_DIR:/corpus:ro" \
    -v "$OUT_DIR:/out:rw" \
    -w /pob/src \
    -e "CI=true" \
    -e "LUA_PATH=/tools/?.lua;/pob/runtime/lua/?.lua;/pob/runtime/lua/?/init.lua;./?.lua;;" \
    "$IMAGE" \
    luajit /tools/capture.lua "/corpus/$input" "$id" >/dev/null
  if [[ -f "$OUT_DIR/$id/error.txt" ]]; then
    echo "$id: upstream fails: $(head -n 1 "$OUT_DIR/$id/error.txt")" >&2
  fi
done
