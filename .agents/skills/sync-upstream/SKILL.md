---
name: sync-upstream
description: >-
  Check for new PathOfBuilding (PoE 1) and PathOfBuilding-PoE2 (PoE 2) commits and for new game
  client builds, and bring pobrs up to date with both. Also list the fixes and features of the
  overlay tools Awakened PoE Trade and Exiled Exchange 2 that pobrs lacks, and check Craft of Exile
  for new PoE 2 spawn weights. Use when syncing with upstream, checking for a game update, porting
  upstream logic or data-src rule changes, refreshing pobrs-parity golden snapshots, checking the
  overlay tools for changes, or updating modifier weights.
---

# Sync Upstream Repos

## Scope

| Argument  | Work                                                                                |
| --------- | ----------------------------------------------------------------------------------- |
| none      | All rows below                                                                      |
| `pob`     | Path of Building and the game clients: the steps in this file                       |
| `overlay` | The overlay tools only: [references/overlay-tools.md](references/overlay-tools.md)  |
| `weights` | The PoE 2 spawn weights: [references/spawn-weights.md](references/spawn-weights.md) |

With no argument, do step 1 below, the overlay review, and the weight review first, and report them
together. Then continue with the sync and do not wait for the choices about the overlay. The overlay
review only makes a list, and its changes get their own PRs. New weights get a PR of their own too.

## Path of Building

Always sync both PoE 1 and PoE 2 to the latest commit of each upstream GitHub default branch. Do
not sync to release tags or older commits, and do not ask which game or commit to sync.

Follow `AGENTS.md`: work in an isolated worktree, keep PoE 1 and PoE 2 rules separate, and commit
the re-exported game data (`data/`) with the updated pins. Never copy compiled data from upstream:
port logic changes into Rust and hand-written data hunks into `data-src/`, then re-export from the
local game installs. Leave the `pobrs` PR open for review.

## Prerequisites

- Sibling checkouts (or explicit overrides) for diffing and parity checks only:
  - PoE 1: `../PathOfBuilding` (`PathOfBuildingCommunity/PathOfBuilding`)
  - PoE 2: `../PathOfBuilding-PoE2` (`PathOfBuildingCommunity/PathOfBuilding-PoE2`)
  - Parity corpus: `../pobrs-parity` (`myang3577/pobrs-parity`)
- Both game clients installed and updated. On macOS:
  `~/Library/Application Support/Path of Exile/Content.ggpk` and
  `~/Library/Application Support/Path of Exile 2/Content.ggpk`.
- Docker Desktop running for parity only (`task data:parity`, `tools/parity/capture*.sh`, and
  `tools/bench/compare_luajit.sh`). Export tasks (`task export:*`) do not use upstream checkouts,
  Docker, or Lua.

## Steps

### 1. Check upstream and the game clients

1. Read `docs/upstream-pins.toml` for the pinned `[poe1]`, `[poe2]`, and `[parity]` commits,
   `client_build`, and `target_tree` versions.
2. Fetch both upstream repos and resolve each target SHA from the GitHub default branch:

   ```sh
   branch="$(gh repo view PathOfBuildingCommunity/<repo> \
     --json defaultBranchRef --jq .defaultBranchRef.name)"
   git -C ../<repo> fetch origin --tags
   git -C ../<repo> rev-parse "origin/$branch"
   ```

3. Resolve each target SHA once and use it for the whole sync. Leave later commits for the next
   sync.
4. Compare `client_build` of each game with `CFBundleVersion` of
   `<install folder>/<game>.app/Contents/Info.plist`. Open each game client first, and let its
   update finish.
5. Decide for each game:

   | Upstream    | Client    | Work                                                                     |
   | ----------- | --------- | ------------------------------------------------------------------------ |
   | same        | same      | None. If this is so for both games, report it and end the sync.          |
   | new commits | same      | Sync the logic with the steps below.                                     |
   | same        | new build | Do `update-game-data` now, as a PR of its own. Do not wait for upstream. |
   | new commits | new build | See the next step.                                                       |

6. If both are new, find out whether upstream has the new patch: look in the new commits for an
   export of that game version (`src/Data/`, `src/Export/`).
   - **Upstream has the patch**: make one sync. Do steps 1 to 6 of `update-game-data` on the sync
     branch in place of the export of step 4 below. Take the templates of new gems from upstream.
   - **Upstream does not have the patch**: open the `update-game-data` PR first, then sync the logic
     on top of it.

   The export always writes the data of both games. If one game has a new build and the other game
   has only new commits, the data PR of the new build also comes first, and the sync goes on top.

