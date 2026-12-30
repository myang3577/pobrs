//! The Wildwood Empowerments (`PoE` 2): what an equipped charm gives while a unique item turns the
//! charms into empowerments.

use pob_build::{BaseItemOption, GameData, UniqueItemOption};

use crate::database::entries::{base_key, has_line, unique_key, uniques_with_line};
use crate::database::{
    DatabaseCategory, DetailSection, EffectGroup, EntryEffect, EntryId, EntryLink, SectionBody,
    TextBlock,
};

/// The modifier line that turns the charms into empowerments.
const GRANT: &str = "Grants Wildwood Empowerment Bonuses based on your Charms";

/// The empowerment of the charm `name`, a base or a unique item. Empty for another item.
pub(in crate::database) fn empowerment(game_data: &GameData, name: &str) -> Vec<String> {
    let empowerments = &game_data.data.charm_empowerments;
    empowerments
        .get(&name.to_lowercase())
        .cloned()
        .unwrap_or_default()
}

/// The empowerment of the charm `name`, and the uniques that a player needs for it.
pub(in crate::database) fn sections(
    game_data: &GameData,
    uniques: &[UniqueItemOption],
    name: &str,
) -> Vec<DetailSection> {
    let Some(lines) = DetailSection::lines("Wildwood Empowerment", empowerment(game_data, name))
    else {
        return Vec::new();
    };
    let uniques = uniques_with_line(uniques, GRANT).map(|unique| {
        let item = &unique.item;
        (unique_key(&item.name, &item.base_name), item.name.clone())
    });
    let granting = DetailSection::links(
        "Uniques that grant Wildwood Empowerments",
        DatabaseCategory::Uniques,
        uniques,
    );
    std::iter::once(lines).chain(granting).collect()
}

/// The empowerment of each charm, for a unique with the text `raw` that grants them.
pub(in crate::database) fn granted(
    game_data: &GameData,
    uniques: &[UniqueItemOption],
    bases: &[BaseItemOption],
    raw: &str,
) -> Option<DetailSection> {
    if !has_line(raw, GRANT) {
        return None;
    }
    let effect = |category, key: String, name: &str| {
        let lines = empowerment(game_data, name);
        (!lines.is_empty()).then(|| EntryEffect {
            entry: EntryLink {
                id: EntryId { category, key },
                name: name.to_owned(),
            },
            effects: vec![TextBlock {
                heading: None,
                lines,
            }],
        })
    };
    let bases = bases.iter().filter_map(|base| {
        let key = base_key(base.base_id.as_deref(), &base.name);
        effect(DatabaseCategory::Bases, key, &base.name)
    });
    let uniques = uniques.iter().filter_map(|unique| {
        let item = &unique.item;
        let key = unique_key(&item.name, &item.base_name);
        effect(DatabaseCategory::Uniques, key, &item.name)
    });
    let group = |title: &str, rows| EffectGroup {
        title: title.to_owned(),
        rows,
    };
    Some(DetailSection {
        title: "Wildwood Empowerment of each charm".to_owned(),
        body: SectionBody::Effects {
            note: None,
            groups: vec![
                group("Charms", bases.collect()),
                group("Unique charms", uniques.collect()),
            ],
        },
    })
}
