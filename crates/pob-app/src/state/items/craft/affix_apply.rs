//! Applying structured affixes from the game data pool onto build items.

use pob_data_gen::game_data::{AffixSource, BaseItemDef, ItemAffixDef};
use serde::{Deserialize, Serialize};

use super::super::controls::{find_item_mut, find_item_ref};
use super::affix_pool::{affix_spawn_weight, allowed_sources_for_base, effective_item_tags};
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
    /// Optional zero-based modifier index in `ItemCraftState::mods` to remove before adding.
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

fn promoted_rarity(base: Option<&BaseItemDef>) -> &'static str {
    let is_magic_only =
        base.is_some_and(|def| matches!(def.item_type.as_str(), "Flask" | "Charm" | "Tincture"));
    if is_magic_only { "MAGIC" } else { "RARE" }
}

impl AppState {
    /// Applies a structured affix from the loaded game data bundle to `item_id`.
    ///
    /// Promotes `NORMAL` items to `RARE` (or `MAGIC` for flasks, charms, and tinctures), adds all
    /// lines of the selected affix tier with the resolved modifier tag, and records one undo step.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, the game bundle is not loaded, `item_id` does not
    /// exist, `affix_id` is unknown or cannot roll on the item's base, `tag` is invalid, or
    /// `replace_mod_index` is out of range.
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
            let base = resolve_base(&editor.properties.base_name, data);
            if let Some(base) = base {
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
            }

            if editor.properties.rarity == "NORMAL" {
                let target_rarity = promoted_rarity(base);
                let name = (target_rarity == "RARE" && !editor.identity.unidentified)
                    .then(|| format!("Crafted {}", editor.properties.base_name));
                let promote = ItemCraftPatch {
                    rarity: Some(target_rarity.to_owned()),
                    name,
                    ..ItemCraftPatch::default()
                };
                editor.edit_identity(&promote)?;
            }

            if let Some(index) = request.replace_mod_index {
                let remove = ItemCraftPatch {
                    remove_mod_index: Some(index),
                    ..ItemCraftPatch::default()
                };
                editor.edit_mods(game, &remove, None)?;
            }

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
