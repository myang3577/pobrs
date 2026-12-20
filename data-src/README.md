# Hand-written rule tables

This folder holds the hand-written rule tables of Path of Building that pobrs owns. They are
export-time inputs: `pob-data-gen` reads them and writes the keys of the compiled files in
`data/`. The app does not read this folder.

The tables derive from the files of the pinned upstream commits in `docs/upstream-pins.toml`.
Those files are (c) 2016 David Gowor (Path of Building Community), under the MIT license that
`data/NOTICE.md` quotes. The game text in them is (c) Grinding Gear Games.

## Files

Each game has its own folder (`poe1/`, `poe2/`).

| File                            | Upstream source                                                           | Output                                                             |
| ------------------------------- | ------------------------------------------------------------------------- | ------------------------------------------------------------------ |
| `skills/*.txt`                  | `Export/Skills/*.txt`                                                     | `gems` and `skills` of `game-data-<game>.json`                     |
| `global.toml`                   | the `ModFlag`, `KeywordFlag`, and `SkillType` tables of `Data/Global.lua` | the flags and skill types of `gems` and `skills`                   |
| `skill_stat_map.json`           | `Data/SkillStatMap.lua`                                                   | `skill_stat_map` of `constants-<game>.json`                        |
| `config_options/`               | `Modules/ConfigOptions.lua`                                               | `config_options` of `game-data-<game>.json`                        |
| `display.json`                  | `Modules/BuildDisplayStats.lua`, `Modules/CalcSections.lua`               | `display-<game>.json`                                              |
| `constants.toml`                | `data.misc`, `data.highPrecisionMods` of `Modules/Data.lua`               | `misc_constants`, `high_precision_mods` of `constants-<game>.json` |
| `poe1/abyss_notable_names.toml` | `Data/TimelessJewelData/AbyssNotableNames.lua`                            | `legion.abyss_notable_names`                                       |
| `poe1/crucible.toml`            | `data.casterTagCrucibleUniques`, `data.minionTagCrucibleUniques`          | `crucible.caster_uniques`, `crucible.minion_uniques`               |
| `poe1/drop_only.toml`           | `Data/DelveDropOnly.lua`, `Data/IncursionDropOnly.lua`                    | the `delve` and `incursion` sources of `item_affixes`              |
| `poe1/rare_like_uniques.toml`   | the `validBases` of `data.rareLikeUniques`                                | `unique_valid_bases`                                               |
| `poe1/vestigial.toml`           | `Data/Vestigial.lua`                                                      | `vestigial_mods`                                                   |
| `poe2/jewel_radii.toml`         | `data.jewelRadii["0_1"]` of `Modules/Data.lua`                            | `jewel_radii`                                                      |
| `poe2/renamed_bases.toml`       | `Data/RenamedBases_1_0.lua`                                               | `renamed_bases`                                                    |

The game files supply the other inputs of these outputs: the game constants that `constants.toml`
expressions read, the jewel distance multiplier, the modifiers of the vestigial and drop-only
lists, and the veiled spawn tags of the rare-like uniques.

The skill templates (`skills/*.txt`) are copies of upstream's, one file for each template that the
skill export reads. Keep the final definition when upstream repeats a skill id. Their `#`
directives read the game files. The export copies other lines, such as skill parts and base
modifiers, into the skill files that the Lua export encodes.
Those lines read the tables of `global.toml`, which the export writes as `Global.lua`.

`skill_stat_map.json` keeps the shape of the output key. `flags` and `keyword_flags` are the
numbers of the `ModFlag` and `KeywordFlag` sums, and a `SkillType` tag names the skill type.
Use explicit `null` for unused scaling fields and `skill_flag`. `task data:parity` compares
each stat id with the encoded upstream map.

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

1. `skills/*.txt` come from upstream. The import keeps one definition per skill id.
2. `global.toml` has the entries of the three tables of `Data/Global.lua` in upstream order, with
   the comments.
3. `skill_stat_map.json` is the `skill_stat_map` key of the committed `constants-<game>.json`,
   which the pinned Lua export wrote.
4. The other JSON files contain keys of the committed `data/` files from the pinned Lua export.
   `display.json` has `data.misc.DotDpsCap` in place of its value. The `config_options/` files
   have the headings in the `options` list, and the upstream base gem names of the
   `includeTransfigured` rows, without `id` and `before`.
5. The other TOML files keep upstream order and comments. A `data.misc` entry that is not a
   number literal keeps its Lua expression as a string.
6. `poe1/rare_like_uniques.toml` is hand-written from the `data.rareLikeUniques` block.

The export of each output was the same as the committed `data/` file after the conversion.

## Sync

A sync with a new upstream commit diffs the upstream source files of the table above between the
old and the new pin, and ports each change into these files by hand. See
`.agents/skills/sync-upstream/SKILL.md`.
