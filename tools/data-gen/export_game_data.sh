#!/usr/bin/env bash
# Export a normalized GameDataBundle JSON file (base items, gems, skills, affixes, minions,
# uniques, rule tables) in Rust with no upstream checkout, no Docker, and no Lua.
# Game tables come from the local game install at the pinned `client_build`; hand-written rules,
# skill templates, uniques, and frozen timeless data come from `data-src/<game>/`. For PoE 1, the
# export keeps the committed timeless jewel lookup tables in <out_dir>/timeless.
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

case "$GAME" in
  poe1 | poe2) ;;
  *)
    echo "Unknown game: $GAME (expected poe1 or poe2)" >&2
    exit 2
    ;;
esac

TARGET_TREE="$(read_pin "$GAME" target_tree)"

DATA_GEN_BIN="$REPO_ROOT/target/release/pob-data-gen"
if [[ ! -x "$DATA_GEN_BIN" ]]; then
  echo "ERROR: $DATA_GEN_BIN not found (build pob-data-gen --release --features game-files first)" >&2
  exit 1
fi

mkdir -p "$OUT_DIR_RAW"
OUT_DIR="$(cd "$OUT_DIR_RAW" && pwd)"
OUT_NAME="game-data-${GAME}.json"

STAGE="$(mktemp -d "$OUT_DIR/.game-data-${GAME}.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT

"$DATA_GEN_BIN" prepare-extracted-mods "$GAME" "$PINS_FILE" "$INSTALL" "$STAGE/mods.json"
# The extracted `<table>.json` files that the item tables and items read.
"$DATA_GEN_BIN" prepare-extracted-data-files "$GAME" "$PINS_FILE" "$INSTALL" "$STAGE/extracted"

# Encode gems and granted effects from the game install and the skill templates.
"$DATA_GEN_BIN" prepare-extracted-skills "$GAME" "$PINS_FILE" "$INSTALL" \
  "$REPO_ROOT/data-src" "$STAGE/skills" >/dev/null

"$DATA_GEN_BIN" prepare-extracted-essence "$GAME" "$PINS_FILE" "$INSTALL" \
  "$STAGE/extracted/essence.json"
if [[ "$GAME" == "poe2" ]]; then
  "$DATA_GEN_BIN" prepare-extracted-liquid-emotions "$GAME" "$PINS_FILE" "$INSTALL" \
    "$STAGE/extracted/liquid_emotions.json"
fi

BUNDLE="$STAGE/$OUT_NAME"
"$DATA_GEN_BIN" init-game-data "$GAME" "$PINS_FILE" "$STAGE/skills" "$BUNDLE" >/dev/null

# Timeless jewel lookup tables stay frozen in `<out_dir>/timeless`. Link them into the stage so
# bundle validation checks that every required table is present next to the bundle.
if [[ "$GAME" == "poe1" ]]; then
  ln -s "$OUT_DIR/timeless" "$STAGE/timeless"
fi

# Merge the rule tables and client tables before building items so they use the bases and
# renamed_bases that the bundle ships. merge-extracted-bases writes the bases first: the rare-like
# unique bases of merge-rule-tables read them. merge-item-affixes and merge-melee-skills write the
# item tables of the extracted modifiers and skills. merge-extracted-runes writes the PoE 2 runes.
# Both bases and runes come only from the game install, so these merges fail when the pins do not
# extract them. merge-rule-tables writes the tables of data-src and the extracted PoE 1 pantheon
# gods, which give choices of the configuration options. merge-jewel-radii writes the jewel radii of
# the game install with the labels and colors of data-src. merge-timeless-jewel-types writes the
# timeless jewel kinds of the game install. merge-extracted-tables writes the other tables of the
# game install and validates the whole bundle. Publish only after the merges, pin and bundle
# validation, and item build succeed.
"$DATA_GEN_BIN" merge-extracted-bases "$GAME" "$PINS_FILE" "$INSTALL" "$BUNDLE"
"$DATA_GEN_BIN" merge-item-affixes "$GAME" "$REPO_ROOT/data-src" "$STAGE/mods.json" \
  "$STAGE/extracted" "$BUNDLE"
if [[ "$GAME" == "poe2" ]]; then
  "$DATA_GEN_BIN" merge-extracted-runes "$GAME" "$PINS_FILE" "$INSTALL" "$BUNDLE"
  "$DATA_GEN_BIN" merge-melee-skills "$STAGE/extracted" "$BUNDLE"
fi
"$DATA_GEN_BIN" merge-rule-tables "$GAME" "$REPO_ROOT/data-src" "$STAGE/mods.json" \
  "$STAGE/extracted" "$BUNDLE"
"$DATA_GEN_BIN" merge-jewel-radii "$GAME" "$PINS_FILE" "$INSTALL" "$REPO_ROOT/data-src" "$BUNDLE"
"$DATA_GEN_BIN" merge-timeless-jewel-types "$GAME" "$PINS_FILE" "$INSTALL" "$BUNDLE"
"$DATA_GEN_BIN" merge-minions "$GAME" "$PINS_FILE" "$INSTALL" \
  "$REPO_ROOT/data-src" "$BUNDLE"
"$DATA_GEN_BIN" merge-boss-skills "$GAME" "$PINS_FILE" "$INSTALL" \
  "$REPO_ROOT/data-src" "$BUNDLE"
"$DATA_GEN_BIN" merge-extracted-tables "$GAME" "$PINS_FILE" "$INSTALL" "$BUNDLE"
"$DATA_GEN_BIN" build-uniques "$GAME" "$REPO_ROOT/data-src" "$PINS_FILE" "$INSTALL" \
  "$OUT_DIR/tree-${GAME}-${TARGET_TREE}.json" "$STAGE/mods.json" "$STAGE/extracted" "$BUNDLE"

mv -f "$BUNDLE" "$OUT_DIR/$OUT_NAME"
echo "Wrote $OUT_DIR/$OUT_NAME" >&2
