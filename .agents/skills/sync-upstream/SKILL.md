---
name: sync-upstream
description: >-
  Sync pobrs with newer upstream commits or game patches from PathOfBuilding (PoE 1) and
  PathOfBuilding-PoE2 (PoE 2). Use when updating docs/upstream-pins.toml, re-exporting game data
  or passive trees, refreshing pobrs-parity golden snapshots, or porting upstream Lua calculation
  changes.
argument-hint: "[poe1 | poe2 | all] [optional commit or tag]"
---

# Sync Upstream PathOfBuilding Repos

Argument: target game (`poe1`, `poe2`, or `all`, default `all`) and an optional upstream commit
SHA or tag.

Follow `AGENTS.md`: work in an isolated worktree, keep PoE 1 and PoE 2 rules separate, never commit
compiled game data (`src-tauri/resources/data/`), and never merge a pull request automatically.

## Prerequisites

- Sibling checkouts (or explicit overrides):
  - PoE 1: `../PathOfBuilding` (`PathOfBuildingCommunity/PathOfBuilding`)
  - PoE 2: `../PathOfBuilding-PoE2` (`PathOfBuildingCommunity/PathOfBuilding-PoE2`)
  - Parity corpus: `../pobrs-parity` (`myang3577/pobrs-parity`)
- Docker Desktop running (exporters and golden capture run inside `pobrs-lua-parity:latest`).

## Steps

### 1. Inspect current pins and upstream diffs

1. Read `docs/upstream-pins.toml` for the pinned `[poe1]`, `[poe2]`, and `[parity]` commits and
   target tree versions.
2. Fetch remotes in the upstream repo(s) without modifying local uncommitted work:

   ```sh
   git -C ../PathOfBuilding fetch origin --tags
   git -C ../PathOfBuilding-PoE2 fetch origin --tags
   ```

3. Inspect `git log --stat <old_commit>..<target>` for each selected game and classify changes:
   - **Data and assets**: `src/Data/`, `src/TreeData/`, `src/Assets/`, `src/Export/` (gems, items,
     uniques, passives, timeless LUTs, sprite sheets, and `.dds.zst` atlases).
   - **Tree version bump**: new version directory under `src/TreeData/<version>/tree.lua`.
   - **Engine or rule changes**: `src/Modules/Calc*.lua`, `ModParser.lua`, `Item.lua`,
     `PassiveSpec.lua`, `Data*LookUpTableHelper.lua`, or `src/Classes/TreeTab.lua`.
4. Report the summary (old pin, target SHA/tag, changed areas, tree version change) to the user and
   confirm which commit(s) to pin before editing files.

### 2. Update upstream checkouts and pins

1. Check out the confirmed clean commit(s) in `../PathOfBuilding` and/or `../PathOfBuilding-PoE2`.
2. Update `commit` (and `target_tree` if bumped) in `docs/upstream-pins.toml`.
3. If `target_tree` changed, update every default tree version reference:
   - `crates/pob-poe1/src/lib.rs` (`TARGET_TREE_VERSION`) or `crates/pob-poe2/src/lib.rs`
     (`TARGET_TREE_VERSION`)
   - `tools/data-gen/export_tree.sh` (`DEFAULT_VERSION`) and
     `tools/data-gen/export_assets.sh` (`DEFAULT_VERSION`)
   - `ui/src/backend/mock-demo.ts` (`TREE_VERSIONS`) and matching unit test assertions
   - `AGENTS.md` (target passive tree note)

### 3. Re-export game data and verify exporters

1. Export constants, target passive trees, game data, affixes, timeless LUTs, and visual assets
   (`assets/<game>/manifest.json` and PNG/atlas sheets) into the ignored local directory
   `src-tauri/resources/data` (pass absolute paths when working inside an isolated worktree under
   `~/agent-worktrees/pobrs/`):

   ```sh
   mise exec -- task export:data \
     POB1_DIR=<path-to-PathOfBuilding> \
     POB2_DIR=<path-to-PathOfBuilding-PoE2>
   ```

2. If older passive trees are still used by builds in `../pobrs-parity`, export those versions too:

   ```sh
   ./tools/data-gen/export_tree.sh <poe1|poe2> <pob_repo> src-tauri/resources/data <tree_version>
   ```

3. If any Lua exporter (`tools/data-gen/export_*.lua`) or Rust loader (`crates/pob-data-gen`) fails
   due to upstream schema changes, update the exporter and `pob-data-gen` first and add unit tests.

### 4. Port upstream Lua calculation and parser changes

1. Inspect diffs in `src/Modules/` (`CalcSetup.lua`, `CalcPerform.lua`, `CalcOffence.lua`,
   `CalcDefence.lua`, `CalcActiveSkill.lua`, `ModParser.lua`, `Item.lua`, `PassiveSpec.lua`,
   `DataLegionLookUpTableHelper.lua`, `DataAbyssJewelLookUpTableHelper.lua`).
2. Port mechanic, formula, or parser updates into `crates/pob-poe1`, `crates/pob-poe2`, or
   `crates/pob-core` (only for game-neutral primitives).
3. Add domain-named regression tests (`offence/`, `defence/`, `skills/`, `jewels/`, `mod_parser/`)
   covering each changed rule.

### 5. Refresh golden snapshots and verify parity

1. Capture fresh golden JSON snapshots in an isolated `pobrs-parity` worktree
   (`~/agent-worktrees/pobrs-parity/<worktree>`) using `tools/parity/capture.sh`.
   - **Important for PoE 2**: capture each build in an isolated LuaJIT process (one XML per
     `capture.sh` call, e.g. parallelized with `xargs -0 -I {} -P 6`) to avoid upstream cross-build
     state leaks documented in `docs/parity.md`.
2. Run full parity verification against the refreshed data and goldens (passing the worktree path
   to `--corpus`):

   ```sh
   mise exec -- cargo run --release --locked -p pob-parity -- verify \
     --game <poe1|poe2|all> \
     --include-synthetic \
     --corpus <pobrs-parity-dir> \
     --data src-tauri/resources/data
   ```

3. Resolve every mismatch or newly unimplemented key until parity holds.
4. Commit, push, and open a PR for updated golden snapshots in `pobrs-parity` (if refreshed), then
   update `[parity] commit` in `docs/upstream-pins.toml` and the status summary in `docs/parity.md`.

### 6. Run checks and open pull request

1. Run the full repository verification suite:

   ```sh
   mise exec -- task lint
   mise exec -- task test
   CI=1 mise exec -- task test:e2e
   ```

2. Optionally refresh LuaJIT vs `pobrs` benchmarks with `tools/bench/compare_luajit.sh` and update
   `docs/parity.md` and `README.md` if numbers changed meaningfully.
3. Confirm `src-tauri/resources/data/` is untracked (ignored by `.gitignore`), commit cleanly on
   the worktree branch, and open a ready GitHub PR summarizing the upstream commit range, ported
   changes, parity scorecard, and checks run.
