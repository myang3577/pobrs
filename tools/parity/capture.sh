#!/usr/bin/env bash
# Capture golden JSON snapshots from pinned PathOfBuilding / PathOfBuilding-PoE2 repos via Docker.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
IMAGE="${POBRS_PARITY_IMAGE:-pobrs-lua-parity:latest}"

GAME="${1:-}"
POB_REPO="${2:-}"
IN_DIR="${3:-}"
OUT_DIR="${4:-}"

if [[ -z "$GAME" || -z "$POB_REPO" || -z "$IN_DIR" || -z "$OUT_DIR" ]]; then
  echo "Usage: $0 <poe1|poe2> <pob_repo_path> <builds_xml_dir> <golden_json_dir>" >&2
  exit 2
fi

if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
  echo "Building Docker image $IMAGE from $POB_REPO/Dockerfile..." >&2
  docker build -t "$IMAGE" -f "$POB_REPO/Dockerfile" "$POB_REPO"
fi

COMMIT="$(git -C "$POB_REPO" rev-parse HEAD)"
mkdir -p "$OUT_DIR"

docker run --rm \
  -v "$POB_REPO:/pob:ro" \
  -v "$SCRIPT_DIR:/tools:ro" \
  -v "$IN_DIR:/in:ro" \
  -v "$OUT_DIR:/out:rw" \
  -w /pob/src \
  -e "CI=true" \
  -e "LUA_PATH=/pob/runtime/lua/?.lua;/pob/runtime/lua/?/init.lua;./?.lua;;" \
  -e "POB_GAME=$GAME" \
  -e "POB_COMMIT=$COMMIT" \
  -e "PARITY_IN_DIR=/in" \
  -e "PARITY_OUT_DIR=/out" \
  "$IMAGE" \
  luajit /tools/capture.lua
