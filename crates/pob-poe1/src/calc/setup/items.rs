//! Usable equipped items, item metadata, Kalandra's Touch reflection, and Split Personality
//! distance scaling.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use pob_core::CalcWarnings;
use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_core::mod_db::{ItemInfo, Mod, ModDB, ModList, ModStore, ModTag, ModValue};
use pob_data_gen::game_data::{GameDataBundle, GemDef};
use pob_data_gen::tree::{PassiveTreeData, TreeClass};

use super::{NECROMANTIC_AEGIS, node_mods, tree_allows_third_ring};
use crate::calc::cluster::{SubgraphLinks, class_start_id, path_to_class_start};
use crate::calc::config::Config;
use crate::calc::gear::tables::tables;
use crate::calc::gear::{self, ReplacedJewel, SlotItem};
use crate::item::{ItemBases, ItemInfluence, ItemRarity, ParsedItem};
use crate::mod_parser::ModParser;

/// An item with its modifiers.
pub(super) type ItemEntry = (SlotItem, ParsedItem, Vec<Mod>);

/// Items with their modifiers.
type ItemEntries = Vec<ItemEntry>;

/// Whether the tree's version and passives make an equipment slot available.
#[must_use]
pub fn equipment_slot_available(slot: &str, tree_version: &str, third_ring: bool) -> bool {
    match slot {
        "Ring 3" => third_ring,
        "Graft 1" | "Graft 2" => tree_version.contains("3_27"),
        "Head" | "Body" | "Arm" | "Leg" => tree_version.contains("3_30"),
        _ if slot.starts_with("Weapon 1 Set 3") || slot.starts_with("Weapon 2 Set 3") => false,
        _ => true,
    }
}

/// Equipped items that the build can use, and the slots and items that cannot be used.
pub(super) struct UsableItems {
    /// Items that the build uses.
    pub(super) entries: ItemEntries,
    /// Slots that an item or a passive disables.
    pub(super) disabled: BTreeSet<String>,
    /// Items in the disabled slots.
    pub(super) unworn: ItemEntries,
    /// The limit key of each jewel that is over its limit.
    pub(super) over_limit_jewels: Vec<String>,
}

impl UsableItems {
    /// The problems of the items: the jewels over their limits and the missing anoints.
    pub(super) fn warnings(
        &self,
        options: &ItemBases,
        tree: &PassiveTreeData,
        spec: &TreeSpec,
    ) -> CalcWarnings {
        let items = self
            .entries
            .iter()
            .map(|(item, parsed, _)| (item.slot.as_str(), parsed));
        CalcWarnings {
            jewel_limit: self.over_limit_jewels.clone(),
            missing_anoint: gear::missing_anoints(items, options, tree, spec),
            ..CalcWarnings::default()
        }
    }
}

/// Equipped items that the build can use: `Ring 3` only when the tree grants it, and abyssal
/// jewels only in existing sockets.
pub(super) fn usable_items(
    doc: &BuildDocument,
    spec: &TreeSpec,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    (options, config, parser): (&ItemBases, &Config, &ModParser),
    replaced: Option<ReplacedJewel<'_>>,
) -> UsableItems {
    let allow_ring3 = tree_allows_third_ring(tree, spec, parser);
    let ignore_limits = config.flag("ignoreJewelLimits");
    let (parsed, over_limit_jewels) =
        gear::equipped_parsed(doc, spec, options, parser, (ignore_limits, replaced));
    let entries: Vec<_> = parsed
        .into_iter()
        .filter(|(slot, _, _)| equipment_slot_available(slot, &tree.tree_version, allow_ring3))
        .map(|(slot, raw_id, parsed)| gear::process_parsed(&slot, raw_id, parsed, data, parser))
        .collect();
    let disabled = if config.flag("ignoreItemDisablers") {
        BTreeSet::new()
    } else {
        gear::disabled_slots(&entries, &disabling_mods(tree, spec, parser), |slot| {
            gear::flask_type(doc, slot, options, parser)
        })
    };
    let (entries, unworn) = entries
        .into_iter()
        .partition(|(item, _, _)| !disabled.contains(&item.slot));
    UsableItems {
        entries: gear::filter_abyssal(entries),
        disabled,
        unworn,
        over_limit_jewels,
    }
}

/// The modifiers of the allocated passives that disable items.
fn disabling_mods(tree: &PassiveTreeData, spec: &TreeSpec, parser: &ModParser) -> Vec<Mod> {
    let nodes = spec.nodes.iter().filter_map(|id| tree.node(*id));
    nodes
        .filter(|node| node.stats.iter().any(|line| line.starts_with("Can't use ")))
        .flat_map(|node| {
            let replaced = spec.overrides.iter().find(|over| over.node_id == node.id);
            node_mods(node, replaced, parser)
        })
        .collect()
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

pub(super) fn mirror_kalandras_touch(
    entries: &mut [(SlotItem, ParsedItem, Vec<Mod>)],
    data: &GameDataBundle,
    parser: &ModParser,
) {
    for idx in 0..entries.len() {
        if !entries[idx].1.name.contains("Kalandra's Touch") {
            continue;
        }
        let slot = entries[idx].0.slot.clone();
        let target = match slot.as_str() {
            "Ring 1" => "Ring 2",
            "Ring 2" => "Ring 1",
            _ => continue,
        };
        let source = format!("Item:Kalandra:{slot}");
        // Upstream copies the modifiers of the other ring for the slot of Kalandra's Touch
        // (`slotModList[slot.slotNum]`, `CalcSetup.lua:1225`).
        let mirrored: Vec<Mod> = entries
            .iter()
            .find(|(s, p, _)| s.slot == target && !p.name.contains("Kalandra's Touch"))
            .map_or_default(|(_, other, _)| {
                let (_, _, mods) = gear::process_parsed(&slot, 0, other.clone(), data, parser);
                mods.into_iter()
                    .filter(|m| !is_for_sockets(m))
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

/// Takes the defenses and modifiers of the shield from the player if the player has allocated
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
            slot_item.defenses = None;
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
    (tree, spec, class): (&PassiveTreeData, &TreeSpec, &TreeClass),
    links: &SubgraphLinks,
    entries: &mut [(SlotItem, ParsedItem, Vec<Mod>)],
) {
    let alloc: HashSet<u32> = spec.nodes.iter().copied().collect();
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
        let Some(dist) = distance_to_class_start(tree, links, &alloc, class, node_id) else {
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
    db.state.gem_game_ids = Arc::clone(&tables(data).gem_game_ids);
}

pub(in crate::calc) fn gem_game_ids(gems: &[GemDef]) -> HashMap<String, String> {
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
            defenses: None,
            weapon: None,
            off_weapon: None,
            abyssal_sockets: 0,
            sockets: Vec::new(),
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
            game_id: id.to_owned(),
            granted_effect_id: granted.to_owned(),
            secondary_granted_effect_id: secondary.map(str::to_owned),
            additional_granted_effect_ids: Vec::new(),
            gem_family: None,
            tag_string: String::new(),
            gem_type: None,
            tier: None,
            weapon_requirements: None,
            secondary_effect_name: None,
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
            is_lineage: false,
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
