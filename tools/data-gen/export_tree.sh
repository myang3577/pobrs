#!/usr/bin/env bash
# Export a normalized PassiveTreeData JSON bundle from a pinned PoB repo via Docker.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
IMAGE="${POBRS_PARITY_IMAGE:-pobrs-lua-parity:latest}"

GAME="${1:-}"
POB_REPO="${2:-}"
OUT_DIR="${3:-}"
TREE_VERSION="${4:-}"

if [[ -z "$GAME" || -z "$POB_REPO" || -z "$OUT_DIR" ]]; then
  echo "Usage: $0 <poe1|poe2> <pob_repo_path> <out_dir> [tree_version]" >&2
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

if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
  echo "Building Docker image $IMAGE from $POB_REPO/Dockerfile..." >&2
  docker build -t "$IMAGE" -f "$POB_REPO/Dockerfile" "$POB_REPO"
fi

POB_REPO="$(cd "$POB_REPO" && pwd)"
COMMIT="$(git -C "$POB_REPO" rev-parse HEAD)"
mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
OUT_NAME="tree-${GAME}-${TREE_VERSION}.json"

docker run --rm \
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
