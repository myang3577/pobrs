#!/usr/bin/env bash
# Export a normalized PassiveTreeData JSON bundle from a pinned PoB repo via Docker.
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
OUT_DIR_RAW="${3:-}"
TREE_VERSION="${4:-}"

if [[ -z "$GAME" || -z "$POB_REPO_RAW" || -z "$OUT_DIR_RAW" ]]; then
  echo "Usage: $0 [--allow-unpinned] <poe1|poe2> <pob_repo_path> <out_dir> [tree_version]" >&2
  exit 2
fi

case "$GAME" in
  poe1) DEFAULT_VERSION="3_30" ;;
  poe2) DEFAULT_VERSION="0_5" ;;
  *)
    echo "Unknown game: $GAME (expected poe1 or poe2)" >&2
    exit 2
    ;;
esac
TREE_VERSION="${TREE_VERSION:-$DEFAULT_VERSION}"

if [[ ! "$TREE_VERSION" =~ ^[0-9A-Za-z_]+$ ]]; then
  echo "ERROR: invalid tree_version '$TREE_VERSION' (allowed: [0-9A-Za-z_]+)" >&2
  exit 2
fi

POB_REPO="$(cd "$POB_REPO_RAW" && pwd)"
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

mkdir -p "$OUT_DIR_RAW"
OUT_DIR="$(cd "$OUT_DIR_RAW" && pwd)"
OUT_NAME="tree-${GAME}-${TREE_VERSION}.json"

docker run --rm \
  --network none \
  -v "$POB_REPO:/pob:ro" \
  -v "$SCRIPT_DIR:/tools:ro" \
  -v "$OUT_DIR:/out:rw" \
  -w /pob/src \
  -e "POB_GAME=$GAME" \
  -e "TREE_VERSION=$TREE_VERSION" \
  -e "POB_COMMIT=$COMMIT" \
  -e "TREE_LUA=/pob/src/TreeData/$TREE_VERSION/tree.lua" \
  -e "TREE_OUT=/out/$OUT_NAME" \
  "$IMAGE" \
  luajit /tools/export_tree.lua

echo "Wrote $OUT_DIR/$OUT_NAME" >&2
