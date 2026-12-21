#!/usr/bin/env bash
# Verifies the Windows release artifacts: the program update part holds exactly pobrs.exe and
# pobrs-update.exe, and the NSIS installer includes pobrs.exe, pobrs-update.exe, and
# data/.content-id.
#
# Usage: tools/package/verify_windows.sh <setup-exe> <program-part>
set -euo pipefail

if [[ $# -ne 2 ]]; then
  echo "usage: $0 <setup-exe> <program-part>" >&2
  exit 2
fi

setup="$1"
program_part="$2"

entries="$(tar -tzf "$program_part" | tr -d '\r' | LC_ALL=C sort)"
expected=$'pobrs-update.exe\npobrs.exe'
if [[ "$entries" != "$expected" ]]; then
  echo "Expected exactly pobrs.exe and pobrs-update.exe in $program_part, got:" >&2
  printf '%s\n' "$entries" >&2
  exit 1
fi

listing="$(7z l -slt "$setup" | tr -d '\r' | sed -n 's/^Path = //p' | tr '\\' '/')"
for required in pobrs.exe pobrs-update.exe data/.content-id; do
  if ! grep -Fxq "$required" <<<"$listing"; then
    echo "Expected $required inside $setup" >&2
    exit 1
  fi
done

echo "Verified Windows installer and program part: pobrs.exe, pobrs-update.exe, data/.content-id"
