//! Default attacks of weapons.

use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use super::MainSkill;

/// Skill that a build without an active skill uses (`MeleeUnarmedPlayer` upstream).
pub(super) const DEFAULT_ATTACK: &str = "MeleeUnarmedPlayer";

fn default_attack_id(weapon_kind: Option<&str>, offhand_kind: Option<&str>) -> &'static str {
    let mace_offhand = matches!(offhand_kind, Some("One Hand Mace" | "Two Hand Mace"));
    match weapon_kind {
        Some("Bow") => "MeleeBowPlayer",
        Some("Crossbow") => "MeleeCrossbowPlayer",
        Some("Staff") => "MeleeQuarterstaffPlayer",
        Some("Spear") => match offhand_kind {
            Some(k) if k.contains("Buckler") => "MeleeSpearOffHandPlayer",
            _ => "MeleeSpearPlayer",
        },
        Some("One Hand Mace") => {
            if mace_offhand {
                "MeleeMaceMacePlayer"
            } else {
                "Melee1HMacePlayer"
            }
        }
        Some("Two Hand Mace") => {
            if mace_offhand {
                "MeleeMaceMacePlayer"
            } else {
                "Melee2HMacePlayer"
            }
        }
        _ => DEFAULT_ATTACK,
    }
}

/// Ids of the default attacks that a weapon pair grants. A weapon without its own default attack
/// grants none.
pub(super) fn weapon_attack_ids(
    weapon_kind: Option<&str>,
    offhand_kind: Option<&str>,
) -> impl Iterator<Item = &'static str> {
    let melee = default_attack_id(weapon_kind, offhand_kind);
    let thrown = (weapon_kind == Some("Spear")).then_some("SpearThrowPlayer");
    std::iter::once(melee)
        .filter(|id| *id != DEFAULT_ATTACK)
        .chain(thrown)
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

/// Returns the default attacks that the equipped weapon pair grants in addition to the skills of
/// the build.
pub(in crate::calc) fn weapon_default_attacks<'a>(
    data: &'a GameDataBundle,
    weapon_kind: Option<&str>,
    offhand_kind: Option<&str>,
    char_level: u32,
) -> impl Iterator<Item = MainSkill<'a>> {
    weapon_attack_ids(weapon_kind, offhand_kind)
        .filter_map(|id| data.skill_by_id(id))
        .map(move |skill| MainSkill {
            skill,
            gem: None,
            default_level: default_attack_level(skill, char_level),
            group_gems: &[],
            minion: None,
            granted_by_support: false,
        })
}

/// Returns the default attack for the equipped weapon pair (`CharacterMeleeSkills` upstream).
pub(in crate::calc) fn default_attack<'a>(
    data: &'a GameDataBundle,
    weapon_kind: Option<&str>,
    offhand_kind: Option<&str>,
    char_level: u32,
) -> Option<MainSkill<'a>> {
    let id = default_attack_id(weapon_kind, offhand_kind);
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
