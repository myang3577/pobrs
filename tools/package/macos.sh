#!/usr/bin/env bash
# Packages pobrs for macOS. cargo-packager builds and signs pobrs.app. dmgbuild then makes the
# drag-to-Applications disk image from crates/pob-desktop/packaging/dmg/settings.json.
#
# Without a signing identity, pobrs.app gets the ad-hoc identity of crates/pob-desktop/Cargo.toml
# and the .dmg stays unsigned. With an identity, both are signed with it. If APPLE_CERTIFICATE (a
# base64 .p12) and APPLE_CERTIFICATE_PASSWORD are set, the certificate comes from them through a
# temporary keychain; otherwise it must be in the keychain search list.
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

if [[ -z "$identity" ]]; then
  exit 0
fi

keychain_args=()
if [[ -n "${APPLE_CERTIFICATE:-}" ]]; then
  if [[ -z "${APPLE_CERTIFICATE_PASSWORD:-}" ]]; then
    echo "APPLE_CERTIFICATE is set without APPLE_CERTIFICATE_PASSWORD" >&2
    exit 1
  fi
  # Import the certificate into a temporary keychain, as cargo-packager does for the app.
  original_keychains=()
  while IFS= read -r line; do
    line="${line#"${line%%[![:space:]]*}"}"
    line="${line#\"}"
    original_keychains+=("${line%\"}")
  done < <(security list-keychains -d user)
  work="$(mktemp -d)"
  keychain="$work/dmg-signing.keychain-db"
  cleanup() {
    security list-keychains -d user -s ${original_keychains[@]+"${original_keychains[@]}"} || true
    security delete-keychain "$keychain" 2>/dev/null || true
    rm -rf "$work"
  }
  trap cleanup EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM

  password="$(uuidgen)"
  printf '%s' "$APPLE_CERTIFICATE" >"$work/certificate.p12.base64"
  base64 --decode -i "$work/certificate.p12.base64" -o "$work/certificate.p12"
  security create-keychain -p "$password" "$keychain"
  security set-keychain-settings -t 3600 -u "$keychain"
  security unlock-keychain -p "$password" "$keychain"
  security import "$work/certificate.p12" -k "$keychain" -P "$APPLE_CERTIFICATE_PASSWORD" \
    -T /usr/bin/codesign >/dev/null
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" \
    "$keychain" >/dev/null
  security list-keychains -d user -s ${original_keychains[@]+"${original_keychains[@]}"} "$keychain"
  keychain_args=(--keychain "$keychain")
fi

codesign --force --sign "$identity" ${keychain_args[@]+"${keychain_args[@]}"} --timestamp "$dmg"
