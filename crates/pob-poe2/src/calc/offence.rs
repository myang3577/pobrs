//! Core offence of the main skill (`CalcOffence.lua` upstream): speed, critical strikes, hit
//! chance, and average damage with supports, conversion, and enemy mitigation. Ailments and
//! damage over time are not ported yet.

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, KeywordFlags, ModDB, ModFlags, ModStore, ModType, ModValue};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use super::damage::{self, Damage, Enemy, TYPES};
use super::items::Weapon;
use super::output::CalcOutput;
use super::setup::Env;
use super::skill::{self, MainSkill, SkillSetup};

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
/// Attack rate of an unarmed character (`data.unarmedWeaponData`).
const UNARMED_ATTACK_RATE: f64 = 1.65;
/// Critical hit chance of an unarmed character in percent, when the constants lack it.
const UNARMED_CRIT_CHANCE: f64 = 5.0;
/// Highest unarmed physical damage by class id. Other classes have 5.
const UNARMED_MAX_DAMAGE: [(u32, f64); 4] = [(0, 6.0), (6, 8.0), (9, 6.0), (11, 6.0)];
/// Lowest unarmed physical damage.
const UNARMED_MIN_DAMAGE: f64 = 2.0;
/// Highest server tick rate in actions per second (`data.misc.ServerTickRate`).
const SERVER_TICK_RATE: f64 = 30.303_030_303_030_3;
/// Number of damage types of a weapon.
const WEAPON_DAMAGE_COUNT: usize = 5;
/// Index of each damage type of [`TYPES`] in the damage list of a weapon.
const WEAPON_INDEX: [usize; 5] = [0, 3, 2, 1, 4];
/// Armour of a pinnacle boss in percent of the monster armour at its level.
const PINNACLE_ARMOUR: f64 = 150.0;
/// Elemental resistance of a pinnacle boss in percent.
const PINNACLE_RESIST: f64 = 50.0;
/// Lowest level of a pinnacle boss.
const PINNACLE_LEVEL: f64 = 82.0;
/// Highest physical damage reduction of an enemy in percent.
const ENEMY_PHYSICAL_CAP: f64 = 75.0;

/// Skill types that are keywords of a skill, with the keyword flag.
const SKILL_KEYWORDS: [(&str, KeywordFlags); 8] = [
    ("Physical", KeywordFlags::PHYSICAL),
    ("Lightning", KeywordFlags::LIGHTNING),
    ("Cold", KeywordFlags::COLD),
    ("Fire", KeywordFlags::FIRE),
    ("Chaos", KeywordFlags::CHAOS),
    ("Attack", KeywordFlags::ATTACK),
    ("Spell", KeywordFlags::SPELL),
    ("Minion", KeywordFlags::MINION),
];
/// Skill types that are mod flags of a skill, with the mod flag.
const SKILL_FLAGS: [(&str, ModFlags); 4] = [
    ("Attack", ModFlags::ATTACK),
    ("Melee", ModFlags::MELEE),
    ("Projectile", ModFlags::PROJECTILE),
    ("Area", ModFlags::AREA),
];

/// Mod flags of the weapon of an attack: weapon type, class, and hand count.
fn weapon_flags(kind: &str) -> ModFlags {
    const MELEE: u64 = 0x1_0000_0000;
    const RANGED: u64 = 0x2_0000_0000;
    const ONE_HAND: u64 = 0x4_0000_0000;
    const TWO_HAND: u64 = 0x8_0000_0000;
    let kinds: [(&str, u64); 12] = [
        ("Sword", 0x40_0000),
        ("Axe", 0x1_0000),
        ("Mace", 0x10_0000),
        ("Dagger", 0x8_0000),
        ("Claw", 0x4_0000),
        ("Bow", 0x2_0000),
        ("Crossbow", 0x400_0000),
        ("Flail", 0x800_0000),
        ("Spear", 0x1000_0000),
        ("Quarterstaff", 0x2000_0000),
        ("Talisman", 0x4000_0000),
        ("Wand", 0x80_0000),
    ];
    let mut bits = kinds
        .iter()
        .find(|(name, _)| kind.contains(name))
        .map_or(0, |(_, bit)| *bit);
    let two = kind.starts_with("Two Hand")
        || matches!(
            kind,
            "Bow" | "Crossbow" | "Quarterstaff" | "Talisman" | "Staff"
        );
    bits |= if two { TWO_HAND } else { ONE_HAND };
    bits |= if matches!(kind, "Bow" | "Crossbow" | "Wand") {
        RANGED
    } else {
        MELEE
    };
    ModFlags::from_bits(bits)
}

