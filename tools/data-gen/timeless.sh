#!/usr/bin/env bash
# Generate the timeless jewel data of the local game install.
#
# - `legion <poe1|poe2> <install> <legion_out>` writes the Legion passives of the game tables
#   `AlternatePassiveSkills` and `AlternatePassiveAdditions` into `<legion_out>` in the layout of
#   `data-src/<game>/timeless/legion.json`.
# - `export <install> <data_dir> <index_out>` writes the PoE 1 tables into `<data_dir>/timeless/`,
#   their node index into the `timeless_index` of `<data_dir>/game-data-poe1.json` and into
#   `<index_out>` (in the layout of `data-src/poe1/timeless/timeless_index.json`). It fails if the
#   game tables do not match `data-src/poe1/timeless/legion.json`.
# - `check <install> <data_dir>` writes the PoE 1 tables into a scratch folder and prints a report:
#   the mismatches with `legion.json`, the export summary, and the differences of each decoded
#   table (cells) and of the node index (sizes) from the committed ones. It changes no file of
#   `<data_dir>` or `data-src/`.
#
# `export` and `check` read `data-src/poe1/timeless/legion.json` and the GGG passive tree export
# (`data.json`) of the `target_tree` of `docs/upstream-pins.toml`, downloaded at its `tree_art`
# tag. Each mode reads the install only using the vendored `.datc64` schema, and the installed
# client must be the `client_build` of the pins. No upstream checkout is needed.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
# shellcheck source-path=SCRIPTDIR
source "$SCRIPT_DIR/pins.sh"

usage() {
  echo "Usage: $0 legion <poe1|poe2> <Content.ggpk or Steam folder> <legion_out>" >&2
  echo "       $0 export <Content.ggpk or Steam folder> <data_dir> <index_out>" >&2
  echo "       $0 check <Content.ggpk or Steam folder> <data_dir>" >&2
  exit 2
}

require_data_gen() {
  DATA_GEN_BIN="$REPO_ROOT/target/release/pob-data-gen"
  if [[ ! -x "$DATA_GEN_BIN" ]]; then
    echo "ERROR: $DATA_GEN_BIN not found (build pob-data-gen --release --features game-files first)" >&2
    exit 1
  fi
}

MODE="${1:-}"
case "$MODE" in
  legion)
    GAME="${2:-}"
    INSTALL="${3:-}"
    LEGION_OUT="${4:-}"
    if [[ "$GAME" != poe1 && "$GAME" != poe2 ]] || [[ -z "$INSTALL" || -z "$LEGION_OUT" ]]; then
      usage
    fi
    require_data_gen
    "$DATA_GEN_BIN" export-legion "$GAME" "$INSTALL" "$(read_pin "$GAME" client_build)" \
      "$LEGION_OUT"
    exit 0
    ;;
  export)
    INSTALL="${2:-}"
    DATA_DIR_RAW="${3:-}"
    INDEX_OUT="${4:-}"
    [[ -n "$INSTALL" && -n "$DATA_DIR_RAW" && -n "$INDEX_OUT" ]] || usage
    ;;
  check)
    INSTALL="${2:-}"
    DATA_DIR_RAW="${3:-}"
    [[ -n "$INSTALL" && -n "$DATA_DIR_RAW" ]] || usage
    ;;
  *) usage ;;
esac

CLIENT_BUILD="$(read_pin poe1 client_build)"
LEGION="$REPO_ROOT/data-src/poe1/timeless/legion.json"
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

require_data_gen

DATA_DIR="$(cd "$DATA_DIR_RAW" && pwd)"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT
curl --fail --silent --show-error --location --output "$TMP_DIR/data.json" \
  "https://raw.githubusercontent.com/$TREE_ART_REPO/$TAG/data.json"

if [[ "$MODE" == export ]]; then
  "$DATA_GEN_BIN" export-timeless "$INSTALL" "$CLIENT_BUILD" "$TMP_DIR/data.json" "$LEGION" \
    "$DATA_DIR/game-data-poe1.json" "$DATA_DIR/timeless" "$INDEX_OUT"
else
  mkdir "$TMP_DIR/scratch"
  "$DATA_GEN_BIN" check-timeless "$INSTALL" "$CLIENT_BUILD" "$TMP_DIR/data.json" "$LEGION" \
    "$DATA_DIR/timeless" "$DATA_DIR/game-data-poe1.json" "$TMP_DIR/scratch"
fi
