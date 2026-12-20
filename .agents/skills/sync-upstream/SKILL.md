---
name: sync-upstream
description: >-
  Sync pobrs with the latest default branch commits of PathOfBuilding (PoE 1) and
  PathOfBuilding-PoE2 (PoE 2). Use when updating docs/upstream-pins.toml, re-exporting game data
  or passive trees, refreshing pobrs-parity golden snapshots, or porting upstream Lua calculation
  changes.
---

# Sync Upstream PathOfBuilding Repos

Always sync both PoE 1 and PoE 2 to the latest commit of each upstream GitHub default branch. Do not
sync to release tags or older commits, and do not ask which game or commit to sync.

Follow `AGENTS.md`: work in an isolated worktree, keep PoE 1 and PoE 2 rules separate, and commit
the re-exported game data (`data/`) with the updated pins. Leave the `pobrs` PR open for review.

## Prerequisites

- Sibling checkouts (or explicit overrides):
  - PoE 1: `../PathOfBuilding` (`PathOfBuildingCommunity/PathOfBuilding`)
  - PoE 2: `../PathOfBuilding-PoE2` (`PathOfBuildingCommunity/PathOfBuilding-PoE2`)
  - Parity corpus: `../pobrs-parity` (`myang3577/pobrs-parity`)
- Docker Desktop running (exporters and golden capture run inside `pobrs-lua-parity:latest`).
- Both game clients installed and updated (the item art export reads them). On macOS:
  `~/Library/Application Support/Path of Exile/Content.ggpk` and
  `~/Library/Application Support/Path of Exile 2/Content.ggpk`.

## Steps

### 1. Inspect current pins and upstream diffs

1. Read `docs/upstream-pins.toml` for the pinned `[poe1]`, `[poe2]`, and `[parity]` commits and
   target tree versions.
2. Fetch both upstream repos and resolve each target SHA from the GitHub default branch:

   ```sh
   branch="$(gh repo view PathOfBuildingCommunity/<repo> \
     --json defaultBranchRef --jq .defaultBranchRef.name)"
   git -C ../<repo> fetch origin --tags
   git -C ../<repo> rev-parse "origin/$branch"
   ```

3. Resolve each target SHA once and use it for the whole sync. The default branch can move during
   the work. Leave later commits for the next sync.
4. If a game's pin equals its target SHA, that game is current and needs no changes. If both games are
   current, report that and stop.
5. Inspect `git log --stat <pin>..<target>` for each remaining game and classify changes:
   - **Data and assets**: `src/Data/`, `src/TreeData/`, `src/Assets/`, `src/Export/` (gems, items,
     uniques, passives, timeless LUTs, and static visual art). `export_assets.sh` does not read
     upstream checkouts, so changes in `src/Assets/`, `src/TreeData/legion/`, `src/TreeData/*.png`,
     or PoE 2 orbit art must be ported by hand (step 3.1).
   - **Tree version bump**: new version directory under `src/TreeData/<version>/tree.lua`.
   - **Engine or rule changes**: `src/Modules/Calc*.lua`, `ModParser.lua`, `Item.lua`,
     `PassiveSpec.lua`, `Data*LookUpTableHelper.lua`, or `src/Classes/TreeTab.lua`.
   - **Hand-written skill rules**: `src/Export/Skills/*.txt`, `src/Data/SkillStatMap.lua`, and the
     `ModFlag`, `KeywordFlag`, and `SkillType` tables of `src/Data/Global.lua`, which pobrs keeps
     in `data-src/<game>/` (see `data-src/README.md`).
   - **Hand-written rule tables**: the upstream sources of the table in `data-src/README.md`
     (`Modules/ConfigOptions.lua`, `Modules/BuildDisplayStats.lua`, `Modules/CalcSections.lua`,
     `Modules/Data.lua`, and the small `Data/` maps).
   - **Trade query mod generator**: `src/Classes/TradeQueryGenerator.lua` and
     `src/Classes/TradeHelpers.lua` of both games, and the `tradeHashes` code of PoE 2
     `src/Export/Scripts/mods.lua` and `src/Export/Scripts/soulcores.lua` (see step 3).
   - **Hard-coded item table rules**: diff the upstream sources of the rules in
     `crates/pob-data-gen/src/game_data/item_tables/` (`RUNE_INFLUENCES` and the Time-Lost jewel
     radius prefix of `PoE` 2 `src/Modules/Data.lua`, and the planner normalization of
     `src/Classes/Item.lua`) and port their changes.
