//! Applying structured affixes from the game data pool onto build items.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::game_data::{AffixSource, AffixType, BaseItemDef, GameDataBundle, ItemAffixDef};

use super::identity::with_affix_identity;
use super::lookup::tier_affix;
use super::matching::{
    ExistingModSummary, affix_group_key, affix_slot_limits, analyze_existing_mods, families_overlap,
};
use super::pool::{affix_spawn_weight, effective_item_tags, rollable_affix_candidates};
use crate::build_state::items::craft::identity::resolve_item_base;
use crate::build_state::items::craft::source::item_sources;
use crate::build_state::items::craft::text::CraftText;
use crate::build_state::items::craft::{ItemCraftPatch, invalid};
use crate::build_state::items::display::{build_item_id, edited_item_mut, edited_item_ref};
use crate::build_state::items::{active_item_set_ref, compatible_item_slots};
use crate::{BuildError, BuildState};

/// Request to add a structured affix on an item.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApplyAffixRequest {
    /// Identifier of the affix tier ([`crate::AffixTierOption::id`]).
    pub affix_id: String,
    /// Optional modifier tag override (`explicit`, `crafted`, `fractured`, or `custom`). A custom
    /// modifier, as upstream "Add modifier..." adds it, takes no affix slot.
    ///
    /// Defaults to `crafted` for crafting-bench (`Master`) affixes, `desecrated` for `Desecrated`
    /// affixes, `fractured` for `Bloodmarked` affixes, and `explicit` otherwise. Affixes that are
    /// not prefixes or suffixes have no tag.
    pub tag: Option<String>,
}

/// Item texts with one more affix, and the slot that compares them (upstream
/// `GetComparisonSlotNameForItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemAffixPreviews {
    /// The slot of the item in the calculated weapon set of the active item set, or else the first
    /// slot of that weapon set that it fits. `None` for a jewel outside a slot: then each place
    /// that it fits compares it.
    pub slot: Option<String>,
    /// The item text without the affixes, which the stat changes of each text compare against.
    pub base: String,
    /// The item text after each affix. `None` when the affix cannot be added.
    pub texts: Vec<Option<String>>,
}

fn resolved_tag(affix: &ItemAffixDef, requested: Option<&str>) -> Result<String, BuildError> {
    let Some(tag) = requested else {
        let default_tag = match affix.source {
            AffixSource::Master => "crafted",
            AffixSource::Desecrated => "desecrated",
            AffixSource::Bloodmarked => "fractured",
            _ => "explicit",
        };
        return Ok(default_tag.to_owned());
    };
    let lower = tag.trim().to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "explicit" | "crafted" | "fractured" | "custom"
    ) {
        Ok(lower)
    } else {
        Err(invalid(format!(
            "affix tag must be explicit, crafted, fractured, or custom (got '{tag}')"
        )))
    }
}

fn promoted_rarity(base: &BaseItemDef) -> &'static str {
    let is_magic_only = matches!(
        base.item_type.as_str(),
        "Flask" | "Charm" | "Tincture" | "Prospero's Coin"
    );
    if is_magic_only { "MAGIC" } else { "RARE" }
}

fn validate_affix_slot_and_group(
    affix: &ItemAffixDef,
    existing: &ExistingModSummary,
    max_prefixes: usize,
    max_suffixes: usize,
) -> Result<(), BuildError> {
    if !matches!(affix.affix_type, AffixType::Prefix | AffixType::Suffix) {
        return Ok(());
    }
    let group = affix_group_key(affix);
    if existing.active_groups.iter().any(|active| active == group) {
        return Err(invalid(format!(
            "item already has an affix in group '{group}'"
        )));
    }
    if existing
        .affixes
        .iter()
        .any(|matched| families_overlap(&affix.families, &matched.affix.families))
    {
        return Err(invalid(format!(
            "item already has an affix of the same family as '{}'",
            affix.id
        )));
    }
    match affix.affix_type {
        AffixType::Prefix if existing.prefix_count >= max_prefixes => Err(invalid(format!(
            "item already has {}/{max_prefixes} prefixes",
            existing.prefix_count
        ))),
        AffixType::Suffix if existing.suffix_count >= max_suffixes => Err(invalid(format!(
            "item already has {}/{max_suffixes} suffixes",
            existing.suffix_count
        ))),
        _ => Ok(()),
    }
}

