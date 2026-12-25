---
name: update-game-data
description: >-
  Update pobrs game data, passive trees, trade data, and art for a new GGG client patch or league
  from the local game installs, and report what the patch changes and what pobrs does not support
  yet. Use when a game has an update, when bumping client_build or tree versions, or when updating
  .datc64 schemas. sync-upstream uses these steps for a new client build.
---

# Update Game Data for a GGG Patch (No Upstream)

Use this workflow when Grinding Gear Games ships a new client patch or league and you want to
update `data/` directly from local game installs and GGG's public endpoints without waiting for an
upstream PathOfBuilding commit. No upstream checkout, Docker, or Lua is required to export.

To check for both an upstream change and a game update, start with `sync-upstream`. It decides
whether this work is a PR of its own or the first part of a sync.

Follow `AGENTS.md`: work in an isolated worktree, keep PoE 1 and PoE 2 rules separate, and open a
ready PR with committed `data/`.

## Prerequisites

- Local PoE 1 and/or PoE 2 clients installed and fully patched. Launch each client first so
  patching completes. On macOS, defaults are
  `~/Library/Application Support/Path of Exile/Content.ggpk` and
  `~/Library/Application Support/Path of Exile 2/Content.ggpk` (override with `POE1_INSTALL` or
  `POE2_INSTALL` for Steam `Bundles2` folders).
- Network access at export time for GGG's PoE 1 passive tree export
  (`grindinggear/skilltree-export`), GGG's PoE 1 Atlas tree export
  (`grindinggear/atlastree-export`), and trade stats API (`/api/trade/data/stats`,
  `/api/trade2/data/stats`).
- The PoE 2 target passive tree and Atlas tree have no GGG export used by `pobrs`. Their data and
  art come from the local PoE 2 install at `client_build`, so the PoE 2 install must be at that
  build.

## Steps

### 1. Update `client_build` in `docs/upstream-pins.toml`

1. Read the installed client build number (`CFBundleVersion` in
   `<install folder>/<game>.app/Contents/Info.plist`, or inspect the build number reported when an
   export fails on mismatch). The client sets this number before its update is complete. The export
   checks the files, and fails with `has not finished its update` until the download is done.
2. Update `client_build` under `[poe1]` and/or `[poe2]` in `docs/upstream-pins.toml`. Leave
   `commit` unchanged until you sync upstream with `sync-upstream`.

### 2. Check `.datc64` schemas without upstream

1. Build `pob-data-gen` and run `mise exec -- task export:data` to see whether any `.datc64` table
   layout changed in the patch.
2. Recognize schema layout failures:
   - **Shrunk or shifted row width**: `pob-game-files` (`DatTable::parse`) fails with
     `columns need <width> bytes but a row has <row_len>`.
   - **Inserted or shifted column without shrinking**: `width <= row_len` passes, but extraction
     fails with invalid UTF-16 strings, out-of-range foreign key indices, or corrupted values in
     the table being extracted.
   - **Missing table or column**: `schema table <name>` or `column <name>` not found.
3. Update `crates/pob-data-gen/schemas/{poe1,poe2}.json` without upstream:
   - **Important**: do **not** drop in `poe-tool-dev/dat-schema` (`schema.min.json`) directly. Its
     column names differ from `pobrs`'s `spec.lua`-derived column names across most read tables
     (for example `BaseItemTypes.ItemClass` vs `ItemClassesKey`, `ActiveSkills.DisplayName` vs
     `DisplayedName`, `Mods.Stat1` vs `StatsKey1`).
   - Instead, use `poe-tool-dev/dat-schema`'s latest release (and the `row_len` reported by
     `pob-game-files`) as a column-layout diff reference to see which columns GGG added, removed,
     or resized.
   - Edit only the changed table entries in `crates/pob-data-gen/schemas/<game>.json` in place,
     preserving every column name that `pob-data-gen` reads and adding/removing unnamed filler
     columns (such as `{"type":"Int"}` or `{"type":"Key"}`) or updating column types so offsets
     and row width match the new `.datc64` file.
   - Later, when syncing with upstream, `task update:schema` refreshes both schemas from upstream
     `src/Export/spec.lua` and reapplies `crates/pob-data-gen/schemas/poe2-overrides.json` for the
     pobrs-owned PoE 2 Atlas columns. If a client patch shifts an overridden column, update
     `poe2-overrides.json` as well.

