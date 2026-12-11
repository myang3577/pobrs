//! Structured affix pool queries for `PoE` 1 and `PoE` 2 items.

use std::collections::{BTreeMap, HashSet};

use pob_core::Game;
use pob_data_gen::game_data::{AffixSource, AffixType, BaseItemDef, GameDataBundle, ItemAffixDef};
use serde::{Deserialize, Serialize};

use super::super::controls::find_item_ref;
use super::ItemCraftState;
use super::affix_match::{affix_group_key, affix_slot_limits, analyze_existing_mods};
use super::identity::resolve_item_base;
use super::text::CraftText;
use crate::{AppError, AppState};

/// Default maximum number of affix groups returned by [`AppState::available_item_affixes`].
pub const DEFAULT_AFFIX_GROUP_LIMIT: usize = 200;

/// Filter parameters for [`AppState::available_item_affixes`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AffixQuery {
    /// Restrict results to one affix type (defaults to `Prefix` and `Suffix` when `None`).
    #[serde(default)]
    pub affix_type: Option<AffixType>,
    /// Restrict results to one modifier source table.
    #[serde(default)]
    pub source: Option<AffixSource>,
    /// Case-insensitive substring matched against affix name, modifier lines, group, or tags.
    #[serde(default)]
    pub search: Option<String>,
    /// Optional maximum required item level.
    #[serde(default)]
    pub max_level: Option<u16>,
    /// Maximum number of affix groups to return (defaults to [`DEFAULT_AFFIX_GROUP_LIMIT`]).
    #[serde(default)]
    pub limit: Option<usize>,
}

/// One rollable or craftable tier within an affix group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AffixTierOption {
    /// Unique affix identifier in the game data bundle.
    pub id: String,
    /// Affix name (for example `of the Brute` or `Upgraded`).
    pub affix_name: String,
    /// Required item level.
    pub level: u16,
    /// Modifier text lines with roll ranges intact.
    pub lines: Vec<String>,
    /// Computed spawn weight for the queried item.
    pub weight: u32,
}

/// Grouped affix tiers sharing a mutual-exclusion modifier group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AffixGroupOption {
    /// Mutual-exclusion group key.
    pub group: String,
    /// Prefix, suffix, or special affix type.
    pub affix_type: AffixType,
    /// Upstream source pool table.
    pub source: AffixSource,
    /// Representative display text taken from the highest tier.
    pub display_label: String,
    /// Semantic modifier tags (for example `resource`, `life`).
    pub mod_tags: Vec<String>,
    /// Available tiers sorted from highest required level to lowest.
    pub tiers: Vec<AffixTierOption>,
}

/// Available affix pool and current affix slot occupancy for an item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemAffixPool {
    /// Build item ID that was queried.
    pub item_id: u32,
    /// Resolved base item name.
    pub base_name: String,
    /// Item level parsed from the item text, if present.
    pub item_level: Option<u16>,
    /// Count of matched explicit/crafted/fractured prefixes currently on the item.
    pub prefix_count: usize,
    /// Count of matched explicit/crafted/fractured suffixes currently on the item.
    pub suffix_count: usize,
    /// Maximum prefixes allowed for the item's rarity and class.
    pub max_prefixes: usize,
    /// Maximum suffixes allowed for the item's rarity and class.
    pub max_suffixes: usize,
    /// Modifier groups already present on the item.
    pub active_groups: Vec<String>,
    /// Total number of matching affix groups before applying `limit`.
    pub total_groups: usize,
    /// Whether `groups` was truncated to fit `limit`.
    pub truncated: bool,
    /// Matching affix groups sorted deterministically.
    pub groups: Vec<AffixGroupOption>,
}

/// Effective spawn-weight tag sets for an item, tracking influence tags separately for Maven
/// `Elevated` modifier weight evaluation.
pub(super) struct EffectiveItemTags {
    /// All active tags (base tags, `default`, active influence tags, cluster skill tag).
    pub(super) all: HashSet<String>,
    /// Subset of `all` contributed by active item influences.
    pub(super) influence: HashSet<String>,
}

impl EffectiveItemTags {
    /// Builds an [`EffectiveItemTags`] set with no active influences.
    pub(super) fn from_tags(all: HashSet<String>) -> Self {
        Self {
            all,
            influence: HashSet::new(),
        }
    }
}

