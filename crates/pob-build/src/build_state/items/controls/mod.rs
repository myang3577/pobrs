//! Item variant, mod-range roll, and `PoE` 2 rune socket metadata and edit commands.

#[cfg(test)]
mod alt_variant_tests;
#[cfg(test)]
mod inferred_socket_tests;
pub(super) mod rewrite;
#[cfg(test)]
mod rune_roll_tests;
#[cfg(test)]
pub(super) mod tests;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_core::item::variant::{VariantOption, VariantSelection};
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::item::{ItemBases, ParsedItem};
use pob_poe2::calc::{compatible_runes, resolved_runes};
use pob_poe2::item::Item as Poe2Item;

use self::rewrite::{
    apply_text_mod_range, rewrite_alt_selection, rewrite_item_runes, rewrite_selected_variant_lines,
};
use super::display::{edited_item_mut, edited_item_ref};
use super::reader::ItemReader;
use crate::BuildError;
use crate::build_state::BuildState;
use crate::build_state::edit::not_found;

/// Effective roll of an active item modifier with a numeric range.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemRollableMod {
    /// One-based ID in `<ModRange>` order, matching the game's item parser.
    pub line_id: usize,
    /// Parsed modifier text with numeric bounds intact.
    pub text: String,
    /// Effective roll position in `[0.0, 1.0]`.
    pub range: f64,
    /// Whether a legacy `<ModRange>` currently supplies the effective roll.
    pub uses_legacy_mod_range: bool,
    /// Whether the roll came from `value(min-max)` text (`PoE` 1).
    pub range_from_value: bool,
}

/// One alternate, base, or version selector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AltVariantControl {
    /// Alternate slot (1 to 5), or 0 for the base and version selectors.
    pub slot: u8,
    /// Effective variant ID.
    pub selected: Option<u32>,
    /// Variants available for this selector.
    pub options: Vec<VariantOption>,
}

/// Item variant selector to edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VariantSlot {
    /// Primary variant.
    Primary,
    /// Alternate slot or variant group (1 to 5).
    Alt(u8),
    /// Independent `PoE` 2 base variant.
    Base,
    /// Item version.
    Version,
}

fn alternate_controls(
    options: &[VariantOption],
    enabled: [bool; 5],
    selected: [Option<u32>; 5],
    groups: &VariantSelection,
) -> Vec<AltVariantControl> {
    (1_u8..=5)
        .zip(enabled.into_iter().zip(selected))
        .filter_map(|(slot, (has_alt, selected))| {
            let group = u32::from(slot);
            if groups.groups.contains_key(&group) {
                let ids = groups.group_options(group, true, options.len());
                return Some(AltVariantControl {
                    slot,
                    selected: groups.group_selections.get(&group).copied(),
                    options: options
                        .iter()
                        .filter(|opt| ids.contains(&opt.id))
                        .cloned()
                        .collect(),
                });
            }
            has_alt.then(|| AltVariantControl {
                slot,
                selected,
                options: options.to_vec(),
            })
        })
        .collect()
}

fn version_control(
    options: Vec<VariantOption>,
    selection: &VariantSelection,
) -> Option<AltVariantControl> {
    (options.len() > 1).then_some(AltVariantControl {
        slot: 0,
        selected: selection.selected_version,
        options,
    })
}

/// Variant selections, rollable modifier lines, and `PoE` 2 rune socket state for one item.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemControlsMeta {
    /// Available primary variant options (1-based IDs).
    pub variant_options: Vec<VariantOption>,
    /// Effective primary variant selection, if any.
    pub selected_variant: Option<u32>,
    /// Whether versions or groups (`Version:` or `{group:}`) replace the primary variant.
    pub uses_variant_groups: bool,
    /// Whether the item defines alternate variant slots (`Has Alt Variant*`).
    pub has_alt_variants: bool,
    /// Whether the item defines `PoE` 2 base variants (`Base Variant:`).
    pub has_base_variants: bool,
    /// Available alternate selectors and variant groups.
    pub alt_variants: Vec<AltVariantControl>,
    /// Independent base selector, when defined on a `PoE` 2 item.
    pub base_variant: Option<AltVariantControl>,
    /// Version selector, when the item has more than one version.
    pub version: Option<AltVariantControl>,
    /// Active rollable modifiers in parser saved ID order.
    pub rollable_mods: Vec<ItemRollableMod>,
    /// Number of rune sockets on the item (`PoE` 2 only; `0` for `PoE` 1).
    pub rune_sockets: u32,
    /// Resolved rune name per socket (`None` for an empty socket). Length equals `rune_sockets`.
    pub runes: Vec<Option<String>>,
    /// Catalog rune names compatible with this item's base type, sorted by name (`PoE` 2 only).
    pub compatible_runes: Vec<String>,
}

