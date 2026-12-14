//! Lists of the tree specs, item sets, skill sets, and config sets of a build.

use std::collections::BTreeMap;

use pob_app::{NamedLoadout, named_loadouts};
use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use serde::Serialize;

/// One selectable set of a build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NamedSetSummary {
    /// Set ID. For tree specs, the 1-based position.
    pub id: u32,
    /// Title, or `Default` / `<Kind> N` when the set has none.
    pub title: String,
}

/// The sets of a build and the active ID of each kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SetViews {
    /// Passive tree specs.
    pub tree_specs: Vec<NamedSetSummary>,
    /// 1-based position of the active tree spec.
    pub active_spec: u32,
    /// Item sets.
    pub item_sets: Vec<NamedSetSummary>,
    /// Occupied slots and their item IDs, by item set ID.
    pub item_set_slots: BTreeMap<u32, BTreeMap<String, u32>>,
    /// ID of the active item set.
    pub active_item_set: u32,
    /// Active weapon set of the active item set (`1`, `2`, or `3`).
    pub weapon_set: u32,
    /// Number of weapon sets available (`2`, or `3` in `PoE` 2 with `AdditionalWeaponSet` or set 3
    /// active).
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
    pub loadouts: Vec<NamedLoadout>,
}

fn summary(id: u32, title: Option<&str>, kind: &str) -> NamedSetSummary {
    NamedSetSummary {
        id,
        title: pob_app::set_display_title(title, id, kind),
    }
}

/// The active ID, or the ID of the first set when no set has the active ID.
fn resolved(sets: &[NamedSetSummary], active: u32) -> u32 {
    if sets.iter().any(|set| set.id == active) {
        active
    } else {
        sets.first().map_or(active, |set| set.id)
    }
}

/// Lists the sets of a build.
pub(crate) fn set_views(doc: &BuildDocument, flags: &BTreeMap<String, bool>) -> SetViews {
    let tree_specs: Vec<_> = (1..)
        .zip(&doc.specs)
        .map(|(id, spec)| summary(id, spec.title.as_deref(), "Tree"))
        .collect();
    let item_sets: Vec<_> = (doc.item_sets.iter())
        .map(|set| summary(set.id, set.title.as_deref(), "Set"))
        .collect();
    let skill_sets: Vec<_> = (doc.skill_sets.iter())
        .map(|set| summary(set.id, set.title.as_deref(), "Set"))
        .collect();
    let config_sets: Vec<_> = (doc.config_sets.iter())
        .map(|set| summary(set.id, set.title.as_deref(), "Set"))
        .collect();
    let active_item_set = resolved(&item_sets, doc.active_item_set);
    let weapon_set = doc
        .item_sets
        .iter()
        .find(|set| set.id == active_item_set)
        .map_or(1, |set| set.weapon_set);
    let weapon_set_count = if doc.game == Game::Poe2
        && (weapon_set == 3 || flags.get("AdditionalWeaponSet") == Some(&true))
    {
        3
    } else {
        2
    };
    SetViews {
        active_spec: resolved(&tree_specs, doc.active_spec),
        weapon_set,
        weapon_set_count,
        active_item_set,
        active_skill_set: resolved(&skill_sets, doc.active_skill_set),
        active_config_set: resolved(&config_sets, doc.active_config_set),
        tree_specs,
        item_sets,
        item_set_slots: item_set_slots(doc),
        skill_sets,
        config_sets,
        loadouts: named_loadouts(doc),
    }
}

fn item_set_slots(doc: &BuildDocument) -> BTreeMap<u32, BTreeMap<String, u32>> {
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
        let views = set_views(&doc, &BTreeMap::new());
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
