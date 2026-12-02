#!/usr/bin/env bash
# Capture golden JSON snapshots from pinned PathOfBuilding / PathOfBuilding-PoE2 repos via Docker.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
PINS_FILE="$REPO_ROOT/docs/upstream-pins.toml"
IMAGE="${POBRS_PARITY_IMAGE:-pobrs-lua-parity:latest}"

ALLOW_UNPINNED=0
if [[ "${1:-}" == "--allow-unpinned" ]]; then
  ALLOW_UNPINNED=1
  shift
fi

GAME="${1:-}"
POB_REPO_RAW="${2:-}"
IN_DIR_RAW="${3:-}"
OUT_DIR_RAW="${4:-}"

if [[ -z "$GAME" || -z "$POB_REPO_RAW" || -z "$IN_DIR_RAW" || -z "$OUT_DIR_RAW" ]]; then
  echo "Usage: $0 [--allow-unpinned] <poe1|poe2> <pob_repo_path> <builds_xml_dir> <golden_json_dir>" >&2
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

if [[ "$ALLOW_UNPINNED" -eq 0 ]]; then
  if [[ -n "$(git -C "$POB_REPO" status --porcelain)" ]]; then
    echo "ERROR: $POB_REPO has uncommitted changes (pass --allow-unpinned to override)" >&2
    exit 1
  fi
  if [[ -f "$PINS_FILE" ]]; then
    pinned="$(awk -v sec="[$GAME]" '
      $0 == sec { in_sec = 1; next }
      /^\[/ { in_sec = 0 }
      in_sec && /^commit = / { gsub(/"/, "", $3); print $3; exit }
    ' "$PINS_FILE")"
    if [[ -n "$pinned" && "$COMMIT" != "$pinned" ]]; then
      echo "ERROR: $POB_REPO HEAD ($COMMIT) does not match pin ($pinned) in $PINS_FILE" >&2
      exit 1
    fi
  fi
fi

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
  -e "LUA_PATH=/pob/runtime/lua/?.lua;/pob/runtime/lua/?/init.lua;./?.lua;;" \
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
