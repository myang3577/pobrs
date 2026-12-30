//! What quality does for a gem, and the list of the additional quality effects of all gems.

use std::collections::BTreeMap;

use pob_build::{
    GameData, GemOption, PREVIEW_QUALITY, SkillQuality, gem_quality_effects, grants_gemling_quality,
};
use pob_core::Game;
use pob_data_gen::game_data::GemDef;
use pob_data_gen::tree::TreeNode;

use super::{DetailSection, EffectGroup, EntryEffect, EntryLink, SectionBody, TextBlock};
use crate::database::entries::gem_options;
use crate::database::{Attribute, DatabaseCategory, EntryId};
use crate::{BuildSession, SessionError};

/// The quality effects that a gem has only with a passive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdditionalQuality {
    /// The passive.
    pub passive: EntryLink,
    /// The effects.
    pub effects: Vec<TextBlock>,
}

/// The name of the attributes of a group of gems.
fn label(attributes: &[Attribute]) -> String {
    if attributes.is_empty() {
        return "No attribute".to_owned();
    }
    let names: Vec<&str> = attributes.iter().map(|name| name.label()).collect();
    names.join(" and ")
}

/// The text of `effects`, with the name of each additional skill as its heading.
fn blocks(effects: Vec<SkillQuality>) -> Vec<TextBlock> {
    let effects = effects.into_iter();
    effects
        .map(|effect| TextBlock {
            heading: effect.skill,
            lines: effect.lines,
        })
        .collect()
}

/// The attribute of the color of a gem. A white gem has the attributes that it requires.
fn attributes(option: &GemOption, gem: &GemDef) -> Vec<Attribute> {
    if let Some(attribute) = Attribute::of_color(&option.color) {
        return vec![attribute];
    }
    [
        (gem.req_str, Attribute::Strength),
        (gem.req_dex, Attribute::Dexterity),
        (gem.req_int, Attribute::Intelligence),
    ]
    .into_iter()
    .filter(|(requirement, _)| *requirement > 0)
    .map(|(_, attribute)| attribute)
    .collect()
}

/// The section of the passive `node` that lists the additional effect of each gem. `None` for a
/// passive that does not turn these effects on.
pub(super) fn passive_section(
    session: &BuildSession,
    game_data: &GameData,
    node: &TreeNode,
) -> Result<Option<DetailSection>, SessionError> {
    if !grants_gemling_quality(game_data, node)? {
        return Ok(None);
    }
    let mut groups: BTreeMap<Vec<Attribute>, Vec<EntryEffect>> = BTreeMap::new();
    for option in gem_options(session, game_data)? {
        let Some(gem) = game_data.data.gem_by_id(&option.gem_id) else {
            continue;
        };
        let effects = gem_quality_effects(game_data, gem).additional;
        if effects.is_empty() {
            continue;
        }
        let attributes = attributes(&option, gem);
        groups.entry(attributes).or_default().push(EntryEffect {
            entry: EntryLink {
                id: EntryId {
                    category: DatabaseCategory::Gems,
                    key: option.gem_id,
                },
                name: option.name,
            },
            effects: blocks(effects),
        });
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    // One attribute comes before two, and the gems without an attribute come last.
    groups.sort_by_key(|(attributes, _)| (attributes.is_empty(), attributes.len()));
    let groups = groups.into_iter().map(|(attributes, rows)| EffectGroup {
        title: label(&attributes),
        rows,
    });
    Ok(Some(DetailSection {
        title: "Additional effect of each gem".to_owned(),
        body: SectionBody::Effects {
            note: Some(format!(
                "At {PREVIEW_QUALITY}% quality. The numbers add to the values that the gem already \
                 has."
            )),
            groups: groups.collect(),
        },
    }))
}

/// The passive that turns on the additional quality effects of gems.
fn additional_quality_passive(game_data: &GameData) -> Result<Option<EntryLink>, SessionError> {
    for node in &game_data.tree.nodes {
        if grants_gemling_quality(game_data, node)? {
            return Ok(Some(EntryLink {
                id: EntryId {
                    category: DatabaseCategory::Passives,
                    key: node.id.to_string(),
                },
                name: node.name.clone(),
            }));
        }
    }
    Ok(None)
}

/// The section of what quality does for the gem `key`. `None` for a `PoE` 1 gem and for a gem that
/// quality does not change.
pub(super) fn gem_section(
    game_data: &GameData,
    key: &str,
) -> Result<Option<DetailSection>, SessionError> {
    let Some(gem) = game_data
        .data
        .gem_by_id(key)
        .filter(|_| game_data.game == Game::Poe2)
    else {
        return Ok(None);
    };
    let effects = gem_quality_effects(game_data, gem);
    let additional = if effects.additional.is_empty() {
        None
    } else {
        additional_quality_passive(game_data)?.map(|passive| AdditionalQuality {
            passive,
            effects: blocks(effects.additional),
        })
    };
    if effects.normal.is_empty() && additional.is_none() {
        return Ok(None);
    }
    Ok(Some(DetailSection {
        title: "Quality".to_owned(),
        body: SectionBody::Quality {
            normal: blocks(effects.normal),
            additional,
        },
    }))
}