### 3. Add a new passive tree version (league launch or tree update)

Skip this step for minor patches without a new passive tree version.

1. PoE 1: check `grindinggear/skilltree-export` for the new GGG release tag (for example `3.31.0`
   or a hotfix tag such as `3.31.1`). PoE 2 needs no tag: the export reads the tree data and art
   of `target_tree` from the local PoE 2 install at `client_build`.
2. Update `docs/upstream-pins.toml`:
   - Append the new version (and PoE 1 `_ruthless`, `_alternate`, `_ruthless_alternate` variants
     that the tag publishes) to `trees`.
   - Update `target_tree` to the new version.
   - PoE 1: add `<version>=<tag>` to `tree_art` (variants reuse the base version's tag). PoE 2:
     do not add a `tree_art` entry. The PoE 2 asset export rejects one.
   - Leave older tree versions untouched: PoE 1 versions without a `tree_art` tag and PoE 2
     versions other than `target_tree` keep their `data/tree-<game>-*.json` bundles and
     `data/assets/<game>/` art frozen automatically.
3. Update `default_tree_version` in `crates/pob-data-gen/src/lib.rs` to match `target_tree`.
   Then move the Atlas tree to the same version. The unit test
   `default_atlas_trees_follow_the_target_trees` fails until both games do this:
   - PoE 1: add `<version>=<tag>` of `grindinggear/atlastree-export` to `[poe1] atlas_trees`. If
     GGG has not published the Atlas tag yet, stop and report it to the owner.
   - PoE 2: append the bare version (for example `"1_1"`) to `[poe2] atlas_trees`. Do not add a
     tag: the pins check rejects it. The export reads only the newest listed version from the
     client, and the older versions stay frozen in `data/`.
   - Set `default_atlas_tree_version` of the game to the new version.
4. If GGG added or moved PoE 1 ascendancy anchors or extra nodes, update
   `data-src/poe1/tree/ascendancies.toml`. If PoE 2 added connector or orbit art, update
   `data-src/poe2/tree/connectors.toml` and `data-src/poe2/tree/orbits/`.

### 4. Re-export game data, trees, trade data, and visual assets

The export of a new `client_build` also re-exports the newest PoE 2 Atlas tree
(`data/atlas-poe2-<version>.json`) and its art (`data/assets/poe2/atlas/<version>/`) from the
client. A patch that changes the Atlas in the same league changes that bundle. At a new league,
first append the new version (step 3), or the export writes the new Atlas over the bundle of the
old version.

1. Run the full export (no `POB1_DIR`/`POB2_DIR`, no Docker, no Lua):

   ```sh
   mise exec -- task export:data
   ```

2. Handle expected patch-driven failures:
   - **Removed or renamed skills**: a `#skill` or `#set` in `data-src/<game>/skills/*.txt` that no
     longer exists in the client fails the export. Remove or rename the entry in `data-src/`.
   - **New gems**: a released client gem without a `#skill`, or a new additional skill of a gem,
     fails the export. Add a `#skill` with its rules to the template of its attribute. If the gem is
     not usable in the game yet, add it to `data-src/<game>/skills/without_template.toml` instead,
     and name it in the PR.
   - **New uniques or bases**: add new unique item texts in `data-src/<game>/uniques/` if desired
     (or wait for the next `sync-upstream` pass).
   - **Trade data refresh**: `export_trade.sh` fetches GGG's live `/api/trade/data/stats` and
     `/api/trade2/data/stats`. It fails (keeping the committed file) if a required stat category
     is missing or a modifier, pool, or base required by the generator is missing. Update
     `data-src/poe1/drop_only.toml` or `crates/pob-data-gen/src/extract/data_files/trade/` instead
     of skipping inputs.
   - **PoE 2 skill icons**: `export-assets` fails if a granted effect icon is missing from both
     `gem_icons` and unshown `ActiveSkills` rows. Inspect the changed skill or icon path.
   - **PoE 2 Atlas tree**: `export-atlas-tree poe2` fails when the install is not at
     `client_build`, when the graph file (`metadata/atlasskillgraphs/atlasskillgraph.psg`) is not
     version 3 or has new orbit slots, or when a table column moved. The tests in
     `crates/pob-data-gen/tests/tree/atlas_poe2.rs` hold the counts of `1_0` (281 nodes, 7 trees
     with budgets 75, 32, 24, 31, 36, 35, and 36, 47 choice nodes, 5 free nodes, and 3 Masters of
     12 keystones). When GGG changes the Atlas, check the change in the game client, then update
     those counts. Open the tree in the Atlas tool and check the art, the pills, and the Masters
     tab.
3. Run the export again and verify that `git status` shows no further changes.

### 5. Export item art and check timeless tables

1. Refresh base and unique item art from the patched installs (`data/assets/<game>/items/`):

   ```sh
   mise exec -- task export:game-files
   ```

   Explain any large count change and note any `not_downloaded` entries in the summary.

2. Run the read-only PoE 1 timeless jewel check:

   ```sh
   mise exec -- task check:timeless
   ```

   Report `legion_id_mismatches`, `differing_cells`, and `comparison.index`. When the client
   tables or target tree changed, run `task export:legion`, `task export:timeless`, and
   `task export:data` in order.

### 6. Read the patch report

1. Report the changes of the data for each updated game:

   ```sh
   report="$(mktemp -d)/patch-report.md"
   mise exec -- task report:patch -- poe2 >"$report"
   echo "$report"
   ```

2. Check the **Changes** against the GGG patch notes of each version between the two client builds.
   A change in only one of them is an exporter bug, a server-side change, or a change that GGG does
   not list. Find out which. Explain each removed row: a shifted column can also remove rows.
   The report does not read `data/trade-*.json`, `data/display-*.json`, and the PoE 1 Ruthless tree
   and Atlas. Check them with `git diff --stat -- data`, and read the diff of each one that changed.
3. Sort each entry of **Not supported yet**:
   - **Not for a build**: map, monster, and drop modifiers. No action.
   - **A part of a longer modifier**: the report checks each line alone. Check the full modifier.
   - **New wording or stat of a mechanic that the engine has**: add it to the parser or to
     `data-src/<game>/skill_stat_map.json`, with a test.
   - **New mechanic**: do not guess its rules. If upstream supports it, port it in the sync. If not,
     list it in the PR as not supported yet.
4. After an edit in `data-src/`, run `task export:data` and the report again.

### 7. Triage `task data:parity` differences (when upstream checkouts are available)

If pinned upstream checkouts and Docker are available locally, run:

```sh
mise exec -- task data:parity
```

Because `client_build` is now ahead of upstream's pinned export, differences are expected. Triage
every failure into one of two buckets:

- **Schema or extractor bug**: shifted column offsets, garbled strings, dropped rows, or broken
  parsing. Fix the schema or extractor in `crates/pob-data-gen` and add a unit test. Never hide an
  extractor bug in a ledger.
- **Genuine GGG client patch change**: new bases, rebalanced gem levels, changed mod values, or
  renamed stats that upstream has not exported yet. Record the expected differences with a clear
  reason in `crates/pob-data-gen/ledger/<game>/<table>.txt` (permitted because `client_build`
  changed). Remove any stale ledger entries that the patch resolved.

### 8. Verify engine tests, parity, and open pull request

1. Run the verification suite:

   ```sh
   mise exec -- task lint
   mise exec -- task test
   mise exec -- task parity
   ```

   If a client balance or stat change alters corpus build outputs in `task parity`, inspect the
   diff: fix any newly exposed engine bug, or note expected patch drift if upstream goldens are
   still on the older patch.

2. Commit `docs/upstream-pins.toml`, any schema/code/`data-src/`/ledger updates, and the
   re-exported `data/`.
3. Open a ready GitHub PR summarizing:
   - old and new `client_build` (and tree version changes if any);
   - schema changes made without upstream;
   - the main changes of the patch report, and the lines, stats, and mechanics that are not
     supported yet;
   - trade, item art, and timeless check summaries;
   - `task data:parity` triage (ledger additions vs bug fixes) and `task lint`/`test`/`parity`
     results.
