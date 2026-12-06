//! Applying structured affixes from the game data pool onto build items.

use pob_data_gen::game_data::{AffixSource, AffixType, BaseItemDef, ItemAffixDef};
use serde::{Deserialize, Serialize};

use super::super::controls::{find_item_mut, find_item_ref};
use super::affix_match::{
    ExistingModSummary, affix_group_key, affix_slot_limits, analyze_existing_mods,
};
use super::affix_pool::{
    affix_spawn_weight, allowed_sources_for_base, effective_item_tags, rollable_affix_candidates,
};
use super::identity::resolve_base;
use super::text::CraftText;
use super::{ItemCraftPatch, TaggedModLine, invalid};
use crate::{AppError, AppState};

/// Request to add or replace a structured affix on an item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplyAffixRequest {
    /// Identifier of the affix tier in `GameDataBundle::item_affixes`.
    pub affix_id: String,
    /// Optional modifier tag override (`explicit`, `crafted`, or `fractured`).
    ///
    /// Defaults to `crafted` for crafting-bench (`Master`) affixes and `explicit` otherwise.
    #[serde(default)]
    pub tag: Option<String>,
    /// Optional zero-based modifier line index in `ItemCraftState::mods` to remove before adding.
    ///
    /// Removes only that single modifier line; replacing a multi-line hybrid requires removing its
    /// other line separately.
    #[serde(default)]
    pub replace_mod_index: Option<usize>,
}

fn resolved_tag(affix: &ItemAffixDef, requested: Option<&str>) -> Result<String, AppError> {
    let Some(tag) = requested else {
        let default_tag = if affix.source == AffixSource::Master {
            "crafted"
        } else {
            "explicit"
        };
        return Ok(default_tag.to_owned());
    };
    let lower = tag.trim().to_ascii_lowercase();
    if matches!(lower.as_str(), "explicit" | "crafted" | "fractured") {
        Ok(lower)
    } else {
        Err(invalid(format!(
            "affix tag must be explicit, crafted, or fractured (got '{tag}')"
        )))
    }
}

fn promoted_rarity(base: &BaseItemDef) -> &'static str {
    let is_magic_only = matches!(base.item_type.as_str(), "Flask" | "Charm" | "Tincture");
    if is_magic_only { "MAGIC" } else { "RARE" }
}

fn validate_affix_slot_and_group(
    affix: &ItemAffixDef,
    existing: &ExistingModSummary,
    max_prefixes: usize,
    max_suffixes: usize,
) -> Result<(), AppError> {
    if !matches!(affix.affix_type, AffixType::Prefix | AffixType::Suffix) {
        return Ok(());
    }
    let group = affix_group_key(affix);
    if existing.active_groups.iter().any(|active| active == group) {
        return Err(invalid(format!(
            "item already has an affix in group '{group}'"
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

impl AppState {
    /// Applies a structured affix from the loaded game data bundle to `item_id`.
    ///
    /// Promotes `NORMAL` items to `RARE` (`MAGIC` for flasks/charms/tinctures), enforces base
    /// eligibility, group exclusion, and prefix/suffix slot limits, and records one undo step.
    ///
    /// # Errors
    ///
    /// Fails if no build/bundle is loaded, `item_id` or the base is unknown, the affix cannot
    /// roll, `tag` or `replace_mod_index` is invalid, or group/slot limits are exceeded.
    pub fn apply_item_affix(
        &mut self,
        item_id: u32,
        request: &ApplyAffixRequest,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            let game = doc.game;
            let bundle = state.bundle(game).ok_or(AppError::BundleNotLoaded(game))?;
            let data = &bundle.data;
            let raw = find_item_ref(doc, item_id)?;
            let affix_id = request.affix_id.trim();
            let affix = data
                .affix_by_id(affix_id)
                .ok_or_else(|| invalid(format!("unknown affix '{affix_id}'")))?;
            let tag = resolved_tag(affix, request.tag.as_deref())?;

            let mut editor = CraftText::new(game, raw, Some(data));
            let base = resolve_base(&editor.properties.base_name, data).ok_or_else(|| {
                invalid(format!(
                    "unknown base item '{}' for affix application",
                    editor.properties.base_name
                ))
            })?;
            let sources = allowed_sources_for_base(game, base);
            let tags = effective_item_tags(game, base, &editor.properties, &raw.text, data);
            if !sources.contains(&affix.source)
                || affix_spawn_weight(affix, Some(base), &tags).is_none()
            {
                return Err(invalid(format!(
                    "affix '{}' cannot be applied to '{}'",
                    affix.id, base.name
                )));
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
                target_rarity
            } else {
                editor.properties.rarity.as_str()
            };

            let (max_prefixes, max_suffixes) = affix_slot_limits(effective_rarity, &base.item_type);

            if let Some(index) = request.replace_mod_index {
                let remove = ItemCraftPatch {
                    remove_mod_index: Some(index),
                    ..ItemCraftPatch::default()
                };
                editor.edit_mods(game, &remove, None)?;
            }

            let remaining_mods: Vec<TaggedModLine> = editor
                .properties
                .mods
                .iter()
                .enumerate()
                .filter(|&(idx, _)| request.replace_mod_index != Some(idx))
                .map(|(_, line)| line.clone())
                .collect();
            let candidates = rollable_affix_candidates(data, base, sources, &tags);
            let existing = analyze_existing_mods(&remaining_mods, &candidates);
            validate_affix_slot_and_group(affix, &existing, max_prefixes, max_suffixes)?;

            for line in &affix.lines {
                let add = ItemCraftPatch {
                    add_mod: Some(TaggedModLine {
                        tag: tag.clone(),
                        text: line.clone(),
                    }),
                    ..ItemCraftPatch::default()
                };
                editor.edit_mods(game, &add, None)?;
            }

            let updated = editor.finish(game, raw, Some(data));
            *find_item_mut(state, item_id)? = updated;
            Ok(())
        })
    }
}
