//! Usable equipped items, item metadata, Kalandra's Touch reflection, and Split Personality
//! distance scaling.

use std::collections::{HashMap, HashSet};

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_core::mod_db::{ItemInfo, Mod, ModDB, ModList, ModStore, ModTag, ModType, ModValue};
use pob_data_gen::game_data::{GameDataBundle, GemDef};
use pob_data_gen::tree::{PassiveTreeData, TreeClass};

use super::{NECROMANTIC_AEGIS, tree_allows_third_ring};
use crate::calc::buffs::gems::resolve_gem_skills;
use crate::calc::cluster::{SubgraphLinks, class_start_id, path_to_class_start, subgraph_links};
use crate::calc::gear::{self, SlotItem};
use crate::item::{ItemBases, ItemInfluence, ItemRarity, ParsedItem, SocketColor};

/// Equipped items that the build can use: `Ring 3` only when the tree grants it, and abyssal
/// jewels only in existing sockets.
pub(super) fn usable_items(
    doc: &BuildDocument,
    spec: &TreeSpec,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    options: &ItemBases,
    ignore_jewel_limits: bool,
) -> Vec<(SlotItem, ParsedItem, Vec<Mod>)> {
    let allow_ring3 = tree_allows_third_ring(tree, spec);
    let entries = gear::equipped_parsed(doc, spec, options, ignore_jewel_limits)
        .into_iter()
        .filter(|(slot, _, _)| allow_ring3 || slot != "Ring 3")
        .map(|(slot, raw_id, parsed)| gear::process_parsed(&slot, raw_id, parsed, data))
        .collect();
    gear::filter_abyssal(entries)
}

fn rarity_name(rarity: ItemRarity) -> String {
    match rarity {
        ItemRarity::Normal => "NORMAL",
        ItemRarity::Magic => "MAGIC",
        ItemRarity::Rare => "RARE",
        ItemRarity::Unique => "UNIQUE",
        ItemRarity::Relic => "RELIC",
    }
    .to_owned()
}

fn to_item_info(slot_item: &SlotItem, parsed: &ParsedItem) -> ItemInfo {
    let explicit_lines = parsed
        .explicit_mods
        .iter()
        .filter(|l| !l.tags.disabled && parsed.mod_line_active(&l.tags))
        .map(|l| l.text.clone())
        .collect();
    let other_lines = [
        &parsed.enchants,
        &parsed.scourge_mods,
        &parsed.implicit_mods,
        &parsed.crucible_mods,
    ]
    .into_iter()
    .flatten()
    .filter(|l| !l.tags.disabled && parsed.mod_line_active(&l.tags))
    .map(|l| l.text.clone())
    .collect();
    ItemInfo {
        name: parsed.name.clone(),
        item_type: slot_item.item_type.clone(),
        rarity: rarity_name(parsed.rarity),
        corrupted: parsed.corrupted,
        shaper: parsed.influences.contains(&ItemInfluence::Shaper),
        elder: parsed.influences.contains(&ItemInfluence::Elder),
        explicit_lines,
        other_lines,
    }
}

pub(super) fn mirror_kalandras_touch(entries: &mut [(SlotItem, ParsedItem, Vec<Mod>)]) {
    for idx in 0..entries.len() {
        if !entries[idx].1.name.contains("Kalandra's Touch") {
            continue;
        }
        let target = match entries[idx].0.slot.as_str() {
            "Ring 1" => "Ring 2",
            "Ring 2" => "Ring 1",
            _ => continue,
        };
        let source = format!("Item:Kalandra:{}", entries[idx].0.slot);
        let mirrored: Vec<Mod> = entries
            .iter()
            .position(|(s, p, _)| s.slot == target && !p.name.contains("Kalandra's Touch"))
            .map_or_default(|other| {
                entries[other]
                    .2
                    .iter()
                    .filter(|m| !is_for_sockets(m))
                    .cloned()
                    .map(|m| m.with_source(&source))
                    .collect()
            });
        entries[idx].2.retain(|m| m.name == "ExtraSkill");
        entries[idx].2.extend(mirrored);
    }
}

