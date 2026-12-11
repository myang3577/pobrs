//! Equipped items: local defences and weapon data, plus global modifiers.

mod card;
mod disabled;
mod equipped;
mod sockets;
pub(super) mod tables;
pub(super) mod weapon;
mod weapon_slots;
pub use weapon_slots::equipment_off_hand_compatible;

use std::collections::HashMap;
use std::sync::Arc;

use pob_core::build_xml::RawItem;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType, ModValue};
use pob_data_gen::game_data::{ArmourStats, BaseItemDef, GameDataBundle};

pub use self::card::item_card;
pub(super) use self::disabled::disabled_slots;
pub(super) use self::equipped::{
    active_slots, equipped_parsed, find_item, flask_type, flasks, socketed_jewels, wielded,
};
pub(super) use self::sockets::{holds_gem, letter as socket_letter};
use self::weapon::WeaponData;
use super::buffs::same_mod_params;
use super::cluster;
use super::modlib::{self, round};
use super::setup::slot_mods;
use crate::item::{ItemBases, ItemRarity, ParsedItem, SocketColor};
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
    pub(super) name: String,
    pub(super) item_type: String,
    pub(super) defences: Option<ItemDefences>,
    pub(super) weapon: Option<WeaponData>,
    /// The weapon as the off hand weapon, if its attacks use it in both hands.
    pub(super) off_weapon: Option<WeaponData>,
    pub(super) abyssal_sockets: u32,
    /// Colors of the sockets.
    pub(super) sockets: Vec<SocketColor>,
    pub(super) req: [f64; 3],
}

/// Returns the base item table used by the item parser.
pub(super) fn item_bases(data: &GameDataBundle) -> Arc<ItemBases> {
    Arc::clone(&tables::tables(data).item_bases)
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
        out.push((item.mod_line_value(line), line.tags.unscalable));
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

/// Tree-socketed jewels of processed items, with the node id of the socket, in item order.
pub(super) fn jewels_from_entries(
    entries: &[(SlotItem, ParsedItem, Vec<Mod>)],
) -> Vec<(u32, &ParsedItem)> {
    entries
        .iter()
        .filter_map(|(slot_item, parsed, _)| {
            let socket = slot_item.slot.strip_prefix("Jewel ")?.parse().ok()?;
            Some((socket, parsed))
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
    let mut mods = parse_tagged_lines(&entries, source, JoinMode::Item);
    // Each Grand Spectrum counts itself for the player and the minions (`Item.lua:2501-2504`).
    if item.name.contains("Grand Spectrum") {
        let spectrum =
            Mod::number("Multiplier:GrandSpectrum", ModType::Base, 1.0).with_source(&item.name);
        mods.push(modlib::minion_modifier(spectrum.clone(), &item.name));
        mods.push(spectrum);
    }
    mods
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
    if m.name == "ArmourData" {
        return true;
    }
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
    let scaled = |value: f64| value * (1.0 + inc / 100.0) * (1.0 + quality / 100.0);
    let variance = spec.max - spec.min;
    let percentile = spec.percentile.unwrap_or_else(|| match spec.displayed {
        Some(shown) if variance > 0.0 => {
            let value = (f64::from(shown) / scaled(1.0) - flat - spec.min) / variance;
            (value.clamp(0.0, 1.0) * 10_000.0).round() / 10_000.0
        }
        _ => 1.0,
    });
    round(scaled(flat + spec.min + variance * percentile))
}

const ES_NAMES: &[&str] = &[
    "EnergyShield",
    "ArmourAndEnergyShield",
    "EvasionAndEnergyShield",
];

/// Sets the defences that lines such as `No Chance to Block` fix (`ArmourData`).
fn set_defences(defences: &mut ItemDefences, mods: &[Mod]) {
    for m in mods.iter().filter(|m| m.name == "ArmourData") {
        let ModValue::ListEntry(entry) = &m.value else {
            continue;
        };
        let Some(value) = entry.get("value").and_then(ModValue::as_number) else {
            continue;
        };
        match entry.get("key") {
            Some(ModValue::Text(key)) if key == "BlockChance" => defences.block = value,
            Some(ModValue::Text(key)) if key == "EnergyShield" => defences.energy_shield = value,
            _ => {}
        }
    }
}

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
    let removed = |key: &str| weapon::data_entries(mods, "ArmourData").any(|(name, _)| name == key);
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
        energy_shield: if has_no_energy_shield(item) || removed("EnergyShield") {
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
        block: if is_shield && !removed("BlockChance") {
            (block_base * (1.0 + block_inc / 100.0)).floor()
        } else {
            0.0
        },
    }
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
            *mods = merge_jewel_mods(std::mem::take(mods));
            for m in mods {
                modlib::scale_mod_with(m, scale, &db.state);
            }
        }
    }
}