/// The tags before each line of an affix, for catalysts and magnitudes, and `flag`.
pub(in crate::build_state::items::craft) fn affix_line_prefix(
    affix: &ItemAffixDef,
    flag: &str,
) -> String {
    let tags = if affix.mod_tags.is_empty() {
        String::new()
    } else {
        format!("{{tags:{}}}", affix.mod_tags.join(","))
    };
    let slot = match affix.affix_type {
        AffixType::Prefix => "{prefix}",
        AffixType::Suffix => "{suffix}",
        _ => "",
    };
    format!("{tags}{slot}{flag}")
}

impl CraftText {
    /// Adds the `lines` of a prefix or a suffix.
    fn insert_affix(&mut self, affix: &ItemAffixDef, lines: &[String], tag: &str) {
        let flag = if tag == "explicit" {
            String::new()
        } else {
            format!("{{{tag}}}")
        };
        let prefix = affix_line_prefix(affix, &flag);
        for line in lines {
            self.insert_mod(format!("{prefix}{line}"), false);
        }
        self.refresh_implicit_header();
    }
}

/// The slot of the item in the calculated weapon set, or else the first compatible slot in that
/// weapon set (upstream `GetComparisonSlotNameForItem`). `PoE` 1 items ignore weapon sets.
pub(in crate::build_state::items::craft) fn comparison_slot(
    state: &BuildState,
    doc: &BuildDocument,
    item_id: Option<u32>,
    raw: &RawItem,
    data: &GameDataBundle,
) -> Option<String> {
    let set = active_item_set_ref(doc);
    let slots = set.map_or(&[][..], |set| set.slots.as_slice());
    let output = (doc.game == Game::Poe2)
        .then(|| state.game_data(doc.game))
        .flatten()
        .and_then(|data| state.evaluate_cached_output(doc, data).ok());
    let weapon_set = output.as_ref().map_or_else(
        || set.map_or(1, |set| set.weapon_set),
        |output| output.weapon_set,
    );
    if let Some(slot) = slots.iter().find(|slot| {
        Some(slot.item_id) == item_id
            && (doc.game == Game::Poe1
                || pob_poe2::calc::weapon_slot_in_use(&slot.name, weapon_set))
    }) {
        return Some(slot.name.clone());
    }
    compatible_item_slots(doc.game, raw, Some(data))
        .into_iter()
        .find(|slot| doc.game == Game::Poe1 || pob_poe2::calc::weapon_slot_in_use(slot, weapon_set))
}

