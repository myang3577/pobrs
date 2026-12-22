//! The minion that a skill summons and the skill that the minion uses
//! (`CalcActiveSkill.lua:928-960` and `1142-1211`).

use pob_core::build_xml::{BuildMeta, MinionChoice};
use pob_data_gen::game_data::{GameDataBundle, MinionDef, SkillDef, WeaponTypeDef};

use super::super::SkillSetup;
use crate::calc::setup::Env;

/// Skill of a minion that has no other skill.
const FALLBACK_SKILL: &str = "MeleeAtAnimationSpeed";

/// Minion types that the player raises: the specters and the tamed beasts of the build.
#[derive(Debug, Default)]
pub(in crate::calc) struct RaisedMinions {
    specters: Vec<String>,
    beasts: Vec<String>,
}

impl RaisedMinions {
    pub(in crate::calc) fn new(meta: &BuildMeta) -> Self {
        Self {
            specters: meta.specters.clone(),
            beasts: meta.beast_companions.clone(),
        }
    }
}

/// How the player gets a minion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::calc) enum Origin {
    /// The skill names the minion.
    Summoned,
    /// The minion is a specter of the build.
    Specter,
    /// The minion is a tamed beast of the build.
    Beast,
}

impl Origin {
    pub(in crate::calc) fn of(skill: &SkillDef) -> Self {
        if skill.name.starts_with("Spectre:") {
            Self::Specter
        } else if skill.name.starts_with("Companion:") {
            Self::Beast
        } else {
            Self::Summoned
        }
    }

    /// Whether the minion is a monster. Its damage comes from the monster damage table.
    pub(super) const fn is_monster(self) -> bool {
        matches!(self, Self::Specter | Self::Beast)
    }
}

/// A minion type that a skill summons.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct MinionKind<'a> {
    pub id: &'a str,
    pub def: &'a MinionDef,
    pub origin: Origin,
    /// The weapon type of the weapon of the minion (`data.weaponTypeInfo`).
    pub weapon_type: Option<&'a WeaponTypeDef>,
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
        Origin::Specter => &env.raised_minions.specters,
        Origin::Beast => &env.raised_minions.beasts,
    };
    ids.iter()
        .filter_map(|id| data.minions.get_key_value(id.as_str()))
        .map(|(id, def)| MinionKind {
            id,
            def,
            origin,
            weapon_type: def
                .weapon_type
                .as_ref()
                .and_then(|kind| data.weapon_type(kind)),
        })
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

/// The skill that a minion of `kind` uses. `setup` belongs to `summon`, the skill that summons the
/// minion.
pub(in crate::calc) fn minion_skill<'a>(
    kind: &MinionKind<'_>,
    summon: &SkillDef,
    setup: &SkillSetup,
    choice: Option<&MinionChoice>,
    data: &'a GameDataBundle,
) -> Option<MinionSkill<'a>> {
    let skills = minion_skills(kind, setup, data);
    let last = skills.len().checked_sub(1)?;
    let number = choice.and_then(|choice| choice.skill).unwrap_or(1).max(1);
    let index = usize::try_from(number - 1).map_or(last, |index| index.min(last));
    let skill = skills[index];
    Some(MinionSkill {
        skill,
        index,
        stat_set_index: stat_set_index(summon, (index, skill), choice),
    })
}

/// The index of the stat set that `choice` selects for the skill `skill` at `index` of the minion
/// of `summon`.
pub(in crate::calc) fn stat_set_index(
    summon: &SkillDef,
    (index, skill): (usize, &SkillDef),
    choice: Option<&MinionChoice>,
) -> usize {
    let saved = u32::try_from(index + 1)
        .ok()
        .and_then(|number| choice?.stat_set(&summon.id, number));
    super::super::stats::resolved_index(skill, saved)
}
