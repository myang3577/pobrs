//! Weapon compatibility of active skills (`CalcActiveSkill.lua:513-559`, `skillFlags.disable`).

use pob_core::mod_db::{EvalConfig, ModStore};

use crate::calc::buffs::skill_cfg;
use crate::calc::items::Weapon;
use crate::calc::setup::{Env, HOLLOW_PALM_TECHNIQUE_ID};
use crate::calc::skill::SkillSetup;
use pob_data_gen::game_data::{SkillDef, SkillLevelDef};

/// Weapon type of an unarmed hand. Items without weapon damage, such as wands and scepters, leave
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
    } else if env.applied_keystones.contains(&HOLLOW_PALM_TECHNIQUE_ID) {
        Some("Quarterstaff")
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

/// Why the equipped weapons and shield cannot use the skill, so upstream disables it
/// (`disableReason`). `None` when the skill can use them. A later reason replaces an earlier one
/// as upstream sets them (`CalcActiveSkill.lua:517-590`).
pub(in crate::calc) fn weapon_disable_reason(
    skill: &SkillDef,
    setup: &SkillSetup,
    env: &Env,
) -> Option<&'static str> {
    let has_type = |name: &str| setup.types.contains(name);
    let shield_attack = setup.skill_flags.contains("shieldAttack");
    let mut reason = ((shield_attack || has_type("RequiresShield")) && !env.gear.has_shield)
        .then_some("This skill requires a Shield");
    if shield_attack {
        return reason;
    }
    // The weapon types of a shield skill name its shields, which the check above covers.
    let accepts = |kind, as_though| has_type("RequiresShield") || accepts(skill, kind, as_though);
    let main_hand_unusable = Some("Main Hand weapon is not usable with this skill");
    if uses_main_hand_martial_weapon(setup, env) {
        return if env.gear.weapon.is_none() {
            main_hand_unusable
        } else {
            reason
        };
    }
    let as_though = unarmed_as_though(env);
    let main_hand = env
        .gear
        .weapon
        .as_ref()
        .map_or(UNARMED, |w| w.kind.as_str());
    if !accepts(main_hand, as_though) {
        reason = main_hand_unusable;
    }
    if has_type("MainHandOnly") || setup.skill_flags.contains("forceMainHand") {
        return reason;
    }
    let off_hand_unusable = "Off Hand weapon is not usable with this skill";
    match &env.gear.offhand {
        Some(offhand) if !accepts(&offhand.kind, None) => reason.or(Some(off_hand_unusable)),
        Some(offhand)
            if has_type("DualWieldRequiresDifferentTypes") && offhand.kind == main_hand =>
        {
            reason.or(Some("Weapon Types Need to be Different"))
        }
        None if has_type("DualWieldOnly") => reason.or(Some(off_hand_unusable)),
        _ => reason,
    }
}

/// Why the player cannot use the skill: its weapons do not fit, or a modifier disables the
/// skill (`CalcActiveSkill.lua:750`). `None` when the skill can be used.
pub(in crate::calc) fn skill_disable_reason(
    skill: &SkillDef,
    setup: &SkillSetup,
    env: &Env,
) -> Option<&'static str> {
    let cfg = skill_cfg(skill, &setup.types);
    let flag = |name: &str| env.db.flag(&[name], &cfg);
    if flag("DisableSkill") && !flag("EnableSkill") {
        return Some("Skills of this type are disabled");
    }
    weapon_disable_reason(skill, setup, env)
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

pub(in crate::calc::offense) fn shield_weapon(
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
        type_info: None,
        damage,
        crit_chance,
        attack_rate,
        local_speed_inc: 0.0,
        range: 0.0,
        reload_time: None,
        accuracy: 0.0,
    }
}
