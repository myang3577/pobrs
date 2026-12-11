# shellcheck shell=bash
# Reads docs/upstream-pins.toml and checks upstream checkouts against it. Source this file.

PINS_FILE="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)/docs/upstream-pins.toml"

# Prints the value of a key in a section. An array prints as words. A missing key is an error.
read_pin() {
  local section="$1" key="$2" value
  value="$(awk -v sec="[$section]" -v key="$key" '
    $0 == sec { in_sec = 1; next }
    /^\[/ { in_sec = 0 }
    in_sec && $1 == key && $2 == "=" {
      sub(/^[^=]*=/, "")
      gsub(/[][",]/, " ")
      $1 = $1
      print
      exit
    }
  ' "$PINS_FILE")"
  if [[ -z "$value" ]]; then
    echo "ERROR: no '$key' for [$section] in $PINS_FILE" >&2
    return 1
  fi
  echo "$value"
}

# Fails unless the checkout is clean and its HEAD is the pinned commit of the game.
check_pinned_checkout() {
  local game="$1" repo="$2" pinned head
  pinned="$(read_pin "$game" commit)"
  head="$(git -C "$repo" rev-parse HEAD)"
  if [[ -n "$(git -C "$repo" status --porcelain)" ]]; then
    echo "ERROR: $repo has uncommitted changes" >&2
    return 1
  fi
  if [[ "$head" != "$pinned" ]]; then
    echo "ERROR: $repo HEAD ($head) does not match pin ($pinned) in $PINS_FILE" >&2
    return 1
  fi
}
