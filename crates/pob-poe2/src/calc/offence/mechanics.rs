//! Attack/cast speed, cooldowns, crossbow reload, base damage, enemy mitigation inputs, hit
//! chance, and critical strikes (`CalcOffence.lua` upstream).

use pob_core::mod_db::{EvalConfig, ModDB, ModFlags, ModStore, ModType, ModValue};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::{GameDataBundle, SkillDef, SkillLevelDef};

use super::super::damage::{Damage, Enemy, TYPES};
use super::super::items::Weapon;
use super::super::setup::Env;
use super::super::skill::{self, MainSkill, SkillSetup};

/// Attack rate of an unarmed character (`data.unarmedWeaponData`).
const UNARMED_ATTACK_RATE: f64 = 1.65;
/// Critical hit chance of an unarmed character in percent, when the constants lack it.
const UNARMED_CRIT_CHANCE: f64 = 5.0;
/// Highest unarmed physical damage by class id. Other classes have 5.
const UNARMED_MAX_DAMAGE: [(u32, f64); 4] = [(0, 6.0), (6, 8.0), (9, 6.0), (11, 6.0)];
/// Lowest unarmed physical damage.
const UNARMED_MIN_DAMAGE: f64 = 2.0;
/// Number of damage types of a weapon.
const WEAPON_DAMAGE_COUNT: usize = 5;
/// Index of each damage type of [`TYPES`] in the damage list of a weapon.
const WEAPON_INDEX: [usize; 5] = [0, 3, 2, 1, 4];
/// Highest physical damage reduction of an enemy in percent.
const ENEMY_PHYSICAL_CAP: f64 = 75.0;

#[derive(Debug, Clone, Copy)]
pub(super) struct ReloadStats {
    pub firing_rate: f64,
    pub bolt_count: f64,
    pub effective_bolt_count: f64,
    pub total_firing_time: f64,
    pub reload_rate: f64,
    pub reload_time: f64,
    pub effective_reload_time: f64,
    pub chance_no_consume: f64,
    pub chance_instant: f64,
}

pub(super) struct SpeedInput<'a> {
    pub skill: &'a SkillDef,
    pub weapon: Option<&'a Weapon>,
    pub attack_multiplier: Option<f64>,
    pub action_speed: f64,
    pub tick_rate: f64,
    pub channelled: bool,
    pub self_cast: bool,
    pub repeats: f64,
}

pub(super) fn round_to(value: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    (value * scale).round() / scale
}

pub(super) fn is_self_cast(setup: &SkillSetup) -> bool {
    !["Triggered", "SummonsTotem", "UsedByTotem", "Trap", "Mine"]
        .iter()
        .any(|t| setup.types.contains(*t))
}

pub(super) fn apply_crossbow_ammo_mods(
    main: &MainSkill<'_>,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    level_bonus: f64,
    db: &mut ModDB<'_>,
) {
    let Some(gem) = main.gem else {
        return;
    };
    let Some(gem_def) = skill::gem_def(data, gem) else {
        return;
    };
    for id in &gem_def.additional_granted_effect_ids {
        let Some(ammo_skill) = data.skill_by_id(id) else {
            continue;
        };
        if ammo_skill.id == main.skill.id
            || !ammo_skill
                .skill_types
                .iter()
                .any(|t| t == "CrossbowAmmoSkill")
        {
            continue;
        }
        let ammo_setup = skill::build_skill(
            ammo_skill,
            Some(gem),
            main.group_gems,
            data,
            constants,
            level_bonus,
            false,
        );
        for m in ammo_setup.mods {
            if matches!(m.name.as_str(), "CrossbowBoltCount" | "ReloadSpeed") {
                db.add_mod(m);
            }
        }
        return;
    }
}

