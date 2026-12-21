#!/usr/bin/env bash
# Packages pobrs for macOS. cargo-packager builds and signs pobrs.app. dmgbuild then makes the
# drag-to-Applications disk image from crates/pob-desktop/packaging/dmg/settings.json.
#
# Without a signing identity, pobrs.app gets the ad-hoc identity of crates/pob-desktop/Cargo.toml.
# With one, cargo-packager signs pobrs.app with it; if APPLE_CERTIFICATE (a base64 .p12) and
# APPLE_CERTIFICATE_PASSWORD are set, the certificate comes from them through a temporary keychain.
# The .dmg stays unsigned: Gatekeeper blocks a signed disk image that Apple has not notarized, and
# it checks the app inside when the user opens it.
#
# Usage: tools/package/macos.sh [signing-identity]
set -euo pipefail

if [[ $# -gt 1 ]]; then
  echo "usage: $0 [signing-identity]" >&2
  exit 2
fi
identity="${1:-}"

cd "$(dirname "$0")/../.."

metadata="$(cargo metadata --locked --no-deps --format-version 1)"
package="$(jq -ec '.packages[] | select(.name == "pob-desktop")' <<<"$metadata")"
version="$(jq -er '.version' <<<"$package")"
case "$(uname -m)" in
  arm64) arch=aarch64 ;;
  x86_64) arch=x64 ;;
  *)
    echo "Unsupported architecture: $(uname -m)" >&2
    exit 1
    ;;
esac
# The out-dir of crates/pob-desktop/Cargo.toml and the app path of the dmgbuild settings.
bundle_dir=target/release/bundle
dmg="$bundle_dir/pobrs_${version}_${arch}.dmg"

if [[ -z "$identity" ]]; then
  cargo packager --release --formats app
else
  # cargo-packager reads macos.signing-identity only from its config, and --config replaces the
  # Cargo.toml metadata, so assemble the resolved package config with the requested identity.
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
  (cd crates/pob-desktop && cargo packager --config "$config" --formats app)
fi

rm -f "$dmg"
dmgbuild -s crates/pob-desktop/packaging/dmg/settings.json pobrs "$dmg"
