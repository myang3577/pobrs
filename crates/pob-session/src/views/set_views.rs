//! Lists of the tree specs, item sets, skill sets, and config sets of a build.

use std::collections::BTreeMap;
use std::sync::Arc;

use pob_build::{
    GameData, TreeVersions, loadout_spec_info, named_loadouts, older_tree_version, tree_versions,
};
use pob_core::build_xml::{BuildDocument, ItemSet};
use pob_data_gen::constants::GameConstants;

use super::items::cache::ItemMeta;

/// Weapon sets of the weapon swap.
const WEAPON_SWAP_SETS: u32 = 2;

/// One selectable loadout in the Loadouts dropdown and Manage Loadouts popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedLoadoutView {
    /// Name, for example `Bossing {2}`.
    pub name: String,
    /// 1-based position of the tree spec.
    pub tree_spec: u32,
    /// Item set ID.
    pub item_set: u32,
    /// Skill set ID.
    pub skill_set: u32,
    /// Config set ID.
    pub config_set: u32,
    /// True when a `{tag}` linked the sets; false for exact-title loadouts in Manage Loadouts.
    pub tagged: bool,
    /// Ascendancy or class name of the tree spec.
    pub class_label: String,
    /// Allocated passive points of the tree spec.
    pub points_used: usize,
}

/// One selectable set of a build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedSetSummary {
    /// Set ID. For tree specs, the 1-based position.
    pub id: u32,
    /// Title, or `Default` / `<Kind> N` when the set has none.
    pub title: String,
}

/// One passive tree spec of a build, as upstream `TreeTab:GetSpecList` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeSpecSummary {
    /// 1-based position of the spec.
    pub id: u32,
    /// Title, or `Default` when the spec has none.
    pub title: String,
    /// Display of the tree version when the spec does not use the target tree. Upstream shows it
    /// before the title as `[version] `. `None` for the target tree or without game data.
    pub older_version: Option<String>,
}

/// One selectable item set of a build, with its equipped slot lines for tooltips.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSetSummary {
    /// Set ID.
    pub id: u32,
    /// Title, or `Default` / `Set N` when the set has none.
    pub title: String,
    /// Equipped `Slot: Item` lines in equipment slot order.
    pub slots: Vec<String>,
}

/// The sets of a build and the active ID of each kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetViews {
    /// Passive tree specs.
    pub tree_specs: Vec<TreeSpecSummary>,
    /// 1-based position of the active tree spec.
    pub active_spec: u32,
    /// The tree versions of the version drop-down. `None` without game data.
    pub tree_versions: Option<TreeVersions>,
    /// Item sets.
    pub item_sets: Vec<ItemSetSummary>,
    /// Occupied slots and their item IDs, by item set ID.
    pub item_set_slots: BTreeMap<u32, BTreeMap<String, u32>>,
    /// ID of the active item set.
    pub active_item_set: u32,
    /// Active weapon set of the active item set (`1`, `2`, or `3`).
    pub weapon_set: u32,
    /// Number of weapon sets available: the weapon swap in `PoE` 1, and
    /// `Poe2CharacterConstants::weapon_set_count` in `PoE` 2.
    pub weapon_set_count: u32,
    /// Skill sets.
    pub skill_sets: Vec<NamedSetSummary>,
    /// ID of the active skill set.
    pub active_skill_set: u32,
    /// Config sets.
    pub config_sets: Vec<NamedSetSummary>,
    /// ID of the active config set.
    pub active_config_set: u32,
    /// Loadouts that the titles of the sets define.
    pub loadouts: Vec<NamedLoadoutView>,
}

fn summary(id: u32, title: Option<&str>, kind: &str) -> NamedSetSummary {
    NamedSetSummary {
        id,
        title: pob_build::set_display_title(title, id, kind),
    }
}

fn item_set_slots(
    doc: &BuildDocument,
    set: &ItemSet,
    item_metas: &[Arc<ItemMeta>],
    equipment_slots: &[String],
) -> Vec<String> {
    let mut entries: Vec<(usize, usize, String)> = set
        .slots
        .iter()
        .enumerate()
        .filter(|(_, slot)| slot.item_id != 0)
        .filter_map(|(slot_idx, slot)| {
            let item_idx = doc.items.iter().position(|item| item.id == slot.item_id)?;
            let title = &item_metas.get(item_idx)?.title;
            let order = equipment_slots
                .iter()
                .position(|name| name == &slot.name)
                .unwrap_or(usize::MAX);
            Some((order, slot_idx, format!("{}: {title}", slot.name)))
        })
        .collect();
    entries.sort_by_key(|&(order, slot_idx, _)| (order, slot_idx));
    entries.into_iter().map(|(_, _, line)| line).collect()
}

