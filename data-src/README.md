# Hand-written rule tables

This folder holds the hand-written rule tables of Path of Building that pobrs owns. They are
export-time inputs: `pob-data-gen` reads them and writes the keys of the compiled files in
`data/`. The app does not read this folder.

The tables derive from the files of the pinned upstream commits in `docs/upstream-pins.toml`.
Those files are (c) 2016 David Gowor (Path of Building Community), under the MIT license that
`data/NOTICE.md` quotes. The game text in them is (c) Grinding Gear Games.

## Files

Each game has its own folder (`poe1/`, `poe2/`).

| File                            | Upstream source                                                  | Output                                                             |
| ------------------------------- | ---------------------------------------------------------------- | ------------------------------------------------------------------ |
| `config_options/`               | `Modules/ConfigOptions.lua`                                      | `config_options` of `game-data-<game>.json`                        |
| `display.json`                  | `Modules/BuildDisplayStats.lua`, `Modules/CalcSections.lua`      | `display-<game>.json`                                              |
| `constants.toml`                | `data.misc`, `data.highPrecisionMods` of `Modules/Data.lua`      | `misc_constants`, `high_precision_mods` of `constants-<game>.json` |
| `poe1/abyss_notable_names.toml` | `Data/TimelessJewelData/AbyssNotableNames.lua`                   | `legion.abyss_notable_names`                                       |
| `poe1/crucible.toml`            | `data.casterTagCrucibleUniques`, `data.minionTagCrucibleUniques` | `crucible.caster_uniques`, `crucible.minion_uniques`               |
| `poe1/drop_only.toml`           | `Data/DelveDropOnly.lua`, `Data/IncursionDropOnly.lua`           | the `delve` and `incursion` sources of `item_affixes`              |
| `poe1/rare_like_uniques.toml`   | the `validBases` of `data.rareLikeUniques`                       | `unique_valid_bases`                                               |
| `poe1/vestigial.toml`           | `Data/Vestigial.lua`                                             | `vestigial_mods`                                                   |
| `poe2/jewel_radii.toml`         | `data.jewelRadii["0_1"]` of `Modules/Data.lua`                   | `jewel_radii`                                                      |
| `poe2/renamed_bases.toml`       | `Data/RenamedBases_1_0.lua`                                      | `renamed_bases`                                                    |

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

## How the files were made

A one-time converter (not in the repository) wrote the files from the pinned commits:

1. The JSON files are the keys of the committed `data/` files, which the pinned Lua export wrote.
   `display.json` has `data.misc.DotDpsCap` in place of its value. The `config_options/` files
   have the headings in the `options` list, and the upstream base gem names of the
   `includeTransfigured` rows, without `id` and `before`.
2. The TOML files are the text of the upstream Lua files in upstream order, with the comments. A
   `data.misc` entry that is not a number literal keeps its Lua expression as a string.
3. `poe1/rare_like_uniques.toml` is hand-written from the `data.rareLikeUniques` block.

The export of each output was the same as the committed `data/` file after the conversion.

## Sync

A sync with a new upstream commit diffs the upstream source files of the table above between the
old and the new pin, and ports each change into these files by hand. See
`.agents/skills/sync-upstream/SKILL.md`.
