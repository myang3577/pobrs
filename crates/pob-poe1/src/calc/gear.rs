//! Equipped items: local defences and weapon data, plus global modifiers.

use std::collections::HashMap;

use pob_core::build_xml::{BuildDocument, RawItem, SlotAssignment, TreeSpec};
use pob_core::mod_db::{Mod, ModDB, ModList, ModStore, ModTag, ModType, ModValue, SocketedInTag};
use pob_data_gen::game_data::{ArmourStats, BaseItemDef, GameDataBundle};

use super::buffs::gems::{slot_in_active_set, use_second_weapon_set};
use super::buffs::same_mod_params;
use super::cluster;
use super::modlib::round;
use super::weapon::{self, WeaponData};
use crate::item::{
    DEFAULT_ITEM_AFFIX_QUALITY, ItemBases, ItemRarity, ParseOptions, ParsedItem, RangeInput,
    apply_range,
};
use crate::mod_parser::{JoinMode, parse_tagged_lines};

/// Defences granted by one armour piece after local modifiers.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct ItemDefences {
    pub(super) armour: f64,
    pub(super) evasion: f64,
    pub(super) energy_shield: f64,
    pub(super) ward: f64,
    pub(super) block: f64,
}

/// One equipped item.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct SlotItem {
    pub(super) slot: String,
    pub(super) item_type: String,
    pub(super) defences: Option<ItemDefences>,
    pub(super) weapon: Option<WeaponData>,
    pub(super) abyssal_sockets: u32,
    pub(super) req: [f64; 3],
}

/// Builds the base item table used by the item parser.
pub(super) fn item_bases(data: &GameDataBundle) -> ItemBases {
    ItemBases::from_bundle(data)
}

/// Slot assignments of the active item set.
fn active_slots(doc: &BuildDocument) -> &[SlotAssignment] {
    let set = doc
        .item_sets
        .iter()
        .find(|set| set.id == doc.active_item_set)
        .or_else(|| doc.item_sets.first());
    set.map_or(&[][..], |set| set.slots.as_slice())
}

/// Items that count towards the calculation: the active item set, plus jewels in allocated tree
/// sockets. Weapons of the inactive weapon set are skipped, and the swap weapons take the main
/// slot names when the second set is active (`CalcSetup.lua:854-859`). Jewels over their
/// `Limited to` count are skipped (`CalcSetup.lua:873-889`) unless `ignore_jewel_limits`.
pub(super) fn equipped<'a>(
    doc: &'a BuildDocument,
    spec: &TreeSpec,
    options: &ParseOptions,
    ignore_jewel_limits: bool,
) -> Vec<(String, &'a RawItem)> {
    let use_second = use_second_weapon_set(doc);
    let find = |id: u32| doc.items.iter().find(|item| item.id == id);
    let worn = active_slots(doc)
        .iter()
        .filter(|slot| counts_slot(&slot.name) && slot_in_active_set(Some(&slot.name), use_second))
        .filter_map(|slot| {
            let name = if use_second {
                slot.name.replace(" Swap", "")
            } else {
                slot.name.clone()
            };
            Some((name, find(slot.item_id)?))
        });
    let mut limits: HashMap<String, u32> = HashMap::new();
    let jewels = spec
        .sockets
        .iter()
        .filter(|(node, _)| spec.nodes.contains(node))
        .filter_map(|(node, id)| Some((format!("Jewel {node}"), find(*id)?)))
        .filter(|(_, raw)| ignore_jewel_limits || within_jewel_limit(raw, options, &mut limits));
    worn.chain(jewels).collect()
}

/// Counts a jewel towards its `Limited to` key. Returns `false` when the limit is already used.
fn within_jewel_limit(
    raw: &RawItem,
    options: &ParseOptions,
    limits: &mut HashMap<String, u32>,
) -> bool {
    let parsed = ParsedItem::from_raw_item(raw, options);
    let Some(limit) = parsed.limit else {
        return true;
    };
    let timeless = parsed
        .base_name
        .as_deref()
        .and_then(|base| options.bases.get(base))
        .is_some_and(|base| base.sub_type.as_deref() == Some("Timeless"));
    let key = if timeless {
        "Historic".to_owned()
    } else {
        parsed.title.clone().unwrap_or_else(|| parsed.name.clone())
    };
    let used = limits.entry(key).or_insert(0);
    if *used >= limit {
        return false;
    }
    *used += 1;
    true
}

