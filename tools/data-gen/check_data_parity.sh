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

if [[ -z "$POB1_REPO" ]]; then
  echo "ERROR: could not find PathOfBuilding at pinned commit $(read_pin poe1 commit) (set POB1_DIR)" >&2
  exit 1
fi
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

export_reference() {
  local game="$1" repo="$2" table="$3"
  docker run --rm \
    --network none \
    -u "$(id -u):$(id -g)" \
    -v "$repo:/pob:ro" \
    -v "$SCRIPT_DIR:/tools:ro" \
    -v "$TMP_DIR:/out:rw" \
    -w /pob/src \
    -e 'LUA_PATH=/pob/runtime/lua/?.lua;;' \
    -e "POB_SRC=/pob/src" \
    -e "POB_GAME=$game" \
    -e "BASES_OUT=/out/$game-upstream-bases.json" \
    -e "MODS_OUT=/out/$game-upstream-mods.json" \
    -e "DATA_FILES_OUT=/out/$game-upstream-data-files" \
    -e "COSTS_OUT=/out/$game-upstream-costs.json" \
    -e "FLAVOUR_TEXT_OUT=/out/$game-upstream-flavour-text.json" \
    -e "ESSENCE_OUT=/out/$game-upstream-essence.json" \
    -e "LIQUID_EMOTIONS_OUT=/out/$game-upstream-liquid-emotions.json" \
    -e "STAT_DESCRIPTIONS_OUT=/out/$game-upstream-stat_descriptions.json" \
    -e "SKILL_DATA_DIR=${SKILL_DATA_DIR:-/pob/src/Data}" \
    -e "SKILLS_OUT=/out/$game-${SKILLS_SIDE:-upstream}-skills.json" \
    -e "MINIONS_OUT=/out/$game-upstream-minions.json" \
    -e "BOSS_SKILLS_OUT=/out/$game-upstream-boss-skills.json" \
    -e "OUT_DIR=/out" \
    "$IMAGE" \
    luajit "/tools/export_upstream_$table.lua"
}

# Exports constants-<game>.json of the pinned checkout to $TMP_DIR. The minion check reads its
# skill_stat_map from there, not from the committed data/, which is stale after a pin change until
# `task export:data` runs.
export_constants() {
  local game="$1" repo="$2" install="$3"
  local extracted="$TMP_DIR/$game-extracted-data-files"
  mkdir -p "$extracted"
  "$DATA_GEN_BIN" prepare-extracted-data-files "$game" "$PINS_FILE" "$install" "$extracted" || return 1
  docker run --rm \
    --network none \
    -u "$(id -u):$(id -g)" \
    -v "$repo:/pob:ro" \
    -v "$SCRIPT_DIR:/tools:ro" \
    -v "$TMP_DIR:/out:rw" \
    -w /pob/src \
    -e 'LUA_PATH=/pob/runtime/lua/?.lua;;' \
    -e "EXTRACTED_DIR=/out/$game-extracted-data-files" \
    -e "POB_GAME=$game" \
    -e "POB_COMMIT=$(git -C "$repo" rev-parse HEAD)" \
    -e "POB_SRC=/pob/src" \
    -e "CONSTANTS_OUT=/out/$game-constants.json" \
    "$IMAGE" \
    luajit /tools/export_constants.lua
}

