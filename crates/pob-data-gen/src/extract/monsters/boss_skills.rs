//! Extracts `PoE` 1 `boss_skills` from local game files and `data-src/poe1/boss_skills.json`,
//! porting upstream `Export/Scripts/bossData.lua` and `tools/data-gen/export_boss_skills.lua`.

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;

use super::boss_damage::compute_damage;
use super::minions::json_number;
use super::source::{BossDirective, BossSkillDirective, BossSkillsSource};
use crate::assets::game_files::OpenInstall;
use crate::constants::StatModTemplate;
use crate::extract::skills::dat::{Dat, Row};
use crate::game_data::{BossSkillDamage, BossSkillDef, BossSkillVersion};

const POE1_BOSS_TABLES: [&str; 12] = [
    "Mods",
    "DefaultMonsterStats",
    "MonsterMapDifficulty",
    "MonsterVarieties",
    "MonsterTypes",
    "GrantedEffects",
    "GrantedEffectStatSets",
    "GrantedEffectStatSetsPerLevel",
    "ActiveSkills",
    "ActiveSkillType",
    "VirtualStatContextFlags",
    "Stats",
];

type PenetrationPair = (BTreeMap<String, f64>, BTreeMap<String, f64>);

/// Extracts all `PoE` 1 boss skills from an open `PoE` 1 install.
pub(super) fn extract_poe1_boss_skills_from_install(
    install: &OpenInstall,
    source: &BossSkillsSource,
) -> Result<BTreeMap<String, BossSkillDef>, String> {
    let dat = Dat::load(install, &POE1_BOSS_TABLES)?;
    extract_poe1_boss_skills_from_dat(&dat, source)
}

pub(super) fn extract_poe1_boss_skills_from_dat(
    dat: &Dat,
    source: &BossSkillsSource,
) -> Result<BTreeMap<String, BossSkillDef>, String> {
    let u5 = mod_stat1_min(dat, "MonsterUnique5")?;
    let u8 = mod_stat1_min(dat, "MonsterUnique8")?;
    let unique_mult = 1.0 + u5 / 100.0;
    let unique_attack_mult = unique_mult * (1.0 - u8 / 100.0);

    let monster_base_damage: Vec<f64> = dat
        .rows("DefaultMonsterStats")?
        .into_iter()
        .map(|row| row.float("Damage"))
        .collect::<Result<_, _>>()?;

    let mut map_difficulty = HashMap::new();
    for row in dat.rows("MonsterMapDifficulty")? {
        map_difficulty.insert(
            row.int("AreaLevel")?,
            1.0 + f64::from(row.int("DamagePercentIncrease")?) / 100.0,
        );
    }

    let env = BossEnv {
        dat,
        unique_mult,
        unique_attack_mult,
        monster_base_damage,
        map_difficulty,
    };

    let mut out = BTreeMap::new();
    for boss in &source.bosses {
        let boss_ctx = resolve_boss(&env, boss).map_err(|err| source.boss_error(boss, &err))?;
        for skill in &boss.skills {
            let def = extract_skill(&env, &boss_ctx, skill)
                .and_then(|def| def.validate().map(|()| def))
                .map_err(|err| source.skill_error(boss, &skill.name, &err))?;
            out.insert(skill.name.clone(), def);
        }
    }
    Ok(out)
}

pub(super) struct BossEnv<'a> {
    pub(super) dat: &'a Dat,
    pub(super) unique_mult: f64,
    pub(super) unique_attack_mult: f64,
    monster_base_damage: Vec<f64>,
    map_difficulty: HashMap<i32, f64>,
}

impl BossEnv<'_> {
    /// 1-based lookup into `DefaultMonsterStats.Damage`, falling back to `1.0` out of range as
    /// upstream `monsterBaseDamage[level] or 1`.
    pub(super) fn base_damage(&self, level_1based: i32) -> f64 {
        usize::try_from(level_1based)
            .ok()
            .and_then(|lvl| lvl.checked_sub(1))
            .and_then(|idx| self.monster_base_damage.get(idx))
            .copied()
            .unwrap_or(1.0)
    }

    pub(super) fn map_diff(&self, area_level: i32) -> f64 {
        self.map_difficulty.get(&area_level).copied().unwrap_or(1.0)
    }
}

