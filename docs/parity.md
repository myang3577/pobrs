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

Scores of the 71-build corpus in `pobrs-parity` (stat match rate, mean over the builds of a set):

| Corpus               | Match rate                                                          |
| -------------------- | ------------------------------------------------------------------- |
| `poe1-synthetic`     | 100.0%                                                              |
| `poe2-synthetic`     | 100.0%                                                              |
| `poe2` (real builds) | 90.5%                                                               |
| `poe1` (real builds) | 79.1% (83.5% over the builds that have a non-empty golden snapshot) |

One real PoE 1 build (`pobbin_fwuxkRpGKa69`) has an empty golden snapshot and counts as 0%. It is
not a calculation gap. The 83.5% value excludes that build.

## Known Gaps

- **Generated uniques**: `pob-data-gen` reads `Data/Uniques/*.lua` and
  `Data/Uniques/Special/race.lua`. It does not read `Special/Generated.lua` or `Special/New.lua`.
  Upstream builds the uniques of these files in code, for example Watcher's Eye, Forbidden Flame and
  Forbidden Flesh, and Impossible Escape. The unique browser does not list them. A unique whose base
  item is not in the data bundle is skipped, like upstream `Main.lua` does.
