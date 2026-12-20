#!/usr/bin/env bash
# Generate the PoE 1 timeless jewel tables into a scratch folder and compare them with the
# committed tables of `<data_dir>/timeless/` and the `timeless_index` of
# `<data_dir>/game-data-poe1.json`. It prints the export summary, then the differences of each
# decoded table (cells) and of the node index (sizes). It changes no committed file.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

POB_REPO="${1:-}"
INSTALL="${2:-}"
DATA_DIR_RAW="${3:-}"

if [[ -z "$POB_REPO" || -z "$INSTALL" || -z "$DATA_DIR_RAW" ]]; then
  echo "Usage: $0 <pob_repo_path> <Content.ggpk or Steam folder> <data_dir>" >&2
  exit 2
fi

DATA_DIR="$(cd "$DATA_DIR_RAW" && pwd)"
SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT
# The export reads `legion` from the bundle and replaces its `timeless_index`.
cp "$DATA_DIR/game-data-poe1.json" "$SCRATCH/game-data-poe1.json"

"$SCRIPT_DIR/export_timeless.sh" "$POB_REPO" "$INSTALL" "$SCRATCH"
"$REPO_ROOT/target/release/pob-data-gen" compare-timeless \
  "$DATA_DIR/timeless" "$DATA_DIR/game-data-poe1.json" \
  "$SCRATCH/timeless" "$SCRATCH/game-data-poe1.json"
