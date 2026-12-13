//! The minion that a skill summons and the skill that the minion uses
//! (`CalcActiveSkill.lua:928-960` and `1142-1211`).

use pob_core::build_xml::{BuildMeta, MinionChoice};
use pob_data_gen::game_data::{GameDataBundle, MinionDef, SkillDef};

use super::super::SkillSetup;
use crate::calc::setup::Env;

/// Skill of a minion that has no other skill.
const FALLBACK_SKILL: &str = "MeleeAtAnimationSpeed";

/// Minion types that the player raises: the spectres and the tamed beasts of the build.
#[derive(Debug, Default)]
pub(in crate::calc) struct RaisedMinions {
    spectres: Vec<String>,
    beasts: Vec<String>,
}

impl RaisedMinions {
    pub(in crate::calc) fn new(meta: &BuildMeta) -> Self {
        Self {
            spectres: meta.spectres.clone(),
            beasts: meta.beast_companions.clone(),
        }
    }
}

/// How the player gets a minion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::calc) enum Origin {
    /// The skill names the minion.
    Summoned,
    /// The minion is a spectre of the build.
    Spectre,
    /// The minion is a tamed beast of the build.
    Beast,
}

impl Origin {
    pub(in crate::calc) fn of(skill: &SkillDef) -> Self {
        if skill.name.starts_with("Spectre:") {
            Self::Spectre
        } else if skill.name.starts_with("Companion:") {
            Self::Beast
        } else {
            Self::Summoned
        }
    }

    /// Whether the minion is a monster. Its damage comes from the monster damage table.
    pub(super) const fn is_monster(self) -> bool {
        matches!(self, Self::Spectre | Self::Beast)
    }
}

/// A minion type that a skill summons.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct MinionKind<'a> {
    pub id: &'a str,
    pub def: &'a MinionDef,
    pub origin: Origin,
}

/// The minion types that `skill` can summon.
pub(in crate::calc) fn minion_kinds<'a>(
    env: &Env,
    skill: &SkillDef,
    data: &'a GameDataBundle,
) -> Vec<MinionKind<'a>> {
    let origin = Origin::of(skill);
    let ids = match origin {
        Origin::Summoned => &skill.minion_list,
        Origin::Spectre => &env.raised_minions.spectres,
        Origin::Beast => &env.raised_minions.beasts,
    };
    ids.iter()
        .filter_map(|id| data.minions.get_key_value(id.as_str()))
        .map(|(id, def)| MinionKind { id, def, origin })
        .collect()
}

/// The minion type that `skill` summons. `choice` selects one, or else the first type counts.
pub(in crate::calc) fn minion_kind<'a>(
    env: &Env,
    skill: &SkillDef,
    choice: Option<&MinionChoice>,
    data: &'a GameDataBundle,
) -> Option<MinionKind<'a>> {
    let mut kinds = minion_kinds(env, skill, data).into_iter();
    let first = kinds.next()?;
    let chosen = choice.and_then(|choice| choice.minion.as_deref());
    if chosen == Some(first.id) {
        return Some(first);
    }
    Some(kinds.find(|kind| Some(kind.id) == chosen).unwrap_or(first))
}

/// A skill of a minion.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct MinionSkill<'a> {
    pub skill: &'a SkillDef,
    /// Index of the skill in the skills of the minion.
    pub index: usize,
    pub stat_set_index: usize,
}

/// The skills of a minion of `kind`. `setup` belongs to the skill that summons the minion, and can
/// give the minion more skills.
pub(in crate::calc) fn minion_skills<'a>(
    kind: &MinionKind<'_>,
    setup: &SkillSetup,
    data: &'a GameDataBundle,
) -> Vec<&'a SkillDef> {
    let mut skills: Vec<&SkillDef> = kind
        .def
        .skill_list
        .iter()
        .chain(&setup.extra_minion_skills)
        .filter_map(|id| data.skill_by_id(id))
        .collect();
    if skills.is_empty() {
        skills.extend(data.skill_by_id(FALLBACK_SKILL));
    }
    skills
}

/// The skills of a minion of `kind`, with the stat sets that `choice` selects
/// (`minion.activeSkillList`). `setup` belongs to `summon`, the skill that summons the minion.
pub(in crate::calc) fn active_minion_skills<'a>(
    kind: &MinionKind<'_>,
    summon: &SkillDef,
    setup: &SkillSetup,
    choice: Option<&MinionChoice>,
    data: &'a GameDataBundle,
) -> Vec<MinionSkill<'a>> {
    let skills = minion_skills(kind, setup, data);
    skills
        .into_iter()
        .enumerate()
        .map(|(index, skill)| {
            let stat_set = u32::try_from(index + 1)
                .ok()
                .and_then(|number| choice?.stat_set(&summon.id, number))
                .and_then(|set| usize::try_from(set.checked_sub(1)?).ok())
                .filter(|set| *set < skill.stat_sets.len());
            MinionSkill {
                skill,
                index,
                stat_set_index: stat_set.unwrap_or(0),
            }
        })
        .collect()
}

/// The skill that a minion of `kind` uses. `setup` belongs to `summon`, the skill that summons the
/// minion.
pub(in crate::calc) fn minion_skill<'a>(
    kind: &MinionKind<'_>,
    summon: &SkillDef,
    setup: &SkillSetup,
    choice: Option<&MinionChoice>,
    data: &'a GameDataBundle,
) -> Option<MinionSkill<'a>> {
    let skills = active_minion_skills(kind, summon, setup, choice, data);
    let last = skills.len().checked_sub(1)?;
    let number = choice.and_then(|choice| choice.skill).unwrap_or(1).max(1);
    let index = usize::try_from(number - 1).map_or(last, |index| index.min(last));
    skills.get(index).copied()
}