fn finite_range(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.5 }
}

fn rollable_mod(
    line_id: usize,
    text: String,
    range: f64,
    uses_legacy_mod_range: bool,
    range_from_value: bool,
) -> ItemRollableMod {
    ItemRollableMod {
        line_id,
        text,
        range: finite_range(range),
        uses_legacy_mod_range,
        range_from_value,
    }
}

pub(super) fn poe1_parse_options(data: Option<&GameDataBundle>) -> ItemBases {
    data.map_or_else(ItemBases::new, ItemBases::from_bundle)
}

pub(super) fn poe1_controls_meta(
    raw: &RawItem,
    options: &ItemBases,
    parser: &pob_poe1::mod_parser::ModParser,
) -> ItemControlsMeta {
    let parsed = ParsedItem::from_raw_item(raw, options, parser);
    let meta = parsed.control_meta();
    let rollable_mods = meta
        .rollable_mods
        .into_iter()
        .map(|l| {
            rollable_mod(
                l.line_id,
                l.text,
                l.range,
                l.uses_legacy_mod_range,
                l.range_from_value,
            )
        })
        .collect();
    ItemControlsMeta {
        alt_variants: alternate_controls(
            &meta.variant_options,
            meta.has_alt_variant,
            meta.selected_variant_alt,
            &meta.variant_selection,
        ),
        variant_options: meta.variant_options,
        selected_variant: meta.selected_variant,
        uses_variant_groups: meta.variant_selection.uses_variant_groups,
        has_alt_variants: meta.has_alt_variant.into_iter().any(|enabled| enabled),
        has_base_variants: false,
        base_variant: None,
        version: version_control(meta.version_options, &meta.variant_selection),
        rollable_mods,
        rune_sockets: 0,
        runes: Vec::new(),
        compatible_runes: Vec::new(),
    }
}

fn explicit_runes(item: &Poe2Item) -> Vec<Option<String>> {
    let sockets = usize::try_from(item.sockets).unwrap_or(0);
    let mut runes: Vec<Option<String>> = item
        .runes
        .iter()
        .take(sockets)
        .map(|name| (name != "None").then(|| name.clone()))
        .collect();
    runes.resize(sockets, None);
    runes
}

/// Checks that the rune `name` exists and fits `item`.
fn check_rune(
    item: &Poe2Item,
    data: Option<&GameDataBundle>,
    name: &str,
) -> Result<(), BuildError> {
    let data = data.ok_or(BuildError::GameDataNotLoaded(Game::Poe2))?;
    if !data.runes.iter().any(|rune| rune.name == name) {
        return Err(BuildError::InvalidInput(format!("unknown rune '{name}'")));
    }
    if !compatible_runes(item, data)
        .iter()
        .any(|rune| rune.name == name)
    {
        return Err(BuildError::InvalidInput(format!(
            "rune '{name}' is not compatible with this item"
        )));
    }
    Ok(())
}

/// The rune of each socket of `item` before an edit.
///
/// Without explicit `Rune:` lines the runes come from inference, which needs game data. Explicit
/// lines written without it would hide the inferred runes of the other sockets.
fn current_runes(
    item: &Poe2Item,
    data: Option<&GameDataBundle>,
) -> Result<Vec<Option<String>>, BuildError> {
    match data {
        Some(game_data) => Ok(resolved_runes(item, game_data)),
        None if item.runes.is_empty() => Err(BuildError::InvalidInput(
            "load PoE 2 game data before editing inferred runes".to_owned(),
        )),
        None => Ok(explicit_runes(item)),
    }
}

pub(super) fn poe2_controls_meta(
    raw: &RawItem,
    data: Option<&GameDataBundle>,
    parser: &pob_poe2::mod_parser::ModParser,
) -> ItemControlsMeta {
    let parsed = Poe2Item::from_raw_item(raw, data, parser);
    let meta = parsed.control_meta();
    let rollable_mods = meta
        .rollable_mods
        .into_iter()
        .map(|l| rollable_mod(l.line_id, l.text, l.range, l.uses_legacy_mod_range, false))
        .collect();
    let runes = data.map_or_else(
        || explicit_runes(&parsed),
        |game_data| resolved_runes(&parsed, game_data),
    );
    let mut compatible: Vec<String> = data.map_or_default(|game_data| {
        compatible_runes(&parsed, game_data)
            .into_iter()
            .map(|rune| rune.name.clone())
            .collect()
    });
    compatible.sort();
    compatible.dedup();
    let has_base_variants = !meta.base_variant_options.is_empty();
    ItemControlsMeta {
        base_variant: (has_base_variants || meta.selected_base.is_some()).then_some(
            AltVariantControl {
                slot: 0,
                selected: meta.selected_base,
                options: meta.base_variant_options,
            },
        ),
        alt_variants: alternate_controls(
            &meta.variant_options,
            meta.has_alt_variant,
            meta.selected_variant_alt,
            &meta.variant_selection,
        ),
        has_base_variants,
        has_alt_variants: meta.has_alt_variant.contains(&true),
        uses_variant_groups: meta.variant_selection.uses_variant_groups
            && !parsed.has_independent_variants(),
        version: version_control(meta.version_options, &meta.variant_selection),
        selected_variant: meta.selected_variant,
        variant_options: meta.variant_options,
        rollable_mods,
        rune_sockets: parsed.sockets,
        runes,
        compatible_runes: compatible,
    }
}

