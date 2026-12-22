//! Items that can have more anoints (`ItemsTab:getMissingAnointCount` and
//! `missingAnointWarning` in `CalcSetup.lua:1022-1034`).

use pob_core::build_xml::TreeSpec;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use crate::item::{ItemBases, ParsedItem};

/// Equipment slots in the order of the Items tab (`baseSlots` in `ItemsTab.lua`). Jewel sockets
/// follow them.
const SLOT_ORDER: [&str; 22] = [
    "Weapon 1",
    "Weapon 2",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Ring 3",
    "Belt",
    "Graft 1",
    "Graft 2",
    "Flask 1",
    "Flask 2",
    "Flask 3",
    "Flask 4",
    "Flask 5",
    "Head",
    "Body",
    "Arm",
    "Leg",
];

/// Prefix of the slot names of tree jewels, such as `Jewel 26725`.
const JEWEL_PREFIX: &str = "Jewel ";

/// The label of each slot whose item can have more anoints, with the missing count when it is
/// more than one. `items` are the slot names and items that the build uses.
pub(in crate::calc) fn missing_anoints<'a>(
    items: impl IntoIterator<Item = (&'a str, &'a ParsedItem)>,
    options: &ItemBases,
    tree: &PassiveTreeData,
    spec: &TreeSpec,
) -> Vec<String> {
    let mut missing: Vec<_> = items
        .into_iter()
        .filter_map(|(slot, item)| {
            let count = missing_count(item, options);
            (count > 0).then_some((slot, count))
        })
        .collect();
    missing.sort_by_key(|(slot, _)| slot_rank(slot));
    missing
        .into_iter()
        .map(|(slot, count)| {
            let label = slot_label(slot, tree, spec);
            if count > 1 {
                format!("{label} ({count} missing)")
            } else {
                label
            }
        })
        .collect()
}

/// How many more anoints the item can have.
fn missing_count(item: &ParsedItem, options: &ItemBases) -> usize {
    let base = item.base_name.as_deref().and_then(|name| options.get(name));
    let sub_type = base.and_then(|base| base.sub_type.as_deref());
    let blightcore = sub_type == Some("Blightcore");
    let anointable = sub_type != Some("Talisman")
        && (item.can_be_anointed
            || blightcore
            || base.is_some_and(|base| base.item_type == "Amulet"));
    if !anointable {
        return 0;
    }
    let max = if item.can_have_four_enchants || blightcore {
        4
    } else if item.can_have_three_enchants {
        3
    } else if item.can_have_two_enchants {
        2
    } else {
        1
    };
    max - anoint_count(item, blightcore).min(max)
}

/// The anoints of an item: its lines that allocate a passive, in all variants
/// (`ItemsTab:getAnoint`).
fn anoint_count(item: &ParsedItem, blightcore: bool) -> usize {
    [
        &item.enchants,
        &item.scourge_mods,
        &item.implicit_mods,
        &item.explicit_mods,
        &item.crucible_mods,
    ]
    .into_iter()
    .flatten()
    .filter(|line| {
        allocates_passive(&line.text)
            || (blightcore
                && line
                    .text
                    .to_lowercase()
                    .starts_with("1 added passive skill is "))
    })
    .count()
}

/// Whether the line has `Allocates ` and a letter or a space after it (Lua `Allocates ([a-zA-Z
/// ]+)`).
fn allocates_passive(line: &str) -> bool {
    line.match_indices("Allocates ").any(|(at, word)| {
        line[at + word.len()..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == ' ')
    })
}

fn slot_rank(slot: &str) -> (usize, u32) {
    if let Some(node) = slot.strip_prefix(JEWEL_PREFIX) {
        return (SLOT_ORDER.len(), node.parse().unwrap_or(u32::MAX));
    }
    let rank = SLOT_ORDER.iter().position(|name| *name == slot);
    (rank.unwrap_or(SLOT_ORDER.len()), 0)
}

