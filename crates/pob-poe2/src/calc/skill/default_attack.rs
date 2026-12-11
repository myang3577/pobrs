//! Default attacks of weapons.

use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use super::MainSkill;

/// Skill that a build without an active skill uses (`MeleeUnarmedPlayer` upstream).
pub(super) const DEFAULT_ATTACK: &str = "MeleeUnarmedPlayer";

fn default_attack_id<'a>(
    weapon_kind: Option<&str>,
    offhand_kind: impl Fn() -> Option<&'a str>,
) -> &'static str {
    let has_two_maces = || matches!(offhand_kind(), Some("One Hand Mace" | "Two Hand Mace"));
    match weapon_kind {
        Some("Bow") => "MeleeBowPlayer",
        Some("Crossbow") => "MeleeCrossbowPlayer",
        Some("Staff") => "MeleeQuarterstaffPlayer",
        Some("Spear") => match offhand_kind() {
            Some(k) if k.contains("Buckler") => "MeleeSpearOffHandPlayer",
            _ => "MeleeSpearPlayer",
        },
        Some("One Hand Mace" | "Two Hand Mace") if has_two_maces() => "MeleeMaceMacePlayer",
        Some("One Hand Mace") => "Melee1HMacePlayer",
        Some("Two Hand Mace") => "Melee2HMacePlayer",
        _ => DEFAULT_ATTACK,
    }
}

/// Default attacks of each pair of main-hand and off-hand class (`CharacterMeleeSkills.lua`).
/// Upstream has no gem for the other pairs, so they grant nothing (`Data.lua:1117-1125`).
const CHARACTER_MELEE_SKILLS: [(&str, &str, &str); 15] = [
    ("Bow", "Unarmed", "MeleeBowPlayer"),
    ("Crossbow", "Unarmed", "MeleeCrossbowPlayer"),
    ("One Hand Mace", "One Hand Mace", "MeleeMaceMacePlayer"),
    ("One Hand Mace", "Two Hand Mace", "MeleeMaceMacePlayer"),
    ("One Hand Mace", "Unarmed", "Melee1HMacePlayer"),
    ("Spear", "Buckler", "MeleeSpearOffHandPlayer"),
    ("Spear", "Buckler", "SpearThrowPlayer"),
    ("Spear", "Unarmed", "MeleeSpearPlayer"),
    ("Spear", "Unarmed", "SpearThrowPlayer"),
    ("Two Hand Mace", "One Hand Mace", "MeleeMaceMacePlayer"),
    ("Two Hand Mace", "Two Hand Mace", "MeleeMaceMacePlayer"),
    ("Two Hand Mace", "Unarmed", "Melee2HMacePlayer"),
    ("Unarmed", "One Hand Mace", "Melee1HMacePlayer"),
    ("Unarmed", "Two Hand Mace", "Melee1HMacePlayer"),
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

/// Returns the default attack for the equipped weapon pair (`CharacterMeleeSkills` upstream).
pub(in crate::calc) fn default_attack<'a>(
    data: &'a GameDataBundle,
    weapon_kind: Option<&str>,
    offhand_kind: Option<&str>,
    char_level: u32,
) -> Option<MainSkill<'a>> {
    let id = default_attack_id(weapon_kind, || offhand_kind);
    let (skill, default_level) =
        if let Some(s) = data.skill_by_id(id).filter(|_| id != DEFAULT_ATTACK) {
            (s, default_attack_level(s, char_level))
        } else {
            (data.skill_by_id(DEFAULT_ATTACK)?, 1)
        };
    Some(MainSkill {
        skill,
        gem: None,
        default_level,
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
        assert_eq!(attacks("One Hand Sword", "Unarmed"), [] as [&str; 0]);
    }
}