/// Whether the modifier applies to the gems in the item.
pub(in crate::calc) fn is_for_sockets(m: &Mod) -> bool {
    m.tags
        .iter()
        .any(|tag| matches!(tag, ModTag::SocketedIn(_)))
}

/// Takes the defences and modifiers of the shield from the player if the player has allocated
/// Necromantic Aegis.
pub(super) fn give_shield_to_minions(
    allocated: &[String],
    entries: &mut [(SlotItem, ParsedItem, Vec<Mod>)],
) {
    if !allocated.iter().any(|name| name == NECROMANTIC_AEGIS) {
        return;
    }
    for (slot_item, _, mods) in entries {
        if slot_item.item_type == "Shield" {
            slot_item.defences = None;
            mods.retain(is_for_sockets);
        }
    }
}

fn bump_item_influences(src: &ParsedItem, bump: &mut impl FnMut(&str)) {
    bump(if src.corrupted {
        "CorruptedItem"
    } else {
        "NonCorruptedItem"
    });
    if src.influences.contains(&ItemInfluence::Shaper)
        || src.influences.contains(&ItemInfluence::Elder)
    {
        bump("ShaperOrElderItem");
    }
    for (inf, mult) in [
        (ItemInfluence::Shaper, "ShaperItem"),
        (ItemInfluence::Elder, "ElderItem"),
        (ItemInfluence::Warlord, "WarlordItem"),
        (ItemInfluence::Hunter, "HunterItem"),
        (ItemInfluence::Crusader, "CrusaderItem"),
        (ItemInfluence::Redeemer, "RedeemerItem"),
    ] {
        if src.influences.contains(&inf) {
            bump(mult);
        } else {
            bump(&format!("Non{mult}"));
        }
    }
}

/// Item types that do not count as gear in item multipliers (`CalcSetup.lua:1311`).
/// The slot name also excludes jewels, abyss jewels, and flasks whose base type is unknown (empty
/// `item_type`).
fn is_gear(item: &SlotItem) -> bool {
    !matches!(
        item.item_type.as_str(),
        "Jewel" | "Flask" | "Tincture" | "Graft" | "Viscera"
    ) && !item.slot.starts_with("Jewel ")
        && !item.slot.starts_with("Flask ")
        && !item.slot.contains("Abyssal Socket")
}

/// Weapon types drop the handedness prefix: "Two Handed Sword" gives "Sword".
fn item_type_key(item_type: &str) -> String {
    let squashed = item_type.replace(' ', "");
    squashed
        .rfind("Handed")
        .map_or(squashed.as_str(), |i| &squashed[i + "Handed".len()..])
        .to_owned()
}

fn bump_item_counts(
    slot_item: &SlotItem,
    parsed: &ParsedItem,
    src: &ParsedItem,
    db: &mut ModDB<'_>,
    bump: &mut impl FnMut(&str),
) {
    let key = match parsed.rarity {
        ItemRarity::Unique | ItemRarity::Relic => "UniqueItem",
        ItemRarity::Rare => "RareItem",
        ItemRarity::Magic => "MagicItem",
        ItemRarity::Normal => "NormalItem",
    };
    bump(key);
    db.state
        .set_condition(&format!("{key}In{}", slot_item.slot), true);
    bump_item_influences(src, bump);
    bump(&format!("{}Item", item_type_key(&slot_item.item_type)));
    if slot_item.item_type == "Ring"
        && let Some(base) = &parsed.base_name
    {
        bump(&format!("{}Equipped", base.replace(' ', "")));
    }
}

