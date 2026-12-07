#!/usr/bin/env bash
# Export a normalized GameDataBundle JSON file (base items, gems, skills) from a pinned PoB repo
# via Docker. The unique item table is merged in from Data/Uniques. For poe2, the rune and soul
# core table is merged in from Data/ModRunes.lua. For poe1, the Legion and Abyss timeless jewel
# lookup tables are copied to <out_dir>/timeless.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
PINS_FILE="$REPO_ROOT/docs/upstream-pins.toml"
IMAGE="${POBRS_PARITY_IMAGE:-pobrs-lua-parity:latest}"

ALLOW_UNPINNED=0
PREBUILT=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --allow-unpinned)
      ALLOW_UNPINNED=1
      shift
      ;;
    --prebuilt)
      PREBUILT=1
      shift
      ;;
    *)
      break
      ;;
  esac
done

GAME="${1:-}"
POB_REPO_RAW="${2:-}"
OUT_DIR_RAW="${3:-}"

if [[ -z "$GAME" || -z "$POB_REPO_RAW" || -z "$OUT_DIR_RAW" ]]; then
  echo "Usage: $0 [--allow-unpinned] [--prebuilt] <poe1|poe2> <pob_repo_path> <out_dir>" >&2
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

if [[ "$ALLOW_UNPINNED" -eq 0 ]]; then
  if [[ -n "$(git -C "$POB_REPO" status --porcelain)" ]]; then
    echo "ERROR: $POB_REPO has uncommitted changes (pass --allow-unpinned to override)" >&2
    exit 1
  fi
  if [[ -f "$PINS_FILE" ]]; then
    pinned="$(awk -v sec="[$GAME]" '
      $0 == sec { in_sec = 1; next }
      /^\[/ { in_sec = 0 }
      in_sec && /^commit = / { gsub(/"/, "", $3); print $3; exit }
    ' "$PINS_FILE")"
    if [[ -n "$pinned" && "$COMMIT" != "$pinned" ]]; then
      echo "ERROR: $POB_REPO HEAD ($COMMIT) does not match pin ($pinned) in $PINS_FILE" >&2
      exit 1
    fi
  fi
fi

if [[ "$PREBUILT" -eq 1 ]]; then
  PREBUILT_BIN="${CARGO_TARGET_DIR:-$REPO_ROOT/target}/release/pob-data-gen"
  if [[ ! -x "$PREBUILT_BIN" ]]; then
    echo "ERROR: prebuilt binary not found at $PREBUILT_BIN (build pob-data-gen --release first)" >&2
    exit 1
  fi
fi

if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
  echo "Building Docker image $IMAGE from $POB_REPO/Dockerfile..." >&2
  docker build -t "$IMAGE" -f "$POB_REPO/Dockerfile" "$POB_REPO"
fi

mkdir -p "$OUT_DIR_RAW"
OUT_DIR="$(cd "$OUT_DIR_RAW" && pwd)"
OUT_NAME="game-data-${GAME}.json"

docker run --rm \
  --network none \
  -u "$(id -u):$(id -g)" \
  -v "$POB_REPO:/pob:ro" \
  -v "$SCRIPT_DIR:/tools:ro" \
  -v "$OUT_DIR:/out:rw" \
  -w /pob/src \
  -e "POB_GAME=$GAME" \
  -e "POB_COMMIT=$COMMIT" \
  -e "POB_SRC=/pob/src" \
  -e "GAME_DATA_OUT=/out/$OUT_NAME" \
  "$IMAGE" \
  luajit /tools/export_game_data.lua

# Timeless jewel lookup tables stay outside the JSON bundle. The loader reads them from the
# `timeless` directory next to the bundle. Only PoE 1 has lookup tables: the Legion jewel types
# (Glorious Vanity to Heroic Tragedy) and the Abyss jewel types (Tecrod to Zorath).
if [[ "$GAME" == "poe1" ]]; then
  TIMELESS_OUT="$OUT_DIR/timeless"
  mkdir -p "$TIMELESS_OUT"
  for name in GloriousVanity LethalPride BrutalRestraint MilitantFaith ElegantHubris HeroicTragedy \
    AbyssTecrod AbyssUlaman AbyssKurgal AbyssAmanamu AbyssZorath; do
    cp "$POB_REPO"/src/Data/TimelessJewelData/"$name".zip* "$TIMELESS_OUT"/
  done
fi

run_data_gen() {
  if [[ "$PREBUILT" -eq 1 ]]; then
    "$PREBUILT_BIN" "$@"
  else
    (cd "$REPO_ROOT" && cargo run --quiet --release --locked -p pob-data-gen -- "$@")
  fi
}

# The Lua exporter does not emit runes or uniques, so re-merge them on every export.
if [[ "$GAME" == "poe2" ]]; then
  run_data_gen merge-runes "$OUT_DIR/$OUT_NAME" "$POB_REPO/src/Data/ModRunes.lua"
fi
run_data_gen merge-uniques "$OUT_DIR/$OUT_NAME" "$POB_REPO/src/Data/Uniques"

echo "Wrote $OUT_DIR/$OUT_NAME" >&2
