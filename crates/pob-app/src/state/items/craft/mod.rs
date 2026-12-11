//! Structured edits and metadata for the active build's item text.

mod affix_apply;
mod affix_match;
#[cfg(test)]
mod affix_match_tests;
mod affix_pool;
#[cfg(test)]
mod affix_tests;
mod catalyst;
mod cluster;
#[cfg(test)]
mod cluster_tests;
pub(in crate::state) mod identity;
mod properties;
mod source;
mod special;
#[cfg(test)]
mod tests;
mod text;

pub use affix_apply::ApplyAffixRequest;
pub use affix_pool::{
    AffixGroupOption, AffixQuery, AffixTierOption, DEFAULT_AFFIX_GROUP_LIMIT, ItemAffixPool,
};
pub(super) use cluster::validate_cluster_destination_socket;
pub use cluster::{
    ClusterJewelAffixPool, ClusterJewelCatalog, ClusterJewelCraftSpec, ClusterJewelNotableOption,
};

use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};
use serde::{Deserialize, Deserializer, Serialize};

use self::catalyst::takes_poe2_catalyst;
use self::identity::{item_class_from_text, resolve_base, resolve_item_type};
use self::text::CraftText;
use super::controls::{find_item_mut, find_item_ref};
use super::reader::ItemReader;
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
    /// Upstream id of the new base, when several `PoE` 2 bases share `base_name`.
    pub base_type_id: Option<String>,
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
    /// Catalyst for a jewellery item or a `PoE` 2 jewel. An explicit null clears the catalyst and
    /// its quality.
    #[serde(
        default,
        deserialize_with = "nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub catalyst: Option<Option<String>>,
    /// Catalyst quality, from 0 to 20 in `PoE` 1 and to 50 in `PoE` 2.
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
    /// Item base name. The selected variant can set the base.
    pub base_name: String,
    /// The lines of the item text that give the base of a variant, when the variants have different
    /// bases.
    pub base_lines: Vec<String>,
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
    /// Whether this item can receive an anoint (`PoE` 1) or instill (`PoE` 2).
    pub can_anoint: bool,
    /// Whether this item can receive a catalyst.
    pub can_catalyst: bool,
    /// Whether this item can receive `PoE` 1 influences or synthesis.
    pub can_influence: bool,
    /// Whether this item can have sockets edited.
    pub can_socket: bool,
    /// Removable modifiers in item text order.
    pub mods: Vec<TaggedModLine>,
}

/// Capabilities derived from an item's base, class, and modifier lines.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent item capabilities"
)]
pub(super) struct CraftCapabilities {
    pub(super) can_anoint: bool,
    pub(super) can_catalyst: bool,
    pub(super) can_influence: bool,
    pub(super) can_socket: bool,
}

fn contains_word(text: &str, target: &str) -> bool {
    text.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphabetic())
        .any(|word| word == target)
}

fn has_anoint_mod_line(game: Game, line: &str) -> bool {
    let lower = line.trim().to_ascii_lowercase();
    if lower.contains("can be anointed") {
        return true;
    }
    game == Game::Poe2 && lower == "raven-touched"
}

fn is_talisman_poe1(
    base_name: &str,
    base: Option<&pob_data_gen::game_data::BaseItemDef>,
    has_talisman_tier: bool,
) -> bool {
    if let Some(base) = base {
        return base.sub_type.as_deref() == Some("Talisman")
            || base.tags.iter().any(|tag| tag == "talisman");
    }
    has_talisman_tier || contains_word(base_name, "talisman")
}

pub(super) fn item_can_anoint(
    game: Game,
    base_name: &str,
    item_class: Option<&str>,
    raw_text: &str,
    mods: &[TaggedModLine],
    data: Option<&GameDataBundle>,
    base_changed: bool,
) -> bool {
    let base = data.and_then(|bundle| resolve_base(base_name, bundle));
    let has_talisman_tier = !base_changed
        && raw_text
            .lines()
            .any(|line| line.trim().starts_with("Talisman Tier:"));
    if game == Game::Poe1 && is_talisman_poe1(base_name, base, has_talisman_tier) {
        return false;
    }
    let item_type = resolve_item_type(game, base_name, item_class, raw_text, data);
    if item_type.as_deref() == Some("Amulet") {
        return true;
    }
    if game == Game::Poe1 && base.is_some_and(|def| def.sub_type.as_deref() == Some("Blightcore")) {
        return true;
    }
    let implicit_grants = base
        .and_then(|def| def.implicit.as_deref())
        .is_some_and(|text| text.lines().any(|line| has_anoint_mod_line(game, line)));
    implicit_grants
        || mods
            .iter()
            .any(|line| has_anoint_mod_line(game, &line.text))
        || raw_text.lines().any(|line| has_anoint_mod_line(game, line))
}

