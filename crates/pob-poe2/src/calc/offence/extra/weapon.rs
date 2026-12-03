//! Weapon compatibility of active skills (`CalcActiveSkill.lua:532-566`, `skillFlags.disable`).

use std::collections::BTreeSet;

use crate::calc::setup::Env;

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
