# Per-Area Upstream Sync Reference

Detailed porting and verification rules for each data area during `sync-upstream`. Always update
the matching entries in `data-src/sources.toml` after porting changes into `data-src/`.

## Passive trees

1. For a tree version bump:
   - Set `target_tree` in `docs/upstream-pins.toml`.
   - Set `trees` to upstream `treeVersionList` (`src/GameVersions.lua`) in order, including every
     ruthless and alternate variant.
   - PoE 1: add `<version>=<tag>` to `tree_art`: the tag of `tree_art_repo` (GGG's passive tree
     export) that upstream `TreeData/<version>/` came from. Compare upstream sheets with the tag's
     `assets/` (it can be a patch tag such as `3.29.1` for `3_29`). Ruthless and alternate
     variants reuse the base version's tag. Tags must cover `target_tree`.
   - PoE 2: add no `tree_art` entry. The export reads the tree data and art of `target_tree` from
     the local PoE 2 install at `client_build`, and the PoE 2 asset export rejects a `tree_art`
     entry.
   - Update `default_tree_version` in `crates/pob-data-gen/src/lib.rs` (checked by unit tests).
   - Move the Atlas tree to the new `target_tree`, and set `default_atlas_tree_version` in
     `crates/pob-data-gen/src/lib.rs` to it. The unit test
     `default_atlas_trees_follow_the_target_trees` fails until both games do this. Do not drop
     the test.
     - PoE 1: add `<version>=<tag>` to `atlas_trees`, the tag of `atlas_tree_repo`
       (`grindinggear/atlastree-export`) for the new league. If GGG has not published the Atlas
       tag yet, stop and report it to the owner.
     - PoE 2: append the bare version to `[poe2] atlas_trees`. GGG has no PoE 2 Atlas export:
       `export-atlas-tree poe2` reads the newest listed version from the client at
       `client_build`, and the older versions stay frozen in `data/`.
2. Diff these upstream files between old and new pins:
   - PoE 1 `fix_ascendancy_positions.py`: port anchor and extra-node changes to
     `data-src/poe1/tree/ascendancies.toml`; port tag stripping and group placement changes to
     `crates/pob-data-gen/src/tree/export/poe1/`.
   - PoE 2 `src/Export/Scripts/passivetree.lua`: port tree data changes to
     `crates/pob-data-gen/src/tree/export/poe2/` and sheet art changes to
     `crates/pob-data-gen/src/assets/poe2/tree/`.
   - PoE 2 `src/Export/Scripts/passivetree_ggg.lua`: port `connectionArt`, `tree.assets`, and orbit
     art changes to `data-src/poe2/tree/connectors.toml` and `data-src/poe2/tree/orbits/`
     (upstream stores orbit PNG files at `src/TreeData/<version>/Character*_orbit_*.png`). The tree
     exporter reads placement distances from the `Ascendancy` table of the pinned PoE 2 client.
   - Both games `src/Classes/PassiveTree.lua`: port tree conversion changes to
     `crates/pob-data-gen/src/tree/export/` and shared graph code.
3. Verify tagged tree exports against committed bundles in a scratch directory:

   ```sh
   mise exec -- cargo build --release --locked -p pob-data-gen --features game-files
   tree_out="$(mktemp -d)"
   mise exec -- tools/data-gen/export_tree.sh poe1 "$tree_out"
   mise exec -- tools/data-gen/export_tree.sh poe2 "$tree_out" "<pinned PoE 2 install>"
   ```

   Compare each file with `target/release/pob-data-gen compare-json <reference.json> <export.json>`.
   For a new version, check node IDs, stats, choices, links, and ascendancy positions against
   upstream `src/TreeData/<version>/tree.lua`. Confirm both target trees and all tagged PoE 1
   variants export cleanly and frozen older tree bundles stay byte-identical.

4. For a new Atlas version, check `data/atlas-poe1-<version>.json` and its `_ruthless` file
   against GGG's `data.json` and `ruthless.json`: the start node, `points`, the two gateway pairs,
   and the choice nodes (`variantEffects`). Upstream PoB has no Atlas tree, so GGG's export is the
   only reference. Open the new tree in the app's Atlas tool and check the art and links.
