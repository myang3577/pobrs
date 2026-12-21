//! Attack/cast speed, cooldowns, crossbow reload, base damage, and enemy mitigation inputs
//! (`CalcOffence.lua` upstream).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{GameDataBundle, SkillDef, SkillLevelDef};

use super::super::damage::{Damage, Enemy, TYPES};
use super::super::items::Weapon;
use super::super::setup::Env;
use super::super::skill::{self, MainSkill, SkillSetup};
use super::ailments::number_override;
use super::skill_cfg::is_weapon_attack;

/// Attack rate of an unarmed character (`data.unarmedWeaponData`).
const UNARMED_ATTACK_RATE: f64 = 1.65;
/// Highest unarmed physical damage by class id (Scion 0, Duelist 3, Warrior 6, Mercenary 9,
/// Druid 11). Other classes (including Shadow 4) have 5.
const UNARMED_MAX_DAMAGE: [(u32, f64); 5] = [(0, 6.0), (3, 6.0), (6, 8.0), (9, 6.0), (11, 6.0)];
/// Lowest unarmed physical damage.
const UNARMED_MIN_DAMAGE: f64 = 2.0;
/// Number of damage types of a weapon.
const WEAPON_DAMAGE_COUNT: usize = 5;
/// Index of each damage type of [`TYPES`] in the damage list of a weapon.
const WEAPON_INDEX: [usize; 5] = [0, 3, 2, 1, 4];

#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct ReloadStats {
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

impl ReloadStats {
    /// Modifiers for the bolts reloaded in a time (`CalcOffence.lua:3191-3198`).
    pub(super) fn mods(&self, db: &dyn ModStore) -> Vec<Mod> {
        let config = EvalConfig {
            source: Some("Config".to_owned()),
            ..EvalConfig::default()
        };
        let cycle = self.total_firing_time + self.effective_reload_time;
        [("Four", 4.0), ("Eight", 8.0)]
            .into_iter()
            .filter_map(|(name, seconds)| {
                let var = format!("Multiplier:BoltsReloadedPast{name}Seconds");
                let value = db
                    .override_val(&[&var], &config)
                    .and_then(|value| value.as_number())
                    .or_else(|| {
                        (self.chance_no_consume < 100.0 && cycle > 0.0)
                            .then(|| self.bolt_count * seconds / cycle)
                    })?;
                (value > 0.0).then(|| Mod::number(&var, ModType::Base, value))
            })
            .collect()
    }
}

pub(super) struct SpeedInput<'a> {
    pub skill: &'a SkillDef,
    pub weapon: Option<&'a Weapon>,
    pub attack_multiplier: f64,
    pub additional_attack_time: f64,
    /// Base time that replaces the attack time or the cast time.
    pub cast_time_override: Option<f64>,
    pub action_speed: f64,
    pub tick_rate: f64,
    pub channeled: bool,
    pub self_cast: bool,
    pub repeats: f64,
}

pub(super) fn round_to(value: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    (value * scale).round() / scale
}

pub(in crate::calc) fn is_self_cast(setup: &SkillSetup) -> bool {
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
            minion: None,
            granted_by_support: false,
            level_db: db,
        },
    );
    for m in ammo_setup.mods {
        if !matches!(m.name.as_str(), "CrossbowBoltCount" | "ReloadSpeed") {
            continue;
        }
        // A support that applies to both skills counts one time.
        let mut counted = false;
        db.visit_mods(&m.name, &mut |own| {
            counted |= own.mod_type == m.mod_type && own.source == m.source;
        });
        if !counted {
            db.add_mod(m);
        }
    }
}

/// Cooldown of a skill.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct Cooldown {
    /// Cooldown in seconds.
    pub value: f64,
    /// Cooldown before it rounds up to the server tick.
    pub unrounded: f64,
    /// The cooldown rounds up to the server tick.
    pub rounded: bool,
    /// Base cooldown of the skill and added cooldown.
    pub base: f64,
}