pub(super) fn compute_cooldown(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    setup: &SkillSetup,
    level_def: Option<&SkillLevelDef>,
    tick_rate: f64,
) -> Option<f64> {
    let base_skill_cd = level_def
        .and_then(|l| l.cooldown)
        .or_else(|| setup.data.get("cooldown").copied());
    let added = db.sum(ModType::Base, &["CooldownRecovery"], cfg);
    let cd_override = match db.override_val(&["CooldownRecovery"], cfg) {
        Some(ModValue::Number(n)) => Some(n),
        _ => None,
    };
    if cd_override.is_none() && base_skill_cd.is_none() && added <= 0.0 {
        return None;
    }
    let temp_cd = db.sum(ModType::Base, &["CooldownRecoveryFromTemporalis"], cfg);
    let mut base = base_skill_cd.unwrap_or(0.0) + added;
    if base_skill_cd.is_some() {
        base += temp_cd;
    }
    let rec = ((1.0 + db.sum(ModType::Inc, &["CooldownRecovery"], cfg) / 100.0)
        * db.more(&["CooldownRecovery"], cfg))
    .max(0.0);
    let mut cd = cd_override.unwrap_or_else(|| if rec > 0.0 { base / rec } else { 0.0 });
    if base_skill_cd.is_some() && temp_cd != 0.0 {
        cd = cd.max(0.1);
    }
    if cd <= 0.0 {
        return None;
    }
    let stored = level_def.and_then(|l| l.stored_uses).unwrap_or(1);
    let extra_uses = db.sum(ModType::Base, &["AdditionalCooldownUses"], cfg);
    if stored <= 1 && extra_uses <= 0.0 {
        cd = (cd * tick_rate).ceil() / tick_rate;
    }
    Some(cd)
}

pub(super) fn crossbow_reload(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    weapon: Option<&Weapon>,
    setup: &SkillSetup,
    firing_rate: f64,
) -> Option<ReloadStats> {
    if !setup.types.contains("CrossbowSkill") || setup.types.contains("Grenade") {
        return None;
    }
    let base_reload = weapon.and_then(|w| w.reload_time)?;
    if base_reload <= 0.0 || firing_rate <= 0.0 {
        return None;
    }
    let reload_inc = db.sum(ModType::Inc, &["ReloadSpeed", "Speed"], cfg);
    let reload_more = db.more(&["ReloadSpeed", "Speed"], cfg);
    let reload_time = base_reload / ((1.0 + reload_inc / 100.0) * reload_more).max(1e-6);
    let bolt_count = db.sum(ModType::Base, &["CrossbowBoltCount"], cfg).max(1.0);
    let chance_no_consume = db.sum(ModType::Base, &["ChanceToNotConsumeAmmo"], cfg);
    let chance_instant = db
        .sum(ModType::Base, &["InstantReloadChance"], cfg)
        .clamp(0.0, 100.0);
    let effective_bolt_count = if chance_no_consume >= 100.0 {
        bolt_count
    } else if chance_no_consume > 0.0 {
        bolt_count / (1.0 - chance_no_consume / 100.0)
    } else {
        bolt_count
    };
    let total_firing_time = if chance_no_consume >= 100.0 {
        0.0
    } else {
        effective_bolt_count / firing_rate
    };
    let effective_reload_time = reload_time * (1.0 - chance_instant / 100.0);
    Some(ReloadStats {
        firing_rate,
        bolt_count,
        effective_bolt_count,
        total_firing_time,
        reload_rate: 1.0 / reload_time,
        reload_time,
        effective_reload_time,
        chance_no_consume,
        chance_instant,
    })
}

pub(super) fn base_damage(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    setup: &SkillSetup,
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
    base
}

pub(super) fn build_enemy<'a>(env: &'a Env, constants: Option<&GameConstantsBundle>) -> Enemy<'a> {
    let cfg = EvalConfig::default();
    let table_armour = constants
        .and_then(|c| c.monster_stat_at_level("monsterArmourTable", env.enemy_level))
        .unwrap_or(0.0);
    let armour = match env.enemy_db.override_val(&["Armour"], &cfg) {
        Some(ModValue::Number(n)) => n,
        _ if env.enemy_db.sum(ModType::Base, &["Armour"], &cfg) > 0.0
            || env.config.number("enemyArmour").is_some() =>
        {
            env.enemy_db.combine(&["Armour"], &cfg)
        }
        _ => (table_armour * 1.5).round(),
    }
    .max(0.0);
    Enemy {
        db: &env.enemy_db,
        config: &env.config,
        armour,
        physical_cap: constants
            .and_then(|c| {
                c.monster_constants
                    .get("maximum_physical_damage_reduction_%")
            })
            .copied()
            .unwrap_or(ENEMY_PHYSICAL_CAP),
        max_resist_base: env.misc("EnemyMaxResist", 75.0),
    }
}

pub(super) fn speed(input: &SpeedInput<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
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
    let mut spd = 1.0 / (base_time / factor + fixed_time);
    if input.self_cast {
        spd *= input.action_speed;
    }
    if input.channelled {
        spd
    } else {
        spd.min(input.tick_rate * input.repeats)
    }
}

