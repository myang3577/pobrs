#!/usr/bin/env bash
# Compare upstream Path of Building under headless LuaJIT with the release `pobrs` engine.
#
# Both engines run the same real builds of the parity corpus. The upstream checkouts stay
# read-only. LuaJIT runs in the `pobrs-lua-parity` Docker image, like `tools/parity/capture.sh`.
# `pob-parity bench` runs natively. Peak memory of `pobrs` comes from `/usr/bin/time -l` (macOS).
# Docker on macOS runs a Linux VM, so the peak memory of LuaJIT comes from `VmHWM` inside it.
# shellcheck disable=SC2016 # Backticks in the report text are Markdown code, not command output.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
PINS_FILE="$REPO_ROOT/docs/upstream-pins.toml"
IMAGE="${POBRS_PARITY_IMAGE:-pobrs-lua-parity:latest}"
USAGE="Usage: $0 --corpus <pobrs-parity> --data <data_dir> --pob1 <PathOfBuilding> \\
  --pob2 <PathOfBuilding-PoE2> [--game poe1|poe2|all] [--iterations N] [--sweep-nodes M]"

CORPUS="" DATA="" POB1="" POB2="" GAME="all" ITERATIONS=3 SWEEP_NODES=50

while [[ $# -gt 0 ]]; do
  [[ $# -ge 2 ]] || {
    echo "$USAGE" >&2
    exit 2
  }
  case "$1" in
    --corpus) CORPUS="$2" ;;
    --data) DATA="$2" ;;
    --pob1) POB1="$2" ;;
    --pob2) POB2="$2" ;;
    --game) GAME="$2" ;;
    --iterations) ITERATIONS="$2" ;;
    --sweep-nodes) SWEEP_NODES="$2" ;;
    *)
      echo "$USAGE" >&2
      exit 2
      ;;
  esac
  shift 2
done

case "$GAME" in
  poe1) GAMES=(poe1) ;;
  poe2) GAMES=(poe2) ;;
  all) GAMES=(poe1 poe2) ;;
  *)
    echo "ERROR: --game must be poe1, poe2 or all" >&2
    exit 2
    ;;
esac
[[ "$(uname -s)" == "Darwin" ]] || {
  echo "ERROR: this script needs macOS (/usr/bin/time -l)" >&2
  exit 1
}
[[ -n "$CORPUS" && -n "$DATA" ]] || {
  echo "$USAGE" >&2
  exit 2
}
CORPUS="$(cd "$CORPUS" && pwd)"
DATA="$(cd "$DATA" && pwd)"

for count in "$ITERATIONS" "$SWEEP_NODES"; do
  [[ "$count" =~ ^[1-9][0-9]*$ ]] || {
    echo "ERROR: --iterations and --sweep-nodes must be positive integers, got '$count'" >&2
    exit 2
  }
done

WORK="$(mktemp -d)"
# Shows the tail of each log of a failed run before the temp directory goes away.
cleanup() {
  local status=$? log
  if [[ $status -ne 0 ]]; then
    for log in "$WORK"/*.log "$WORK"/*.time; do
      [[ -s "$log" ]] || continue
      echo "--- tail of ${log##*/} ---" >&2
      tail -n 20 "$log" >&2
    done
  fi
  rm -rf "$WORK"
  exit "$status"
}
trap cleanup EXIT

pob_repo() {
  local dir
  if [[ "$1" == poe1 ]]; then dir="$POB1"; else dir="$POB2"; fi
  [[ -n "$dir" ]] || {
    echo "ERROR: --pob1 and --pob2 are required for $1" >&2
    exit 2
  }
  (cd "$dir" && pwd)
}