/// Query context of a skill: mod flags and keyword flags from its skill types.
fn skill_cfg(skill: &SkillDef, setup: &SkillSetup, weapon: Option<&Weapon>) -> EvalConfig {
    let has = |name: &str| setup.types.contains(name);
    let mut flags = ModFlags::HIT;
    for (name, flag) in SKILL_FLAGS {
        if has(name) {
            flags |= flag;
        }
    }
    let mut keywords = KeywordFlags::HIT;
    for (name, keyword) in SKILL_KEYWORDS {
        if has(name) {
            keywords |= keyword;
        }
    }
    if has("Spell") {
        flags |= ModFlags::SPELL | ModFlags::CAST;
    }
    if has("Attack") {
        flags |= ModFlags::WEAPON | weapon.map_or(ModFlags::NONE, |w| weapon_flags(&w.kind));
        if has("Melee") {
            flags |= ModFlags::MELEE_HIT;
        }
    }
    if setup.skill_flags.contains("arrow") {
        keywords |= KeywordFlags::ARROW;
    }
    EvalConfig {
        flags,
        keyword_flags: keywords,
        skill_name: Some(skill.name.clone()),
        skill_id: Some(skill.id.clone()),
        skill_types: setup
            .types
            .iter()
            .map(|t| skill::skill_type_id(t))
            .collect(),
        ..EvalConfig::default()
    }
}

/// Rounds to `places` decimals, half away from zero.
fn round_to(value: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    (value * scale).round() / scale
}

fn is_self_cast(setup: &SkillSetup) -> bool {
    !["Triggered", "SummonsTotem", "UsedByTotem", "Trap", "Mine"]
        .iter()
        .any(|t| setup.types.contains(*t))
}

fn record_base_damage(out: &mut CalcOutput, base: &Damage, summed: &Damage) {
    TYPES
        .iter()
        .zip(base.iter().zip(summed.iter()))
        .for_each(|(kind, (raw, conv))| {
            out.set(&format!("{kind}MinBase"), raw.0);
            out.set(&format!("{kind}MaxBase"), raw.1);
            out.set(&format!("{kind}SummedMinBase"), conv.0);
            out.set(&format!("{kind}SummedMaxBase"), conv.1);
        });
}

/// Calculates the offence stats of the main skill and adds them to `out`.
pub(super) fn calculate(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    out: &mut CalcOutput,
) {
    super::buffs::reserve_spirit(env, doc, data, constants, out);
    let Some(main) = skill::find_main_skill(doc, data).or_else(|| skill::default_attack(data))
    else {
        return;
    };
    let unarmed = unarmed_weapon(env, constants);
    let weapon = Some(env.gear.weapon.as_ref().unwrap_or(&unarmed));
    let base_setup = SkillSetup {
        types: main.skill.skill_types.iter().cloned().collect(),
        ..SkillSetup::default()
    };
    let level_bonus = env.db.sum(
        ModType::Base,
        &["GemLevel"],
        &skill_cfg(main.skill, &base_setup, weapon),
    );
    let setup = skill::build(&main, data, constants, level_bonus);
    let mut db = ModDB::with_parent(&env.db);
    db.add_list(&setup.mods);
    let cfg = skill_cfg(main.skill, &setup, weapon);
    let is_attack = cfg.flags.contains(ModFlags::ATTACK);
    let level = skill::gem_level(
        main.skill,
        main.gem,
        level_bonus + setup.support_level_bonus,
    );
    let level_def = main.skill.levels.iter().find(|l| l.level == level);
    let speed = speed(
        &SpeedInput {
            skill: main.skill,
            weapon,
            attack_multiplier: level_def.and_then(|l| l.attack_speed_multiplier),
            action_speed: out.number("ActionSpeedMod").unwrap_or(1.0),
            tick_rate: env.misc("ServerTickRate", SERVER_TICK_RATE),
            channelled: setup.types.contains("Channel"),
            self_cast: is_self_cast(&setup),
        },
        &db,
        &cfg,
    );
    let hit_chance = if is_attack {
        attack_hit_chance(env, &db, &cfg)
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
        weapon.map_or(0.0, |w| w.crit_chance)
    } else {
        level_def.and_then(|l| l.crit_chance).unwrap_or(0.0)
    };
    let crit_chance = crit_chance(&db, &cfg, base_crit) * hit_chance / 100.0;
    let crit_multiplier = crit_multiplier(&db, &cfg);
    out.set("CritChance", crit_chance);
    out.set("CritMultiplier", crit_multiplier);
    out.set(
        "CritEffect",
        1.0 + crit_chance / 100.0 * (crit_multiplier - 1.0),
    );
    let enemy = enemy(env, constants);
    let skill_base = base_damage(
        &db,
        &cfg,
        &setup,
        &main,
        level_def.and_then(|l| l.base_multiplier),
        weapon,
    );
    let tables = damage::tables(&db, &cfg);
    let summed = damage::summed(&skill_base, &tables);
    record_base_damage(out, &skill_base, &summed);
    let modified = damage::modified(&db, &cfg, &summed);
    let normal = damage::average_hit(&db, &cfg, &enemy, &modified, 1.0);
    let critical = damage::average_hit(&db, &cfg, &enemy, &modified, crit_multiplier);
    let average_hit = critical * crit_chance / 100.0 + normal * (1.0 - crit_chance / 100.0);
    let average = average_hit * hit_chance / 100.0;
    out.set("AverageHit", average_hit);
    out.set("AverageDamage", average);
    out.set("TotalDPS", average * speed);
    out.set("CombinedDPS", average * speed);
}