pub(super) fn unarmed_weapon(env: &Env, constants: Option<&GameConstantsBundle>) -> Weapon {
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
        reload_time: None,
    }
}

fn crit_cap(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    match db.override_val(&["CritChanceCap"], cfg) {
        Some(ModValue::Number(n)) => n,
        _ => db.sum(ModType::Base, &["CritChanceCap"], cfg),
    }
}

fn pre_effective_crit(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    base_crit: f64,
) -> (f64, bool) {
    if db.flag(&["NeverCrit"], cfg) {
        return (0.0, false);
    }
    let base_crit = match db.override_val(&["CritChanceBase"], cfg) {
        Some(ModValue::Number(n)) => n,
        _ => base_crit,
    };
    if let Some(ModValue::Number(n)) = db.override_val(&["CritChance"], cfg) {
        return (n.min(crit_cap(db, cfg)), false);
    }
    let base = db.sum(ModType::Base, &["CritChance"], cfg)
        + env.enemy_db.sum(ModType::Base, &["SelfCritChance"], cfg);
    let inc = db.sum(ModType::Inc, &["CritChance"], cfg)
        + env.enemy_db.sum(ModType::Inc, &["SelfCritChance"], cfg);
    let more = db.more(&["CritChance"], cfg) * env.enemy_db.more(&["SelfCritChance"], cfg);
    let value = round_to((base_crit + base) * (1.0 + inc / 100.0) * more, 2);
    let capped = value.min(crit_cap(db, cfg));
    let chance = if base_crit + base > 0.0 {
        capped.max(0.0)
    } else {
        capped
    };
    (chance, true)
}

fn inevitable_crit_more(chance: f64, pre_bifurcate: f64, bifurcate: bool) -> f64 {
    let p = chance / 100.0;
    let q = 1.0 - p;
    let mut bonus = p + 0.7 * q * p + 0.4 * q * q * p + 0.1 * q * q * q * p;
    if bifurcate {
        bonus *= 2.0 * pre_bifurcate / chance;
    }
    let less_pct = ((1.0 - bonus) * -100.0).round();
    (1.0 + less_pct / 100.0).max(0.0)
}

struct CritRoll {
    chance: f64,
    pre_bifurcate: f64,
    bifurcate: bool,
    inevitable: bool,
    inevitable_more: f64,
}

fn eval_crit_roll(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    base_crit: f64,
    hit: f64,
) -> CritRoll {
    let (pre_eff, roll_confirm) = pre_effective_crit(env, db, cfg, base_crit);
    let mut chance = if roll_confirm {
        pre_eff * hit / 100.0
    } else {
        pre_eff
    };
    if roll_confirm && db.flag(&["CritChanceLucky"], cfg) {
        chance = (1.0 - (1.0 - chance / 100.0).powi(2)) * 100.0;
    }
    let pre_bifurcate = chance;
    let bifurcate = roll_confirm && db.flag(&["BifurcateCrit"], cfg);
    if bifurcate {
        chance = (1.0 - (1.0 - chance / 100.0).powi(2)) * 100.0;
    }
    let inevitable = roll_confirm && db.flag(&["InevitableCriticalHits"], cfg) && chance > 0.0;
    let inevitable_more = if inevitable {
        inevitable_crit_more(chance, pre_bifurcate, bifurcate)
    } else {
        1.0
    };
    if inevitable {
        chance = 100.0;
    }
    CritRoll {
        chance,
        pre_bifurcate,
        bifurcate,
        inevitable,
        inevitable_more,
    }
}

fn eval_crit_multiplier(env: &Env, db: &dyn ModStore, cfg: &EvalConfig, roll: &CritRoll) -> f64 {
    if db.flag(&["NeverCrit"], cfg) {
        return 0.0;
    }
    if db.flag(&["NoCritMultiplier"], cfg) {
        return 1.0;
    }
    let base = db.sum(ModType::Base, &["CritMultiplier"], cfg) / 100.0;
    let inc = 1.0 + db.sum(ModType::Inc, &["CritMultiplier"], cfg) / 100.0;
    let more = db.more(&["CritMultiplier"], cfg) * roll.inevitable_more;
    let mut extra = match db.override_val(&["CritMultiplier"], cfg) {
        Some(ModValue::Number(n)) => n / 100.0,
        _ => base * inc * more,
    };
    if roll.bifurcate && !roll.inevitable && roll.chance > 0.0 {
        let cond_bif = (roll.pre_bifurcate * roll.pre_bifurcate / 100.0) / roll.chance;
        extra *= 1.0 + cond_bif;
    }
    let enemy_cfg = EvalConfig::default();
    extra += env
        .enemy_db
        .sum(ModType::Base, &["SelfCritMultiplier"], &enemy_cfg)
        / 100.0;
    let enemy_inc = 1.0
        + env
            .enemy_db
            .sum(ModType::Inc, &["SelfCritMultiplier"], &enemy_cfg)
            / 100.0;
    extra = round_to(extra * enemy_inc, 2);
    1.0 + extra.max(0.0)
}

