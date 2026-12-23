#!/usr/bin/env bash
# Packages pobrs for macOS. cargo-packager builds and signs pobrs.app. dmgbuild then makes the
# drag-to-Applications disk image from crates/pob-desktop/packaging/dmg/settings.json.
#
# pobrs.app is always an arm64 app, also when an Intel Mac builds it.
#
# Without a signing identity, pobrs.app gets the ad-hoc identity `-`. If APPLE_CERTIFICATE (a base64
# .p12) and APPLE_CERTIFICATE_PASSWORD are set, the certificate of the identity comes from them
# through a temporary keychain. The .dmg stays unsigned: Gatekeeper blocks a signed disk image that
# Apple has not notarized, and it checks the app inside when the user opens it.
#
# Usage: tools/package/macos.sh [signing-identity]
set -euo pipefail

if [[ $# -gt 1 ]]; then
  echo "usage: $0 [signing-identity]" >&2
  exit 2
fi
identity="${1:--}"
target=aarch64-apple-darwin

cd "$(dirname "$0")/../.."

metadata="$(cargo metadata --locked --no-deps --format-version 1)"
package="$(jq -ec '.packages[] | select(.name == "pob-desktop")' <<<"$metadata")"
version="$(jq -er '.version' <<<"$package")"
# The out-dir of crates/pob-desktop/Cargo.toml and the app path of the dmgbuild settings.
dmg="target/release/bundle/pobrs_${version}_aarch64.dmg"

# --config replaces the Cargo.toml metadata, so assemble the resolved package config.
binaries_dir="$(jq -er '.target_directory' <<<"$metadata")/$target/release"
config="$(jq -c --arg identity "$identity" --arg binaries "$binaries_dir" --arg target "$target" '
  .metadata.packager
  + {
      name: .name,
      version: .version,
      description: .description,
      "before-packaging-command":
        "cargo build -p pob-desktop --release --locked --target \($target)",
      binaries: [.targets[] | select(.kind | index("bin")) | {path: .name, main: true}],
      binariesDir: $binaries
    }
  | .macos["signing-identity"] = $identity
' <<<"$package")"
(cd crates/pob-desktop && cargo packager --config "$config" --formats app --target "$target")

rm -f "$dmg"
dmgbuild -s crates/pob-desktop/packaging/dmg/settings.json pobrs "$dmg"
