# Hand-written game data sources and rule tables

This folder holds the hand-written game data inputs and rule tables of Path of Building that pobrs
owns. They are export-time inputs: `pob-data-gen` reads them and writes the keys of the compiled
files in `data/`. The app does not read this folder.

## License

The files derive from the pinned upstream commits in `docs/upstream-pins.toml`. Those files are
(c) 2016 David Gowor (Path of Building Community), under the MIT license that
[data/NOTICE.md](../data/NOTICE.md) quotes. The game data and text in them are (c) Grinding Gear
Games.

## Files

Each game has its own folder (`poe1/`, `poe2/`).

| File                                  | Upstream source                                                  | Output                                                                           |
| ------------------------------------- | ---------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| `config_options/`                     | `Modules/ConfigOptions.lua`                                      | `config_options` of `game-data-<game>.json`                                      |
| `display.json`                        | `Modules/BuildDisplayStats.lua`, `Modules/CalcSections.lua`      | `display-<game>.json`                                                            |
| `constants.toml`                      | `data.misc`, `data.highPrecisionMods` of `Modules/Data.lua`      | `misc_constants`, `high_precision_mods` of `constants-<game>.json`               |
| `poe1/abyss_notable_names.toml`       | `Data/TimelessJewelData/AbyssNotableNames.lua`                   | `legion.abyss_notable_names`                                                     |
| `poe1/crucible.toml`                  | `data.casterTagCrucibleUniques`, `data.minionTagCrucibleUniques` | `crucible.caster_uniques`, `crucible.minion_uniques`                             |
| `poe1/drop_only.toml`                 | `Data/DelveDropOnly.lua`, `Data/IncursionDropOnly.lua`           | the `delve` and `incursion` sources of `item_affixes`                            |
| `poe1/rare_like_uniques.toml`         | the `validBases` of `data.rareLikeUniques`                       | `unique_valid_bases`                                                             |
| `poe1/vestigial.toml`                 | `Data/Vestigial.lua`                                             | `vestigial_mods`                                                                 |
| `poe2/jewel_radii.toml`               | `data.jewelRadii["0_1"]` of `Modules/Data.lua`                   | `jewel_radii`                                                                    |
| `poe2/renamed_bases.toml`             | `Data/RenamedBases_1_0.lua`                                      | `renamed_bases`                                                                  |
| `uniques/*.txt`                       | `Data/Uniques/*.lua`, `Data/Uniques/Special/{race,New}.lua`      | `uniques` of `game-data-<game>.json`                                             |
| `poe1/uniques/special/`               | `Data/Uniques/Special/Generated.lua`                             | generated `uniques` (`Precursor's Emblem`, `Balance of Terror`, `Watcher's Eye`) |
| `poe2/uniques/special/keystones.toml` | `data.keystones` of `Modules/Data.lua`                           | generated `uniques` (`From Nothing`, `Flesh Crucible`)                           |
| `rares.txt`                           | `Data/Rares.lua`                                                 | `rares` of `game-data-<game>.json`                                               |
| `poe1/foulborn.toml`                  | `Data/ModFoulbornMap.jsonc`                                      | `foulborn` of `game-data-poe1.json`                                              |

### Rule tables

The game files supply the other inputs of these outputs: the game constants that `constants.toml`
expressions read, the jewel distance multiplier, the modifiers of the vestigial and drop-only
lists, and the veiled spawn tags of the rare-like uniques.

`display.json` keeps the shape of the output key. A color is a `{color:<name>}` marker and a Lua
function is `{"function": "<source>"}`. A function keeps `data.misc.<name>` as upstream has it;
the export puts in the number of `constants.toml`.

`config_options/` has one file for each section, named by its position in upstream order:

- `options` lists the rows of the section in upstream order. A row with a `name` (upstream `var`)
  is an option. A row without one is a heading.
- The export computes the `id` of each row (its position in the upstream list) and the `before`
  of each heading (the number of options above it in the section).
- The effects of an option are the modifiers of its upstream `apply` function.
- A row with upstream `includeTransfigured` has `include_transfigured: true` and the base gem
  names of upstream in its `ifSkill` rule. The export adds the names of all gems of the bundle
  that share the game id of a base gem, as upstream does.

### Uniques, rares, and Foulborn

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

## How the files were made

A one-time converter (not in the repository) wrote the files from the pinned commits:

1. The JSON files are the keys of the committed `data/` files, which the pinned Lua export wrote.
   `display.json` has `data.misc.DotDpsCap` in place of its value. The `config_options/` files
   have the headings in the `options` list, and the upstream base gem names of the
   `includeTransfigured` rows, without `id` and `before`.
2. The rule table TOML files are the text of the upstream Lua files in upstream order, with the
   comments. A `data.misc` entry that is not a number literal keeps its Lua expression as a string.
3. `poe1/rare_like_uniques.toml` is hand-written from the `data.rareLikeUniques` block.
4. The unique, rare, and Foulborn files were converted from `src/Data/Uniques/*.lua`,
   `src/Data/Uniques/Special/{race,New,Generated}.lua`, `src/Data/Rares.lua`, and
   `src/Data/ModFoulbornMap.jsonc` by extracting each Lua item block into blank-line-separated item
   text and converting `ModFoulbornMap.jsonc` and the small rule tables into TOML.
   `poe2/uniques/special/keystones.toml` takes its keystone list from `data.keystones` in PoE 2
   `src/Modules/Data.lua`.

The export of each output matched the committed `data/` file after the conversion.

## Sync

A sync with a new upstream commit diffs the upstream source files of the table above between the
old and the new pin, and ports each change into these files by hand. Port changes in
`src/Data/Uniques/Special/Generated.lua` to the special unique sources or to `generated_poe1.rs`,
`generated_poe2.rs`, and `watchers_eye.rs` under `crates/pob-data-gen/src/game_data/uniques/`. See
`.agents/skills/sync-upstream/SKILL.md`.
