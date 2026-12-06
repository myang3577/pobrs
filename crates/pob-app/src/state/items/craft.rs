//! Structured edits and metadata for the active build's item text.

use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};
use serde::{Deserialize, Deserializer, Serialize};

use super::controls::{find_item_mut, find_item_ref};
use super::craft_text::CraftText;
use crate::{AppError, AppState, is_jewel_text};

/// A modifier and its item text tag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaggedModLine {
    /// One of `explicit`, `crafted`, `fractured`, `implicit`, or `enchant`.
    pub tag: String,
    /// Modifier text.
    pub text: String,
}

/// Changes to apply to an item. Omitted fields keep their current values.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemCraftPatch {
    /// Item rarity: `NORMAL`, `MAGIC`, `RARE`, or `UNIQUE`, ignoring case.
    pub rarity: Option<String>,
    /// Title of a rare or unique item.
    pub name: Option<String>,
    /// Base to use in the item header.
    pub base_name: Option<String>,
    /// Item quality from 0 to 30.
    pub quality: Option<u32>,
    /// Whether the item is corrupted. Clearing this flag also clears twice corrupted.
    pub corrupted: Option<bool>,
    /// Whether a `PoE` 2 item is twice corrupted.
    pub twice_corrupted: Option<bool>,
    /// Whether the item is mirrored.
    pub mirrored: Option<bool>,
    /// Notable to allocate. An explicit null clears the existing anoint.
    #[serde(
        default,
        deserialize_with = "nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub anoint: Option<Option<String>>,
    /// Catalyst for a `PoE` 1 jewellery item. An explicit null clears the catalyst and its quality.
    #[serde(
        default,
        deserialize_with = "nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub catalyst: Option<Option<String>>,
    /// Catalyst quality from 0 to 20.
    pub catalyst_quality: Option<u32>,
    /// Up to two influence names, for `PoE` 1 items.
    pub influences: Option<Vec<String>>,
    /// Whether a `PoE` 1 item is synthesised.
    pub synthesised: Option<bool>,
    /// Socket layout. An empty string clears the edited socket type.
    pub sockets: Option<String>,
    /// Modifier to add to the item.
    pub add_mod: Option<TaggedModLine>,
    /// Zero-based index in `ItemCraftState::mods` before the patch is applied.
    pub remove_mod_index: Option<usize>,
}

#[expect(clippy::option_option, reason = "presence and value are independent")]
fn nullable<'de, D: Deserializer<'de>>(value: D) -> Result<Option<Option<String>>, D::Error> {
    Option::deserialize(value).map(Some)
}

/// Current item properties and modifiers for the crafting editor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[expect(clippy::struct_excessive_bools, reason = "independent item flags")]
pub struct ItemCraftState {
    /// Uppercase rarity name as used in item text.
    pub rarity: String,
    /// Rare or unique item title, or displayed name for normal and magic items.
    pub name: String,
    /// Item base name.
    pub base_name: String,
    /// Item quality, if present.
    pub quality: Option<u32>,
    /// Whether the item is corrupted.
    pub corrupted: bool,
    /// Whether the item is twice corrupted.
    pub twice_corrupted: bool,
    /// Whether the item is mirrored.
    pub mirrored: bool,
    /// Notable allocated by the item's anoint.
    pub anoint: Option<String>,
    /// Current catalyst name.
    pub catalyst: Option<String>,
    /// Current catalyst quality, when specified.
    pub catalyst_quality: Option<u32>,
    /// Influence names without the ` Item` suffix.
    pub influences: Vec<String>,
    /// Whether the item is synthesised.
    pub synthesised: bool,
    /// Socket layout in item text syntax.
    pub sockets: String,
    /// Removable modifiers in item text order.
    pub mods: Vec<TaggedModLine>,
}

/// Reads the crafting properties of an item without requiring a game data bundle.
#[must_use]
pub fn item_craft_state(game: Game, raw: &RawItem) -> ItemCraftState {
    CraftText::new(game, raw, None).properties
}