/// Evaluates `(crit_chance, crit_multiplier)` matching `CalcOffence.lua:3859-4029`.
pub(super) fn eval_crit(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    base_crit: f64,
    acc_hit_chance: f64,
) -> (f64, f64) {
    let roll = eval_crit_roll(env, db, cfg, base_crit, acc_hit_chance);
    let mult = eval_crit_multiplier(env, db, cfg, &roll);
    (roll.chance, mult)
}

pub(super) struct HitChanceResult {
    pub acc_hit: f64,
    pub hit_chance: f64,
    pub uncapped_acc_hit: Option<f64>,
}

fn raw_hit_chance(acc: f64, evasion: f64, capped: bool) -> f64 {
    if acc < 0.0 {
        return 5.0;
    }
    let raw = (acc * 1.25 / (acc + evasion * 0.3) * 100.0).round();
    if capped {
        raw.clamp(5.0, 100.0)
    } else {
        raw.max(5.0)
    }
}

pub(super) fn attack_hit_chance(env: &Env, db: &dyn ModStore, cfg: &EvalConfig) -> HitChanceResult {
    let base_vs = db.sum(ModType::Base, &["Accuracy", "AccuracyVsEnemy"], cfg);
    let inc_vs = db.sum(ModType::Inc, &["Accuracy", "AccuracyVsEnemy"], cfg);
    let more_vs = db.more(&["Accuracy", "AccuracyVsEnemy"], cfg);
    let acc_base = (base_vs * (1.0 + inc_vs / 100.0) * more_vs)
        .floor()
        .max(0.0);
    let acc_vs = if db.flag(&["NoAccuracyDistancePenalty"], cfg) {
        acc_base
    } else {
        let dist = env
            .db
            .state
            .multipliers
            .get("enemyDistance")
            .copied()
            .unwrap_or(20.0);
        let start = env.misc("AccuracyFalloffStart", 20.0);
        let end = env.misc("AccuracyFalloffEnd", 90.0);
        let dist_clamped = dist.clamp(start, end);
        let max_pen = (env.misc("MaxAccuracyRangePenalty", 90.0)
            * ((1.0 + db.sum(ModType::Inc, &["AccuracyPenalty"], cfg) / 100.0)
                * db.more(&["AccuracyPenalty"], cfg)))
        .floor();
        let denom = (end - start).max(1.0);
        let penalty = 1.0 - ((dist_clamped - start) / denom) * max_pen / 100.0;
        (acc_base * penalty).floor()
    };
    let enemy_cfg = EvalConfig::default();
    let enemy_evasion = match env.enemy_db.override_val(&["Evasion"], &enemy_cfg) {
        Some(ModValue::Number(n)) => n,
        _ => env
            .enemy_db
            .combine(&["Evasion"], &enemy_cfg)
            .round()
            .max(0.0),
    }
    .max(0.0);
    let cannot_be_evaded =
        db.flag(&["CannotBeEvaded"], cfg) || env.enemy_db.flag(&["CannotEvade"], &enemy_cfg);
    let hit_mod =
        (1.0 + db.sum(ModType::Inc, &["HitChance"], cfg) / 100.0) * db.more(&["HitChance"], cfg);
    let acc_hit = if cannot_be_evaded {
        100.0
    } else {
        (raw_hit_chance(acc_vs, enemy_evasion, true) * hit_mod).min(100.0)
    };
    let uncapped_acc_hit = db
        .flag(&["Condition:HitChanceCanExceed100"], cfg)
        .then(|| (raw_hit_chance(acc_vs, enemy_evasion, false) * hit_mod).max(acc_hit));
    let enemy_block = env
        .enemy_db
        .sum(ModType::Base, &["BlockChance"], &enemy_cfg)
        .clamp(0.0, 100.0);
    HitChanceResult {
        acc_hit,
        hit_chance: acc_hit * (1.0 - enemy_block / 100.0),
        uncapped_acc_hit,
    }
}
