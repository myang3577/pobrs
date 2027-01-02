//! Extracts `minions` for `PoE` 1 and `PoE` 2 from local game files and `data-src/<game>/minions/`,
//! porting upstream `Export/Scripts/minions.lua` and `tools/data-gen/export_game_data.lua`.

use std::collections::{BTreeMap, HashMap, HashSet};

use pob_core::Game;
use serde_json::{Number, Value};

use super::object_template::ObjectTemplateReader;
use super::source::{MinionDirective, MinionSources};
use super::spawn::SpawnIndex;
use super::spirit::spirit_reservation;
use crate::assets::game_files::OpenInstall;
use crate::constants::{SkillStatMapping, StatModTemplate};
use crate::extract::skills::dat::{Dat, Row};
use crate::game_data::{CompanionDef, MinionDef, MonsterCategory, MonsterDef};

const POE1_TABLES: [&str; 14] = [
    "MonsterVarieties",
    "MonsterTypes",
    "MonsterResistances",
    "MonsterCategories",
    "SpectreOverrides",
    "MonsterPackEntries",
    "MonsterPacks",
    "WorldAreas",
    "Maps",
    "ItemisedCorpse",
    "ItemClasses",
    "Tags",
    "Mods",
    "Stats",
];

const POE2_TABLES: [&str; 12] = [
    "MonsterVarieties",
    "MonsterTypes",
    "MonsterResistances",
    "MonsterCategories",
    "MonsterPackEntries",
    "MonsterPacks",
    "WorldAreas",
    "EndGameMaps",
    "ItemClasses",
    "Tags",
    "Mods",
    "Stats",
];

/// Monster tags that upstream rules read (`export_game_data.lua` `MONSTER_TAGS`).
const KEPT_MONSTER_TAGS: [&str; 4] = ["beast", "construct", "skeleton", "spider"];

/// Extracts the full `minions` map (skill minions + spectres) from an open game install.
/// `known_skills` holds the skill ids without a `GrantedEffects` row that a hand-written skill may
/// name: the skills that the skill templates define by hand.
pub(super) fn extract_minions_from_install(
    install: &OpenInstall,
    sources: &MinionSources,
    skill_stat_map: &BTreeMap<String, SkillStatMapping>,
    known_skills: &HashSet<String>,
) -> Result<BTreeMap<String, MinionDef>, String> {
    let mut table_names: Vec<&'static str> = match install.game {
        Game::Poe1 => POE1_TABLES.to_vec(),
        Game::Poe2 => POE2_TABLES.to_vec(),
    };
    table_names.push("GrantedEffects");
    let dat = Dat::load(install, &table_names)?;
    let mut templates = ObjectTemplateReader::new(&install.files);
    extract_minions_from_dat(
        install.game,
        &dat,
        &mut templates,
        sources,
        skill_stat_map,
        known_skills,
    )
}

pub(super) fn extract_minions_from_dat(
    game: Game,
    dat: &Dat,
    templates: &mut ObjectTemplateReader<'_>,
    sources: &MinionSources,
    skill_stat_map: &BTreeMap<String, SkillStatMapping>,
    known_skills: &HashSet<String>,
) -> Result<BTreeMap<String, MinionDef>, String> {
    let spawn_index = SpawnIndex::build(game, dat)?;
    let spectre_overrides = build_spectre_overrides(game, dat)?;
    let itemised_corpses = build_itemised_corpses(game, dat)?;

    let ctx = MinionContext {
        game,
        dat,
        spawn_index: &spawn_index,
        spectre_overrides: &spectre_overrides,
        itemised_corpses: &itemised_corpses,
        skill_stat_map,
        known_skills,
    };

    let mut minions = BTreeMap::new();
    for (file, is_spectre) in [(&sources.minions, false), (&sources.spectres, true)] {
        for (id, custom) in &file.custom {
            check_skill_ids(&ctx, &custom.skill_list).map_err(|err| file.entry_error(id, &err))?;
            let mut custom = custom.clone();
            if is_spectre {
                custom.limit = Some("ActiveSpectreLimit".to_owned());
            }
            minions.insert(id.clone(), custom);
        }
        for directive in &file.entries {
            let id = directive.output_id();
            let def = build_minion(&ctx, templates, directive, is_spectre)
                .map_err(|err| file.entry_error(id, &err))?;
            minions.insert(id.to_owned(), def);
        }
    }
    Ok(minions)
}

