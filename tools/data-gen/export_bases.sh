#!/usr/bin/env bash
# Extract base items of PoE 1 or PoE 2 from a local game install and merge them into
# `<out_dir>/game-data-<game>.json`. It reads the install only. The table layouts come from
# `src/Export/spec.lua` of the pinned upstream checkout, and the installed client must match the
# `client_build` of `docs/upstream-pins.toml`.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
# shellcheck source-path=SCRIPTDIR
source "$SCRIPT_DIR/pins.sh"

GAME="${1:-}"
POB_REPO_RAW="${2:-}"
INSTALL="${3:-}"
OUT_DIR_RAW="${4:-}"

if [[ -z "$GAME" || -z "$POB_REPO_RAW" || -z "$INSTALL" || -z "$OUT_DIR_RAW" ]]; then
  echo "Usage: $0 <poe1|poe2> <pob_repo_path> <Content.ggpk or Steam folder> <out_dir>" >&2
  exit 2
fi

if [[ "$GAME" != "poe1" && "$GAME" != "poe2" ]]; then
  echo "Unknown game: $GAME (expected poe1 or poe2)" >&2
  exit 2
fi

CLIENT_BUILD="$(read_pin "$GAME" client_build)"
POB_REPO="$(cd "$POB_REPO_RAW" && pwd)"
check_pinned_checkout "$GAME" "$POB_REPO"

DATA_GEN_BIN="$REPO_ROOT/target/release/pob-data-gen"
if [[ ! -x "$DATA_GEN_BIN" ]]; then
  echo "ERROR: $DATA_GEN_BIN not found (build pob-data-gen --release --features game-files first)" >&2
  exit 1
fi

OUT_DIR="$(cd "$OUT_DIR_RAW" && pwd)"
BUNDLE="$OUT_DIR/game-data-${GAME}.json"
if [[ ! -f "$BUNDLE" ]]; then
  echo "ERROR: $BUNDLE not found (run task export:data first)" >&2
  exit 1
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

"$DATA_GEN_BIN" export-bases "$GAME" "$INSTALL" "$POB_REPO/src/Export/spec.lua" \
  "$CLIENT_BUILD" "$TMP_DIR/bases.json"
"$DATA_GEN_BIN" merge-bases "$BUNDLE" "$TMP_DIR/bases.json"
