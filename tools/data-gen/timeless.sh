#!/usr/bin/env bash
# Generate the PoE 1 timeless jewel tables of the local game install.
#
# - `export` writes the tables into `<data_dir>/timeless/` and their node index into the
#   `timeless_index` of `<data_dir>/game-data-poe1.json`. Run it after `export:data`. It fails if
#   the game tables do not match `legion` of the bundle.
# - `check` writes them into a scratch folder and prints a report: the mismatches with `legion`,
#   the export summary, and the differences of each decoded table (cells) and of the node index
#   (sizes) from the committed ones. It changes no file of `<data_dir>`.
#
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

MODE="${1:-}"
POB_REPO_RAW="${2:-}"
INSTALL="${3:-}"
DATA_DIR_RAW="${4:-}"

if [[ "$MODE" != export && "$MODE" != check ]] ||
  [[ -z "$POB_REPO_RAW" || -z "$INSTALL" || -z "$DATA_DIR_RAW" ]]; then
  echo "Usage: $0 <export|check> <pob_repo_path> <Content.ggpk or Steam folder> <data_dir>" >&2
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

DATA_DIR="$(cd "$DATA_DIR_RAW" && pwd)"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT
curl --fail --silent --show-error --location --output "$TMP_DIR/data.json" \
  "https://raw.githubusercontent.com/$TREE_ART_REPO/$TAG/data.json"

SPEC="$POB_REPO/src/Export/spec.lua"
if [[ "$MODE" == export ]]; then
  "$DATA_GEN_BIN" export-timeless "$INSTALL" "$SPEC" "$CLIENT_BUILD" "$TMP_DIR/data.json" \
    "$DATA_DIR/game-data-poe1.json" "$DATA_DIR/timeless"
else
  mkdir "$TMP_DIR/scratch"
  "$DATA_GEN_BIN" check-timeless "$INSTALL" "$SPEC" "$CLIENT_BUILD" "$TMP_DIR/data.json" \
    "$DATA_DIR/timeless" "$DATA_DIR/game-data-poe1.json" "$TMP_DIR/scratch"
fi