pub(super) fn record_item_metadata(
    db: &mut ModDB<'_>,
    entries: &[(SlotItem, ParsedItem, Vec<Mod>)],
) {
    for (slot_item, parsed, _) in entries {
        db.state
            .items
            .insert(slot_item.slot.clone(), to_item_info(slot_item, parsed));
    }
    let mut counts: HashMap<String, f64> = HashMap::new();
    for (slot_item, parsed, _) in entries {
        if !is_gear(slot_item) {
            continue;
        }
        let other = match slot_item.slot.as_str() {
            "Ring 1" => Some("Ring 2"),
            "Ring 2" => Some("Ring 1"),
            _ => None,
        };
        let src = other
            .filter(|_| parsed.name.contains("Kalandra's Touch"))
            .and_then(|o| {
                entries
                    .iter()
                    .find(|(s, p, _)| s.slot == o && !p.name.contains("Kalandra's Touch"))
            })
            .map_or(parsed, |(_, p, _)| p);
        bump_item_counts(slot_item, parsed, src, db, &mut |name| {
            *counts.entry(name.to_owned()).or_insert(0.0) += 1.0;
        });
    }
    record_abyss_jewels(db, entries, &mut counts);
    for (name, count) in counts {
        let prev = db.state.multipliers.get(&name).copied().unwrap_or(0.0);
        db.state.set_multiplier(&name, prev + count);
    }
    for (slot_item, _, _) in entries {
        if !slot_item.slot.starts_with("Jewel ") && !slot_item.slot.starts_with("Flask") {
            db.state
                .set_condition(&format!("Using{}", slot_item.slot), true);
        }
    }
}

/// Abyss jewel conditions and multipliers (`CalcSetup.lua:1113-1129`).
fn record_abyss_jewels(
    db: &mut ModDB<'_>,
    entries: &[(SlotItem, ParsedItem, Vec<Mod>)],
    counts: &mut HashMap<String, f64>,
) {
    let mut bump = |name: &str| *counts.entry(name.to_owned()).or_insert(0.0) += 1.0;
    for (slot_item, parsed, _) in entries {
        let base = parsed.base_name.as_deref().unwrap_or_default();
        if slot_item.item_type != "Jewel" || !base.ends_with(" Eye Jewel") {
            continue;
        }
        let base_key = base.replace(' ', "");
        if !db.state.conditions.contains_key(&format!("Have{base_key}")) {
            db.state.set_condition(&format!("Have{base_key}"), true);
            bump("AbyssJewelType");
        }
        if let Some((parent, _)) = gear::abyssal_parent(&slot_item.slot) {
            db.state
                .set_condition(&format!("Have{base_key}In{parent}"), true);
            bump(&format!("{base_key}In{parent}"));
        }
        bump("AbyssJewel");
        bump(match parsed.rarity {
            ItemRarity::Normal => "NormalAbyssJewels",
            ItemRarity::Magic => "MagicAbyssJewels",
            ItemRarity::Rare => "RareAbyssJewels",
            ItemRarity::Unique | ItemRarity::Relic => "UniqueAbyssJewels",
        });
        bump(&base_key);
    }
}

/// Records `SocketedGemsIn<Slot>` multipliers (`CalcSetup.lua:1347-1386`).
///
/// Counts enabled gems with known gem data in enabled, non-generated groups of the slot, capped by
/// the item's coloured socket count.
pub(super) fn record_socketed_gems(
    db: &mut ModDB<'_>,
    doc: &BuildDocument,
    data: &GameDataBundle,
    entries: &[(SlotItem, ParsedItem, Vec<Mod>)],
) {
    let use_second = crate::calc::buffs::gems::use_second_weapon_set(doc);
    let Some(set) = doc
        .skill_sets
        .iter()
        .find(|s| s.id == doc.active_skill_set)
        .or_else(|| doc.skill_sets.first())
    else {
        return;
    };
    for (slot_item, parsed, _) in entries {
        let slot = slot_item.slot.as_str();
        // The swap weapons took the main slot names, but their groups keep the swap slot.
        let group_slot = if use_second && slot.starts_with("Weapon ") {
            format!("{slot} Swap")
        } else {
            slot.to_owned()
        };
        let sockets = parsed
            .sockets
            .iter()
            .flat_map(|g| &g.sockets)
            .filter(|c| !matches!(c, SocketColor::A | SocketColor::D))
            .count();
        // Upstream adds these as item modifiers (`Item.lua:2287`), so queries that filter by
        // source, such as the passive tree sums, do not see them.
        for m in socket_color_mods(slot, parsed) {
            db.add_mod(m);
        }
        let gems: usize = set
            .groups
            .iter()
            .filter(|g| {
                g.enabled && g.source.is_none() && g.slot.as_deref() == Some(group_slot.as_str())
            })
            .flat_map(|g| &g.gems)
            .filter(|g| g.enabled && !resolve_gem_skills(data, g).is_empty())
            .count();
        db.state.set_multiplier(
            &format!("SocketedGemsIn{slot}"),
            f64::from(u32::try_from(gems.min(sockets)).unwrap_or(u32::MAX)),
        );
    }
}

