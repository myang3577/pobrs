#!/usr/bin/env bash
# Tests data_content_id.sh with small data folders. The release jobs run it on macOS and on
# Windows (Git Bash), so a known ID here is the same ID on both platforms.
set -euo pipefail

script="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/data_content_id.sh"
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

# Writes the fixed folder. Byte order and a locale order sort these names differently
# ("B" < "_" < "a" in byte order, "_" < "a" < "B" in en_US).
make_data() {
  local dir="$1"
  mkdir -p "$dir/assets/tree" "$dir/B"
  printf 'one\n' >"$dir/a.json"
  printf 'two\n' >"$dir/B/c.json"
  printf 'three\n' >"$dir/assets/tree/x y.png"
  printf 'four\n' >"$dir/_z.json"
  printf 'five\n' >"$dir/a-b.json"
}

known_id=dd7f0e8579ba0af37d7c09473eaf2b8eb685eb3f993f0da5412ab2e96c7198ed

data="$root/data"
make_data "$data"
check "fixed folder gives the known ID" "$known_id" "$("$script" "$data")"
check "marker holds the ID" "$known_id" "$(cat "$data/.content-id")"
check "marker is excluded" "$known_id" "$("$script" "$data")"

for locale in en_US.UTF-8 C.UTF-8; do
  check "ID does not depend on LC_ALL=$locale" "$known_id" \
    "$(LC_ALL="$locale" LANG="$locale" "$script" "$data" 2>/dev/null)"
done

reversed="$root/reversed"
mkdir -p "$reversed"
# Creates the files in another order, so the directory order differs too.
printf 'five\n' >"$reversed/a-b.json"
printf 'four\n' >"$reversed/_z.json"
mkdir -p "$reversed/assets/tree" "$reversed/B"
printf 'three\n' >"$reversed/assets/tree/x y.png"
printf 'two\n' >"$reversed/B/c.json"
printf 'one\n' >"$reversed/a.json"
check "ID does not depend on the creation order" "$known_id" "$("$script" "$reversed")"

changed="$root/changed"
make_data "$changed"
printf 'ONE\n' >"$changed/a.json"
changed_id="$("$script" "$changed")"
if [[ "$changed_id" =~ ^[0-9a-f]{64}$ && "$changed_id" != "$known_id" ]]; then
  echo "ok: changed file gives a new ID"
else
  echo "FAIL: changed file gives a new ID: got $changed_id"
  failures=$((failures + 1))
fi

moved="$root/moved"
make_data "$moved"
mv "$moved/a.json" "$moved/B/a.json"
moved_id="$("$script" "$moved")"
if [[ "$moved_id" != "$known_id" && "$moved_id" != "$changed_id" ]]; then
  echo "ok: moved file gives a new ID"
else
  echo "FAIL: moved file gives a new ID: got $moved_id"
  failures=$((failures + 1))
fi

empty="$root/empty"
mkdir -p "$empty"
if "$script" "$empty" >/dev/null 2>&1; then
  echo "FAIL: empty folder is an error"
  failures=$((failures + 1))
else
  echo "ok: empty folder is an error"
fi

if [[ "$failures" -ne 0 ]]; then
  echo "$failures check(s) failed" >&2
  exit 1
fi
