//! Item-type and off-hand compatibility for equipment slots.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_core::mod_db::{ModType, ModValue};
use pob_data_gen::constants::GameConstants;
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle, SHIELD_TYPES};
use pob_data_gen::tree::PassiveTreeData;

use super::slots::{check_slot_available, equip_slots, equipment_slots, equipment_socket};
use crate::build_state::base_items::takes_main_hand;
use crate::build_state::items::active_item_set_ref;
use crate::build_state::items::craft::identity::{
    item_class_from_text, raw_base_name, resolve_base, resolve_item_type,
};
use crate::build_state::items::craft::validate_cluster_destination_socket;
use crate::{BuildError, GameData, UnifiedCalcOutput, active_spec};

fn slot_accepts_poe2_flask(
    slot: &str,
    base_name: &str,
    base: Option<&BaseItemDef>,
    belt_allows_any: bool,
) -> bool {
    let flask_type = if let Some(base) = base {
        base.sub_type.as_deref()
    } else {
        let lower = base_name.to_ascii_lowercase();
        if lower.contains("life") {
            Some("Life")
        } else if lower.contains("mana") {
            Some("Mana")
        } else {
            return true;
        }
    };
    match (flask_type, slot) {
        (Some("Life"), "Flask 1") | (Some("Mana"), "Flask 2") => true,
        (Some("Life"), "Flask 2") | (Some("Mana"), "Flask 1") => belt_allows_any,
        _ => false,
    }
}

pub(super) fn poe2_item_has_flag(
    raw: &RawItem,
    data: &GameDataBundle,
    parser: &pob_poe2::mod_parser::ModParser,
    flag_name: &str,
) -> bool {
    let parsed = pob_poe2::item::Item::from_raw_item(raw, Some(data), parser);
    parsed
        .active_lines()
        .into_iter()
        .filter(|line| !line.has(pob_poe2::item::LineFlag::Disabled))
        .any(|line| {
            let result = parser.parse_item_line(&line.text(), data);
            result.mods.iter().any(|m| {
                m.name == flag_name
                    && m.mod_type == ModType::Flag
                    && m.value == ModValue::Bool(true)
                    && m.tags.is_empty()
            })
        })
}

/// Whether the belt of the build lets both flask slots take Life and Mana Flasks (`PoE` 2).
#[must_use]
pub fn belt_allows_any_flask_slot(doc: &BuildDocument, game_data: &GameData) -> bool {
    if doc.game != Game::Poe2 {
        return false;
    }
    let Ok(parser) = game_data.poe2_parser() else {
        return false;
    };
    active_item_set_ref(doc)
        .and_then(|set| set.slots.iter().find(|entry| entry.name == "Belt"))
        .and_then(|entry| doc.items.iter().find(|item| item.id == entry.item_id))
        .is_some_and(|belt| {
            poe2_item_has_flag(belt, &game_data.data, parser, "LifeManaFlaskAnySlot")
        })
}

/// The flask slots of the active item set whose flask needs a belt that the build does not have
/// (`ItemSlotControl.lua:133-135`).
pub(in crate::build_state) fn misplaced_flask_slots(
    doc: &BuildDocument,
    game_data: &GameData,
) -> Vec<&'static str> {
    if doc.game != Game::Poe2 {
        return Vec::new();
    }
    let slots: Vec<_> = ["Flask 1", "Flask 2"]
        .into_iter()
        .filter(|slot| {
            active_item_set_ref(doc)
                .and_then(|set| set.slots.iter().find(|entry| entry.name == *slot))
                .and_then(|entry| doc.items.iter().find(|item| item.id == entry.item_id))
                .is_some_and(|item| {
                    let name = raw_base_name(&item.text);
                    let base = resolve_base(&name, &game_data.data);
                    base.is_some_and(|base| base.item_type == "Flask")
                        && !slot_accepts_poe2_flask(slot, &name, base, false)
                })
        })
        .collect();
    if slots.is_empty() || belt_allows_any_flask_slot(doc, game_data) {
        Vec::new()
    } else {
        slots
    }
}