6. Report the summary (old pin, target SHA, changed areas, tree version change) and continue.

### 2. Update upstream checkouts and pins

1. Check out the target SHA(s) in `../PathOfBuilding` and `../PathOfBuilding-PoE2`.
2. Update `commit` in `docs/upstream-pins.toml`. Set `client_build` of each game to the build of the
   installed client (`CFBundleVersion` of `<install folder>/<game>.app/Contents/Info.plist`). Open
   each client first and let its update finish.
3. For a tree version bump, set `target_tree` and make `trees` in `docs/upstream-pins.toml` the
   upstream `treeVersionList` (`src/GameVersions.lua`), in its order, with every ruthless and
   alternate tree. Add the new version to `tree_art` of the game as `<version>=<tag>`: the tag
   of `tree_art_repo` (GGG's passive tree export) that upstream `TreeData/<version>/` came from.
   Compare the sheets of upstream with the `assets/` of the tag; it can be a patch tag, such as
   `3.29.1` for `3_29`. The PoE 1 ruthless and alternate variants use the base version's tag.
   Make sure the tags cover `target_tree`. Then update:
   - `crates/pob-data-gen/src/lib.rs` (`default_tree_version`; a test compares it with the pins)

#### Port and verify passive tree changes

1. Diff these files between the old and new pins:
   - PoE 1 `fix_ascendancy_positions.py`. Port changes to anchors and extra nodes to
     `data-src/poe1/tree/ascendancies.toml`. Port changes to tag stripping and group placement to
     `crates/pob-data-gen/src/tree/export/poe1/`.
   - PoE 2 `src/Export/Scripts/passivetree_ggg.lua`. Port tree conversion changes to
     `crates/pob-data-gen/src/tree/export/poe2/`, and port any `connectionArt`, `tree.assets`, or
     orbit art changes to `data-src/poe2/tree/connectors.toml` and `data-src/poe2/tree/orbits/`.
     The tree exporter reads placement distances from the `Ascendancy` table of the pinned PoE 2
     client.
   - Both games' `src/Classes/PassiveTree.lua`. Port changes to tree conversion to the matching game
     under `crates/pob-data-gen/src/tree/export/`. Update the shared graph code there for
     game-neutral edge rules.
2. Export the tagged trees to a scratch directory:

   ```sh
   mise exec -- cargo build --release --locked -p pob-data-gen --features game-files
   tree_out="$(mktemp -d)"
   mise exec -- tools/data-gen/export_tree.sh poe1 "$tree_out"
   mise exec -- tools/data-gen/export_tree.sh poe2 "$tree_out" "<pinned PoE 2 install>"
   ```

3. Use `target/release/pob-data-gen compare-json <reference.json> <export.json>` to compare each
   tagged export with the same version's committed bundle. Review changes against the pinned
   upstream `src/TreeData/<version>/tree.lua` and the changes you ported. For a new version,
   verify its node IDs, stats, choices, links, and ascendancy positions against that upstream
   tree. Check that the exports include both target trees and all tagged PoE 1 variants in
   `trees`. Verify that the full export leaves the frozen tree bundles byte-identical.

### 3. Re-export game data and verify exporters

1. Port the changes of the hand-written sources into `data-src/<game>/` by hand. For each
   upstream source in `data-src/README.md`, read `git diff <pin>..<target> -- <file>` and make the
   same change in its `data-src` file:
   - **Rule tables** (`config_options/`, `display.json`, `constants.toml`, and small `Data/` maps):
     - TOML maps keep the upstream order and comments. A `data.misc` entry keeps its upstream Lua
       expression.
     - `display.json` keeps the shape of the exported key. The section files of `config_options/`
       keep the rows in upstream order, with the form that `data-src/README.md` gives. For a changed
       `apply` function, write the modifiers that it adds as the `effects` of the option or choice,
       in the shape of the other options.
     - A new field that the app does not know fails the export. Add it to the types of
       `crates/pob-data-gen` first.
   - **Skill rules** (`skills/*.txt`, `global.toml`, and `skill_stat_map.json`):
     - Port skill directives and table fields into `skills/*.txt`. Keep the final definition when
       upstream repeats a skill ID. Add new template file names to `TEMPLATES` in
       `extract/skills/<game>/mod.rs`. Add new flag and skill type names to `global.toml` before
       using them in a template. The skill exporter reports the location of unsupported syntax.
     - Port `Data/SkillStatMap.lua` by stat id into `skill_stat_map.json`. Keep explicit `null`
       for unused scaling fields and `skill_flag`. The flag masks and `SkillType` names must be
       defined in `global.toml`.
     - Run `mise exec -- task data:parity`. It encodes the pinned upstream `Data/SkillStatMap.lua`
       with `stat_map_codec.lua` and compares it with `skill_stat_map.json` by stat id. Record
       intended differences with reasons and expected values in
       `crates/pob-data-gen/ledger/<game>/skill_stat_map.txt`.
   - **Uniques, rares, and Foulborn**:
     - Diff upstream `src/Data/Uniques/*.lua`, `src/Data/Uniques/Special/`, `src/Data/Rares.lua`,
       and `src/Data/ModFoulbornMap.jsonc` between `<pin>..<target>` and port the hunks into
       `data-src/<game>/uniques/`, `data-src/<game>/rares.txt`, and `data-src/poe1/foulborn.toml`.
     - Diff `data.keystones` in PoE 2 `src/Modules/Data.lua` and update
       `data-src/poe2/uniques/special/keystones.toml`.
     - Port `src/Data/Uniques/Special/Generated.lua` changes to the special unique sources in
       `data-src/<game>/uniques/special/` or to the generators in
       `crates/pob-data-gen/src/game_data/uniques/` (`generated_poe1.rs`, `generated_poe2.rs`,
       and `watchers_eye.rs`).
     - `pob-data-gen build-uniques` reads `data-src/` directly and builds the `uniques`, `rares`,
       `viscera`, and `foulborn` bundle keys in Rust without Lua.
   - **Minions and boss skills** (`minions/`, `boss_skills.json`):
     - Diff upstream `src/Export/Minions/{Minions,Spectres}.txt`,
       `src/Export/Enemies/BossSkills.txt`, the `oldMethod` table of
       `src/Export/Scripts/bossData.lua` (hardcoded base damages), the `Atziri Flameblast` Uber
       modifier of `src/Modules/ConfigOptions.lua`, and `src/Data/BossSkills.lua` between
       `<pin>..<target>` and port any hand-written directive changes into
       `data-src/<game>/minions/` and `data-src/<game>/boss_skills.json` before re-exporting.
   - **Frozen visual assets and PoE 2 orbit art**:
     - `export_assets.sh` reads only local game installs, GGG `tree_art` tags, `data-src/`, and
       committed `data/assets/<game>/`. Changes to upstream static art do not come in automatically.
     - Diff `src/Assets`, `src/TreeData/legion`, `src/TreeData/*.png`, and PoE 2 orbit art
       (`src/TreeData/<version>/orbits/` plus `connectionArt` and `tree.assets` in
       `src/Export/Scripts/passivetree_ggg.lua`) between `<pin>..<target>`.
     - Copy changed frozen files into `data/assets/<game>/` (and changed PoE 2 orbit files into
       `data-src/poe2/tree/orbits/`).
     - Update the matching entries in `data/assets/<game>/manifest.json` (for frozen assets) or
       `data-src/poe2/tree/connectors.toml` (for PoE 2 connectors).
     - Re-run the asset export (`task export:data` or `tools/data-gen/export_assets.sh`) so
       game/GGG art is regenerated and `export_hash` is recomputed.
   - **Trade query mods** (`data/trade-<game>.json`):
     - Diff these upstream files between `<pin>..<target>` and port their changes to the Rust
       generator in `crates/pob-data-gen/src/extract/data_files/trade/`:
       - `src/Classes/TradeQueryGenerator.lua` of PoE 1 to `poe1/`, and of PoE 2 to `poe2/`
         (categories and masks in `categories.rs`, special cases and line matching in
         `rules.rs`, mod sources in `sources.rs`, and the source order in `mod.rs`).
       - `swapInverse` of `src/Classes/TradeHelpers.lua` to `rules.rs` of the same game.
       - The `tradeHashes` code of PoE 2 `src/Export/Scripts/mods.lua` to
         `crates/pob-data-gen/src/extract/mods/pools.rs`, and of
         `src/Export/Scripts/soulcores.lua` to `crates/pob-data-gen/src/extract/data_files/runes.rs`.
       - The drop-only mod lists of PoE 1 `src/Data/IncursionDropOnly.lua` and
         `src/Data/DelveDropOnly.lua` to `data-src/poe1/drop_only.toml`.
     - Add a unit test in `trade/tests/` for each changed rule.
     - Run `mise exec -- task data:parity`. It runs the export with upstream's
       `Data/TradeSiteStats.lua` as the API input and compares the query mods with upstream's
       `Data/QueryMods.lua` by mod group and trade stat id. Record each verified client or upstream
       difference with its reason in `crates/pob-data-gen/ledger/<game>/trade.txt`. Remove the
       entries that no longer differ.
     - Export both games to a scratch directory against the live trade API and compare each file
       with the committed one:

       ```sh
       mise exec -- cargo build --release --locked -p pob-data-gen --features game-files
       trade_out="$(mktemp -d)"
       mise exec -- tools/data-gen/export_trade.sh poe1 "$trade_out" "<PoE 1 install>"
       mise exec -- tools/data-gen/export_trade.sh poe2 "$trade_out" "<PoE 2 install>"
       target/release/pob-data-gen compare-json data/trade-poe1.json "$trade_out/trade-poe1.json"
       target/release/pob-data-gen compare-json data/trade-poe2.json "$trade_out/trade-poe2.json"
       ```

       Explain each difference: a ported generator change, a client change, or a GGG API text
       change. The export fails when the API lacks a required stat category or when a modifier,
       pool, or base that the generator needs is missing. Fix the generator or
       `data-src/poe1/drop_only.toml` for the new client instead of skipping the input.
2. If upstream `src/Export/spec.lua` changed, refresh the vendored `.datc64` JSON schemas in
   `crates/pob-data-gen/schemas/`:

   ```sh
   mise exec -- task update:schema \
     POB1_DIR=<path-to-PathOfBuilding> \
     POB2_DIR=<path-to-PathOfBuilding-PoE2>
   ```

3. Export constants, all passive trees in `trees`, game data, affixes, timeless LUTs, the display
   lists of the sidebar and the Calcs tab (`display-<game>.json`), and visual assets
   (`assets/<game>/manifest.json` and PNG/atlas sheets, with the tree art of each version in
   `trees`) into the worktree's `data/` directory. Pass absolute upstream paths when working in
   `~/agent-worktrees/pobrs/`. Development runs load the workspace `data/`. Packaged builds load
   the same data from their platform resources.

   ```sh
   mise exec -- task export:data \
     POB1_DIR=<path-to-PathOfBuilding> \
     POB2_DIR=<path-to-PathOfBuilding-PoE2>
   ```

   The game-data, constants, and trade exports extract the tables of `extracted_tables` (`bases`,
   `mods`, `costs`, `flavour_text`, `essence`, `stat_descriptions`, `skills`, `minions`, PoE 1
   `boss_skills`, PoE 2 `liquid_emotions`, PoE 1 `enchantments`, `cluster_jewels`, `crucible`, and
   `tattoos`, and the `Data/*.lua` tables such as `Misc`, `CurrencyNames`, and `ModRunes`) from
   both local installs (`POE1_INSTALL` and `POE2_INSTALL`) using the vendored JSON schemas, and
   the asset export reads the UI art (and the PoE 2 gem art) from the same installs. Both installs
   must match the pinned `client_build`. The export also downloads the `tree_art` tags from
   GitHub. Run `mise exec -- task data:parity` to check extracted tables (and `legion`, which the
   export keeps frozen in `data-src/<game>/timeless/legion.json` so that it matches the timeless
   jewel tables) against upstream. The `skills` table runs the directives of the skill templates of
   `data-src/<game>/skills/` on the game tables, so port the template changes of the new pin first
   (step 1). A `#skill` or `#set` that the client no longer has fails the export, as upstream's
   script does: remove or rename it in the template.

4. Export the item art of both games from the local game installs (`data/assets/<game>/items/`):

   ```sh
   mise exec -- task export:game-files \
     POB1_DIR=<path-to-PathOfBuilding> \
     POB2_DIR=<path-to-PathOfBuilding-PoE2>
   ```

   The defaults of `POE1_INSTALL` and `POE2_INSTALL` are the macOS `Content.ggpk` paths. Pass a
   Steam folder that holds `Bundles2` instead where needed. Explain a large change in the counts
   of the summary.

5. Compare the PoE 1 timeless jewel tables that the port generates from the PoE 1 install and
   GGG's tree export of `target_tree` with the committed tables (`data/timeless/`) and their node
   index (no upstream checkout is needed):

   ```sh
   mise exec -- task check:timeless
   ```

   It writes into a scratch folder and changes no committed file. Report the `differing_cells` of
   each table and the `comparison.index` differences (`size`, `resized`, `local_ids_changed`) in
   the sync PR. Report each entry of `legion_id_mismatches` too: there, the frozen
   `data-src/poe1/timeless/legion.json` or `TIMELESS_ADDITIONS` is behind the client, and
   `task export:timeless` would fail.

   Do not run `task export:legion` or `task export:timeless` in a sync unless upstream regenerated
   its tables and the owner approves. Then, instead of copying upstream files, run these steps in
   this order:

   1. `mise exec -- task export:legion` writes the Legion passives of both installs into
      `data-src/<game>/timeless/legion.json` (the `extract_legion` that `task data:parity` checks
      against upstream).
   2. `mise exec -- task export:timeless` reads `data-src/poe1/timeless/legion.json` and writes
      `data/timeless/*.zip`, `data-src/poe1/timeless/timeless_index.json`, and `timeless_index` in
      `data/game-data-poe1.json`.
   3. `mise exec -- task export:data` (with `POB1_DIR` and `POB2_DIR`) writes the new `legion`
      into both bundles.

   Both tasks write the `data-src` files in the `oxfmt` layout, so `task lint` passes without
   `task format`.

6. Compare the entry counts of the new bundles (bases, uniques, gems, skills, affixes, and runes)
   with the pinned bundles. An upstream schema change can drop entries without an exporter error.
   Explain every decrease before you continue.
7. If any Lua exporter (`tools/data-gen/export_*.lua`) or Rust loader (`crates/pob-data-gen`) fails
   due to upstream schema changes, update the exporter and `pob-data-gen` first and add unit tests.
   When upstream renames or removes a constant, update `crates/pob-data-gen/src/constants/` and the
   constants of `crates/pob-fixtures`.

### 4. Port upstream Lua calculation and parser changes

1. Inspect diffs in `src/Modules/` (`CalcSetup.lua`, `CalcPerform.lua`, `CalcOffence.lua`,
   `CalcDefence.lua`, `CalcActiveSkill.lua`, `ModParser.lua`, `Item.lua`, `PassiveSpec.lua`,
   `DataLegionLookUpTableHelper.lua`, `DataAbyssJewelLookUpTableHelper.lua`).
2. Port mechanic, formula, or parser updates into `crates/pob-poe1`, `crates/pob-poe2`, or
   `crates/pob-core` (only for game-neutral primitives). Add new PoE 1 active skill gems to
   `crates/pob-poe1/src/mod_parser/skills.txt`.
3. Add domain-named regression tests (`offense/`, `defense/`, `skills/`, `jewels/`, `mod_parser/`)
   covering each changed rule.
4. Parity only verifies mechanics that a corpus build, an effect matrix case, or a variation uses.
   For each changed mechanic that none of them covers, port the upstream `spec/System/` tests and
   add a build to `pobrs-parity`.

### 5. Refresh golden snapshots and verify parity

1. Capture fresh golden JSON snapshots in an isolated `pobrs-parity` worktree
   (`~/agent-worktrees/pobrs-parity/<worktree>`) using `tools/parity/capture.sh`.
   - **Important for PoE 2**: capture each build in an isolated LuaJIT process (one XML per
     `capture.sh` call, e.g. parallelized with `xargs -0 -I {} -P 6`) to avoid upstream cross-build
     state leaks documented in `docs/parity.md`.
   - Capture the effect matrix of both games again with `tools/parity/capture_matrix.sh`. Then
     capture the variations of both games again with `tools/parity/capture_variations.sh`: it reads
     the new matrix, generates the `granted` and `disabled` cases again, and captures all cases.
     Then write the ledger with `pob-parity write-ledger`. See `docs/parity.md`.
2. Run full parity verification against the refreshed data and goldens (passing the worktree path
   to `--corpus`):

   ```sh
   mise exec -- cargo run --release --locked -p pob-parity -- verify \
     --corpus <pobrs-parity-dir> \
     --data data \
     --ledger crates/pob-parity/ledger
   ```

3. Resolve every mismatch, unimplemented key, and build failure until verification succeeds.
4. Commit, push, and open a PR for updated golden snapshots in `pobrs-parity` (if refreshed). When
   verification passes, merge that PR yourself (the owner allows merges in `pobrs-parity` as needed;
   squash merge). Then set `[parity] commit` in `docs/upstream-pins.toml` to its merge commit and
   update the status summary in `docs/parity.md`. Move the shared `../pobrs-parity` checkout to the
   new pin only after the `pobrs` PR merges; until then pass the corpus worktree to `--corpus`.
5. List the new ledger entries. An upstream mechanic that `pobrs` lacks becomes an entry, and nobody
   sees it unless you report it. Check out the new pin in the sibling `../pobrs-parity`, and run
   `task parity`. Because the pins changed, it lists the new entries of each game by cause: lines
   that do not parse, different results, and errors.
   - Port the mechanic where practical, then write the ledger again.
   - Add a reason to each entry that stays because of an upstream error or a deferred feature. See
     "Ledger" in `docs/parity.md`.

### 6. Run checks and open pull request

1. Run the full repository verification suite:

   ```sh
   mise exec -- task lint
   mise exec -- task test
   ```

2. Optionally refresh LuaJIT vs `pobrs` benchmarks with `tools/bench/compare_luajit.sh` and update
   `docs/benchmark.md` and `README.md` if numbers changed meaningfully.
3. Commit the re-exported `data/` with the updated pins on the worktree branch. Keep
   `data/NOTICE.md` with the bundle. Open a ready GitHub PR summarizing the upstream commit range,
   ported changes, parity scorecard, and checks run.
4. In the PR description and in the final message to the user, list the new ledger entries, grouped
   by cause. For each group, give the number of cases, the case IDs, the upstream change, and why
   `pobrs` does not have it. If there are no new entries, say so.
