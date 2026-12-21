#!/usr/bin/env bash
# Render the background of the macOS disk image from <dmg_dir>/src/background.svg into
# <dmg_dir>/background.tiff: one TIFF with the 640 x 400 pt image at @1x and @2x, so Finder shows
# the Retina image on Retina displays.
# Needs resvg (pinned in mise.toml) and the macOS tiffutil.
set -euo pipefail

DMG_DIR="${1:-}"
if [[ -z "$DMG_DIR" ]]; then
  echo "Usage: $0 <dmg_dir>" >&2
  exit 2
fi
for tool in resvg tiffutil; do
  if ! command -v "$tool" >/dev/null; then
    echo "ERROR: $tool not found (run mise install; tiffutil needs macOS)" >&2
    exit 1
  fi
done

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

resvg --width 640 --height 400 "$DMG_DIR/src/background.svg" "$WORK/background.png"
resvg --width 1280 --height 800 "$DMG_DIR/src/background.svg" "$WORK/background@2x.png"
tiffutil -cathidpicheck "$WORK/background.png" "$WORK/background@2x.png" \
  -out "$DMG_DIR/background.tiff"
