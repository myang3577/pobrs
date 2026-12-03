//! Core offence of the main skill (`CalcOffence.lua` upstream): speed, critical strikes, hit
//! chance, and average damage. Support gems, conversion, ailments, and enemy mitigation are not
//! ported yet.

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_core::mod_db::{EvalConfig, KeywordFlags, ModFlags, ModStore, ModType, ModValue};
use pob_data_gen::game_data::{GameDataBundle, SkillDef, StatSetDef};

use super::output::CalcOutput;
use super::setup::Env;

/// Enemy evasion by enemy level (`data.monsterEvasionTable`).
const MONSTER_EVASION: [f64; 100] = [
    24.0, 30.0, 36.0, 43.0, 49.0, 56.0, 63.0, 70.0, 77.0, 84.0, 91.0, 98.0, 105.0, 113.0, 120.0,
    128.0, 136.0, 144.0, 152.0, 160.0, 168.0, 176.0, 185.0, 193.0, 202.0, 211.0, 220.0, 229.0,
    238.0, 247.0, 257.0, 266.0, 276.0, 286.0, 296.0, 306.0, 316.0, 326.0, 337.0, 347.0, 358.0,
    369.0, 380.0, 391.0, 403.0, 414.0, 426.0, 438.0, 449.0, 462.0, 474.0, 486.0, 499.0, 511.0,
    524.0, 537.0, 551.0, 564.0, 578.0, 591.0, 605.0, 619.0, 634.0, 648.0, 663.0, 677.0, 692.0,
    708.0, 723.0, 738.0, 754.0, 770.0, 786.0, 803.0, 819.0, 836.0, 853.0, 870.0, 887.0, 905.0,
    923.0, 941.0, 959.0, 977.0, 996.0, 1015.0, 1034.0, 1053.0, 1073.0, 1093.0, 1113.0, 1133.0,
    1154.0, 1174.0, 1195.0, 1217.0, 1238.0, 1260.0, 1282.0, 1304.0,
];
/// Highest enemy level (`data.misc.MaxEnemyLevel`).
const MAX_ENEMY_LEVEL: u32 = 85;
/// Highest critical hit chance in percent.
const CRIT_CHANCE_CAP: f64 = 100.0;
/// Attack rate of an unarmed character.
const UNARMED_ATTACK_RATE: f64 = 1.2;
/// Damage types with the keyword flag of each type.
const DAMAGE_TYPES: [(&str, KeywordFlags); 5] = [
    ("Physical", KeywordFlags::PHYSICAL),
    ("Lightning", KeywordFlags::LIGHTNING),
    ("Cold", KeywordFlags::COLD),
    ("Fire", KeywordFlags::FIRE),
    ("Chaos", KeywordFlags::CHAOS),
];

/// The skill that the build marks as main skill.
struct MainSkill<'a> {
    skill: &'a SkillDef,
    gem: &'a GemSpec,
}

/// Finds the main skill: the main active gem of the main socket group of the active skill set.
fn find_main_skill<'a>(doc: &'a BuildDocument, data: &'a GameDataBundle) -> Option<MainSkill<'a>> {
    let set = doc
        .skill_sets
        .iter()
        .find(|set| set.id == doc.active_skill_set)
        .or_else(|| doc.skill_sets.first())?;
    let group: &SkillGroup = set.groups.get(
        usize::try_from(doc.meta.main_socket_group)
            .ok()?
            .checked_sub(1)?,
    )?;
    let index = usize::try_from(group.main_active_skill)
        .ok()?
        .checked_sub(1)?;
    group
        .gems
        .iter()
        .filter(|gem| gem.enabled)
        .filter_map(|gem| {
            let by_id = gem.skill_id.as_deref().and_then(|id| data.skill_by_id(id));
            let skill = by_id.or_else(|| {
                let gem_def = data.gem_by_name(&gem.name_spec)?;
                data.skill_for_gem(gem_def)
            })?;
            (!skill.is_support).then_some(MainSkill { skill, gem })
        })
        .nth(index)
}

