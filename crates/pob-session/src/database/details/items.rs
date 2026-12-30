//! The details of a unique item and of a base item: the item card, the modifiers that a base can
//! have, and the uniques of a base.

use pob_build::{CardCharacter, GameData, ItemReader, base_affixes};
use pob_core::build_xml::RawItem;

use super::modifiers::affix_sections;
use super::{DetailSection, EntryCard, EntryDetails, ItemText};
use crate::database::DatabaseCategory;
use crate::database::entries::{base_key, unique_key};
use crate::database::{affinities, charms, viscera};
use crate::{BuildSession, SessionError};

/// The card of the item text `raw`, without what a build changes on it.
fn item_text(
    game_data: &GameData,
    raw: String,
    (base_name, base_id, base_lines): (String, Option<String>, Vec<String>),
    is_unique: bool,
) -> EntryCard {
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
    EntryCard::Item(Box::new(ItemText {
        card: reader.card(&item, game_data, character),
        raw,
        base_id,
        base_name,
        base_lines,
        is_unique,
    }))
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
    let granted = affinities::granted(game_data, &item.raw)
        .into_iter()
        .chain(charms::granted(game_data, &uniques, &bases, &item.raw));
    let base = bases
        .iter()
        .filter(|base| base.base_id == option.base_id && base.name == item.base_name)
        .map(|base| {
            (
                base_key(base.base_id.as_deref(), &base.name),
                base.label.clone(),
            )
        });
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
    let links = [
        DetailSection::links("Base item", DatabaseCategory::Bases, base),
        DetailSection::links(
            "Other uniques with this base",
            DatabaseCategory::Uniques,
            others,
        ),
    ]
    .into_iter()
    .flatten();
    Ok(Some(EntryDetails {
        card: item_text(game_data, item.raw.clone(), base_of_card, true),
        sections: charms::sections(game_data, &uniques, &item.name)
            .into_iter()
            .chain(granted)
            .chain(links)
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
    if option.item_type == viscera::ITEM_TYPE {
        return viscera::details(session, game_data.game, &option);
    }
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
    let mut sections = charms::sections(game_data, &uniques, &option.name);
    let uniques = uniques
        .into_iter()
        .filter(|unique| unique.item.base_name == option.name)
        .map(|unique| {
            let item = unique.item;
            (unique_key(&item.name, &item.base_name), item.name)
        });
    sections.extend(DetailSection::links(
        "Uniques with this base",
        DatabaseCategory::Uniques,
        uniques,
    ));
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
        card: item_text(game_data, raw, base_of_card, false),
        sections,
    }))
}