/// Fails when a hand-written skill id is neither a `GrantedEffects` row nor a known skill.
fn check_skill_ids(ctx: &MinionContext<'_>, ids: &[String]) -> Result<(), String> {
    for id in ids {
        if !ctx.known_skills.contains(id)
            && ctx.dat.row_by_str("GrantedEffects", "Id", id)?.is_none()
        {
            return Err(format!(
                "unknown skill '{id}': no GrantedEffects row and no skill template"
            ));
        }
    }
    Ok(())
}

struct MinionContext<'a> {
    game: Game,
    dat: &'a Dat,
    spawn_index: &'a SpawnIndex,
    spectre_overrides: &'a HashMap<String, usize>,
    itemised_corpses: &'a HashSet<usize>,
    skill_stat_map: &'a BTreeMap<String, SkillStatMapping>,
    known_skills: &'a HashSet<String>,
}

fn build_spectre_overrides(game: Game, dat: &Dat) -> Result<HashMap<String, usize>, String> {
    let mut overrides = HashMap::new();
    if game != Game::Poe1 {
        return Ok(overrides);
    }
    for row in dat.rows("SpectreOverrides")? {
        if let (Some(monster), Some(spectre)) = (
            row.link("Monster", "MonsterVarieties")?,
            row.link("Spectre", "MonsterVarieties")?,
        ) {
            overrides
                .entry(monster.str("Id")?)
                .or_insert(spectre.index());
        }
    }
    Ok(overrides)
}

fn build_itemised_corpses(game: Game, dat: &Dat) -> Result<HashSet<usize>, String> {
    let mut corpses = HashSet::new();
    if game != Game::Poe1 {
        return Ok(corpses);
    }
    for row in dat.rows("ItemisedCorpse")? {
        if let Some(monster) = row.link("Monster", "MonsterVarieties")? {
            corpses.insert(monster.index());
        }
    }
    Ok(corpses)
}

fn resolve_variety<'a>(
    ctx: &'a MinionContext<'a>,
    variety_id: &str,
) -> Result<(Row<'a>, Row<'a>), String> {
    let base_variety = ctx
        .dat
        .row_by_str("MonsterVarieties", "Id", variety_id)?
        .ok_or_else(|| format!("missing MonsterVarieties row '{variety_id}'"))?;
    let variety = match ctx.spectre_overrides.get(&base_variety.str("Id")?).copied() {
        Some(override_index) => ctx
            .dat
            .row("MonsterVarieties", override_index)?
            .ok_or_else(|| format!("invalid SpectreOverrides target row {override_index}"))?,
        None => base_variety,
    };
    let monster_type = variety
        .link("Type", "MonsterTypes")?
        .ok_or_else(|| format!("MonsterVarieties '{variety_id}' lacks Type"))?;
    Ok((variety, monster_type))
}

fn extract_life_scaling(game: Game, monster_type: Row<'_>) -> Result<Option<String>, String> {
    if game != Game::Poe1 {
        return Ok(None);
    }
    if monster_type.flag("AltLife2")? {
        Ok(Some("AltLife2".to_owned()))
    } else if monster_type.flag("AltLife1")? {
        Ok(Some("AltLife1".to_owned()))
    } else {
        Ok(None)
    }
}