/// Returns the modifier source tables eligible for `base` in `game`.
///
/// `PoE` 1 tinctures, grafts, and charm jewels do not yet have dedicated modifier tables exported.
pub(super) fn allowed_sources_for_base(game: Game, base: &BaseItemDef) -> &'static [AffixSource] {
    match base.item_type.as_str() {
        "Jewel" => match base.sub_type.as_deref() {
            Some("Cluster") => &[AffixSource::ClusterJewel],
            Some("Abyss") => &[AffixSource::AbyssJewel],
            _ => &[AffixSource::Jewel],
        },
        "Flask" => match game {
            Game::Poe1 => &[AffixSource::Flask, AffixSource::Master],
            Game::Poe2 => &[AffixSource::Flask],
        },
        "Charm" => &[AffixSource::Charm],
        _ => match game {
            Game::Poe1 => &[AffixSource::Explicit, AffixSource::Master],
            Game::Poe2 => &[AffixSource::Explicit],
        },
    }
}

/// Maps a `PoE` 1 influence display name to its upstream tag key.
fn influence_key(display: &str) -> Option<&'static str> {
    match display.trim() {
        "Shaper" => Some("shaper"),
        "Elder" => Some("elder"),
        "Crusader" => Some("crusader"),
        "Redeemer" => Some("eyrie"),
        "Hunter" => Some("basilisk"),
        "Warlord" => Some("adjudicator"),
        "Searing Exarch" => Some("cleansing"),
        "Eater of Worlds" => Some("tangle"),
        _ => None,
    }
}

/// Resolves the cluster jewel skill spawn tag from raw item text when crafting a cluster jewel.
fn cluster_skill_tag(raw_text: &str, base_name: &str, data: &GameDataBundle) -> Option<String> {
    let cluster = data.cluster_jewel_by_base(base_name)?;
    for line in raw_text.lines().map(str::trim) {
        if let Some(skill_id) = line.strip_prefix("Cluster Jewel Skill:")
            && let Some(skill) = cluster
                .skills
                .iter()
                .find(|skill| skill.id.eq_ignore_ascii_case(skill_id.trim()))
        {
            return Some(skill.tag.clone());
        }
    }
    let enchants: Vec<String> = raw_text
        .lines()
        .map(strip_mod_prefixes)
        .filter(|line| line.starts_with("Added Small Passive Skills grant:"))
        .map(str::to_owned)
        .collect();
    if enchants.is_empty() {
        return None;
    }
    cluster
        .skills
        .iter()
        .find(|skill| {
            !skill.enchant.is_empty()
                && skill.enchant.iter().all(|expected| {
                    enchants
                        .iter()
                        .any(|actual| actual.eq_ignore_ascii_case(expected))
                })
        })
        .map(|skill| skill.tag.clone())
}

fn strip_mod_prefixes(line: &str) -> &str {
    let mut rest = line.trim();
    while let Some(after) = rest.strip_prefix('{') {
        let Some((_, tail)) = after.split_once('}') else {
            break;
        };
        rest = tail.trim();
    }
    rest
}

fn insert_influence_tags(base: &BaseItemDef, influences: &[String], tags: &mut EffectiveItemTags) {
    for display in influences {
        let Some(key) = influence_key(display) else {
            continue;
        };
        if let Some(tag) = base.influence_tags.get(key) {
            tags.all.insert(tag.clone());
            tags.influence.insert(tag.clone());
            continue;
        }
        for base_tag in &base.tags {
            if base_tag != "default" {
                let fallback = format!("{base_tag}_{key}");
                tags.all.insert(fallback.clone());
                tags.influence.insert(fallback);
            }
        }
    }
}

/// Computes the effective spawn-weight tag set for an item.
pub(super) fn effective_item_tags(
    game: Game,
    base: &BaseItemDef,
    craft: &ItemCraftState,
    raw_text: &str,
    data: &GameDataBundle,
) -> EffectiveItemTags {
    let mut all: HashSet<String> = base.tags.iter().cloned().collect();
    all.insert("default".to_owned());
    let mut tags = EffectiveItemTags::from_tags(all);
    if game != Game::Poe1 {
        return tags;
    }
    insert_influence_tags(base, &craft.influences, &mut tags);
    if base.sub_type.as_deref() == Some("Cluster")
        && let Some(skill_tag) = cluster_skill_tag(raw_text, &base.name, data)
    {
        tags.all.insert(skill_tag);
    }
    tags
}

