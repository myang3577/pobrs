//! The Crucible modifiers (`PoE` 1) of a weapon or a shield, by the node of the tree.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use pob_build::{GameData, base_crucible_mods};
use pob_data_gen::game_data::{BaseItemDef, CrucibleMod};

use super::{ModifierList, ModifierRow, ModifierTier};
use crate::database::{DetailSection, SectionBody};

/// The tiers of each modifier of a node, by the ID of the modifier.
type Families<'a> = BTreeMap<&'a str, Vec<(u8, Vec<String>)>>;

/// The ID that the tiers of `modifier` share: a tier adds its number.
fn family(modifier: &CrucibleMod) -> &str {
    let is_digit = |letter: char| letter.is_ascii_digit();
    modifier.id.trim_end_matches(is_digit)
}

/// The nodes that can have a modifier, for example `Nodes 3 and 4`.
fn nodes_title(nodes: &[usize]) -> String {
    let names: Vec<String> = nodes.iter().map(ToString::to_string).collect();
    match names.as_slice() {
        [node] => format!("Node {node}"),
        [others @ .., last] => format!("Nodes {} and {last}", others.join(", ")),
        [] => "Any node".to_owned(),
    }
}

fn row(mut tiers: Vec<(u8, Vec<String>)>) -> ModifierRow {
    if let [(_, lines)] = tiers.as_slice() {
        return ModifierRow::plain(lines.join(" / "));
    }
    tiers.sort_by_key(|(tier, _)| Reverse(*tier));
    let tiers = tiers.into_iter().map(|(tier, lines)| ModifierTier {
        name: format!("Tier {tier}"),
        lines,
    });
    ModifierRow::tiered(tiers.collect())
}

/// The Crucible modifiers that the normal items of `base` could have.
pub(super) fn section(game_data: &GameData, base: &BaseItemDef) -> Option<DetailSection> {
    let mut nodes: BTreeMap<&[usize], Families<'_>> = BTreeMap::new();
    for (modifier, lines) in base_crucible_mods(game_data, base) {
        let families = nodes.entry(&modifier.locations).or_default();
        let tiers = families.entry(family(modifier)).or_default();
        tiers.push((modifier.tier, lines));
    }
    let lists: Vec<ModifierList> = nodes
        .into_iter()
        .map(|(nodes, families)| ModifierList {
            title: Some(nodes_title(nodes)),
            rows: families.into_values().map(row).collect(),
        })
        .collect();
    (!lists.is_empty()).then(|| DetailSection {
        title: "Crucible (legacy)".to_owned(),
        body: SectionBody::Modifiers {
            note: None,
            is_legacy: true,
            lists,
        },
    })
}
