//! Phrases at the start of a line (`preFlagList`).

mod hits;
mod minions;
mod skills;
mod subjects;

use super::super::parse::PartEntry;

pub(in crate::mod_parser) static PRE_FLAG_TABLES: &[&[PartEntry]] = &[
    hits::HITS,
    minions::MINIONS,
    skills::SKILLS,
    subjects::SUBJECTS,
];