fn is_elevated_affix(affix: &ItemAffixDef) -> bool {
    affix.affix_name.contains("Elevated")
}

/// Computes the spawn weight of `affix` for a base item with `tags`.
///
/// Mirrors upstream `ItemClass:GetModSpawnWeight`: the first matching key in `weight_keys` sets
/// the base weight (0 prevents rolling; Maven `Elevated` affixes matched by an active influence
/// tag receive weight 1000), and the first matching key in `weight_multiplier_keys` scales it by
/// `multiplier / 100`. Crafting-bench (`Master`) modifiers match by `allowed_types`.
pub(super) fn affix_spawn_weight(
    affix: &ItemAffixDef,
    base: Option<&BaseItemDef>,
    tags: &EffectiveItemTags,
) -> Option<u32> {
    if affix.source == AffixSource::Master {
        let base = base?;
        let matches_base = affix
            .allowed_types
            .iter()
            .any(|allowed| allowed == &base.item_type)
            || (base.tags.iter().any(|tag| tag == "rapier")
                && affix
                    .allowed_types
                    .iter()
                    .any(|allowed| allowed == "Thrusting One Handed Sword"));
        return matches_base.then_some(1);
    }
    let elevated = is_elevated_affix(affix);
    let base_weight = affix
        .weight_keys
        .iter()
        .zip(&affix.weight_vals)
        .find_map(|(key, &val)| {
            if !tags.all.contains(key) {
                return None;
            }
            if elevated && tags.influence.contains(key) {
                Some(1000)
            } else {
                Some(val)
            }
        })
        .unwrap_or(0);
    if base_weight == 0 {
        return None;
    }
    if affix.weight_multiplier_keys.is_empty() {
        return Some(base_weight);
    }
    let multiplier = affix
        .weight_multiplier_keys
        .iter()
        .zip(&affix.weight_multiplier_vals)
        .find_map(|(key, &val)| tags.all.contains(key).then_some(val))
        .unwrap_or(100);
    let scaled =
        u32::try_from(u64::from(base_weight) * u64::from(multiplier) / 100).unwrap_or(u32::MAX);
    (scaled > 0).then_some(scaled)
}

/// Returns all prefix/suffix affix candidates rollable on `base` for `sources` and `tags`.
pub(super) fn rollable_affix_candidates<'a>(
    data: &'a GameDataBundle,
    base: &BaseItemDef,
    sources: &[AffixSource],
    tags: &EffectiveItemTags,
) -> Vec<&'a ItemAffixDef> {
    data.item_affixes
        .iter()
        .filter(|affix| {
            sources.contains(&affix.source)
                && matches!(affix.affix_type, AffixType::Prefix | AffixType::Suffix)
                && affix_spawn_weight(affix, Some(base), tags).is_some()
        })
        .collect()
}

/// Parses `Item Level: <n>` from raw item text.
pub(super) fn parse_item_level(raw_text: &str) -> Option<u16> {
    raw_text.lines().find_map(|line| {
        line.trim()
            .strip_prefix("Item Level:")
            .and_then(|rest| rest.trim().parse::<u16>().ok())
    })
}

fn matches_search(affix: &ItemAffixDef, needle: &str) -> bool {
    affix.affix_name.to_ascii_lowercase().contains(needle)
        || affix.group.to_ascii_lowercase().contains(needle)
        || affix
            .lines
            .iter()
            .any(|line| line.to_ascii_lowercase().contains(needle))
        || affix
            .mod_tags
            .iter()
            .any(|tag| tag.to_ascii_lowercase().contains(needle))
}

type AffixGroupKey = (AffixType, AffixSource, String);
type WeightedAffix<'a> = (&'a ItemAffixDef, u32);

