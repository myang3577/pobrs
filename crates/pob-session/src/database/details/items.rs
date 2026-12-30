//! The details of a unique item and of a base item: the item card, the modifiers that a base can
//! have, and the uniques of a base.

use std::collections::BTreeMap;

use pob_build::{
    AffixGroupOption, AffixType, BaseAffixes, CardCharacter, GameData, ItemReader, base_affixes,
};
use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::AffixSource;

use super::{DetailSection, EntryCard, EntryDetails, ItemText, SectionBody};
use crate::database::DatabaseCategory;
use crate::database::entries::{base_key, unique_key};
use crate::views::items::crafting::affixes::is_base_pool;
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
        card: item_text(game_data, item.raw.clone(), base_of_card, true),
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
        card: item_text(game_data, raw, base_of_card, false),
        sections,
    }))
}

/// The title of the section that shows the affix, as a player names its origin.
const fn affix_title(source: AffixSource, affix_type: AffixType) -> &'static str {
    match (source, affix_type) {
        (_, AffixType::Exarch) => "Searing Exarch implicits",
        (_, AffixType::Eater) => "Eater of Worlds implicits",
        (_, AffixType::ScourgeUpside) => "Scourge upsides",
        (_, AffixType::ScourgeDownside) => "Scourge downsides",
        (source, AffixType::Prefix) if is_base_pool(source) => "Prefixes",
        (source, AffixType::Suffix) if is_base_pool(source) => "Suffixes",
        (AffixSource::Master, _) => "Crafting bench",
        (AffixSource::Essence, _) => "Essences",
        (AffixSource::Corrupted, _) => "Corrupted implicits",
        (AffixSource::GlimpseOfChaos, _) => "Glimpse of Chaos",
        (AffixSource::Veiled, _) => "Veiled",
        (AffixSource::Beastcraft, _) => "Beastcrafting",
        (AffixSource::Delve, _) => "Delve drops",
        (AffixSource::Fossil, _) => "Fossils",
        (AffixSource::Incursion, _) => "Incursion drops",
        (AffixSource::Necropolis, _) => "Necropolis",
        (AffixSource::Desecrated, _) => "Desecrated",
        (AffixSource::Bloodmarked, _) => "Bloodmarked",
        (AffixSource::RuneInfluenced, _) => "Rune-influenced",
        (AffixSource::Emotion, _) => "Distilled Emotions",
        _ => "Other modifiers",
    }
}

fn affix_section(
    title: &str,
    groups: Vec<AffixGroupOption>,
    weight_ranges: &BTreeMap<String, (u32, u32)>,
) -> DetailSection {
    DetailSection {
        title: title.to_owned(),
        body: SectionBody::Affixes {
            // A modifier without weights has the weight 1.
            has_weights: groups
                .iter()
                .flat_map(|group| &group.tiers)
                .any(|tier| tier.weight > 1),
            groups,
            weight_ranges: weight_ranges.clone(),
        },
    }
}

/// The sections of `affixes`: the prefixes and suffixes, the other origins, and the influences.
fn affix_sections(affixes: BaseAffixes) -> Vec<DetailSection> {
    let mut titled: Vec<(&'static str, Vec<AffixGroupOption>)> =
        vec![("Prefixes", Vec::new()), ("Suffixes", Vec::new())];
    for group in affixes.groups {
        let title = affix_title(group.source, group.affix_type);
        match titled.iter_mut().find(|(known, _)| *known == title) {
            Some((_, groups)) => groups.push(group),
            None => titled.push((title, vec![group])),
        }
    }
    titled.extend(affixes.influences);
    titled
        .into_iter()
        .filter(|(_, groups)| !groups.is_empty())
        .map(|(title, groups)| affix_section(title, groups, &affixes.weight_ranges))
        .collect()
}