/// `Multiplier:<Color>SocketIn<slot>` modifiers of an item's sockets (`Item.lua:2287-2300`).
pub(in crate::calc) fn socket_color_mods(slot: &str, parsed: &ParsedItem) -> Vec<Mod> {
    [
        (SocketColor::R, "Red"),
        (SocketColor::G, "Green"),
        (SocketColor::B, "Blue"),
        (SocketColor::W, "White"),
    ]
    .into_iter()
    .filter_map(|(color, name)| {
        let count = parsed
            .sockets
            .iter()
            .flat_map(|g| &g.sockets)
            .filter(|&&c| c == color)
            .count();
        (count > 0).then(|| {
            Mod::number(
                &format!("Multiplier:{name}SocketIn{slot}"),
                ModType::Base,
                f64::from(u32::try_from(count).unwrap_or(u32::MAX)),
            )
            .with_source("Item Sockets")
        })
    })
    .collect()
}

/// Number of allocated nodes between a jewel socket and the class start
/// (`PassiveSpec.lua:SetNodeDistanceToClassStart`).
fn distance_to_class_start(
    tree: &PassiveTreeData,
    links: &SubgraphLinks,
    alloc: &HashSet<u32>,
    class: &TreeClass,
    root_id: u32,
) -> Option<u32> {
    let start_id = class_start_id(tree, class)?;
    let path = path_to_class_start(tree, links, alloc, start_id, root_id)?;
    u32::try_from(path.len() - 1).ok()
}

/// The number that a jewel stores under `key` (`jewelData`).
pub(super) fn jewel_data(mods: &[Mod], key: &str) -> Option<f64> {
    let entries = mods.iter().filter(|m| m.name == "JewelData");
    let mut entries = entries.filter_map(|m| match &m.value {
        ModValue::ListEntry(entry) => Some(entry),
        _ => None,
    });
    let entry = entries.find(|e| matches!(e.get("key"), Some(ModValue::Text(k)) if k == key))?;
    entry.get("value")?.as_number()
}

/// Socket ids of the jewels whose effect scales with the distance to the class start.
pub(super) fn split_personality_sockets(
    entries: &[(SlotItem, ParsedItem, Vec<Mod>)],
) -> HashSet<u32> {
    entries
        .iter()
        .filter(|(_, _, mods)| jewel_data(mods, "jewelIncEffectFromClassStart").is_some())
        .filter_map(|(item, _, _)| item.slot.strip_prefix("Jewel ")?.parse().ok())
        .collect()
}

pub(super) fn apply_split_personality(
    db: &ModDB<'_>,
    tree: &PassiveTreeData,
    spec: &TreeSpec,
    class: &TreeClass,
    entries: &mut [(SlotItem, ParsedItem, Vec<Mod>)],
) {
    let alloc: HashSet<u32> = spec.nodes.iter().copied().collect();
    let links = subgraph_links(entries);
    for (slot_item, _, mods) in entries {
        let Some(node_id) = slot_item
            .slot
            .strip_prefix("Jewel ")
            .and_then(|s| s.parse::<u32>().ok())
        else {
            continue;
        };
        let Some(inc_per_node) = jewel_data(mods, "jewelIncEffectFromClassStart") else {
            continue;
        };
        let Some(dist) = distance_to_class_start(tree, &links, &alloc, class, node_id) else {
            continue;
        };
        if dist == 0 {
            continue;
        }
        let scale = 1.0 + f64::from(dist) * inc_per_node / 100.0;
        let orig = std::mem::take(mods);
        let mut scaled = ModList::with_parent(db);
        scaled.scale_add_list(&orig, scale);
        *mods = scaled.mods().to_vec();
    }
}