/// Groups weighted affix candidates by `(affix_type, source, group)` and sorts tiers highest first.
pub(super) fn group_affixes<'a>(
    entries: impl IntoIterator<Item = WeightedAffix<'a>>,
) -> Vec<AffixGroupOption> {
    let mut grouped: BTreeMap<AffixGroupKey, Vec<WeightedAffix<'a>>> = BTreeMap::new();
    for (affix, weight) in entries {
        let group = affix_group_key(affix).to_owned();
        grouped
            .entry((affix.affix_type, affix.source, group))
            .or_default()
            .push((affix, weight));
    }
    let mut groups: Vec<AffixGroupOption> = grouped
        .into_iter()
        .map(|((affix_type, source, group), mut items)| {
            items.sort_by(|(a, _), (b, _)| b.level.cmp(&a.level).then_with(|| a.id.cmp(&b.id)));
            let display_label = items
                .first()
                .map_or_default(|(affix, _)| affix.lines.join(" / "));
            let mod_tags = items
                .first()
                .map_or_default(|(affix, _)| affix.mod_tags.clone());
            let tiers = items
                .into_iter()
                .map(|(affix, weight)| AffixTierOption {
                    id: affix.id.clone(),
                    affix_name: affix.affix_name.clone(),
                    level: affix.level,
                    lines: affix.lines.clone(),
                    weight,
                })
                .collect();
            AffixGroupOption {
                group,
                affix_type,
                source,
                display_label,
                mod_tags,
                tiers,
            }
        })
        .collect();
    groups.sort_by(|a, b| {
        a.affix_type
            .cmp(&b.affix_type)
            .then_with(|| a.source.cmp(&b.source))
            .then_with(|| {
                a.display_label
                    .to_ascii_lowercase()
                    .cmp(&b.display_label.to_ascii_lowercase())
            })
            .then_with(|| a.group.cmp(&b.group))
    });
    groups
}

fn matches_query_filters(
    affix: &ItemAffixDef,
    query: &AffixQuery,
    sources: &[AffixSource],
    search: Option<&str>,
) -> bool {
    if !sources.contains(&affix.source) {
        return false;
    }
    if query.source.is_some_and(|source| affix.source != source) {
        return false;
    }
    let type_ok = match query.affix_type {
        Some(expected) => affix.affix_type == expected,
        None => matches!(affix.affix_type, AffixType::Prefix | AffixType::Suffix),
    };
    if !type_ok {
        return false;
    }
    if query.max_level.is_some_and(|max| affix.level > max) {
        return false;
    }
    search.is_none_or(|needle| matches_search(affix, needle))
}

impl AppState {
    /// Returns the rollable and craftable affix groups for `item_id` filtered by `query`.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, the game bundle for the build's game is not loaded,
    /// `item_id` is missing, or the item's base type cannot be resolved in the loaded bundle.
    pub fn available_item_affixes(
        &self,
        item_id: u32,
        query: &AffixQuery,
    ) -> Result<ItemAffixPool, AppError> {
        let doc = self.active_build_ref()?;
        let bundle = self
            .bundle(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        let raw = find_item_ref(doc, item_id)?;
        let data = &bundle.data;
        let editor = CraftText::new(doc.game, raw, Some(data));
        let craft = &editor.properties;
        let base =
            resolve_item_base(doc.game, &raw.text, &craft.base_name, data).ok_or_else(|| {
                AppError::InvalidInput(format!(
                    "unknown base item '{}' for affix lookup",
                    craft.base_name
                ))
            })?;
        let sources = allowed_sources_for_base(doc.game, base);
        let tags = effective_item_tags(doc.game, base, craft, &raw.text, data);
        let search = query
            .search
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_ascii_lowercase);

        let all_candidates = rollable_affix_candidates(data, base, sources, &tags);
        let mod_lines = editor.affix_match_lines();
        let existing = analyze_existing_mods(&mod_lines, &all_candidates);

        let matched: Vec<(&ItemAffixDef, u32)> = data
            .item_affixes
            .iter()
            .filter(|affix| matches_query_filters(affix, query, sources, search.as_deref()))
            .filter_map(|affix| {
                let weight = affix_spawn_weight(affix, Some(base), &tags)?;
                Some((affix, weight))
            })
            .collect();

        let mut groups = group_affixes(matched);
        let total_groups = groups.len();
        let limit = query.limit.unwrap_or(DEFAULT_AFFIX_GROUP_LIMIT);
        let truncated = total_groups > limit;
        groups.truncate(limit);
        let (max_prefixes, max_suffixes) =
            affix_slot_limits(doc.game, &craft.rarity, base, craft.corrupted);

        Ok(ItemAffixPool {
            item_id,
            base_name: base.name.clone(),
            item_level: parse_item_level(&raw.text),
            prefix_count: existing.prefix_count,
            suffix_count: existing.suffix_count,
            max_prefixes,
            max_suffixes,
            active_groups: existing.active_groups,
            total_groups,
            truncated,
            groups,
        })
    }
}
