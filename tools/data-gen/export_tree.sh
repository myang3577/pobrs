#!/usr/bin/env bash
# Export the passive tree bundles covered by the pinned GGG tags, and the PoE 2 Atlas tree bundle
# from the game client.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
# shellcheck source-path=SCRIPTDIR
source "$SCRIPT_DIR/pins.sh"

GAME="${1:-}"
OUT_DIR="${2:-}"
INSTALL="${3:-}"

if [[ ( "$GAME" != poe1 && "$GAME" != poe2 ) || -z "$OUT_DIR" || ( "$GAME" == poe2 && -z "$INSTALL" ) ]]; then
  echo "Usage: $0 <poe1|poe2> <out_dir> [<PoE 2 Content.ggpk or Steam folder>]" >&2
  exit 2
fi

DATA_GEN_BIN="$REPO_ROOT/target/release/pob-data-gen"
if [[ ! -x "$DATA_GEN_BIN" ]]; then
  echo "ERROR: $DATA_GEN_BIN not found (build pob-data-gen --release --features game-files first)" >&2
  exit 1
fi

TREE_REPO="$(read_pin "$GAME" tree_art_repo)"
TREE_TAGS="$(read_pin "$GAME" tree_art)"
TREE_VERSIONS="$(read_pin "$GAME" trees)"
TARGET_TREE="$(read_pin "$GAME" target_tree)"

versions=()
urls=()
target_listed=false
for entry in $TREE_TAGS; do
  base_version="${entry%%=*}"
  tag="${entry#*=}"
  for version in $TREE_VERSIONS; do
    case "$GAME:$version" in
      "$GAME:$base_version") file=data ;;
      "poe1:${base_version}_ruthless") file=ruthless ;;
      "poe1:${base_version}_alternate") file=alternate ;;
      "poe1:${base_version}_ruthless_alternate") file=ruthless-alternate ;;
      *) continue ;;
    esac
    versions+=("$version")
    urls+=("https://raw.githubusercontent.com/$TREE_REPO/$tag/$file.json")
    if [[ "$version" == "$TARGET_TREE" ]]; then
      target_listed=true
    fi
  done
done

if [[ "$target_listed" == false ]]; then
  echo "ERROR: [$GAME] target tree $TARGET_TREE is missing from the tagged export list in $PINS_FILE" >&2
  exit 1
fi

mkdir -p "$OUT_DIR"
TMP_DIR="$(mktemp -d "$OUT_DIR/.tree-export.XXXXXX")"
trap 'rm -rf "$TMP_DIR"' EXIT
INSTALL_ARGS=()
if [[ "$GAME" == poe2 ]]; then
  INSTALL_ARGS+=("$INSTALL")
fi

for index in "${!versions[@]}"; do
  version="${versions[index]}"
  curl --fail --silent --show-error --location --output "$TMP_DIR/input.json" "${urls[index]}"
  "$DATA_GEN_BIN" export-tree "$GAME" "$version" "$PINS_FILE" "$REPO_ROOT/data-src" \
    "$TMP_DIR/input.json" "$TMP_DIR/tree-$GAME-$version.json" \
    ${INSTALL_ARGS[@]+"${INSTALL_ARGS[@]}"}
done

if [[ "$GAME" == poe1 ]]; then
  ATLAS_REPO="$(read_pin poe1 atlas_tree_repo)"
  ATLAS_TAGS="$(read_pin poe1 atlas_trees)"
  for entry in $ATLAS_TAGS; do
    version="${entry%%=*}"
    tag="${entry#*=}"
    for pair in "standard:data:atlas-poe1-${version}.json" "ruthless:ruthless:atlas-poe1-${version}_ruthless.json"; do
      IFS=':' read -r variant file out_name <<<"$pair"
      curl --fail --silent --show-error --location --output "$TMP_DIR/input.json" \
        "https://raw.githubusercontent.com/$ATLAS_REPO/$tag/$file.json"
      "$DATA_GEN_BIN" export-atlas-tree poe1 "$version" "$variant" "$PINS_FILE" \
        "$TMP_DIR/input.json" "$TMP_DIR/$out_name"
    done
  done
fi

# GGG publishes no PoE 2 Atlas tree export: the newest pinned version comes from the client.
# Older versions stay frozen in the output directory.
if [[ "$GAME" == poe2 ]]; then
  ATLAS_TREES="$(read_pin poe2 atlas_trees)"
  read -ra ATLAS_VERSIONS <<<"$ATLAS_TREES"
  version="${ATLAS_VERSIONS[${#ATLAS_VERSIONS[@]}-1]}"
  "$DATA_GEN_BIN" export-atlas-tree poe2 "$version" "$PINS_FILE" "$INSTALL" \
    "$TMP_DIR/atlas-poe2-$version.json"
fi

for path in "$TMP_DIR"/tree-*.json "$TMP_DIR"/atlas-*.json; do
  [[ -e "$path" ]] || continue
  name="$(basename "$path")"
  mv "$path" "$OUT_DIR/$name"
  echo "Wrote $OUT_DIR/$name" >&2
done
