#!/usr/bin/env bash
# Tests update_manifest.sh with small stand-in release assets.
set -euo pipefail

package_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
script="$package_dir/update_manifest.sh"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT

failures=0

check() {
  local name="$1" expected="$2" actual="$3"
  if [[ "$actual" == "$expected" ]]; then
    echo "ok: $name"
  else
    echo "FAIL: $name: expected $expected, got $actual"
    failures=$((failures + 1))
  fi
}

check_fails() {
  local name="$1"
  shift
  if "$@" >/dev/null 2>&1; then
    echo "FAIL: $name: expected an error"
    failures=$((failures + 1))
  else
    echo "ok: $name"
  fi
}

dist="$root/dist"
mkdir -p "$dist" "$root/parts/data/assets"
printf 'mac full' >"$dist/pobrs_1.2.3_aarch64.app.tar.gz"
printf 'mac program' >"$dist/pobrs_1.2.3_aarch64.program.tar.gz"
printf 'win full' >"$dist/pobrs_1.2.3_x64-setup.exe"
printf 'win program' >"$dist/pobrs_1.2.3_x64.program.tar.gz"
printf '{}\n' >"$root/parts/data/assets/a.json"
id="$("$package_dir/data_content_id.sh" "$root/parts/data")"
tar -C "$root/parts" -czf "$dist/pobrs_1.2.3_data.tar.gz" data
printf 'patch' >"$dist/pobrs_1.2.3_data_from_1.2.2.tar.gz"
old_id=1111111111111111111111111111111111111111111111111111111111111111
jq -n --arg id "$old_id" \
  '[{asset_name: "pobrs_1.2.3_data_from_1.2.2.tar.gz", from_content_id: $id}]' \
  >"$dist/data_patches.json"

manifest="$("$script" "$dist" owner/pobrs v1.2.3 "$id" "$id")"
field() { jq -r "$1" <<<"$manifest"; }
base=https://github.com/owner/pobrs/releases/download/v1.2.3

check "version" 1.2.3 "$(field .version)"
check "notes_url" https://github.com/owner/pobrs/releases/tag/v1.2.3 "$(field .notes_url)"
check "macOS full payload name" pobrs_1.2.3_aarch64.app.tar.gz \
  "$(field '.platforms."darwin-aarch64".asset_name')"
check "macOS full payload url" "$base/pobrs_1.2.3_aarch64.app.tar.gz" \
  "$(field '.platforms."darwin-aarch64".url')"
check "macOS full payload size" 8 "$(field '.platforms."darwin-aarch64".size')"
check "macOS full payload sha256" \
  "$(printf 'mac full' | shasum -a 256 | cut -c1-64)" \
  "$(field '.platforms."darwin-aarch64".sha256')"
check "macOS program part" \
  "pobrs_1.2.3_aarch64.program.tar.gz $base/pobrs_1.2.3_aarch64.program.tar.gz 11" \
  "$(field '.platforms."darwin-aarch64".parts.program | "\(.asset_name) \(.url) \(.size)"')"
check "Windows full payload" "pobrs_1.2.3_x64-setup.exe $base/pobrs_1.2.3_x64-setup.exe 8" \
  "$(field '.platforms."windows-x86_64" | "\(.asset_name) \(.url) \(.size)"')"
check "Windows program part sha256" \
  "$(printf 'win program' | shasum -a 256 | cut -c1-64)" \
  "$(field '.platforms."windows-x86_64".parts.program.sha256')"
check "data part content_id" "$id" "$(field '.platforms."darwin-aarch64".parts.data.content_id')"
check "data part url" "$base/pobrs_1.2.3_data.tar.gz" \
  "$(field '.platforms."darwin-aarch64".parts.data.url')"
check "data patch" \
  "pobrs_1.2.3_data_from_1.2.2.tar.gz $base/pobrs_1.2.3_data_from_1.2.2.tar.gz 5 $old_id" \
  "$(field '.platforms."darwin-aarch64".parts.data.patches[] | "\(.asset_name) \(.url) \(.size) \(.from_content_id)"')"
check "one data part for both platforms" true \
  "$(field '.platforms."darwin-aarch64".parts.data == .platforms."windows-x86_64".parts.data')"
check "fields of each part" \
  "asset_name content_id patches sha256 size url|asset_name sha256 size url" \
  "$(field '.platforms."darwin-aarch64".parts | "\(.data | keys | join(" "))|\(.program | keys | join(" "))"')"

check_fails "different build job content ID" "$script" "$dist" owner/pobrs v1.2.3 "$id" \
  0000000000000000000000000000000000000000000000000000000000000000
check_fails "tag without v" "$script" "$dist" owner/pobrs 1.2.3 "$id"
check_fails "asset of another version" "$script" "$dist" owner/pobrs v1.2.4 "$id"
mv "$dist/pobrs_1.2.3_data_from_1.2.2.tar.gz" "$root/patch"
check_fails "missing data patch" "$script" "$dist" owner/pobrs v1.2.3 "$id"
mv "$root/patch" "$dist/pobrs_1.2.3_data_from_1.2.2.tar.gz"
mv "$dist/data_patches.json" "$root/list"
check_fails "missing list of the data patches" "$script" "$dist" owner/pobrs v1.2.3 "$id"
mv "$root/list" "$dist/data_patches.json"
rm "$dist/pobrs_1.2.3_x64.program.tar.gz"
check_fails "missing Windows program part" "$script" "$dist" owner/pobrs v1.2.3 "$id"

if [[ "$failures" -ne 0 ]]; then
  echo "$failures check(s) failed" >&2
  exit 1
fi
