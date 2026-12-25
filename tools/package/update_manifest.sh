#!/usr/bin/env bash
# Prints the update feed latest.json for the release assets in <dist-dir>. Each platform has the
# full payload (asset_name, url, sha256, size) for clients without the update parts, and the
# update parts: its program part and the shared data part with its content ID. The content ID
# comes from data/.content-id in the data part, and each given build job ID must be equal to it.
# The data part lists the patches of <dist-dir>/data_patches.json, which data_patches.sh writes.
#
# Usage: tools/package/update_manifest.sh <dist-dir> <owner/repo> <tag> <content-id>...
set -euo pipefail

if [[ $# -lt 4 ]]; then
  echo "usage: $0 <dist-dir> <owner/repo> <tag> <content-id>..." >&2
  exit 2
fi
dist="$1"
repo="$2"
tag="$3"
shift 3

version="${tag#v}"
if [[ -z "$version" || "$version" == "$tag" ]]; then
  echo "Expected release tag starting with 'v' (for example v0.3.0), got: $tag" >&2
  exit 1
fi

if command -v sha256sum >/dev/null; then
  digest=(sha256sum)
else
  digest=(shasum -a 256)
fi

# Prints the path of the asset <name> in <dist>, or fails when it is missing.
one_asset() {
  local name="$1" path="$dist/$1"
  if [[ ! -f "$path" ]]; then
    echo "Expected $name in $dist, found:" >&2
    ls -la "$dist" >&2
    exit 1
  fi
  printf '%s\n' "$path"
}

# Prints the JSON object of the asset: asset_name, url, sha256, and size.
asset_json() {
  local path="$1" name sha256 size
  name="$(basename "$path")"
  sha256="$("${digest[@]}" "$path" | cut -c1-64)"
  size="$(wc -c <"$path" | tr -d ' ')"
  jq -n \
    --arg name "$name" \
    --arg url "https://github.com/${repo}/releases/download/${tag}/${name}" \
    --arg sha256 "$sha256" \
    --argjson size "$size" \
    '{asset_name: $name, url: $url, sha256: $sha256, size: $size}'
}

mac_full="$(one_asset "pobrs_${version}_aarch64.app.tar.gz")"
mac_program="$(one_asset "pobrs_${version}_aarch64.program.tar.gz")"
win_full="$(one_asset "pobrs_${version}_x64-setup.exe")"
win_program="$(one_asset "pobrs_${version}_x64.program.tar.gz")"
data="$(one_asset "pobrs_${version}_data.tar.gz")"

content_id="$(tar -xzOf "$data" data/.content-id | tr -d '\r\n')"
if [[ ! "$content_id" =~ ^[0-9a-f]{64}$ ]]; then
  echo "Expected a 64-digit hex data/.content-id in $data, got: $content_id" >&2
  exit 1
fi
for job_id in "$@"; do
  if [[ "$job_id" != "$content_id" ]]; then
    echo "Build job content ID $job_id differs from data/.content-id $content_id" >&2
    exit 1
  fi
done

patches_file="$(one_asset data_patches.json)"
patches='[]'
while IFS=$'\t' read -r name from; do
  patch="$(asset_json "$(one_asset "$name")")"
  patches="$(jq --argjson patch "$patch" --arg from "$from" \
    '. + [$patch + {from_content_id: $from}]' <<<"$patches")"
done < <(jq -r '.[] | [.asset_name, .from_content_id] | @tsv' "$patches_file")

data_json="$(asset_json "$data" | jq --arg content_id "$content_id" --argjson patches "$patches" \
  '. + {content_id: $content_id, patches: $patches}')"

jq -n \
  --arg version "$version" \
  --arg pub_date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
  --arg notes_url "https://github.com/${repo}/releases/tag/${tag}" \
  --argjson mac_full "$(asset_json "$mac_full")" \
  --argjson mac_program "$(asset_json "$mac_program")" \
  --argjson win_full "$(asset_json "$win_full")" \
  --argjson win_program "$(asset_json "$win_program")" \
  --argjson data "$data_json" \
  '{
    version: $version,
    pub_date: $pub_date,
    notes_url: $notes_url,
    platforms: {
      "darwin-aarch64": ($mac_full + {parts: {program: $mac_program, data: $data}}),
      "windows-x86_64": ($win_full + {parts: {program: $win_program, data: $data}})
    }
  }'
