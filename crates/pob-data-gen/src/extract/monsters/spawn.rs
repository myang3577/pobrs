//! Precomputed spawn location index for monsters, matching the 3-step `MonsterPackEntries` ->
//! `MonsterPacks` -> `WorldAreas`/`Maps`/`EndGameMaps` lookup in upstream
//! `Export/Scripts/minions.lua`.

use std::collections::{BTreeSet, HashMap, HashSet};

use pob_core::Game;

use crate::extract::skills::dat::{Dat, Row};

const POE1_EXCLUDED_LOCATIONS: [&str; 6] = [
    "Wraeclast Pantheon",
    "PvP Arena",
    "Inner Halls",
    "Endless",
    "Eternal Laboratory",
    "Shrine",
];

/// Precomputed spawn locations keyed by `MonsterVarieties.Name`.
pub(in crate::extract) struct SpawnIndex {
    /// Monster display name -> pack IDs that spawn it.
    packs_by_monster_name: HashMap<String, Vec<String>>,
    /// Pack ID -> areas from `MonsterPacks.WorldAreas` and map native packs.
    areas_by_pack_id: AreasByPack,
}

type AreasByPack = HashMap<String, Vec<SpawnArea>>;

/// An area with a pack.
#[derive(Clone)]
struct SpawnArea {
    /// `WorldAreas.Id`.
    id: String,
    /// The display name, with the act or `(Map)`.
    name: String,
}

impl SpawnIndex {
    /// Builds the spawn index once for all monsters in `dat`.
    pub(in crate::extract) fn build(game: Game, dat: &Dat) -> Result<Self, String> {
        let mut packs_by_monster_name: HashMap<String, Vec<String>> = HashMap::new();
        let seen_pack_ids = collect_pack_entries(dat, &mut packs_by_monster_name)?;
        collect_pack_boss_and_additional(game, dat, &seen_pack_ids, &mut packs_by_monster_name)?;
        let mut areas_by_pack_id = collect_pack_world_areas(game, dat, &seen_pack_ids)?;
        match game {
            Game::Poe1 => add_poe1_map_areas(dat, &mut areas_by_pack_id)?,
            Game::Poe2 => add_poe2_map_areas(dat, &mut areas_by_pack_id)?,
        }
        Ok(Self {
            packs_by_monster_name,
            areas_by_pack_id,
        })
    }

    /// Returns the sorted spawn locations for a monster variety display name.
    pub(in crate::extract) fn locations(&self, game: Game, monster_name: &str) -> Vec<String> {
        let areas = self.areas(monster_name);
        let unique: BTreeSet<_> = areas.map(|area| area.name.as_str()).collect();
        match game {
            Game::Poe1 => unique
                .into_iter()
                .filter(|name| !POE1_EXCLUDED_LOCATIONS.iter().any(|bad| name.contains(bad)))
                .map(str::to_owned)
                .collect(),
            Game::Poe2 => unique
                .into_iter()
                .map(|name| {
                    if name == "The Ziggurat Refuge" {
                        "Found in Maps".to_owned()
                    } else {
                        name.to_owned()
                    }
                })
                .collect(),
        }
    }

    /// Returns the sorted `WorldAreas.Id` of each area with a monster variety display name.
    pub(in crate::extract) fn area_ids(&self, monster_name: &str) -> BTreeSet<&str> {
        let areas = self.areas(monster_name);
        areas.map(|area| area.id.as_str()).collect()
    }

    fn areas(&self, monster_name: &str) -> impl Iterator<Item = &SpawnArea> {
        let packs = self.packs_by_monster_name.get(monster_name);
        let packs = packs.into_iter().flatten();
        packs
            .filter_map(|pack_id| self.areas_by_pack_id.get(pack_id))
            .flatten()
    }
}

fn collect_pack_entries(
    dat: &Dat,
    packs_by_monster_name: &mut HashMap<String, Vec<String>>,
) -> Result<HashSet<String>, String> {
    let mut seen_pack_ids = HashSet::new();
    for entry in dat.rows("MonsterPackEntries")? {
        let Some(pack) = entry.link("MonsterPacksKey", "MonsterPacks")? else {
            continue;
        };
        let pack_id = pack.str("Id")?;
        seen_pack_ids.insert(pack_id.clone());
        if let Some(variety) = entry.link("MonsterVarietiesKey", "MonsterVarieties")? {
            packs_by_monster_name
                .entry(variety.str("Name")?)
                .or_default()
                .push(pack_id);
        }
    }
    Ok(seen_pack_ids)
}

fn collect_pack_boss_and_additional(
    game: Game,
    dat: &Dat,
    seen_pack_ids: &HashSet<String>,
    packs_by_monster_name: &mut HashMap<String, Vec<String>>,
) -> Result<(), String> {
    let columns: &[&str] = match game {
        Game::Poe1 => &["BossMonster_MonsterVarietiesKeys"],
        Game::Poe2 => &["AdditionalMonsters", "BossMonsters"],
    };
    for pack_id in seen_pack_ids {
        let Some(pack) = dat.row_by_str("MonsterPacks", "Id", pack_id)? else {
            continue;
        };
        let resolved_id = pack.str("Id")?;
        for &col in columns {
            for monster in pack.links(col, "MonsterVarieties")? {
                packs_by_monster_name
                    .entry(monster.str("Name")?)
                    .or_default()
                    .push(resolved_id.clone());
            }
        }
    }
    Ok(())
}

