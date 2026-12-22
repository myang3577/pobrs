//! The passives, skills, and item slots of a build planner file
//! (`BuildExportPoE2.lua`, `buildPassives`, `buildSkills`, and `buildItems`).

use std::collections::BTreeMap;

use pob_core::build_xml::{BuildDocument, GemSpec, ItemSet, SkillSet, TreeSpec};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::{build_planner_item_text, gem_data, group_active_skill_entries};
use serde_json::{Value, json};

use super::notes::{gem_note, slot_note};
use crate::{PassiveAttribute, is_attribute_node};

/// Item slots of the game inventory: `PoB` slot name, inventory id, and position in the
/// inventory (`Data/InventorySlots.lua`).
pub(super) const INVENTORY_SLOTS: [(&str, &str, u32); 24] = [
    ("Weapon 1", "Weapon1", 0),
    ("Weapon 2", "Offhand1", 0),
    ("Helmet", "Helm1", 0),
    ("Amulet", "Amulet1", 0),
    ("Ring 1", "Ring1", 0),
    ("Ring 2", "Ring2", 0),
    ("Gloves", "Gloves1", 0),
    ("Boots", "Boots1", 0),
    ("Belt", "Belt1", 0),
    ("Flask 1", "Flask1", 0),
    ("Flask 2", "Flask1", 1),
    ("Charm 1", "Flask1", 2),
    ("Charm 2", "Flask1", 3),
    ("Charm 3", "Flask1", 4),
    ("Charm 4", "Flask1", 5),
    ("Charm 5", "Flask1", 6),
    ("Charm 6", "Flask1", 7),
    ("Weapon 1 Swap", "Weapon2", 0),
    ("Weapon 2 Swap", "Offhand2", 0),
    ("Trinket", "Trinket1", 0),
    ("Ring 3", "Ring3", 0),
    ("Weapon 1 Set 3", "Weapon3", 0),
    ("Weapon 2 Set 3", "Offhand3", 0),
    ("Body Armour", "BodyArmour1", 0),
];

/// Position of the first charm in the inventory of the flasks.
const FIRST_CHARM: u64 = 2;

/// The `PoB` slot at position `slot_x` of an inventory. Some sites give the charms their own
/// inventory `Charm1`.
pub(crate) fn planner_slot_name(inventory_id: &str, slot_x: u64) -> Option<&'static str> {
    let (inventory_id, slot_x) = match inventory_id {
        "Charm1" => ("Flask1", slot_x.checked_add(FIRST_CHARM)?),
        id => (id, slot_x),
    };
    INVENTORY_SLOTS
        .iter()
        .find(|(_, id, x)| *id == inventory_id && u64::from(*x) == slot_x)
        .map(|(name, _, _)| *name)
}

/// Node ids from this one up are nodes of cluster jewels, which the game tree does not have.
const FIRST_CLUSTER_NODE: u32 = 65_536;

/// The `internalId` of the ascendancy of `spec`.
pub(super) fn ascendancy(tree: &PassiveTreeData, spec: &TreeSpec) -> Option<String> {
    let class = pob_poe2::calc::spec_class(tree, spec)?;
    let by_internal_id = spec.ascendancy_internal_id.as_deref().map(|id| {
        class
            .ascendancies
            .iter()
            .find(|asc| asc.internal_id.as_deref() == Some(id))
    });
    let ascendancy = match by_internal_id {
        Some(found) if spec.ascendancy_internal_id.as_deref() == Some("") => found,
        Some(Some(found)) => Some(found),
        _ => {
            let position = spec.ascend_class_id?.checked_sub(1)?;
            class.ascendancies.get(usize::try_from(position).ok()?)
        }
    };
    ascendancy?.internal_id.clone().filter(|id| !id.is_empty())
}

/// The allocated nodes that the game tree has, each with its weapon set.
pub(super) fn passives(tree: &PassiveTreeData, spec: &TreeSpec) -> Vec<Value> {
    let mut weapon_sets = BTreeMap::new();
    for (set, nodes) in &spec.weapon_sets {
        weapon_sets.extend(nodes.iter().map(|&node| (node, *set)));
    }
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for &id in &spec.nodes {
        let Some(node) = tree.node(id).filter(|_| id < FIRST_CLUSTER_NODE) else {
            continue;
        };
        let Some(string_id) = &node.string_id else {
            continue;
        };
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        let mut entry = json!({
            "id": string_id,
            "weapon_set": weapon_sets.get(&id).copied().unwrap_or(0),
        });
        if let Some(note) = spec.node_notes.get(&id).filter(|note| !note.is_empty()) {
            entry["additional_text"] = json!(note);
        } else if is_attribute_node(node)
            && let Some(attribute) = PassiveAttribute::chosen(spec, id)
        {
            entry["additional_text"] = json!(format!("Allocate {}", attribute.name()));
        }
        out.push(entry);
    }
    out
}