/// Flasks in the active item set. The flag tells whether the flask is switched on.
pub(super) fn flasks(doc: &BuildDocument) -> Vec<(&RawItem, bool)> {
    active_slots(doc)
        .iter()
        .filter(|slot| slot.name.starts_with("Flask"))
        .filter_map(|slot| {
            let item = doc.items.iter().find(|item| item.id == slot.item_id)?;
            Some((item, slot.active))
        })
        .collect()
}

/// Flasks and tree jewel slots are handled elsewhere.
fn counts_slot(name: &str) -> bool {
    !(name.starts_with("Flask") || name.starts_with("Jewel "))
}

fn active_item_entries(item: &ParsedItem) -> Vec<(String, bool)> {
    let lists = [
        &item.enchants,
        &item.scourge_mods,
        &item.implicit_mods,
        &item.explicit_mods,
        &item.crucible_mods,
    ];
    let mut out = Vec::new();
    for line in lists.into_iter().flatten() {
        if line.tags.disabled || !item.mod_line_active(&line.tags) {
            continue;
        }
        let range = line.tags.range.unwrap_or(DEFAULT_ITEM_AFFIX_QUALITY);
        let scalar = line.tags.value_scalar.unwrap_or(1.0);
        let text = apply_range(
            &line.text,
            RangeInput::One(range),
            scalar,
            line.tags.corrupted_range,
        );
        out.push((text, line.tags.unscalable));
    }
    out
}

/// Resolves the active text lines of an item (with range/quality scaling applied).
pub(super) fn active_item_lines(item: &ParsedItem) -> Vec<String> {
    active_item_entries(item)
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

/// Jewels in allocated tree sockets, with the node id of the socket.
pub(super) fn socketed_jewels(
    doc: &BuildDocument,
    spec: &TreeSpec,
    options: &ParseOptions,
    ignore_jewel_limits: bool,
) -> Vec<(u32, ParsedItem)> {
    equipped(doc, spec, options, ignore_jewel_limits)
        .into_iter()
        .filter_map(|(slot, raw)| {
            let socket = slot.strip_prefix("Jewel ")?.parse().ok()?;
            Some((socket, ParsedItem::from_raw_item(raw, options)))
        })
        .collect()
}

/// Resolves the active modifier lines of an item into parsed modifiers.
pub(super) fn item_mods_for(item: &ParsedItem, source: &str) -> Vec<Mod> {
    let is_cluster = cluster::is_cluster_jewel(item);
    let entries: Vec<(String, bool)> = active_item_entries(item)
        .into_iter()
        .filter(|(text, _)| !(is_cluster && cluster::is_descriptor_line(text)))
        .collect();
    parse_tagged_lines(&entries, source, JoinMode::Item)
}

/// Names of modifiers that only change the defences of an armour piece.
const LOCAL_DEFENCE_NAMES: [&str; 8] = [
    "Defences",
    "Armour",
    "Evasion",
    "EnergyShield",
    "Ward",
    "ArmourAndEvasion",
    "ArmourAndEnergyShield",
    "EvasionAndEnergyShield",
];

fn is_local_defence(m: &Mod, is_shield: bool) -> bool {
    let plain = m.tags.is_empty() && m.keyword_flags.is_empty() && m.flags.is_empty();
    let kind = matches!(m.mod_type, ModType::Base | ModType::Inc);
    plain
        && kind
        && (LOCAL_DEFENCE_NAMES.contains(&m.name.as_str())
            || (m.name == "AlternateQualityArmour" && m.mod_type == ModType::Base)
            || (is_shield && m.name == "BlockChance"))
}

fn is_local_req(m: &Mod) -> bool {
    let plain = m.tags.is_empty() && m.keyword_flags.is_empty() && m.flags.is_empty();
    plain
        && matches!(
            m.name.as_str(),
            "StrRequirement" | "DexRequirement" | "IntRequirement" | "NoAttributeRequirements"
        )
}

/// Items that upstream strips of energy shield and the intelligence requirement (`Item.lua:2653`).
fn has_no_energy_shield(item: &ParsedItem) -> bool {
    matches!(
        item.name.as_str(),
        "Tabula Rasa, Simple Robe"
            | "Skin of the Loyal, Simple Robe"
            | "Skin of the Lords, Simple Robe"
            | "The Apostate, Cabalist Regalia"
    )
}

fn item_requirements(item: &ParsedItem, mods: &[Mod]) -> [f64; 3] {
    if mods
        .iter()
        .any(|m| m.name == "NoAttributeRequirements" && m.mod_type == ModType::Flag)
    {
        return [0.0; 3];
    }
    let no_int = has_no_energy_shield(item);
    let calc = |base: u32, name: &str| {
        let base_val = f64::from(base) + sum(mods, &[name], ModType::Base);
        let inc = sum(mods, &[name], ModType::Inc);
        (base_val * (1.0 + inc / 100.0)).floor().max(0.0)
    };
    [
        calc(item.str_req, "StrRequirement"),
        calc(item.dex_req, "DexRequirement"),
        calc(if no_int { 0 } else { item.int_req }, "IntRequirement"),
    ]
}

fn sum(mods: &[Mod], names: &[&str], mod_type: ModType) -> f64 {
    mods.iter()
        .filter(|m| m.mod_type == mod_type && names.contains(&m.name.as_str()))
        .filter_map(|m| m.value.as_number())
        .sum()
}

/// One defence type of an armour piece.
struct DefenceSpec<'a> {
    min: f64,
    max: f64,
    displayed: Option<u32>,
    percentile: Option<f64>,
    base_names: &'a [&'a str],
    inc_names: &'a [&'a str],
}