7. Inspect `git log --stat <pin>..<target>` for each remaining game and classify changes:
   - **Data and assets**: `src/Data/`, `src/TreeData/`, `src/Assets/`, `src/Export/`, and PoE 1
     `fix_ascendancy_positions.py`.
   - **Tree version bump**: new version directory under `src/TreeData/<version>/tree.lua` and
     `src/GameVersions.lua`.
   - **Engine or rule changes**: `src/Modules/Calc*.lua`, `ModParser.lua`, `Item.lua`,
     `PassiveSpec.lua`, `Data*LookUpTableHelper.lua`, or `src/Classes/TreeTab.lua`.
   - **Trade query generator**: `src/Classes/TradeQueryGenerator.lua`,
     `src/Classes/TradeHelpers.lua`, and PoE 2 `tradeHashes` in `src/Export/Scripts/mods.lua` and
     `soulcores.lua`.
   - **Hard-coded item table rules**: `RUNE_INFLUENCES` and Time-Lost jewel radius prefix in PoE 2
     `src/Modules/Data.lua`, and planner normalization in `src/Classes/Item.lua`
     (`crates/pob-data-gen/src/game_data/item_tables/`).
8. Report the summary (old pin, target SHA, old and new client build, changed areas, tree version
   change) and continue.

### 2. Update upstream checkouts, pins, and schemas

1. Check out the target SHA(s) in `../PathOfBuilding` and `../PathOfBuilding-PoE2`.
2. Update `commit` in `docs/upstream-pins.toml`.
3. If `src/Export/spec.lua` changed in either upstream repo, refresh the vendored `.datc64` JSON
   schemas in `crates/pob-data-gen/schemas/`:

   ```sh
   mise exec -- task update:schema \
     POB1_DIR=<path-to-PathOfBuilding> \
     POB2_DIR=<path-to-PathOfBuilding-PoE2>
   ```

   `task update:schema` applies `crates/pob-data-gen/schemas/poe2-overrides.json` after converting
   upstream `spec.lua`, keeping pobrs-owned PoE 2 Atlas column names and trailing columns. If an
   upstream patch shifts one of those columns, `convert-schema` fails loudly so you can update
   `poe2-overrides.json`.

   If the sync is on top of a data PR whose patch upstream does not have, do not run this task: it
   replaces the table layouts that the data PR changed by hand. Edit only the tables that
   `spec.lua` changed.

4. For a tree version bump, update `target_tree`, `trees`, `tree_art` (PoE 1 only), and
   `default_tree_version` as detailed in [references/data-areas.md](references/data-areas.md). A
   bump also adds the new version to `atlas_trees` of its game and sets
   `default_atlas_tree_version`, so the Atlas tree does not stay on the old league: a
   `<version>=<tag>` entry for PoE 1, and a bare version for PoE 2, whose Atlas tree comes from
   the client at `client_build`.

### 3. Run source drift check and port `data-src/` changes

1. Run the source drift check against the updated pins to list every `data-src/` file whose
   upstream source blob changed:

   ```sh
   mise exec -- cargo build --quiet --release --locked -p pob-data-gen --features game-files
   ./target/release/pob-data-gen check-sources poe1 docs/upstream-pins.toml data-src ../PathOfBuilding
   ./target/release/pob-data-gen check-sources poe2 docs/upstream-pins.toml data-src ../PathOfBuilding-PoE2
   ```

2. For each reported file, inspect `git diff <old-pin>..<new-pin> -- <upstream-path>` and port the
   data hunks by hand into `data-src/<game>/` (and port any Rust generator/exporter changes). Follow
   the per-area rules in [references/data-areas.md](references/data-areas.md) for:
   - Passive trees and PoE 2 orbit art
   - Rule tables (`config_options/`, `display.json`, `constants.toml`, small `Data/` maps)
   - Skill rules (`skills/*.txt`, `global.toml`, `skill_stat_map.json`)
   - Uniques, rares, and Foulborn
   - Minions and boss skills
   - Frozen visual assets (`data/assets/<game>/`)
   - Trade query mods (`extract/data_files/trade/`)
   - Timeless jewel tables (`task check:timeless`)
3. Update the recorded blob SHAs in `data-src/sources.toml` (`git -C <repo> rev-parse <pin>:<path>`)
   for each ported file, and add entries for any new `data-src/` files. Re-run `check-sources`
   until both games report zero drifts and zero coverage issues.

### 4. Re-export game data and verify data parity

1. Export the data, the item art, and the timeless check, and check that a second export changes
   nothing, with steps 4 and 5 of `update-game-data`. The export needs no upstream checkout,
   Docker, or Lua.
2. Run `mise exec -- task report:patch -- <poe1|poe2>` for each game whose data changed. Without a
   new client build, each change must come from a ported `data-src/` or exporter change.
