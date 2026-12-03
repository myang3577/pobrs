//! Per-skill `statMap` entries of the upstream skill data (`Data/Skills/*.lua`). The game data
//! export holds the shared `SkillStatMap` only, so this table adds the entries that a skill
//! defines for itself: skill id, stat id, modifier name and type, fixed value, mod flags, and
//! keyword flags, separated by `|`. An empty value takes the scaled stat value.

use pob_core::mod_db::{KeywordFlags, Mod, ModFlags, ModType};

/// Table text.
const TABLE: &str = include_str!("../../data/skill_stat_map.txt");

/// One modifier of a per-skill `statMap` entry.
pub(super) struct Entry<'a> {
    name: &'a str,
    mod_type: ModType,
    value: Option<f64>,
    flags: u64,
    keyword_flags: u64,
}

impl Entry<'_> {
    /// Creates the modifier for a stat value.
    pub(super) fn to_mod(&self, stat_value: f64, source: &str) -> Mod {
        let mut m = Mod::number(self.name, self.mod_type, self.value.unwrap_or(stat_value))
            .with_source(source);
        m.flags = ModFlags::from_bits(self.flags);
        m.keyword_flags = KeywordFlags::from_bits(self.keyword_flags);
        m
    }
}

fn parse_type(text: &str) -> Option<ModType> {
    Some(match text {
        "BASE" => ModType::Base,
        "INC" => ModType::Inc,
        "MORE" => ModType::More,
        "FLAG" => ModType::Flag,
        "OVERRIDE" => ModType::Override,
        _ => return None,
    })
}

/// Returns the entries of `stat` in the skill `skill_id`.
pub(super) fn entries(skill_id: &str, stat: &str) -> Vec<Entry<'static>> {
    TABLE
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('|');
            if parts.next()? != skill_id || parts.next()? != stat {
                return None;
            }
            let name = parts.next()?;
            let mod_type = parse_type(parts.next()?)?;
            let value = parts.next()?.parse().ok();
            let flags = parts.next()?.parse().ok()?;
            let keyword_flags = parts.next()?.parse().ok()?;
            Some(Entry {
                name,
                mod_type,
                value,
                flags,
                keyword_flags,
            })
        })
        .collect()
}
