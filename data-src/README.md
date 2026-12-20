# Hand-written game data sources

`data-src/` holds the pobrs-owned, hand-written game data inputs that `pob-data-gen` compiles into
`data/game-data-<game>.json`.

## License

Game data (c) Grinding Gear Games. These files derive from Path of Building Community
(`PathOfBuilding` and `PathOfBuilding-PoE2`) under the MIT license. See [data/NOTICE.md](../data/NOTICE.md).

## Layout

- `poe1/uniques/*.txt`, `poe2/uniques/*.txt`: unique items in `PoB` item text format, one file per
  item category (`amulet`, `axe`, ..., `race`, `new`), separated by blank lines. Legacy
  `Variant: Pre ...` lines are frozen here.
- `poe1/uniques/special/`: frozen static items (`precursors_emblem.txt`, `balance_of_terror.txt`)
  and `watchers_eye_legacy.toml` (legacy and renamed Watcher's Eye rules).
- `poe2/uniques/special/keystones.toml`: non-timeless keystones used to generate `From Nothing` and
  `Flesh Crucible`.
- `poe1/rares.txt`, `poe2/rares.txt`: rare and magic item templates in `PoB` item text format.
- `poe1/foulborn.toml`: Foulborn unique modifier mutations (`unique -> original_mod_id ->
  mutated_mod_id`).

## Initial import and upstream sync

The initial files were converted from the pinned upstream `src/Data/Uniques/*.lua`,
`src/Data/Uniques/Special/{race,New,Generated}.lua`, `src/Data/Rares.lua`, and
`src/Data/ModFoulbornMap.jsonc` files by extracting each Lua item block into blank-line-separated
item text and converting `ModFoulbornMap.jsonc` and the small rule tables into TOML.
`poe2/uniques/special/keystones.toml` takes its keystone list from `data.keystones` in the PoE 2
`src/Modules/Data.lua` file.

On later upstream syncs, diff the upstream files between pins and port the hunks into `data-src/`
by hand. Port changes in `src/Data/Uniques/Special/Generated.lua` to the special unique sources or
to `generated_poe1.rs`, `generated_poe2.rs`, and `watchers_eye.rs` under
`crates/pob-data-gen/src/game_data/uniques/`. See `.agents/skills/sync-upstream/SKILL.md`.