3. Run data parity (compares every extracted table, trade, skill stat map, and `data-src/sources.toml`
   against the pinned upstream checkouts inside Docker):

   ```sh
   mise exec -- task data:parity
   ```

   Fix any extractor or schema bugs in `crates/pob-data-gen` with unit tests. Record verified
   client or upstream differences in `crates/pob-data-gen/ledger/<game>/<table>.txt` and remove
   stale ledger entries.

### 5. Port upstream Lua calculation and parser changes

1. Inspect diffs in `src/Modules/` (`CalcSetup.lua`, `CalcPerform.lua`, `CalcOffence.lua`,
   `CalcDefence.lua`, `CalcActiveSkill.lua`, `ModParser.lua`, `Item.lua`, `PassiveSpec.lua`,
   `DataLegionLookUpTableHelper.lua`, `DataAbyssJewelLookUpTableHelper.lua`).
2. Port mechanic, formula, or parser updates into `crates/pob-poe1`, `crates/pob-poe2`, or
   `crates/pob-core` (game-neutral primitives only). Add new PoE 1 active skill gems to
   `crates/pob-poe1/src/mod_parser/skills.txt`.
3. Add domain-named regression tests (`offense/`, `defense/`, `skills/`, `jewels/`, `mod_parser/`)
   covering each changed rule.
4. For each changed mechanic that no corpus build, effect matrix case, or variation covers, port
   the upstream `spec/System/` tests and add a build to `pobrs-parity`.

### 6. Refresh golden snapshots and verify parity

1. Capture fresh golden JSON snapshots in an isolated `pobrs-parity` worktree
   (`~/agent-worktrees/pobrs-parity/<worktree>`) using `tools/parity/capture.sh`.
   - **Important for PoE 2**: capture each build in an isolated LuaJIT process (one XML per
     `capture.sh` call, for example parallelized with `xargs -0 -I {} -P 6`) to avoid upstream
     cross-build state leaks documented in `docs/parity.md`.
   - Capture the effect matrix with `tools/parity/capture_matrix.sh` and variations with
     `tools/parity/capture_variations.sh`, then write the ledger with `pob-parity write-ledger`.
     See `docs/parity.md`.
   - The matrix capture keeps the placements of the saved cases, and searches only for the other
     cases. Use `capture_matrix.sh --full-search` only for a major game patch, such as a new league
     with new base items and skills, or when the base builds or the generator of the cases change.
2. Run full parity verification against the refreshed data and goldens:

   ```sh
   mise exec -- cargo run --release --locked -p pob-parity -- verify \
     --corpus <pobrs-parity-dir> \
     --data data \
     --ledger crates/pob-parity/ledger
   ```

3. Resolve every mismatch, unimplemented key, and build failure until verification passes.
4. Commit, push, and squash-merge the `pobrs-parity` PR (allowed in `pobrs-parity`). Set
   `[parity] commit` in `docs/upstream-pins.toml` to that merge commit and update the summary in
   `docs/parity.md`. Move the shared `../pobrs-parity` checkout to the new pin only after the
   `pobrs` PR merges.
5. Run the parity check and review every new ledger entry by cause. Port missing mechanics where
   practical; document a clear reason on every entry that stays (see "Ledger" in
   `docs/parity.md`). `task parity` always uses `../pobrs-parity` and fails when that checkout is
   not on the `[parity]` pin. While `../pobrs-parity` is still on the old pin, run the check
   directly on the corpus worktree:

   ```sh
   mise exec -- cargo run --locked --profile parity -p pob-parity -- check \
     --repository "$PWD" --corpus <pobrs-parity-dir> --data data
   ```

### 7. Run checks and open pull request

1. Run the full verification suite:

   ```sh
   mise exec -- task lint
   mise exec -- task test
   mise exec -- task parity
   mise exec -- task data:parity
   ```

   `task test` runs the workspace tests, the script tests, and then the parity check on
   `../pobrs-parity` when that checkout exists. `task parity` and the parity step of `task test`
   need `../pobrs-parity` on the new `[parity]` pin. While it is still on the old pin, run
   `mise exec -- task test:workspace` instead of `task test`, and
   the `pob-parity check --corpus <pobrs-parity-dir>` command of step 6.5 instead of
   `task parity`.

2. Optionally refresh LuaJIT vs `pobrs` benchmarks with `tools/bench/compare_luajit.sh` and update
   `docs/benchmark.md` and `README.md` if numbers changed meaningfully.
3. Commit the re-exported `data/` with the updated pins and `data-src/sources.toml`. Keep
   `data/NOTICE.md`. Open a ready GitHub PR summarizing the upstream commit range, the old and new
   client build, ported changes, the lines and stats that are not supported yet, timeless check
   report, parity scorecard, and checks run.
4. In the PR description and final message, list any new parity ledger entries grouped by cause
   (count, case IDs, upstream change, and why `pobrs` lacks it), or state that there are none.