/// Whether the off hand takes `item_type`, which is not a weapon type. `PoE` 2 sceptres have no
/// weapon type.
fn is_off_hand_type(item_type: &str) -> bool {
    SHIELD_TYPES.contains(&item_type) || matches!(item_type, "Quiver" | "Focus" | "Sceptre")
}

/// Whether `item_type` is a weapon type of `data`, and whether it takes one hand. Without game
/// data, no item type is known to be a weapon type.
fn weapon_hands(data: Option<&GameDataBundle>, item_type: &str) -> Option<bool> {
    data?.weapon_type(item_type).map(|kind| kind.one_hand)
}

fn slot_accepts_type(
    game: Game,
    slot: &str,
    (item_type, base_name): (&str, &str),
    base: Option<&BaseItemDef>,
    data: Option<&GameDataBundle>,
) -> bool {
    if equipment_socket(game, slot).is_some() {
        return item_type == "Jewel" && (game == Game::Poe2 || base_name.ends_with("Eye Jewel"));
    }
    let base_slot = slot
        .strip_suffix(" Swap")
        .or_else(|| slot.strip_suffix(" Set 3"))
        .unwrap_or(slot);
    match base_slot {
        "Weapon 1" => takes_main_hand(item_type, base, data),
        "Weapon 2" => {
            is_off_hand_type(item_type)
                || (weapon_hands(data, item_type) == Some(true)
                    && !(game == Game::Poe2 && item_type == "Spear"))
        }
        "Ring 1" | "Ring 2" | "Ring 3" => item_type == "Ring",
        "Graft 1" | "Graft 2" => game == Game::Poe1 && item_type == "Graft",
        "Arm 1" | "Arm 2" => limb_matches(item_type, base, base_name, "Arm"),
        "Leg 1" | "Leg 2" => limb_matches(item_type, base, base_name, "Leg"),
        "Prospero's Coin 1" | "Prospero's Coin 2" => {
            game == Game::Poe2 && item_type == "Prospero's Coin"
        }
        "Head" | "Body" | "Arm" | "Leg" if item_type == "Viscera" => {
            let tag = format!("viscera_{}", slot.to_ascii_lowercase());
            base.is_some_and(|base| base.tags.contains(&tag))
        }
        "Flask 1" | "Flask 2" if game == Game::Poe2 => {
            item_type == "Flask" && slot_accepts_poe2_flask(slot, base_name, base, false)
        }
        slot if slot.starts_with("Flask ") => matches!(item_type, "Flask" | "Tincture"),
        slot if slot.starts_with("Charm ") => game == Game::Poe2 && item_type == "Charm",
        slot => item_type == slot,
    }
}

fn limb_matches(item_type: &str, base: Option<&BaseItemDef>, name: &str, part: &str) -> bool {
    item_type == "Transcendent Limb"
        && base.map_or_else(
            || name.ends_with(part),
            |base| {
                base.sub_type
                    .as_deref()
                    .is_some_and(|kind| kind.ends_with(part))
            },
        )
}