fn defence_value(spec: &DefenceSpec<'_>, mods: &[Mod], quality: f64) -> f64 {
    let flat = sum(mods, spec.base_names, ModType::Base);
    // Local `Defences` raises every defence of the piece (`calcLocal(modList, "Defences", "INC")`).
    let inc = sum(mods, spec.inc_names, ModType::Inc) + sum(mods, &["Defences"], ModType::Inc);
    let scale = (1.0 + inc / 100.0) * (1.0 + quality / 100.0);
    let variance = spec.max - spec.min;
    let percentile = spec.percentile.unwrap_or_else(|| match spec.displayed {
        Some(shown) if variance > 0.0 => {
            let value = (f64::from(shown) / scale - flat - spec.min) / variance;
            (value.clamp(0.0, 1.0) * 10_000.0).round() / 10_000.0
        }
        _ => 1.0,
    });
    round((flat + spec.min + variance * percentile) * scale)
}

const ES_NAMES: &[&str] = &[
    "EnergyShield",
    "ArmourAndEnergyShield",
    "EvasionAndEnergyShield",
];

fn armour_defences(
    item: &ParsedItem,
    stats: &ArmourStats,
    mods: &[Mod],
    is_shield: bool,
) -> ItemDefences {
    let quality = if sum(mods, &["AlternateQualityArmour"], ModType::Base) > 0.0 {
        0.0
    } else {
        f64::from(item.quality.unwrap_or(0))
    };
    let spec = |min,
                max,
                displayed,
                percentile,
                base: &'static [&'static str],
                inc: &'static [&'static str]| {
        defence_value(
            &DefenceSpec {
                min,
                max,
                displayed,
                percentile,
                base_names: base,
                inc_names: inc,
            },
            mods,
            quality,
        )
    };
    let block_base = stats.block_chance + sum(mods, &["BlockChance"], ModType::Base);
    let block_inc = sum(mods, &["BlockChance"], ModType::Inc);
    ItemDefences {
        armour: spec(
            stats.armour_min,
            stats.armour_max,
            item.armour_base,
            item.armour_base_percentile,
            &["Armour", "ArmourAndEvasion", "ArmourAndEnergyShield"],
            &["Armour", "ArmourAndEvasion", "ArmourAndEnergyShield"],
        ),
        evasion: spec(
            stats.evasion_min,
            stats.evasion_max,
            item.evasion_base,
            item.evasion_base_percentile,
            &["Evasion", "ArmourAndEvasion", "EvasionAndEnergyShield"],
            &["Evasion", "ArmourAndEvasion", "EvasionAndEnergyShield"],
        ),
        energy_shield: if has_no_energy_shield(item) {
            0.0
        } else {
            spec(
                stats.energy_shield_min,
                stats.energy_shield_max,
                item.energy_shield_base,
                item.energy_shield_base_percentile,
                ES_NAMES,
                ES_NAMES,
            )
        },
        ward: spec(
            stats.ward_min,
            stats.ward_max,
            item.ward_base,
            item.ward_base_percentile,
            &["Ward"],
            &["Ward"],
        ),
        block: if is_shield {
            (block_base * (1.0 + block_inc / 100.0)).floor()
        } else {
            0.0
        },
    }
}

