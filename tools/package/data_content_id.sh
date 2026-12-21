#!/usr/bin/env bash
# Writes the content ID of a data folder to <data-dir>/.content-id and prints it. The updater
# downloads the data update part only when the installed ID differs from the one in latest.json.
#
# The ID is the SHA-256 of the lines "<relative path> <file sha256>\n", one for each file, sorted
# in byte order. Paths use "/" and the marker .content-id itself is excluded. The marker holds the
# 64 lowercase hex digits and a newline. The macOS and Windows (Git Bash) release jobs must get the
# same ID, so the script does not depend on the locale or the platform path format.
#
# Usage: tools/package/data_content_id.sh <data-dir>
set -euo pipefail
export LC_ALL=C

if [[ $# -ne 1 ]]; then
  echo "usage: $0 <data-dir>" >&2
  exit 2
fi
data_dir="$1"
marker=.content-id

if [[ ! -d "$data_dir" ]]; then
  echo "Expected a data folder at $data_dir" >&2
  exit 1
fi

# Binary mode (-b) makes both tools print "<hash> *<path>" on every platform.
if command -v sha256sum >/dev/null; then
  digest=(sha256sum -b)
else
  digest=(shasum -a 256 -b)
fi

cd "$data_dir"

# A newline or a backslash in a path changes the output format of the digest tools.
if [[ -n "$(find . -type f \( -name $'*\n*' -o -name '*\\*' \) -print -quit)" ]]; then
  echo "Expected no file path with a newline or a backslash in $data_dir" >&2
  exit 1
fi
if [[ -z "$(find . -type f ! -path "./$marker" -print -quit)" ]]; then
  echo "Expected files in $data_dir" >&2
  exit 1
fi

# xargs -n keeps each command line below the Windows limit of 32,767 characters.
lines="$(
  find . -type f ! -path "./$marker" -print0 \
    | xargs -0 -n 200 "${digest[@]}" \
    | awk '
        substr($0, 65, 4) != " *./" { print "Unexpected digest line: " $0 > "/dev/stderr"; exit 1 }
        { print substr($0, 69) " " substr($0, 1, 64) }
      ' \
    | sort
)"

id="$(printf '%s\n' "$lines" | "${digest[@]}" | cut -c1-64)"
printf '%s\n' "$id" >"$marker"
printf '%s\n' "$id"
