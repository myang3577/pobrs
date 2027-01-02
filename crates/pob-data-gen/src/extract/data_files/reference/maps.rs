//! The maps: what their item tables add to the base items, and the unique maps.

use std::collections::HashMap;

use pob_core::Game;
use pob_game_files::{DatRow, DatTable};

use super::{fact, join_names, lines};
use crate::assets::game_files::{OpenInstall, read_table};
use crate::extract::tables::{col_int, col_key, col_key_list, col_str, index_by_key};
use crate::reference::{ReferenceArt, ReferenceEntry, ReferenceFact};

const UNIQUE_MAPS: &str = "Unique Maps";
/// The maps that had the name of their area. Maps have only a tier now.
pub(super) const NAMED_MAPS: &str = "Named Maps (legacy)";

/// The kind of the map item `id` of `class`.
pub(super) fn kind(game: Game, id: &str, class: &str) -> Option<&'static str> {
    match (game, class) {
        (Game::Poe1, "MapKey") if id.contains("/MapKeyTier") => Some("Maps"),
        (Game::Poe1, "MapKey") => Some("Special Maps"),
        (Game::Poe1, "Map") => Some(NAMED_MAPS),
        (Game::Poe2, "Map") => Some("Waystones"),
        _ => None,
    }
}

/// The areas that the maps of `PoE` 1 with a name open.
pub(super) struct NamedMaps {
    maps: DatTable,
    /// The `Maps` row of each base item.
    rows: HashMap<usize, usize>,
    areas: DatTable,
    monsters: DatTable,
}

impl NamedMaps {
    /// Reads the tables of `install`. `None` for `PoE` 2, where no map has a name.
    pub(super) fn load(install: &OpenInstall) -> Result<Option<Self>, String> {
        if install.game == Game::Poe2 {
            return Ok(None);
        }
        let maps = read_table(install, "Maps")?;
        Ok(Some(Self {
            rows: index_by_key(&maps, "BaseItemType")?,
            maps,
            areas: read_table(install, "WorldAreas")?,
            monsters: read_table(install, "MonsterVarieties")?,
        }))
    }

    /// The version of the map `base`. Some maps have an item for each version of the Atlas.
    pub(super) fn version(&self, base: usize) -> Result<i32, String> {
        self.map(base)
            .map_or(Ok(0), |map| col_int(map, "MapGeneration"))
    }

    fn map(&self, base: usize) -> Option<DatRow<'_>> {
        self.maps.row(*self.rows.get(&base)?)
    }

    /// The tier of the map `base` and the area that it opens.
    pub(super) fn facts(&self, base: usize) -> Result<Vec<ReferenceFact>, String> {
        let Some(map) = self.map(base) else {
            return Ok(Vec::new());
        };
        let tier = col_int(map, "Tier")?;
        // A thing that is no map, such as the Engraved Ultimatum, has no tier.
        let tier = (tier > 0).then(|| fact("Tier", &tier.to_string()));
        let mut facts: Vec<_> = tier.into_iter().collect();
        let area = col_key(map, "Regular_WorldAreasKey")?.and_then(|key| self.areas.row(key));
        if let Some(area) = area {
            let shaped = col_int(map, "Shaped_AreaLevel")?;
            let level = match shaped {
                1.. => shaped,
                _ => col_int(area, "AreaLevel")?,
            };
            if is_level_of_tier(level, col_int(map, "Tier")?) {
                facts.push(area_level(level));
            }
            facts.extend(bosses(area, &self.monsters)?);
        }
        Ok(facts)
    }
}

fn area_level(level: i32) -> ReferenceFact {
    fact("Area level", &level.to_string())
}

/// Whether a map of `tier` can have had the area level `level`. The game has given some old areas
/// to other maps, with another level. A thing without a tier has any level.
pub(super) fn is_level_of_tier(level: i32, tier: i32) -> bool {
    tier <= 0 || matches!(level - tier, 66 | 67)
}

/// The bosses of `area`.
fn bosses(area: DatRow<'_>, monsters: &DatTable) -> Result<Option<ReferenceFact>, String> {
    let mut bosses: Vec<String> = Vec::new();
    for boss in col_key_list(area, "Bosses")? {
        if let Some(boss) = monsters.row(boss) {
            let name = col_str(boss, "Name")?;
            // A boss without a name has a mark such as `<<>>`.
            if !name.is_empty() && !name.starts_with('<') && !bosses.contains(&name) {
                bosses.push(name);
            }
        }
    }
    Ok((!bosses.is_empty()).then(|| fact("Bosses", &join_names(&bosses))))
}

/// The unique maps of `PoE` 1, which are not base items.
pub(super) fn unique_maps(install: &OpenInstall) -> Result<Vec<ReferenceEntry>, String> {
    if install.game == Game::Poe2 {
        return Ok(Vec::new());
    }
    let areas = read_table(install, "WorldAreas")?;
    let identities = read_table(install, "ItemVisualIdentity")?;
    let flavour = read_table(install, "FlavourText")?;
    let monsters = read_table(install, "MonsterVarieties")?;
    let mut entries: Vec<ReferenceEntry> = Vec::new();
    for map in read_table(install, "UniqueMaps")?.rows() {
        let area = col_key(map, "WorldAreasKey")?.and_then(|key| areas.row(key));
        let identity = col_key(map, "ItemVisualIdentityKey")?.and_then(|key| identities.row(key));
        let (Some(area), Some(identity)) = (area, identity) else {
            continue;
        };
        let name = col_str(map, "Name")?;
        let is_known = entries.iter().any(|entry| entry.name == name);
        if name.is_empty() || is_known {
            continue;
        }
        let text = col_key(map, "FlavourTextKey")?.and_then(|key| flavour.row(key));
        let text = text.map(|text| col_str(text, "Text")).transpose()?;
        entries.push(ReferenceEntry {
            id: col_str(area, "Id")?,
            name,
            kind: UNIQUE_MAPS.to_owned(),
            text: text.iter().map(|text| lines(text)).collect(),
            facts: [area_level(col_int(area, "AreaLevel")?)]
                .into_iter()
                .chain(bosses(area, &monsters)?)
                .collect(),
            tables: Vec::new(),
            art: Some(ReferenceArt::File(col_str(identity, "DDSFile")?)),
        });
    }
    Ok(entries)
}
