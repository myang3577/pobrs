#!/usr/bin/env bash
# Verifies the macOS .app bundle signature and that the packaged .dmg contains the signed .app.
#
# Usage: tools/package/verify_macos.sh <bundle-dir> <expected-authority> <expected-identifier>
set -euo pipefail

if [[ $# -ne 3 ]]; then
  echo "usage: $0 <bundle-dir> <expected-authority> <expected-identifier>" >&2
  exit 2
fi

bundle_dir="$1"
expected_authority="$2"
expected_identifier="$3"

app="$bundle_dir/pobrs.app"
if [[ ! -d "$app" ]]; then
  echo "Expected app bundle at $app" >&2
  exit 1
fi

shopt -s nullglob
dmgs=("$bundle_dir"/pobrs_*_aarch64.dmg)
if [[ "${#dmgs[@]}" -ne 1 ]]; then
  echo "Expected 1 macOS DMG in $bundle_dir, found ${#dmgs[@]}: ${dmgs[*]}" >&2
  exit 1
fi
dmg="${dmgs[0]}"

verify_app() {
  local target="$1"
  codesign --verify --deep --strict "$target"
  local info
  info="$(codesign -dvv "$target" 2>&1)"
  if ! grep -Fxq "Authority=$expected_authority" <<<"$info"; then
    echo "Expected Authority=$expected_authority on $target, got:" >&2
    echo "$info" >&2
    exit 1
  fi
  if ! grep -Fxq "Identifier=$expected_identifier" <<<"$info"; then
    echo "Expected Identifier=$expected_identifier on $target, got:" >&2
    echo "$info" >&2
    exit 1
  fi
}

verify_app "$app"

codesign --verify --strict "$dmg"
dmg_info="$(codesign -dvv "$dmg" 2>&1)"
if ! grep -Fxq "Authority=$expected_authority" <<<"$dmg_info"; then
  echo "Expected Authority=$expected_authority on $dmg, got:" >&2
  echo "$dmg_info" >&2
  exit 1
fi

mount_dir="$(mktemp -d)"
mounted=false
cleanup() {
  if $mounted; then
    hdiutil detach "$mount_dir" -quiet || hdiutil detach -force "$mount_dir" -quiet || true
  fi
  rmdir "$mount_dir" 2>/dev/null || true
}
trap cleanup EXIT

hdiutil attach -readonly -nobrowse -mountpoint "$mount_dir" "$dmg" >/dev/null
mounted=true

dmg_app="$mount_dir/pobrs.app"
if [[ ! -d "$dmg_app" ]]; then
  echo "Expected pobrs.app inside $dmg" >&2
  exit 1
fi

verify_app "$dmg_app"
if ! cmp -s "$app/Contents/MacOS/pobrs" "$dmg_app/Contents/MacOS/pobrs"; then
  echo "Executable inside $dmg differs from $app" >&2
  exit 1
fi
