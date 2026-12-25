//! Equipped flask and charm stat extraction (`CalcSetup.lua:1426-1443`, `Item.lua:2607-2655`),
//! and the Wildwood Empowerments of the charms.

use pob_core::mod_db::{Mod, ModFlags, ModType};
use pob_data_gen::game_data::BaseItemDef;

use super::super::setup::Env;
use crate::item::{Item, LineFlag, Rarity};
use crate::mod_parser::ModParser;

pub(super) mod charm_empowerments;

/// Primary recovery kind of an active flask or charm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::calc) enum ConsumableKind {
    Life,
    Mana,
    Utility,
}

/// Rarity bucket of an active flask or charm for buff effect scaling and deduplication.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::calc) enum ConsumableRarity {
    Magic,
    UniqueOrRelic,
    Other,
}

/// An active flask or charm ready to be merged during `apply_buff_effects`.
#[derive(Debug, Clone)]
pub(in crate::calc) struct ActiveConsumable {
    pub item_id: u32,
    pub slot: String,
    pub base_name: String,
    pub title: String,
    pub kind: ConsumableKind,
    pub rarity: ConsumableRarity,
    pub quality: f64,
    pub duration: f64,
    pub base_recovery: f64,
    pub local_effect_inc: f64,
    pub recovery_inc: f64,
    pub recovery_more: f64,
    pub rate_inc: f64,
    pub instant_perc: f64,
    pub duration_inc: f64,
    pub duration_more: f64,
    pub life_effect_not_removed: bool,
    pub mana_effect_not_removed: bool,
    pub buff_mods: Vec<Mod>,
    pub item_mods: Vec<Mod>,
}

/// Extracts `LifeFlaskRecovery` and `<SubType><Slot>MaxCharges` multipliers from a flask item.
pub(super) fn record_flask(env: &mut Env, slot: &str, item: &Item, base: &BaseItemDef) {
    let Some(flask) = base.flask.as_ref() else {
        return;
    };
    let mut recovery_inc = 0.0;
    let mut recovery_more = 1.0;
    let mut charges_base = 0.0;
    let mut charges_inc = 0.0;
    for line in item
        .active_lines()
        .into_iter()
        .filter(|l| !l.has(LineFlag::Disabled))
    {
        let parsed = env.parser.parse_mod(&line.text());
        // A line with unread text gives no modifiers (`Item.lua:3015`).
        if !parsed.is_complete() {
            continue;
        }
        for m in parsed.mods {
            let Some(val) = m.value.as_number() else {
                continue;
            };
            match (m.name.as_str(), m.mod_type) {
                ("FlaskRecovery", ModType::Inc) => recovery_inc += val,
                ("FlaskRecovery", ModType::More) => recovery_more *= 1.0 + val / 100.0,
                ("FlaskCharges", ModType::Base) => charges_base += val,
                ("FlaskCharges", ModType::Inc) => charges_inc += val,
                _ => {}
            }
        }
    }
    let quality = 1.0 + item.quality.unwrap_or(0.0) / 100.0;
    let life_total = flask.life * quality * (1.0 + recovery_inc / 100.0) * recovery_more;
    let charges_max = (flask.charges_max + charges_base) * (1.0 + charges_inc / 100.0);
    if base.sub_type.as_deref() == Some("Life")
        && life_total > env.gear.life_flask_recovery.unwrap_or(0.0)
    {
        env.gear.life_flask_recovery = Some(life_total);
        env.db.state.set_multiplier("LifeFlaskRecovery", life_total);
    }
    let key = format!(
        "{}{}MaxCharges",
        base.sub_type.as_deref().unwrap_or(""),
        slot.replace(' ', "")
    );
    env.db.state.set_multiplier(&key, charges_max);
    env.db.state.set_stat(&key, charges_max);
    env.gear.flask_max_charges.push((key, charges_max));
}

fn is_local_consumable_mod(m: &Mod) -> bool {
    if m.flags != ModFlags::NONE || !m.keyword_flags.is_empty() || !m.tags.is_empty() {
        return false;
    }
    matches!(
        m.name.as_str(),
        "Duration"
            | "FlaskInstantRecovery"
            | "FlaskRecovery"
            | "FlaskRecoveryRate"
            | "FlaskAdditionalLifeRecovery"
            | "LifeFlaskEffectNotRemoved"
            | "ManaFlaskEffectNotRemoved"
            | "FlaskCharges"
            | "FlaskChargesUsed"
            | "FlaskChargesGenerated"
            | "FlaskChargesGained"
            | "FlaskChargeRecovery"
            | "FlaskEffect"
            | "CharmEffect"
            | "LocalEffect"
    )
}

