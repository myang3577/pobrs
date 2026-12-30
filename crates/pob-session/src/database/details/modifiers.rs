//! The modifiers of a base item and of a type of item, by origin.

use std::collections::BTreeMap;

use pob_build::{AffixGroupOption, AffixType, BaseAffixes, GameData};
use pob_data_gen::game_data::AffixSource;

use super::{AffixList, DetailSection, EntryCard, EntryDetails, SectionBody};
use crate::database::DatabaseCategory;
use crate::database::entries::base_key;
use crate::database::modifiers::pools;
use crate::views::items::crafting::affixes::is_base_pool;
use crate::{BuildSession, SessionError};

/// The title of the section with the modifiers that an item can drop with.
const MAIN_TITLE: &str = "Modifiers";

/// The modifiers of the pool `key`, and its base items.
pub(super) fn pool(
    session: &BuildSession,
    game_data: &GameData,
    key: &str,
) -> Result<Option<EntryDetails>, SessionError> {
    let pools = pools(session, game_data)?;
    let Some(pool) = pools.into_iter().find(|pool| pool.key() == key) else {
        return Ok(None);
    };
    let mut sections = affix_sections(pool.affixes(game_data));
    let bases = pool.bases.into_iter().map(|base| {
        let key = base_key(base.base_id.as_deref(), &base.name);
        (key, base.label)
    });
    sections.extend(DetailSection::links(
        "Base items with these modifiers",
        DatabaseCategory::Bases,
        bases,
    ));
    Ok(Some(EntryDetails {
        card: EntryCard::Text(Vec::new()),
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
        (source, AffixType::Prefix | AffixType::Suffix) if is_base_pool(source) => MAIN_TITLE,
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

/// The prefixes and the suffixes of `groups`, then the others.
fn affix_lists(groups: Vec<AffixGroupOption>) -> Vec<AffixList> {
    let (mut prefixes, mut suffixes, mut others) = (Vec::new(), Vec::new(), Vec::new());
    for group in groups {
        match group.affix_type {
            AffixType::Prefix => prefixes.push(group),
            AffixType::Suffix => suffixes.push(group),
            _ => others.push(group),
        }
    }
    let has_affixes = !prefixes.is_empty() || !suffixes.is_empty();
    let affixes = [("Prefixes", prefixes), ("Suffixes", suffixes)];
    let affixes = affixes.into_iter().filter(|_| has_affixes);
    let others = (!others.is_empty()).then_some(others);
    affixes
        .map(|(title, groups)| (Some(title), groups))
        .chain(others.map(|others| (None, others)))
        .map(|(title, groups)| AffixList { title, groups })
        .collect()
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
            lists: affix_lists(groups),
            weight_ranges: weight_ranges.clone(),
        },
    }
}

/// The sections of `affixes`: the modifiers of a drop, the other origins, and the influences.
pub(super) fn affix_sections(affixes: BaseAffixes) -> Vec<DetailSection> {
    let mut titled: Vec<(&'static str, Vec<AffixGroupOption>)> = vec![(MAIN_TITLE, Vec::new())];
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
