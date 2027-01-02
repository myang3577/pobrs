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
- **Variations**: Two or more changes per case to a real build or a matrix case. See
  [Variations](#variations).
- **Synthetic build matrix**: Deterministic PoB XML builds generated from compiled PoE 1 and PoE 2
  data covering every ascendancy, skill archetype, defense layer, keystone, jewel type, and PoE 2
  mechanic (spirit, charms, weapon-set passive trees, meta gems).
- **No anti-bot scraping**: Do not scrape Cloudflare-challenged ladder pages.

## Golden Snapshot Capture

Golden outputs are captured once per corpus update (or upstream pin bump) using official PoB 1 and
PoE 2 Docker containers (`Dockerfile` in each upstream repo) running `src/HeadlessWrapper.lua`:

```mermaid
flowchart TD
    XML["Build XML (pobrs-parity/{poe1,poe2}/builds/)"] --> LUA["Docker Lua PoB1/PoB2 (HeadlessWrapper.lua)"]
    LUA --> GOLD["Golden JSON (pobrs-parity/{poe1,poe2}/golden/)"]
    XML --> RS["pobrs engine (pob-build)"]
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
- **Data**: `data` of the checkout, or of the main checkout if this one has
  none. It must come from the pinned upstream commits.

It fails in these conditions:

- `pob-parity verify` fails: a build fails to load, parse, calculate, keep its data on a
  load-and-save, or give the same values in its shown calculation; a base build does not match; a
  build planner case fails to export or has invalid JSON; a failing corpus build, upstream save,
  matrix case, variation, or build planner file is not in the ledger; or a ledger entry passes.
- The ledger has an entry that it did not have when the branch left the local `origin/main`.
  A change to a pinned `commit` in `docs/upstream-pins.toml` allows additions. A change to the
  extraction source of a table permits additions only for the affected game and matrix cases:
  `<game>/bases/<case>` for `bases`, `<game>/mods/<case>` for `mods`, `essence`,
  `liquid_emotions`, `enchantments`, `cluster_jewels`, `crucible`, and `tattoos`,
  `<game>/skills/<case>` for `costs`, `skills`, and `minions`, `<game>/config/<case>` for `PoE` 1
  `boss_skills`, and `<game>/uniques/<case>` for `flavour_text`. No matrix
  case kind is for a data file table, such as `misc` or `runes`, so a change of their source
  permits no addition. An entry with a client data reason (see [Ledger](#ledger)) needs no pin
  change. The check lists the new entries, and lists those with a client data reason again
  under their own title, with their output keys.

The check needs about 5 seconds. The `parity` Cargo profile keeps the build short after a change:
it is a release build that is incremental.

## Load and Save Check

`pob-parity verify` runs four independent checks on each corpus build:

1. **Golden stat comparison**: compares calculated output with `<game>/golden/<id>.json`. A mismatch
   caused by an upstream bug can be ledgered under `<game>/builds/<id>` (or
   `<game>/builds/synthetic/<id>`).
2. **`pobrs` self load-and-save check**: loads and saves the build XML and compares the two files.
   This check does not depend on upstream and is **never ledgerable**: a failure is a `pobrs` bug.
3. **Upstream save comparison**: when `<game>/saved/<id>.xml` exists, settles and saves the build
   and compares the save metadata against upstream's saved XML. A genuine comparison difference
   caused by an upstream bug can be ledgered under `<game>/saved/<id>` (or
   `<game>/saved/synthetic/<id>`). I/O, XML parse, and calculation errors inside either save check
   are hard failures and cannot be ledgered.
4. **Shown build check**: calculates the build with `evaluate_shown_build`, which also records
   the breakdowns, and compares every value with `evaluate_build`, which the golden comparison
   uses. The shown calculation can only add breakdowns, the config usage, and the lists of the
   skills that the player cannot pay. A difference is a `pobrs` bug and is **never ledgerable**.

The golden comparison always runs even when the upstream save differs, so a ledgered upstream-save
difference does not hide a golden stat regression.

For the self load-and-save check, a build fails if the saved file has lost, changed, or additional
data. Elements with the same name must have the same order. These differences are not failures:

- The calculated results that a save does not keep. See [Build Files](architecture.md#build-files).
- The spelling of a modeled attribute, for the attributes in `RULES` of
  `crates/pob-parity/src/verify/round_trip/normalize.rs` only:
  - A value that is absent, or that the reader treats as absent (empty or `nil`), and the default
    value are equal.
  - In a flag, all text except `true` is false.
  - Numbers with the same value are equal, for example `1` and `1.0`.
- Blank text, blank lines and spaces around an item or the lines of an override, and empty sections.
  An `<AttributeOverride>` without attribute choices is empty: upstream writes one in each spec.
- Pre-1.0 `PoE` 2 item base names that a load renames to their 1.0 names, matching upstream.
- The order of `<Socket>` and `<StatSetIndex>` elements, because each has a unique key.
- The order of the nodes in a passive tree URL, and a URL that the loaded file does not have.

## Scorecard Metrics

Every `pob-parity verify` run emits:

- Build pass rate (`passed_builds / total_builds`) per game (`poe1`, `poe2`).
- Stat match rate (`matched_keys / total_golden_keys`) and key coverage rate.
- Top mismatching stat keys across the corpus to guide the next engineering task.
- Effect matrix and variation case counts per game and kind, and the differences to the ledger.

`verify` also fails when a section has no build, when a golden file has no build, when a build
fails its self load-and-save check or hits a hard error, or when a build's golden output or
upstream save differs and is not in the ledger.

## Current Status

Scores of the 121-build corpus in `pobrs-parity` at
`aa43cd6b04ae1205e3a38dbe1e932b8cfe3e1c0d`. The counts are output keys. "Client data" keys follow
the game client and differ from upstream (see [Ledger](#ledger)). Run the following command to
reproduce the scores:

```sh
pob-parity verify --corpus <pobrs-parity> --data <dir> --ledger crates/pob-parity/ledger
```

| Corpus               | Builds |  Exact | In tolerance | Mismatched | Client data |
| -------------------- | -----: | -----: | -----------: | ---------: | ----------: |
| `poe1-synthetic`     |     17 | 10,872 |          136 |          0 |           0 |
| `poe2-synthetic`     |     65 | 46,106 |        1,051 |          0 |          83 |
| `poe1` (real builds) |     19 | 13,479 |          327 |          0 |           0 |
| `poe2` (real builds) |     20 | 15,640 |          313 |          0 |          37 |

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
| `tree`    | Each keystone, ascendancy node, ascendancy node variant, and mastery effect       |

Two lines that differ only in their numbers have the same wording. The case ID is
`<game>/<kind>/<name>`, for example `poe1/mods/#% increased maximum Life`. A variant of a PoE 2
multiple-choice node is a case of its own, such as
`poe2/tree/ascendancy/Pathfinder/Brew Concoction/Acidic Concoction`. Its build has a
`<VariantOverride>`, and its control is the build without the node.

Some ascendancy nodes need other nodes. A `Master at Arms` Warband notable, such as
`poe2/tree/ascendancy/Master at Arms/Deadly Current`, needs one variant of `Lessons in War`.
`Sacred Unity` of `Spirit Walker` needs three other notables. The build and the control of such a
case have the needed nodes. A node that upstream never lets the player allocate, such as a
`Warband:` placeholder of `Master at Arms`, is not a case.

The `tree` cases use the target tree, `target_tree` in `docs/upstream-pins.toml`, because the
catalog reads the tree of a new upstream build. The base builds keep an older tree: a `tree` case
replaces the whole tree of its base.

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
tools/parity/capture_matrix.sh [--full-search] <poe1|poe2> <pob_repo> <pobrs-parity>/matrix <jobs> [kind...]
```

Without kinds, the capture writes the files of all kinds. With kinds, such as `tree`, it writes only
the files of those kinds and keeps the files of the other kinds. It always writes the base goldens.

`tools/parity/matrix/` generates the cases from the upstream data. The placement of a case is its
base and the regions that it replaces. A search finds the placement: it tries every base, and takes
the one on which the most values change. If no base changes, it adds an option that the line depends
on, then the skill that the line names, then the skills of other mechanics, and then puts the line on
an item.

The capture starts from the files that are in `<pobrs-parity>/matrix`, and treats each generated case
by its state there:

- **Saved case**: The capture calculates only the saved placement, and its control when it has one.
  The golden is always new. The case gets a search when the generator no longer gives this placement,
  such as after a change to the text of an item, or when the change has no usable effect there any
  more or stops upstream.
- **`no-effect` case**: A screening calculates all placements of the case, many in one process. The
  case gets a search when the screening finds an effect on one of them. The screening writes no
  values, because an earlier build in the process can change the output of a later one.
- **New case**: It gets a search.

A saved case that is no longer generated is dropped.

`--full-search` searches the placement of every case again. Use it after a major game patch, or after
a change to the base builds or to the generator of the cases: a saved placement stays valid, but
another one can now change more values. For PoE 2 it calculates about 70,000 builds in their own
processes, and the default capture about 9,000.

`matrix/upstream_errors.lua` lists the changes that stop upstream with an error in Lua. They are not
cases. The capture fails for any other change that stops upstream, and for a listed change of a
captured kind that does not stop upstream. Only a full search tries a saved case on its other
placements, so only it finds a saved case that stops upstream there.

`matrix/excluded.lua` lists cases whose upstream output depends on LuaJIT `pairs` iteration order of
string keys (random per process). Capture skips them so they do not enter the corpus, and fails if a
listed entry of a captured kind is no longer generated.

Upstream keeps state between builds in one Lua process. Each case runs in a new process, which is a
copy of a process that has loaded the data and the passive trees of the bases but no build. Thus no
case can change another case. Only a screening calculates more than one build in a process.

### Ledger

`crates/pob-parity/ledger/` lists the IDs of all known failures, by game:

- **Effect matrix and variations**: `<game>/<kind>/<name>`, `<game>/variations/<kind>/<name>`, and
  `<game>/output/<Table>`, split into `<game>/<kind>/<topic>.txt`, `<game>/variations/<kind>.txt`,
  and `<game>/output.txt`. `<Table>` is `MainHand`, `Minion`, or `OffHand`.
- **Output keys**: `<game>/output/<Key>` in `<game>/output.txt`, for a client value that changes one
  key in many comparisons (see below).
- **Corpus builds (golden output)**: `<game>/builds/<build_id>` (real) and
  `<game>/builds/synthetic/<build_id>` (synthetic) in `<game>/builds.txt`.
- **Corpus builds (upstream save)**: `<game>/saved/<build_id>` (real) and
  `<game>/saved/synthetic/<build_id>` (synthetic) in `<game>/saved.txt`.
  Parse, calculation, golden-file load, self load-and-save, and save I/O/XML errors cannot be
  ledgered.
- **Build planner files**: `<game>/build-export/<case>/<file>` in `<game>/build-export.txt`. Export
  errors and invalid planner JSON cannot be ledgered.

`verify` fails for a failing build, build planner file, matrix case, or variation that the ledger
does not have, and for a ledger entry that passes. An entry excuses every difference of its case,
except an entry with a client data reason (see below). The verify scorecard and `check` output list
the ledgered failures.

- A change to an upstream or parity corpus commit can add entries. A change to
  `extracted_tables` or its `client_build` can add entries only for cases that exercise the
  affected table in that game. When these pins stay the same, the ledger can only shrink, except
  for entries with a client data reason (see below).
  `task parity` checks this. Only gem tooltips use `stat_descriptions`, and no case compares them,
  so a change to that table permits no additions. A change to `costs`, `skills`, or `minions`
  permits additions for `skills` matrix cases of that game, a change to `skills` also for its
  `variations/granted` and `variations/skills` cases, and a change to `PoE` 1 `boss_skills`
  permits additions for `config` matrix cases.
- An entry can have a reason, such as an upstream error or a deferred feature. Put it on the line
  before the entry, after `#` and a space. `write-ledger` keeps it.
- `pobrs` follows the game client where its data differs from upstream. Such a difference is an
  entry with a client data reason, and a branch can add it without a pin change. The reason
  starts with the exact text `Client data:`, then names the client table and column that
  `pobrs` reads and the upstream `file:line` that the client value overrides. The marker applies
  only to the entry directly after the reason. The data parity ledger in
  `crates/pob-data-gen/ledger/` has the same rule, and its summary lists these entries in
  `client_data_additions`.
- A client data entry excuses only the output keys that differ because of the client value. The
  reason ends with these keys, such as `Keys: Life, Minion.Life`. A key is an output key as the
  comparison names it. The values are not in the ledger, because
  they change with each capture. `pob-parity diff` shows the keys of a case.
  - The case fails if a key that is not in the list differs. The check names these keys, so that
    an upstream sync sees a new difference in the case.
  - The entry is stale if no key in the list differs. The check names the keys.
  - A reason without keys does not load. Only a corpus build (golden output), a matrix case, or a
    variation has output keys, so only these and an output key can have a client data entry.
- A client data entry with the ID `<game>/output/<Key>`, such as `poe2/output/ActiveTrapLimit` or
  `poe2/output/MainHand.Speed`, excuses this one key in every comparison of the game that has
  output keys: corpus builds (golden output), base builds, matrix cases, and variations. Use it when
  a client value changes the key in many of them, or in a base build, which has no other entry.
  - The ID names the key, so the reason has no `Keys:` list. A reason with one does not load.
  - All other keys of these comparisons still compare. A comparison that differs only on such keys
    passes, and needs no entry of its own.
  - The entry is stale if no comparison differs on the key. The check and the scorecard show the
    number of comparisons that differ.
  - The entry excuses each value of the key. A wrong port of the same key is not found, so use the
    entries of the cases when only a few cases differ.
  - An entry without the client data reason excuses nothing, and is stale.
  - `pob-parity gaps` and `pob-parity diff` do not read the ledger, so they still list the key.

```text
# upstream reads the stats of the wrong weapon
poe1/mods/#% increased Damage
# Client data: Mods.Stat1Value overrides upstream Data/ModItem.lua:1234. Keys: Life, Minion.Life
poe2/mods/Added Life
# Client data: GameConstants.TrapBaseLimit overrides upstream Modules/CalcSetup.lua:1021
poe2/output/ActiveTrapLimit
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
  not its current variant. The [variations](#variations) test some changes that interact.
- A second gap behind the first one. A case has only one result, so a case on a skill that does not
  match fails for every line.
- A value that `pobrs` has and upstream does not have, unless the base build has it upstream.
- Values outside `mainOutput`, such as the breakdowns of the Calcs tab, tooltips, and the interface.

### Client patches

The matrix cases come from upstream's data, so they do not have the new lines of a client patch until
upstream exports the patch. After an export of a new client build, run the patch report:

```sh
mise exec -- task report:patch -- poe2
```

It compares `data/` with the commit at which the branch left `origin/main`, and lists:

- the new modifier lines that the engine does not parse. It checks each line alone, so it also lists
  the parts of a modifier with more than one line;
- the stats that a skill did not have before and that no stat set and not `skill_stat_map` maps;
- the added, removed, and changed rows of each table by ID, with the old and new values. For the
  tables with one row for each text of the game, such as the stat descriptions, it gives only the
  counts. It leaves out the numbers that each patch changes, such as `stat_order` and the groups of
  the passive tree.

### Scores

Each failing case is in the ledger. A case that differs only in the keys of game-wide entries
passes.

| Game | Kind      | Cases |  Pass | Fail | Not compared | No effect |
| ---- | --------- | ----: | ----: | ---: | -----------: | --------: |
| poe1 | `bases`   | 1,088 | 1,088 |    0 |            0 |       183 |
| poe1 | `config`  |   517 |   480 |   16 |           21 |       261 |
| poe1 | `mods`    | 4,557 | 4,555 |    2 |            0 |     3,708 |
| poe1 | `skills`  | 1,126 | 1,126 |    0 |            0 |         3 |
| poe1 | `tree`    |   535 |   535 |    0 |            0 |       254 |
| poe1 | `uniques` | 1,344 | 1,342 |    2 |            0 |         0 |
| poe1 | All       | 9,167 | 9,126 |   20 |           21 |     4,409 |
| poe2 | `bases`   | 2,601 | 2,601 |    0 |            0 |        38 |
| poe2 | `config`  |   270 |   257 |    0 |           13 |       357 |
| poe2 | `mods`    | 2,634 | 2,634 |    0 |            0 |     2,212 |
| poe2 | `skills`  | 1,624 | 1,622 |    2 |            0 |         7 |
| poe2 | `tree`    |   293 |   281 |   12 |            0 |       198 |
| poe2 | `uniques` |   494 |   494 |    0 |            0 |        13 |
| poe2 | All       | 7,916 | 7,889 |   14 |           13 |     2,825 |

## Variations

The matrix changes one thing in a small build. A variation changes two or more things at the same
time in a real build of the corpus or in a matrix case: lines, uniques, options, skill choices,
weapons, and the groups in Full DPS. It finds gaps of changes that interact.

A case is a base and a list of edits. The base is the name of a real build, such as
`pobbin_K8DSF7pAtrUa`, or the ID of a matrix case. An edit replaces a text that occurs once in the
build file. The case ID is `<game>/variations/<kind>/<name>`. Upstream and `pobrs` calculate the
same build file, and every key must match, as in the matrix.

| Kind       | Change                                                                     |
| ---------- | -------------------------------------------------------------------------- |
| `items`    | Items, lines, and weapons in a real build                                  |
| `skills`   | Skill groups, the main skill, and the groups in Full DPS, often with items |
| `config`   | Options, with other changes                                                |
| `granted`  | Each granted or triggered skill as the main skill                          |
| `disabled` | A weapon or the weapon swap that disables the main skill of a real build   |
| `party`    | The buffs that upstream exports for another build, as Party tab imports    |

People make the `items`, `skills`, `config`, and `party` cases. A case stays only if it tests
something that no other case tests: of the cases with the same base, the same upstream values, and
the same `pobrs` result, one stays. The capture generates the `granted` and `disabled` cases:

- `granted`: Of a real build, each enabled group from an item or the tree, and each triggered
  skill, that is not the main skill. Of the matrix cases, each group that the change grants. A
  skill is a case once for each base build.
- `disabled`: Of a real build, the first weapon of a fixed list that disables its main skill, and
  the weapon swap when it disables the main skill.

A `party` case replaces the `<Party>` element of a real build with `<ImportedBuffs>`. The text is
what upstream exports with "Export support" on: of another real build, of a matrix case with a link
skill, or Party Member Stats lines in the same format.

### Variation Files

`pobrs-parity/variations/<game>/` has these files:

- `cases/<kind>.jsonl`: the base and the edits of each case. The `granted` and `disabled` files are
  the output of the capture. The other files are its input.
- `golden/<kind>.jsonl.zst`: the upstream values of each case that differ from its base, as in the
  matrix.
- `base-golden.jsonl.zst`: the upstream values of each base, with the `MainHand`, `OffHand`, and
  `Minion` tables.

### Variation Capture

```sh
tools/parity/capture_variations.sh <poe1|poe2> <pob_repo> <pobrs-parity> <jobs>
```

`tools/parity/variations/` reads the real builds, the matrix, and the input cases. It calculates
each base and each case in a new process, as the matrix capture does. The capture stops when an input
case stops upstream. Capture the matrix first, because a variation can have a matrix case as base.

Do not add a case where two items disable each other, such as two rings with "Can't use other
Rings". Upstream disables the first key of `pairs(itemDisablers)` (`CalcSetup.lua:1466-1483`), and
the LuaJIT order of string keys changes between processes, so the golden of such a case is random.

Failing variations go in the same ledger as the matrix, in `<game>/variations/<kind>.txt`, with the
same rules.

### Variation Scores

Each failing case is in the ledger. "Not compared" has the cases that change only nested values that
the engine does not emit.

| Game | Kind       | Cases |  Pass | Fail | Not compared |
| ---- | ---------- | ----: | ----: | ---: | -----------: |
| poe1 | `disabled` |     8 |     8 |    0 |            0 |
| poe1 | `granted`  |   263 |   263 |    0 |            0 |
| poe1 | `items`    |   826 |   805 |    0 |           21 |
| poe1 | `party`    |    11 |    11 |    0 |            0 |
| poe1 | `skills`   |   648 |   645 |    0 |            3 |
| poe1 | All        | 1,756 | 1,732 |    0 |           24 |
| poe2 | `config`   |    35 |    30 |    1 |            4 |
| poe2 | `disabled` |     7 |     7 |    0 |            0 |
| poe2 | `granted`  |   395 |   354 |   41 |            0 |
| poe2 | `items`    |   650 |   627 |    6 |           17 |
| poe2 | `party`    |     6 |     6 |    0 |            0 |
| poe2 | `skills`   |   620 |   580 |    3 |           37 |
| poe2 | All        | 1,713 | 1,604 |   51 |           58 |

### Ledger Entries

`crates/pob-parity/ledger/` has 97 entries, each with a reason. 59 PoE 2 entries come from an
upstream bug at the pinned commit or a first-calculation quirk of upstream. PoE 1 has none of them.
The other 38 are [client data](#ledger-entries-of-client-data).

| Upstream bug                                                                                                                                                                                                                                                                                           | Entries |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------: |
| `PassiveTree.lua` puts the lines and mods of every option of a multiple-choice node into the node for display, and `PassiveSpec.lua` processes allocated ascendancy nodes again, so a node with no option selected gets the stats and granted skills of all its options (including Infernal Covenant). |      50 |
| Living Lightning II shows its minion skills on the player, where their `timeOverride` is 0, so upstream computes an infinite speed. `pobrs` ignores a `timeOverride` of 0.                                                                                                                             |       2 |
| Living Lightning gets its `BaseFlag` tag from the first granted effect of its gem, which has no base flags, so upstream does not apply "+2 to Limit" of temporary minion skills (Expendable Army) to it.                                                                                               |       2 |
| `ModParser.lua` writes `SupportedGemProperty` without `keyOfScaledMod`, so upstream adds the amulet mod again without scaling and counts Carnage Heart's "+4 to Level of Enfeeble Skills" twice.                                                                                                       |       1 |
| Upstream selects `Punch` only on its first calculation after a tree load (`wS-S5R5EYZfC/wand_stale_last`), and the `MainHand` table, whose missing values come only from failing cases.                                                                                                                |       2 |
| `Export/Scripts/minions.lua` writes the attack speed of Raging Spirits without its value.                                                                                                                                                                                                              |       1 |
| `ModParser.lua` does not parse "Non-Instant Skills with Cooldowns have +1 Cooldown use" (Expert Planning).                                                                                                                                                                                             |       1 |

### Ledger Entries of Client Data

22 PoE 1 entries and 16 PoE 2 entries follow the game client where its data differs from upstream.
The PoE 1 values are stats of `Metadata/Monsters/Monster.ot`, the template of all monsters and of the
minions of the player:

| Game | Client data                                                                                                                               | Entries |
| ---- | ----------------------------------------------------------------------------------------------------------------------------------------- | ------: |
| poe1 | `critical_ailment_dot_multiplier_+`, `monster_ignite_damage_+%_final`, and `monster_poison_damage_+%_final` for the ailments of the enemy |      20 |
| poe1 | Trap and mine limits of minions, as two output keys                                                                                       |       2 |
| poe2 | `SkillGems.GemColour` of the Spell Totem meta gem                                                                                         |       6 |
| poe2 | `ActiveSkills.SkillTotem` of Mortar Cannon                                                                                                |       1 |
| poe2 | `GameConstants.TrapBaseLimit`, as one output key                                                                                          |       1 |
| poe2 | `GameConstants` `BaseRageLossDelayMs` and `BaseRageLossPerMinute`, as four output keys                                                    |       4 |
| poe2 | `stun_base_duration_override_ms` of `Metadata/Monsters/Monster.ot` for the stun duration of the enemy, as four output keys                |       4 |

The two damage stats of the template do not apply to the ailments of the minions of the player:
version 3.19.0 removed these penalties from minions, and the template keeps them for other monsters.

The effect matrix leaves out `Acidic Concoction stat set 2` and `Earthquake stat set 2`
(`tools/parity/matrix/excluded.lua`): upstream applies their two radius stats in `pairs` order, which
LuaJIT changes for each process.

## Build Planner Files

The check also compares the in-game build planner files (`.build`, `Modules/BuildExportPoE2.lua`)
of the PoE 2 corpus builds and of edited copies of them with the files of upstream. It imports each
build as the app does, and writes the planner files of the share popover after a load:

- `selected.build`: the first tree, skill set, and item set, with the default texts of upstream.
- `active.build`: the active sets, with a name, an author, and a two-line description.
- `loadouts/`: the files of "Export all loadouts".

Upstream lists passives and item slots in hash order, so the check sorts them. A file must also have
the same lines as the file of upstream. Invalid JSON on either side is a hard failure and cannot be
ledgered. Failing files that differ because of an upstream bug go in
`crates/pob-parity/ledger/<game>/build-export.txt` as `<game>/build-export/<case>/<file>`, with the
same ledger rules as the effect matrix.

`pobrs-parity/build-export/poe2/edited/` has the edited copies (`<build>.<edit>.xml`), and
`upstream/<case>/` the files of upstream, or `error.txt` when upstream fails on the build. Each
PoE 2 corpus build and each copy must have a folder. Capture them again after a change:

```bash
tools/parity/capture_build_export.sh <PathOfBuilding-PoE2> <pobrs-parity>
```

## Minion Stats

Upstream keeps the stats of the minion of the main skill in the `Minion` table of `mainOutput`.
`pobrs` writes them with the prefix `Minion.`, for example `Minion.TotalDPS`. Both engines do this
for the minions of skills and for specters, and the PoE 2 engine also for companions. The golden
files have only the scalar keys of `mainOutput`, so `verify` does not compare these stats. It
compares `FullDPS`, which includes the minions.

## PoE 2 Golden Capture

`tools/parity/capture.lua` loads all builds of its input directory in one LuaJIT process. Upstream
state from one build changes the output of a later build. Capture each PoE 2 build in a new
process, with only that XML file in the input directory.

The frozen PoE 2 bundles `tree-poe2-0_3.json` and `tree-poe2-0_4.json` include switchable node
`options`. These options give a build such as `pobbin_Gzc3q_zSVl34` its class-specific stats.
For example, a Witch uses `Entropy` with `DurationMod` 1.93.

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
- **Rolls of an advanced copy (PoE 2)**: `+30(30-33)` keeps the value `+30` and drops the range, so
  the line has no roll slider. Upstream finds the affix of the header or keeps the range with the
  roll.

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
- **Keystone names**: The parser reads keystone names from all committed passive trees and the
  timeless jewel keystones of `data.legion.nodes`. Upstream `data.keystones` does not have the
  timeless keystones, `Warlord's Call`, or `Worship the Blightheart`, so upstream does not parse
  them. Game facts come from the client data, and `pobrs` uses that data instead of upstream
  copies.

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
- **Granted skills**: An `ExtraSkill` modifier of a `Grants Skill` line holds the skill name of the
  line, not a skill id. The parser does not check that the skill exists. The passive tree tooltip
  finds the skill in the game data, and shows a line of a skill that no gem has as unsupported, as
  upstream does. The socket groups of the build grant the skill.
- **Keystone names**: The parser also parses the timeless jewel keystone names of
  `data.legion.nodes`. Upstream `data.keystones` does not include them.
- **Class prefixes**: The class names of a line such as `Warrior: +10 to Strength` come from the
  `PoE` 2 passive trees. Upstream `PoE` 2 uses the 7 `PoE` 1 class names
  (`ModParser.lua:1467-1473`). Thus `Warrior:` lines parse and `Scion:` lines do not.

Game facts come from the client data, and `pobrs` uses that data instead of upstream copies.

The parser does not read these lines, because another module reads them or they belong to removed
content: the conqueror lines of Timeless Jewels, the radius lines of jewels, and the lines about
socketed gems, socket colors, and curses that an item casts.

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
