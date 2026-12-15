#!/usr/bin/env bash
# Export visual assets and sprite atlas manifest for a pinned PoB 1 or PoB 2 repository.
# Extracts the Lua sprite/DDS coordinate tables of each pinned `trees` version via Docker
# (--network none), then invokes `pob-data-gen export-assets` to copy static images and the tree
# sheets of each version, transcode PoE 2 `.dds.zst` atlases into PNG sheets, and write
# `<out_dir>/assets/<game>/manifest.json` atomically.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
# shellcheck source-path=SCRIPTDIR
source "$SCRIPT_DIR/pins.sh"
IMAGE="pobrs-lua-parity:latest"

GAME="${1:-}"
POB_REPO_RAW="${2:-}"
OUT_DIR_RAW="${3:-}"

if [[ -z "$GAME" || -z "$POB_REPO_RAW" || -z "$OUT_DIR_RAW" ]]; then
  echo "Usage: $0 <poe1|poe2> <pob_repo_path> <out_dir>" >&2
  exit 2
fi

if [[ "$GAME" != "poe1" && "$GAME" != "poe2" ]]; then
  echo "Unknown game: $GAME (expected poe1 or poe2)" >&2
  exit 2
fi
TREE_VERSIONS="$(read_pin "$GAME" trees)"

POB_REPO="$(cd "$POB_REPO_RAW" && pwd)"
COMMIT="$(git -C "$POB_REPO" rev-parse HEAD)"

check_pinned_checkout "$GAME" "$POB_REPO"

DATA_GEN_BIN="$REPO_ROOT/target/release/pob-data-gen"
if [[ ! -x "$DATA_GEN_BIN" ]]; then
  echo "ERROR: $DATA_GEN_BIN not found (build pob-data-gen --release --features webp-encoder first)" >&2
  exit 1
fi

if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
  echo "Building Docker image $IMAGE from $POB_REPO/Dockerfile..." >&2
  docker build -t "$IMAGE" -f "$POB_REPO/Dockerfile" "$POB_REPO"
fi

mkdir -p "$OUT_DIR_RAW"
OUT_DIR="$(cd "$OUT_DIR_RAW" && pwd)"
ASSETS_DIR="$OUT_DIR/assets/$GAME"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT
RAW_NAME="raw-assets-${GAME}.json"

docker run --rm \
  --network none \
  -u "$(id -u):$(id -g)" \
  -v "$POB_REPO:/pob:ro" \
  -v "$SCRIPT_DIR:/tools:ro" \
  -v "$TMP_DIR:/out:rw" \
  -w /pob/src \
  -e "POB_GAME=$GAME" \
  -e "TREE_VERSIONS=$TREE_VERSIONS" \
  -e "POB_COMMIT=$COMMIT" \
  -e "POB_SRC=/pob/src" \
  -e "ASSETS_RAW_OUT=/out/$RAW_NAME" \
  "$IMAGE" \
  luajit /tools/export_assets.lua

"$DATA_GEN_BIN" export-assets "$GAME" "$POB_REPO/src" "$TMP_DIR/$RAW_NAME" "$ASSETS_DIR"

echo "Wrote $ASSETS_DIR/manifest.json" >&2
