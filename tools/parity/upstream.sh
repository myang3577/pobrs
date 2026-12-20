# shellcheck shell=bash
# Helpers for parity scripts that run against pinned upstream checkouts and Docker. Source this
# file; it also sources tools/data-gen/pins.sh.

PARITY_UPSTREAM_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source-path=SCRIPTDIR/../data-gen
source "$PARITY_UPSTREAM_DIR/../data-gen/pins.sh"

# Fails unless the checkout is clean and its HEAD is the pinned commit of the section.
check_pinned_checkout() {
  local section="$1" repo="$2" pinned head
  pinned="$(read_pin "$section" commit)"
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

# Builds the Lua parity Docker image from an upstream checkout's Dockerfile if not present.
ensure_parity_image() {
  local image="$1" repo="$2"
  if ! docker image inspect "$image" >/dev/null 2>&1; then
    echo "Building Docker image $image from $repo/Dockerfile..." >&2
    docker build -t "$image" -f "$repo/Dockerfile" "$repo"
  fi
}