pub(super) struct BossCtx {
    pub(super) damage_range: f64,
    pub(super) damage_mult: f64,
    pub(super) earlier_uber: bool,
    pub(super) map_boss: bool,
    pub(super) is_unique: bool,
}

pub(super) struct SkillRows<'a> {
    pub(super) granted: Row<'a>,
    pub(super) granted_uber: Option<Row<'a>>,
    pub(super) stat_set: Row<'a>,
    pub(super) levels: Vec<Row<'a>>,
    pub(super) levels2: Option<Vec<Row<'a>>>,
}

fn mod_stat1_min(dat: &Dat, id: &str) -> Result<f64, String> {
    let row = dat
        .row_by_str("Mods", "Id", id)?
        .ok_or_else(|| format!("missing Mods row '{id}'"))?;
    let (min_val, _) = row.interval("Stat1Value")?;
    Ok(f64::from(min_val))
}

fn resolve_boss(env: &BossEnv<'_>, boss: &BossDirective) -> Result<BossCtx, String> {
    let variety = env
        .dat
        .row_by_str("MonsterVarieties", "Id", &boss.monster_id)?
        .ok_or_else(|| format!("missing MonsterVarieties row '{}'", boss.monster_id))?;
    let monster_type = variety
        .link("Type", "MonsterTypes")?
        .ok_or_else(|| format!("MonsterVarieties '{}' lacks Type", boss.monster_id))?;
    let is_unique = variety
        .links("Mods", "Mods")?
        .into_iter()
        .try_fold(false, |found, row| {
            Ok::<bool, String>(found || row.str("Id")? == "MonsterMapBoss")
        })?;
    Ok(BossCtx {
        damage_range: f64::from(monster_type.int("DamageSpread")?),
        damage_mult: f64::from(variety.int("DamageMultiplier")?),
        earlier_uber: boss.earlier_uber,
        map_boss: boss.map_boss,
        is_unique,
    })
}

fn load_skill_rows<'a>(
    env: &'a BossEnv<'a>,
    skill: &BossSkillDirective,
) -> Result<SkillRows<'a>, String> {
    let granted = env
        .dat
        .row_by_str("GrantedEffects", "Id", &skill.granted_id)?
        .ok_or_else(|| format!("missing GrantedEffects row '{}'", skill.granted_id))?;
    let stat_set = env
        .dat
        .row_by_str("GrantedEffectStatSets", "Id", &skill.granted_id)?
        .ok_or_else(|| format!("missing GrantedEffectStatSets row '{}'", skill.granted_id))?;
    let levels = env
        .dat
        .row_list("GrantedEffectStatSetsPerLevel", "GrantedEffect", granted)?;

    let levels2 = match &skill.granted_id2 {
        Some(id2) => {
            let g2 = env
                .dat
                .row_by_str("GrantedEffects", "Id", id2)?
                .ok_or_else(|| format!("missing GrantedEffects row '{id2}'"))?;
            Some(
                env.dat
                    .row_list("GrantedEffectStatSetsPerLevel", "GrantedEffect", g2)?,
            )
        }
        None => None,
    };

    let granted_uber = match &skill.granted_id_uber {
        Some(id_uber) => Some(
            env.dat
                .row_by_str("GrantedEffects", "Id", id_uber)?
                .ok_or_else(|| format!("missing GrantedEffects row '{id_uber}'"))?,
        ),
        None => None,
    };

    Ok(SkillRows {
        granted,
        granted_uber,
        stat_set,
        levels,
        levels2,
    })
}

