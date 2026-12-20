#!/usr/bin/env bash
# Export the trade search data (query mods, pseudo stats, currency names) directly from the local
# game install, data-src/, and GGG's public trade stats API in Rust (no upstream checkout, Docker,
# or Lua).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
PINS_FILE="$REPO_ROOT/docs/upstream-pins.toml"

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

mkdir -p "$OUT_DIR_RAW"
OUT_DIR="$(cd "$OUT_DIR_RAW" && pwd)"
OUT_NAME="trade-${GAME}.json"

DATA_GEN_BIN="$REPO_ROOT/target/release/pob-data-gen"
if [[ ! -x "$DATA_GEN_BIN" ]]; then
  echo "ERROR: $DATA_GEN_BIN not found (build pob-data-gen --release --features game-files first)" >&2
  exit 1
fi

"$DATA_GEN_BIN" export-trade "$GAME" "$PINS_FILE" "$REPO_ROOT/data-src" "$INSTALL" \
  "$OUT_DIR/$OUT_NAME" >/dev/null

echo "Wrote $OUT_DIR/$OUT_NAME" >&2