/// Scales the modifiers of the gloves, the boots, and the quiver by the effect of their bonuses
/// (`CalcSetup.lua:1261-1300`). `db` has the modifiers of the passives and the options.
pub(super) fn apply_bonus_effects(
    db: &ModDB<'_>,
    entries: &mut [(SlotItem, ParsedItem, Vec<Mod>)],
) {
    let cfg = EvalConfig::default();
    for (slot_item, _, mods) in &mut *entries {
        let kind = slot_item.item_type.as_str();
        if !matches!(kind, "Gloves" | "Boots") {
            continue;
        }
        let scale = modlib::modifier(db, &cfg, &[&format!("EffectOfBonusesFrom{kind}")]) - 1.0;
        if scale == 0.0 {
            continue;
        }
        *mods = merge_jewel_mods(std::mem::take(mods));
        let mut added: Vec<Mod> = mods
            .iter()
            .filter(|m| matches!(m.mod_type, ModType::Base | ModType::Inc))
            .cloned()
            .collect();
        for m in &mut added {
            modlib::scale_mod_with(m, scale, &db.state);
        }
        mods.extend(added);
    }
    let quiver = "EffectOfBonusesFromQuiver";
    let from_passives = db.sum(ModType::Inc, &[quiver], &cfg);
    let from_weapon = entries
        .iter()
        .filter(|(slot_item, _, _)| slot_item.slot == "Weapon 1")
        .map(|(_, _, mods)| sum(mods, &[quiver], ModType::Inc))
        .sum::<f64>();
    let effect = from_passives + from_weapon;
    if effect == 0.0 {
        return;
    }
    for (slot_item, _, mods) in entries {
        if slot_item.item_type == "Quiver" {
            *mods = merge_jewel_mods(std::mem::take(mods));
            for m in mods {
                modlib::scale_mod_with(m, 1.0 + effect / 100.0, &db.state);
            }
        }
    }
}

/// Source of the modifiers of an item (`modSource`).
pub(super) fn item_source(raw_id: u32, parsed: &ParsedItem) -> String {
    format!("Item:{raw_id}:{}", parsed.name)
}

/// Parses and processes one item. See [`process_parsed`].
pub(super) fn process(
    slot: &str,
    raw: &RawItem,
    data: &GameDataBundle,
    options: &ItemBases,
) -> (SlotItem, ParsedItem, Vec<Mod>) {
    process_parsed(slot, raw.id, ParsedItem::from_raw_item(raw, options), data)
}

/// Processes one parsed item. Returns the slot data, parsed item, and the modifiers that apply
/// globally.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "abyssal socket counts are small non-negative integers"
)]
pub(super) fn process_parsed(
    slot: &str,
    raw_id: u32,
    parsed: ParsedItem,
    data: &GameDataBundle,
) -> (SlotItem, ParsedItem, Vec<Mod>) {
    let base_def: Option<&BaseItemDef> = parsed
        .base_name
        .as_deref()
        .and_then(|name| data.base_by_name(name));
    let source = item_source(raw_id, &parsed);
    let mods_in = |slot: &str| {
        slot_mods::keep_slot_number(
            slot,
            base_def.is_some_and(|def| def.weapon.is_some()),
            slot_mods::fill_slot(slot, item_mods_for(&parsed, &source)),
        )
    };
    let mods = mods_in(slot);
    let (local_req, mods): (Vec<_>, Vec<_>) = mods.into_iter().partition(is_local_req);
    let req = item_requirements(&parsed, &local_req);
    let abyssal_sockets = sum(&mods, &["AbyssalSocketCount"], ModType::Base).max(0.0) as u32;
    let item_type = base_def.map_or_else(String::new, |def| def.item_type.clone());
    let is_shield = item_type == "Shield";
    let mut slot_item = SlotItem {
        slot: slot.to_owned(),
        name: parsed.name.clone(),
        item_type: item_type.clone(),
        defences: None,
        weapon: None,
        off_weapon: None,
        abyssal_sockets,
        sockets: sockets::item_sockets(&parsed, &mods, base_def),
        req,
    };
    let mut global = if let Some(stats) = base_def.and_then(|d| d.armour.as_ref()) {
        let (local, mut global): (Vec<_>, Vec<_>) = mods
            .into_iter()
            .partition(|m| is_local_defence(m, is_shield));
        let mut defences = armour_defences(&parsed, stats, &local, is_shield);
        set_defences(&mut defences, &global);
        slot_item.defences = Some(defences);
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
        if slot == "Weapon 1" && weapon::counts_as_dual_wielding(&local) {
            let mut off = mods_in("Weapon 2");
            off.retain(weapon::is_local);
            slot_item.off_weapon = Some(weapon::build(&item_type, stats, quality, &off));
        }
        slot_mods::hand_conditions(slot, global)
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
