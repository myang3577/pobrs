//! The scaling of the modifiers of equipped items that other items and passives strengthen.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

use super::{SlotItem, sum};
use crate::calc::buffs::same_mod_params;
use crate::calc::cluster;
use crate::calc::modlib;
use crate::item::{ItemRarity, ParsedItem};
use crate::mod_parser::ModParser;

/// Scales the modifiers of the equipped items that other items and passives strengthen.
/// `adorned_inc` is the effect of `The Adorned` on corrupted magic jewels.
pub(in crate::calc) fn scale_bonuses(
    db: &ModDB<'_>,
    entries: &mut [(SlotItem, ParsedItem, Vec<Mod>)],
    adorned_inc: f64,
    parser: &ModParser,
) {
    apply_jewel_scaling(db, entries, adorned_inc, parser);
    apply_bonus_effects(db, entries);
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
fn apply_jewel_scaling(
    db: &ModDB<'_>,
    entries: &mut [(SlotItem, ParsedItem, Vec<Mod>)],
    adorned_inc: f64,
    parser: &ModParser,
) {
    if adorned_inc == 0.0 {
        return;
    }
    let scale = (1.0 + adorned_inc / 100.0).max(0.0);
    for (slot_item, parsed, mods) in entries {
        let is_tree_jewel = slot_item.slot.starts_with("Jewel ");
        if is_tree_jewel
            && !cluster::is_cluster_jewel(parsed, parser)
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
fn apply_bonus_effects(db: &ModDB<'_>, entries: &mut [(SlotItem, ParsedItem, Vec<Mod>)]) {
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