/// The item `raw` with the affix of `request` added (upstream `ItemClass:Craft` after an affix
/// choice).
fn affixed_item(
    game: Game,
    game_data: &crate::GameData,
    raw: &RawItem,
    request: &ApplyAffixRequest,
) -> Result<RawItem, BuildError> {
    let data = &game_data.data;
    let (affix, lines) = tier_affix(game, data, &request.affix_id)?;
    let tag = resolved_tag(affix, request.tag.as_deref())?;

    let mut editor = CraftText::new(game, raw, Some(game_data));
    let base = resolve_item_base(game, &raw.text, &editor.properties.base_name, game_data)
        .ok_or_else(|| {
            invalid(format!(
                "unknown base item '{}' for affix application",
                editor.properties.base_name
            ))
        })?;
    let sources = item_sources(game, base, &editor.properties);
    let tags = effective_item_tags(game, base, &editor.properties, &raw.text, game_data);
    if !sources.contains(&affix.source) || affix_spawn_weight(affix, Some(base), &tags).is_none() {
        return Err(invalid(format!(
            "affix '{}' cannot be applied to '{}'",
            affix.id, base.name
        )));
    }

    if !matches!(affix.affix_type, AffixType::Prefix | AffixType::Suffix) {
        let rivals: Vec<_> = data
            .item_affixes
            .iter()
            .filter(|other| {
                other.affix_type == affix.affix_type
                    && affix_spawn_weight(other, Some(base), &tags).is_some()
            })
            .collect();
        editor.insert_special(game, affix, &rivals, Some(data))?;
        return Ok(editor.finish(game, raw, Some(game_data)));
    }

    let effective_rarity = if editor.properties.rarity == "NORMAL" {
        let target_rarity = promoted_rarity(base);
        let name = (target_rarity == "RARE" && !editor.identity.unidentified)
            .then(|| format!("Crafted {}", editor.properties.base_name));
        let promote = ItemCraftPatch {
            rarity: Some(target_rarity.to_owned()),
            name,
            ..ItemCraftPatch::default()
        };
        editor.edit_identity(&promote)?;
        // Upstream crafts a magic or rare item that "Craft item" makes from a base.
        editor.set_properties(
            |line| line.starts_with("Crafted:"),
            ["Crafted: true".to_owned()],
        );
        target_rarity
    } else {
        editor.properties.rarity.as_str()
    };

    let (max_prefixes, max_suffixes) =
        affix_slot_limits(game, effective_rarity, base, editor.properties.corrupted);

    let remaining_mods = editor.affix_match_lines();
    let candidates = rollable_affix_candidates(data, base, &sources, &tags);
    let existing = analyze_existing_mods(&remaining_mods, &candidates);
    if tag != "custom" {
        validate_affix_slot_and_group(affix, &existing, max_prefixes, max_suffixes)?;
    }

    editor.insert_affix(affix, &lines, &tag);
    Ok(with_affix_identity(
        game,
        editor.finish(game, raw, Some(game_data)),
        game_data,
        None,
    ))
}

impl BuildState {
    /// Applies a structured affix from the loaded game data bundle to `item_id`.
    ///
    /// Promotes `NORMAL` items to `RARE` (`MAGIC` for flasks/charms/tinctures), enforces base
    /// eligibility, group exclusion, and prefix/suffix slot limits, and records one undo step.
    ///
    /// # Errors
    ///
    /// Fails if the build or game data is missing, `item_id` or the base is unknown, the affix
    /// cannot roll, `tag` is invalid, or group or slot limits are exceeded.
    pub fn apply_item_affix(
        &mut self,
        item_id: u32,
        request: &ApplyAffixRequest,
    ) -> Result<(), BuildError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            let game = doc.game;
            let game_data = state
                .game_data(game)
                .ok_or(BuildError::GameDataNotLoaded(game))?;
            let updated = affixed_item(game, game_data, edited_item_ref(state, item_id)?, request)?;
            *edited_item_mut(state, item_id)? = updated;
            Ok(())
        })
    }

    /// The text of `item_id` after each affix of `affix_ids` is added, without a change to the
    /// build. An affix that cannot be added has no text. The affix sort by stat and the hover
    /// compare of upstream's affix lists calculate the build with these texts.
    ///
    /// # Errors
    ///
    /// Fails if no build or game data is loaded, or `item_id` is unknown.
    pub fn item_affix_previews(
        &self,
        item_id: u32,
        affix_ids: &[String],
    ) -> Result<ItemAffixPreviews, BuildError> {
        let (doc, game_data, raw) = self.item_and_data(item_id)?;
        let slot = comparison_slot(
            self,
            doc,
            build_item_id(self, item_id),
            raw,
            &game_data.data,
        );
        let texts = affix_ids
            .iter()
            .map(|affix_id| {
                // Upstream compares an affix even when the item has no free slot for it.
                let request = ApplyAffixRequest {
                    affix_id: affix_id.clone(),
                    tag: Some("custom".to_owned()),
                };
                affixed_item(doc.game, game_data, raw, &request)
                    .ok()
                    .map(|item| item.text)
            })
            .collect();
        Ok(ItemAffixPreviews {
            slot,
            base: raw.text.clone(),
            texts,
        })
    }
}