fn collect_pack_world_areas(
    game: Game,
    dat: &Dat,
    seen_pack_ids: &HashSet<String>,
) -> Result<AreasByPack, String> {
    let mut areas_by_pack_id = AreasByPack::new();
    for pack_id in seen_pack_ids {
        let Some(pack) = dat.row_by_str("MonsterPacks", "Id", pack_id)? else {
            continue;
        };
        let entry = areas_by_pack_id.entry(pack_id.clone()).or_default();
        for area_ref in pack.links("WorldAreas", "WorldAreas")? {
            // Upstream calls `dat("WorldAreas"):GetRow("Id", worldAreaRef.Id)`.
            let Some(area) = dat.row_by_str("WorldAreas", "Id", &area_ref.str("Id")?)? else {
                continue;
            };
            if let Some(name) = format_pack_world_area(game, area)? {
                let id = area.str("Id")?;
                entry.push(SpawnArea { id, name });
            }
        }
    }
    Ok(areas_by_pack_id)
}

fn has_map_tag(area: Row<'_>) -> Result<bool, String> {
    for tag in area.links("Tags", "Tags")? {
        if tag.str("Id")? == "map" {
            return Ok(true);
        }
    }
    Ok(false)
}

fn format_pack_world_area(game: Game, area: Row<'_>) -> Result<Option<String>, String> {
    match game {
        Game::Poe1 => format_poe1_pack_area(area),
        Game::Poe2 => format_poe2_pack_area(area),
    }
}

fn format_poe1_pack_area(area: Row<'_>) -> Result<Option<String>, String> {
    let id = area.str("Id")?;
    let name = area.str("Name")?;
    if name == "NULL"
        || name.is_empty()
        || id.contains("Descent")
        || name.contains("Memory Void")
        || id.contains("Royale")
    {
        return Ok(None);
    }
    let act = area.int("Act")?;
    if has_map_tag(area)? {
        Ok(Some(format!("{name} (Map)")))
    } else if act == 0 || act > 10 {
        Ok(Some(name))
    } else {
        Ok(Some(format!("{name} (Act {act})")))
    }
}

fn format_poe2_pack_area(area: Row<'_>) -> Result<Option<String>, String> {
    let id = area.str("Id")?;
    let name = area.str("Name")?;
    if name == "NULL" || name.contains("DNT") {
        return Ok(None);
    }
    let act = area.int("Act")?;
    if has_map_tag(area)? {
        Ok(Some(format!("{name} (Map)")))
    } else if let Some(floor) = sanctum_floor(&id) {
        Ok(Some(format!("{name} (Floor {floor})")))
    } else if act != 10 && name != "Trial of the Sekhemas" {
        Ok(Some(format!("{name} (Act {act})")))
    } else {
        Ok(Some(name))
    }
}

fn sanctum_floor(area_id: &str) -> Option<&str> {
    let rest = area_id.strip_prefix("Sanctum_")?;
    let digits_len = rest.bytes().take_while(u8::is_ascii_digit).count();
    (digits_len > 0).then_some(&rest[..digits_len])
}

fn format_map_area(game: Game, dat: &Dat, area_ref: Row<'_>) -> Result<Option<SpawnArea>, String> {
    let Some(area) = dat.row_by_str("WorldAreas", "Id", &area_ref.str("Id")?)? else {
        return Ok(None);
    };
    let name = area.str("Name")?;
    if name == "NULL" || (game == Game::Poe2 && name.contains("DNT")) {
        return Ok(None);
    }
    let act = area.int("Act")?;
    let display = if has_map_tag(area)? {
        format!("{name} (Map)")
    } else if (game == Game::Poe1 && act <= 10) || (game == Game::Poe2 && act != 10) {
        format!("{name} (Act {act})")
    } else {
        name
    };
    Ok(Some(SpawnArea {
        id: area.str("Id")?,
        name: display,
    }))
}

fn add_poe1_map_areas(dat: &Dat, areas_by_pack_id: &mut AreasByPack) -> Result<(), String> {
    for map_row in dat.rows("Maps")? {
        let native_packs = map_row.links("MonsterPacksKey", "MonsterPacks")?;
        if native_packs.is_empty() {
            continue;
        }
        let mut area_displays = Vec::new();
        for column in ["Regular_WorldAreasKey", "Unique_WorldAreasKey"] {
            if let Some(area_ref) = map_row.link(column, "WorldAreas")?
                && let Some(display) = format_map_area(Game::Poe1, dat, area_ref)?
            {
                area_displays.push(display);
            }
        }
        if area_displays.is_empty() {
            continue;
        }
        for pack in native_packs {
            areas_by_pack_id
                .entry(pack.str("Id")?)
                .or_default()
                .extend(area_displays.iter().cloned());
        }
    }
    Ok(())
}

fn add_poe2_map_areas(dat: &Dat, areas_by_pack_id: &mut AreasByPack) -> Result<(), String> {
    for map_row in dat.rows("EndGameMaps")? {
        let native_packs = map_row.links("NativePacks", "MonsterPacks")?;
        if native_packs.is_empty() {
            continue;
        }
        let Some(area_ref) = map_row.link("Id", "WorldAreas")? else {
            continue;
        };
        let Some(display) = format_map_area(Game::Poe2, dat, area_ref)? else {
            continue;
        };
        for pack in native_packs {
            areas_by_pack_id
                .entry(pack.str("Id")?)
                .or_default()
                .push(display.clone());
        }
    }
    Ok(())
}