/// The active ID, or the ID of the first set when no set has the active ID.
pub(crate) fn resolved<T>(sets: &[T], active: u32, id: impl Fn(&T) -> u32) -> u32 {
    if sets.iter().any(|set| id(set) == active) {
        active
    } else {
        sets.first().map_or(active, id)
    }
}

/// Lists the sets of a build.
pub(crate) fn set_views(
    doc: &BuildDocument,
    game_data: Option<&Arc<GameData>>,
    flags: &BTreeMap<String, bool>,
    item_metas: &[Arc<ItemMeta>],
    equipment_slots: &[String],
) -> SetViews {
    let tree_specs: Vec<_> = (1..)
        .zip(&doc.specs)
        .map(|(id, spec)| TreeSpecSummary {
            id,
            title: spec.title.clone().unwrap_or_else(|| "Default".to_owned()),
            older_version: game_data.and_then(|game_data| older_tree_version(spec, game_data)),
        })
        .collect();
    let item_sets: Vec<_> = (doc.item_sets.iter())
        .map(|set| ItemSetSummary {
            id: set.id,
            title: pob_build::set_display_title(set.title.as_deref(), set.id, "Set"),
            slots: item_set_slots(doc, set, item_metas, equipment_slots),
        })
        .collect();
    let skill_sets: Vec<_> = (doc.skill_sets.iter())
        .map(|set| summary(set.id, set.title.as_deref(), "Set"))
        .collect();
    let config_sets: Vec<_> = (doc.config_sets.iter())
        .map(|set| summary(set.id, set.title.as_deref(), "Set"))
        .collect();
    let active_item_set = resolved(&item_sets, doc.active_item_set, |set| set.id);
    let weapon_set = doc
        .item_sets
        .iter()
        .find(|set| set.id == active_item_set)
        .map_or(1, |set| set.weapon_set);
    let weapon_set_count = match game_data.map(|game_data| &game_data.constants) {
        Some(GameConstants::Poe2(constants)) => constants.character.weapon_set_count(
            weapon_set == 3,
            flags.get("AdditionalWeaponSet") == Some(&true),
        ),
        // A `PoE` 2 build without its game data shows the sets of the weapon swap too.
        _ => WEAPON_SWAP_SETS,
    };
    SetViews {
        active_spec: resolved(&tree_specs, doc.active_spec, |set| set.id),
        tree_versions: game_data.map(|game_data| tree_versions(doc, game_data)),
        weapon_set,
        weapon_set_count,
        active_item_set,
        active_skill_set: resolved(&skill_sets, doc.active_skill_set, |set| set.id),
        active_config_set: resolved(&config_sets, doc.active_config_set, |set| set.id),
        tree_specs,
        item_sets,
        item_set_slots: item_set_slot_ids(doc),
        skill_sets,
        config_sets,
        loadouts: named_loadouts(doc)
            .into_iter()
            .map(|loadout| {
                let (class_label, points_used) =
                    loadout_spec_info(doc, game_data.map(Arc::as_ref), loadout.tree_spec);
                NamedLoadoutView {
                    name: loadout.name,
                    tree_spec: loadout.tree_spec,
                    item_set: loadout.item_set,
                    skill_set: loadout.skill_set,
                    config_set: loadout.config_set,
                    tagged: loadout.tagged,
                    class_label,
                    points_used,
                }
            })
            .collect(),
    }
}

fn item_set_slot_ids(doc: &BuildDocument) -> BTreeMap<u32, BTreeMap<String, u32>> {
    doc.item_sets
        .iter()
        .map(|set| {
            let slots = set
                .slots
                .iter()
                .filter(|slot| slot.item_id != 0)
                .map(|slot| (slot.name.clone(), slot.item_id))
                .collect();
            (set.id, slots)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summaries_keep_occupied_slots_of_each_item_set() -> Result<(), Box<dyn std::error::Error>> {
        let doc = BuildDocument::parse(
            r#"<PathOfBuilding><Build level="1" className="Marauder"/>
            <Items activeItemSet="7">
              <Item id="1">Rarity: NORMAL
Iron Ring</Item>
              <ItemSet id="7"><Slot name="Ring 1" itemId="1"/><Slot name="Ring 2" itemId="0"/></ItemSet>
              <ItemSet id="9"><Slot name="Ring 2" itemId="1"/></ItemSet>
            </Items></PathOfBuilding>"#,
        )?;
        let views = set_views(&doc, None, &BTreeMap::new(), &[], &[]);
        let slots = views.item_set_slots;
        assert_eq!(
            slots,
            BTreeMap::from([
                (7, BTreeMap::from([("Ring 1".to_owned(), 1)])),
                (9, BTreeMap::from([("Ring 2".to_owned(), 1)])),
            ]),
        );
        Ok(())
    }
}
