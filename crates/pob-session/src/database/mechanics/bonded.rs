//! The Bonded modifiers of runes and idols (`PoE` 2), which need a passive.

use pob_build::{GameData, PassiveRule};
use pob_data_gen::game_data::{RuneDef, RuneSlotMods};
use pob_data_gen::tree::TreeNode;

use crate::database::entries::title_case;
use crate::database::{
    DatabaseCategory, DetailSection, EffectGroup, EntryEffect, EntryId, EntryLink, SectionBody,
    TextBlock,
};

/// The start of the name of a rune that Aldur's Legacy makes from a unique item.
const LEGACY_PREFIX: &str = "Legacy of ";

/// The title of the group of `rune`.
fn group_title(rune: &RuneDef) -> &'static str {
    if rune.name.starts_with(LEGACY_PREFIX) {
        "Legacy runes"
    } else if rune.slots.iter().any(|slot| slot.kind == "Idol") {
        "Idols"
    } else {
        "Runes"
    }
}

/// The Bonded modifiers of `rune`, each set with the items that it applies to.
fn bonded(rune: &RuneDef) -> Vec<TextBlock> {
    let mut sets: Vec<(&[String], Vec<&RuneSlotMods>)> = Vec::new();
    for slot in rune.slots.iter().filter(|slot| !slot.bonded.is_empty()) {
        match sets.iter_mut().find(|(lines, _)| *lines == slot.bonded) {
            Some((_, slots)) => slots.push(slot),
            None => sets.push((&slot.bonded, vec![slot])),
        }
    }
    let sets = sets.into_iter().map(|(lines, slots)| {
        let slots: Vec<String> = slots.iter().map(|slot| title_case(&slot.slot)).collect();
        TextBlock {
            heading: Some(slots.join(", ")),
            lines: lines.to_vec(),
        }
    });
    sets.collect()
}

/// The section of the passive `node` that lists the Bonded modifiers of each rune and idol. `None`
/// for a passive that does not turn them on.
pub(in crate::database) fn granted(game_data: &GameData, node: &TreeNode) -> Option<DetailSection> {
    if !game_data.turns_on(node, PassiveRule::BondedModifiers) {
        return None;
    }
    // The page opens the first groups of a long list.
    let mut groups = ["Runes", "Idols", "Legacy runes"].map(|title| EffectGroup {
        title: title.to_owned(),
        rows: Vec::new(),
    });
    for rune in &game_data.data.runes {
        let effects = bonded(rune);
        let title = group_title(rune);
        let group = groups.iter_mut().find(|group| group.title == title);
        if let Some(group) = group.filter(|_| !effects.is_empty()) {
            group.rows.push(EntryEffect {
                entry: EntryLink {
                    id: EntryId {
                        category: DatabaseCategory::Runes,
                        key: rune.base_id.clone(),
                    },
                    name: rune.name.clone(),
                },
                effects,
            });
        }
    }
    for group in &mut groups {
        group.rows.sort_by(|a, b| a.entry.name.cmp(&b.entry.name));
    }
    Some(DetailSection {
        title: "Bonded modifiers of each rune and idol".to_owned(),
        body: SectionBody::Effects {
            note: Some("The modifiers depend on the item that has the rune or idol.".to_owned()),
            groups: groups.into(),
        },
    })
}
