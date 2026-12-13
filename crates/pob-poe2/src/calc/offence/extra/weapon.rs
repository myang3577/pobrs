//! Weapon compatibility of active skills (`CalcActiveSkill.lua:513-559`, `skillFlags.disable`).

use pob_core::mod_db::{EvalConfig, ModStore};

use crate::calc::buffs::skill_cfg;
use crate::calc::items::Weapon;
use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;
use pob_data_gen::game_data::{SkillDef, SkillLevelDef};

/// Weapon type of an unarmed hand. Items without weapon damage, such as wands and sceptres, leave
/// the hand unarmed.
const UNARMED: &str = "None";

/// Whether a skill can use a weapon type. `as_though` is the type that an unarmed character
/// attacks as though using.
fn accepts(skill: &SkillDef, kind: &str, as_though: Option<&str>) -> bool {
    let types = &skill.weapon_types;
    types.is_empty()
        || [Some(kind), as_though]
            .iter()
            .flatten()
            .any(|kind| types.iter().any(|t| t == kind))
}

/// The weapon type that a character with empty hands attacks as though using.
fn unarmed_as_though(env: &Env) -> Option<&'static str> {
    if env.gear.weapon.is_some() || env.gear.offhand.is_some() {
        None
    } else if env.applied_keystones.contains("Hollow Palm Technique") {
        Some("Staff")
    } else {
        env.db
            .flag(&["CanAttackAsOneHandMaceUnarmed"], &EvalConfig::default())
            .then_some("One Hand Mace")
    }
}

/// Whether a grenade attack of the player uses any martial weapon in the main hand, and only the
/// main hand, as Trarthan Ingenuity gives (`CalcActiveSkill.lua:521-552`).
pub(in crate::calc) fn uses_main_hand_martial_weapon(setup: &SkillSetup, env: &Env) -> bool {
    !env.is_minion
        && setup.types.contains("Grenade")
        && setup.types.contains("Attack")
        && env.db.flag(
            &["GrenadesUseMainHandMartialWeapon"],
            &EvalConfig::default(),
        )
}

/// True when the equipped weapons and shield cannot use the skill, so upstream disables it.
pub(in crate::calc) fn weapon_disabled(skill: &SkillDef, setup: &SkillSetup, env: &Env) -> bool {
    let has_type = |name: &str| setup.types.contains(name);
    let shield_attack = setup.skill_flags.contains("shieldAttack");
    if (shield_attack || has_type("RequiresShield")) && !env.gear.has_shield {
        return true;
    }
    if shield_attack {
        return false;
    }
    if uses_main_hand_martial_weapon(setup, env) {
        return env.gear.weapon.is_none();
    }
    let as_though = unarmed_as_though(env);
    let main_hand = env
        .gear
        .weapon
        .as_ref()
        .map_or(UNARMED, |w| w.kind.as_str());
    if !accepts(skill, main_hand, as_though) {
        return true;
    }
    if has_type("MainHandOnly") || setup.skill_flags.contains("forceMainHand") {
        return false;
    }
    match &env.gear.offhand {
        Some(offhand) => {
            !accepts(skill, &offhand.kind, None)
                || has_type("DualWieldRequiresDifferentTypes") && offhand.kind == main_hand
        }
        None => has_type("DualWieldOnly"),
    }
}

/// Whether the player cannot use the skill: its weapons do not fit, or a modifier disables the
/// skill (`CalcActiveSkill.lua:726`).
pub(in crate::calc) fn skill_disabled(skill: &SkillDef, setup: &SkillSetup, env: &Env) -> bool {
    let cfg = skill_cfg(skill, &setup.types);
    let flag = |name: &str| env.db.flag(&[name], &cfg);
    weapon_disabled(skill, setup, env) || flag("DisableSkill") && !flag("EnableSkill")
}

/// Removes what a disabled skill gives: upstream wipes its flags, except `disable`, and returns
/// before it adds the modifiers of the skill and its supports (`CalcActiveSkill.lua:731-743`).
pub(in crate::calc) fn disable_setup(setup: &mut SkillSetup) {
    setup.mods.clear();
    setup.scaled_mods.clear();
    setup.global_mods.clear();
    setup.minion_mods.clear();
    setup.skill_flags = std::iter::once("disable".to_owned()).collect();
}

/// Attack rate of a shield attack without a level `attackTime`. A shield has no attack rate, so
/// the attack takes one second (`CalcOffence.lua:3034`).
const DEFAULT_SHIELD_ATTACK_RATE: f64 = 1.0;

pub(in crate::calc::offence) fn shield_weapon(
    setup: &SkillSetup,
    level_def: Option<&SkillLevelDef>,
    skill_crit_chance: Option<f64>,
) -> Weapon {
    let damage = ["Physical", "Fire", "Cold", "Lightning", "Chaos"]
        .into_iter()
        .map(|kind| {
            let min = setup
                .data
                .get(&format!("setOffHand{kind}Min"))
                .copied()
                .unwrap_or(0.0);
            let max = setup
                .data
                .get(&format!("setOffHand{kind}Max"))
                .copied()
                .unwrap_or(0.0);
            (min, max)
        })
        .collect();
    let crit_chance = setup
        .data
        .get("setOffHandBaseCritChance")
        .copied()
        .or_else(|| setup.data.get("CritChance").copied())
        .or(skill_crit_chance)
        .unwrap_or(0.0);
    let attack_rate = level_def
        .and_then(|l| l.attack_time)
        .filter(|ms| *ms > 0.0)
        .map_or(DEFAULT_SHIELD_ATTACK_RATE, |ms| 1000.0 / ms);
    Weapon {
        kind: "None".to_owned(),
        damage,
        crit_chance,
        attack_rate,
        local_speed_inc: 0.0,
        range: 0.0,
        reload_time: None,
        accuracy: 0.0,
    }
}