fn build_minion(
    ctx: &MinionContext<'_>,
    templates: &mut ObjectTemplateReader<'_>,
    directive: &MinionDirective,
    is_spectre: bool,
) -> Result<MinionDef, String> {
    let (variety, monster_type) = resolve_variety(ctx, &directive.variety_id)?;
    let name = variety.str("Name")?;
    let monster_tags = variety
        .link_ids("Tags", "Tags")?
        .into_iter()
        .filter(|tag| KEPT_MONSTER_TAGS.contains(&tag.as_str()))
        .collect();

    let (fire_resist, cold_resist, lightning_resist, chaos_resist, companion) =
        extract_resistances_and_companion(ctx.game, variety, monster_type)?;
    let spectre_reservation = match ctx.game {
        Game::Poe1 => None,
        Game::Poe2 => {
            let exp = f64::from(variety.int("ExperienceMultiplier")?);
            Some(spirit_reservation(exp, is_spectre))
        }
    };
    let crit_chance = match ctx.game {
        Game::Poe1 => None,
        Game::Poe2 => Some(lua_round(variety.float("AttackCrit")? * 100.0, 2)),
    };
    let mods = variety.links("Mods", "Mods")?;
    let weapon_type = variety
        .link("MainHandItemClass", "ItemClasses")?
        .map(|class| class.str("Id"))
        .transpose()?
        .and_then(|id| map_weapon_class(ctx.game, &id).map(str::to_owned));
    let limit = if is_spectre {
        Some("ActiveSpectreLimit".to_owned())
    } else {
        directive.limit.clone()
    };
    let monster = build_monster_meta(ctx, variety, &name, limit.as_deref(), directive)?;
    let mut skill_list = variety.link_ids("GrantedEffects", "GrantedEffects")?;
    check_skill_ids(ctx, &directive.extra_skills)?;
    skill_list.extend(directive.extra_skills.iter().cloned());
    let mod_list = build_mod_list(ctx, templates, variety, &mods, &directive.extra_mods)?;
    let opt_pct = |raw: i32| (raw != 0).then(|| f64::from(raw) / 100.0);

    Ok(MinionDef {
        name,
        life: f64::from(variety.int("LifeMultiplier")?) / 100.0,
        energy_shield: opt_pct(monster_type.int("EnergyShield")?),
        armor: opt_pct(monster_type.int("Armour")?),
        evasion: opt_pct(monster_type.int("Evasion")?),
        fire_resist,
        cold_resist,
        lightning_resist,
        chaos_resist,
        damage: f64::from(variety.int("DamageMultiplier")?) / 100.0,
        damage_spread: f64::from(monster_type.int("DamageSpread")?) / 100.0,
        attack_time: f64::from(variety.int("AttackDuration")?) / 1000.0,
        attack_range: Some(f64::from(variety.int("MaximumAttackRange")?)),
        base_movement_speed: Some(f64::from(variety.int("MovementSpeed")?)),
        weapon_type,
        base_damage_ignores_attack_speed: monster_type.flag("BaseDamageIgnoresAttackSpeed")?,
        crit_chance,
        hostile: directive.hostile,
        limit,
        life_scaling: extract_life_scaling(ctx.game, monster_type)?,
        damage_fixup: extract_damage_fixup(&mods)?,
        monster_tags,
        specter_reservation: spectre_reservation,
        companion,
        monster,
        skill_list,
        mod_list,
    })
}

fn build_monster_meta(
    ctx: &MinionContext<'_>,
    variety: Row<'_>,
    name: &str,
    limit: Option<&str>,
    directive: &MinionDirective,
) -> Result<Option<MonsterDef>, String> {
    if limit != Some("ActiveSpectreLimit") {
        return Ok(None);
    }
    Ok(
        extract_monster_category(ctx.game, variety)?.map(|category| MonsterDef {
            category,
            spawn_locations: ctx.spawn_index.locations(ctx.game, name),
            recommended_specter: directive.recommended_spectre,
            recommended_beast: directive.recommended_beast,
            itemized_corpse: ctx.itemised_corpses.contains(&variety.index()),
        }),
    )
}

