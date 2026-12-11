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
- **Effect matrix**: One change per case to a small base build. See [Effect Matrix](#effect-matrix).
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
  - Match rule: `|actual - expected| <= abs_tol` OR
    `|actual - expected| <= rel_tol * |expected|`, with `abs_tol = 1e-4` (matching upstream
    PoB's 4-decimal rounding on small stats) and `rel_tol = 1e-6` (0.0001% on large numbers).
- **Missing keys**: Any key present in the golden snapshot and missing from `pobrs` counts as a
  mismatch (reported separately so incremental bring-up tracks key coverage vs value accuracy).

## Parity Check

Run `task parity` before a pull request that changes an engine, a parser, or the data. `task test`
runs the same check, and skips it when the corpus or the data is missing. CI does not run it.

The check uses these inputs:

- **Corpus**: `pobrs-parity` next to the main `pobrs` checkout, at the pin of
  `docs/upstream-pins.toml` and without changes.
- **Data**: `src-tauri/resources/data` of the checkout, or of the main checkout if this one has
  none. It must come from the pinned upstream commits.

It fails in these conditions:

- `pob-parity verify` fails: a build, a base build, or a matrix case does not match.
- The ledger has an entry that it did not have when the branch left the local `origin/main`. A
  branch that changes a commit in `docs/upstream-pins.toml` can add entries. The check lists them by
  cause.

The check needs about 3 seconds. The `parity` Cargo profile keeps the build short after a change:
it is a release build that is incremental.

## Load and Save Check

`pob-parity verify` also loads and saves each corpus build, and compares the two XML files. A build
fails if the saved file has lost, changed, or additional data. Elements with the same name must have
the same order. These differences are not failures:

- The calculated results that a save does not keep. See [Build Files](architecture.md#build-files).
- The spelling of a modelled attribute, for the attributes in `RULES` of
  `crates/pob-parity/src/verify/round_trip/normalize.rs` only:
  - A value that is absent, or that the reader treats as absent (empty or `nil`), and the default
    value are equal.
  - In a flag, all text except `true` is false.
  - Numbers with the same value are equal, for example `1` and `1.0`.
- Blank text, blank lines and spaces around an item or the lines of an override, and empty sections.
- The order of `<Socket>` and `<StatSetIndex>` elements, because each has a unique key.
- The order of the nodes in a passive tree URL, and a URL that the loaded file does not have.

## Scorecard Metrics

Every `pob-parity verify` run emits:

- Build pass rate (`passed_builds / total_builds`) per game (`poe1`, `poe2`).
- Stat match rate (`matched_keys / total_golden_keys`) and key coverage rate.
- Top mismatching stat keys across the corpus to guide the next engineering task.
- Effect matrix case counts per game and kind, and the differences to the ledger.

`verify` also fails when a section has no build, when a golden file has no build, or when a build
fails the load and save check.

## Current Status

Scores of the 91-build corpus in `pobrs-parity` at `0e2a0e1`. The match rate is
the mean over the builds of a set. Run the following command to reproduce them:

```sh
pob-parity verify --corpus <pobrs-parity> --data <dir> --ledger crates/pob-parity/ledger
```

| Corpus               | Builds | Match rate                                            |
| -------------------- | -----: | ----------------------------------------------------- |
| `poe1-synthetic`     |     16 | 100.0% (10,139 exact, 131 in tolerance, 0 mismatched) |
| `poe2-synthetic`     |     36 | 100.0% (27,235 exact, 754 in tolerance, 0 mismatched) |
| `poe1` (real builds) |     19 | 100.0% (13,464 exact, 342 in tolerance, 0 mismatched) |
| `poe2` (real builds) |     20 | 100.0% (15,671 exact, 444 in tolerance, 0 mismatched) |

No build has an unimplemented key.

## Effect Matrix

The corpus builds only check the modifiers, gems, and options that they use. The effect matrix
covers the data of both games. A case is a base build with one change. Upstream and `pobrs`
calculate the same build file, and every key must match.

| Kind      | Change                                                                            |
| --------- | --------------------------------------------------------------------------------- |
| `mods`    | One modifier line of the current data that upstream parses, for each wording      |
| `skills`  | Each active gem, skill part, and stat set as the main skill, and each support gem |
| `uniques` | Each unique item in its slot                                                      |
| `bases`   | Each item base in its slot, and each rune in each item type that it fits          |
| `config`  | Each value of a configuration option that is not the default                      |
| `tree`    | Each keystone, ascendancy node, and mastery effect                                |

Two lines that differ only in their numbers have the same wording. The case ID is
`<game>/<kind>/<name>`, for example `poe1/mods/#% increased maximum Life`.

### Files

`pobrs-parity/matrix/<game>/` has these files:

- `builds/<base>.xml`: base builds. `pobrs` matches upstream on every key of a base. A case replaces
  the text of a region: `<!--region Helmet-->...<!--end-->`.
- `base-golden/<base>.json`: upstream output of each base.
- `cases/<kind>.jsonl`: the base and the replaced regions of each case.
- `golden/<kind>.jsonl.zst`: the upstream values of each case that differ from the base. A value that
  upstream does not have, or that is not finite, is `null`. `pobrs` must have no value, zero, or a
  number that is not finite for it. All other keys must equal the base.
- `no-effect/<kind>.txt`: changes that change no upstream output on any base. They are not cases.

`MainHand.<key>`, `OffHand.<key>`, and `Minion.<key>` are values of nested output tables. While the
engine does not emit every value of a table that upstream has, the ledger has one entry for the
table, such as `poe1/output/Minion`. A case fails for a nested value that the engine emits and that
differs. The scorecard counts a case that changes only missing nested values as "not compared".

### Capture

```sh
tools/parity/capture_matrix.sh <poe1|poe2> <pob_repo> <pobrs-parity>/matrix <jobs>
```

`tools/parity/matrix/` generates the cases from the upstream data. For each change it tries every
base, and takes the one on which the most values change. If no base changes, it adds an option that
the line depends on, then the skill that the line names, then the skills of other mechanics, and
then puts the line on an item.

`matrix/upstream_errors.lua` lists the changes that stop upstream with an error in Lua. They are not
cases. The capture fails for any other change that stops upstream.

Upstream keeps state between builds in one Lua process. Each case runs in a new process, which is a
copy of a process that has loaded the data but no build. Thus no case can change another case.

### Ledger

`crates/pob-parity/ledger/` lists the IDs of the cases that fail, by game, kind, and topic. `verify`
fails for a failing case that the ledger does not have, and for a ledger entry that passes.

- **Only a change of the upstream or parity pins can add entries.** All other branches can only
  remove entries. `task parity` checks this.
- An entry can have a reason, such as an upstream error or a deferred feature. Put it on the line
  before the entry, after `#` and a space. `write-ledger` keeps it.

```text
# upstream reads the stats of the wrong weapon
poe1/mods/#% increased Damage
```

```sh
# List the failing cases of a game by cause.
pob-parity gaps --corpus <pobrs-parity> --data <dir> --game poe1
# Show the change and the keys of one case.
pob-parity diff --corpus <pobrs-parity> --data <dir> --build 'poe1/mods/#% increased maximum Life'
# Write the ledger again after a fix.
pob-parity write-ledger --corpus <pobrs-parity> --data <dir> --ledger crates/pob-parity/ledger
```

### Limits

The matrix does not catch these gaps:

- A change in the `no-effect` files. No base build has the state that the change needs, such as a
  socketed gem for its support. An effect that only `pobrs` has is not found either.
- A line that upstream does not parse and `pobrs` does.
- Two changes that interact, other numbers of the same wording, and the variants of a unique that are
  not its current variant.
- A second gap behind the first one. A case has only one result, so a case on a skill that does not
  match fails for every line.
- A value that `pobrs` has and upstream does not have, unless the base build has it upstream.
- Values outside `mainOutput`, such as the breakdowns of the Calcs tab, tooltips, and the interface.

### Scores

Each failing case is in the ledger.

| Game | Kind      | Cases |  Pass | Fail | Not compared | No effect |
| ---- | --------- | ----: | ----: | ---: | -----------: | --------: |
| poe1 | `bases`   | 1,088 | 1,083 |    5 |            0 |       183 |
| poe1 | `config`  |   517 |   460 |   36 |           21 |       261 |
| poe1 | `mods`    | 4,557 | 4,185 |  365 |            7 |     3,708 |
| poe1 | `skills`  | 1,126 |   879 |  247 |            0 |         3 |
| poe1 | `tree`    |   535 |   479 |   56 |            0 |       254 |
| poe1 | `uniques` | 1,344 | 1,267 |   77 |            0 |         0 |
| poe1 | All       | 9,167 | 8,353 |  786 |           28 |     4,409 |
| poe2 | `bases`   | 2,422 | 2,320 |  102 |            0 |        24 |
| poe2 | `config`  |   274 |   236 |   26 |           12 |       355 |
| poe2 | `mods`    | 2,555 | 2,249 |  305 |            1 |     1,760 |
| poe2 | `skills`  | 1,203 | 1,005 |  198 |            0 |         8 |
| poe2 | `tree`    |   248 |   200 |   48 |            0 |       131 |
| poe2 | `uniques` |   430 |   390 |   40 |            0 |        13 |
| poe2 | All       | 7,132 | 6,400 |  719 |           13 |     2,291 |

## Benchmark

`tools/bench/compare_luajit.sh` compares upstream Path of Building under headless LuaJIT with the
release `pobrs` engine (`pob-parity bench`). Both engines run the same real builds of the corpus.
The script keeps the upstream checkouts read-only.

```sh
tools/bench/compare_luajit.sh --corpus <pobrs-parity> --data <data_dir> \
  --pob1 <PathOfBuilding> --pob2 <PathOfBuilding-PoE2>
```

The data directory must include recipe-bearing tree exports for the build versions and the PoE 1
timeless LUT files. Use `tools/data-gen/export_tree.sh` to refresh trees with missing recipes.

- LuaJIT runs in the `pobrs-lua-parity` Docker image on a Linux VM. `pobrs` runs natively on macOS.
  The full-suite peak RSS comes from `VmHWM` inside the container and `/usr/bin/time -l` on the host.
- Each engine warms up on the same real builds before sampling the core calculations. Startup
  measures the headless wrapper load in LuaJIT and the whole exported game bundle load in `pobrs`.
  Batch throughput compares LuaJIT opening each XML file with `pobrs` evaluating parsed builds.
  The warm LuaJIT MAIN and MAIN + CALCS rows reuse the loaded build.
- Each sweep runs once on the build with the most allocated nodes. LuaJIT uses the misc
  calculator with one added node. `pobrs` times the original full `evaluate_build` sweep and the
  desktop single-node preview command with the active-build baseline in `EvalCache`. The hover
  timing covers the backend calculation and stat diff. The two engines shared 49 of 50 sweep
  targets in PoE 1 and 47 of 50 in PoE 2.
- Node power measures reachable unallocated notables and keystones within 10 points, up to 256
  candidates. Each engine uses its own allocation paths. The anoint and instill finder evaluates
  eligible recipe-bearing notables by replacing or adding an anoint on the equipped amulet.
  Both rankings use Combined DPS. The `pobrs` wall times include snapshot creation, all worker
  evaluations, and publishing the results to `EvalCache`. The comparison uses time per candidate.
- The timeless finder scans the same socket, Large radius, seed range, and single passive filter
  in both engines. The first pass starts with an empty LUT cache and includes reading the table
  and inflating it when compressed. Warm passes reuse the loaded LUT. The two rankings and
  the warm seed scans report mean wall time across the measured passes. LuaJIT runs a direct
  `data.readLUT` integer-match loop (`tools/bench/bench_timeless.lua`), whereas `pobrs` times the
  full desktop finder (`timeless_search_snapshot` and `run`, including build snapshot, radius
  geometry, and top-50 stat-line formatting), which explains why warm Lethal Pride is `0.622x`.

The results below use an Apple M5 Pro with 15 logical CPUs, five measured passes, and 50 sweep
nodes per game. A speedup above 1x favors `pobrs`. The full-suite memory figures include the
interactive workloads. The earlier suite ended after the sweep.

**Before (`3cfe6d9`) and after.** The earlier PoE 1 sweep took 9.36 ms/node for full `pobrs`
recalculation and 2.52 ms/node for the LuaJIT preview. Earlier engine work brought the same full
recalculation metric down to 3.6430 ms/node, while `EvalCache` removes the duplicate baseline
evaluation inside `preview_node_toggle` (which previously ran two calculations per hover), giving
3.5990 ms/node for the `EvalCache`-backed desktop hover. The current LuaJIT preview took
2.7907 ms/node. The suite now measures the parallel node power, anoint and instill rankings, and
timeless seed searches.

### PoE 1

Upstream commit `c93b63b494cb`. The suite measured 18 builds. The interactive build
was `pobbin_86IjfvmTtUUY` on tree `3_29`.

#### PoE 1 core engine

| Metric                        | Upstream LuaJIT | pobrs release | pobrs speedup |
| ----------------------------- | --------------: | ------------: | ------------: |
| Cold startup / data load (ms) |         1726.91 |         33.59 |         51.4x |
| Batch throughput (builds/s)   |             2.9 |         319.2 |          112x |
| Full-suite peak RSS (MiB)     |          1984.9 |         409.1 |         4.85x |

| Single-build recalculation (ms)                      | Samples |    Min |    p50 |   Mean |    p95 |     Max |
| ---------------------------------------------------- | ------: | -----: | -----: | -----: | -----: | ------: |
| LuaJIT `loadBuildFromXML` (full, from XML)           |      90 | 146.59 | 271.79 | 350.62 | 913.59 | 2519.96 |
| LuaJIT `calcs.buildOutput` MAIN (warm, build loaded) |      90 |   2.60 |   8.29 |  10.71 |  27.12 |   55.38 |
| LuaJIT `calcsTab:BuildOutput()` MAIN + CALCS (warm)  |      90 |   6.83 |  21.13 |  26.80 |  56.67 |   96.42 |
| pobrs `evaluate_build` (full, from parsed build)     |      90 |   1.10 |   3.22 |   3.13 |   3.91 |    4.25 |

#### PoE 1 interactive workloads

| Workload                          | LuaJIT nodes | LuaJIT ms | LuaJIT ms/node | pobrs nodes | pobrs ms | pobrs ms/node | Per-node speedup |
| --------------------------------- | -----------: | --------: | -------------: | ----------: | -------: | ------------: | ---------------: |
| Hover vs full-recalculation sweep |           50 |    139.53 |         2.7907 |          50 |   182.15 |        3.6430 |           0.766x |
| Hover sweep                       |           50 |    139.53 |         2.7907 |          50 |   179.95 |        3.5990 |           0.775x |
| Node power heatmap                |          256 |    509.26 |         1.9893 |         256 |   110.70 |        0.4324 |             4.6x |
| Anoint finder                     |          458 |   1220.03 |         2.6638 |         458 |   183.23 |        0.4001 |            6.66x |

##### Timeless Jewel Seed Finder

Both engines used allocated socket `6230`. Cold includes LUT load. Warm uses preloaded data.

| Search               | Seeds per engine | LuaJIT ms | LuaJIT seeds/s | pobrs ms | pobrs seeds/s | Speedup |
| -------------------- | ---------------: | --------: | -------------: | -------: | ------------: | ------: |
| Lethal Pride cold    |             8001 |     21.32 |         375216 |    18.20 |        439609 |   1.17x |
| Lethal Pride warm    |             8001 |      3.61 |        2216343 |     5.80 |       1378847 |  0.622x |
| Glorious Vanity cold |             7901 |    264.25 |          29899 |   159.84 |         49431 |   1.65x |
| Glorious Vanity warm |             7901 |    173.20 |          45618 |    31.75 |        248845 |   5.46x |

Both engines matched 3,557 seeds for `karui_notable_add_double_damage` and 2,613 seeds for
`vaal_notable_fire_damage_1`.

### PoE 2

Upstream commit `7d3ed1c5d3b7`. The suite measured 20 builds. The interactive build
was `pobbin_vqrRJJWMme4D` on tree `0_5`.

#### PoE 2 core engine

| Metric                        | Upstream LuaJIT | pobrs release | pobrs speedup |
| ----------------------------- | --------------: | ------------: | ------------: |
| Cold startup / data load (ms) |         1287.67 |         30.76 |         41.9x |
| Batch throughput (builds/s)   |             3.6 |         604.3 |          170x |
| Full-suite peak RSS (MiB)     |          1879.7 |         119.6 |         15.7x |

| Single-build recalculation (ms)                      | Samples |   Min |    p50 |   Mean |    p95 |     Max |
| ---------------------------------------------------- | ------: | ----: | -----: | -----: | -----: | ------: |
| LuaJIT `loadBuildFromXML` (full, from XML)           |     100 | 68.34 | 206.27 | 280.70 | 829.26 | 1132.45 |
| LuaJIT `calcs.buildOutput` MAIN (warm, build loaded) |     100 |  3.17 |  10.57 |  14.50 |  27.08 |  112.91 |
| LuaJIT `calcsTab:BuildOutput()` MAIN + CALCS (warm)  |     100 |  6.99 |  24.22 |  39.60 | 112.02 |  302.34 |
| pobrs `evaluate_build` (full, from parsed build)     |     100 |  0.48 |   1.71 |   1.65 |   2.37 |    3.08 |

#### PoE 2 interactive workloads

| Workload                          | LuaJIT nodes | LuaJIT ms | LuaJIT ms/node | pobrs nodes | pobrs ms | pobrs ms/node | Per-node speedup |
| --------------------------------- | -----------: | --------: | -------------: | ----------: | -------: | ------------: | ---------------: |
| Hover vs full-recalculation sweep |           50 |    599.39 |        11.9877 |          50 |    84.90 |        1.6980 |            7.06x |
| Hover sweep                       |           50 |    599.39 |        11.9877 |          50 |    82.80 |        1.6560 |            7.24x |
| Node power heatmap                |          256 |   2307.72 |         9.0145 |         256 |    56.38 |        0.2202 |            40.9x |
| Instill finder                    |          846 |   8456.86 |         9.9963 |         850 |   163.67 |        0.1926 |            51.9x |

### Release binary size

| Binary          | Size (MiB) |
| --------------- | ---------: |
| `pob-parity`    |        8.2 |
| `pobrs-desktop` |       22.3 |

## Minion Stats

Upstream keeps the stats of the minion of the main skill in the `Minion` table of `mainOutput`.
`pobrs` writes them with the prefix `Minion.`, for example `Minion.TotalDPS`. Both engines do this
for the minions of skills and for spectres, and the PoE 2 engine also for companions. The golden
files have only the scalar keys of `mainOutput`, so `verify` does not compare these stats. It
compares `FullDPS`, which includes the minions.

## PoE 2 Golden Capture

`tools/parity/capture.lua` loads all builds of its input directory in one LuaJIT process. Upstream
state from one build changes the output of a later build. Capture each PoE 2 build in a new
process, with only that XML file in the input directory.

The PoE 2 tree files `tree-poe2-0_3.json` and `tree-poe2-0_4.json` must come from the current
`export_tree.lua`. Older exports do not have the switchable node `options`. Then a `0_4` build
such as `pobbin_Gzc3q_zSVl34` gets the base node stats instead of the class option, for example
`Principal Infusion` instead of `Entropy` for a Witch (`DurationMod` 1.75 instead of 1.93).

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

## PoE 1 Mod Parser Divergences

The PoE 1 mod parser has the tables and the scan order of upstream `ModParser.lua`. A line gives
the modifiers of upstream `parseMod`, with these differences:

- **Inner modifiers**: A modifier inside another one, such as in `EnemyModifier`, is JSON text in
  the field `mod`. `SocketProperty` and `GroupProperty` also use this field.
- **Skill names**: `ExtraSkill`, `ExtraSupport`, and `ExtraCurse` hold the skill name of the line,
  not a skill id. A tag for a skill that the line names is a `SkillName` tag, not a `SkillId` tag.
  The parser does not check that the skill exists.
- **Secondary skills**: An `ExtraSupport` line gives one modifier. Upstream adds a second one for
  the `secondaryGrantedEffect` of the gem.
- **Gem keywords**: The `keywordList` of a `GemProperty` is one text with spaces between the words.
- **Global limits**: A `globalLimit` is a `GlobalLimit` tag of its own. A `Global` tag is a
  `GlobalEffect` tag with the type `Global`.
- **Negated skill types**: A negated `skillTypeList` is one negated `SkillType` tag for each type.
- **Disabled slots**: `CanNotUseItem` is a list entry with the slot name. Upstream has a
  `DisablesItem` tag.
- **Display modifiers**: `DUMMY` modifiers, which only show a note, are left out.
- **Parentheses**: A range such as `(1-3)` becomes its average, and other text in parentheses is
  removed.

Other modules read these lines from the item text, so the parser does not support them: radius
jewels, timeless jewels, and the notables, keystones, and small passives of cluster jewels.

## PoE 2 Modifier Parser

`pob-poe2` `mod_parser` ports the tables and the scan of upstream `ModParser.lua`. The table keys are
the Lua patterns of upstream. A line gives the same modifiers as upstream, except for these
representations:

- **List entries**: A modifier in a list entry (`MinionModifier`, `EnemyModifier`, `ExtraAura`,
  `ExtraSkillMod`, and others) is JSON text in the `mod` field.
- **Gem levels and quality**: A `GemProperty` entry is a `GemLevel` or an `ActiveGemQuality` modifier.
  A `SupportedGemProperty` entry is a `GemLevel` modifier.
  Gem tags are keyword flags or pseudo skill types, and attribute requirements are pseudo skill types.
- **Tags**: `globalLimit` is a `GlobalLimit` tag, and `unscalable` is an `Unscalable` tag. A list of
  conditions, skill types, slots, or stats has its own tag. `includeTransfigured`, `Global`,
  and `DisablesItem` are not kept. `InSlot` is resolved against the item slot.
- **Skills by name**: `Trigger <skill> on Critical Hit` and `<skill> has no Reservation` select the
  skill by name. Upstream selects it by gem ID.
- **Bloodbarrier**: The line sets the skill data of Bloodbarrier. Upstream sets skill stats.

The parser does not read these lines, because another module reads them or they belong to removed
content: `Grants Skill`, the conqueror lines of Timeless Jewels, the radius lines of jewels, and the
lines about socketed gems, socket colors, and curses that an item casts.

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

## Passive Tree Choice Divergences

The choices on the passive tree follow upstream `PassiveTreeView.lua`, `TreeTab.lua`, and
`PassiveSpec.lua`, except for these differences:

- **Attribute preview**: A hover preview and the node power of a path use the attribute that the
  allocation gives to its `PoE` 2 attribute nodes. Upstream calculates these nodes without an
  attribute.
- **Promoted path**: When a main tree path promotes allocated weapon set nodes, its attribute nodes
  keep their attribute. Upstream gives them the last chosen attribute.
- **Connect Path**: The path goes to the largest group of nodes that hangs together without the old
  class start. Upstream goes to the nearest node, and can lose almost the whole tree.
- **Class start**: A click on a `PoE` 1 class start selects its class. Upstream has no click there.
- **Unnamed tattoo**: The `TattooPassives.lua` entry without a name is not exported.
- **Tree URL version**: A tree URL with a version that is not loaded is an error, and a URL without
  a version uses the version of the active tree spec. Upstream uses the latest version for both.
