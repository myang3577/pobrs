#!/usr/bin/env bash
# Tests data_patches.sh with a small Git repository and a stand-in for gh.
set -euo pipefail

package_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
script="$package_dir/data_patches.sh"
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

repo="$root/repo"
export RELEASES="$root/releases"
mkdir -p "$repo/data/assets" "$RELEASES" "$root/bin" "$root/dist"
git init --quiet "$repo"
cd "$repo"
git config user.name test
git config user.email test@example.com
git config commit.gpgsign false
printf '.content-id\n' >.gitignore

# Commits the data as <version>, tags it, and writes its latest.json.
release() {
  local id
  id="$("$package_dir/data_content_id.sh" data)"
  git add -A
  git commit --quiet --allow-empty -m "$1"
  git tag "v$1"
  mkdir "$RELEASES/v$1"
  jq -n --arg id "$id" '{platforms: {"darwin-aarch64": {parts: {data: {content_id: $id}}}}}' \
    >"$RELEASES/v$1/latest.json"
  printf '%s\n' "$id"
}

# The large file keeps the patches below half the size of the data part.
head -c 20000 /dev/urandom >data/large.bin
printf 'old\n' >data/changed.json
printf 'gone\n' >"data/assets/Coward's Chains.webp"
release 0.2.0 >/dev/null
printf 'one\n' >data/changed.json
id_9="$(release 0.9.0)"
# A release without other data, and a release that failed before its assets.
release 0.9.1 >/dev/null
mkdir "$RELEASES/v0.9.2"
head -c 20000 /dev/urandom >data/large.bin
release 0.9.3 >/dev/null
printf 'two\n' >data/changed.json
rm "data/assets/Coward's Chains.webp"
printf 'new\n' >"data/assets/new x.webp"
head -c 20000 /dev/urandom >data/large.bin
git checkout --quiet v0.9.0 -- data/large.bin
id_10="$(release 0.10.0)"
release 0.11.0 >/dev/null
git checkout --quiet v0.10.0

cat >"$root/bin/gh" <<'GH'
#!/usr/bin/env bash
set -euo pipefail
case "$2" in
  list) ls "$RELEASES" ;;
  view) ls "$RELEASES/$3" ;;
  download)
    while [[ "$1" != --output ]]; do
      [[ "$1" == v* ]] && tag="$1"
      shift
    done
    cp "$RELEASES/$tag/latest.json" "$2"
    ;;
esac
GH
chmod +x "$root/bin/gh"

tar -czf "$root/dist/pobrs_0.10.0_data.tar.gz" data
PATH="$root/bin:$PATH" "$script" "$root/dist" owner/pobrs v0.10.0
patch="$root/dist/pobrs_0.10.0_data_from_0.9.1.tar.gz"

# 0.9.0 has the data of 0.9.1, 0.9.2 has no assets, 0.9.3 changed the large file, 0.2.0 is the
# fifth release before 0.10.0, and 0.11.0 is newer.
check "patches" \
  "pobrs_0.10.0_data_from_0.9.1.tar.gz $id_9|pobrs_0.10.0_data_from_0.2.0.tar.gz" \
  "$(jq -r '"\(.[0].asset_name) \(.[0].from_content_id)|\(.[1].asset_name)"' \
    "$root/dist/data_patches.json")"
check "no patch as large as the data" 2 "$(jq length "$root/dist/data_patches.json")"
check "files of a patch" \
  "data/.content-id data/.removed data/assets/new x.webp data/changed.json" \
  "$(mkdir "$root/list" && tar -C "$root/list" -xzf "$patch" && cd "$root/list" \
    && find data -type f | LC_ALL=C sort | paste -sd ' ' -)"
check "removed files" "data/assets/Coward's Chains.webp" "$(tar -xzOf "$patch" data/.removed)"

# The patch gives the data of the release.
git checkout --quiet v0.9.0
while IFS= read -r path; do
  rm "$path"
done < <(tar -xzOf "$patch" data/.removed)
tar -xzf "$patch"
rm data/.removed
check "patched data has the content ID" "$id_10" "$("$package_dir/data_content_id.sh" data)"

if [[ "$failures" -ne 0 ]]; then
  echo "$failures check(s) failed" >&2
  exit 1
fi
