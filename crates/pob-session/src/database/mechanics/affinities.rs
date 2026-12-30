//! The affinities (`PoE` 2): modifiers of unique items whose bonuses need equipped items with a
//! modifier of a tag.

use pob_build::GameData;
use pob_data_gen::game_data::AffinityDef;

use crate::database::entries::{has_line, title_case, unique_key, uniques_with_line};
use crate::database::{
    DatabaseCategory, DatabaseEntry, DetailSection, EffectGroup, EntryArt, EntryCard, EntryDetails,
    EntryEffect, EntryFilter, EntryId, EntryLink, SectionBody, TextBlock,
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

/// The affinities of `game_data`, from the lesser to the greater ones.
fn ordered(game_data: &GameData) -> Vec<(&String, &AffinityDef)> {
    let mut affinities: Vec<_> = game_data.data.affinities.iter().collect();
    // A greater affinity has more bonuses.
    affinities.sort_by_key(|(_, affinity)| affinity.lines.len());
    affinities
}

/// The bonuses of `affinity`, each with the number of items that it needs.
fn bonuses(affinity: &AffinityDef) -> TextBlock {
    // A bonus without a description has an empty line, and still needs its own item.
    let bonuses = (1..).zip(&affinity.lines);
    let bonuses = bonuses.filter(|(_, line)| !line.is_empty());
    let lines = bonuses.map(|(count, line)| match count {
        1 => format!("1 item: {line}"),
        _ => format!("{count} items: {line}"),
    });
    TextBlock {
        heading: Some(format!(
            "Equipped items with {} modifiers",
            tag_name(affinity)
        )),
        lines: lines.collect(),
    }
}

/// The bonuses of each affinity that the unique with the text `raw` can grant.
pub(in crate::database) fn granted(game_data: &GameData, raw: &str) -> Option<DetailSection> {
    let mut groups: Vec<EffectGroup> = Vec::new();
    for (name, affinity) in ordered(game_data) {
        if !has_line(raw, &grant(name)) {
            continue;
        }
        let name_shown = title_case(name);
        let title = name_shown.split(' ').next().unwrap_or_default().to_owned();
        let row = EntryEffect {
            entry: EntryLink {
                id: EntryId {
                    category: DatabaseCategory::Modifiers,
                    key: name.clone(),
                },
                name: name_shown,
            },
            effects: vec![bonuses(affinity)],
        };
        match groups.iter_mut().find(|group| group.title == title) {
            Some(group) => group.rows.push(row),
            None => groups.push(EffectGroup {
                title,
                rows: vec![row],
            }),
        }
    }
    (!groups.is_empty()).then(|| DetailSection {
        title: "Affinities".to_owned(),
        body: SectionBody::Effects { note: None, groups },
    })
}

/// The entries of the affinities, from the lesser to the greater ones.
pub(in crate::database) fn entries(
    session: &BuildSession,
    game_data: &GameData,
) -> Result<Vec<DatabaseEntry>, SessionError> {
    let uniques = session.list_uniques(game_data.game)?;
    Ok(ordered(game_data)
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
                legacy_lines: Vec::new(),
                art: base.map_or(EntryArt::None, EntryArt::Base),
            }
        })
        .collect())
}

/// The details of the affinity `name`. `None` when it is not an affinity.
pub(in crate::database) fn details(
    session: &BuildSession,
    game_data: &GameData,
    name: &str,
) -> Result<Option<EntryDetails>, SessionError> {
    let Some(affinity) = game_data.data.affinities.get(name) else {
        return Ok(None);
    };
    let uniques = session.list_uniques(game_data.game)?;
    let line = grant(name);
    let uniques = uniques_with_line(&uniques, &line).map(|unique| {
        let item = &unique.item;
        (unique_key(&item.name, &item.base_name), item.name.clone())
    });
    Ok(Some(EntryDetails {
        card: EntryCard::Text(vec![bonuses(affinity)]),
        sections: DetailSection::links(
            "Uniques with this affinity",
            DatabaseCategory::Uniques,
            uniques,
        )
        .into_iter()
        .collect(),
    }))
}
