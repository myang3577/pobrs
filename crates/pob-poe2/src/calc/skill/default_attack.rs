//! Default attacks of weapons, and the unarmed attack of a build without a main skill.

use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use super::MainSkill;

/// Skill that a build without an active skill uses (`MeleeUnarmedPlayer` upstream).
pub(super) const DEFAULT_ATTACK: &str = "MeleeUnarmedPlayer";

/// Ids of the default attacks that the classes of a main hand and an off hand grant
/// (`CharacterMeleeSkills.lua`, `CalcSetup.lua:707-716, 1915-1916`). Falls back to
/// `(main_class, "Any")` when no exact off-hand entry exists, and never falls back to a main hand
/// of `"Any"`.
pub(super) fn weapon_attack_ids<'a>(
    data: &'a GameDataBundle,
    main_class: &str,
    off_class: &str,
) -> &'a [String] {
    if main_class == "Any" {
        return &[];
    }
    let Some(off_hands) = data.character_melee_skills.get(main_class) else {
        return &[];
    };
    off_hands
        .get(off_class)
        .or_else(|| off_hands.get("Any"))
        .map_or(&[], Vec::as_slice)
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
        from_item: false,
        use_default_curse_stats: false,
    })
}

#[cfg(test)]
mod tests {
    use pob_data_gen::game_data::GameDataBundle;
    use serde_json::json;

    use super::weapon_attack_ids;

    fn bundle() -> Result<GameDataBundle, serde_json::Error> {
        serde_json::from_value(pob_fixtures::complete_game_data(json!({
            "game": "poe2",
            "upstream_commit": "test",
        })))
    }

    #[test]
    fn weapon_attack_lookup_uses_exact_pair_then_any_offhand_never_any_main_hand()
    -> Result<(), serde_json::Error> {
        let data = bundle()?;
        let attacks = |main: &str, off: &str| -> Vec<&str> {
            weapon_attack_ids(&data, main, off)
                .iter()
                .map(String::as_str)
                .collect()
        };
        assert_eq!(attacks("Dagger", "Unarmed"), ["MeleeDaggerPlayer"]);
        assert_eq!(attacks("Two Hand Sword", "Unarmed"), ["Melee2HSwordPlayer"]);
        assert_eq!(attacks("Bow", "Unarmed"), ["MeleeBowPlayer"]);
        assert_eq!(
            attacks("One Hand Sword", "Buckler"),
            ["MeleeSwordShieldPlayer"]
        );
        // Exact off-hand entries take precedence over `"Any"`.
        assert_eq!(attacks("One Hand Sword", "Unarmed"), ["Melee1HSwordPlayer"]);
        assert_eq!(
            attacks("One Hand Sword", "One Hand Sword"),
            ["MeleeSwordSwordPlayer", "ParrySwordPlayer"]
        );
        assert_eq!(attacks("Dagger", "Dagger"), ["MeleeDaggerDaggerPlayer"]);
        assert_eq!(
            attacks("Spear", "Unarmed"),
            ["MeleeSpearPlayer", "SpearThrowPlayer"]
        );
        assert_eq!(
            attacks("Spear", "Buckler"),
            ["MeleeSpearOffHandPlayer", "SpearThrowPlayer"]
        );
        assert_eq!(attacks("Warstaff", "Unarmed"), ["MeleeQuarterstaffPlayer"]);
        assert_eq!(attacks("One Hand Mace", "Unarmed"), ["Melee1HMacePlayer"]);
        // Never fall back to a main hand of `"Any"` (shields/bucklers grant skills via implicits).
        assert_eq!(attacks("Unarmed", "Buckler"), [] as [&str; 0]);
        assert_eq!(attacks("Any", "Buckler"), [] as [&str; 0]);
        assert_eq!(attacks("One Hand Axe", "Unarmed"), [] as [&str; 0]);
        Ok(())
    }
}
