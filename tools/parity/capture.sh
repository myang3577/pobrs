#!/usr/bin/env bash
# Capture golden JSON snapshots from pinned PathOfBuilding / PathOfBuilding-PoE2 repos via Docker.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source-path=SCRIPTDIR/../data-gen
source "$SCRIPT_DIR/../data-gen/pins.sh"
IMAGE="pobrs-lua-parity:latest"

GAME="${1:-}"
POB_REPO_RAW="${2:-}"
IN_DIR_RAW="${3:-}"
OUT_DIR_RAW="${4:-}"

if [[ -z "$GAME" || -z "$POB_REPO_RAW" || -z "$IN_DIR_RAW" || -z "$OUT_DIR_RAW" ]]; then
  echo "Usage: $0 <poe1|poe2> <pob_repo_path> <builds_xml_dir> <golden_json_dir>" >&2
  exit 2
fi

if [[ "$GAME" != "poe1" && "$GAME" != "poe2" ]]; then
  echo "ERROR: game must be 'poe1' or 'poe2', got '$GAME'" >&2
  exit 2
fi

POB_REPO="$(cd "$POB_REPO_RAW" && pwd)"
IN_DIR="$(cd "$IN_DIR_RAW" && pwd)"
mkdir -p "$OUT_DIR_RAW"
OUT_DIR="$(cd "$OUT_DIR_RAW" && pwd)"

xml_count="$(find "$IN_DIR" -maxdepth 1 -type f -name '*.xml' | wc -l | tr -d ' ')"
if [[ "$xml_count" -eq 0 ]]; then
  echo "ERROR: no .xml build files found in $IN_DIR" >&2
  exit 1
fi

COMMIT="$(git -C "$POB_REPO" rev-parse HEAD)"

check_pinned_checkout "$GAME" "$POB_REPO"

if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
  echo "Building Docker image $IMAGE from $POB_REPO/Dockerfile..." >&2
  docker build -t "$IMAGE" -f "$POB_REPO/Dockerfile" "$POB_REPO"
fi

docker run --rm \
  --network none \
  -v "$POB_REPO:/pob:ro" \
  -v "$SCRIPT_DIR:/tools:ro" \
  -v "$IN_DIR:/in:ro" \
  -v "$OUT_DIR:/out:rw" \
  -w /pob/src \
  -e "CI=true" \
  -e "LUA_PATH=/tools/?.lua;/pob/runtime/lua/?.lua;/pob/runtime/lua/?/init.lua;./?.lua;;" \
  -e "POB_GAME=$GAME" \
  -e "POB_COMMIT=$COMMIT" \
  -e "PARITY_IN_DIR=/in" \
  -e "PARITY_OUT_DIR=/out" \
  "$IMAGE" \
  luajit /tools/capture.lua

out_count="$(find "$OUT_DIR" -maxdepth 1 -type f -name '*.json' | wc -l | tr -d ' ')"
if [[ "$out_count" -lt "$xml_count" ]]; then
  echo "ERROR: captured $out_count golden JSON files for $xml_count XML inputs" >&2
  exit 1
fi
