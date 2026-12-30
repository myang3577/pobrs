//! The modifiers of a base item and of a type of item, by origin.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use pob_build::{AffixGroupOption, AffixType, BaseAffixes, GameData, base_affixes};
use pob_data_gen::game_data::{AffixSource, BaseItemDef};

use super::{AffixList, DetailSection, EntryCard, EntryDetails, PoolPart, SectionBody};
use crate::database::entries::base_key;
use crate::database::modifiers::pools;
use crate::database::{DatabaseCategory, special};
use crate::views::items::crafting::affixes::is_base_pool;
use crate::{BuildSession, SessionError};

/// The title of the section with the modifiers that an item can drop with.
const MAIN_TITLE: &str = "Normal modifiers";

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
    sections.extend(special::sections(game_data, pool.def));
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

/// The modifiers of the base item `def`, with a link to their odds.
pub(super) fn base_sections(
    session: &BuildSession,
    game_data: &GameData,
    def: &BaseItemDef,
) -> Result<Vec<DetailSection>, SessionError> {
    let mut sections = affix_sections(base_affixes(game_data, def));
    let has_odds = |section: &DetailSection| {
        matches!(section.body, SectionBody::Affixes { pool: Some(_), .. })
    };
    if sections.iter().any(has_odds) {
        let pools = pools(session, game_data)?;
        let pool = pools.iter().find(|pool| {
            let mut bases = pool.bases.iter();
            bases.any(|base| base.base_id == def.base_id && base.name == def.name)
        });
        let link = pool.map(|pool| (pool.key(), pool.name.clone()));
        let link = DetailSection::links("Odds of its modifiers", DatabaseCategory::Modifiers, link);
        sections.splice(0..0, link);
    }
    sections.extend(special::sections(game_data, def));
    Ok(sections)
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
    part: Option<PoolPart>,
    mut groups: Vec<AffixGroupOption>,
    weight_ranges: &BTreeMap<String, (u32, u32)>,
) -> DetailSection {
    // A modifier without weights has the weight 1.
    let has_weights = groups
        .iter()
        .flat_map(|group| &group.tiers)
        .any(|tier| tier.weight > 1);
    if has_weights {
        groups
            .sort_by_key(|group| Reverse(group.tiers.iter().map(|tier| tier.weight).sum::<u32>()));
    }
    DetailSection {
        title: title.to_owned(),
        body: SectionBody::Affixes {
            has_weights,
            lists: affix_lists(groups),
            weight_ranges: weight_ranges.clone(),
            // Without the skill of a cluster jewel, the sum of the weights is not known.
            pool: part.filter(|_| has_weights && weight_ranges.is_empty()),
        },
    }
}

/// The sections of `affixes`: the modifiers of a drop, the influences, and the other origins.
fn affix_sections(affixes: BaseAffixes) -> Vec<DetailSection> {
    let mut normal = Vec::new();
    let mut others: Vec<(&'static str, Vec<AffixGroupOption>)> = Vec::new();
    for group in affixes.groups {
        let title = affix_title(group.source, group.affix_type);
        if title == MAIN_TITLE {
            normal.push(group);
            continue;
        }
        match others.iter_mut().find(|(known, _)| *known == title) {
            Some((_, groups)) => groups.push(group),
            None => others.push((title, vec![group])),
        }
    }
    let influences = affixes.influences.into_iter();
    let influences = influences.map(|(name, groups)| (name, Some(PoolPart::Influence), groups));
    let others = others
        .into_iter()
        .map(|(title, groups)| (title, None, groups));
    std::iter::once((MAIN_TITLE, Some(PoolPart::Normal), normal))
        .chain(influences)
        .chain(others)
        .filter(|(.., groups)| !groups.is_empty())
        .map(|(title, part, groups)| affix_section(title, part, groups, &affixes.weight_ranges))
        .collect()
}