5. For a new PoE 2 Atlas version or a new `client_build`, check `data/atlas-poe2-<version>.json`
   against the client: the 7 start nodes and budgets, the free nodes, the choice nodes, and the
   Masters (`crates/pob-data-gen/tests/tree/atlas_poe2.rs` holds the counts). Upstream PoB has no
   Atlas tree, so the game client is the only reference. Open the tree in the Atlas tool and check
   the art, the point pills, the Masters tab, and a `pobrs-atlas:` code round trip.

## Rule tables

Applies to `config_options/`, `display.json`, `constants.toml`, and small `Data/` maps listed in
`data-src/README.md`:

- TOML maps keep upstream order and comments. A `data.misc` entry keeps its upstream Lua
  expression.
- `display.json` keeps the shape of the exported key.
- `config_options/` files keep rows in upstream order in the format documented in
  `data-src/README.md`. For a changed `apply` function, write the modifiers it adds as `effects`
  on the option or choice.
- An unknown field fails the export; add it to the Rust types in `crates/pob-data-gen` first. When
  upstream renames or removes a constant, update `crates/pob-data-gen/src/constants/` and
  `crates/pob-fixtures`.
- Diff `data.weaponTypeInfo` in `src/Modules/Data.lua` and update
  `data-src/<game>/weapon_types.toml`. The export takes one or two hands from the base tags, and
  fails when a weapon base has an item type that the file does not have.
- Diff hard-coded item table rules in `crates/pob-data-gen/src/game_data/item_tables/`:
  `RUNE_INFLUENCES` and the Time-Lost jewel radius prefix from PoE 2 `src/Modules/Data.lua`, and
  planner normalization from `src/Classes/Item.lua`.

## Skill rules

Applies to `skills/*.txt`, `global.toml`, and `skill_stat_map.json`:

- Port skill directives and table fields from `src/Export/Skills/*.txt` into
  `data-src/<game>/skills/*.txt`. Keep the final definition when upstream repeats a skill ID.
- Add new template file names to `TEMPLATES` in `crates/pob-data-gen/src/extract/skills/<game>/mod.rs`.
- Add new `ModFlag`, `KeywordFlag`, or `SkillType` names to `global.toml` before using them in a
  template or stat map. The skill exporter reports the location of unsupported syntax.
- A `#skill` or `#set` that the client no longer has fails the export: remove or rename it in the
  template.
- A new client gem without a `#skill` also fails the export. Upstream `src/Export/Skills/SkillGems.txt`
  lists all gems and their templates. Port the template, or add the gem to
  `data-src/<game>/skills/without_template.toml` when upstream has no template for it.
- Port `src/Data/SkillStatMap.lua` by stat ID into `skill_stat_map.json`. Keep explicit `null` for
  unused scaling fields and `skill_flag`.
- `mise exec -- task data:parity` encodes upstream `Data/SkillStatMap.lua` with
  `stat_map_codec.lua` and compares it with `skill_stat_map.json` by stat ID. Record verified
  differences in `crates/pob-data-gen/ledger/<game>/skill_stat_map.txt`.

## Uniques, rares, and Foulborn

- Diff `src/Data/Uniques/*.lua`, `src/Data/Uniques/Special/`, `src/Data/Rares.lua`, and
  `src/Data/ModFoulbornMap.jsonc` and port hunks into `data-src/<game>/uniques/`,
  `data-src/<game>/rares.txt`, and `data-src/poe1/foulborn.toml`.
- Diff `data.keystones` in PoE 2 `src/Modules/Data.lua` and update
  `data-src/poe2/uniques/special/keystones.toml`.
- Port `src/Data/Uniques/Special/Generated.lua` changes to `data-src/<game>/uniques/special/` or
  to `crates/pob-data-gen/src/game_data/uniques/` (`generated_poe1.rs`, `generated_poe2.rs`,
  `watchers_eye.rs`).
- `pob-data-gen build-uniques` reads `data-src/` directly and builds `uniques`, `rares`,
  `viscera`, and `foulborn` in Rust without Lua.

## Minions and boss skills

