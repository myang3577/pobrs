#!/usr/bin/env bash
# Export a normalized GameDataBundle JSON file (base items, gems, skills) from a pinned PoB repo
# via Docker. When pinned, gems, skills, minions, and PoE 1 boss skills come from the game install
# and `data-src/<game>/`. The base items, the item affixes, and the PoE 2 runes and weapon skills
# come from the game install. The hand-written rule tables (configuration options and small item
# and jewel maps) come from `data-src/<game>/`. `pob-data-gen build-uniques` builds uniques, rares,
# Viscera, and Foulborn modifiers from `data-src/<game>/` and extracted game tables. For PoE 1, the
# export writes Legion and Abyss timeless jewel lookup tables to <out_dir>/timeless.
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

if [[ -z "$GAME" || -z "$POB_REPO_RAW" || -z "$OUT_DIR_RAW" || -z "$INSTALL" ]]; then
  echo "Usage: $0 <poe1|poe2> <pob_repo_path> <out_dir> <Content.ggpk or Steam folder>" >&2
  exit 2
fi

case "$GAME" in
  poe1 | poe2) ;;
  *)
    echo "Unknown game: $GAME (expected poe1 or poe2)" >&2
    exit 2
    ;;
esac

POB_REPO="$(cd "$POB_REPO_RAW" && pwd)"
COMMIT="$(git -C "$POB_REPO" rev-parse HEAD)"
TARGET_TREE="$(read_pin "$GAME" target_tree)"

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
OUT_NAME="game-data-${GAME}.json"

STAGE="$(mktemp -d "$OUT_DIR/.game-data-${GAME}.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT

"$DATA_GEN_BIN" prepare-extracted-mods "$GAME" "$PINS_FILE" "$INSTALL" "$STAGE/mods.json"
# The extracted `<table>.json` files that the item tables and items read.
"$DATA_GEN_BIN" prepare-extracted-data-files "$GAME" "$PINS_FILE" "$INSTALL" "$STAGE/extracted"

# The gem and skill files of the game files, written with the skill rules of data-src/<game>/
# (the skill templates and the flag tables of `Global.lua`), when the pins extract the skills
# table.
"$DATA_GEN_BIN" prepare-extracted-skills "$GAME" "$PINS_FILE" "$INSTALL" \
  "$REPO_ROOT/data-src" "$STAGE/skills" >/dev/null
SKILL_DATA_DIR=""
if [[ -f "$STAGE/skills/Gems.lua" ]]; then
  SKILL_DATA_DIR="/out/skills"
fi

"$DATA_GEN_BIN" prepare-extracted-essence "$GAME" "$PINS_FILE" "$INSTALL" \
  "$STAGE/extracted/essence.json"
if [[ "$GAME" == "poe2" ]]; then
  "$DATA_GEN_BIN" prepare-extracted-liquid-emotions "$GAME" "$PINS_FILE" "$INSTALL" \
    "$STAGE/extracted/liquid_emotions.json"
fi

docker run --rm \
  --network none \
  -u "$(id -u):$(id -g)" \
  -v "$POB_REPO:/pob:ro" \
  -v "$SCRIPT_DIR:/tools:ro" \
  -v "$STAGE:/out:rw" \
  -w /pob/src \
  -e CI=true \
  -e 'LUA_PATH=/pob/runtime/lua/?.lua;/pob/runtime/lua/?/init.lua;./?.lua;;' \
  -e "POB_GAME=$GAME" \
  -e "POB_COMMIT=$COMMIT" \
  -e "POB_SRC=/pob/src" \
  -e "GAME_DATA_OUT=/out/$OUT_NAME" \
  -e "SKILL_DATA_DIR=$SKILL_DATA_DIR" \
  "$IMAGE" \
  luajit /tools/export_game_data.lua

# Timeless jewel lookup tables stay outside the JSON bundle. The loader reads them from the
# `timeless` directory next to the bundle. Only PoE 1 has lookup tables: the Legion jewel types
# (Glorious Vanity to Heroic Tragedy) and the Abyss jewel types (Tecrod to Zorath). Upstream
# splits the larger tables into the pieces <name>.zip.part0 to <name>.zip.part9.
if [[ "$GAME" == "poe1" ]]; then
  mkdir "$STAGE/timeless"
  for name in GloriousVanity LethalPride BrutalRestraint MilitantFaith ElegantHubris HeroicTragedy \
    AbyssTecrod AbyssUlaman AbyssKurgal AbyssAmanamu AbyssZorath; do
    cat "$POB_REPO"/src/Data/TimelessJewelData/"$name".zip* >"$STAGE/timeless/$name.zip"
  done
fi

# Merge the rule tables and client tables before building items so they use the bases and
# renamed_bases that the bundle ships. merge-extracted-bases writes the bases first: the rare-like
# unique bases of merge-rule-tables read them. merge-item-affixes and merge-melee-skills write the
# item tables of the extracted modifiers and skills. merge-extracted-runes writes the PoE 2 runes.
# Both bases and runes come only from the game install, so these merges fail when the pins do not
# extract them. merge-rule-tables writes the tables of
# data-src. merge-extracted-tables writes the other tables of the game install and validates the
# whole bundle (the Lua export does not write stat descriptions, so the bundle is valid only when
# the pins extract them). Publish only after the merges, pin and bundle validation, and item build
# succeed.
BUNDLE="$STAGE/$OUT_NAME"
"$DATA_GEN_BIN" merge-extracted-bases "$GAME" "$PINS_FILE" "$INSTALL" "$BUNDLE"
"$DATA_GEN_BIN" merge-item-affixes "$GAME" "$REPO_ROOT/data-src" "$STAGE/mods.json" \
  "$STAGE/extracted" "$BUNDLE"
if [[ "$GAME" == "poe2" ]]; then
  "$DATA_GEN_BIN" merge-extracted-runes "$GAME" "$PINS_FILE" "$INSTALL" "$BUNDLE"
  "$DATA_GEN_BIN" merge-melee-skills "$STAGE/extracted" "$BUNDLE"
fi
"$DATA_GEN_BIN" merge-rule-tables "$GAME" "$REPO_ROOT/data-src" "$STAGE/mods.json" \
  "$STAGE/extracted/misc.json" "$BUNDLE"
"$DATA_GEN_BIN" merge-minions "$GAME" "$PINS_FILE" "$INSTALL" \
  "$REPO_ROOT/data-src" "$BUNDLE"
"$DATA_GEN_BIN" merge-boss-skills "$GAME" "$PINS_FILE" "$INSTALL" \
  "$REPO_ROOT/data-src" "$BUNDLE"
"$DATA_GEN_BIN" merge-extracted-tables "$GAME" "$PINS_FILE" "$INSTALL" "$BUNDLE"
"$DATA_GEN_BIN" build-uniques "$GAME" "$REPO_ROOT/data-src" "$PINS_FILE" "$INSTALL" \
  "$OUT_DIR/tree-${GAME}-${TARGET_TREE}.json" "$STAGE/mods.json" "$STAGE/extracted" "$BUNDLE"

if [[ "$GAME" == "poe1" ]]; then
  mkdir -p "$OUT_DIR/timeless"
  mv -f "$STAGE/timeless/"*.zip "$OUT_DIR/timeless/"
fi
mv -f "$BUNDLE" "$OUT_DIR/$OUT_NAME"
echo "Wrote $OUT_DIR/$OUT_NAME" >&2
