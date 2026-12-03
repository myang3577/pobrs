# Parity Verification

`pobrs` verifies calculation correctness against pinned upstream commits of `PathOfBuilding`
(PoE 1) and `PathOfBuilding-PoE2` (PoE 2) recorded in `docs/upstream-pins.toml`.

## Verification Layers

1. **Migrated unit tests (in `pobrs`)**: Port unit tests from upstream `spec/System/*.lua` (58 PoE 1
   files, 52 PoE 2 files) into Rust crate tests.
2. **In-repo smoke fixtures (in `pobrs`)**: Keep small synthetic fixtures in
   `crates/pob-parity/tests/fixtures/` so `task test` always runs standalone in CI.
3. **External parity corpus (`pobrs-parity` repo)**: Store real player builds, synthetic mechanic
   matrix builds, and frozen golden JSON stat snapshots outside `pobrs` to keep Git history lean.

## Corpus Sources

- **Sanctioned real player builds**:
  - Public `pobb.in` share links (fetched from `https://pobb.in/{ID}/raw` with a descriptive
    `User-Agent` and polite rate limiting), including public build links from upstream
    `PathOfBuildingCommunity` GitHub issues and curated user links.
  - Existing upstream `spec/TestBuilds/` XML files.
- **Synthetic build matrix**: Deterministic PoB XML builds generated from compiled PoE 1 and PoE 2
  data covering every ascendancy, skill archetype, defence layer, keystone, jewel type, and PoE 2
  mechanic (spirit, charms, weapon-set passive trees, meta gems).
- **No anti-bot scraping**: Do not scrape Cloudflare-challenged ladder pages.

## Golden Snapshot Capture

Golden outputs are captured once per corpus update (or upstream pin bump) using official PoB 1 and
PoE 2 Docker containers (`Dockerfile` in each upstream repo) running `src/HeadlessWrapper.lua`:

```mermaid
flowchart TD
    XML["Build XML (pobrs-parity/{poe1,poe2}/builds/)"] --> LUA["Docker Lua PoB1/PoB2 (HeadlessWrapper.lua)"]
    LUA --> GOLD["Golden JSON (pobrs-parity/{poe1,poe2}/golden/)"]
    XML --> RS["pobrs engine (pob-app)"]
    RS --> DIFF["pob-parity verify"]
    GOLD --> DIFF
    DIFF --> SCORE["Parity scorecard (JSON + Markdown)"]
```

- Following PoE 1's `spec/GenerateBuilds.lua` pattern, each build XML is loaded with
  `loadBuildFromXML` and `build.calcsTab.mainOutput` is serialized deterministically as sorted JSON.
- Every golden file records build ID, game (`poe1` or `poe2`), upstream commit SHA, tree version,
  and all scalar `mainOutput` keys (numbers, booleans, strings).

## Comparison Tolerances

`pob-parity` compares every key present in the golden `output` map:

- **Booleans and strings**: Exact equality required.
- **Numbers**:
  - Reject `NaN` or infinite values as hard mismatches.
  - Default match rule: `|actual - expected| <= abs_tol` OR
    `|actual - expected| <= rel_tol * |expected|`, with defaults `abs_tol = 1e-4` (matching upstream
    PoB's 4-decimal rounding on small stats) and `rel_tol = 1e-6` (0.0001% on large numbers).
- **Missing keys**: Any key present in the golden snapshot and missing from `pobrs` counts as a
  mismatch (reported separately so incremental bring-up tracks key coverage vs value accuracy).

## Scorecard Metrics

Every `pob-parity verify` run emits:

- Build pass rate (`passed_builds / total_builds`) per game (`poe1`, `poe2`).
- Stat match rate (`matched_keys / total_golden_keys`) and key coverage rate.
- Top mismatching stat keys across the corpus to guide the next engineering task.

## Current Status

Scores of the 71-build corpus in `pobrs-parity` at the tip of PR #134 (`85d6b35`). The match rate is
the mean over the builds of a set. Run `pob-parity verify --corpus <pobrs-parity> --data <dir>
--game all --include-synthetic` to reproduce them.

| Corpus               | Builds | Match rate                                                    |
| -------------------- | -----: | ------------------------------------------------------------- |
| `poe1-synthetic`     |     16 | 100.0% (10,139 exact, 131 in tolerance, 0 mismatched)         |
| `poe2-synthetic`     |     16 | 100.0% (10,581 exact, 350 in tolerance, 0 mismatched)         |
| `poe2` (real builds) |     20 | 93.0% (14,122 exact, 264 in tolerance, 998 mismatched)        |
| `poe1` (real builds) |     19 | 80.4% (84.9% over the 18 builds that have a non-empty golden) |

One real PoE 1 build (`pobbin_fwuxkRpGKa69`) has an empty golden snapshot and counts as 0%. It is
not a calculation gap. The 84.9% value excludes that build. PoE 1 has 10,952 exact keys, 119 keys
in tolerance, and 1,883 mismatched keys. 15 of the 20 real PoE 2 builds reach 90% or more.

## Benchmark

`tools/bench/compare_luajit.sh` compares upstream Path of Building under headless LuaJIT with the
release `pobrs` engine (`pob-parity bench`). Both engines run the same real builds of the corpus.
The script keeps the upstream checkouts read-only.

```sh
tools/bench/compare_luajit.sh --corpus <pobrs-parity> --data <data_dir> \
  --pob1 <PathOfBuilding> --pob2 <PathOfBuilding-PoE2> --iterations 5 --sweep-nodes 50
```

Method:

- LuaJIT runs `tools/bench/bench_pob_lua.lua` in the `pobrs-lua-parity` Docker image (a Linux VM
  on macOS). `pobrs` runs natively. The script needs macOS for `/usr/bin/time -l`.
- Peak memory of `pobrs` comes from `/usr/bin/time -l`. Peak memory of LuaJIT is `VmHWM` inside the
  container, because `/usr/bin/time -l` on the host would measure the Docker client.
- `pobrs` runs only the builds that LuaJIT loads. Each engine runs 1 warmup pass, then the
  measured passes, then the node sweep, in one process per game.
- Cold startup of LuaJIT is the load of `HeadlessWrapper.lua` (game data and passive tree). For
  `pobrs` it is the load of the whole data bundle.
- `pobrs` `evaluate_build` rebuilds everything from the parsed build, so the closest LuaJIT row is
  `loadBuildFromXML`, which also parses the XML. The warm `calcs.buildOutput` rows reuse caches of
  the loaded build, as the upstream UI does.
- The node sweep of LuaJIT is the hover preview of `PassiveTreeView.lua`: the misc calculator with
  `addNodes`. The sweep of `pobrs` is a full calculation with one more allocated node. Both sweep
  the first nodes that are not allocated on the build with the most allocated nodes. The node order
  can differ.

Initial results (Apple M5 Pro, 5 iterations, 50 sweep nodes, upstream pins `c93b63b494cb` and
`7d3ed1c5d3b7`, `pobrs` at the tip of PR #134). A speedup above 1x means `pobrs` is better.

| Metric (PoE 1, 18 builds)     | Upstream LuaJIT | `pobrs` release | `pobrs` speedup |
| ----------------------------- | --------------: | --------------: | --------------: |
| Cold startup / data load (ms) |         1447.12 |           32.43 |           44.6x |
| Batch throughput (builds/s)   |             3.1 |             8.4 |           2.73x |
| Passive node sweep (ms/node)  |            2.30 |          293.43 |         0.0078x |
| Peak RSS (MiB)                |          1545.0 |           171.8 |           8.99x |

| Metric (PoE 2, 20 builds)     | Upstream LuaJIT | `pobrs` release | `pobrs` speedup |
| ----------------------------- | --------------: | --------------: | --------------: |
| Cold startup / data load (ms) |         1570.64 |           27.56 |           57.0x |
| Batch throughput (builds/s)   |             3.8 |            68.8 |           17.9x |
| Passive node sweep (ms/node)  |            8.61 |           16.31 |           0.53x |
| Peak RSS (MiB)                |          1652.8 |            59.6 |           27.7x |

Single-build recalculation, in milliseconds:

| Game  | Engine and call                                     | Samples |    Min |    p50 |   Mean |    p95 |     Max |
| ----- | --------------------------------------------------- | ------: | -----: | -----: | -----: | -----: | ------: |
| PoE 1 | LuaJIT `loadBuildFromXML` (full, from XML)          |      90 | 164.25 | 253.59 | 325.27 | 796.35 | 1087.31 |
| PoE 1 | LuaJIT `calcs.buildOutput` MAIN (warm)              |      90 |   2.67 |   9.02 |  10.78 |  20.10 |   58.32 |
| PoE 1 | LuaJIT `calcsTab:BuildOutput()` MAIN + CALCS (warm) |      90 |   6.71 |  23.62 |  25.45 |  47.51 |   86.22 |
| PoE 1 | `pobrs` `evaluate_build` (full, from parsed build)  |      90 |   4.24 | 111.35 | 118.74 | 267.82 |  273.31 |
| PoE 2 | LuaJIT `loadBuildFromXML` (full, from XML)          |     100 |  68.20 | 191.95 | 260.49 | 592.60 | 1367.88 |
| PoE 2 | LuaJIT `calcs.buildOutput` MAIN (warm)              |     100 |   2.85 |   9.60 |  13.62 |  33.17 |   62.13 |
| PoE 2 | LuaJIT `calcsTab:BuildOutput()` MAIN + CALCS (warm) |     100 |   7.04 |  21.62 |  36.83 | 113.07 |  207.16 |
| PoE 2 | `pobrs` `evaluate_build` (full, from parsed build)  |     100 |   4.39 |  15.28 |  14.52 |  18.37 |   19.29 |

Release binary sizes: `pobrs-desktop` 16.9 MiB, `pob-parity` 5.5 MiB.

Findings:

- `pobrs` starts 45 to 57 times faster and uses 9 to 28 times less peak memory.
- PoE 2 is faster than LuaJIT for a full calculation from the build (p50 15.28 ms against
  191.95 ms) and for batch throughput.
- PoE 1 is the gap. A full calculation (p50 111.35 ms) is 2.3 times faster than `loadBuildFromXML`,
  but it is 12 times slower than a warm LuaJIT recalculation. The passive node sweep takes 293 ms
  per node against 2.30 ms per node in the upstream preview. This is the target of the PoE 1
  performance work (`p4-97`).

Re-run the PoE 1 numbers when the PoE 1 performance work lands, and update this section.

## Known Gaps

- **Generated uniques**: `pob-data-gen` reads `Data/Uniques/*.lua` and
  `Data/Uniques/Special/race.lua`. It does not read `Special/Generated.lua` or `Special/New.lua`.
  Upstream builds the uniques of these files in code, for example Watcher's Eye, Forbidden Flame and
  Forbidden Flesh, and Impossible Escape. The unique browser does not list them. A unique whose base
  item is not in the data bundle is skipped, like upstream `Main.lua` does.
