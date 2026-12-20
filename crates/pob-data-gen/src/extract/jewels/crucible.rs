//! Extracts `PoE` 1 Crucible weapon passive modifiers from game files, matching upstream
//! `Export/Scripts/crucible.lua` and `export_crucible.lua`.

use std::collections::HashMap;

use pob_core::Game::Poe1;
use pob_game_files::{GameFiles, SpecSchema};

use crate::extract::descriptions::mod_stats::read_mod_implicit_tags;
use crate::extract::descriptions::poe1_granted::Poe1ExtraLookups;
use crate::extract::tables::{col_int, col_int_list, col_key, col_key_list, col_str, read_table};
use crate::game_data::CrucibleMod;

/// Extracts all `PoE` 1 Crucible node modifiers in upstream dropdown order (`Spawn` first, then
/// `id` ascending). Hand-written unique title lists stay outside game-file extraction.
///
/// # Errors
///
/// Returns an error if any required `.datc64` or `.csd` file is missing or malformed.
pub(crate) fn extract_crucible_mods(
    files: &GameFiles,
    schema: &SpecSchema,
) -> Result<Vec<CrucibleMod>, String> {
    let table = |name| read_table(files, schema, Poe1, name);
    let weapon_passives = table("WeaponPassiveSkills")?;
    let mods_table = table("Mods")?;
    let stats_table = table("Stats")?;
    let tags_table = table("Tags")?;
    let base_items = table("BaseItemTypes")?;

    let (lookups, descriptors) = Poe1ExtraLookups::load_with_csd(
        files,
        schema,
        &base_items,
        "Metadata/StatDescriptions/stat_descriptions.csd",
    )?;

    let mut by_id: HashMap<String, (bool, CrucibleMod)> = HashMap::new();
    for row in weapon_passives.rows() {
        let Some(mod_key) = col_key(row, "Mod")? else {
            continue;
        };
        let mod_row = mods_table
            .row(mod_key)
            .ok_or_else(|| format!("WeaponPassiveSkills references missing Mods row {mod_key}"))?;
        let id = col_str(mod_row, "Id")?;
        if id.ends_with("HardMode") {
            continue;
        }
        let desc = lookups.describe_mod(&descriptors, &stats_table, mod_row)?;
        if desc.orders.is_empty() {
            continue;
        }
        let is_spawn = col_int(mod_row, "GenerationType")? == 31;
        let tier = u8::try_from(col_int(row, "ModTier")?)
            .map_err(|err| format!("invalid ModTier for {id}: {err}"))?;
        let locations = col_int_list(row, "NodeSpawnLocation")?
            .into_iter()
            .map(|value| {
                usize::try_from(value)
                    .map_err(|err| format!("invalid NodeSpawnLocation for {id}: {err}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let tags = read_mod_implicit_tags(mod_row, &tags_table)?;
        let spawn_tags = col_key_list(mod_row, "SpawnTags")?;
        let spawn_weights = col_int_list(mod_row, "SpawnWeights")?;
        let mut weights = Vec::with_capacity(spawn_tags.len());
        for (tag_key, weight) in spawn_tags.into_iter().zip(spawn_weights) {
            let tag_row = tags_table.row(tag_key).ok_or_else(|| {
                format!("Crucible mod {id} references missing Tags row {tag_key}")
            })?;
            let weight = u32::try_from(weight)
                .map_err(|err| format!("invalid SpawnWeights for {id}: {err}"))?;
            weights.push((col_str(tag_row, "Id")?, weight));
        }
        by_id.insert(
            id.clone(),
            (
                is_spawn,
                CrucibleMod {
                    id,
                    tier,
                    locations,
                    lines: desc.lines,
                    tags,
                    weights,
                },
            ),
        );
    }

    let mut entries: Vec<(bool, CrucibleMod)> = by_id.into_values().collect();
    entries
        .sort_by(|(a_spawn, a), (b_spawn, b)| b_spawn.cmp(a_spawn).then_with(|| a.id.cmp(&b.id)));
    Ok(entries.into_iter().map(|(_, entry)| entry).collect())
}
