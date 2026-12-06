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

Scores of the 71-build corpus in `pobrs-parity` at `bd06bd7`. The match rate is
the mean over the builds of a set. Run `pob-parity verify --corpus <pobrs-parity> --data <dir>
--game all --include-synthetic` to reproduce them.

| Corpus               | Builds | Match rate                                                     |
| -------------------- | -----: | -------------------------------------------------------------- |
| `poe1-synthetic`     |     16 | 100.0% (10,139 exact, 131 in tolerance, 0 mismatched)          |
| `poe2-synthetic`     |     16 | 100.0% (10,581 exact, 350 in tolerance, 0 mismatched)          |
| `poe2` (real builds) |     20 | 99.6% (15,018 exact, 424 in tolerance, 55 mismatched)          |
| `poe1` (real builds) |     19 | 94.7% (100.0% over the 18 builds that have a non-empty golden) |

One real PoE 1 build (`pobbin_fwuxkRpGKa69`) has an empty golden snapshot and counts as 0%. It is
not a calculation gap. The 100.0% value excludes that build. PoE 1 has 12,740 exact keys, 332 keys
in tolerance, 0 mismatched keys, and 0 unimplemented keys; all 18 non-empty real PoE 1 builds
reach 100.0% (0 mismatched, 0 unimplemented). PoE 2 has 15,018 exact keys, 424 keys in tolerance,
55 mismatched keys, and 1 unimplemented key; all 20 real PoE 2 builds reach 95.6% or more, and 16
reach 100.0% (0 mismatched, 0 unimplemented).