/// Computes unified control metadata for one build item.
#[must_use]
pub fn item_controls_meta(
    game: Game,
    raw: &RawItem,
    game_data: Option<&crate::GameData>,
) -> ItemControlsMeta {
    ItemReader::new(game, game_data).controls(raw)
}

pub(super) fn find_item_ref(doc: &BuildDocument, item_id: u32) -> Result<&RawItem, BuildError> {
    doc.items
        .iter()
        .find(|item| item.id == item_id)
        .ok_or_else(|| not_found(format_args!("item {item_id}")))
}

pub(super) fn find_item_mut(
    state: &mut BuildState,
    item_id: u32,
) -> Result<&mut RawItem, BuildError> {
    state
        .active_build_mut()?
        .items
        .iter_mut()
        .find(|item| item.id == item_id)
        .ok_or_else(|| not_found(format_args!("item {item_id}")))
}

impl BuildState {
    /// Sockets `rune_name` into `socket_index` of `item_id`, or clears the socket when `None`.
    ///
    /// Resolves any inferred runes before applying the edit and writes explicit `Rune: None` lines
    /// so cleared sockets cannot be resurrected by inference.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, the build is not `PoE` 2, `item_id` is missing,
    /// `socket_index` is out of range, game data is missing for a named rune or for an item
    /// without explicit `Rune:` lines, or the rune is unknown or incompatible with the item.
    pub fn set_item_rune(
        &mut self,
        item_id: u32,
        socket_index: usize,
        rune_name: Option<String>,
    ) -> Result<(), BuildError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            if doc.game != Game::Poe2 {
                return Err(BuildError::InvalidInput(
                    "runes are only supported for PoE 2".to_owned(),
                ));
            }
            let raw = edited_item_ref(state, item_id)?;
            let game_data = state.game_data(Game::Poe2);
            let reader = ItemReader::new(Game::Poe2, game_data);
            let parser = reader.mod_parser().poe2()?;
            let parsed = Poe2Item::from_raw_item(raw, None, parser);
            let sockets = usize::try_from(parsed.sockets).unwrap_or(0);
            if socket_index >= sockets {
                return Err(BuildError::InvalidInput(format!(
                    "rune socket {socket_index} is out of range for item with {sockets} sockets"
                )));
            }
            let normalized = rune_name
                .map(|name| name.trim().to_owned())
                .filter(|name| !name.is_empty() && name != "None");
            let data = game_data.map(|game_data| &game_data.data);
            if let Some(name) = normalized.as_deref() {
                check_rune(&parsed, data, name)?;
            }
            let mut runes = current_runes(&parsed, data)?;
            if let Some(slot) = runes.get_mut(socket_index) {
                *slot = normalized;
            }
            let updated = rewrite_item_runes(raw, &runes, data, parser);
            *edited_item_mut(state, item_id)? = updated;
            Ok(())
        })
    }

    /// Sets the primary variant selection of `item_id` by 1-based variant ID.
    ///
    /// Updates both the XML `variant` attribute and any overriding `Selected Variant:` text line,
    /// leaving alternate, base, and unrelated lines intact.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, `item_id` is missing, the item uses grouped or
    /// versioned variants, or `variant` is not a valid primary variant ID for the item.
    pub fn set_item_variant(&mut self, item_id: u32, variant: u32) -> Result<(), BuildError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            let game = doc.game;
            let game_data = state.game_data(game);
            let raw = edited_item_ref(state, item_id)?;
            let meta = item_controls_meta(game, raw, game_data);
            if meta.uses_variant_groups {
                return Err(BuildError::InvalidInput(
                    "grouped or versioned item variants cannot be edited as a primary variant"
                        .to_owned(),
                ));
            }
            if !meta.variant_options.iter().any(|opt| opt.id == variant) {
                return Err(BuildError::InvalidInput(format!(
                    "variant {variant} is not valid for item {item_id}"
                )));
            }
            let next_text = rewrite_selected_variant_lines(&raw.text, variant);
            let item = edited_item_mut(state, item_id)?;
            item.variant = Some(variant);
            item.text = next_text;
            Ok(())
        })
    }

    /// Sets one alternate variant by its 1-based slot and variant ID.
    ///
    /// # Errors
    ///
    /// Returns an error if the item, selector, or option is unavailable.
    pub fn set_item_alt_variant(
        &mut self,
        item_id: u32,
        alt_slot: u8,
        variant_id: u32,
    ) -> Result<(), BuildError> {
        self.set_item_variant_slot(item_id, VariantSlot::Alt(alt_slot), variant_id)
    }

    /// Sets a primary, alternate, or base variant or a version and records the edit for undo.
    ///
    /// Alternate selections are saved in the XML variant attributes and item text.
    /// The base and version selections are stored in the item text.
    ///
    /// # Errors
    ///
    /// Returns an error if the item, selector, or option is unavailable.
    pub fn set_item_variant_slot(
        &mut self,
        item_id: u32,
        slot: VariantSlot,
        variant_id: u32,
    ) -> Result<(), BuildError> {
        if slot == VariantSlot::Primary {
            return self.set_item_variant(item_id, variant_id);
        }
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            let raw = edited_item_ref(state, item_id)?;
            let reader = ItemReader::new(doc.game, state.game_data(doc.game));
            let meta = reader.controls(raw);
            let selector = match slot {
                VariantSlot::Primary => None,
                VariantSlot::Alt(slot) => meta.alt_variants.iter().find(|s| s.slot == slot),
                VariantSlot::Base => meta.base_variant.as_ref(),
                VariantSlot::Version => meta.version.as_ref(),
            };
            if !selector.is_some_and(|s| s.options.iter().any(|opt| opt.id == variant_id)) {
                return Err(BuildError::InvalidInput(format!(
                    "variant {variant_id} is unavailable for {slot:?} on item {item_id}"
                )));
            }
            let group = match slot {
                VariantSlot::Alt(slot) if meta.uses_variant_groups => {
                    let groups = match reader.mod_parser() {
                        crate::GameModParser::Poe1(parser) => {
                            ParsedItem::from_raw_item(raw, reader.poe1_options(), parser)
                                .variant_selection
                        }
                        crate::GameModParser::Poe2(parser) => {
                            Poe2Item::from_raw_item(raw, reader.data(), parser).variant_selection
                        }
                    };
                    groups.groups.contains_key(&u32::from(slot))
                }
                _ => false,
            };
            rewrite_alt_selection(edited_item_mut(state, item_id)?, slot, variant_id, group);
            Ok(())
        })
    }

    /// Sets the roll value in `[0.0, 1.0]` for active rollable modifier `line_id` on `item_id`.
    ///
    /// Updates the legacy `<ModRange>` entry when it overrides the text roll, otherwise updates or
    /// adds `{range:...}` on the modifier line while preserving unrelated `<ModRange>` entries.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, `value` is not finite or outside `[0.0, 1.0]`,
    /// `item_id` is missing, or `line_id` is not an active rollable modifier of the item.
    pub fn set_item_mod_range(
        &mut self,
        item_id: u32,
        line_id: usize,
        value: f64,
    ) -> Result<(), BuildError> {
        self.recorded(|state| {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(BuildError::InvalidInput(format!(
                    "mod range {value} must be a finite number between 0.0 and 1.0"
                )));
            }
            let doc = state.active_build_ref()?;
            let game = doc.game;
            let raw = edited_item_ref(state, item_id)?;
            let reader = ItemReader::new(game, state.game_data(game));
            let meta = reader.controls(raw);
            let rollable = meta
                .rollable_mods
                .iter()
                .find(|line| line.line_id == line_id)
                .cloned()
                .ok_or_else(|| {
                    BuildError::InvalidInput(format!(
                        "mod line {line_id} is not an active rollable modifier on item {item_id}"
                    ))
                })?;
            let mut updated = raw.clone();
            if rollable.uses_legacy_mod_range {
                let target_id = u32::try_from(line_id).map_err(|_| {
                    BuildError::InvalidInput(format!("mod line {line_id} exceeds legacy ID range"))
                })?;
                for entry in &mut updated.mod_ranges {
                    if entry.id == target_id {
                        entry.range = value;
                    }
                }
            } else {
                apply_text_mod_range(&reader, &mut updated, &rollable, value)?;
            }
            *edited_item_mut(state, item_id)? = updated;
            Ok(())
        })
    }
}