fn extract_resistances_and_companion(
    game: Game,
    variety: Row<'_>,
    monster_type: Row<'_>,
) -> Result<(f64, f64, f64, f64, Option<CompanionDef>), String> {
    match game {
        Game::Poe1 => {
            let res = monster_type
                .link("Resistances", "MonsterResistances")?
                .ok_or_else(|| "MonsterTypes lacks Resistances".to_owned())?;
            Ok((
                f64::from(res.int("FireMerciless")?),
                f64::from(res.int("ColdMerciless")?),
                f64::from(res.int("LightningMerciless")?),
                f64::from(res.int("ChaosMerciless")?),
                None,
            ))
        }
        Game::Poe2 => {
            let res_list = monster_type.links("Resistances", "MonsterResistances")?;
            let res = *res_list
                .first()
                .ok_or_else(|| "PoE 2 MonsterTypes has empty Resistances list".to_owned())?;
            let first = |col: &str| -> Result<f64, String> {
                res.ints(col)?
                    .first()
                    .copied()
                    .ok_or_else(|| format!("MonsterResistances.{col} is empty"))
            };
            let exp = f64::from(variety.int("ExperienceMultiplier")?);
            let reservation = ((exp / 100.0).sqrt() * 100.0).floor() * 3.0 / 10.0;
            let companion = CompanionDef {
                fire_resist: first("RareFire")?,
                cold_resist: first("RareCold")?,
                lightning_resist: first("RareLightning")?,
                chaos_resist: first("RareChaos")?,
                reservation,
            };
            Ok((
                first("NormalFire")?,
                first("NormalCold")?,
                first("NormalLightning")?,
                first("NormalChaos")?,
                Some(companion),
            ))
        }
    }
}

fn extract_damage_fixup(mods: &[Row<'_>]) -> Result<Option<f64>, String> {
    let mut fixup = None;
    for row in mods {
        match row.str("Id")?.as_str() {
            "MonsterSpeedAndDamageFixupSmall" => fixup = Some(0.11),
            "MonsterSpeedAndDamageFixupLarge" => fixup = Some(0.22),
            "MonsterSpeedAndDamageFixupComplete" => fixup = Some(0.33),
            _ => {}
        }
    }
    Ok(fixup)
}

fn map_weapon_class(game: Game, class_id: &str) -> Option<&'static str> {
    match (game, class_id) {
        (_, "Claw") => Some("Claw"),
        (_, "Dagger") => Some("Dagger"),
        (_, "Wand") => Some("Wand"),
        (Game::Poe1, "One Hand Sword" | "Thrusting One Hand Sword") => Some("One Handed Sword"),
        (Game::Poe2, "One Hand Sword" | "Thrusting One Hand Sword") => Some("One Hand Sword"),
        (Game::Poe1, "One Hand Axe") => Some("One Handed Axe"),
        (Game::Poe2, "One Hand Axe") => Some("One Hand Axe"),
        (Game::Poe1, "One Hand Mace" | "Sceptre") => Some("One Handed Mace"),
        (Game::Poe2, "One Hand Mace" | "Sceptre") => Some("One Hand Mace"),
        (_, "Bow") => Some("Bow"),
        (_, "Fishing Rod") => Some("Fishing Rod"),
        (_, "Staff") => Some("Staff"),
        (Game::Poe1, "Two Hand Sword") => Some("Two Handed Sword"),
        (Game::Poe2, "Two Hand Sword") => Some("Two Hand Sword"),
        (Game::Poe1, "Two Hand Axe") => Some("Two Handed Axe"),
        (Game::Poe2, "Two Hand Axe") => Some("Two Hand Axe"),
        (Game::Poe1, "Two Hand Mace") => Some("Two Handed Mace"),
        (Game::Poe2, "Two Hand Mace") => Some("Two Hand Mace"),
        (Game::Poe1, "Shield") => Some("Shield"),
        (_, "Unarmed") => Some("None"),
        (Game::Poe2, "Crossbow") => Some("Crossbow"),
        (Game::Poe2, "Warstaff") => Some("Quarterstaff"),
        (Game::Poe2, "TowerShield") => Some("Tower Shield"),
        (Game::Poe2, "CrestShield") => Some("Crest Shield"),
        (Game::Poe2, "Buckler") => Some("Buckler"),
        (Game::Poe2, "Targe") => Some("Targe"),
        (Game::Poe2, "Flail") => Some("Flail"),
        (Game::Poe2, "Spear") => Some("Spear"),
        (Game::Poe2, "Talisman") => Some("Talisman"),
        _ => None,
    }
}

