#!/usr/bin/env bash
# Verifies the macOS update parts: the program part holds pobrs.app without
# Contents/Resources/data, the data part holds data/ with its .content-id, and the two parts put
# back together give a bundle that passes `codesign --verify --deep --strict` with the expected
# identifier (and authority, if given). The updater puts the parts together the same way.
#
# Usage: tools/package/verify_macos_parts.sh <program-part> <data-part> <expected-identifier>
#   [expected-authority]
set -euo pipefail

if [[ $# -lt 3 || $# -gt 4 ]]; then
  echo "usage: $0 <program-part> <data-part> <expected-identifier> [expected-authority]" >&2
  exit 2
fi

program_part="$1"
data_part="$2"
expected_identifier="$3"
expected_authority="${4:-}"

work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT

tar -xzf "$program_part" -C "$work"
app="$work/pobrs.app"
if [[ ! -x "$app/Contents/MacOS/pobrs" ]]; then
  echo "Expected pobrs.app with Contents/MacOS/pobrs in $program_part" >&2
  exit 1
fi
if [[ -e "$app/Contents/Resources/data" ]]; then
  echo "Expected no Contents/Resources/data in $program_part" >&2
  exit 1
fi
other="$(find "$work" -mindepth 1 -maxdepth 1 ! -name pobrs.app)"
if [[ -n "$other" ]]; then
  echo "Expected only pobrs.app in $program_part, found also: $other" >&2
  exit 1
fi

outside="$(tar -tzf "$data_part" | grep -Ev '^data(/|$)' || true)"
if [[ -n "$outside" ]]; then
  echo "Expected only data/ in $data_part, found also: $outside" >&2
  exit 1
fi
tar -xzf "$data_part" -C "$app/Contents/Resources"
if [[ ! -s "$app/Contents/Resources/data/.content-id" ]]; then
  echo "Expected data/.content-id in $data_part" >&2
  exit 1
fi

codesign --verify --deep --strict "$app"
info="$(codesign -dvv "$app" 2>&1)"
if [[ -n "$expected_authority" ]] && ! grep -Fxq "Authority=$expected_authority" <<<"$info"; then
  echo "Expected Authority=$expected_authority on the reassembled bundle, got:" >&2
  echo "$info" >&2
  exit 1
fi
if ! grep -Fxq "Identifier=$expected_identifier" <<<"$info"; then
  echo "Expected Identifier=$expected_identifier on the reassembled bundle, got:" >&2
  echo "$info" >&2
  exit 1
fi
echo "Reassembled bundle passes codesign: $(grep -E '^(Identifier|Authority)=' <<<"$info" | paste -sd ' ' -)"
