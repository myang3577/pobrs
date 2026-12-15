//! Structured edits and metadata for the active build's item text.

mod affix;
mod anoint;
mod catalyst;
mod cluster;
mod crucible;
pub use crucible::{CrucibleNode, CrucibleOption};
mod foulborn;
pub(in crate::state) mod identity;
mod properties;
pub use properties::SocketLimits;
mod source;
mod special;
#[cfg(test)]
mod tests;
mod text;
mod unique_rules;

pub use affix::pool::{
    AffixGroupOption, AffixQuery, AffixTierOption, DEFAULT_AFFIX_GROUP_LIMIT, ItemAffixPool,
};
pub use affix::{AffixSlotPatch, ApplyAffixRequest, ItemAffixPreviews, ItemAffixSlot};
pub(super) use cluster::validate_cluster_destination_socket;
pub use cluster::{
    ClusterNotablePlace, ClusterNotablePosition, ClusterPatch, ClusterSkillOption, ClusterState,
};

pub use anoint::AnointPatch;
use anoint::checked_notable;
pub(in crate::state) use anoint::rewrite_item_anoint;
pub use foulborn::{FoulbornMod, FoulbornPatch};
use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use serde::{Deserialize, Deserializer, Serialize};
pub use special::{
    AddImplicitRequest, CorruptItemRequest, CorruptModOption, CorruptMode, CorruptRollRangeEdit,
    CorruptRollRangeLine, CorruptSourceOptions, EnchantmentSkillGroup, EnchantmentSourceEntry,
    ImplicitGroupOption, ImplicitModOption, ImplicitSourceId, ImplicitSourceOptions,
    ItemCorruptOptions, ItemEnchantmentCatalog, ItemImplicitOptions,
};

use self::affix::identity::with_affix_identity;
use self::catalyst::takes_poe2_catalyst;
use self::identity::{item_class_from_text, resolve_base, resolve_item_type};
use self::properties::{CONQUEROR_INFLUENCE_COUNT, INFLUENCES};
use self::text::CraftText;
use super::display::{edited_item_mut, edited_item_ref};
use super::reader::ItemReader;
use crate::{AppError, AppState};

/// A modifier and its item text tag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaggedModLine {
    /// One of `explicit`, `crafted`, `fractured`, `custom`, `crucible`, `implicit`, or `enchant`.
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
    /// Item quality from 0 to 30.
    pub quality: Option<u32>,
    /// Anoint to set or clear.
    pub anoint: Option<AnointPatch>,
    /// Modifier of a unique item to swap with its Foulborn form.
    pub foulborn: Option<FoulbornPatch>,
    /// Enchantments of a cluster jewel.
    pub cluster: Option<ClusterPatch>,
    /// Modifier IDs at the five Crucible nodes. An empty ID clears a node.
    pub crucible: Option<crucible::Selections>,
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// Notables allocated by the anoints of the item.
    pub anoints: Vec<String>,
    /// Current catalyst name.
    pub catalyst: Option<String>,
    /// Current catalyst quality, when specified.
    pub catalyst_quality: Option<u32>,
    /// Influence names without the ` Item` suffix.
    pub influences: Vec<String>,
    /// Whether the item is synthesised.
    pub synthesised: bool,
    /// Socket layout in item text syntax. In `PoE` 1, it has the sockets that the base and the
    /// modifiers give to an item without a "Sockets:" line.
    pub sockets: String,
    /// The limits of the `PoE` 1 socket controls. `None` for `PoE` 2, whose sockets have no colour,
    /// and without game data.
    pub socket_limits: Option<SocketLimits>,
    /// Number of anoints (`PoE` 1) or instilled modifiers (`PoE` 2) that this item can have.
    pub anoint_slots: usize,
    /// Number of enchantments (`PoE` 1 only) that this item can have (0, 1, or 2).
    pub enchant_slots: usize,
    /// Whether the item can be corrupted via the Corrupt dialog.
    pub can_corrupt: bool,
    /// Whether the item can receive implicits via the Add Implicit dialog (`PoE` 1 only).
    pub can_add_implicit: bool,
    /// Modifiers of a unique item that have a Foulborn form.
    pub foulborn: Vec<FoulbornMod>,
    /// Enchantments of a cluster jewel that can be crafted.
    pub cluster: Option<ClusterState>,
    /// The notables of a crafted Large Cluster Jewel or of Megalomaniac, with their positions.
    pub cluster_notable_positions: Vec<ClusterNotablePosition>,
    /// The prefix slots, then the suffix slots, of a crafted magic or rare item. Empty for an
    /// item that is not crafted.
    pub affix_slots: Vec<ItemAffixSlot>,
    /// Whether this item can receive a catalyst.
    pub can_catalyst: bool,
    /// The influences that the influence drop-downs offer, in upstream order. Empty when the item
    /// cannot have influences.
    pub influence_options: Vec<String>,
    /// Whether this item can have sockets edited.
    pub can_socket: bool,
    /// Removable modifiers in item text order.
    pub mods: Vec<TaggedModLine>,
}

