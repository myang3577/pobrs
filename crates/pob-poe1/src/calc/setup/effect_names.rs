//! Skills and supports that modifier lines name (`gemIdLookup` and `extraSupport` in
//! `ModParser.lua`).

use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillDef};

/// Effects whose name in a line is not their own name.
const OTHER_NAMES: [(&str, &str); 2] = [
    (
        "power charge on critical strike",
        "SupportPowerChargeOnCritical",
    ),
    ("snipe support", "ChannelledSnipeSupport"),
];

fn is_effect_of(gem: &GemDef, skill: &SkillDef) -> bool {
    gem.granted_effect_id == skill.id
        || gem.secondary_granted_effect_id.as_deref() == Some(skill.id.as_str())
}

/// The effect with the display name `name`, in any case. Minions can have skills with the same
/// name.
pub(in crate::calc) fn effect_named<'a>(
    data: &'a GameDataBundle,
    name: &str,
) -> Option<&'a SkillDef> {
    if let Some((_, id)) = OTHER_NAMES
        .iter()
        .find(|(other, _)| name.eq_ignore_ascii_case(other))
    {
        return data.skill_by_id(id);
    }
    let named: Vec<&SkillDef> = data
        .skills
        .iter()
        .filter(|skill| skill.name.eq_ignore_ascii_case(name))
        .collect();
    let of_gem = |skill: &&&SkillDef| data.gems.iter().any(|gem| is_effect_of(gem, skill));
    let of_minion = |skill: &SkillDef| {
        data.minions
            .values()
            .any(|minion| minion.skill_list.contains(&skill.id))
    };
    named
        .iter()
        .rfind(of_gem)
        .or_else(|| named.iter().rfind(|skill| !of_minion(skill)))
        .or(named.last())
        .copied()
}

/// The support gem with the effect `skill`, or with its name.
fn support_gem<'a>(data: &'a GameDataBundle, skill: &SkillDef) -> Option<&'a GemDef> {
    data.gems
        .iter()
        .find(|gem| gem.is_support && gem.name.eq_ignore_ascii_case(&skill.name))
}

/// The effects of the support that a line names. A support gem can also grant a skill.
pub(in crate::calc) fn support_effects<'a>(
    data: &'a GameDataBundle,
    name: &str,
) -> Vec<&'a SkillDef> {
    let lower = name.trim().to_lowercase();
    let skill = effect_named(data, &lower)
        .or_else(|| effect_named(data, lower.strip_prefix("increased ")?))
        .or_else(|| effect_named(data, lower.strip_suffix(" support")?));
    let Some(skill) = skill else {
        return Vec::new();
    };
    let effects = match support_gem(data, skill) {
        Some(gem) => [
            data.skill_for_gem(gem),
            gem.secondary_granted_effect_id
                .as_deref()
                .and_then(|id| data.skill_by_id(id)),
        ],
        None => [support_version(data, skill), None],
    };
    effects.into_iter().flatten().collect()
}

/// The effect itself, or the support with the same name as the active skill.
pub(in crate::calc) fn support_version<'a>(
    data: &'a GameDataBundle,
    skill: &'a SkillDef,
) -> Option<&'a SkillDef> {
    if skill.is_support {
        return Some(skill);
    }
    data.skill_by_id(&format!("Support{}", skill.id))
}
