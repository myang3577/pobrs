//! Structured affix pool queries for `PoE` 1 and `PoE` 2 items.

use std::collections::{BTreeMap, HashSet};

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::game_data::{AffixSource, AffixType, BaseItemDef, GameDataBundle, ItemAffixDef};
use pob_format::search::SearchQuery;
use pob_poe1::item::ParsedItem;
use pob_poe2::calc::rune_influences;
use pob_poe2::item::parse_item;

use super::lookup::affix_tiers;
use super::matching::{affix_group_key, affix_slot_limits, analyze_existing_mods};
use crate::build_state::items::craft::ItemCraftState;
use crate::build_state::items::craft::identity::resolve_item_base;
use crate::build_state::items::craft::source::{allows_base, is_pool, item_sources};
use crate::build_state::items::craft::text::CraftText;
use crate::build_state::items::craft::unique_rules::ModRules;
use crate::build_state::items::display::edited_item_ref;
use crate::{BuildError, BuildState};

/// Default maximum number of affix groups returned by [`BuildState::available_item_affixes`].
pub const DEFAULT_AFFIX_GROUP_LIMIT: usize = 200;

/// Filter parameters for [`BuildState::available_item_affixes`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AffixQuery {
    /// Restrict results to one affix type.
    pub affix_type: Option<AffixType>,
    /// Restrict results to one source (defaults to the affix pools of the base when `None`).
    pub source: Option<AffixSource>,
    /// A search query (`pob_format::search`) matched against affix name, modifier lines, group,
    /// or tags.
    pub search: Option<String>,
}

/// One rollable or craftable tier within an affix group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AffixTierOption {
    /// Identifier of the tier: the id of its affix in the game data bundle. A tier of a
    /// Bloodmarked affix whose value is a name adds `#` and the value.
    pub id: String,
    /// Affix name (for example `of the Brute` or `Upgraded`).
    pub affix_name: String,
    /// Required item level.
    pub level: u16,
    /// Modifier text lines with roll ranges intact.
    pub lines: Vec<String>,
    /// The rolls of the tier: one for each value that rolls of a `PoE` 2 affix with more than
    /// one, else one for all of its values ([`super::ItemAffixSlot::ranges`]).
    pub rolls: usize,
    /// Computed spawn weight for the queried item.
    pub weight: u32,
}

