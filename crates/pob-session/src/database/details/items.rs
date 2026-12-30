//! The details of a unique item and of a base item: the item card, the modifiers that a base can
//! have, and the uniques of a base.

use pob_build::{CardCharacter, GameData, ItemReader, base_affixes};
use pob_core::build_xml::RawItem;

use super::modifiers::affix_sections;
use super::skills::granted_skills;
use super::{DetailSection, EntryCard, EntryDetails, ItemText};
use crate::database::DatabaseCategory;
use crate::database::entries::{base_key, unique_key};
use crate::{BuildSession, SessionError};

/// The card of the item text `raw`, without what a build changes on it.
fn item_text(
    game_data: &GameData,
    raw: String,
    (base_name, base_id, base_lines): (String, Option<String>, Vec<String>),
    is_unique: bool,
) -> Result<EntryCard, SessionError> {
    let item = RawItem {
        text: raw.clone(),
        ..RawItem::default()
    };
    // Without a build, the card is for a new character of the normal game.
    let character = CardCharacter {
        level: 1,
        ruthless: false,
    };
    let reader = ItemReader::new(game_data.game, Some(game_data));
    let card = reader.card(&item, game_data, character);
    let skills = card.as_ref().map_or(&[][..], |card| &card.granted_skills);
    Ok(EntryCard::Item(Box::new(ItemText {
        skills: granted_skills(game_data, skills)?,
        card,
        raw,
        base_id,
        base_name,
        base_lines,
        is_unique,
    })))
}

pub(super) fn unique(
    session: &BuildSession,
    game_data: &GameData,
    key: &str,
) -> Result<Option<EntryDetails>, SessionError> {
    let uniques = session.list_uniques(game_data.game)?;
    let key_of = |name: &str, base_name: &str| unique_key(name, base_name);
    let Some(option) = uniques
        .iter()
        .find(|unique| key_of(&unique.item.name, &unique.item.base_name) == key)
    else {
        return Ok(None);
    };
    let item = &option.item;
    let bases = session.list_base_items(game_data.game)?;
    let base = bases
        .into_iter()
        .filter(|base| base.base_id == option.base_id && base.name == item.base_name)
        .map(|base| (base_key(base.base_id.as_deref(), &base.name), base.label));
    let others = uniques
        .iter()
        .filter(|other| other.item.base_name == item.base_name && other.item.name != item.name)
        .map(|other| {
            let item = &other.item;
            (key_of(&item.name, &item.base_name), item.name.clone())
        });
    let base_of_card = (
        item.base_name.clone(),
        option.base_id.clone(),
        option.base_lines.clone(),
    );
    Ok(Some(EntryDetails {
        card: item_text(game_data, item.raw.clone(), base_of_card, true)?,
        sections: [
            DetailSection::links("Base item", DatabaseCategory::Bases, base),
            DetailSection::links(
                "Other uniques with this base",
                DatabaseCategory::Uniques,
                others,
            ),
        ]
        .into_iter()
        .flatten()
        .collect(),
    }))
}

pub(super) fn base(
    session: &BuildSession,
    game_data: &GameData,
    key: &str,
) -> Result<Option<EntryDetails>, SessionError> {
    let options = session.list_base_items(game_data.game)?;
    let Some(option) = options
        .into_iter()
        .find(|base| base_key(base.base_id.as_deref(), &base.name) == key)
    else {
        return Ok(None);
    };
    let mut raw = format!("Rarity: NORMAL\n{}", option.name);
    // The card shows the base as it drops, and a new item of the build has 20% quality.
    for line in option
        .lines
        .iter()
        .filter(|line| !line.starts_with("Quality: "))
    {
        raw.push('\n');
        raw.push_str(line);
    }
    let uniques = session.list_uniques(game_data.game)?;
    let uniques = uniques
        .into_iter()
        .filter(|unique| unique.item.base_name == option.name)
        .map(|unique| {
            let item = unique.item;
            (unique_key(&item.name, &item.base_name), item.name)
        });
    let mut sections: Vec<DetailSection> =
        DetailSection::links("Uniques with this base", DatabaseCategory::Uniques, uniques)
            .into_iter()
            .collect();
    let def = game_data
        .data
        .bases
        .iter()
        .find(|def| base_key(def.base_id.as_deref(), &def.name) == key);
    if let Some(def) = def {
        sections.extend(affix_sections(base_affixes(game_data, def)));
    }
    let base_of_card = (option.name, option.base_id, Vec::new());
    Ok(Some(EntryDetails {
        card: item_text(game_data, raw, base_of_card, false)?,
        sections,
    }))
}