/// Query context of a skill: mod flags and keyword flags from its skill types.
fn skill_cfg(skill: &SkillDef) -> EvalConfig {
    let has = |name: &str| skill.skill_types.iter().any(|t| t == name);
    let mut flags = ModFlags::HIT;
    let mut keywords = KeywordFlags::NONE;
    if has("Attack") {
        flags |= ModFlags::ATTACK;
        keywords |= KeywordFlags::ATTACK;
    }
    if has("Spell") {
        flags |= ModFlags::SPELL | ModFlags::CAST;
        keywords |= KeywordFlags::SPELL;
    }
    if has("Melee") {
        flags |= ModFlags::MELEE;
    }
    if has("Projectile") {
        flags |= ModFlags::PROJECTILE;
    }
    if has("Area") {
        flags |= ModFlags::AREA;
    }
    EvalConfig {
        flags,
        keyword_flags: keywords,
        skill_name: Some(skill.name.clone()),
        skill_id: Some(skill.id.clone()),
        ..EvalConfig::default()
    }
}

/// Rounds to `places` decimals, half away from zero.
fn round_to(value: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    (value * scale).round() / scale
}

/// Calculates the offence stats of the main skill and adds them to `out`.
pub(super) fn calculate(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    out: &mut CalcOutput,
) {
    let Some(main) = find_main_skill(doc, data) else {
        return;
    };
    let cfg = skill_cfg(main.skill);
    let is_attack = cfg.flags.contains(ModFlags::ATTACK);
    let level = main.gem.level.unwrap_or(1);
    let level_def = main.skill.levels.iter().find(|l| l.level == level);
    let speed = speed(
        env,
        main.skill,
        &cfg,
        level_def.and_then(|l| l.attack_speed_multiplier),
    );
    let hit_chance = if is_attack {
        attack_hit_chance(env, &cfg)
    } else {
        100.0
    };
    out.set("HitChance", hit_chance);
    out.set("AccuracyHitChance", hit_chance);
    out.set("Speed", speed);
    out.set("Time", if speed > 0.0 { 1.0 / speed } else { 0.0 });
    if !is_attack {
        out.set("CastRate", speed);
    }
    let base_crit = if is_attack {
        env.gear.weapon.as_ref().map_or(0.0, |w| w.crit_chance)
    } else {
        level_def.and_then(|l| l.crit_chance).unwrap_or(0.0)
    };
    let crit_chance = crit_chance(env, &cfg, base_crit) * hit_chance / 100.0;
    let crit_multiplier = crit_multiplier(env, &cfg);
    out.set("CritChance", crit_chance);
    out.set("CritMultiplier", crit_multiplier);
    let effect = 1.0 + crit_chance / 100.0 * (crit_multiplier - 1.0);
    out.set("CritEffect", effect);
    let average_hit = average_hit(env, &main, level, &cfg, effect);
    out.set("AverageHit", average_hit);
    out.set("AverageDamage", average_hit * hit_chance / 100.0);
    out.set("TotalDPS", average_hit * hit_chance / 100.0 * speed);
}

/// Attack or cast speed in uses per second.
fn speed(env: &Env, skill: &SkillDef, cfg: &EvalConfig, attack_multiplier: Option<f64>) -> f64 {
    let inc = env.db.sum(ModType::Inc, &["Speed"], cfg);
    let more = env.db.more(&["Speed"], cfg);
    let factor = round_to((1.0 + inc / 100.0) * more, 2);
    let base_rate = if cfg.flags.contains(ModFlags::ATTACK) {
        let weapon_rate = env
            .gear
            .weapon
            .as_ref()
            .map_or(UNARMED_ATTACK_RATE, |w| w.attack_rate);
        weapon_rate * (1.0 + attack_multiplier.unwrap_or(0.0) / 100.0)
    } else {
        match skill.cast_time {
            Some(time) if time > 0.0 => 1.0 / time,
            _ => return 0.0,
        }
    };
    base_rate * factor
}

fn crit_chance(env: &Env, cfg: &EvalConfig, base_crit: f64) -> f64 {
    if let Some(ModValue::Number(n)) = env.db.override_val(&["CritChance"], cfg) {
        return n.min(CRIT_CHANCE_CAP);
    }
    let base = env.db.sum(ModType::Base, &["CritChance"], cfg);
    let inc = env.db.sum(ModType::Inc, &["CritChance"], cfg);
    let more = env.db.more(&["CritChance"], cfg);
    let value = round_to((base_crit + base) * (1.0 + inc / 100.0) * more, 2);
    let capped = value.min(CRIT_CHANCE_CAP);
    if base_crit + base > 0.0 {
        capped.max(0.0)
    } else {
        capped
    }
}

