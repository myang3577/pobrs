//! Extracts `PoE` 1 item enchantments by skill and source from game files, matching upstream
//! `Export/Scripts/enchant.lua`.

mod skill_map;

use std::collections::{BTreeMap, HashMap};

use pob_core::Game::Poe1;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};

use crate::extract::descriptions::csd::StatDescriptorTable;
use crate::extract::descriptions::poe1_granted::Poe1ExtraLookups;
use crate::extract::tables::{col_int, col_int_list, col_key, col_key_list, col_str, read_table};
use crate::game_data::{EnchantmentCatalog, EnchantmentSourceDef};

const ENCHANTMENT_SOURCES: [(&str, &str); 10] = [
    ("ENKINDLING", "Enkindling Orb"),
    ("INSTILLING", "Instilling Orb"),
    ("RUNESMITH", "Runecraft Bench"),
    ("HEIST", "Heist"),
    ("HARVEST", "Harvest"),
    ("DEDICATION", "Dedication to the Goddess"),
    ("ENDGAME", "Eternal Labyrinth"),
    ("MERCILESS", "Merciless Labyrinth"),
    ("CRUEL", "Cruel Labyrinth"),
    ("NORMAL", "Normal Labyrinth"),
];

const WEAPON_TYPES: [&str; 14] = [
    "Bow",
    "Claw",
    "Dagger",
    "Staff",
    "Wand",
    "One Handed Axe",
    "One Handed Mace",
    "One Handed Sword",
    "Sceptre",
    "Thrusting One Handed Sword",
    "Fishing Rod",
    "Two Handed Axe",
    "Two Handed Mace",
    "Two Handed Sword",
];

struct EnchantmentContext {
    stats: DatTable,
    lookups: Poe1ExtraLookups,
    descriptors: StatDescriptorTable,
    primary_skill_by_stat: HashMap<usize, String>,
    secondary_skill_by_stat: HashMap<usize, String>,
}

/// Extracts all `PoE` 1 enchantments from an open game install.
///
/// # Errors
///
/// Returns an error if any required `.datc64` or `.csd` file is missing or malformed.
pub(crate) fn extract_enchantments(
    files: &GameFiles,
    schema: &SpecSchema,
) -> Result<EnchantmentCatalog, String> {
    let table = |name| read_table(files, schema, Poe1, name);
    let mods_table = table("Mods")?;
    let families_table = table("ModFamily")?;
    let active_skills = table("ActiveSkills")?;
    let base_items = table("BaseItemTypes")?;
    let (lookups, descriptors) = Poe1ExtraLookups::load_with_csd(
        files,
        schema,
        &base_items,
        "Metadata/StatDescriptions/stat_descriptions.csd",
    )?;
    let ctx = EnchantmentContext {
        stats: table("Stats")?,
        lookups,
        descriptors,
        primary_skill_by_stat: index_active_skills_by_stat(&active_skills, "SkillSpecificStat")?,
        secondary_skill_by_stat: index_active_skills_by_stat(
            &active_skills,
            "SecondarySkillSpecificStat",
        )?,
    };

    let mut helmet: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
    let mut by_type: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
    let mut weapon_enchants: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for mod_row in mods_table.rows() {
        let generation = col_int(mod_row, "GenerationType")?;
        let Some(first_family) = first_family_id(mod_row, &families_table)? else {
            continue;
        };
        if generation == 10 {
            add_lab_enchantment(&ctx, mod_row, &first_family, &mut helmet, &mut by_type)?;
        } else if let Some((target_type, source)) =
            other_enchantment_target(generation, &first_family)
        {
            let bucket = if target_type == "Weapon" {
                &mut weapon_enchants
            } else {
                by_type.entry(target_type.to_owned()).or_default()
            };
            push_described(bucket, source, &ctx, mod_row)?;
        }
    }

    for weapon_type in WEAPON_TYPES {
        by_type.insert(weapon_type.to_owned(), weapon_enchants.clone());
    }

    let sources = ENCHANTMENT_SOURCES
        .into_iter()
        .map(|(id, label)| EnchantmentSourceDef {
            id: id.to_owned(),
            label: label.to_owned(),
        })
        .collect();

    Ok(EnchantmentCatalog {
        sources,
        helmet,
        by_type,
    })
}