/// The label of a slot in the Items tab. A tree jewel socket is `Socket #N`, with the position of
/// the socket in the allocated sockets (`ItemsTab:UpdateSockets`).
fn slot_label(slot: &str, tree: &PassiveTreeData, spec: &TreeSpec) -> String {
    let Some(node) = slot
        .strip_prefix(JEWEL_PREFIX)
        .and_then(|id| id.parse::<u32>().ok())
    else {
        return slot.to_owned();
    };
    let is_socket = |id: &u32| {
        spec.sockets.contains_key(id)
            || tree
                .node(*id)
                .is_some_and(|node| node.kind == NodeKind::JewelSocket)
    };
    let position = spec
        .nodes
        .iter()
        .filter(|id| is_socket(id) && **id <= node)
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    format!("Socket #{position}")
}

#[cfg(test)]
mod tests {
    use pob_core::build_xml::TreeSpec;
    use pob_data_gen::tree::PassiveTreeData;

    use super::missing_anoints;
    use crate::item::{ItemBase, ItemBases, ParsedItem};

    fn bases() -> ItemBases {
        let mut bases = ItemBases::new();
        for (name, item_type, sub_type) in [
            ("Onyx Amulet", "Amulet", None),
            ("Ape Talisman", "Amulet", Some("Talisman")),
            ("Cord Belt", "Belt", None),
            ("Putrid Seed", "Jewel", Some("Blightcore")),
        ] {
            bases.insert(ItemBase {
                name: name.to_owned(),
                item_type: item_type.to_owned(),
                sub_type: sub_type.map(str::to_owned),
                ..ItemBase::default()
            });
        }
        bases
    }

    fn item(base: &str, lines: &[&str], bases: &ItemBases) -> ParsedItem {
        let data = pob_fixtures::shipped_bundle(pob_core::Game::Poe1)
            .unwrap_or_else(|e| unreachable!("{e}"));
        let trees = pob_fixtures::shipped_tree_names(pob_core::Game::Poe1)
            .unwrap_or_else(|e| unreachable!("{e}"));
        let parser = crate::mod_parser::ModParser::new(data, trees);
        let text = format!("Rarity: RARE\nTest Item\n{base}\n{}", lines.join("\n"));
        ParsedItem::parse_with(&text, bases, &parser)
    }

    /// The warnings of `items`, by slot name and item, with a jewel in socket 26725.
    fn warnings(items: &[(&str, ParsedItem)], bases: &ItemBases) -> Result<Vec<String>, String> {
        let tree: PassiveTreeData = serde_json::from_value(serde_json::json!({
            "game": "poe1", "tree_version": "3_30", "upstream_commit": "t", "classes": [],
            "groups": [], "nodes": [], "mastery_effects": {}
        }))
        .map_err(|err| err.to_string())?;
        let items = items.iter().map(|(slot, item)| (*slot, item));
        let spec = TreeSpec {
            nodes: vec![26725],
            sockets: [(26725, 1)].into(),
            ..TreeSpec::default()
        };
        Ok(missing_anoints(items, bases, &tree, &spec))
    }

    #[test]
    fn amulets_and_anointable_items_miss_their_anoints() -> Result<(), String> {
        let bases = bases();
        let items = [
            ("Belt", item("Cord Belt", &["Can be Anointed"], &bases)),
            ("Amulet", item("Onyx Amulet", &["+10 to Strength"], &bases)),
        ];
        // `ItemsTab.lua` `orderedSlots`: the amulet comes before the belt.
        assert_eq!(warnings(&items, &bases)?, ["Amulet", "Belt"]);

        let anointed = item("Onyx Amulet", &["Allocates Hatchet Master"], &bases);
        let talisman = item("Ape Talisman", &[], &bases);
        let extra = item(
            "Onyx Amulet",
            &[
                "Can have 2 additional Enchantment Modifiers",
                "Allocates Hatchet Master",
            ],
            &bases,
        );
        let none: [String; 0] = [];
        assert_eq!(warnings(&[("Amulet", anointed)], &bases)?, none);
        assert_eq!(warnings(&[("Amulet", talisman)], &bases)?, none);
        assert_eq!(
            warnings(&[("Amulet", extra)], &bases)?,
            ["Amulet (2 missing)"]
        );
        Ok(())
    }

    #[test]
    fn putrid_seeds_take_four_passives() -> Result<(), String> {
        let bases = bases();
        let seed = item(
            "Putrid Seed",
            &["1 Added Passive Skill is Heavy Hitter"],
            &bases,
        );
        assert_eq!(
            warnings(&[("Jewel 26725", seed)], &bases)?,
            ["Socket #1 (3 missing)"]
        );
        Ok(())
    }
}
