# Hand-written game data sources and rule tables

This folder holds the hand-written game data inputs and rule tables of Path of Building that pobrs
owns. They are export-time inputs: `pob-data-gen` reads them directly in Rust (with no upstream
checkout, Docker, or Lua) and writes the keys of the compiled files in `data/`. The app does not
read this folder. Frozen visual assets (historical tree art, legion sheets, oils, portraits, and
non-game UI icons) stay directly in `data/assets/<game>/` and are preserved by `export-assets`.

## License

The files derive from the pinned upstream commits in `docs/upstream-pins.toml`. Those files are
(c) 2016 David Gowor (Path of Building Community), under the MIT license that
[data/NOTICE.md](../data/NOTICE.md) quotes. The game data and text in them are (c) Grinding Gear
Games.

## Files

Each game has its own folder (`poe1/`, `poe2/`).

| File                                   | Upstream source                                                                                           | Output                                                                              |
| -------------------------------------- | --------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------- |
| `skills/*.txt`                         | `Export/Skills/*.txt`                                                                                     | `gems` and `skills` of `game-data-<game>.json`                                      |
| `skills/without_template.toml`         | the gems without a template in `Export/Skills/SkillGems.txt`                                              | none (the export checks the client gems against it)                                 |
| `global.toml`                          | the `ModFlag`, `KeywordFlag`, and `SkillType` tables of `Data/Global.lua`                                 | the flags and skill types of `gems` and `skills`                                    |
| `skill_stat_map.json`                  | `Data/SkillStatMap.lua`                                                                                   | `skill_stat_map` of `constants-<game>.json`                                         |
| `minions/minions.json`                 | `Export/Minions/Minions.txt`                                                                              | `minions` of `game-data-<game>.json`                                                |
| `minions/spectres.json`                | `Export/Minions/Spectres.txt`                                                                             | `minions` of `game-data-<game>.json`                                                |
| `poe1/boss_skills.json`                | `Export/Enemies/BossSkills.txt`, `Export/Scripts/bossData.lua` (`oldMethod`), `Modules/ConfigOptions.lua` | `boss_skills` of `game-data-poe1.json`                                              |
| `poe1/bosses.toml`                     | `Export/Enemies/Bosses.txt`                                                                               | `boss_stats` of `constants-poe1.json`, from the client `MonsterTypes`               |
| `poe2/boss_skills.json`                | `Data/BossSkills.lua` (upstream `Export/Scripts/bossData.lua` is disabled)                                | `boss_skills` of `game-data-poe2.json`                                              |
| `config_options/`                      | `Modules/ConfigOptions.lua`                                                                               | `config_options` of `game-data-<game>.json`                                         |
| `display.json`                         | `Modules/BuildDisplayStats.lua`, `Modules/CalcSections.lua`                                               | `display-<game>.json`                                                               |
| `constants.toml`                       | `data.misc`, `data.highPrecisionMods` of `Modules/Data.lua`                                               | `misc_constants`, `high_precision_mods` of `constants-<game>.json`                  |
| `weapon_types.toml`                    | `data.weaponTypeInfo` of `Modules/Data.lua`                                                               | `weapon_types` of `game-data-<game>.json`, with the hands from the base tags        |
| `jewel_radii.toml`                     | the labels and colors of `data.jewelRadii` of `Modules/Data.lua`                                          | `jewel_radii`, with the distances of the client table `PassiveJewelRadii`           |
| `poe1/abyss_notable_names.toml`        | `Data/TimelessJewelData/AbyssNotableNames.lua`                                                            | `legion.abyss_notable_names`                                                        |
| `timeless/legion.json`                 | `Data/TimelessJewelData/LegionPassives.lua`                                                               | `legion.nodes` and `legion.additions` of `game-data-<game>.json`                    |
| `poe1/timeless/timeless_index.json`    | `Data/TimelessJewelData/NodeIndexMapping.lua`                                                             | `timeless_index` of `game-data-poe1.json`                                           |
| `poe1/crucible.toml`                   | `data.casterTagCrucibleUniques`, `data.minionTagCrucibleUniques`                                          | `crucible.caster_uniques`, `crucible.minion_uniques`                                |
| `poe1/drop_only.toml`                  | `Data/DelveDropOnly.lua`, `Data/IncursionDropOnly.lua`                                                    | the `delve` and `incursion` sources of `item_affixes`                               |
| `poe1/rare_like_uniques.toml`          | the `validBases` of `data.rareLikeUniques`                                                                | `unique_valid_bases`                                                                |
| `poe1/vestigial.toml`                  | `Data/Vestigial.lua`                                                                                      | `vestigial_mods`                                                                    |
| `poe2/renamed_bases.toml`              | `Data/RenamedBases_1_0.lua`                                                                               | `renamed_bases`                                                                     |
| `uniques/*.txt`                        | `Data/Uniques/*.lua`, `Data/Uniques/Special/{race,New}.lua`                                               | `uniques` of `game-data-<game>.json`                                                |
| `poe1/uniques/special/`                | `Data/Uniques/Special/Generated.lua`                                                                      | generated `uniques` (`Precursor's Emblem`, `Balance of Terror`, `Watcher's Eye`)    |
| `poe2/uniques/special/keystones.toml`  | `data.keystones` of `Modules/Data.lua`                                                                    | generated `uniques` (`From Nothing`, `Flesh Crucible`)                              |
| `rares.txt`                            | `Data/Rares.lua`                                                                                          | `rares` of `game-data-<game>.json`                                                  |
| `poe1/foulborn.toml`                   | `Data/ModFoulbornMap.jsonc`                                                                               | `foulborn` of `game-data-poe1.json`                                                 |
| `poe2/tree/connectors.toml`, `orbits/` | `Export/Scripts/passivetree_ggg.lua`, `TreeData/<version>/Character*_orbit_*.png`                         | `connection_art` and orbit `images` of `PoE` 2 `target_tree` in `data/assets/poe2/` |