The 55 mismatched PoE 2 keys are golden-capture and tree-export divergences, not calculation gaps;
1 key (`ActiveSkeletonLimit`) remains unimplemented. See
[PoE 2 Golden Capture Divergences](#poe-2-golden-capture-divergences).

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
  the loaded build, as the upstream UI does. The single-build rows below compare these calls.
- The batch throughput rows are not like for like. Upstream LuaJIT loads each build from XML
  (`loadBuildFromXML`) in every pass. `pobrs` evaluates builds that it already parsed. Read the
  ratio as the speed of recalculating loaded builds, not as the speed of opening build files.
- The node sweep of LuaJIT is the hover preview of `PassiveTreeView.lua`: the misc calculator with
  `addNodes`. The sweep of `pobrs` is a full calculation with one more allocated node. Both sweep
  the first nodes that are not allocated on the build with the most allocated nodes. The node order
  can differ.

Results (Apple M5 Pro, 5 iterations, 50 sweep nodes, upstream pins `c93b63b494cb` and
`7d3ed1c5d3b7`, `pobrs` at `3cfe6d9`). A speedup above 1x means `pobrs` is
better. The batch throughput rows compare LuaJIT with XML loading against `pobrs` without it.

| Metric (PoE 1, 18 builds)     | Upstream LuaJIT | `pobrs` release | `pobrs` speedup |
| ----------------------------- | --------------: | --------------: | --------------: |
| Cold startup / data load (ms) |         1539.13 |           34.86 |           44.2x |
| Batch throughput (builds/s)   |             3.3 |           227.9 |           68.8x |
| Passive node sweep (ms/node)  |            2.52 |            9.36 |          0.269x |
| Peak RSS (MiB)                |          1544.0 |           173.9 |           8.88x |

| Metric (PoE 2, 20 builds)     | Upstream LuaJIT | `pobrs` release | `pobrs` speedup |
| ----------------------------- | --------------: | --------------: | --------------: |
| Cold startup / data load (ms) |         1196.87 |           25.68 |           46.6x |
| Batch throughput (builds/s)   |             4.6 |           857.3 |            185x |
| Passive node sweep (ms/node)  |            6.67 |            1.38 |           4.84x |
| Peak RSS (MiB)                |          1642.2 |            60.0 |           27.4x |

Single-build recalculation, in milliseconds:

| Game  | Engine and call                                     | Samples |    Min |    p50 |   Mean |    p95 |     Max |
| ----- | --------------------------------------------------- | ------: | -----: | -----: | -----: | -----: | ------: |
| PoE 1 | LuaJIT `loadBuildFromXML` (full, from XML)          |      90 | 145.73 | 237.05 | 301.71 | 700.65 | 1158.49 |
| PoE 1 | LuaJIT `calcs.buildOutput` MAIN (warm)              |      90 |   2.48 |   8.00 |   9.84 |  20.07 |   55.46 |
| PoE 1 | LuaJIT `calcsTab:BuildOutput()` MAIN + CALCS (warm) |      90 |   7.30 |  21.18 |  25.65 |  66.46 |  130.81 |
| PoE 1 | `pobrs` `evaluate_build` (full, from parsed build)  |      90 |   0.82 |   3.15 |   4.39 |  14.25 |   15.59 |
| PoE 2 | LuaJIT `loadBuildFromXML` (full, from XML)          |     100 |  55.39 | 172.73 | 215.50 | 551.44 |  776.48 |
| PoE 2 | LuaJIT `calcs.buildOutput` MAIN (warm)              |     100 |   2.51 |   7.94 |  10.81 |  23.78 |   49.63 |
| PoE 2 | LuaJIT `calcsTab:BuildOutput()` MAIN + CALCS (warm) |     100 |   5.96 |  19.09 |  28.44 |  75.92 |  156.42 |
| PoE 2 | `pobrs` `evaluate_build` (full, from parsed build)  |     100 |   0.39 |   1.21 |   1.17 |   1.51 |    1.60 |

Release binary sizes: `pobrs-desktop` 16.9 MiB, `pob-parity` 5.5 MiB.

Findings:

- `pobrs` starts 44 to 47 times faster and uses 9 to 27 times less peak memory.
- A full `pobrs` calculation from the parsed build is faster than the warm LuaJIT
  `calcs.buildOutput` call in both games: p50 3.15 ms against 8.00 ms (PoE 1, 2.5 times) and
  1.21 ms against 7.94 ms (PoE 2, 6.6 times). It is 75 and 143 times faster than the full
  `loadBuildFromXML` (p50 237.05 ms and 172.73 ms).
- The PoE 2 passive node sweep is 4.84 times faster than the upstream preview.
- The PoE 1 passive node sweep is the remaining gap: 9.36 ms per node against 2.52 ms per node
  in the upstream preview (0.269x). The sweep of `pobrs` runs a full calculation for each node,
  and the upstream preview uses the misc calculator.

## Known Gaps

- **Generated uniques**: `pob-data-gen` reads `Data/Uniques/*.lua` and
  `Data/Uniques/Special/race.lua`. It does not read `Special/Generated.lua` or `Special/New.lua`.
  Upstream builds the uniques of these files in code, for example Watcher's Eye, Forbidden Flame and
  Forbidden Flesh, and Impossible Escape. The unique browser does not list them. A unique whose base
  item is not in the data bundle is skipped, like upstream `Main.lua` does.

## PoE 2 Golden Capture Divergences

`tools/parity/capture.lua` loads all builds of a game in one LuaJIT process. Upstream state from
one build changes the output of a later build. A capture of the build alone (`capture.lua` with
only that XML in the input directory) gives different values for three real PoE 2 builds:

| Build                 | Keys | Example                                   | Alone matches `pobrs` |
| --------------------- | ---: | ----------------------------------------- | --------------------- |
| `pobbin_RPEDNm2Cy5Vy` |   18 | `DurationMod` 2.25 in golden, 2.29 alone  | Yes                   |
| `pobbin_vqrRJJWMme4D` |    2 | `FireResistTotal` 84 in golden, 86 alone  | Yes                   |
| `pobbin_wS-S5R5EYZfC` |   34 | `EnergyShield` 7688 in golden, 7838 alone | Yes                   |

- `pobbin_wS-S5R5EYZfC` gives the golden values when `pobbin_vqrRJJWMme4D` is captured before it
  in the same process.
- To fix the goldens, capture each build in a new LuaJIT process.

The PoE 2 tree files `tree-poe2-0_3.json` and `tree-poe2-0_4.json` must come from the current
`export_tree.lua`. Older exports do not have the switchable node `options`. Then a `0_4` build
such as `pobbin_Gzc3q_zSVl34` gets the base node stats instead of the class option, for example
`Principal Infusion` instead of `Entropy` for a Witch (`DurationMod` 1.75 instead of 1.93).

With per-build captures and current tree exports, the 20 real PoE 2 builds have 15,061 exact keys,
436 keys in tolerance, 0 mismatched keys, and 1 unimplemented key. The unimplemented key is
`ActiveSkeletonLimit` of `pobbin_wS-S5R5EYZfC`. Upstream writes the limit output of every skill
whose minion data has a `limit` (`CalcPerform.lua:1347-1349`), and the exported minion data does
not include `limit` yet.

## Item Parser Divergences

Both item parsers differ from upstream `Item.lua` in these ways. The differences let the item
crafting editor write in-game text that reads back the same way.

- **`Implicits: N` spec**: It is never stored as a modifier line. Upstream stores it as an
  unparsed modifier line when the parser has already found implicit or explicit lines.
- **First separator after `Implicits: N`**: The spec enters the explicit stage. Upstream moves to
  the done stage at the next `--------`. `pobrs` keeps the explicit stage for that first section,
  so unparsed modifier lines after `Implicits: N` / `--------` stay explicit lines. The next
  separator after a section with explicit lines ends the item, as in upstream.
- **`Unidentified`**: It is an item state line, not a modifier line. Upstream keeps it as an
  unparsed modifier line in the implicit or explicit stage.
- **Advanced copy headers**: The editor writes `{ Modifier }` before a new modifier that would
  otherwise follow a `{ ... }` group. This header sets no flags or tags, so the new line does not
  get the crafted, fractured, implicit, or tag values of the group above it.

## Passive Tree URL Divergences

The passive tree URL codec (`pob-core` `tree_url`) differs from upstream `PassiveSpec.lua` in
this way:

- **Secondary ascendancy width**: The decoder reads the secondary ascendancy (bloodline) ID from
  the upper 6 bits of header byte 6 (`b >> 2`). Upstream `DecodeURL` reads 2 bits
  (`rshift(band(b, 12), 2)`), but upstream `EncodeURL` writes `secondary << 2` without a mask.
  The `3_30` tree has more than 3 bloodlines, so upstream cannot read back its own IDs above 3.
  `pobrs` reads them back.

Legacy version 0 to 4 URLs with an odd trailing byte decode like upstream
`AllocateDecodedNodes`: the last byte is ignored.