/// Rewrites or clears the `Allocates <Notable>` anoint line on `raw` using the crafting editor.
pub(in crate::state) fn rewrite_item_anoint(
    game: Game,
    raw: &RawItem,
    data: Option<&GameDataBundle>,
    notable: Option<&str>,
) -> RawItem {
    let mut editor = CraftText::new(game, raw, data);
    let patch = ItemCraftPatch {
        anoint: Some(notable.map(str::to_owned)),
        ..ItemCraftPatch::default()
    };
    let _ = editor.edit_mods(game, &patch, notable);
    editor.finish(game, raw, data)
}

pub(super) fn invalid(message: impl Into<String>) -> AppError {
    AppError::InvalidInput(message.into())
}

pub(super) fn checked_text(text: &str) -> Result<&str, AppError> {
    let text = text.trim();
    if text.is_empty() || text.contains(['\n', '\r']) || text == "--------" {
        return Err(invalid("expected one nonempty line of item text"));
    }
    Ok(text)
}

fn resolve_anoint<'a>(
    notable: &'a str,
    tree: Option<&'a PassiveTreeData>,
) -> Result<&'a str, AppError> {
    let notable = checked_text(notable)?;
    let Some(tree) = tree else { return Ok(notable) };
    tree.nodes
        .iter()
        .find(|node| {
            node.kind == NodeKind::Notable
                && node.ascendancy_name.is_none()
                && node.name.eq_ignore_ascii_case(notable)
        })
        .map(|node| node.name.as_str())
        .ok_or_else(|| invalid(format!("unknown notable '{notable}'")))
}

fn validate_game(game: Game, patch: &ItemCraftPatch) -> Result<(), AppError> {
    if game == Game::Poe1 && patch.twice_corrupted.is_some() {
        return Err(invalid("twice corrupted requires PoE 2"));
    }
    if game == Game::Poe2
        && (patch.influences.is_some()
            || patch.synthesised.is_some()
            || patch.catalyst.is_some()
            || patch.catalyst_quality.is_some())
    {
        return Err(invalid(
            "influences, synthesis, and catalysts require PoE 1",
        ));
    }
    Ok(())
}

fn apply_patch(
    game: Game,
    editor: &mut CraftText,
    patch: &ItemCraftPatch,
    data: Option<&GameDataBundle>,
    tree: Option<&PassiveTreeData>,
) -> Result<(), AppError> {
    validate_game(game, patch)?;
    editor.edit_identity(patch)?;
    editor.edit_properties(game, patch, data)?;
    let anoint = patch
        .anoint
        .as_ref()
        .map(|value| {
            value
                .as_deref()
                .map(|name| resolve_anoint(name, tree))
                .transpose()
        })
        .transpose()?;
    editor.edit_mods(game, patch, anoint.flatten())
}

impl AppState {
    /// Applies a crafting patch to an equipped or unequipped item and records it for undo.
    ///
    /// # Errors
    ///
    /// Returns an error if the build or item is missing, the patch contains invalid values for
    /// the game or item, or an anoint is missing from the loaded passive tree.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the crafting API takes an owned patch"
    )]
    pub fn update_item_craft(
        &mut self,
        item_id: u32,
        patch: ItemCraftPatch,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            let raw = find_item_ref(doc, item_id)?;
            let game = doc.game;
            let data = state.bundle(game).map(|bundle| &bundle.data);
            let mut editor = CraftText::new(game, raw, data);
            apply_patch(game, &mut editor, &patch, data, state.active_tree())?;
            let updated = editor.finish(game, raw, data);
            let changed_base = patch.base_name.is_some();
            let unsocket = changed_base && !is_jewel_text(&updated.text);
            *find_item_mut(state, item_id)? = updated;
            if unsocket {
                for spec in &mut state.active_build_mut()?.specs {
                    spec.sockets.retain(|_, id| *id != item_id);
                }
            }
            Ok(())
        })
    }
}