`spawn_weights_poe2.json` does not derive from Path of Building, so it is not in a game folder or in
`sources.toml`. It has the estimated spawn weights of the PoE 2 modifiers, which
[Craft of Exile](https://www.craftofexile.com/weightings?game=poe2) publishes.
`task update:spawn-weights` writes it, and the export puts it in `spawn_weights` of
`game-data-poe2.json`. The file is not in the repository until Craft of Exile allows its use, and
the export works without it.

### Passive trees

`poe1/tree/ascendancies.toml` holds the ascendancy anchors and added passives from
`fix_ascendancy_positions.py`. It also records the layout and coordinate precision of the
older tagged versions. The Rust tree exporter applies the file to each PoE 1 GGG JSON variant.

`poe2/tree/connectors.toml` and `poe2/tree/orbits/` hold the fixed `connectionArt` prefixes and
static orbit connector images from upstream `Export/Scripts/passivetree_ggg.lua`. `export-assets`
copies them into the `PoE` 2 `target_tree` version (deduplicating identical orbit images across
versions). The `PoE` 2 `target_tree` (`1_0`) graph, node data, and sprite sheets come directly
from the local `PoE` 2 install (`Metadata/PassiveSkillGraph.psg`, game tables, `Art/UIImages1.txt`,
and `DDS` textures) with no `data-src/` overrides.

### Skill rules

The skill templates (`skills/*.txt`) are copies of upstream's, one file for each template that the
skill export reads. Keep the final definition when upstream repeats a skill id. Their `#`
directives read the game files. Rust parses the other lines as Lua table constructors.
The parser resolves flags and skill types through `global.toml` and skips function bodies.
The game bundle uses the same gem and skill JSON fields as the upstream reference export.

`skills/without_template.toml` lists the client gems that have no `#skill` on purpose: gems that are
not in the game yet, removed gems, and unused gem effects. The skill export fails for a gem that is
in neither a template nor this list, and for a listed gem that has a template or that the client no
longer has. Its `additional_skills` table does the same for the other skills that an exported gem
grants. A gem whose name starts with `[DNT` is not released and needs no entry. Upstream's list
of all gems and their templates is `Export/Skills/SkillGems.txt`.

`skill_stat_map.json` keeps the shape of the output key. `flags` and `keyword_flags` are the
numbers of the `ModFlag` and `KeywordFlag` sums, and a `SkillType` tag names the skill type.
Use explicit `null` for unused scaling fields and `skill_flag`. `task data:parity` compares
each stat id with the encoded upstream map.

### Minions and boss skills

- `minions/minions.json` and `minions/spectres.json`: directives from upstream
  `Export/Minions/{Minions,Spectres}.txt` with `#mod` lines encoded as `StatModTemplate` JSON and
  synthetic custom entries (such as PoE 1 `GuardianRelicAll`).
- `poe1/boss_skills.json`: directives from `Export/Enemies/BossSkills.txt`, the hardcoded
  `oldMethod` base damages of `Export/Scripts/bossData.lua`, and the `Atziri Flameblast` Uber
  damage modifier of `Modules/ConfigOptions.lua`.
- `poe2/boss_skills.json`: frozen `boss_skills` table of `game-data-poe2.json` (upstream PoE 2
  `Export/Scripts/bossData.lua` is disabled).

The minion and boss skill loaders reject an unknown field, an unknown game id, a duplicate key or
entry, and a malformed value, naming the file and entry.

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
- The `PoE` 1 major and minor god rows have `pantheon_gods: "major"` or `"minor"` and only the
  `Nothing` choice. The export adds a choice for each god of that kind from the client
  `PantheonPanelLayout` table, in client order, with the soul lines as its tooltip.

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

### Timeless jewel tables

`timeless/legion.json` (`poe1/` and `poe2/`) and `poe1/timeless/timeless_index.json` hold the
client-exported `legion` (without `abyss_notable_names`) and `timeless_index` bundle keys matching
the committed `data/timeless/*.zip` tables. `task export:data` reads them directly without an
upstream checkout. When the client tables or target passive tree change (`task check:timeless`
reports differences), regenerate them in this order:

1. `task export:legion` writes the Legion passives of both game installs into
   `timeless/legion.json`.
2. `task export:timeless` reads `poe1/timeless/legion.json` and writes `data/timeless/*.zip`,
   `poe1/timeless/timeless_index.json`, and `timeless_index` in `data/game-data-poe1.json`.
3. `task export:data` writes the new `legion` into both bundles.

Both tasks write the files in the `oxfmt` layout, so `task lint` passes without `task format`.

## How the files were made

A one-time converter (not in the repository) wrote the files from the pinned commits:

1. `skills/*.txt` come from upstream. The import keeps one definition per skill id.
2. `global.toml` has the entries of the three tables of `Data/Global.lua` in upstream order, with
   the comments.
3. `skill_stat_map.json` is the `skill_stat_map` key of the committed `constants-<game>.json`,
   which the pinned Lua export wrote.
4. `minions/*.json` were converted from upstream `Export/Minions/{Minions,Spectres}.txt` by
   evaluating `#mod` lines against upstream `Data/Global.lua` with
   `tools/data-gen/stat_map_codec.lua`, keeping the last entry when a spectre ID appears more than
   once (matching Lua map assignment). `poe1/boss_skills.json` encodes
   `Export/Enemies/BossSkills.txt`, the hardcoded `oldMethod` base damages of
   `Export/Scripts/bossData.lua`, and the `Atziri Flameblast` Uber damage modifier of
   `Modules/ConfigOptions.lua`. `poe2/boss_skills.json` holds the frozen `boss_skills` table of
   the committed `data/game-data-poe2.json`.
5. The other JSON files contain keys of the committed `data/` files from the pinned Lua export.
   `display.json` has `data.misc.DotDpsCap` in place of its value. The `config_options/` files
   have the headings in the `options` list, and the upstream base gem names of the
   `includeTransfigured` rows, without `id` and `before`.
6. The rule table TOML files are the text of the upstream Lua files in upstream order, with the
   comments. A `data.misc` entry that is not a number literal keeps its Lua expression as a string.
7. `poe1/rare_like_uniques.toml` is hand-written from the `data.rareLikeUniques` block.
8. The unique, rare, and Foulborn files were converted from `src/Data/Uniques/*.lua`,
   `src/Data/Uniques/Special/{race,New,Generated}.lua`, `src/Data/Rares.lua`, and
   `src/Data/ModFoulbornMap.jsonc` by extracting each Lua item block into blank-line-separated item
   text and converting `ModFoulbornMap.jsonc` and the small rule tables into TOML.
   `poe2/uniques/special/keystones.toml` takes its keystone list from `data.keystones` in PoE 2
   `src/Modules/Data.lua`.
9. `timeless/legion.json` and `poe1/timeless/timeless_index.json` hold the frozen `legion`
   (`nodes`, `additions`) and `timeless_index` keys of the committed `data/game-data-<game>.json`
   bundles.

The export of each output matched the committed `data/` file after the conversion.

## Upstream source tracking (`sources.toml`)

`data-src/sources.toml` records the upstream source path(s) and git blob SHA at the last port for
every file under `data-src/poe1/` and `data-src/poe2/` (`config_options/` and `poe2/tree/orbits/`
are tracked by directory prefix). `task data:parity` runs `pob-data-gen check-sources`, which:

- verifies that every file under `data-src/<game>/` is covered by `sources.toml` and every entry
  exists on disk;
- checks each recorded SHA against `git rev-parse <pin>:<path>` in the pinned upstream checkout and
  fails when any upstream source changed since the last port, naming the `data-src/` file to port.

## Sync and client updates

- **Upstream sync**: bump the pins, run `pob-data-gen check-sources` (or `task data:parity`) to
  list changed upstream files, port each hunk into `data-src/` by hand, update its blob SHA in
  `data-src/sources.toml`, and re-export with `task export:data`. Port changes in
  `src/Data/Uniques/Special/Generated.lua` to the special unique sources or to `generated_poe1.rs`,
  `generated_poe2.rs`, and `watchers_eye.rs` under `crates/pob-data-gen/src/game_data/uniques/`.
  See `.agents/skills/sync-upstream/SKILL.md`.
- **GGG client patch**: update `client_build` (and `.datc64` schemas or tree tags if changed), run
  `task export:data`, and read `task report:patch`. See `.agents/skills/update-game-data/SKILL.md`.
