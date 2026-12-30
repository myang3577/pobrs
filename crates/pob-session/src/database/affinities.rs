//! The affinities (`PoE` 2): modifiers of unique items whose bonuses need equipped items with a
//! modifier of a tag.

use pob_build::GameData;
use pob_data_gen::game_data::AffinityDef;

use super::entries::{title_case, unique_key, uniques_with_line};
use super::{
    DatabaseCategory, DatabaseEntry, DetailSection, EntryArt, EntryCard, EntryDetails, EntryFilter,
    TextBlock,
};
use crate::{BuildSession, SessionError};

/// The modifier line that grants the affinity `name`.
fn grant(name: &str) -> String {
    format!("Grants {}", title_case(name))
}

/// The name of the tag that `affinity` counts, for example `Energy Shield`.
fn tag_name(affinity: &AffinityDef) -> String {
    title_case(&affinity.tag.replace('_', " "))
}

/// The entries of the affinities, from the lesser to the greater ones.
pub(super) fn entries(
    session: &BuildSession,
    game_data: &GameData,
) -> Result<Vec<DatabaseEntry>, SessionError> {
    let uniques = session.list_uniques(game_data.game)?;
    let mut affinities: Vec<(&String, &AffinityDef)> = game_data.data.affinities.iter().collect();
    // A greater affinity has more bonuses.
    affinities.sort_by_key(|(_, affinity)| affinity.lines.len());
    Ok(affinities
        .into_iter()
        .map(|(name, affinity)| {
            let base = uniques_with_line(&uniques, &grant(name))
                .next()
                .and_then(|unique| unique.base_id.clone());
            DatabaseEntry {
                key: name.clone(),
                name: title_case(name),
                detail: format!("Items with {} modifiers", tag_name(affinity)),
                filters: vec![EntryFilter::Kind("Affinity".to_owned())],
                lines: affinity.lines.clone(),
                art: base.map_or(EntryArt::None, EntryArt::Base),
            }
        })
        .collect())
}

/// The details of the affinity `name`. `None` when it is not an affinity.
pub(super) fn details(
    session: &BuildSession,
    game_data: &GameData,
    name: &str,
) -> Result<Option<EntryDetails>, SessionError> {
    let Some(affinity) = game_data.data.affinities.get(name) else {
        return Ok(None);
    };
    // A bonus without a description has an empty line, and still needs its own item.
    let bonuses = (1..).zip(&affinity.lines);
    let bonuses = bonuses.filter(|(_, line)| !line.is_empty());
    let lines = bonuses.map(|(count, line)| match count {
        1 => format!("1 item: {line}"),
        _ => format!("{count} items: {line}"),
    });
    let card = EntryCard::Text(vec![TextBlock {
        heading: Some(format!(
            "Equipped items with {} modifiers",
            tag_name(affinity)
        )),
        lines: lines.collect(),
    }]);
    let uniques = session.list_uniques(game_data.game)?;
    let line = grant(name);
    let uniques = uniques_with_line(&uniques, &line).map(|unique| {
        let item = &unique.item;
        (unique_key(&item.name, &item.base_name), item.name.clone())
    });
    Ok(Some(EntryDetails {
        card,
        sections: DetailSection::links(
            "Uniques with this affinity",
            DatabaseCategory::Uniques,
            uniques,
        )
        .into_iter()
        .collect(),
    }))
}