fn has_socket_grant_mod(mods: &[TaggedModLine]) -> bool {
    mods.iter().any(|line| {
        let lower = line.text.to_ascii_lowercase();
        lower.contains("abyssal socket")
            || lower.contains("has 1 socket")
            || lower.contains("has 2 sockets")
            || lower.contains("as though it was")
    })
}

fn item_can_socket(
    base_name: &str,
    sockets: &str,
    item_type: Option<&str>,
    base: Option<&pob_data_gen::game_data::BaseItemDef>,
    mods: &[TaggedModLine],
) -> bool {
    if !sockets.trim().is_empty() || has_socket_grant_mod(mods) {
        return true;
    }
    if let Some(def) = base {
        return def.socket_limit.is_some_and(|limit| limit > 0);
    }
    match item_type {
        Some("Jewel" | "Flask" | "Tincture" | "Charm" | "Graft" | "Amulet" | "Quiver") => false,
        Some("Ring") => contains_word(base_name, "unset"),
        Some("Belt") => contains_word(base_name, "stygian") || contains_word(base_name, "vise"),
        _ => true,
    }
}

pub(super) fn compute_capabilities(
    game: Game,
    base_name: &str,
    raw_text: &str,
    sockets: &str,
    mods: &[TaggedModLine],
    data: Option<&GameDataBundle>,
) -> CraftCapabilities {
    let item_class = item_class_from_text(raw_text);
    let base = data.and_then(|bundle| resolve_base(base_name, bundle));
    let item_type = resolve_item_type(game, base_name, item_class, raw_text, data);
    let can_anoint = item_can_anoint(game, base_name, item_class, raw_text, mods, data, false);
    let can_catalyst = match game {
        Game::Poe1 => matches!(item_type.as_deref(), Some("Ring" | "Amulet" | "Belt")),
        Game::Poe2 => takes_poe2_catalyst(item_type.as_deref(), raw_text),
    };
    let can_influence = game == Game::Poe1
        && !matches!(
            item_type.as_deref(),
            Some("Jewel" | "Flask" | "Tincture" | "Charm" | "Graft")
        );
    let can_socket = item_can_socket(base_name, sockets, item_type.as_deref(), base, mods);
    CraftCapabilities {
        can_anoint,
        can_catalyst,
        can_influence,
        can_socket,
    }
}

/// Reads the crafting properties of an item without requiring a game data bundle.
#[must_use]
pub fn item_craft_state(game: Game, raw: &RawItem) -> ItemCraftState {
    item_craft_state_with_data(game, raw, None)
}

/// Reads the crafting properties of an item, resolving base capabilities from `data` when loaded.
#[must_use]
pub fn item_craft_state_with_data(
    game: Game,
    raw: &RawItem,
    data: Option<&GameDataBundle>,
) -> ItemCraftState {
    ItemReader::new(game, data).craft_state(raw)
}

/// Reads the crafting properties of an item with the shared base table of `reader`.
pub(in crate::state::items) fn craft_state_of(
    raw: &RawItem,
    reader: &ItemReader<'_>,
) -> ItemCraftState {
    CraftText::read(raw, reader).properties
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
    if game == Game::Poe2 && (patch.influences.is_some() || patch.synthesised.is_some()) {
        return Err(invalid("influences and synthesis require PoE 1"));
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
                .map(|name| {
                    let base_name = patch
                        .base_name
                        .as_deref()
                        .unwrap_or(&editor.properties.base_name);
                    let item_class = patch
                        .base_name
                        .is_none()
                        .then(|| editor.item_class())
                        .flatten();
                    let raw_text = editor.current_text();
                    if !item_can_anoint(
                        game,
                        base_name,
                        item_class,
                        &raw_text,
                        &editor.properties.mods,
                        data,
                        patch.base_name.is_some(),
                    ) {
                        return Err(invalid("this item cannot be anointed"));
                    }
                    resolve_anoint(name, tree)
                })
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
            apply_patch(game, &mut editor, &patch, data, state.active_tree()?)?;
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
