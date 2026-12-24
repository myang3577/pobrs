//! Checks of the extracted crafting rules against the client tables and the game data bundle.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::client::Client;
use super::modifiers::Modifiers;
use crate::crafting::{CraftingData, EssenceDef, HarvestAction, mod_id};
use crate::extract::tables::index_by_str;
use crate::game_data::{AffixSource, GameDataBundle, ItemAffixDef};

/// Starts of the IDs of essences with modifiers that the bundle has no affix for, with the reason.
const ESSENCES_WITHOUT_AFFIX: [(&str, &str); 5] = [
    (
        "Metadata/Items/Currency/CurrencyEssenceFaridun",
        "The bundle has no essences without a tier",
    ),
    (
        "Metadata/Items/Currency/CurrencyVerisiumAlloy",
        "The bundle has no alloys",
    ),
    (
        "Metadata/Items/Currency/CurrencyCorruptedEssenceDelirium",
        "The modifier grants a passive and has no text",
    ),
    (
        "Metadata/Items/Currency/CurrencyCorruptedEssenceAbyss",
        "The bundle has no weighted essence modifiers",
    ),
    (
        "Metadata/Items/Currency/CurrencyPerfectEssenceAttribute",
        "The bundle has no weighted essence modifiers",
    ),
];

/// Checks `data`. Returns the essences with modifiers that the bundle has no affix for, with the
/// reason.
///
/// The extractors read base items, item classes, and most tags by key, so those always exist.
pub(super) fn validate(
    client: &Client<'_>,
    data: &CraftingData,
    modifiers: &Modifiers,
    bundle: &GameDataBundle,
) -> Result<BTreeMap<String, &'static str>, String> {
    check_harvest(client, data)?;
    check_bench(data, modifiers, bundle)?;
    let affixes: BTreeSet<&str> = bundle
        .item_affixes
        .iter()
        .map(|affix| mod_id(&affix.id))
        .collect();
    for fossil in &data.fossils {
        let mut mods = fossil.added_mods.iter().chain(&fossil.forced_mods);
        if let Some(id) = mods.find(|id| !affixes.contains(id.as_str())) {
            return Err(format!("{}: the bundle has no affix {id}", fossil.name));
        }
    }
    let mut without_affix = BTreeMap::new();
    for essence in &data.essences {
        if let Some(reason) = check_essence(essence, &affixes)? {
            without_affix.insert(essence.base_id.clone(), reason);
        }
    }
    Ok(without_affix)
}

/// Returns the reason why the bundle has no affix for a modifier of `essence`, if that is so.
pub(super) fn check_essence(
    essence: &EssenceDef,
    affixes: &BTreeSet<&str>,
) -> Result<Option<&'static str>, String> {
    if let Some(outcome) = essence
        .outcomes
        .iter()
        .find(|outcome| outcome.item_classes.is_empty())
    {
        return Err(format!(
            "{}: no item class can have {:?}",
            essence.name, outcome.mods
        ));
    }
    let missing = essence
        .outcomes
        .iter()
        .flat_map(|outcome| &outcome.mods)
        .find(|(id, _)| !affixes.contains(id.as_str()));
    let reason = ESSENCES_WITHOUT_AFFIX
        .iter()
        .find(|(start, _)| essence.base_id.starts_with(start))
        .map(|&(_, reason)| reason);
    match (missing, reason) {
        (Some((id, _)), None) => Err(format!("{}: the bundle has no affix {id}", essence.name)),
        (None, Some(_)) => Err(format!(
            "{}: the bundle has all affixes, so remove the exception",
            essence.name
        )),
        (_, reason) => Ok(reason),
    }
}

/// Checks that the number of each bench option finds its modifier in the bundle.
fn check_bench(
    data: &CraftingData,
    modifiers: &Modifiers,
    bundle: &GameDataBundle,
) -> Result<(), String> {
    let affixes: HashMap<&str, &ItemAffixDef> = bundle
        .item_affixes
        .iter()
        .filter(|affix| affix.source == AffixSource::Master)
        .map(|affix| (affix.id.as_str(), affix))
        .collect();
    let mod_ids = data.bench.iter().map(|option| &*option.mod_id).collect();
    let identities = modifiers.levels_and_types(&mod_ids)?;
    for option in &data.bench {
        let matches = affixes
            .get(option.affix_id.as_str())
            .zip(identities.get(&option.mod_id))
            .is_some_and(|(affix, (level, kind))| {
                i32::from(affix.level) == *level && affix.group == *kind
            });
        if !matches {
            return Err(format!(
                "the bundle affix {} is not the bench modifier {}",
                option.affix_id, option.mod_id
            ));
        }
    }
    Ok(())
}

/// Checks the tags and modifier types that the parameters of the Harvest crafts name.
fn check_harvest(client: &Client<'_>, data: &CraftingData) -> Result<(), String> {
    if data.harvest.is_empty() {
        return Ok(());
    }
    let tags = index_by_str(&client.table("Tags")?, "Id")?;
    let types = index_by_str(&client.table("ModType")?, "Id")?;
    for craft in &data.harvest {
        let (craft_tags, groups): (Vec<&String>, &[String]) = match &craft.action {
            HarvestAction::ReforgeWithTag { tag } | HarvestAction::ReplaceWithTag { tag } => {
                (vec![tag], &[])
            }
            HarvestAction::ConvertTag { groups, from, to } => (vec![from, to], groups),
            HarvestAction::ReforgeTagAffinity { .. }
            | HarvestAction::ReforgeWithInfluence
            | HarvestAction::RerollInfluences => (Vec::new(), &[]),
        };
        if let Some(tag) = craft_tags.iter().find(|tag| !tags.contains_key(**tag)) {
            return Err(format!("{}: unknown tag {tag}", craft.id));
        }
        if let Some(group) = groups.iter().find(|group| !types.contains_key(*group)) {
            return Err(format!("{}: unknown modifier type {group}", craft.id));
        }
    }
    Ok(())
}
