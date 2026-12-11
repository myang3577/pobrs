//! Attack/cast speed, cooldowns, crossbow reload, base damage, enemy mitigation inputs, hit
//! chance, and critical strikes (`CalcOffence.lua` upstream).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{GameDataBundle, SkillDef, SkillLevelDef};

use super::super::damage::{Damage, Enemy, TYPES};
use super::super::items::Weapon;
use super::super::setup::Env;
use super::super::skill::{self, MainSkill, SkillSetup};
use super::skill_cfg::is_weapon_attack;

/// Attack rate of an unarmed character (`data.unarmedWeaponData`).
const UNARMED_ATTACK_RATE: f64 = 1.65;
/// Highest unarmed physical damage by class id. Other classes have 5.
const UNARMED_MAX_DAMAGE: [(u32, f64); 4] = [(0, 6.0), (6, 8.0), (9, 6.0), (11, 6.0)];
/// Lowest unarmed physical damage.
const UNARMED_MIN_DAMAGE: f64 = 2.0;
/// Number of damage types of a weapon.
const WEAPON_DAMAGE_COUNT: usize = 5;
/// Index of each damage type of [`TYPES`] in the damage list of a weapon.
const WEAPON_INDEX: [usize; 5] = [0, 3, 2, 1, 4];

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
    /// Base time that replaces the attack time or the cast time.
    pub cast_time_override: Option<f64>,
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

/// The skill that loads the ammunition of a crossbow skill. The same gem grants it.
pub(super) fn ammo_skill<'a>(
    main: &MainSkill<'_>,
    data: &'a GameDataBundle,
) -> Option<&'a SkillDef> {
    let has_type = |skill: &SkillDef, name: &str| skill.skill_types.iter().any(|t| t == name);
    if !has_type(main.skill, "CrossbowSkill")
        || ["Grenade", "CrossbowAmmoSkill"]
            .iter()
            .any(|name| has_type(main.skill, name))
    {
        return None;
    }
    skill::gem_effects(data, main.gem?)
        .into_iter()
        .find(|effect| has_type(effect, "CrossbowAmmoSkill"))
}

/// Gives the bolt count and reload speed of the ammunition to a crossbow skill. A skill without
/// ammunition has at least one bolt (`calcCrossbowAmmoStats`).
pub(super) fn apply_crossbow_ammo_mods(
    main: &MainSkill<'_>,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    (level_bonus, include_alt_quality): (f64, bool),
    db: &mut ModDB<'_>,
) {
    let Some(ammo) = ammo_skill(main, data) else {
        let bolts = db.sum(
            ModType::Base,
            &["CrossbowBoltCount"],
            &EvalConfig::default(),
        );
        if bolts < 1.0 {
            db.add_mod(Mod::number("CrossbowBoltCount", ModType::Base, 1.0 - bolts));
        }
        return;
    };
    let ammo_setup = skill::build_skill(
        ammo,
        main.gem,
        main.group_gems,
        data,
        constants,
        level_bonus,
        skill::BuildOptions {
            collect_globals: false,
            include_alt_quality,
            summon_types: None,
            granted_by_support: false,
        },
    );
    for m in ammo_setup.mods {
        if matches!(m.name.as_str(), "CrossbowBoltCount" | "ReloadSpeed") {
            db.add_mod(m);
        }
    }
}

/// Cooldown of a skill.
#[derive(Debug, Clone, Copy)]
pub(super) struct Cooldown {
    /// Cooldown in seconds.
    pub value: f64,
    /// Cooldown before it rounds up to the server tick.
    pub unrounded: f64,
    /// The cooldown rounds up to the server tick.
    pub rounded: bool,
}

