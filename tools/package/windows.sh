#!/usr/bin/env bash
# Packages pobrs for Windows as an NSIS installer with pobrs.exe and the restart swap helper
# pobrs-update.exe. macOS does not ship pobrs-update, so the helper binary is added only here
# rather than in Cargo.toml's shared packager metadata.
#
# Usage: tools/package/windows.sh
set -euo pipefail

if [[ $# -ne 0 ]]; then
  echo "usage: $0" >&2
  exit 2
fi

cd "$(dirname "$0")/../.."

metadata="$(cargo metadata --locked --no-deps --format-version 1)"
config="$(jq -ec '
  (.target_directory + "/release") as $binaries
  | (.packages[] | select(.name == "pob-desktop"))
  | .metadata.packager
  + {
      name: .name,
      version: .version,
      description: .description,
      "before-packaging-command": "cargo build -p pob-desktop -p pob-update --release --locked",
      binaries: [
        {path: "pobrs", main: true},
        {path: "pobrs-update", main: false}
      ],
      binariesDir: $binaries
    }
' <<<"$metadata")"

(cd crates/pob-desktop && cargo packager --config "$config" --formats nsis)