/// Base damage by type before conversion: weapon or skill damage plus added damage, times the
/// base damage multiplier of the skill level.
fn base_damage(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    setup: &SkillSetup,
    main: &MainSkill<'_>,
    level_multiplier: Option<f64>,
    weapon: Option<&Weapon>,
) -> Damage {
    let attack = cfg.flags.contains(ModFlags::ATTACK);
    let multiplier = level_multiplier
        .or_else(|| setup.data.get("baseMultiplier").copied())
        .unwrap_or(1.0);
    let mut base = [(0.0, 0.0); 5];
    for (index, kind) in TYPES.iter().enumerate() {
        let (low, high) = if attack {
            weapon
                .and_then(|w| w.damage.get(WEAPON_INDEX[index]).copied())
                .unwrap_or((0.0, 0.0))
        } else {
            let read = |suffix: &str| {
                setup
                    .data
                    .get(&format!("{kind}{suffix}"))
                    .copied()
                    .unwrap_or(0.0)
            };
            (read("Min"), read("Max"))
        };
        let added = [format!("Added{kind}Damage"), "AddedDamage".to_owned()];
        let added = [added[0].as_str(), added[1].as_str()];
        let added_scale = (1.0 + db.sum(ModType::Inc, &added, cfg) / 100.0) * db.more(&added, cfg);
        let add_min = db.sum(ModType::Base, &[&format!("{kind}Min")], cfg);
        let add_max = db.sum(ModType::Base, &[&format!("{kind}Max")], cfg);
        base[index] = (
            (low + add_min * added_scale) * multiplier,
            (high + add_max * added_scale) * multiplier,
        );
    }
    let _ = main;
    base
}

/// The enemy of the build: a pinnacle boss unless the config says otherwise.
fn enemy(env: &Env, constants: Option<&GameConstantsBundle>) -> Enemy {
    let level = env
        .config
        .number("enemyLevel")
        .unwrap_or_else(|| f64::from(env.level.min(MAX_ENEMY_LEVEL)).max(PINNACLE_LEVEL))
        .clamp(1.0, 100.0)
        .round();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The level is clamped to 1..=100."
    )]
    let level_index = level as u32;
    let table_armour = constants
        .and_then(|c| c.monster_stat_at_level("monsterArmourTable", level_index))
        .unwrap_or(0.0);
    let armour = env
        .config
        .number("enemyArmour")
        .unwrap_or_else(|| (table_armour * PINNACLE_ARMOUR / 100.0).round());
    let configured = |kind: &str, default: f64| {
        env.config
            .number(&format!("enemy{kind}Resist"))
            .unwrap_or(default)
    };
    let mut resist = [0.0; 5];
    for (index, kind) in TYPES.iter().enumerate().skip(1) {
        let default = if *kind == "Chaos" {
            0.0
        } else {
            PINNACLE_RESIST
        };
        resist[index] = configured(kind, default);
    }
    let max_resist = resist
        .iter()
        .copied()
        .fold(
            constants.map_or(75.0, |c| {
                c.monster_constants
                    .get("base_maximum_all_resistances_%")
                    .copied()
                    .unwrap_or(75.0)
            }),
            f64::max,
        )
        .min(90.0);
    Enemy {
        resist,
        max_resist,
        armour,
        physical_cap: constants
            .and_then(|c| {
                c.monster_constants
                    .get("maximum_physical_damage_reduction_%")
            })
            .copied()
            .unwrap_or(ENEMY_PHYSICAL_CAP),
    }
}

