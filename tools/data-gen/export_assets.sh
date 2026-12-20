#!/usr/bin/env bash
# Export visual assets and sprite atlas manifest for a pinned PoB 1 or PoB 2 repository.
# PoE 2 also reads its gem, monster category, and UI art from the local game install, which must be
# the `client_build` of `docs/upstream-pins.toml`.
# Downloads the GGG passive tree export (`tree_art` tags of `docs/upstream-pins.toml`) that holds
# the tree sheets of each version, extracts the legion and PoE 2 DDS coordinate tables via Docker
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
INSTALL="${4:-}"

if [[ -z "$GAME" || -z "$POB_REPO_RAW" || -z "$OUT_DIR_RAW" ]]; then
  echo "Usage: $0 <poe1|poe2> <pob_repo_path> <out_dir> [<Content.ggpk or Steam folder> (poe2)]" >&2
  exit 2
fi
if [[ "$GAME" == "poe2" && -z "$INSTALL" ]]; then
  echo "ERROR: the PoE 2 asset export needs the game install" >&2
  exit 2
fi

if [[ "$GAME" != "poe1" && "$GAME" != "poe2" ]]; then
  echo "Unknown game: $GAME (expected poe1 or poe2)" >&2
  exit 2
fi
TREE_VERSIONS="$(read_pin "$GAME" trees)"
TREE_ART_REPO="$(read_pin "$GAME" tree_art_repo)"
TREE_ART="$(read_pin "$GAME" tree_art)"

POB_REPO="$(cd "$POB_REPO_RAW" && pwd)"
COMMIT="$(git -C "$POB_REPO" rev-parse HEAD)"

check_pinned_checkout "$GAME" "$POB_REPO"

DATA_GEN_BIN="$REPO_ROOT/target/release/pob-data-gen"
if [[ ! -x "$DATA_GEN_BIN" ]]; then
  echo "ERROR: $DATA_GEN_BIN not found (build pob-data-gen --release --features game-files first)" >&2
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

# Every PoE 1 tree version takes its sheets from the GGG export.
TREE_ART_ARGS=()
for version in $TREE_VERSIONS; do
  tag=""
  for entry in $TREE_ART; do
    if [[ "${entry%%=*}" == "$version" ]]; then
      tag="${entry#*=}"
    fi
  done
  if [[ -z "$tag" ]]; then
    if [[ "$GAME" == "poe1" ]]; then
      echo "ERROR: PoE 1 tree $version has no tree_art tag in $PINS_FILE" >&2
      exit 1
    fi
    continue
  fi
  git -c advice.detachedHead=false clone --quiet --depth 1 --branch "$tag" \
    "https://github.com/$TREE_ART_REPO.git" "$TMP_DIR/tree-art/$version"
  TREE_ART_ARGS+=("$version=$TMP_DIR/tree-art/$version")
done

INSTALL_ARGS=()
if [[ "$GAME" == "poe2" ]]; then
  INSTALL_ARGS=(--install "$INSTALL" "$POB_REPO/src/Export/spec.lua" "$(read_pin "$GAME" client_build)")
fi

"$DATA_GEN_BIN" export-assets "$GAME" "$POB_REPO/src" "$TMP_DIR/$RAW_NAME" "$ASSETS_DIR" \
  ${INSTALL_ARGS[@]+"${INSTALL_ARGS[@]}"} ${TREE_ART_ARGS[@]+"${TREE_ART_ARGS[@]}"}

echo "Wrote $ASSETS_DIR/manifest.json" >&2
