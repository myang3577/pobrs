#!/usr/bin/env bash
# Checks the engines against the sibling `pobrs-parity` of the main checkout, with the exported data
# of this checkout, or of the main checkout when this one has none.
#
# Usage: check.sh <required|optional>
#   required: a missing corpus and missing data are errors.
#   optional: the check is skipped when one of them is missing.
set -euo pipefail

if [[ $# -ne 1 || ! "$1" =~ ^(required|optional)$ ]]; then
  echo "usage: check.sh <required|optional>" >&2
  exit 2
fi

cd "$(dirname "${BASH_SOURCE[0]}")/../.."
# shellcheck source=tools/data-gen/pins.sh
source tools/data-gen/pins.sh

main="$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")"
corpus="$(dirname "$main")/pobrs-parity"
data="$PWD/src-tauri/resources/data"
if [[ ! -d "$data" ]]; then
  data="$main/src-tauri/resources/data"
fi

missing=""
if [[ ! -d "$corpus" ]]; then
  missing="no parity corpus in $corpus"
elif [[ ! -d "$data" ]]; then
  missing="no exported game data in $data"
fi
if [[ -n "$missing" ]]; then
  if [[ "$1" == optional ]]; then
    echo "Parity check skipped: $missing"
    exit 0
  fi
  echo "ERROR: $missing" >&2
  exit 1
fi

check_pinned_checkout parity "$corpus"
exec cargo run --quiet --locked --profile parity -p pob-parity -- \
  check --repository "$PWD" --corpus "$corpus" --data "$data"