/// Cooldown of a skill (`calcSkillCooldown`), or `None` for a skill without one.
pub(super) fn skill_cooldown(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    setup: &SkillSetup,
    level_def: Option<&SkillLevelDef>,
    tick_rate: f64,
) -> Option<Cooldown> {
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
    let stored = setup.data.get("storedUses").copied().unwrap_or(1.0);
    let extra_uses = db.sum(ModType::Base, &["AdditionalCooldownUses"], cfg);
    let rounded = stored <= 1.0 && extra_uses <= 0.0;
    Some(Cooldown {
        value: if rounded {
            (cd * tick_rate).ceil() / tick_rate
        } else {
            cd
        },
        unrounded: cd,
        rounded,
    })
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
    let bolt_count = db.sum(ModType::Base, &["CrossbowBoltCount"], cfg);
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
    let attack = is_weapon_attack(cfg);
    let multiplier = level_multiplier
        .or_else(|| setup.data.get("baseMultiplier").copied())
        .unwrap_or(1.0);
    let mut base = [(0.0, 0.0); 5];
    for (index, kind) in TYPES.iter().enumerate() {
        let (low, high) = inherent_damage(setup, attack, weapon, index);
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

pub(super) fn inherent_damage(
    setup: &SkillSetup,
    attack: bool,
    weapon: Option<&Weapon>,
    index: usize,
) -> (f64, f64) {
    if attack {
        weapon
            .and_then(|w| w.damage.get(WEAPON_INDEX[index]).copied())
            .unwrap_or((0.0, 0.0))
    } else {
        let kind = TYPES[index];
        let read = |suffix: &str| {
            setup
                .data
                .get(&format!("{kind}{suffix}"))
                .copied()
                .unwrap_or(0.0)
        };
        (
            read("Min") + read("BonusMin"),
            read("Max") + read("BonusMax"),
        )
    }
}

pub(super) fn build_enemy<'a>(env: &'a Env<'a>, constants: &Poe2Constants) -> Enemy<'a> {
    let cfg = EvalConfig::default();
    let armour = match env.enemy_db.override_val(&["Armour"], &cfg) {
        Some(ModValue::Number(n)) => n,
        _ => env.enemy_db.combine(&["Armour"], &cfg).max(0.0),
    };
    Enemy {
        db: &env.enemy_db,
        config: &env.config,
        armour,
        physical_cap: constants.monster.maximum_physical_damage_reduction,
        neg_armour_bonus_cap: env.misc.neg_armour_dmg_bonus_cap,
        max_resist_base: env.misc.enemy_max_resist,
    }
}

pub(super) fn speed(input: &SpeedInput<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let is_attack = is_weapon_attack(cfg);
    let extra_time = db.sum(ModType::Base, &["Speed"], cfg);
    let base_time = if let Some(time) = input.cast_time_override {
        time + if is_attack { 0.0 } else { extra_time }
    } else if is_attack {
        let rate = input.weapon.map_or(UNARMED_ATTACK_RATE, |w| w.attack_rate)
            * (1.0 + input.attack_multiplier.unwrap_or(0.0) / 100.0);
        if rate <= 0.0 {
            return 0.0;
        }
        1.0 / rate + extra_time
    } else {
        input.skill.cast_time.unwrap_or(1.0) + extra_time
    };
    let inc = db.sum(ModType::Inc, &["Speed"], cfg);
    let factor = round_to((1.0 + inc / 100.0) * db.more(&["Speed"], cfg), 2);
    let fixed_time = db.sum(ModType::Base, &["TotalAttackTime", "TotalCastTime"], cfg);
    if factor <= 0.0 {
        return 0.0;
    }
    let total_time = base_time / factor + fixed_time;
    if total_time <= 0.0 {
        return 0.0;
    }
    let mut spd = 1.0 / total_time;
    if input.self_cast {
        spd *= input.action_speed;
    }
    if spd <= 0.0 {
        return 0.0;
    }
    if input.channelled {
        spd
    } else {
        spd.min(input.tick_rate * input.repeats)
    }
}

pub(super) fn unarmed_weapon(env: &Env, constants: &Poe2Constants) -> Weapon {
    let max = UNARMED_MAX_DAMAGE
        .iter()
        .find(|(class, _)| Some(*class) == env.class_id)
        .map_or(5.0, |(_, max)| *max);
    let crit = constants.character.unarmed_base_critical_strike_chance / 100.0;
    let mut damage = vec![(0.0, 0.0); WEAPON_DAMAGE_COUNT];
    damage[0] = (UNARMED_MIN_DAMAGE, max);
    Weapon {
        kind: "None".to_owned(),
        damage,
        crit_chance: crit,
        attack_rate: UNARMED_ATTACK_RATE,
        local_speed_inc: 0.0,
        range: 6.0,
        reload_time: None,
        accuracy: 0.0,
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
    let crit_override = match db.override_val(&["CritChance"], cfg) {
        Some(ModValue::Number(n)) => Some(n),
        _ => None,
    };
    if crit_override.is_some_and(|n| (n - 100.0).abs() < f64::EPSILON) {
        return (100.0, false);
    }
    let base_crit = match db.override_val(&["CritChanceBase"], cfg) {
        Some(ModValue::Number(n)) => n,
        _ => crit_override.unwrap_or(base_crit),
    };
    let (base, inc, more, total) = if crit_override.is_some() {
        (0.0, 0.0, 1.0, 0.0)
    } else {
        (
            db.sum(ModType::Base, &["CritChance"], cfg),
            db.sum(ModType::Inc, &["CritChance"], cfg)
                + env.enemy_db.sum(ModType::Inc, &["SelfCritChance"], cfg),
            db.more(&["CritChance"], cfg) * env.enemy_db.more(&["SelfCritChance"], cfg),
            env.enemy_db.sum(ModType::Base, &["SelfCritChance"], cfg),
        )
    };
    let value = round_to((base_crit + base) * (1.0 + inc / 100.0) * more + total, 2);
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
    pre_effective: f64,
    chance: f64,
    pre_bifurcate: f64,
    bifurcate: bool,
    inevitable: bool,
    inevitable_more: f64,
    /// `CritBifurcates` output: the average number of crit rolls of a crit.
    bifurcates: Option<f64>,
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
    let bifurcates = bifurcate.then(|| {
        if inevitable {
            pre_bifurcate * pre_bifurcate / chance
        } else if chance > 0.0 {
            1.0 + (pre_bifurcate * pre_bifurcate / 100.0) / chance
        } else {
            1.0
        }
    });
    if inevitable {
        chance = 100.0;
    }
    CritRoll {
        pre_effective: pre_eff,
        chance,
        pre_bifurcate,
        bifurcate,
        inevitable,
        inevitable_more,
        bifurcates,
    }
}

fn eval_crit_multiplier(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    roll: &CritRoll,
) -> (f64, Option<f64>) {
    if db.flag(&["NeverCrit"], cfg) {
        return (0.0, None);
    }
    if db.flag(&["NoCritMultiplier"], cfg) {
        return (1.0, None);
    }
    let base = db.sum(ModType::Base, &["CritMultiplier"], cfg) / 100.0;
    let inc = 1.0 + db.sum(ModType::Inc, &["CritMultiplier"], cfg) / 100.0;
    let more = db.more(&["CritMultiplier"], cfg) * roll.inevitable_more;
    let mut extra = match db.override_val(&["CritMultiplier"], cfg) {
        Some(ModValue::Number(n)) => n / 100.0,
        _ => base * inc * more,
    };
    let pre_effective = 1.0 + extra;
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
    (1.0 + extra.max(0.0), Some(pre_effective))
}

/// Critical strike stats of one hand pass.
#[derive(Debug, Clone, Copy)]
pub(super) struct CritStats {
    pub chance: f64,
    pub multiplier: f64,
    /// Crit chance before the accuracy check (`PreEffectiveCritChance`).
    pub pre_effective: f64,
    /// Crit multiplier before `BifurcateCrit` and enemy `SelfCritMultiplier`.
    pub pre_effective_multiplier: Option<f64>,
    /// Crit chance before bifurcation (`PreBifurcateCritChance`).
    pub pre_bifurcate: f64,
    /// Crit rolls per crit when the crit chance bifurcates (`CritBifurcates`).
    pub bifurcates: Option<f64>,
}

/// Evaluates the crit stats matching `CalcOffence.lua:3859-4029`.
pub(super) fn eval_crit(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    base_crit: f64,
    acc_hit_chance: f64,
) -> CritStats {
    let roll = eval_crit_roll(env, db, cfg, base_crit, acc_hit_chance);
    let (multiplier, pre_effective_multiplier) = eval_crit_multiplier(env, db, cfg, &roll);
    CritStats {
        chance: roll.chance,
        multiplier,
        pre_effective: roll.pre_effective,
        pre_effective_multiplier,
        pre_bifurcate: roll.pre_bifurcate,
        bifurcates: roll.bifurcates,
    }
}
