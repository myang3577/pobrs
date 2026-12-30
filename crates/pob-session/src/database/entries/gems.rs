//! The rows of the gems.

use pob_build::{GameData, GemOption, shown_name};

use crate::database::{Attribute, DatabaseEntry, EntryArt, EntryFilter};
use crate::{BuildSession, SessionError};

/// The gems of the game with the names that show.
pub(in crate::database) fn gem_options(
    session: &BuildSession,
    game_data: &GameData,
) -> Result<Vec<GemOption>, SessionError> {
    let mut gems = session.list_gems(game_data.game)?;
    for gem in &mut gems {
        gem.name = shown_name(&gem.name).to_owned();
    }
    Ok(gems)
}

pub(super) fn gems(
    session: &BuildSession,
    game_data: &GameData,
) -> Result<Vec<DatabaseEntry>, SessionError> {
    let data = &game_data.data;
    let gems = gem_options(session, game_data)?;
    Ok(gems
        .into_iter()
        .map(|gem| {
            let def = data.gem_by_id(&gem.gem_id);
            let tags = def.map_or_default(|def| def.tag_string.clone());
            let is_support = gem.is_support;
            // No uncut gem makes a gem of tier 0.
            let tier = def.and_then(|def| def.tier).filter(|tier| *tier > 0);
            let kind = if gem.is_support {
                "Support gem"
            } else {
                "Skill gem"
            };
            let filters = [EntryFilter::Kind(kind.to_owned())]
                .into_iter()
                .chain(Attribute::of_color(&gem.color).map(EntryFilter::Attribute))
                .chain(tier.map(|tier| EntryFilter::GemTier { is_support, tier }))
                .chain(
                    tags.split(", ")
                        .filter(|tag| !tag.is_empty())
                        .map(|tag| EntryFilter::Tag(tag.to_owned())),
                )
                .collect();
            let description = data
                .skill_by_id(&gem.skill_id)
                .and_then(|skill| skill.description.clone());
            DatabaseEntry {
                detail: tags,
                filters,
                lines: description.into_iter().collect(),
                legacy_lines: Vec::new(),
                art: EntryArt::Gem {
                    base_id: gem.base_id,
                    color: gem.color,
                },
                key: gem.gem_id,
                name: gem.name,
            }
        })
        .collect())
}