/// Dialog availability flags derived from an item's base and modifiers.
pub(super) struct CraftDialogCapabilities {
    pub(super) can_enchant: bool,
    pub(super) can_corrupt: bool,
    pub(super) can_add_implicit: bool,
}

/// Capabilities derived from an item's base, class, and modifier lines.
pub(super) struct CraftCapabilities {
    pub(super) can_catalyst: bool,
    pub(super) influence_options: Vec<String>,
    pub(super) can_socket: bool,
    pub(super) dialogs: CraftDialogCapabilities,
}

fn contains_word(text: &str, target: &str) -> bool {
    text.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphabetic())
        .any(|word| word == target)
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
        Some(
            "Jewel" | "Flask" | "Tincture" | "Charm" | "Graft" | "Amulet" | "Quiver"
            | "Prospero's Coin",
        ) => false,
        Some("Ring") => contains_word(base_name, "unset"),
        Some("Belt") => contains_word(base_name, "stygian") || contains_word(base_name, "vise"),
        _ => true,
    }
}

fn is_poe1_enchantable_type(item_type: &str) -> bool {
    matches!(
        item_type,
        "Helmet"
            | "Boots"
            | "Gloves"
            | "Belt"
            | "Body Armour"
            | "Flask"
            | "Bow"
            | "Claw"
            | "Dagger"
            | "Staff"
            | "Wand"
            | "One Handed Axe"
            | "One Handed Mace"
            | "One Handed Sword"
            | "Sceptre"
            | "Thrusting One Handed Sword"
            | "Fishing Rod"
            | "Two Handed Axe"
            | "Two Handed Mace"
            | "Two Handed Sword"
    )
}

#[expect(clippy::too_many_arguments, reason = "item capability inputs")]
pub(super) fn compute_capabilities(
    game: Game,
    base_name: &str,
    raw_text: &str,
    sockets: &str,
    mods: &[TaggedModLine],
    sanctified: bool,
    implicit_mods_locked: bool,
    data: Option<&GameDataBundle>,
) -> CraftCapabilities {
    let item_class = item_class_from_text(raw_text);
    let base = data.and_then(|bundle| resolve_base(base_name, bundle));
    let item_type = resolve_item_type(game, base_name, item_class, raw_text, data);
    let can_catalyst = match game {
        Game::Poe1 => matches!(item_type.as_deref(), Some("Ring" | "Amulet" | "Belt")),
        Game::Poe2 => takes_poe2_catalyst(item_type.as_deref(), raw_text),
    };
    let can_socket = item_can_socket(base_name, sockets, item_type.as_deref(), base, mods);
    let can_enchant = game == Game::Poe1
        && item_type
            .as_deref()
            .is_some_and(|kind| match data.map(|bundle| &bundle.enchantments) {
                Some(catalog) if !catalog.sources.is_empty() => {
                    (kind == "Helmet" && !catalog.helmet.is_empty())
                        || catalog.by_type.contains_key(kind)
                        || (catalog.helmet.is_empty()
                            && catalog.by_type.is_empty()
                            && is_poe1_enchantable_type(kind))
                }
                _ => is_poe1_enchantable_type(kind),
            });
    let can_corrupt = match game {
        Game::Poe1 => !matches!(item_type.as_deref(), Some("Flask" | "Viscera")),
        Game::Poe2 => {
            !sanctified
                && !matches!(
                    item_type.as_deref(),
                    Some("Flask" | "Charm" | "Transcendent Limb")
                )
        }
    };
    let can_add_implicit = game == Game::Poe1
        && !implicit_mods_locked
        && !matches!(
            item_type.as_deref(),
            Some("Flask" | "Tincture" | "Graft" | "Viscera")
        );
    CraftCapabilities {
        can_catalyst,
        influence_options: influence_options(game, item_type.as_deref(), raw_text),
        can_socket,
        dialogs: CraftDialogCapabilities {
            can_enchant,
            can_corrupt,
            can_add_implicit,
        },
    }
}

