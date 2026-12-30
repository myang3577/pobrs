//! The details of a unique item and of a base item: the item card, the modifiers that a base can
//! have, and the uniques of a base.

use pob_build::{BaseItemOption, CardCharacter, GameData, ItemReader};
use pob_core::build_xml::RawItem;

use super::modifiers::base_sections;
use super::skills::granted_skills;
use super::variants::chosen_item;
use super::{
    DetailSection, EntryCard, EntryDetails, ItemText, VariantChoice, enchantments, foulborn,
};
use crate::database::DatabaseCategory;
use crate::database::entries::{base_key, unique_key};
use crate::database::mechanics::{
    affinities, buffs, charms, passives, runes, timeless, upgrades, viscera,
};
use crate::views::items::crafting::controls::variant_selectors;
use crate::{BuildSession, SessionError};

/// The card of `item`, without what a build changes on it. An item whose variants have different
/// bases has `base_lines`.
fn item_text(
    game_data: &GameData,
    reader: &ItemReader<'_>,
    item: RawItem,
    (base_name, base_id, base_lines): (String, Option<String>, Vec<String>),
    is_unique: bool,
) -> Result<ItemText, SessionError> {
    // Without a build, the card is for a new character of the normal game.
    let character = CardCharacter {
        level: 1,
        ruthless: false,
    };
    let card = reader.card(&item, game_data, character);
    let skills = card.as_ref().map_or(&[][..], |card| &card.granted_skills);
    let mut variants = variant_selectors(&reader.controls(&item));
    if !is_unique {
        // Only a cluster jewel has variants without being unique.
        for selector in &mut variants {
            enchantments::LABEL.clone_into(&mut selector.label);
        }
    }
    let (base_name, base_id) = if base_lines.is_empty() {
        (base_name, base_id)
    } else {
        let base_id = card.as_ref().and_then(|card| card.base_id.clone());
        (reader.craft_state(&item).base_name, base_id)
    };
    Ok(ItemText {
        skills: granted_skills(game_data, skills)?,
        variants,
        card,
        raw: item.text,
        base_id,
        base_name,
        base_lines,
        is_unique,
    })
}

fn named_effects(game_data: &GameData, item: &ItemText) -> Vec<DetailSection> {
    let Some(card) = &item.card else {
        return Vec::new();
    };
    let lines = card.lines.iter().map(|line| line.text.as_str());
    let mut sections = buffs::sections(game_data, lines.clone());
    sections.extend(passives::section(game_data, lines));
    sections
}

pub(super) fn unique(
    session: &BuildSession,
    game_data: &GameData,
    key: &str,
    choice: &VariantChoice,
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
    let reader = ItemReader::new(game_data.game, Some(game_data));
    let foulborn_lines = foulborn::search_lines(game_data, &item.name);
    let names = [&item.name, &item.base_name, &item.item_type].into_iter();
    let names: Vec<&str> = names.chain(&foulborn_lines).map(String::as_str).collect();
    let base_of_card = (
        item.base_name.clone(),
        option.base_id.clone(),
        option.base_lines.clone(),
    );
    let shown = chosen_item(&reader, &item.raw, &names, choice)?;
    let shown = item_text(game_data, &reader, shown, base_of_card, true)?;
    let bases = session.list_base_items(game_data.game)?;
    let base = bases
        .iter()
        .filter(|base| base.base_id == shown.base_id && base.name == shown.base_name)
        .map(|base| {
            (
                base_key(base.base_id.as_deref(), &base.name),
                base.label.clone(),
            )
        });
    let others = uniques
        .iter()
        .filter(|other| other.item.base_name == shown.base_name && other.item.name != item.name)
        .map(|other| {
            let item = &other.item;
            (key_of(&item.name, &item.base_name), item.name.clone())
        });
    let granted = affinities::granted(game_data, &item.raw)
        .into_iter()
        .chain(charms::granted(game_data, &uniques, &bases, &item.raw));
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
    let effects = named_effects(game_data, &shown);
    Ok(Some(EntryDetails {
        card: EntryCard::Item(Box::new(shown)),
        sections: foulborn::section(game_data, &item.name)
            .into_iter()
            .chain(effects)
            .chain(upgrades::sections(game_data.game, &uniques, &item.raw))
            .chain(charms::sections(game_data, &uniques, &item.name))
            .chain(timeless::sections(game_data, &item.raw))
            .chain(runes::legacy_rune(game_data, &item.name))
            .chain(granted)
            .chain(links)
            .collect(),
    }))
}

/// The card of the base `option`, a cluster jewel at the enchantment of `choice`. `names` are the
/// texts that a search finds in the entry whatever the enchantment is.
pub(super) fn base_card(
    game_data: &GameData,
    option: &BaseItemOption,
    names: &[&str],
    choice: &VariantChoice,
) -> Result<ItemText, SessionError> {
    let mut lines = vec!["Rarity: NORMAL".to_owned(), option.name.clone()];
    let enchantments = enchantments::variant_lines(game_data, &option.name);
    if enchantments.is_empty() {
        // The card shows the base as it drops, and a new item of the build has 20% quality.
        let own = option.lines.iter();
        lines.extend(own.filter(|line| !line.starts_with("Quality: ")).cloned());
    } else {
        lines.extend(enchantments);
    }
    let reader = ItemReader::new(game_data.game, Some(game_data));
    let item = chosen_item(&reader, &lines.join("\n"), names, choice)?;
    let base = (option.name.clone(), option.base_id.clone(), Vec::new());
    item_text(game_data, &reader, item, base, false)
}

pub(super) fn base(
    session: &BuildSession,
    game_data: &GameData,
    key: &str,
    choice: &VariantChoice,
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
    let names = [&option.label, &option.item_type, &option.search_text];
    let card = base_card(game_data, &option, &names.map(String::as_str), choice)?;
    let uniques = session.list_uniques(game_data.game)?;
    let mut sections = named_effects(game_data, &card);
    sections.extend(charms::sections(game_data, &uniques, &option.name));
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
        let skill = enchantments::chosen(game_data, &option.name, &card);
        sections.extend(base_sections(session, game_data, def, skill)?);
    }
    Ok(Some(EntryDetails {
        card: EntryCard::Item(Box::new(card)),
        sections,
    }))
}