fn extract_skill(
    env: &BossEnv<'_>,
    boss: &BossCtx,
    skill: &BossSkillDirective,
) -> Result<BossSkillDef, String> {
    let rows = load_skill_rows(env, skill)?;
    let damage_type = compute_damage_type(&rows)?;
    let (base_damage, uber_damage_mult) = compute_damage(env, boss, skill, &rows, &damage_type)?;
    let (base_pen, uber_pen) = compute_penetration(&rows)?;
    let (speed, uber_speed) = compute_speed(skill, &rows)?;
    let crit_chance = compute_crit_chance(&rows)?;
    let (base_mods, mut uber_mods) = compute_additional_mods(&rows)?;
    uber_mods.extend(skill.uber_enemy_mods.iter().cloned());

    let scale = uber_damage_mult.unwrap_or(1.0);
    let uber_damage = base_damage
        .iter()
        .map(|(kind, dmg)| {
            (
                kind.clone(),
                BossSkillDamage {
                    lowest: dmg.lowest * scale,
                    per_roll_percent: dmg.per_roll_percent * scale,
                },
            )
        })
        .collect();

    Ok(BossSkillDef {
        pinnacle_is_uber: boss.earlier_uber,
        base: BossSkillVersion {
            damage_type: damage_type.clone(),
            speed,
            crit_chance,
            damage: base_damage,
            penetration: base_pen,
            enemy_mods: base_mods,
        },
        uber: BossSkillVersion {
            damage_type,
            speed: uber_speed.unwrap_or(speed),
            crit_chance,
            damage: uber_damage,
            penetration: uber_pen,
            enemy_mods: uber_mods,
        },
    })
}

fn apply_damage_tag(current: &'static str, tag: &str) -> &'static str {
    match tag {
        "Attack" | "AttackHit" => {
            if current == "Projectile" {
                "Projectile"
            } else {
                "Melee"
            }
        }
        "Spell" | "SpellHit" => {
            if current == "Projectile" {
                "SpellProjectile"
            } else {
                "Spell"
            }
        }
        "Projectile" => {
            if current == "Spell" {
                "SpellProjectile"
            } else {
                "Projectile"
            }
        }
        _ => current,
    }
}

fn compute_damage_type(rows: &SkillRows<'_>) -> Result<String, String> {
    let mut damage_type = if rows
        .stat_set
        .link_ids("ImplicitStats", "Stats")?
        .iter()
        .any(|id| id == "base_is_projectile")
    {
        "Projectile"
    } else {
        "Untyped"
    };
    let Some(active) = rows.granted.link("ActiveSkill", "ActiveSkills")? else {
        return Ok(damage_type.to_owned());
    };
    for skill_type in active.link_ids("SkillTypes", "ActiveSkillType")? {
        damage_type = apply_damage_tag(damage_type, &skill_type);
    }
    let context_flags = active.link_ids("StatContextFlags", "VirtualStatContextFlags")?;
    let mut is_hit = false;
    for flag in &context_flags {
        if matches!(flag.as_str(), "AttackHit" | "SpellHit") {
            is_hit = true;
        }
        damage_type = apply_damage_tag(damage_type, flag);
    }
    if !is_hit && context_flags.iter().any(|flag| flag == "DamageOverTime") {
        return Ok("DamageOverTime".to_owned());
    }
    Ok(damage_type.to_owned())
}

fn penetration_key(stat: &str) -> Option<&'static str> {
    match stat {
        "base_reduce_enemy_lightning_resistance_%" => Some("LightningPen"),
        "base_reduce_enemy_cold_resistance_%" => Some("ColdPen"),
        "base_reduce_enemy_fire_resistance_%" => Some("FirePen"),
        _ => None,
    }
}