/// The text of a gem: the note of the author, else its level and quality. A support at level 1
/// without quality has none (`gemAdditionalText`).
fn gem_text(gem: &GemSpec, is_support: bool) -> Option<String> {
    if let Some(note) = gem_note(gem) {
        return Some(note.to_owned());
    }
    let level = gem.level.filter(|&level| level > 0)?;
    let quality = gem.quality.unwrap_or(0);
    if is_support && level == 1 && quality == 0 {
        return None;
    }
    Some(if quality > 0 {
        format!("Level {level}, {quality}% Quality")
    } else {
        format!("Level {level}")
    })
}

fn is_support(data: &GameDataBundle, gem: &GemSpec) -> bool {
    gem_data(data, gem)
        .and_then(|def| data.skill_by_id(&def.granted_effect_id))
        .is_some_and(|skill| skill.is_support)
}

/// The main active skill of each enabled group, with its supports. `listed` holds, for the active
/// skill set, whether the Skills tab lists the skills of each group: upstream reads that list, and
/// the calculation limits the main active skill to it (`CalcSetup.lua:2450-2452`). Other sets
/// keep the stored main active skill.
pub(super) fn skills(data: &GameDataBundle, set: &SkillSet, listed: Option<&[bool]>) -> Vec<Value> {
    let mut out = Vec::new();
    for (index, group) in set.groups.iter().enumerate() {
        let is_listed = listed.is_none_or(|listed| listed.get(index).copied().unwrap_or(false));
        if !group.enabled || group.gems.is_empty() || !is_listed {
            continue;
        }
        let entries = group_active_skill_entries(data, group);
        let mut main = usize::try_from(group.main_active_skill.max(1)).unwrap_or(1);
        if listed.is_some() {
            main = main.min(entries.len().max(1));
        }
        let Some(&(active_index, _)) = entries.get(main - 1) else {
            continue;
        };
        let active = &group.gems[active_index];
        let Some(active_def) = gem_data(data, active) else {
            continue;
        };
        let mut entry = json!({ "id": active_def.game_id });
        if let Some(text) = gem_text(active, false) {
            entry["additional_text"] = json!(text);
        }
        let supports: Vec<Value> = group
            .gems
            .iter()
            .enumerate()
            .filter(|&(index, gem)| index != active_index && gem.enabled && is_support(data, gem))
            .filter_map(|(_, gem)| {
                let id = &gem_data(data, gem)?.game_id;
                Some(gem_text(gem, true).map_or_else(
                    || json!(id),
                    |text| json!({ "id": id, "additional_text": text }),
                ))
            })
            .collect();
        if !supports.is_empty() {
            entry["support_skills"] = Value::Array(supports);
        }
        out.push(entry);
    }
    out
}

/// The item slots with a note, or with an item when the file has generated item text.
pub(super) fn inventory_slots(
    doc: &BuildDocument,
    data: &GameDataBundle,
    parser: &pob_poe2::mod_parser::ModParser,
    set: &ItemSet,
    generated_item_text: bool,
) -> Vec<Value> {
    let mut out = Vec::new();
    for (slot_name, inventory_id, slot_x) in INVENTORY_SLOTS {
        let Some(slot) = set.slots.iter().find(|slot| slot.name == slot_name) else {
            continue;
        };
        let item = (slot.item_id != 0)
            .then(|| doc.items.iter().find(|item| item.id == slot.item_id))
            .flatten();
        let text = match (slot_note(slot), item) {
            (Some(note), _) => note.to_owned(),
            (None, Some(item)) if generated_item_text => {
                build_planner_item_text(item, data, parser)
            }
            _ => continue,
        };
        out.push(json!({
            "inventory_id": inventory_id,
            "slot_x": slot_x,
            "additional_text": text,
        }));
    }
    out
}
