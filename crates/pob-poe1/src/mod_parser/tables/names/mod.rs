//! Stat names (`modNameList`).

mod ailments;
mod avoidance;
mod damage;
mod damage_taken;
mod defenses;
mod effects;
mod items;
mod recovery;
mod resources;
mod skills;

use super::super::part::{Part, part};
use super::super::scan::Entry;

/// What a stat name stands for.
pub(in crate::mod_parser) struct Name {
    pub(in crate::mod_parser) stats: &'static [&'static str],
    part: Option<fn() -> Part>,
}

impl Name {
    /// Flags and tags that the name adds.
    pub(in crate::mod_parser) fn part(&self) -> Part {
        self.part.map_or_else(part, |build| build())
    }
}

type NameEntry = Entry<Name>;

const fn name(text: &'static str, stats: &'static [&'static str]) -> NameEntry {
    (text, Name { stats, part: None })
}

const fn name_with(
    text: &'static str,
    stats: &'static [&'static str],
    part: fn() -> Part,
) -> NameEntry {
    let part = Some(part);
    (text, Name { stats, part })
}

pub(in crate::mod_parser) static NAME_TABLES: &[&[NameEntry]] = &[
    ailments::AILMENTS_NAMES,
    avoidance::AVOIDANCE_NAMES,
    damage::DAMAGE_NAMES,
    damage_taken::DAMAGE_TAKEN_NAMES,
    defenses::DEFENSES_NAMES,
    effects::EFFECTS_NAMES,
    items::ITEMS_NAMES,
    recovery::RECOVERY_NAMES,
    resources::RESOURCES_NAMES,
    skills::SKILLS_NAMES,
];