fn collect_level_penetration(
    level_list: &[Row<'_>],
    base_raw: &mut BTreeMap<&'static str, f64>,
    uber_raw: &mut BTreeMap<&'static str, f64>,
) -> Result<(), String> {
    for (idx, level_row) in level_list.iter().enumerate() {
        let target = if idx == 0 {
            &mut *base_raw
        } else {
            &mut *uber_raw
        };
        let stats = level_row.link_ids("AdditionalStats", "Stats")?;
        let values = level_row.ints("AdditionalStatsValues")?;
        for (stat, value) in stats.iter().zip(values) {
            if let Some(key) = penetration_key(stat) {
                target.insert(key, value);
            }
        }
    }
    Ok(())
}

fn compute_penetration(rows: &SkillRows<'_>) -> Result<PenetrationPair, String> {
    let mut base_raw = BTreeMap::new();
    let mut uber_raw = BTreeMap::new();
    collect_level_penetration(&rows.levels, &mut base_raw, &mut uber_raw)?;
    if let Some(levels2) = &rows.levels2 {
        collect_level_penetration(levels2, &mut base_raw, &mut uber_raw)?;
    }
    let mut base = BTreeMap::new();
    let mut uber = BTreeMap::new();
    for key in ["LightningPen", "ColdPen", "FirePen"] {
        let b = base_raw.get(key).copied().unwrap_or(0.0);
        let u = uber_raw.get(key).copied().unwrap_or(0.0);
        if b != 0.0 {
            base.insert(key.to_owned(), b);
        }
        if u != 0.0 {
            uber.insert(key.to_owned(), u);
        } else if b != 0.0 {
            uber.insert(key.to_owned(), b);
        }
    }
    Ok((base, uber))
}

fn level_speed_mult(level_row: Row<'_>) -> Result<f64, String> {
    let stats = level_row.link_ids("AdditionalStats", "Stats")?;
    let values = level_row.ints("AdditionalStatsValues")?;
    for (stat, value) in stats.iter().zip(values) {
        if matches!(
            stat.as_str(),
            "active_skill_attack_speed_+%_final" | "active_skill_cast_speed_+%_final"
        ) {
            return Ok(100.0 + value);
        }
    }
    Ok(0.0)
}

fn compute_speed(
    skill: &BossSkillDirective,
    rows: &SkillRows<'_>,
) -> Result<(f64, Option<f64>), String> {
    let mut speed = f64::from(rows.granted.int("CastTime")?);
    let mut uber_speed = rows
        .granted_uber
        .map(|row| row.int("CastTime").map(f64::from))
        .transpose()?;

    let mut speed_mult = [0.0_f64, 0.0_f64];
    for (idx, &level_row) in rows.levels.iter().take(2).enumerate() {
        speed_mult[idx] = level_speed_mult(level_row)?;
    }

    let factor = skill.speed_mult.map_or(1.0, |m| f64::from(m) / 10000.0)
        * skill.stages.map_or(1.0, f64::from);
    speed *= factor;
    if let Some(u) = &mut uber_speed {
        *u *= factor;
    }

    if speed_mult[0] != 0.0 {
        if (speed_mult[0] - speed_mult[1]).abs() > f64::EPSILON {
            return Ok((
                (speed / speed_mult[0] * 100.0).ceil(),
                Some((speed / speed_mult[1] * 100.0).ceil()),
            ));
        }
        speed = speed / speed_mult[0] * 100.0;
        if let Some(u) = &mut uber_speed {
            *u = *u / speed_mult[0] * 100.0;
        }
    }
    Ok((speed.ceil(), uber_speed.map(f64::ceil)))
}

fn compute_crit_chance(rows: &SkillRows<'_>) -> Result<Option<f64>, String> {
    let first = rows
        .levels
        .first()
        .ok_or_else(|| "boss skill has no GrantedEffectStatSetsPerLevel row".to_owned())?;
    let crit = (f64::from(first.int("AttackCritChance")?) / 100.0).ceil();
    Ok(((crit - 5.0).abs() > f64::EPSILON).then_some(crit))
}

enum EnemyStatVal {
    Flag,
    Number(f64),
}

fn insert_unblockable_flags(target: &mut BTreeMap<&'static str, EnemyStatVal>) {
    target.insert("CannotBeBlocked", EnemyStatVal::Flag);
    target.insert("CannotBeDodged", EnemyStatVal::Flag);
    target.insert("CannotBeSuppressed", EnemyStatVal::Flag);
}

fn collect_level_additional_stats(
    level_row: Row<'_>,
    target: &mut BTreeMap<&'static str, EnemyStatVal>,
) -> Result<(), String> {
    let stats = level_row.link_ids("AdditionalStats", "Stats")?;
    let values = level_row.ints("AdditionalStatsValues")?;
    for (stat, value) in stats.iter().zip(values) {
        match stat.as_str() {
            "global_reduce_enemy_block_%" => {
                target.insert("reduceEnemyBlock", EnemyStatVal::Number(value));
            }
            "reduce_enemy_dodge_%" => {
                target.insert("reduceEnemyDodge", EnemyStatVal::Number(value));
            }
            _ => {}
        }
    }
    for stat in level_row.link_ids("AdditionalBooleanStats", "Stats")? {
        match stat.as_str() {
            "global_always_hit" => {
                target.insert("CannotBeEvaded", EnemyStatVal::Flag);
            }
            "cannot_be_blocked_or_dodged_or_suppressed" => insert_unblockable_flags(target),
            _ => {}
        }
    }
    Ok(())
}

fn convert_stat_name(stat: &str) -> Option<&'static str> {
    match stat {
        "skill_physical_damage_%_to_convert_to_lightning" => {
            Some("PhysicalDamageSkillConvertToLightning")
        }
        "skill_physical_damage_%_to_convert_to_cold" => Some("PhysicalDamageSkillConvertToCold"),
        "skill_physical_damage_%_to_convert_to_fire" => Some("PhysicalDamageSkillConvertToFire"),
        "skill_physical_damage_%_to_convert_to_chaos" => Some("PhysicalDamageSkillConvertToChaos"),
        _ => None,
    }
}

