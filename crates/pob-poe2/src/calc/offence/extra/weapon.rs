//! Weapon compatibility of active skills (`CalcActiveSkill.lua:532-566`, `skillFlags.disable`).

use std::collections::BTreeSet;

use crate::calc::items::Weapon;
use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;
use pob_data_gen::game_data::SkillLevelDef;

/// Weapon types of the skills that accept every martial weapon (no unarmed, wand, or sceptre).
const MARTIAL: &[&str] = &[
    "Bow",
    "Claw",
    "Crossbow",
    "Dagger",
    "Flail",
    "One Hand Axe",
    "One Hand Mace",
    "One Hand Sword",
    "Spear",
    "Staff",
    "Talisman",
    "Two Hand Axe",
    "Two Hand Mace",
    "Two Hand Sword",
];

const MELEE: &[&str] = &[
    "Claw",
    "Dagger",
    "Flail",
    "One Hand Axe",
    "One Hand Mace",
    "One Hand Sword",
    "Spear",
    "Staff",
    "Talisman",
    "Two Hand Axe",
    "Two Hand Mace",
    "Two Hand Sword",
];

/// `weaponTypes` of the player skills that restrict the weapon. The game data export does not
/// carry this field, so the table mirrors `Data/Skills/*.lua`.
const SKILL_WEAPONS: &[(&str, &[&str])] = &[
    ("HeraldOfThunderPlayer", MARTIAL),
    ("HeraldOfIcePlayer", MARTIAL),
    ("HeraldOfAshPlayer", MARTIAL),
    ("HeraldOfBloodPlayer", MARTIAL),
    ("HeraldOfPlaguePlayer", MARTIAL),
    ("WindDancerPlayer", MARTIAL),
    ("ArchonOfChayulaPlayer", MARTIAL),
    ("RainOfBladesPlayer", MARTIAL),
    ("HollowFocusPlayer", MELEE),
    ("BarragePlayer", &["Bow", "Spear"]),
    ("IceTippedArrowsPlayer", &["Bow", "Spear"]),
    ("ToxicDomainPlayer", &["Bow", "Crossbow", "Spear"]),
    ("ManifestWeaponPlayer", MELEE),
    ("ChargedStaffPlayer", &["Staff"]),
    ("MantraOfDestructionPlayer", &["Staff"]),
    ("StaggeringPalmPlayer", &["Staff"]),
    ("CracklingPalmPlayer", &["None"]),
    ("GelidPalmPlayer", &["None"]),
    ("EmergencyReloadPlayer", &["Crossbow"]),
    ("ShardScavengerPlayer", &["Crossbow"]),
    ("WyvernRendPlayer", &["Talisman"]),
    ("WolfArcticHowlPlayer", &["Talisman"]),
    ("WolfLunarBlessingPlayer", &["Talisman"]),
    ("SavageFuryActivePlayer", &["Talisman"]),
    ("WalkingCalamityPlayer", &["Talisman"]),
];

/// True when the equipped main hand cannot use the skill, so upstream disables it.
pub(in crate::calc::offence) fn weapon_disabled(
    skill_id: &str,
    types: &BTreeSet<String>,
    env: &Env,
) -> bool {
    if types.contains("NonWeaponAttack") {
        return false;
    }
    let Some((_, allowed)) = SKILL_WEAPONS.iter().find(|(id, _)| *id == skill_id) else {
        return false;
    };
    let kind = env.gear.weapon.as_ref().map_or("None", |w| w.kind.as_str());
    !allowed.contains(&kind)
}

/// Attack rate of a shield attack without a level `attackTime`.
const DEFAULT_SHIELD_ATTACK_RATE: f64 = 1.2;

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
        range: 0.0,
        reload_time: None,
        accuracy: 0.0,
    }
}
