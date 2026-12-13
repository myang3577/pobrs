//! Default attacks of weapons, and the unarmed attack of a build without a main skill.

use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use super::MainSkill;

/// Skill that a build without an active skill uses (`MeleeUnarmedPlayer` upstream).
pub(super) const DEFAULT_ATTACK: &str = "MeleeUnarmedPlayer";

/// Default attacks of each pair of main-hand and off-hand class (`CharacterMeleeSkills.lua`).
/// Upstream has no gem for the other pairs, so they grant nothing (`Data.lua:1132-1139`).
const CHARACTER_MELEE_SKILLS: [(&str, &str, &str); 26] = [
    ("Bow", "Unarmed", "MeleeBowPlayer"),
    ("Crossbow", "Unarmed", "MeleeCrossbowPlayer"),
    ("Dagger", "Dagger", "MeleeDaggerDaggerPlayer"),
    ("One Hand Mace", "One Hand Mace", "MeleeMaceMacePlayer"),
    ("One Hand Mace", "Two Hand Mace", "MeleeMaceMacePlayer"),
    ("One Hand Mace", "Unarmed", "Melee1HMacePlayer"),
    ("One Hand Sword", "One Hand Sword", "MeleeSwordSwordPlayer"),
    ("One Hand Sword", "One Hand Sword", "ParrySwordPlayer"),
    ("One Hand Sword", "Two Hand Sword", "MeleeSwordSwordPlayer"),
    ("One Hand Sword", "Unarmed", "Melee1HSwordPlayer"),
    ("Spear", "Buckler", "MeleeSpearOffHandPlayer"),
    ("Spear", "Buckler", "SpearThrowPlayer"),
    ("Spear", "Unarmed", "MeleeSpearPlayer"),
    ("Spear", "Unarmed", "SpearThrowPlayer"),
    ("Two Hand Mace", "One Hand Mace", "MeleeMaceMacePlayer"),
    ("Two Hand Mace", "Two Hand Mace", "MeleeMaceMacePlayer"),
    ("Two Hand Mace", "Unarmed", "Melee2HMacePlayer"),
    ("Two Hand Sword", "One Hand Sword", "MeleeSwordSwordPlayer"),
    ("Two Hand Sword", "One Hand Sword", "ParrySwordPlayer"),
    ("Two Hand Sword", "Two Hand Sword", "MeleeSwordSwordPlayer"),
    ("Unarmed", "Dagger", "MeleeDaggerPlayer"),
    ("Unarmed", "One Hand Mace", "Melee1HMacePlayer"),
    ("Unarmed", "One Hand Sword", "Melee1HSwordPlayer"),
    ("Unarmed", "Two Hand Mace", "Melee1HMacePlayer"),
    ("Unarmed", "Two Hand Sword", "Melee1HSwordPlayer"),
    ("Warstaff", "Unarmed", "MeleeQuarterstaffPlayer"),
];

/// Ids of the default attacks that the classes of a main hand and an off hand grant
/// (`getCharacterMeleeSkillClass`, `CalcSetup.lua:707-716`).
pub(super) fn weapon_attack_ids(
    main_class: &str,
    off_class: &str,
) -> impl Iterator<Item = &'static str> {
    CHARACTER_MELEE_SKILLS
        .iter()
        .filter(move |(main, off, _)| *main == main_class && *off == off_class)
        .map(|(_, _, id)| *id)
}

/// Highest level up to `max_level` whose level requirement `meets` accepts. Some granted skills
/// only define higher levels, and have their lowest one (`getGrantedSkillLevel`).
pub(super) fn granted_skill_level(
    skill: &SkillDef,
    max_level: u32,
    meets: impl Fn(u32) -> bool,
) -> u32 {
    skill
        .levels
        .iter()
        .filter(|l| l.level <= max_level && meets(l.level_requirement))
        .map(|l| l.level)
        .max()
        .or_else(|| skill.levels.iter().map(|l| l.level).min())
        .unwrap_or(1)
}

pub(super) fn default_attack_level(skill: &SkillDef, char_level: u32) -> u32 {
    granted_skill_level(skill, 20, |requirement| requirement <= char_level)
}

/// The skill that upstream adds when the main group has no active skill: the unarmed attack at
/// level 1, also with a weapon (`CalcSetup.lua:2503-2515`).
pub(in crate::calc) fn unarmed_attack(data: &GameDataBundle) -> Option<MainSkill<'_>> {
    Some(MainSkill {
        skill: data.skill_by_id(DEFAULT_ATTACK)?,
        gem: None,
        default_level: 1,
        group_gems: &[],
        minion: None,
        granted_by_support: false,
    })
}

#[cfg(test)]
mod tests {
    use super::weapon_attack_ids;

    fn attacks(main: &str, off: &str) -> Vec<&'static str> {
        weapon_attack_ids(main, off).collect()
    }

    #[test]
    fn only_the_classes_of_both_hands_grant_a_default_attack() {
        assert_eq!(attacks("Warstaff", "Unarmed"), ["MeleeQuarterstaffPlayer"]);
        assert_eq!(
            attacks("Spear", "Buckler"),
            ["MeleeSpearOffHandPlayer", "SpearThrowPlayer"]
        );
        // A shield is not a weapon, so its hand is unarmed. A buckler is no hand for a mace.
        assert_eq!(attacks("One Hand Mace", "Unarmed"), ["Melee1HMacePlayer"]);
        assert_eq!(attacks("Two Hand Mace", "Buckler"), [] as [&str; 0]);
        assert_eq!(attacks("One Hand Sword", "Unarmed"), ["Melee1HSwordPlayer"]);
        assert_eq!(
            attacks("One Hand Sword", "One Hand Sword"),
            ["MeleeSwordSwordPlayer", "ParrySwordPlayer"]
        );
        assert_eq!(attacks("Dagger", "Dagger"), ["MeleeDaggerDaggerPlayer"]);
        assert_eq!(attacks("One Hand Axe", "Unarmed"), [] as [&str; 0]);
    }
}