/// Inputs of [`speed`] that do not come from the modifier lists.
struct SpeedInput<'a> {
    skill: &'a SkillDef,
    /// Weapon of an attack.
    weapon: Option<&'a Weapon>,
    /// `attackSpeedMultiplier` of the skill level.
    attack_multiplier: Option<f64>,
    /// Action speed modifier of the player.
    action_speed: f64,
    /// Highest uses per second (`data.misc.ServerTickRate`).
    tick_rate: f64,
    /// Whether the skill is a channelled skill, which the tick rate does not cap.
    channelled: bool,
    /// Whether the skill is used directly by the player (`skillFlags.selfCast` upstream).
    self_cast: bool,
}

/// Attack or cast speed in uses per second (`CalcOffence.lua` speed section).
fn speed(input: &SpeedInput<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let is_attack = cfg.flags.contains(ModFlags::ATTACK);
    let extra_time = db.sum(ModType::Base, &["Speed"], cfg);
    let base_time = if is_attack {
        let rate = input.weapon.map_or(UNARMED_ATTACK_RATE, |w| w.attack_rate)
            * (1.0 + input.attack_multiplier.unwrap_or(0.0) / 100.0);
        1.0 / rate + extra_time
    } else {
        match input.skill.cast_time {
            Some(time) if time > 0.0 => time + extra_time,
            _ => return 0.0,
        }
    };
    let inc = db.sum(ModType::Inc, &["Speed"], cfg);
    let factor = round_to((1.0 + inc / 100.0) * db.more(&["Speed"], cfg), 2);
    let fixed_time = db.sum(ModType::Base, &["TotalAttackTime", "TotalCastTime"], cfg);
    if factor <= 0.0 {
        return 0.0;
    }
    let mut speed = 1.0 / (base_time / factor + fixed_time);
    if input.self_cast {
        speed *= input.action_speed;
    }
    if input.channelled {
        speed
    } else {
        speed.min(input.tick_rate)
    }
}

/// Weapon data of an unarmed character (`data.unarmedWeaponData`).
fn unarmed_weapon(env: &Env, constants: Option<&GameConstantsBundle>) -> Weapon {
    let max = UNARMED_MAX_DAMAGE
        .iter()
        .find(|(class, _)| Some(*class) == env.class_id)
        .map_or(5.0, |(_, max)| *max);
    let crit = constants
        .and_then(|c| c.character_const("unarmed_base_critical_strike_chance"))
        .map_or(UNARMED_CRIT_CHANCE, |value| value / 100.0);
    let mut damage = vec![(0.0, 0.0); WEAPON_DAMAGE_COUNT];
    damage[0] = (UNARMED_MIN_DAMAGE, max);
    Weapon {
        kind: "None".to_owned(),
        damage,
        crit_chance: crit,
        attack_rate: UNARMED_ATTACK_RATE,
        accuracy: 0.0,
    }
}

/// Highest critical hit chance (`CritChanceCap` upstream).
fn crit_cap(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    match db.override_val(&["CritChanceCap"], cfg) {
        Some(ModValue::Number(n)) => n,
        _ => db.sum(ModType::Base, &["CritChanceCap"], cfg),
    }
}

fn crit_chance(db: &dyn ModStore, cfg: &EvalConfig, base_crit: f64) -> f64 {
    if db.flag(&["NeverCrit"], cfg) {
        return 0.0;
    }
    if let Some(ModValue::Number(n)) = db.override_val(&["CritChance"], cfg) {
        return n.min(crit_cap(db, cfg));
    }
    let base = db.sum(ModType::Base, &["CritChance"], cfg);
    let inc = db.sum(ModType::Inc, &["CritChance"], cfg);
    let more = db.more(&["CritChance"], cfg);
    let value = round_to((base_crit + base) * (1.0 + inc / 100.0) * more, 2);
    let capped = value.min(crit_cap(db, cfg));
    if base_crit + base > 0.0 {
        capped.max(0.0)
    } else {
        capped
    }
}

fn crit_multiplier(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    if db.flag(&["NeverCrit"], cfg) {
        return 0.0;
    }
    if db.flag(&["NoCritMultiplier"], cfg) {
        return 1.0;
    }
    let base = db.sum(ModType::Base, &["CritMultiplier"], cfg) / 100.0;
    let inc = 1.0 + db.sum(ModType::Inc, &["CritMultiplier"], cfg) / 100.0;
    let more = db.more(&["CritMultiplier"], cfg);
    let extra = match db.override_val(&["CritMultiplier"], cfg) {
        Some(ModValue::Number(n)) => n / 100.0,
        _ => base * inc * more,
    };
    1.0 + extra
}

/// Hit chance of attacks against an enemy of the character level (`calcs.hitChance`).
fn attack_hit_chance(env: &Env, db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let local = env.gear.weapon.as_ref().map_or(0.0, |w| w.accuracy);
    let accuracy = (db.combine(&["Accuracy"], cfg) + local).round();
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