/// Returns the valid equipment slots for `raw` in `game`, ordered like the UI slot list.
///
/// Returns empty for jewels. Unknown item types fall back to all equipment slots.
#[must_use]
pub fn compatible_item_slots(
    game: Game,
    raw: &RawItem,
    data: Option<&GameDataBundle>,
) -> Vec<String> {
    let slots = equip_slots(game).iter().copied();
    accepted_slots(game, raw, data, slots, |_, _| None)
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// Whether the passive tree socket `node` takes a jewel of `base`: a cluster jewel needs an
/// expansion socket of its size.
pub(super) fn cluster_fits(
    doc: &BuildDocument,
    game_data: &GameData,
    tree: &PassiveTreeData,
    node: u32,
    base: &BaseItemDef,
) -> bool {
    let mut clusters = game_data.data.cluster_jewels.iter();
    clusters
        .find(|jewel| jewel.base_name == base.name)
        .is_none_or(|jewel| {
            let parser = game_data.poe1_parser().ok();
            validate_cluster_destination_socket(doc, Some(tree), parser, node, jewel).is_ok()
        })
}

/// Whether the passive tree socket `node` of the build takes the item `text`.
pub(in crate::build_state::items) fn tree_socket_accepts(
    doc: &BuildDocument,
    game_data: &GameData,
    node: u32,
    text: &str,
) -> bool {
    let base = resolve_base(&raw_base_name(text), &game_data.data);
    let tree = active_spec(doc).and_then(|spec| {
        game_data
            .tree_for_version(spec.tree_version.as_deref())
            .ok()
    });
    base.zip(tree).is_some_and(|(base, tree)| {
        base.item_type == "Jewel" && cluster_fits(doc, game_data, tree, node, base)
    })
}

/// Returns the available destinations in this build that accept the item.
#[must_use]
pub fn compatible_build_item_slots(
    doc: &BuildDocument,
    game_data: Option<&GameData>,
    raw: &RawItem,
    slots: &[String],
) -> Vec<String> {
    accepted_build_slots(doc, game_data, raw, slots.iter().map(String::as_str))
        .into_iter()
        .map(str::to_owned)
        .collect()
}

pub(super) fn accepted_build_slots<'a>(
    doc: &BuildDocument,
    game_data: Option<&GameData>,
    raw: &RawItem,
    slots: impl Iterator<Item = &'a str>,
) -> Vec<&'a str> {
    let data = game_data.map(|game_data| &game_data.data);
    let belt_allows_any_flask =
        game_data.is_some_and(|game_data| belt_allows_any_flask_slot(doc, game_data));
    accepted_slots(doc.game, raw, data, slots, |slot, kind| {
        if let Some((parent, _)) = equipment_socket(doc.game, slot)
            && doc.game == Game::Poe2
        {
            return Some(poe2_socket_accepts(doc, parent, raw, game_data));
        }
        if doc.game == Game::Poe2
            && kind == Some("Flask")
            && matches!(slot, "Flask 1" | "Flask 2")
            && belt_allows_any_flask
        {
            let base_name = raw_base_name(&raw.text);
            let base = data.and_then(|game_data| resolve_base(&base_name, game_data));
            let resolved_base = base.map_or(base_name.as_str(), |base| base.name.as_str());
            return Some(slot_accepts_poe2_flask(slot, resolved_base, base, true));
        }
        if kind.is_some_and(|kind| weapon_hands(data, kind).is_none() && !is_off_hand_type(kind)) {
            return None;
        }
        off_hand_compatible(doc, game_data?, slot, raw)
    })
}

fn accepted_slots<'a>(
    game: Game,
    raw: &RawItem,
    data: Option<&GameDataBundle>,
    slots: impl Iterator<Item = &'a str>,
    build_accepts: impl Fn(&str, Option<&str>) -> Option<bool>,
) -> Vec<&'a str> {
    let base_name = raw_base_name(&raw.text);
    let item_class = item_class_from_text(&raw.text);
    let item_type = resolve_item_type(&base_name, item_class, &raw.text, data);
    let base = data.and_then(|game_data| resolve_base(&base_name, game_data));
    let resolved_base = base.map_or(base_name.as_str(), |base| base.name.as_str());
    slots
        .filter(|slot| {
            if equipment_socket(game, slot).is_some()
                && (item_type.as_deref() != Some("Jewel")
                    || (game == Game::Poe2 && is_unique(&raw.text)))
            {
                return false;
            }
            build_accepts(slot, item_type.as_deref()).unwrap_or_else(|| {
                item_type.as_deref().is_none_or(|kind| {
                    slot_accepts_type(game, slot, (kind, resolved_base), base, data)
                })
            })
        })
        .collect()
}

