//! The skills that modifier lines name (`grantedExtraSkill`, `ModParser.lua:2274-2301`).

use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillDef, SkillOrigin};

fn is_triggered_version(skill: &SkillDef) -> bool {
    !skill.is_support && skill.skill_types.iter().any(|t| t == "InbuiltTrigger")
}

/// The gems with the name `name`, which is in lower case, and their skills.
fn skills_named<'a>(
    data: &'a GameDataBundle,
    name: &str,
) -> impl DoubleEndedIterator<Item = (&'a GemDef, &'a SkillDef)> {
    data.gems.iter().filter_map(move |gem| {
        data.skill_for_gem(gem)
            .filter(|skill| {
                gem.name.eq_ignore_ascii_case(name) || skill.name.eq_ignore_ascii_case(name)
            })
            .map(|skill| (gem, skill))
    })
}

/// The skill without a gem that only items grant, if exactly one has the name `name`.
fn item_skill_named<'a>(data: &'a GameDataBundle, name: &str) -> Option<&'a SkillDef> {
    let mut skills = data.skills.iter().filter(|skill| {
        skill.origin == SkillOrigin::Item
            && !skill.is_support
            && skill.name.eq_ignore_ascii_case(name)
    });
    let skill = skills.next()?;
    skills.next().is_none().then_some(skill)
}

/// The version of the skill `name` that an item triggers itself.
pub(super) fn triggered_version_named<'a>(
    data: &'a GameDataBundle,
    name: &str,
) -> Option<&'a SkillDef> {
    skills_named(data, name)
        .map(|(_, skill)| skill)
        .find(|skill| is_triggered_version(skill))
}

/// The skill that `Grants Skill: <name>` grants. A support and a triggered version can have the
/// name of another skill. A line never grants a support: the name is then that of an item skill.
pub(in crate::calc) fn skill_named<'a>(
    data: &'a GameDataBundle,
    name: &str,
) -> Option<&'a SkillDef> {
    let (gem, skill) = skills_named(data, name)
        .rfind(|(_, skill)| !skill.is_support && !is_triggered_version(skill))
        .or_else(|| skills_named(data, name).next())?;
    if skill.is_support {
        let effect = gem.secondary_effect_name.as_deref().unwrap_or(&gem.name);
        return item_skill_named(data, effect);
    }
    Some(skill)
}
