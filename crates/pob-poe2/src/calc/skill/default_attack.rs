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

pub(in crate::calc) fn granted_skill_level(skill: &SkillDef, char_level: u32) -> u32 {
    skill
        .levels
        .iter()
        .filter(|l| l.level <= 20 && l.level_requirement <= char_level)
        .map(|l| l.level)
        .max()
        .or_else(|| skill.levels.iter().map(|l| l.level).min())
        .unwrap_or(1)
}

/// Returns the default attacks that the equipped weapon pair grants in addition to the skills of
/// the build. A weapon without its own default attack grants none.
pub(in crate::calc) fn weapon_default_attacks<'a>(
    data: &'a GameDataBundle,
    weapon_kind: Option<&str>,
    offhand_kind: Option<&str>,
    char_level: u32,
) -> impl Iterator<Item = MainSkill<'a>> {
    let melee = default_attack_id(weapon_kind, offhand_kind);
    let thrown = (weapon_kind == Some("Spear")).then_some("SpearThrowPlayer");
    std::iter::once(melee)
        .filter(|id| *id != DEFAULT_ATTACK)
        .chain(thrown)
        .filter_map(|id| data.skill_by_id(id))
        .map(move |skill| MainSkill {
            skill,
            gem: None,
            default_level: granted_skill_level(skill, char_level),
            group_gems: &[],
            summon_types: None,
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
            (s, granted_skill_level(s, char_level))
        } else {
            (data.skill_by_id(DEFAULT_ATTACK)?, 1)
        };
    Some(MainSkill {
        skill,
        gem: None,
        default_level,
        group_gems: &[],
        summon_types: None,
        granted_by_support: false,
    })
}
