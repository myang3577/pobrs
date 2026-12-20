# Hand-written rule tables

This folder holds the hand-written rule tables of Path of Building that pobrs owns. They are
export-time inputs: `pob-data-gen` reads them and writes the keys of the compiled files in
`data/`. The app does not read this folder.

The tables derive from the files of the pinned upstream commits in `docs/upstream-pins.toml`.
Those files are (c) 2016 David Gowor (Path of Building Community), under the MIT license that
`data/NOTICE.md` quotes. The game data in them is (c) Grinding Gear Games.

## Files

Each game has its own folder (`poe1/`, `poe2/`).

| File                    | Upstream source                                                                                           | Output                                 |
| ----------------------- | --------------------------------------------------------------------------------------------------------- | -------------------------------------- |
| `minions/minions.json`  | `Export/Minions/Minions.txt`                                                                              | `minions` of `game-data-<game>.json`   |
| `minions/spectres.json` | `Export/Minions/Spectres.txt`                                                                             | `minions` of `game-data-<game>.json`   |
| `poe1/boss_skills.json` | `Export/Enemies/BossSkills.txt`, `Export/Scripts/bossData.lua` (`oldMethod`), `Modules/ConfigOptions.lua` | `boss_skills` of `game-data-poe1.json` |
| `poe2/boss_skills.json` | `Data/BossSkills.lua` (upstream `Export/Scripts/bossData.lua` is disabled)                                | `boss_skills` of `game-data-poe2.json` |

## How the files were made

A one-time converter (not in the repository) wrote `minions/*.json` from the pinned upstream
`Export/Minions/{Minions,Spectres}.txt` files by evaluating `#mod` lines against upstream
`Data/Global.lua` with `tools/data-gen/stat_map_codec.lua`, keeping the last entry when a spectre
ID appears more than once (matching Lua map assignment). `poe1/boss_skills.json` encodes the
directives of `Export/Enemies/BossSkills.txt`, the hardcoded `oldMethod` base damages of
`Export/Scripts/bossData.lua`, and the `Atziri Flameblast` Uber damage modifier of
`Modules/ConfigOptions.lua`. `poe2/boss_skills.json` holds the frozen `boss_skills` table of the
committed `data/game-data-poe2.json`.

## Sync

A sync with a new upstream commit diffs the upstream source files in the table above between the
old and new pins and ports each change into these files by hand. See
`.agents/skills/sync-upstream/SKILL.md`.

The export rejects an unknown field, an unknown game id, a duplicate key or entry, and a malformed
value in these files. The error names the file and the entry.