- Diff `src/Export/Minions/{Minions,Spectres}.txt`, `src/Export/Enemies/BossSkills.txt`, the
  `oldMethod` table of `src/Export/Scripts/bossData.lua`, the `Atziri Flameblast` Uber modifier of
  `src/Modules/ConfigOptions.lua`, and PoE 2 `src/Data/BossSkills.lua`.
- Port hand-written directive changes into `data-src/<game>/minions/` and
  `data-src/<game>/boss_skills.json` before re-exporting.

## Frozen visual assets and PoE 2 orbit art

- `export_assets.sh` reads only local game installs (also the PoE 2 Atlas art), GGG `tree_art`
  and PoE 1 `atlas_trees` tags, `data-src/`, and committed `data/assets/<game>/`. Upstream static
  art changes do not pull in automatically.
- Diff `src/Assets/`, `src/TreeData/legion/`, `src/TreeData/*.png`, and PoE 2 orbit art
  (`src/TreeData/<version>/Character*_orbit_*.png` plus `connectionArt` and `tree.assets` in
  `src/Export/Scripts/passivetree_ggg.lua`).
- Copy changed frozen files into `data/assets/<game>/` (and changed PoE 2 orbit files into
  `data-src/poe2/tree/orbits/`).
- Update matching entries in `data/assets/<game>/manifest.json` (frozen assets) or
  `data-src/poe2/tree/connectors.toml` (PoE 2 connectors).
- Re-run `task export:data` (or `tools/data-gen/export_assets.sh`) to regenerate game/GGG art and
  recompute `export_hash`.

## Trade query mods

- Diff these upstream files and port changes to
  `crates/pob-data-gen/src/extract/data_files/trade/`:
  - `src/Classes/TradeQueryGenerator.lua` to `poe1/` or `poe2/` (`categories.rs`, `rules.rs`,
    `sources.rs`, `mod.rs`).
  - `swapInverse` in `src/Classes/TradeHelpers.lua` to `rules.rs` of the matching game.
  - PoE 2 `tradeHashes` in `src/Export/Scripts/mods.lua` (`extract/mods/pools.rs`) and
    `src/Export/Scripts/soulcores.lua` (`extract/data_files/runes.rs`).
  - PoE 1 drop-only mod lists (`src/Data/IncursionDropOnly.lua`, `src/Data/DelveDropOnly.lua`) to
    `data-src/poe1/drop_only.toml`.
- Add unit tests in `trade/tests/` for each changed rule.
- `task data:parity` tests offline with upstream `Data/TradeSiteStats.lua` against
  `Data/QueryMods.lua` by mod group and trade stat ID. Record verified differences in
  `crates/pob-data-gen/ledger/<game>/trade.txt` and remove resolved entries.
- Verify live API output against committed files in a scratch directory:

  ```sh
  mise exec -- cargo build --release --locked -p pob-data-gen --features game-files
  trade_out="$(mktemp -d)"
  mise exec -- tools/data-gen/export_trade.sh poe1 "$trade_out" "<PoE 1 install>"
  mise exec -- tools/data-gen/export_trade.sh poe2 "$trade_out" "<PoE 2 install>"
  target/release/pob-data-gen compare-json data/trade-poe1.json "$trade_out/trade-poe1.json"
  target/release/pob-data-gen compare-json data/trade-poe2.json "$trade_out/trade-poe2.json"
  ```

  Explain each difference (ported generator change, client change, or GGG API text change). Fix
  the generator or `data-src/poe1/drop_only.toml` rather than skipping missing inputs.

## Timeless jewel tables

- Run `mise exec -- task check:timeless` (read-only; no upstream checkout needed). Report
  `differing_cells`, `comparison.index` (`size`, `resized`, `local_ids_changed`), and
  `legion_id_mismatches`.
- If the client tables or target passive tree changed, regenerate in order:
  1. `mise exec -- task export:legion` writes Legion passives into
     `data-src/<game>/timeless/legion.json`.
  2. `mise exec -- task export:timeless` writes `data/timeless/*.zip`,
     `data-src/poe1/timeless/timeless_index.json`, and `timeless_index` in
     `data/game-data-poe1.json`.
  3. `mise exec -- task export:data` writes the new `legion` into both bundles.
- Both tasks format `data-src` JSON in `oxfmt` layout so `task lint` passes without `task format`.
