#!/usr/bin/env bash
# Packages pobrs for macOS (.app and .dmg). Uses the ad-hoc signing identity in
# crates/pob-desktop/Cargo.toml unless a signing identity is given.
#
# Usage: tools/package/macos.sh [signing-identity]
set -euo pipefail

if [[ $# -gt 1 ]]; then
  echo "usage: $0 [signing-identity]" >&2
  exit 2
fi

identity="${1:-}"
if [[ -z "$identity" ]]; then
  exec cargo packager --release --formats app,dmg
fi

# cargo-packager reads macos.signing-identity only from its config, and --config replaces the
# Cargo.toml metadata, so assemble the resolved package config with the requested identity.
metadata="$(cargo metadata --locked --no-deps --format-version 1)"
package="$(jq -ec '.packages[] | select(.name == "pob-desktop")' <<<"$metadata")"
binaries_dir="$(jq -er '.target_directory' <<<"$metadata")/release"
config="$(jq -c --arg identity "$identity" --arg binaries "$binaries_dir" '
  .metadata.packager
  + {
      name: .name,
      version: .version,
      description: .description,
      binaries: [.targets[] | select(.kind | index("bin")) | {path: .name, main: true}],
      binariesDir: $binaries
    }
  | .macos["signing-identity"] = $identity
' <<<"$package")"

cd crates/pob-desktop
exec cargo packager --config "$config" --formats app,dmg