check_game() {
  local game="$1" repo="$2" install="$3"
  local client_build status=0
  client_build="$(read_pin "$game" client_build)" || return 1
  check_pinned_checkout "$game" "$repo" || return 1

  if export_reference "$game" "$repo" bases; then
    "$DATA_GEN_BIN" data-parity "$game" "$install" "$client_build" \
      "$TMP_DIR/$game-upstream-bases.json" "$LEDGER_DIR" "$REPO_ROOT" || status=1
  else
    status=1
  fi

  mkdir -p "$TMP_DIR/$game-upstream-data-files"
  if export_reference "$game" "$repo" data_files; then
    "$DATA_GEN_BIN" data-parity-data-files "$game" "$install" "$client_build" \
      "$repo/src" "$TMP_DIR/$game-upstream-data-files" "$LEDGER_DIR" "$REPO_ROOT" || status=1
  else
    status=1
  fi

  if export_reference "$game" "$repo" mods &&
    "$DATA_GEN_BIN" export-mods "$game" "$install" "$client_build" "$TMP_DIR/$game-mods.json"; then
    "$DATA_GEN_BIN" data-parity-mods "$game" "$TMP_DIR/$game-mods.json" \
      "$TMP_DIR/$game-upstream-mods.json" "$LEDGER_DIR" "$REPO_ROOT" || status=1
  else
    status=1
  fi

  if export_reference "$game" "$repo" costs; then
    "$DATA_GEN_BIN" data-parity-costs "$game" "$install" "$client_build" \
      "$TMP_DIR/$game-upstream-costs.json" "$LEDGER_DIR" "$REPO_ROOT" || status=1
  else
    status=1
  fi

  if export_reference "$game" "$repo" flavour_text; then
    "$DATA_GEN_BIN" data-parity-flavour-text "$game" "$install" "$client_build" \
      "$TMP_DIR/$game-upstream-flavour-text.json" "$LEDGER_DIR" "$REPO_ROOT" || status=1
  else
    status=1
  fi

  if export_reference "$game" "$repo" essence; then
    "$DATA_GEN_BIN" data-parity-essence "$game" "$install" "$client_build" \
      "$TMP_DIR/$game-upstream-essence.json" "$LEDGER_DIR" "$REPO_ROOT" || status=1
  else
    status=1
  fi

  if [[ "$game" == "poe2" ]]; then
    if export_reference "$game" "$repo" liquid_emotions; then
      "$DATA_GEN_BIN" data-parity-liquid-emotions "$game" "$install" "$client_build" \
        "$TMP_DIR/$game-upstream-liquid-emotions.json" "$LEDGER_DIR" "$REPO_ROOT" || status=1
    else
      status=1
    fi
  fi

  if export_reference "$game" "$repo" stat_descriptions; then
    "$DATA_GEN_BIN" data-parity-stat-descriptions "$game" "$install" "$client_build" \
      "$TMP_DIR/$game-upstream-stat_descriptions.json" "$LEDGER_DIR" "$REPO_ROOT" || status=1
  else
    status=1
  fi

  # Both sides of the skills check go through the same encoder: upstream's Data folder, and the
  # files that export-skills writes from the game files with upstream's templates.
  if "$DATA_GEN_BIN" export-skills "$game" "$install" "$client_build" "$repo/src/Export/Skills" \
    "$TMP_DIR/$game-skills" >/dev/null &&
    export_reference "$game" "$repo" skills &&
    SKILL_DATA_DIR="/out/$game-skills" SKILLS_SIDE=extracted export_reference "$game" "$repo" skills; then
    "$DATA_GEN_BIN" data-parity-skills "$game" "$TMP_DIR/$game-extracted-skills.json" \
      "$TMP_DIR/$game-upstream-skills.json" "$LEDGER_DIR" "$REPO_ROOT" || status=1
  else
    status=1
  fi

  if export_constants "$game" "$repo" "$install" && export_reference "$game" "$repo" minions; then
    "$DATA_GEN_BIN" data-parity-minions "$game" "$install" "$client_build" \
      "$REPO_ROOT/data-src" "$TMP_DIR/$game-constants.json" \
      "$TMP_DIR/$game-upstream-minions.json" "$LEDGER_DIR" "$REPO_ROOT" || status=1
  else
    status=1
  fi

  if [[ "$game" == "poe1" ]]; then
    if export_reference "$game" "$repo" boss_skills; then
      "$DATA_GEN_BIN" data-parity-boss-skills "$game" "$install" "$client_build" \
        "$REPO_ROOT/data-src" "$TMP_DIR/$game-upstream-boss-skills.json" \
        "$LEDGER_DIR" "$REPO_ROOT" || status=1
    else
      status=1
    fi
  fi

  if export_reference "$game" "$repo" jewels; then
    local jewel_tables=(legion)
    if [[ "$game" == "poe1" ]]; then
      jewel_tables=(enchantments cluster_jewels crucible tattoos legion)
    fi
    for table in "${jewel_tables[@]}"; do
      "$DATA_GEN_BIN" "data-parity-${table//_/-}" "$game" "$install" "$client_build" \
        "$TMP_DIR/$game-upstream-$table.json" "$LEDGER_DIR" "$REPO_ROOT" || status=1
    done
  else
    status=1
  fi
  return "$status"
}

status=0
check_game poe1 "$POB1_REPO" "$POE1_INSTALL" || status=1
check_game poe2 "$POB2_REPO" "$POE2_INSTALL" || status=1
exit "$status"