fn apply_local_consumable_mod(entry: &mut ActiveConsumable, m: &Mod, is_charm: bool) {
    match (m.name.as_str(), m.mod_type, m.value.as_number()) {
        ("FlaskEffect" | "LocalEffect", ModType::Inc, Some(v)) if !is_charm => {
            entry.local_effect_inc += v;
        }
        ("CharmEffect" | "LocalEffect", ModType::Inc, Some(v)) if is_charm => {
            entry.local_effect_inc += v;
        }
        ("FlaskRecovery", ModType::Inc, Some(v)) => entry.recovery_inc += v,
        ("FlaskRecovery", ModType::More, Some(v)) => entry.recovery_more *= 1.0 + v / 100.0,
        ("FlaskRecoveryRate", ModType::Inc, Some(v)) => entry.rate_inc += v,
        ("FlaskInstantRecovery", ModType::Base, Some(v)) => entry.instant_perc += v,
        ("Duration", ModType::Inc, Some(v)) => entry.duration_inc += v,
        ("Duration", ModType::More, Some(v)) => entry.duration_more *= 1.0 + v / 100.0,
        ("LifeFlaskEffectNotRemoved", ModType::Flag, _) => {
            entry.life_effect_not_removed = true;
        }
        ("ManaFlaskEffectNotRemoved", ModType::Flag, _) => {
            entry.mana_effect_not_removed = true;
        }
        _ => {}
    }
}

fn consumable_rarity(rarity: Rarity) -> ConsumableRarity {
    match rarity {
        Rarity::Magic => ConsumableRarity::Magic,
        Rarity::Unique | Rarity::Relic => ConsumableRarity::UniqueOrRelic,
        _ => ConsumableRarity::Other,
    }
}

fn parse_buff_lines(lines: &[String], source: &str, parser: &ModParser) -> Vec<Mod> {
    lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .flat_map(|line| {
            let parsed = parser.parse_mod_with_source(line, source);
            if parsed.is_complete() {
                parsed.mods
            } else {
                Vec::new()
            }
        })
        .collect()
}

fn collect_consumable_item_mods(
    item: &Item,
    source: &str,
    is_charm: bool,
    entry: &mut ActiveConsumable,
    parser: &ModParser,
) {
    for line in item
        .active_lines()
        .into_iter()
        .filter(|l| !l.has(LineFlag::Disabled))
    {
        let parsed = parser.parse_mod_with_source(&line.text(), source);
        if !parsed.is_complete() {
            continue;
        }
        for m in parsed.mods {
            if is_local_consumable_mod(&m) {
                apply_local_consumable_mod(entry, &m, is_charm);
            } else {
                entry.item_mods.push(m);
            }
        }
    }
}

/// Numeric index at the end of a flask or charm slot name, for example `2` for `"Charm 2"`.
pub(in crate::calc) fn slot_order(slot: &str) -> u32 {
    slot.split_whitespace()
        .last()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0)
}

/// Extracts an active flask or charm (`CalcSetup.lua:1426-1443`, `Item.lua:2607-2655`).
pub(super) fn record_active_consumable(
    env: &mut Env,
    slot: &str,
    item_id: u32,
    item: &Item,
    base: &BaseItemDef,
    is_charm: bool,
) {
    let target = if is_charm {
        &mut env.gear.active_charms
    } else {
        &mut env.gear.active_flasks
    };
    if let Some(existing) = target.iter_mut().find(|entry| entry.item_id == item_id) {
        if slot_order(slot) < slot_order(&existing.slot) {
            slot.clone_into(&mut existing.slot);
        }
        return;
    }
    let stats = if is_charm {
        base.charm.as_ref()
    } else {
        base.flask.as_ref()
    };
    let Some(stats) = stats else {
        return;
    };
    let source = format!("Item:{}", item.name);
    let kind = if stats.life > 0.0 {
        ConsumableKind::Life
    } else if stats.mana > 0.0 {
        ConsumableKind::Mana
    } else {
        ConsumableKind::Utility
    };
    let mut entry = ActiveConsumable {
        item_id,
        slot: slot.to_owned(),
        base_name: base.name.clone(),
        title: item.name.clone(),
        kind,
        rarity: consumable_rarity(item.rarity),
        quality: item.quality.unwrap_or(0.0),
        duration: stats.duration,
        base_recovery: if stats.life > 0.0 {
            stats.life
        } else {
            stats.mana
        },
        local_effect_inc: 0.0,
        recovery_inc: 0.0,
        recovery_more: 1.0,
        rate_inc: 0.0,
        instant_perc: 0.0,
        duration_inc: 0.0,
        duration_more: 1.0,
        life_effect_not_removed: false,
        mana_effect_not_removed: false,
        buff_mods: parse_buff_lines(&stats.buff, &source, &env.parser),
        item_mods: Vec::new(),
    };
    collect_consumable_item_mods(item, &source, is_charm, &mut entry, &env.parser);
    if is_charm {
        env.gear.active_charms.push(entry);
    } else {
        env.gear.active_flasks.push(entry);
    }
}