/// Grouped affix tiers sharing a mutual-exclusion modifier group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AffixGroupOption {
    /// Mutual-exclusion group key.
    pub group: String,
    /// Modifier families of the tiers (`PoE` 2).
    pub families: Vec<String>,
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemAffixPool {
    /// Build item ID that was queried.
    pub item_id: u32,
    /// Resolved base item name.
    pub base_name: String,
    /// Item level parsed from the item text, if present.
    pub item_level: Option<u16>,
    /// Sources that have modifiers for the item, with the affix pools of its base first.
    pub sources: Vec<AffixSource>,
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
pub(in crate::build_state::items::craft) struct EffectiveItemTags {
    /// All active tags (base tags, `default`, active influence tags, cluster skill tag).
    pub(in crate::build_state::items::craft) all: HashSet<String>,
    /// Subset of `all` contributed by active item influences.
    pub(in crate::build_state::items::craft) influence: HashSet<String>,
    /// The modifier tags that the lines of the item allow.
    rules: ModRules,
}

impl EffectiveItemTags {
    /// Builds an [`EffectiveItemTags`] set with no active influences.
    pub(in crate::build_state::items::craft) fn from_tags(all: HashSet<String>) -> Self {
        Self {
            all,
            influence: HashSet::new(),
            rules: ModRules::default(),
        }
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

/// Adds the tags of `influences`, by display name, that `base` can have.
pub(super) fn insert_influence_tags<S: AsRef<str>>(
    base: &BaseItemDef,
    influences: &[S],
    tags: &mut EffectiveItemTags,
) {
    for display in influences {
        let Some(key) = influence_key(display.as_ref()) else {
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
pub(in crate::build_state::items::craft) fn effective_item_tags(
    game: Game,
    base: &BaseItemDef,
    craft: &ItemCraftState,
    raw_text: &str,
    game_data: &crate::GameData,
) -> EffectiveItemTags {
    let data = &game_data.data;
    let mut all: HashSet<String> = base.tags.iter().cloned().collect();
    all.insert("default".to_owned());
    let mut tags = EffectiveItemTags::from_tags(all);
    if game == Game::Poe2 {
        if let Ok(parser) = game_data.poe2_parser() {
            let influences = rune_influences(&parse_item(raw_text, parser), base);
            tags.all
                .extend(influences.iter().map(|&tag| tag.to_owned()));
        }
        return tags;
    }
    insert_influence_tags(base, &craft.influences, &mut tags);
    if let Ok(parser) = game_data.poe1_parser() {
        tags.rules = ModRules::of_poe1(&ParsedItem::parse(raw_text, parser), data);
    }
    if base.sub_type.as_deref() == Some("Cluster")
        && let Some(skill_tag) = cluster_skill_tag(raw_text, &base.name, data)
    {
        tags.all.insert(skill_tag);
    }
    tags
}

pub(super) fn is_elevated_affix(affix: &ItemAffixDef) -> bool {
    affix.affix_name.contains("Elevated")
}

/// Computes the spawn weight of `affix` for a base item with `tags`.
///
/// Mirrors upstream `ItemClass:GetModSpawnWeight`: the first matching key in `weight_keys` sets
/// the base weight (0 prevents rolling; Maven `Elevated` affixes matched by an active influence
/// tag receive weight 1000), and the first matching key in `weight_multiplier_keys` scales it by
/// `multiplier / 100`. Modifiers with `allowed_types` match by the base. Modifiers without both fit
/// each item of their source. A tag that a `Cannot roll …` line of the item names excludes the
/// modifier first.
pub(in crate::build_state::items::craft) fn affix_spawn_weight(
    affix: &ItemAffixDef,
    base: Option<&BaseItemDef>,
    tags: &EffectiveItemTags,
) -> Option<u32> {
    if !tags.rules.allows(&affix.mod_tags) {
        return None;
    }
    if !affix.allowed_types.is_empty() {
        return allows_base(affix, base?).then_some(1);
    }
    if affix.weight_keys.is_empty() {
        return Some(1);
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
pub(in crate::build_state::items::craft) fn rollable_affix_candidates<'a>(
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
pub(in crate::build_state::items::craft) fn parse_item_level(raw_text: &str) -> Option<u16> {
    raw_text.lines().find_map(|line| {
        line.trim()
            .strip_prefix("Item Level:")
            .and_then(|rest| rest.trim().parse::<u16>().ok())
    })
}

fn matches_search(affix: &ItemAffixDef, search: &SearchQuery) -> bool {
    let lines: Vec<&str> = [affix.affix_name.as_str(), affix.group.as_str()]
        .into_iter()
        .chain(affix.lines.iter().map(String::as_str))
        .chain(affix.mod_tags.iter().map(String::as_str))
        .collect();
    search.matches_text(&lines)
}

type AffixGroupKey = (AffixType, AffixSource, String);
type WeightedAffix<'a> = (&'a ItemAffixDef, u32);

/// Groups weighted affix candidates by `(affix_type, source, group)` and sorts tiers highest first.
pub(in crate::build_state::items::craft) fn group_affixes<'a>(
    game: Game,
    entries: impl IntoIterator<Item = WeightedAffix<'a>>,
    data: &GameDataBundle,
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
            let families = items
                .first()
                .map_or_default(|(affix, _)| affix.families.clone());
            let tiers = items
                .into_iter()
                .flat_map(|(affix, weight)| affix_tiers(game, affix, weight, data))
                .collect();
            AffixGroupOption {
                group,
                families,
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
    search: Option<&SearchQuery>,
) -> bool {
    query
        .source
        .map_or_else(|| is_pool(affix.source), |source| affix.source == source)
        && query
            .affix_type
            .is_none_or(|affix_type| affix.affix_type == affix_type)
        && search.is_none_or(|search| matches_search(affix, search))
}

impl BuildState {
    /// The active build, its game data, and its item `item_id`.
    pub(in crate::build_state::items::craft) fn item_and_data(
        &self,
        item_id: u32,
    ) -> Result<(&BuildDocument, &crate::GameData, &RawItem), BuildError> {
        let doc = self.active_build_ref()?;
        let game_data = self
            .game_data(doc.game)
            .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
        Ok((doc, game_data, edited_item_ref(self, item_id)?))
    }

    /// Returns the rollable and craftable affix groups for `item_id` filtered by `query`.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, the build's game data is not loaded,
    /// `item_id` is missing, or the item's base type cannot be resolved in the loaded data.
    pub fn available_item_affixes(
        &self,
        item_id: u32,
        query: &AffixQuery,
    ) -> Result<ItemAffixPool, BuildError> {
        let (doc, game_data, raw) = self.item_and_data(item_id)?;
        let data = &game_data.data;
        let editor = CraftText::new(doc.game, raw, Some(game_data));
        let craft = &editor.properties;
        let base = resolve_item_base(doc.game, &raw.text, &craft.base_name, game_data).ok_or_else(
            || {
                BuildError::InvalidInput(format!(
                    "unknown base item '{}' for affix lookup",
                    craft.base_name
                ))
            },
        )?;
        let sources = item_sources(doc.game, base, craft);
        let tags = effective_item_tags(doc.game, base, craft, &raw.text, game_data);
        let search = query
            .search
            .as_deref()
            .map(SearchQuery::parse)
            .filter(|search| !search.is_empty());

        let all_candidates = rollable_affix_candidates(data, base, &sources, &tags);
        let mod_lines = editor.affix_match_lines();
        let existing = analyze_existing_mods(&mod_lines, &all_candidates);

        let available: Vec<(&ItemAffixDef, u32)> = data
            .item_affixes
            .iter()
            .filter(|affix| sources.contains(&affix.source))
            .filter_map(|affix| {
                let weight = affix_spawn_weight(affix, Some(base), &tags)?;
                Some((affix, weight))
            })
            .collect();
        let matched = available
            .iter()
            .copied()
            .filter(|(affix, _)| matches_query_filters(affix, query, search.as_ref()));

        let mut groups = group_affixes(doc.game, matched, data);
        let total_groups = groups.len();
        let limit = DEFAULT_AFFIX_GROUP_LIMIT;
        let truncated = total_groups > limit;
        groups.truncate(limit);
        let (max_prefixes, max_suffixes) =
            affix_slot_limits(doc.game, &craft.rarity, base, craft.corrupted);

        Ok(ItemAffixPool {
            item_id,
            base_name: base.name.clone(),
            item_level: parse_item_level(&raw.text),
            sources: sources
                .into_iter()
                .filter(|source| available.iter().any(|(affix, _)| affix.source == *source))
                .collect(),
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