fn extract_monster_category(
    game: Game,
    variety: Row<'_>,
) -> Result<Option<MonsterCategory>, String> {
    let Some(cat_row) = variety.link("MonsterCategory", "MonsterCategories")? else {
        return Ok(None);
    };
    let name = match game {
        Game::Poe1 => cat_row.str("Name")?,
        Game::Poe2 => cat_row.str("Type")?,
    };
    if name.is_empty() {
        return Ok(None);
    }
    let category = match name.as_str() {
        "Beast" => MonsterCategory::Beast,
        "Construct" => MonsterCategory::Construct,
        "Demon" => MonsterCategory::Demon,
        "Eldritch" => MonsterCategory::Eldritch,
        "Humanoid" => MonsterCategory::Humanoid,
        "Undead" => MonsterCategory::Undead,
        other => return Err(format!("unknown MonsterCategory '{other}'")),
    };
    Ok(Some(category))
}

fn build_mod_list(
    ctx: &MinionContext<'_>,
    templates: &mut ObjectTemplateReader<'_>,
    variety: Row<'_>,
    mods: &[Row<'_>],
    extra_mods: &[StatModTemplate],
) -> Result<Vec<StatModTemplate>, String> {
    let mut raw_stats: Vec<(String, f64)> = Vec::new();
    let special_mods = variety.links("SpecialMods", "Mods")?;
    for mod_row in mods.iter().chain(&special_mods) {
        for (stat_col, val_col) in [
            ("Stat1", "Stat1Value"),
            ("Stat2", "Stat2Value"),
            ("Stat3", "Stat3Value"),
            ("Stat4", "Stat4Value"),
            ("Stat5", "Stat5Value"),
            ("Stat6", "Stat6Value"),
        ] {
            if let Some(stat) = mod_row.link(stat_col, "Stats")? {
                let (min_val, _) = mod_row.interval(val_col)?;
                raw_stats.push((stat.str("Id")?, f64::from(min_val)));
            }
        }
    }

    let template_path = variety.str("ObjectType")?;
    let read_template = match ctx.game {
        Game::Poe1 => !template_path.is_empty() && template_path != "Metadata/Monsters/Monster",
        Game::Poe2 => !template_path.is_empty(),
    };
    if read_template {
        templates.collect_stats(&template_path, &mut raw_stats);
    }

    let mut out = Vec::new();
    for (stat_id, stat_val) in raw_stats {
        let Some(mapping) = ctx.skill_stat_map.get(&stat_id) else {
            continue;
        };
        let Some(first) = mapping.mods.first() else {
            continue;
        };
        let scaled = mapping
            .value
            .unwrap_or_else(|| stat_val * mapping.mult.unwrap_or(1.0) / mapping.div.unwrap_or(1.0));
        let value = match &first.value {
            // A `skill()` mod of the stat map takes the stat value, as in a live calculation.
            // Upstream `minions.lua` writes it with no value.
            Value::Object(entry) if entry.contains_key("key") && !entry.contains_key("value") => {
                let mut entry = entry.clone();
                entry.insert("value".to_owned(), json_number(scaled)?);
                Value::Object(entry)
            }
            Value::Object(_) | Value::Array(_) => first.value.clone(),
            _ => json_number(scaled)?,
        };
        out.push(StatModTemplate {
            name: first.name.clone(),
            mod_type: first.mod_type.clone(),
            value,
            flags: first.flags,
            keyword_flags: first.keyword_flags,
            tags: first.tags.clone(),
        });
    }
    out.extend(extra_mods.iter().cloned());
    Ok(out)
}

/// Upstream `Modules/Common.lua` `round(val, dec)`: `math.floor(val * 10^dec + 0.5) / 10^dec`.
pub(super) fn lua_round(val: f64, dec: i32) -> f64 {
    let factor = 10_f64.powi(dec);
    (val * factor + 0.5).floor() / factor
}

/// Encodes a finite `f64` as a JSON integer when exact, else float, matching Lua's `%.17g`
/// output so JSON comparisons match upstream integers cleanly.
pub(super) fn json_number(value: f64) -> Result<Value, String> {
    if !value.is_finite() {
        return Err(format!("non-finite stat value {value}"));
    }
    if value.fract() == 0.0
        && (-9_007_199_254_740_992.0..=9_007_199_254_740_992.0).contains(&value)
        && let Ok(int) = format!("{value:.0}").parse::<i64>()
    {
        return Ok(Value::Number(Number::from(int)));
    }
    Number::from_f64(value)
        .map(Value::Number)
        .ok_or_else(|| format!("cannot encode {value} as JSON number"))
}