/// The influences that an item can have (upstream `itemLib.influenceInfo`): the Searing Exarch and
/// the Eater of Worlds only on armour and on items that name the Eater of Worlds.
fn influence_options(game: Game, item_type: Option<&str>, raw_text: &str) -> Vec<String> {
    let can_influence = game == Game::Poe1
        && !matches!(
            item_type,
            Some("Jewel" | "Flask" | "Tincture" | "Charm" | "Graft" | "Prospero's Coin")
        );
    if !can_influence {
        return Vec::new();
    }
    let eldritch = matches!(
        item_type,
        Some("Helmet" | "Body Armour" | "Gloves" | "Boots")
    ) || raw_text
        .to_ascii_lowercase()
        .contains("if the eater of worlds is dominant");
    let count = if eldritch {
        INFLUENCES.len()
    } else {
        CONQUEROR_INFLUENCE_COUNT
    };
    INFLUENCES[..count]
        .iter()
        .map(|&name| name.to_owned())
        .collect()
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

fn validate_game(game: Game, patch: &ItemCraftPatch) -> Result<(), AppError> {
    if game == Game::Poe2 && patch.influences.is_some() {
        return Err(invalid("influences require PoE 1"));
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
    if let Some(foulborn) = patch.foulborn {
        editor.set_foulborn(foulborn, data)?;
    }
    if let Some(cluster) = &patch.cluster {
        editor.set_cluster(cluster, data)?;
    }
    let notable = checked_notable(game, editor, patch, data, tree)?;
    editor.edit_mods(game, patch, notable)
}

/// Applies `patches` in order to a copy of `raw`, an item that is not in the build.
pub(in crate::state::items) fn crafted_item(
    game: Game,
    raw: &RawItem,
    patches: &[ItemCraftPatch],
    data: &GameDataBundle,
) -> Result<RawItem, AppError> {
    let mut item = raw.clone();
    for patch in patches {
        let mut editor = CraftText::new(game, &item, Some(data));
        apply_patch(game, &mut editor, patch, Some(data), None)?;
        item = editor.finish(game, &item, Some(data));
    }
    Ok(item)
}

/// `raw` with `lines` added to its implicit block. Each line keeps its own tags, such as
/// `{crafted}`.
pub(in crate::state::items) fn with_implicit_lines(
    game: Game,
    raw: &RawItem,
    lines: &[String],
    data: &GameDataBundle,
) -> RawItem {
    if lines.is_empty() {
        return raw.clone();
    }
    let mut editor = CraftText::new(game, raw, Some(data));
    for line in lines {
        editor.insert_mod(line.clone(), true);
    }
    editor.refresh_implicit_header();
    editor.finish(game, raw, Some(data))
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
            let raw = edited_item_ref(state, item_id)?;
            let game = doc.game;
            let data = state.bundle(game).map(|bundle| &bundle.data);
            let mut editor = CraftText::new(game, raw, data);
            apply_patch(game, &mut editor, &patch, data, state.active_tree()?)?;
            if let Some(nodes) = &patch.crucible {
                crucible::set_nodes(game, &mut editor, raw, data, state.active_tree()?, nodes)?;
            }
            let mut updated = editor.finish(game, raw, data);
            if let (Some(_), Some(data)) = (patch.remove_mod_index, data) {
                updated = with_affix_identity(game, updated, data);
            }
            *edited_item_mut(state, item_id)? = updated;
            Ok(())
        })
    }
}