fn compute_additional_mods(
    rows: &SkillRows<'_>,
) -> Result<(Vec<StatModTemplate>, Vec<StatModTemplate>), String> {
    let mut base = BTreeMap::new();
    let mut uber = BTreeMap::new();
    for (idx, &level_row) in rows.levels.iter().take(2).enumerate() {
        let target = if idx == 0 { &mut base } else { &mut uber };
        collect_level_additional_stats(level_row, target)?;
    }
    if rows
        .stat_set
        .link_ids("ImplicitStats", "Stats")?
        .iter()
        .any(|id| id == "cannot_be_blocked_or_dodged_or_suppressed")
    {
        insert_unblockable_flags(&mut base);
        insert_unblockable_flags(&mut uber);
    }
    let const_stats = rows.stat_set.link_ids("ConstantStats", "Stats")?;
    let const_vals = rows.stat_set.ints("ConstantStatsValues")?;
    for (stat, value) in const_stats.iter().zip(const_vals) {
        if let Some(name) = convert_stat_name(stat) {
            base.insert(name, EnemyStatVal::Number(value));
            uber.insert(name, EnemyStatVal::Number(value));
        }
    }
    Ok((to_mod_templates(base)?, to_mod_templates(uber)?))
}

fn to_mod_templates(
    stats: BTreeMap<&'static str, EnemyStatVal>,
) -> Result<Vec<StatModTemplate>, String> {
    stats
        .into_iter()
        .map(|(name, value)| match value {
            EnemyStatVal::Flag => Ok(StatModTemplate {
                name: name.to_owned(),
                mod_type: "FLAG".to_owned(),
                value: Value::Bool(true),
                flags: 0,
                keyword_flags: 0,
                tags: Vec::new(),
            }),
            EnemyStatVal::Number(num) => Ok(StatModTemplate {
                name: name.to_owned(),
                mod_type: "BASE".to_owned(),
                value: json_number(num)?,
                flags: 0,
                keyword_flags: 0,
                tags: Vec::new(),
            }),
        })
        .collect()
}
