#!/usr/bin/env bash
# Compares tables extracted directly from local game files against upstream's exported Lua tables
# at the same pinned game patch, checked against the shrink-only ledger in
# `crates/pob-data-gen/ledger/`.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
# shellcheck source-path=SCRIPTDIR
source "$SCRIPT_DIR/pins.sh"

IMAGE="pobrs-lua-parity:latest"
LEDGER_DIR="$REPO_ROOT/crates/pob-data-gen/ledger"
SUPPORT="$HOME/Library/Application Support"
POE1_INSTALL="${POE1_INSTALL:-$SUPPORT/Path of Exile/Content.ggpk}"
POE2_INSTALL="${POE2_INSTALL:-$SUPPORT/Path of Exile 2/Content.ggpk}"

find_pinned_repo() {
  local game="$1" env_path="$2" repo_name="$3"
  local pinned short_sha main_parent candidate
  pinned="$(read_pin "$game" commit)"
  short_sha="${pinned:0:7}"
  main_parent="$(dirname "$(dirname "$(git -C "$REPO_ROOT" rev-parse --path-format=absolute --git-common-dir)")")"
  for candidate in \
    "$env_path" \
    "$HOME/agent-worktrees/$repo_name/pin-$short_sha" \
    "$main_parent/$repo_name"; do
    if [[ -n "$candidate" && -d "$candidate/.git" || -f "$candidate/.git" ]]; then
      if [[ "$(git -C "$candidate" rev-parse HEAD 2>/dev/null || true)" == "$pinned" ]]; then
        echo "$candidate"
        return 0
      fi
    fi
  done
  return 1
}

POB1_REPO="$(find_pinned_repo poe1 "${POB1_DIR:-}" PathOfBuilding || true)"
POB2_REPO="$(find_pinned_repo poe2 "${POB2_DIR:-}" PathOfBuilding-PoE2 || true)"

if [[ -z "$POB2_REPO" ]]; then
  echo "ERROR: could not find PathOfBuilding-PoE2 at pinned commit $(read_pin poe2 commit) (set POB2_DIR)" >&2
  exit 1
fi

if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
  echo "ERROR: Docker image $IMAGE not found (build it from PathOfBuilding/Dockerfile)" >&2
  exit 1
fi

cargo build --quiet --locked --profile parity -p pob-data-gen --features game-files
DATA_GEN_BIN="$REPO_ROOT/target/parity/pob-data-gen"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

check_game() {
  local game="$1" repo="$2" install="$3" allow_unfinished="$4"
  local client_build upstream_json err_file
  client_build="$(read_pin "$game" client_build)"
  check_pinned_checkout "$game" "$repo"
  upstream_json="$TMP_DIR/${game}-upstream-bases.json"
  err_file="$TMP_DIR/${game}-err.txt"

  docker run --rm \
    --network none \
    -u "$(id -u):$(id -g)" \
    -v "$repo:/pob:ro" \
    -v "$SCRIPT_DIR:/tools:ro" \
    -v "$TMP_DIR:/out:rw" \
    -w /pob/src \
    -e "POB_SRC=/pob/src" \
    -e "BASES_OUT=/out/${game}-upstream-bases.json" \
    "$IMAGE" \
    luajit /tools/export_upstream_bases.lua

  if "$DATA_GEN_BIN" data-parity "$game" "$install" "$repo/src/Export/spec.lua" \
    "$client_build" "$upstream_json" "$LEDGER_DIR" "$REPO_ROOT" 2>"$err_file"; then
    return 0
  fi
  if [[ "$allow_unfinished" == "true" ]] && grep -q "has not finished its update" "$err_file"; then
    echo "NOTE: $game skipped ($(cat "$err_file"))" >&2
    return 0
  fi
  cat "$err_file" >&2
  return 1
}

check_game poe2 "$POB2_REPO" "$POE2_INSTALL" false

if [[ -n "$POB1_REPO" && -e "$POE1_INSTALL" ]]; then
  check_game poe1 "$POB1_REPO" "$POE1_INSTALL" true
else
  echo "NOTE: poe1 skipped (install or pinned PathOfBuilding checkout unavailable)" >&2
fi