warn_if_unpinned() {
  local game="$1" repo="$2" commit pinned
  commit="$(git -C "$repo" rev-parse HEAD)"
  pinned="$(awk -v sec="[$game]" '
    $0 == sec { in_sec = 1; next }
    /^\[/ { in_sec = 0 }
    in_sec && /^commit = / { gsub(/"/, "", $3); print $3; exit }
  ' "$PINS_FILE")"
  if [[ -n "$pinned" && "$commit" != "$pinned" ]]; then
    echo "WARNING: $repo HEAD ($commit) does not match pin ($pinned)" >&2
  fi
  if [[ -n "$(git -C "$repo" status --porcelain)" ]]; then
    echo "WARNING: $repo has uncommitted changes" >&2
  fi
  echo "$commit"
}

# Value of `key` in the `BENCH<TAB>key<TAB>value` lines of the LuaJIT harness.
lua_val() {
  awk -F'\t' -v key="$2" '$1 == "BENCH" && $2 == key { print $3 }' "$WORK/lua-$1.txt"
}

# Cell `col` (1-based, after the game label), optionally matching a workload in column 1.
pobrs_cell() {
  awk -F'|' -v heading="$2" -v col="$3" -v workload="${4:-}" '
    /^## / { in_section = index($0, heading) > 0; next }
    in_section && /^\| PoE/ && (workload == "" || $3 == " " workload " ") {
      cell = $(col + 2)
      gsub(/^ +| +$/, "", cell)
      print cell
      exit
    }
  ' "$WORK/pobrs-$1.md"
}

# Prints `a / b` with an `x` and three significant digits.
ratio() {
  awk -v a="$1" -v b="$2" 'BEGIN {
    if (a + 0 <= 0 || b + 0 <= 0) print "-"
    else if (a / b < 100) printf "%.3gx", a / b
    else printf "%.0fx", a / b
  }'
}

num() {
  awk -v v="$1" -v digits="${2:-2}" 'BEGIN { printf "%.*f", digits, v }'
}

file_size_mb() {
  [[ -f "$1" ]] && awk -v bytes="$(stat -f%z "$1")" 'BEGIN { printf "%.1f", bytes / 1048576 }'
}

run_lua() {
  local game="$1" repo="$2" xml_dir="$3"
  docker run --rm --network none \
    -v "$repo:/pob:ro" -v "$SCRIPT_DIR:/tools:ro" -v "$xml_dir:/in:ro" \
    -w /pob/src -e CI=true \
    -e "LUA_PATH=/pob/runtime/lua/?.lua;/pob/runtime/lua/?/init.lua;./?.lua;;" \
    -e "POB_GAME=$game" -e BENCH_IN_DIR=/in -e "BENCH_ITERATIONS=$ITERATIONS" \
    -e "BENCH_SWEEP_NODES=$SWEEP_NODES" "$IMAGE" luajit /tools/bench_pob_lua.lua \
    >"$WORK/lua-$game.txt" 2>"$WORK/lua-$game.log"
}

# Runs `pob-parity bench` on the builds that LuaJIT loaded, so both engines see the same builds.
run_pobrs() {
  local game="$1" id corpus
  corpus="$WORK/corpus-$game"
  mkdir -p "$corpus/$game/builds"
  IFS=',' read -r -a ids <<<"$(lua_val "$game" valid)"
  [[ ${#ids[@]} -gt 0 ]] || {
    echo "ERROR: LuaJIT loaded no valid $game builds from $CORPUS/$game/builds" >&2
    exit 1
  }
  for id in "${ids[@]}"; do
    ln -s "$CORPUS/$game/builds/$id.xml" "$corpus/$game/builds/$id.xml"
  done
  /usr/bin/time -l "$REPO_ROOT/target/release/pob-parity" bench --corpus "$corpus" --data "$DATA" \
    --game "$game" --iterations "$ITERATIONS" --sweep-nodes "$SWEEP_NODES" --interactive \
    >"$WORK/pobrs-$game.md" 2>"$WORK/pobrs-$game.time"
}

same_value() {
  if [[ -z "$2" || "$2" != "$3" ]]; then
    printf 'ERROR: %s differs (LuaJIT %s, pobrs %s)\n' "$1" "$2" "$3" >&2
    return 1
  fi
}

check_comparison() {
  local game="$1" jewel prefix pass
  same_value "$game build count" "$(num "$(lua_val "$game" builds)" 0)" \
    "$(pobrs_cell "$game" "Batch throughput" 1)"
  same_value "$game interactive build" "$(lua_val "$game" interactive_build)" \
    "$(pobrs_cell "$game" "Interactive workloads" 2 "Node power heatmap")"
  if [[ "$game" == poe1 ]]; then
    same_value "timeless socket" "$(num "$(lua_val "$game" timeless_socket)" 0)" \
      "$(pobrs_cell "$game" "Timeless seed finder" 2 "Lethal Pride cold")"
    for jewel in "Lethal Pride" "Glorious Vanity"; do
      if [[ "$jewel" == "Lethal Pride" ]]; then prefix=timeless_lp; else prefix=timeless_gv; fi
      same_value "$jewel filter" "$(printf '`%s`' "$(lua_val "$game" "${prefix}_mod")")" \
        "$(pobrs_cell "$game" "Timeless seed finder" 3 "$jewel cold")"
      for pass in cold warm; do
        same_value "$jewel $pass seeds" "$(num "$(lua_val "$game" "${prefix}_seeds")" 0)" \
          "$(pobrs_cell "$game" "Timeless seed finder" 4 "$jewel $pass")"
        same_value "$jewel $pass matches" "$(num "$(lua_val "$game" "${prefix}_matches")" 0)" \
          "$(pobrs_cell "$game" "Timeless seed finder" 5 "$jewel $pass")"
      done
    done
  fi
}

stat_row() {
  local label="$1" prefix="$2" game="$3"
  printf '| %s | %s | %s | %s | %s | %s | %s |\n' "$label" "$(num "$(lua_val "$game" "${prefix}_n")" 0)" \
    "$(num "$(lua_val "$game" "${prefix}_min")")" "$(num "$(lua_val "$game" "${prefix}_p50")")" \
    "$(num "$(lua_val "$game" "${prefix}_mean")")" "$(num "$(lua_val "$game" "${prefix}_p95")")" \
    "$(num "$(lua_val "$game" "${prefix}_max")")"
}

pobrs_stat_row() {
  local game="$1" heading="Single-build" cells=() col
  for col in 1 2 3 4 5 6; do
    cells+=("$(pobrs_cell "$game" "$heading" "$col")")
  done
  printf '| pobrs `evaluate_build` (full, from parsed build) | %s | %s | %s | %s | %s | %s |\n' \
    "${cells[@]}"
}

report_core() {
  local game="$1" commit="$2" label rss_lua rss_pobrs
  label="$(awk -v g="$game" 'BEGIN { print (g == "poe1") ? "PoE 1" : "PoE 2" }')"
  rss_lua="$(awk -v kb="$(lua_val "$game" peak_rss_kb)" 'BEGIN { print kb / 1024 }')"
  rss_pobrs="$(awk '/maximum resident set size/ { print $1 / 1048576 }' "$WORK/pobrs-$game.time")"
  local startup_lua startup_pobrs batch_lua batch_pobrs
  startup_lua="$(lua_val "$game" startup_ms)"
  startup_pobrs="$(pobrs_cell "$game" "Cold data load" 4)"
  batch_lua="$(awk -v n="$(lua_val "$game" builds)" -v ms="$(lua_val "$game" pass_ms)" \
    'BEGIN { print n * 1000 / ms }')"
  batch_pobrs="$(pobrs_cell "$game" "Batch throughput" 3)"
  printf '\n## %s\n\nUpstream commit `%s`. Builds measured: %s. Interactive build: `%s`.\n\n### Core engine\n' \
    "$label" "${commit:0:12}" "$(pobrs_cell "$game" "Batch throughput" 1)" \
    "$(lua_val "$game" interactive_build)"
  printf '\n| Metric | Upstream LuaJIT | pobrs release | pobrs speedup |\n|---|---:|---:|---:|\n'
  printf '| Cold startup / data load (ms) | %s | %s | %s |\n' "$(num "$startup_lua")" \
    "$startup_pobrs" "$(ratio "$startup_lua" "$startup_pobrs")"
  printf '| Batch throughput (builds/s) | %s | %s | %s |\n' "$(num "$batch_lua" 1)" \
    "$batch_pobrs" "$(ratio "$batch_pobrs" "$batch_lua")"
  printf '| Full-suite peak RSS (MiB) | %s | %s | %s |\n' "$(num "$rss_lua" 1)" "$(num "$rss_pobrs" 1)" \
    "$(ratio "$rss_lua" "$rss_pobrs")"
  printf '\n| Single-build recalculation (ms) | Samples | Min | p50 | Mean | p95 | Max |\n'
  printf '|---|---:|---:|---:|---:|---:|---:|\n'
  stat_row 'LuaJIT `loadBuildFromXML` (full, from XML)' load_calc "$game"
  stat_row 'LuaJIT `calcs.buildOutput` MAIN (warm, build loaded)' main "$game"
  stat_row 'LuaJIT `calcsTab:BuildOutput()` MAIN + CALCS (warm)' build_output "$game"
  pobrs_stat_row "$game"
}

unit_rate() {
  awk -v a="$1" -v b="$2" 'BEGIN { if (b + 0 > 0) printf "%.4f", a / b; else print "-" }'
}

interactive_row() {
  local label="$1" lua_nodes="$2" lua_ms="$3" rust_nodes="$4" rust_ms="$5" lua_rate rust_rate
  lua_rate="$(unit_rate "$lua_ms" "$lua_nodes")"
  rust_rate="$(unit_rate "$rust_ms" "$rust_nodes")"
  printf '| %s | %s | %s | %s | %s | %s | %s | %s |\n' "$label" \
    "$(num "$lua_nodes" 0)" "$(num "$lua_ms")" "$lua_rate" "$rust_nodes" "$rust_ms" "$rust_rate" \
    "$(ratio "$lua_rate" "$rust_rate")"
}

report_interactive() {
  local game="$1" heading workload label prefix
  printf '\n### Interactive workloads\n\n'
  printf '| Workload | LuaJIT nodes | LuaJIT ms | LuaJIT ms/node | pobrs nodes | pobrs ms | pobrs ms/node | Per-node speedup |\n'
  printf '|---|---:|---:|---:|---:|---:|---:|---:|\n'
  for heading in "Passive node preview sweep" "Desktop hover sweep"; do
    if [[ "$heading" == "Desktop hover sweep" ]]; then
      label="Hover sweep"
    else
      label="Hover vs full-recalculation sweep"
    fi
    interactive_row "$label" "$(lua_val "$game" sweep_nodes)" "$(lua_val "$game" sweep_ms)" \
      "$(pobrs_cell "$game" "$heading" 2)" "$(pobrs_cell "$game" "$heading" 3)"
  done
  for workload in "Node power heatmap" "Anoint finder"; do
    if [[ "$workload" == "Node power heatmap" ]]; then
      prefix=node_power
      label="$workload"
    else
      prefix=anoint
      if [[ "$game" == poe2 ]]; then label="Instill finder"; else label="$workload"; fi
    fi
    interactive_row "$label" "$(lua_val "$game" "${prefix}_nodes")" "$(lua_val "$game" "${prefix}_ms")" \
      "$(pobrs_cell "$game" "Interactive workloads" 3 "$workload")" \
      "$(pobrs_cell "$game" "Interactive workloads" 4 "$workload")"
  done
}

report_timeless() {
  local game=poe1 jewel prefix pass label suffix seeds lua_ms lua_rate rust_ms
  printf '\n#### Timeless Jewel Seed Finder\n\n'
  printf 'Socket %s. Cold includes LUT load. Warm uses preloaded data.\n\n' \
    "$(pobrs_cell "$game" "Timeless seed finder" 2 "Lethal Pride cold")"
  printf '| Search | Seeds per engine | LuaJIT ms | LuaJIT seeds/s | pobrs ms | pobrs seeds/s | Speedup |\n'
  printf '|---|---:|---:|---:|---:|---:|---:|\n'
  for jewel in "Lethal Pride" "Glorious Vanity"; do
    if [[ "$jewel" == "Lethal Pride" ]]; then prefix=timeless_lp; else prefix=timeless_gv; fi
    for pass in cold warm; do
      label="$jewel $pass"
      if [[ "$pass" == cold ]]; then suffix=_cold; else suffix=""; fi
      seeds="$(pobrs_cell "$game" "Timeless seed finder" 4 "$label")"
      lua_ms="$(lua_val "$game" "${prefix}${suffix}_ms")"
      lua_rate="$(unit_rate "$((seeds * 1000))" "$lua_ms")"
      if [[ "$lua_rate" != "-" ]]; then
        lua_rate="$(num "$lua_rate" 0)"
      fi
      rust_ms="$(pobrs_cell "$game" "Timeless seed finder" 6 "$label")"
      printf '| %s | %s | %s | %s | %s | %s | %s |\n' "$label" "$seeds" "$(num "$lua_ms")" \
        "$lua_rate" "$rust_ms" \
        "$(pobrs_cell "$game" "Timeless seed finder" 7 "$label")" "$(ratio "$lua_ms" "$rust_ms")"
    done
  done
  printf '\n'
  for jewel in "Lethal Pride" "Glorious Vanity"; do
    if [[ "$jewel" == "Lethal Pride" ]]; then prefix=timeless_lp; else prefix=timeless_gv; fi
    printf '%s filter `%s` matched %s seeds in LuaJIT and %s in pobrs.\n' "$jewel" \
      "$(lua_val "$game" "${prefix}_mod")" "$(num "$(lua_val "$game" "${prefix}_matches")" 0)" \
      "$(pobrs_cell "$game" "Timeless seed finder" 5 "$jewel cold")"
  done
}

report_sizes() {
  local bin
  printf '\n## Release binary size\n\n| Binary | Size (MiB) |\n|---|---:|\n'
  for bin in pob-parity pobrs-desktop; do
    printf '| `%s` | %s |\n' "$bin" "$(file_size_mb "$REPO_ROOT/target/release/$bin" || echo "-")"
  done
}

# The desktop crate embeds `ui/dist` at compile time.
if [[ ! -f "$REPO_ROOT/ui/dist/index.html" ]]; then
  command -v task >/dev/null || {
    echo "ERROR: ui/dist is missing and 'task' is not installed; run 'task build:ui'" >&2
    exit 1
  }
  echo "ui/dist is missing; running 'task build:ui' ..." >&2
  (cd "$REPO_ROOT" && task build:ui) >&2
fi
(cd "$REPO_ROOT" && cargo build --release --locked -p pob-parity -p pobrs-desktop) >&2
docker image inspect "$IMAGE" >/dev/null 2>&1 || {
  echo "ERROR: Docker image $IMAGE is missing; see tools/parity/capture.sh" >&2
  exit 1
}

REPORT="# LuaJIT PoB vs release pobrs

Iterations: $ITERATIONS after 1 warmup pass. Sweep nodes: up to $SWEEP_NODES. Host: $(uname -sm), $(sysctl -n machdep.cpu.brand_string).
Speedup above 1x means pobrs is better: LuaJIT time or memory divided by pobrs, or pobrs builds/s divided by LuaJIT."
for game in "${GAMES[@]}"; do
  repo="$(pob_repo "$game")"
  commit="$(warn_if_unpinned "$game" "$repo")"
  echo "Running upstream LuaJIT $game ..." >&2
  run_lua "$game" "$repo" "$CORPUS/$game/builds"
  echo "Running pobrs $game ..." >&2
  run_pobrs "$game"
  check_comparison "$game"
  REPORT+=$'\n'"$(report_core "$game" "$commit")"
  REPORT+=$'\n'"$(report_interactive "$game")"
  if [[ "$game" == poe1 ]]; then
    REPORT+=$'\n'"$(report_timeless)"
  fi
done
REPORT+=$'\n'"$(report_sizes)"
printf '%s\n' "$REPORT"