/// Whether the item in the `PoE` 2 equipment slot `parent` takes the base of the jewel `raw`.
fn poe2_socket_accepts(
    doc: &BuildDocument,
    parent: &str,
    raw: &RawItem,
    game_data: Option<&GameData>,
) -> bool {
    let data = game_data.map(|gd| &gd.data);
    let base_name = raw_base_name(&raw.text);
    let base = data
        .and_then(|data| resolve_base(&base_name, data))
        .map_or(base_name.as_str(), |base| base.name.as_str());
    let fallback = pob_poe2::mod_parser::ModParser::empty();
    let parser = game_data
        .and_then(|gd| gd.poe2_parser().ok())
        .unwrap_or(&fallback);
    active_item_set_ref(doc)
        .and_then(|set| set.slots.iter().find(|entry| entry.name == parent))
        .and_then(|entry| doc.items.iter().find(|item| item.id == entry.item_id))
        .is_none_or(|item| pob_poe2::calc::jewel_socket_accepts(item, base, parser))
}

fn off_hand_compatible(
    doc: &BuildDocument,
    game_data: &GameData,
    slot: &str,
    raw: &RawItem,
) -> Option<bool> {
    let main_slot = match slot {
        "Weapon 2" => "Weapon 1",
        "Weapon 2 Swap" => "Weapon 1 Swap",
        "Weapon 2 Set 3" => "Weapon 1 Set 3",
        _ => return None,
    };
    let data = &game_data.data;
    match &game_data.constants {
        GameConstants::Poe1(_) => {
            let main = active_item_set_ref(doc)
                .and_then(|set| set.slots.iter().find(|entry| entry.name == main_slot))
                .and_then(|entry| doc.items.iter().find(|item| item.id == entry.item_id));
            pob_poe1::calc::equipment_off_hand_compatible(
                main,
                raw,
                data,
                game_data.poe1_parser().ok()?,
            )
        }
        GameConstants::Poe2(constants) => {
            let version = active_spec(doc).and_then(|spec| spec.tree_version.as_deref());
            let tree = game_data.tree_for_version(version).ok()?;
            let game = pob_poe2::calc::Poe2GameData {
                tree,
                data,
                constants,
                parser: game_data.poe2_parser().ok()?,
                conquest_source: None,
            };
            pob_poe2::calc::equipment_off_hand_compatible(doc, slot, raw, game)
        }
    }
}

/// Equipment slots of the active weapon set that the build can use and that accept `raw`, in the
/// order of upstream `ItemsTab.orderedSlots`.
pub(in crate::build_state::items) fn active_set_slots(
    doc: &BuildDocument,
    game_data: &GameData,
    raw: &RawItem,
    output: &UnifiedCalcOutput,
) -> Vec<String> {
    let weapon_set = output.weapon_set;
    let mut candidates = equipment_slots(doc, Some(game_data), output);
    candidates.retain(|slot| {
        let name = equipment_socket(doc.game, slot).map_or(slot.as_str(), |(parent, _)| parent);
        match doc.game {
            Game::Poe1 => pob_poe1::calc::slot_in_active_set(Some(name), weapon_set == 2),
            Game::Poe2 => pob_poe2::calc::weapon_slot_in_use(name, weapon_set),
        }
    });
    accepted_build_slots(
        doc,
        Some(game_data),
        raw,
        candidates.iter().map(String::as_str),
    )
    .into_iter()
    .map(str::to_owned)
    .collect()
}

pub(in crate::build_state::items) fn validate_item_slot(
    doc: &BuildDocument,
    slot: &str,
    raw: &RawItem,
    game_data: Option<&GameData>,
) -> Result<(), BuildError> {
    check_slot_available(doc, slot, game_data)?;
    if accepted_build_slots(doc, game_data, raw, std::iter::once(slot)).is_empty() {
        return Err(BuildError::InvalidInput(format!(
            "item does not fit slot '{slot}'"
        )));
    }
    Ok(())
}

pub(super) fn is_unique(text: &str) -> bool {
    text.lines()
        .find_map(|line| line.trim().strip_prefix("Rarity:"))
        .is_some_and(|rarity| {
            let rarity = rarity.trim();
            rarity.eq_ignore_ascii_case("unique") || rarity.eq_ignore_ascii_case("relic")
        })
}
