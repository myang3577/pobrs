#!/usr/bin/env bash
# Render the app icons of pob-desktop from the SVG sources in <icons_dir>/src:
#   icon.png   1024 px macOS layout (cargo-packager PNG icon)
#   icon.icns  macOS layout, 16 to 512 pt at @1x and @2x (iconutil)
#   icon.ico   Windows layout, PNG entries from 16 to 256 px
#   app.png    the macOS plate without its margin, for the notice of the overlay
#   tray-macos.png  menu bar template image, 18 pt at @2x
# Needs resvg (pinned in mise.toml), and the macOS iconutil and sips.
set -euo pipefail

ICONS_DIR="${1:-}"
if [[ -z "$ICONS_DIR" ]]; then
  echo "Usage: $0 <icons_dir>" >&2
  exit 2
fi
SRC="$ICONS_DIR/src"
for tool in resvg iconutil; do
  if ! command -v "$tool" >/dev/null; then
    echo "ERROR: $tool not found (run mise install; iconutil needs macOS)" >&2
    exit 1
  fi
done

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# render <svg> <px> <out.png>: the sizes with a ring stylesheet get a thicker ring.
render() {
  local args=(--width "$2" --height "$2")
  if [[ -f "$SRC/ring-$2px.css" ]]; then
    args+=(--stylesheet "$SRC/ring-$2px.css")
  fi
  resvg "${args[@]}" "$1" "$3"
}

# macOS: iconutil wants icon_<pt>x<pt>[@2x].png in an .iconset directory.
ICONSET="$WORK/icon.iconset"
mkdir "$ICONSET"
for pt in 16 32 128 256 512; do
  render "$SRC/icon-macos.svg" "$pt" "$ICONSET/icon_${pt}x${pt}.png"
  render "$SRC/icon-macos.svg" "$((pt * 2))" "$ICONSET/icon_${pt}x${pt}@2x.png"
done
iconutil --convert icns --output "$ICONS_DIR/icon.icns" "$ICONSET"
cp "$ICONSET/icon_512x512@2x.png" "$ICONS_DIR/icon.png"
sips --cropToHeightWidth 824 824 "$ICONS_DIR/icon.png" --out "$WORK/plate.png" >/dev/null
sips --resampleHeightWidth 132 132 "$WORK/plate.png" --out "$ICONS_DIR/app.png" >/dev/null

# The menu bar of macOS.
render "$SRC/tray-macos.svg" 36 "$ICONS_DIR/tray-macos.png"

# Little-endian integers for the ICO header.
u8() { printf '%b' "\\0$(printf %03o "$1")"; }
le16() { u8 $(($1 & 255)); u8 $(($1 >> 8 & 255)); }
le32() { le16 $(($1 & 65535)); le16 $(($1 >> 16 & 65535)); }

# Windows: an ICO directory of PNG images (supported since Windows Vista).
SIZES=(16 20 24 30 32 36 40 48 60 64 72 80 96 256)
pngs=()
for px in "${SIZES[@]}"; do
  render "$SRC/icon-windows.svg" "$px" "$WORK/win-$px.png"
  pngs+=("$WORK/win-$px.png")
done
{
  # Reserved, type 1 (icon), and the image count.
  le16 0
  le16 1
  le16 "${#SIZES[@]}"
  offset=$((6 + 16 * ${#SIZES[@]}))
  for i in "${!SIZES[@]}"; do
    px="${SIZES[$i]}"
    bytes="$(wc -c <"${pngs[$i]}" | tr -d ' ')"
    # Width, height (0 means 256), palette size, and a reserved byte.
    u8 $((px % 256))
    u8 $((px % 256))
    u8 0
    u8 0
    le16 1
    le16 32
    le32 "$bytes"
    le32 "$offset"
    offset=$((offset + bytes))
  done
  cat "${pngs[@]}"
} >"$ICONS_DIR/icon.ico"