fn crit_multiplier(env: &Env, cfg: &EvalConfig) -> f64 {
    if env.db.flag(&["NoCritMultiplier"], cfg) {
        return 1.0;
    }
    let base = env.db.sum(ModType::Base, &["CritMultiplier"], cfg) / 100.0;
    let inc = 1.0 + env.db.sum(ModType::Inc, &["CritMultiplier"], cfg) / 100.0;
    let more = env.db.more(&["CritMultiplier"], cfg);
    let extra = match env.db.override_val(&["CritMultiplier"], cfg) {
        Some(ModValue::Number(n)) => n / 100.0,
        _ => base * inc * more,
    };
    1.0 + extra
}

/// Hit chance of attacks against an enemy of the character level (`calcs.hitChance`).
fn attack_hit_chance(env: &Env, cfg: &EvalConfig) -> f64 {
    let local = env.gear.weapon.as_ref().map_or(0.0, |w| w.accuracy);
    let accuracy = (env.db.combine(&["Accuracy"], cfg) + local).round();
    let enemy_level = env
        .config
        .number("enemyLevel")
        .unwrap_or_else(|| f64::from(env.level.min(MAX_ENEMY_LEVEL)))
        .clamp(1.0, 100.0)
        .round();
    let evasion = (1u32..)
        .zip(MONSTER_EVASION)
        .find(|(level, _)| (f64::from(*level) - enemy_level).abs() < 0.5)
        .map_or(0.0, |(_, evasion)| evasion);
    if accuracy < 0.0 {
        return 5.0;
    }
    let raw = accuracy * 1.25 / (accuracy + evasion * 0.3) * 100.0;
    raw.round().clamp(5.0, 100.0)
}

/// Average damage of one hit, including the critical hit effect.
fn average_hit(env: &Env, main: &MainSkill<'_>, level: u32, cfg: &EvalConfig, effect: f64) -> f64 {
    let stat_set = main.skill.stat_sets.first();
    let attack = cfg.flags.contains(ModFlags::ATTACK);
    let multiplier = main
        .skill
        .levels
        .iter()
        .find(|l| l.level == level)
        .and_then(|l| l.base_multiplier)
        .unwrap_or(1.0);
    let effectiveness = stat_set.map_or(1.0, |set| effectiveness(set, level));
    let mut total = 0.0;
    for (index, (kind, keyword)) in DAMAGE_TYPES.iter().enumerate() {
        let (base_low, base_high) = if attack {
            let weapon = env
                .gear
                .weapon
                .as_ref()
                .and_then(|w| w.damage.get(index).copied());
            let (low, high) = weapon.unwrap_or((0.0, 0.0));
            (low * multiplier, high * multiplier)
        } else {
            stat_set.map_or((0.0, 0.0), |set| spell_base(set, level, kind))
        };
        let mut type_cfg = cfg.clone();
        type_cfg.keyword_flags |= *keyword;
        let add_min = env
            .db
            .sum(ModType::Base, &[&format!("{kind}Min")], &type_cfg);
        let add_max = env
            .db
            .sum(ModType::Base, &[&format!("{kind}Max")], &type_cfg);
        let scale = if attack { 1.0 } else { effectiveness };
        let average = (base_low + base_high + (add_min + add_max) * scale) / 2.0;
        let names = [
            "Damage".to_owned(),
            format!("{kind}Damage"),
            if matches!(*kind, "Fire" | "Cold" | "Lightning") {
                "ElementalDamage".to_owned()
            } else {
                "Damage".to_owned()
            },
        ];
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let inc = env.db.sum(ModType::Inc, &names, &type_cfg);
        let more = env.db.more(&names, &type_cfg);
        total += average * (1.0 + inc / 100.0) * more;
    }
    total * effect
}

/// Base damage of a spell at `level` from the `spell_minimum_base_<type>_damage` stats.
fn spell_base(set: &StatSetDef, level: u32, kind: &str) -> (f64, f64) {
    let lower = kind.to_lowercase();
    let Some(values) = set.levels.iter().find(|l| l.level == level) else {
        return (0.0, 0.0);
    };
    let read = |key: String| {
        set.stat_keys
            .iter()
            .position(|k| *k == key)
            .and_then(|i| values.values.get(i).copied())
            .unwrap_or(0.0)
    };
    (
        read(format!("spell_minimum_base_{lower}_damage")),
        read(format!("spell_maximum_base_{lower}_damage")),
    )
}

/// Damage effectiveness of a stat set at `level`.
fn effectiveness(set: &StatSetDef, level: u32) -> f64 {
    let base = set.base_effectiveness.unwrap_or(1.0);
    let incremental = set.incremental_effectiveness.unwrap_or(0.0);
    base * (1.0 + incremental).powi(i32::try_from(level.saturating_sub(1)).unwrap_or(0))
}
