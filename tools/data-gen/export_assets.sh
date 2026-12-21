#!/usr/bin/env bash
# Export visual assets and sprite atlas manifest for PoE 1 or PoE 2 with no upstream checkout,
# no Docker, and no Lua.
# It reads UI images (and PoE 2 target tree, gem, and monster category art) from the local game
# install at the pinned `client_build`, downloads the GGG PoE 1 passive and Atlas tree exports
# (`tree_art` and `atlas_trees` tags of `docs/upstream-pins.toml`), preserves frozen historical
# trees and static art from committed `data/assets/<game>/`, and writes
# `<out_dir>/assets/<game>/manifest.json` atomically.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
# shellcheck source-path=SCRIPTDIR
source "$SCRIPT_DIR/pins.sh"

GAME="${1:-}"
OUT_DIR_RAW="${2:-}"
INSTALL="${3:-}"

if [[ -z "$GAME" || -z "$OUT_DIR_RAW" || -z "$INSTALL" ]]; then
  echo "Usage: $0 <poe1|poe2> <out_dir> <Content.ggpk or Steam folder>" >&2
  exit 2
fi

if [[ "$GAME" != "poe1" && "$GAME" != "poe2" ]]; then
  echo "Unknown game: $GAME (expected poe1 or poe2)" >&2
  exit 2
fi

DATA_GEN_BIN="$REPO_ROOT/target/release/pob-data-gen"
if [[ ! -x "$DATA_GEN_BIN" ]]; then
  echo "ERROR: $DATA_GEN_BIN not found (build pob-data-gen --release --features game-files first)" >&2
  exit 1
fi

mkdir -p "$OUT_DIR_RAW"
OUT_DIR="$(cd "$OUT_DIR_RAW" && pwd)"
ASSETS_DIR="$OUT_DIR/assets/$GAME"
FROZEN_DIR="$REPO_ROOT/data/assets/$GAME"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

# Download the GGG passive and Atlas tree exports for PoE 1. PoE 2 reads its target tree art
# directly from the local game install.
TREE_ART_ARGS=()
if [[ "$GAME" == "poe1" ]]; then
  TREE_ART_REPO="$(read_pin poe1 tree_art_repo)"
  TREE_ART="$(read_pin poe1 tree_art)"
  for entry in $TREE_ART; do
    version="${entry%%=*}"
    git -c advice.detachedHead=false clone --quiet --depth 1 --branch "${entry#*=}" \
      "https://github.com/$TREE_ART_REPO.git" "$TMP_DIR/tree-art/$version"
    TREE_ART_ARGS+=("$version=$TMP_DIR/tree-art/$version")
  done

  ATLAS_REPO="$(read_pin poe1 atlas_tree_repo)"
  ATLAS_TAGS="$(read_pin poe1 atlas_trees)"
  for entry in $ATLAS_TAGS; do
    version="${entry%%=*}"
    git -c advice.detachedHead=false clone --quiet --depth 1 --branch "${entry#*=}" \
      "https://github.com/$ATLAS_REPO.git" "$TMP_DIR/atlas-art/$version"
    TREE_ART_ARGS+=("atlas:$version=$TMP_DIR/atlas-art/$version")
  done
fi

# Encode the PoE 2 skill icon paths from the game install and skill templates.
EXTRA_ARGS=()
if [[ "$GAME" == "poe2" ]]; then
  "$DATA_GEN_BIN" prepare-extracted-skills "$GAME" "$PINS_FILE" "$INSTALL" \
    "$REPO_ROOT/data-src" "$TMP_DIR/skills" >/dev/null
  EXTRA_ARGS+=("$TMP_DIR/skills/skill-icons.json")
fi

"$DATA_GEN_BIN" export-assets "$GAME" "$PINS_FILE" "$REPO_ROOT/data-src" "$FROZEN_DIR" \
  "$ASSETS_DIR" "$INSTALL" ${EXTRA_ARGS[@]+"${EXTRA_ARGS[@]}"} \
  ${TREE_ART_ARGS[@]+"${TREE_ART_ARGS[@]}"}

echo "Wrote $ASSETS_DIR/manifest.json" >&2
