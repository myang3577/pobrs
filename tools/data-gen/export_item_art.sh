#!/usr/bin/env bash
# Export the item art of PoE 1 or PoE 2 from a local game install into
# `<out_dir>/assets/<game>/items/`. It reads the install only using the vendored `.datc64` schema,
# and the installed client must be the `client_build` of `docs/upstream-pins.toml`.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
# shellcheck source-path=SCRIPTDIR
source "$SCRIPT_DIR/pins.sh"

GAME="${1:-}"
INSTALL="${2:-}"
OUT_DIR_RAW="${3:-}"

if [[ -z "$GAME" || -z "$INSTALL" || -z "$OUT_DIR_RAW" ]]; then
  echo "Usage: $0 <poe1|poe2> <Content.ggpk or Steam folder> <out_dir>" >&2
  exit 2
fi

if [[ "$GAME" != "poe1" && "$GAME" != "poe2" ]]; then
  echo "Unknown game: $GAME (expected poe1 or poe2)" >&2
  exit 2
fi
CLIENT_BUILD="$(read_pin "$GAME" client_build)"

DATA_GEN_BIN="$REPO_ROOT/target/release/pob-data-gen"
if [[ ! -x "$DATA_GEN_BIN" ]]; then
  echo "ERROR: $DATA_GEN_BIN not found (build pob-data-gen --release --features game-files first)" >&2
  exit 1
fi

mkdir -p "$OUT_DIR_RAW/assets/$GAME"
OUT_DIR="$(cd "$OUT_DIR_RAW" && pwd)"

"$DATA_GEN_BIN" export-item-art "$GAME" "$INSTALL" \
  "$CLIENT_BUILD" "$OUT_DIR/assets/$GAME/items"