fn add_lab_enchantment(
    ctx: &EnchantmentContext,
    mod_row: DatRow<'_>,
    family: &str,
    helmet: &mut BTreeMap<String, BTreeMap<String, Vec<String>>>,
    by_type: &mut BTreeMap<String, BTreeMap<String, Vec<String>>>,
) -> Result<(), String> {
    if col_int_list(mod_row, "SpawnWeights")?
        .first()
        .copied()
        .unwrap_or(0)
        <= 0
    {
        return Ok(());
    }
    let Some(diff) = lab_difficulty(col_int(mod_row, "Level")?) else {
        return Ok(());
    };
    let item_type = match family {
        "ConditionalBuffEnchantment" => "Boots",
        "TriggerEnchantment" => "Gloves",
        "BuffEnchantment" => "Belt",
        "SkillEnchantment" => {
            let desc = ctx
                .lookups
                .describe_mod(&ctx.descriptors, &ctx.stats, mod_row)?;
            if !desc.lines.is_empty() {
                let skill = helmet_skill_name(
                    mod_row,
                    &ctx.primary_skill_by_stat,
                    &ctx.secondary_skill_by_stat,
                )?;
                helmet
                    .entry(skill)
                    .or_default()
                    .entry(diff.to_owned())
                    .or_default()
                    .push(desc.lines.join("/"));
            }
            return Ok(());
        }
        _ => return Ok(()),
    };
    push_described(
        by_type.entry(item_type.to_owned()).or_default(),
        diff,
        ctx,
        mod_row,
    )
}

fn lab_difficulty(level: i32) -> Option<&'static str> {
    match level {
        32 => Some("NORMAL"),
        53 => Some("CRUEL"),
        66 => Some("MERCILESS"),
        75 => Some("ENDGAME"),
        83 => Some("DEDICATION"),
        _ => None,
    }
}

fn other_enchantment_target(generation: i32, family: &str) -> Option<(&'static str, &'static str)> {
    match (generation, family) {
        (21, "FlaskEnchantment") => Some(("Flask", "ENKINDLING")),
        (22, "FlaskEnchantment") => Some(("Flask", "INSTILLING")),
        (3, "AlternateArmourQuality") => Some(("Body Armour", "HARVEST")),
        (3, "EnchantmentHeistArmour") => Some(("Body Armour", "HEIST")),
        (3, "AlternateWeaponQuality") => Some(("Weapon", "HARVEST")),
        (3, "EnchantmentHeistWeapon") => Some(("Weapon", "HEIST")),
        _ => None,
    }
}

fn first_family_id(mod_row: DatRow<'_>, families: &DatTable) -> Result<Option<String>, String> {
    let keys = col_key_list(mod_row, "Family")?;
    let Some(&first) = keys.first() else {
        return Ok(None);
    };
    let row = families
        .row(first)
        .ok_or_else(|| format!("Mods.Family references missing row {first}"))?;
    col_str(row, "Id").map(Some)
}

fn push_described(
    bucket: &mut BTreeMap<String, Vec<String>>,
    source: &str,
    ctx: &EnchantmentContext,
    mod_row: DatRow<'_>,
) -> Result<(), String> {
    let desc = ctx
        .lookups
        .describe_mod(&ctx.descriptors, &ctx.stats, mod_row)?;
    bucket
        .entry(source.to_owned())
        .or_default()
        .push(desc.lines.join("/"));
    Ok(())
}

/// Maps each `Stats` row index to the first non-Vaal `ActiveSkills.DisplayName` referencing it in
/// `column`.
fn index_active_skills_by_stat(
    active_skills: &DatTable,
    column: &str,
) -> Result<HashMap<usize, String>, String> {
    let mut by_stat: HashMap<usize, String> = HashMap::new();
    for row in active_skills.rows() {
        let id = col_str(row, "Id")?;
        if id.contains("vaal") {
            continue;
        }
        let display_name = col_str(row, "DisplayName")?;
        if display_name.is_empty() {
            continue;
        }
        for stat_key in col_key_list(row, column)? {
            by_stat
                .entry(stat_key)
                .or_insert_with(|| display_name.clone());
        }
    }
    Ok(by_stat)
}

fn helmet_skill_name(
    mod_row: DatRow<'_>,
    primary: &HashMap<usize, String>,
    secondary: &HashMap<usize, String>,
) -> Result<String, String> {
    let mut skill: Option<String> = None;
    for i in 1..=6 {
        let Some(stat_key) = col_key(mod_row, &format!("Stat{i}"))? else {
            continue;
        };
        if let Some(name) = primary.get(&stat_key) {
            skill = Some(name.clone());
        }
        if let Some(name) = secondary.get(&stat_key) {
            skill = Some(name.clone());
        }
    }
    let mod_id = col_str(mod_row, "Id")?;
    Ok(skill_map::resolve_skill_name(&mod_id, skill))
}