/// Cooldown of a skill (`calcSkillCooldown`), or `None` for a skill without one.
pub(in crate::calc) fn skill_cooldown(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    setup: &SkillSetup,
    level_def: Option<&SkillLevelDef>,
    tick_rate: f64,
) -> Option<Cooldown> {
    // The `SkillData` of the skill replaces the cooldown of its level.
    let base_skill_cd = setup
        .data
        .get("cooldown")
        .copied()
        .or_else(|| level_def.and_then(|l| l.cooldown));
    let added = db.sum(ModType::Base, &["CooldownRecovery"], cfg);
    let cd_override = number_override(db, "CooldownRecovery", cfg);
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
    let has_cooldown = base_skill_cd.is_some() || added > 0.0;
    if cd <= 0.0 && !(cd_override.is_some() && has_cooldown) {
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
        base: base_skill_cd.unwrap_or(0.0) + added,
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
        let (mut low, mut high) = inherent_damage(setup, attack, weapon, index);
        if *kind == "Fire" {
            let explosion = life_explosion_damage(db, cfg, setup);
            low += explosion;
            high += explosion;
        }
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

/// Fire damage of a minion that explodes: a share of its life (`FireBonusMin` of Minion
/// Instability).
fn life_explosion_damage(db: &dyn ModStore, cfg: &EvalConfig, setup: &SkillSetup) -> f64 {
    setup
        .data
        .get("selfFireExplosionLifeMultiplier")
        .map_or(0.0, |share| share * db.get_stat("Life", cfg))
}

pub(in crate::calc) fn inherent_damage(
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
    let armor = enemy_armor(env, &cfg);
    // Only a minion has another actor as the player (`CalcOffence.lua:833`).
    let player = env.db.state.actors.get("player");
    let player = player.copied().unwrap_or_else(|| env.db.as_dyn());
    Enemy {
        db: &env.enemy_db,
        config: &env.config,
        mitigates: env.mode.effective(),
        armor,
        physical_cap: constants.monster.maximum_physical_damage_reduction,
        neg_armor_bonus_cap: env.misc.neg_armor_dmg_bonus_cap,
        max_resist_base: env.misc.enemy_max_resist,
        resists_of_player: TYPES.map(|kind| {
            let flag = format!("Enemy{kind}ResistEqualToYours");
            let name = format!("{kind}Resist");
            if player.flag(&[&flag], &cfg) {
                player.state().stats.get(&name).copied()
            } else {
                env.party_member.shared_stat(&flag, &name)
            }
        }),
    }
}

/// Armor of the enemy against hits (`CalcOffence.lua:4451-4459`). An actor that can break armor
/// below zero can lower it to the negative of the configured armor, and fully broken armor is
/// that minimum. The minimum applies to this calculation only.
fn enemy_armor(env: &Env<'_>, cfg: &EvalConfig) -> f64 {
    if let Some(ModValue::Number(armor)) = env.enemy_db.override_val(&["Armour"], cfg) {
        return armor;
    }
    if !env.db.get_condition("CanArmourBreakBelowZero", cfg) {
        return env.enemy_db.combine(&["Armour"], cfg).max(0.0);
    }
    let configured = EvalConfig {
        source: Some("Config".to_owned()),
        ..EvalConfig::default()
    };
    let minimum = -env.enemy_db.sum(ModType::Base, &["Armour"], &configured);
    if env.enemy_db.get_condition("ArmourBrokenBelowZeroMax", cfg) {
        return minimum;
    }
    env.enemy_db.combine(&["Armour"], cfg).max(minimum)
}

/// Time of one use before the modifiers of speed (`baseTime`). `None` when the weapon cannot
/// attack.
pub(super) fn base_time(
    input: &SpeedInput<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> Option<f64> {
    let is_attack = is_weapon_attack(cfg);
    let extra_time = db.sum(ModType::Base, &["Speed"], cfg);
    Some(if let Some(time) = input.cast_time_override {
        time + if is_attack { 0.0 } else { extra_time }
    } else if is_attack {
        let multiplier = 1.0 + input.attack_multiplier / 100.0;
        let rate = input.weapon.map_or(UNARMED_ATTACK_RATE, |w| w.attack_rate) * multiplier;
        if rate <= 0.0 {
            return None;
        }
        let time = 1.0 / rate + input.additional_attack_time / multiplier + extra_time;
        let skill_time_factor = (1.0 + db.sum(ModType::Inc, &["SkillAttackTime"], cfg) / 100.0)
            * db.more(&["SkillAttackTime"], cfg);
        if skill_time_factor > 0.0 {
            time * skill_time_factor
        } else {
            time
        }
    } else {
        input.skill.cast_time.unwrap_or(1.0) + extra_time
    })
}

pub(super) fn speed(input: &SpeedInput<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let Some(base_time) = base_time(input, db, cfg) else {
        return 0.0;
    };
    let inc = db.sum(ModType::Inc, &["Speed"], cfg);
    let factor = round_to((1.0 + inc / 100.0) * db.more(&["Speed"], cfg), 2);
    let fixed_time = db.sum(ModType::Base, &["TotalAttackTime", "TotalCastTime"], cfg);
    if factor <= 0.0 {
        return 0.0;
    }
    let total_time = base_time / factor + fixed_time;
    if total_time < 0.0 {
        return 0.0;
    }
    // Some monsters have no attack time. Only the server tick and the cooldown limit their speed.
    let mut spd = 1.0 / total_time;
    if input.self_cast {
        spd *= input.action_speed;
    }
    if spd <= 0.0 {
        return 0.0;
    }
    if input.channeled {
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
        type_info: None,
        damage,
        crit_chance: crit,
        attack_rate: UNARMED_ATTACK_RATE,
        local_speed_inc: 0.0,
        range: 6.0,
        reload_time: None,
        accuracy: 0.0,
    }
}
