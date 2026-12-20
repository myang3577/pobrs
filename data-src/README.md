# Hand-written rule tables

This folder holds the hand-written rule tables of Path of Building that pobrs owns. They are
export-time inputs: `pob-data-gen` reads them and writes the keys of the compiled files in
`data/`. The app does not read this folder.

The tables derive from the files of the pinned upstream commits in `docs/upstream-pins.toml`.
Those files are (c) 2016 David Gowor (Path of Building Community), under the MIT license that
`data/NOTICE.md` quotes. The game text in them is (c) Grinding Gear Games.

## Files

Each game has its own folder (`poe1/`, `poe2/`).

| File                  | Upstream source                                                           | Output                                           |
| --------------------- | ------------------------------------------------------------------------- | ------------------------------------------------ |
| `skills/*.txt`        | `Export/Skills/*.txt`                                                     | `gems` and `skills` of `game-data-<game>.json`   |
| `global.toml`         | the `ModFlag`, `KeywordFlag`, and `SkillType` tables of `Data/Global.lua` | the flags and skill types of `gems` and `skills` |
| `skill_stat_map.json` | `Data/SkillStatMap.lua`                                                   | `skill_stat_map` of `constants-<game>.json`      |

The skill templates (`skills/*.txt`) are copies of upstream's, one file for each template that the
skill export reads. Their `#` directives read the game files, and the export copies their other
lines (stat maps, skill parts, base modifiers) into the skill files that the Lua export encodes.
Those lines read the tables of `global.toml`, which the export writes as `Global.lua`.

`skill_stat_map.json` keeps the shape of the output key. `flags` and `keyword_flags` are the
numbers of the `ModFlag` and `KeywordFlag` sums, and a `SkillType` tag names the skill type.

## How the files were made

A one-time converter (not in the repository) wrote the files from the pinned commits:

1. `skills/*.txt` are the upstream files, unchanged.
2. `global.toml` has the entries of the three tables of `Data/Global.lua` in upstream order, with
   the comments.
3. `skill_stat_map.json` is the `skill_stat_map` key of the committed `constants-<game>.json`,
   which the pinned Lua export wrote.

The export of each output was the same as the committed `data/` file after the conversion.

## Sync

A sync with a new upstream commit diffs the upstream source files of the table above between the
old and the new pin, and ports each change into these files by hand. See
`.agents/skills/sync-upstream/SKILL.md`.