/// Records the game ID of each gem by name (`calcLib.getGameIdFromGemName`). Transfigured
/// versions share the ID of the base gem, and Vaal gems share the ID of the gem their
/// secondary skill belongs to (`Data.lua:1117-1123`).
pub(super) fn record_gem_game_ids(db: &mut ModDB<'_>, data: &GameDataBundle) {
    db.state.gem_game_ids.extend(gem_game_ids(&data.gems));
}

fn gem_game_ids(gems: &[GemDef]) -> HashMap<String, String> {
    let own_id = |gem: &GemDef| match gem.id.rfind("Alt") {
        Some(at) if gem.id[at + 3..].chars().all(|c| c.is_ascii_uppercase()) => {
            gem.id[..at].to_owned()
        }
        _ => gem.id.clone(),
    };
    gems.iter()
        .map(|gem| {
            let base = gem
                .secondary_granted_effect_id
                .as_ref()
                .filter(|_| gem.tags.iter().any(|tag| tag == "vaal"))
                .and_then(|secondary| gems.iter().find(|g| &g.granted_effect_id == secondary));
            (gem.name.to_lowercase(), own_id(base.unwrap_or(gem)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot_item(slot: &str, item_type: &str) -> SlotItem {
        SlotItem {
            slot: slot.to_owned(),
            name: String::new(),
            item_type: item_type.to_owned(),
            defences: None,
            weapon: None,
            off_weapon: None,
            abyssal_sockets: 0,
            req: [0.0; 3],
        }
    }

    #[test]
    fn jewels_and_flasks_with_an_unknown_base_are_not_gear() {
        assert!(is_gear(&slot_item("Body Armour", "Body Armour")));
        assert!(is_gear(&slot_item("Ring 1", "Ring")));
        assert!(!is_gear(&slot_item("Jewel 12345", "")));
        assert!(!is_gear(&slot_item("Flask 1", "")));
        assert!(!is_gear(&slot_item("Jewel 12345", "Jewel")));
        assert!(!is_gear(&slot_item("Flask 2", "Flask")));
        assert!(!is_gear(&slot_item("Body Armour Abyssal Socket 1", "")));
        assert!(!is_gear(&slot_item("Weapon 1 Swap Abyssal Socket 2", "")));
    }

    fn gem(id: &str, name: &str, granted: &str, secondary: Option<&str>, vaal: bool) -> GemDef {
        GemDef {
            id: id.to_owned(),
            name: name.to_owned(),
            granted_effect_id: granted.to_owned(),
            secondary_granted_effect_id: secondary.map(str::to_owned),
            additional_granted_effect_ids: Vec::new(),
            gem_family: None,
            granted_effect_display_order: Vec::new(),
            tags: if vaal {
                vec!["vaal".to_owned()]
            } else {
                Vec::new()
            },
            req_str: 0,
            req_dex: 0,
            req_int: 0,
            natural_max_level: 20,
            is_support: false,
            listing: pob_data_gen::game_data::GemListing::Listed,
        }
    }

    #[test]
    fn transfigured_and_vaal_gems_share_the_base_gem_game_id() {
        let gems = [
            gem("Gems/Cleave", "Cleave", "Cleave", None, false),
            gem(
                "Gems/CleaveAltX",
                "Cleave of Rage",
                "CleaveAltX",
                None,
                false,
            ),
            gem(
                "Gems/VaalCleave",
                "Vaal Cleave",
                "VaalCleave",
                Some("Cleave"),
                true,
            ),
        ];
        let ids = gem_game_ids(&gems);
        assert_eq!(ids["cleave"], "Gems/Cleave");
        assert_eq!(ids["cleave of rage"], "Gems/Cleave");
        assert_eq!(ids["vaal cleave"], "Gems/Cleave");
    }
}