/// Weapon accuracy and weapon-local attack scaling only apply to that hand (`MainHandAttack`,
/// `OffHandAttack`).
fn hand_conditions(slot: &str, mods: Vec<Mod>) -> Vec<Mod> {
    let condition = match slot {
        "Weapon 1" => "MainHandAttack",
        "Weapon 2" => "OffHandAttack",
        _ => return mods,
    };
    mods.into_iter()
        .map(|m| {
            let is_hand_accuracy = m.name == "Accuracy"
                && m.flags.is_empty()
                && m.keyword_flags.is_empty()
                && m.tags.is_empty();
            let is_hand_attack_percent = m.tags.iter().any(|t| matches!(t, ModTag::PercentStat(_)))
                && m.tags.iter().any(|t| {
                    matches!(
                        t,
                        ModTag::SkillType {
                            skill_type: 1,
                            neg: false
                        }
                    )
                });
            if is_hand_accuracy || is_hand_attack_percent {
                m.with_tag(ModTag::condition(condition))
            } else {
                m
            }
        })
        .collect()
}

fn fill_socketed_in(slot: &str, mods: Vec<Mod>) -> Vec<Mod> {
    mods.into_iter()
        .map(|mut m| {
            for tag in &mut m.tags {
                if let ModTag::SocketedIn(SocketedInTag { slot_name, .. }) = tag
                    && slot_name.is_none()
                {
                    *slot_name = Some(slot.to_owned());
                } else if let ModTag::Multiplier(mult) = tag
                    && mult.var == "QualityOn{SlotName}"
                {
                    mult.var = format!("QualityOn{slot}");
                }
            }
            // Local to the item: `getMatchingSocketQuality` reads it for the gems of this slot.
            if m.name == "SocketAlwaysMatches" {
                m.tags.push(ModTag::SlotName {
                    slot_name: slot.to_owned(),
                    neg: false,
                });
            }
            m
        })
        .collect()
}

/// Parses `<Parent> Abyssal Socket <N>` into `(parent, 1-based index)`.
pub(super) fn abyssal_parent(slot: &str) -> Option<(&str, u32)> {
    let (parent, num) = slot.split_once(" Abyssal Socket ")?;
    Some((parent, num.parse().ok()?))
}

fn merge_jewel_mods(mods: Vec<Mod>) -> Vec<Mod> {
    let mut merged: Vec<Mod> = Vec::new();
    for m in mods {
        if matches!(m.mod_type, ModType::Base | ModType::Inc | ModType::More)
            && let ModValue::Number(v) = m.value
            && let Some(existing) = merged.iter_mut().find(|d| same_mod_params(d, &m))
            && let ModValue::Number(prev) = &mut existing.value
        {
            *prev += v;
            continue;
        }
        merged.push(m);
    }
    merged
}

