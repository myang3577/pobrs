#!/usr/bin/env bash
# Makes the data patches of a release: for each of the last releases with other data, an archive
# with the files of data/ that changed since then. An updater with that data downloads the patch
# in place of the whole data part.
#
# Run it in a checkout of the release. It reads the content IDs of the older releases from their
# latest.json, and the changed files from Git. A patch holds the changed and the new files,
# data/.content-id, and data/.removed, which lists the removed files, one path on each line.
#
# It writes <dist-dir>/pobrs_<version>_data_from_<old-version>.tar.gz for each patch, and
# <dist-dir>/data_patches.json with the asset_name and from_content_id of each.
#
# Usage: tools/package/data_patches.sh <dist-dir> <owner/repo> <tag>
set -euo pipefail

if [[ $# -ne 3 ]]; then
  echo "usage: $0 <dist-dir> <owner/repo> <tag>" >&2
  exit 2
fi
dist="$1"
repo="$2"
tag="$3"
version="${tag#v}"
data_part="$dist/pobrs_${version}_data.tar.gz"
max_releases=5

work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT

tar -xzf "$data_part" -C "$work"
content_id="$(tr -d '\r\n' <"$work/data/.content-id")"
data_size="$(wc -c <"$data_part")"

tags="$(gh release list --repo "$repo" --exclude-drafts --exclude-pre-releases --limit 100 \
  --json tagName --jq '.[].tagName')"
older="$(printf '%s\n' "$tags" "$tag" | sort -uV | awk -v tag="$tag" '$0 == tag { exit } 1' \
  | tail -n "$max_releases" | sort -rV)"

patches='[]'
seen=" $content_id "
for old in $older; do
  assets="$(gh release view "$old" --repo "$repo" --json assets --jq '.assets[].name')"
  if ! grep -Fxq latest.json <<<"$assets"; then
    echo "$old: no latest.json, skipped"
    continue
  fi
  gh release download "$old" --repo "$repo" --pattern latest.json --output "$work/old.json" \
    --clobber
  from="$(jq -r '.platforms["darwin-aarch64"].parts.data.content_id // empty' "$work/old.json")"
  if [[ -z "$from" || "$seen" == *" $from "* ]]; then
    echo "$old: needs no patch of its own"
    continue
  fi
  seen+="$from "

  if ! git rev-parse --quiet --verify "refs/tags/$old^{commit}" >/dev/null; then
    git fetch --quiet --depth=1 --filter=blob:none origin "refs/tags/$old:refs/tags/$old"
  fi
  git -c core.quotePath=false diff --name-only --no-renames --diff-filter=D "$old" HEAD -- data \
    >"$work/data/.removed"
  {
    printf 'data/.removed\0data/.content-id\0'
    git diff -z --name-only --no-renames --diff-filter=d "$old" HEAD -- data
  } >"$work/files"

  name="pobrs_${version}_data_from_${old#v}.tar.gz"
  COPYFILE_DISABLE=1 tar -C "$work" -czf "$dist/$name" --null -T "$work/files"
  size="$(wc -c <"$dist/$name")"
  if ((size * 2 > data_size)); then
    echo "$old: the patch has more than half the size of the data part, skipped"
    rm "$dist/$name"
    continue
  fi
  echo "$old: $name, $((size)) bytes"
  patches="$(jq --arg name "$name" --arg from "$from" \
    '. + [{asset_name: $name, from_content_id: $from}]' <<<"$patches")"
done
printf '%s\n' "$patches" >"$dist/data_patches.json"
