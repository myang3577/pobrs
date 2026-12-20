#!/usr/bin/env bash
# Generate the PoE 1 timeless jewel tables into `<out_dir>/timeless/` and write their node index
# into the `timeless_index` of `<out_dir>/game-data-poe1.json`. Run it after `export:data`.
# The inputs are the GGG passive tree export (`data.json`) of the `target_tree` of
# `docs/upstream-pins.toml`, downloaded at its `tree_art` tag, and the alternate passive tables of
# the local game install. It reads the install only. The table layouts come from
# `src/Export/spec.lua` of the pinned upstream checkout, and the installed client must be the
# `client_build` of the pins.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
# shellcheck source-path=SCRIPTDIR
source "$SCRIPT_DIR/pins.sh"

POB_REPO_RAW="${1:-}"
INSTALL="${2:-}"
OUT_DIR_RAW="${3:-}"

if [[ -z "$POB_REPO_RAW" || -z "$INSTALL" || -z "$OUT_DIR_RAW" ]]; then
  echo "Usage: $0 <pob_repo_path> <Content.ggpk or Steam folder> <out_dir>" >&2
  exit 2
fi

POB_REPO="$(cd "$POB_REPO_RAW" && pwd)"
check_pinned_checkout poe1 "$POB_REPO"
CLIENT_BUILD="$(read_pin poe1 client_build)"
TARGET_TREE="$(read_pin poe1 target_tree)"
TREE_ART_REPO="$(read_pin poe1 tree_art_repo)"
TAG=""
for entry in $(read_pin poe1 tree_art); do
  if [[ "${entry%%=*}" == "$TARGET_TREE" ]]; then
    TAG="${entry#*=}"
  fi
done
if [[ -z "$TAG" ]]; then
  echo "ERROR: target_tree $TARGET_TREE has no tree_art tag in docs/upstream-pins.toml" >&2
  exit 1
fi

DATA_GEN_BIN="$REPO_ROOT/target/release/pob-data-gen"
if [[ ! -x "$DATA_GEN_BIN" ]]; then
  echo "ERROR: $DATA_GEN_BIN not found (build pob-data-gen --release --features game-files first)" >&2
  exit 1
fi

OUT_DIR="$(cd "$OUT_DIR_RAW" && pwd)"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT
curl --fail --silent --show-error --location --output "$TMP_DIR/data.json" \
  "https://raw.githubusercontent.com/$TREE_ART_REPO/$TAG/data.json"

"$DATA_GEN_BIN" export-timeless "$INSTALL" "$POB_REPO/src/Export/spec.lua" "$CLIENT_BUILD" \
  "$TMP_DIR/data.json" "$OUT_DIR/game-data-poe1.json" "$OUT_DIR/timeless"
