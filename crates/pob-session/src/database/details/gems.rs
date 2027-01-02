//! The details of a gem: its tooltip, its levels, and the gems that go with it.

use pob_build::{GameData, GemPick, GemTooltip, gem_supports, gem_tooltip};
use pob_format::localize_number;

use super::{
    DetailSection, EntryCard, EntryDetails, GemCard, MinionStats, gem_levels, minions, quality,
};
use crate::SessionError;
use crate::database::DatabaseCategory;
use crate::database::entries::gem_options;

/// The tooltip and the minions at the same gem level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GemPreview {
    /// The gem at the selected level and quality.
    pub tooltip: GemTooltip,
    /// The base stats and skills of each minion.
    pub minions: Vec<MinionStats>,
}

impl GemPreview {
    pub(in crate::database) fn read(
        data: &GameData,
        pick: &GemPick<'_>,
        level: u32,
        quality: u32,
    ) -> Result<Self, SessionError> {
        let tooltip = gem_tooltip(data, pick, level, quality)?;
        let minions = tooltip
            .gem_id
            .as_deref()
            .map_or_else(Vec::new, |id| minions::describe(data, id, level, quality));
        Ok(Self { tooltip, minions })
    }
}

pub(super) fn gem(game_data: &GameData, key: &str) -> Result<Option<EntryDetails>, SessionError> {
    let data = &game_data.data;
    let options = gem_options(game_data);
    let Some(option) = options.iter().find(|gem| gem.gem_id == key) else {
        return Ok(None);
    };
    let pick = GemPick {
        name: &option.name,
        gem_id: Some(&option.gem_id),
        skill_id: Some(&option.skill_id),
    };
    let preview = GemPreview::read(game_data, &pick, option.default_level, 0)?;
    let skill = data.skill_by_id(&option.skill_id);
    let max_level = skill
        .and_then(|skill| skill.levels.last())
        .map_or(option.default_level, |row| row.level);

    let gem = data.gem_by_id(key);
    let partners = options
        .iter()
        .filter(|other| other.is_support != option.is_support)
        .filter(|other| {
            let Some((gem, other)) = gem.zip(data.gem_by_id(&other.gem_id)) else {
                return false;
            };
            gem_supports(data, gem, other) || gem_supports(data, other, gem)
        })
        .map(|other| (other.gem_id.clone(), other.name.clone()));
    let title = if option.is_support {
        "Supported skills"
    } else {
        "Support gems"
    };
    let sections = [
        quality::gem_section(game_data, key),
        skill.and_then(|skill| gem_levels::section(game_data, gem, skill)),
        DetailSection::links(title, DatabaseCategory::Gems, partners),
    ];
    Ok(Some(EntryDetails {
        card: EntryCard::Gem(Box::new(GemCard {
            name: option.name.clone(),
            gem_id: option.gem_id.clone(),
            skill_id: option.skill_id.clone(),
            is_support: option.is_support,
            level: option.default_level,
            max_level,
            preview,
        })),
        sections: sections.into_iter().flatten().collect(),
    }))
}

/// `value` with at most two decimals, as the number format of the user shows it.
pub(super) fn number(value: f64) -> String {
    let text = format!("{value:.2}");
    localize_number(text.trim_end_matches('0').trim_end_matches('.'))
}