/// Scales tree-socketed corrupted magic jewel mods by `CorruptedMagicJewelEffect` (`The Adorned`).
pub(super) fn apply_jewel_scaling(
    db: &ModDB<'_>,
    entries: &mut [(SlotItem, ParsedItem, Vec<Mod>)],
    adorned_inc: f64,
) {
    if adorned_inc == 0.0 {
        return;
    }
    let scale = (1.0 + adorned_inc / 100.0).max(0.0);
    for (slot_item, parsed, mods) in entries {
        let is_tree_jewel = slot_item.slot.starts_with("Jewel ");
        if is_tree_jewel
            && !cluster::is_cluster_jewel(parsed)
            && parsed.rarity == ItemRarity::Magic
            && parsed.corrupted
        {
            let merged = merge_jewel_mods(std::mem::take(mods));
            let mut scaled = ModList::with_parent(db);
            scaled.scale_add_list(&merged, scale);
            *mods = scaled.mods().to_vec();
        }
    }
}

/// Processes one item. Returns the slot data, parsed item, and the modifiers that apply globally.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "abyssal socket counts are small non-negative integers"
)]
pub(super) fn process(
    slot: &str,
    raw: &RawItem,
    data: &GameDataBundle,
    options: &ParseOptions,
) -> (SlotItem, ParsedItem, Vec<Mod>) {
    let parsed = ParsedItem::from_raw_item(raw, options);
    let base_def: Option<&BaseItemDef> = parsed
        .base_name
        .as_deref()
        .and_then(|name| data.base_by_name(name));
    let source = format!("Item:{}:{}", raw.id, parsed.name);
    let mods = fill_socketed_in(slot, item_mods_for(&parsed, &source));
    let (local_req, mods): (Vec<_>, Vec<_>) = mods.into_iter().partition(is_local_req);
    let req = item_requirements(&parsed, &local_req);
    let abyssal_sockets = sum(&mods, &["AbyssalSocketCount"], ModType::Base).max(0.0) as u32;
    let item_type = base_def.map_or_else(String::new, |def| def.item_type.clone());
    let is_shield = item_type == "Shield";
    let mut slot_item = SlotItem {
        slot: slot.to_owned(),
        item_type: item_type.clone(),
        defences: None,
        weapon: None,
        abyssal_sockets,
        req,
    };
    let mut global = if let Some(stats) = base_def.and_then(|d| d.armour.as_ref()) {
        let (local, mut global): (Vec<_>, Vec<_>) = mods
            .into_iter()
            .partition(|m| is_local_defence(m, is_shield));
        slot_item.defences = Some(armour_defences(&parsed, stats, &local, is_shield));
        if stats.movement_penalty > 0.0 {
            global.push(
                Mod::number("MovementSpeed", ModType::Inc, -stats.movement_penalty)
                    .with_source(&source)
                    .with_tag(ModTag::not_condition("IgnoreMovementPenalties")),
            );
        }
        global
    } else if let Some(stats) = base_def.and_then(|d| d.weapon.as_ref()) {
        let (local, global): (Vec<_>, Vec<_>) = mods.into_iter().partition(weapon::is_local);
        let quality = f64::from(parsed.quality.unwrap_or(0));
        slot_item.weapon = Some(weapon::build(&item_type, stats, quality, &local));
        hand_conditions(slot, global)
    } else {
        mods
    };
    global.push(
        Mod::number(
            &format!("Multiplier:QualityOn{slot}"),
            ModType::Base,
            f64::from(parsed.quality.unwrap_or(0)),
        )
        .with_source(&source),
    );
    (slot_item, parsed, global)
}

/// Filters equipped items: drops abyssal socket items whose parent lacks enough abyssal sockets.
pub(super) fn filter_abyssal(
    entries: Vec<(SlotItem, ParsedItem, Vec<Mod>)>,
) -> Vec<(SlotItem, ParsedItem, Vec<Mod>)> {
    let counts: HashMap<String, u32> = entries
        .iter()
        .filter(|(s, _, _)| abyssal_parent(&s.slot).is_none())
        .map(|(s, _, _)| (s.slot.clone(), s.abyssal_sockets))
        .collect();
    entries
        .into_iter()
        .filter(|(s, _, _)| match abyssal_parent(&s.slot) {
            Some((parent, idx)) => counts.get(parent).copied().unwrap_or(0) >= idx,
            None => true,
        })
        .collect()
}
