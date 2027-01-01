//! The base items. The list has a group for each item type and its defences, and the best base of a
//! group comes first.

use std::collections::HashMap;

use pob_build::{BaseItemOption, GameData};
use pob_data_gen::game_data::{ArmorStats, BaseItemDef, WeaponStats};
use pob_format::localize_number;

use super::super::details::enchantments;
use super::super::mechanics::{charms, viscera};
use super::super::{DatabaseEntry, EntryArt, EntryFilter};
use crate::{BuildSession, SessionError};

/// The defences of armour, in the order of their groups.
const DEFENCES: [&str; 8] = [
    "Armour",
    "Evasion",
    "Energy Shield",
    "Armour/Evasion",
    "Armour/Energy Shield",
    "Evasion/Energy Shield",
    "Armour/Evasion/Energy Shield",
    "Ward",
];

/// The key of a base. The kinds of a Two-Stone Ring share an ID, and some bases share a name.
pub(in crate::database) fn base_key(base_id: Option<&str>, name: &str) -> String {
    format!("{}, {name}", base_id.unwrap_or_default())
}

/// The definitions of the bases of `game_data`, by key.
pub(in crate::database) fn base_defs(game_data: &GameData) -> HashMap<String, &BaseItemDef> {
    let bases = game_data.data.bases.iter();
    bases
        .map(|def| (base_key(def.base_id.as_deref(), &def.name), def))
        .collect()
}

/// The name of the bases of `item_type` with `sub_type`, for example `Helmet (Armour/Evasion)`.
pub(in crate::database) fn group_name(item_type: &str, sub_type: Option<&str>) -> String {
    sub_type.map_or_else(
        || item_type.to_owned(),
        |sub_type| format!("{item_type} ({sub_type})"),
    )
}

pub(super) fn bases(
    session: &BuildSession,
    game_data: &GameData,
) -> Result<Vec<DatabaseEntry>, SessionError> {
    let mut viscera = viscera::items_by_base(session, game_data.game)?;
    let bases = best_first(game_data, session.list_base_items(game_data.game)?);
    Ok(bases
        .into_iter()
        .filter_map(|(base, def)| {
            if base.item_type == viscera::ITEM_TYPE {
                let items = viscera.remove(&base.name)?;
                return Some(viscera::entry(base, items));
            }
            Some(entry(game_data, base, def))
        })
        .collect())
}

/// `bases` by group, the best base of each group first, with their definitions.
pub(in crate::database) fn best_first(
    game_data: &GameData,
    bases: Vec<BaseItemOption>,
) -> Vec<(BaseItemOption, Option<&BaseItemDef>)> {
    let defs = base_defs(game_data);
    let mut bases: Vec<_> = bases
        .into_iter()
        .map(|base| {
            let key = base_key(base.base_id.as_deref(), &base.name);
            let def = defs.get(&key).copied();
            (base, def)
        })
        .collect();
    bases.sort_by(|(a, a_def), (b, b_def)| {
        group_order(a, *a_def)
            .cmp(&group_order(b, *b_def))
            .then_with(|| strength(*b_def).total_cmp(&strength(*a_def)))
            .then_with(|| b.req_level.cmp(&a.req_level))
            .then_with(|| a.label.cmp(&b.label))
    });
    bases
}

/// The place of the group of `base` in the list.
fn group_order<'a>(
    base: &'a BaseItemOption,
    def: Option<&BaseItemDef>,
) -> (&'a str, usize, Option<&'a str>) {
    let sub_type = base.sub_type.as_deref();
    let place = match sub_type {
        Some(sub_type) => DEFENCES
            .iter()
            .position(|defences| *defences == sub_type)
            .unwrap_or(DEFENCES.len()),
        // These are prizes without a defence, such as the Golden Wreath.
        None if def.is_some_and(|def| def.armor.is_some()) => DEFENCES.len(),
        None => 0,
    };
    (&base.item_type, place, sub_type)
}

/// What compares the bases of a group: the defences of armour, and the damage of a weapon. 0 for
/// other items, whose level compares them.
fn strength(def: Option<&BaseItemDef>) -> f64 {
    let Some(def) = def else {
        return 0.0;
    };
    match (&def.armor, &def.weapon) {
        (Some(armor), _) => {
            let defences = armor.armor_max + armor.evasion_max + armor.energy_shield_max;
            // Ward works in another way than the other defences, so it counts only without them.
            if defences > 0.0 {
                defences
            } else {
                armor.ward_max
            }
        }
        (None, Some(weapon)) => damage_per_second(weapon),
        (None, None) => 0.0,
    }
}

/// The average damage of all types for each second.
fn damage_per_second(weapon: &WeaponStats) -> f64 {
    let damage = weapon.phys_min
        + weapon.phys_max
        + weapon.fire_min
        + weapon.fire_max
        + weapon.cold_min
        + weapon.cold_max
        + weapon.lightning_min
        + weapon.lightning_max
        + weapon.chaos_min
        + weapon.chaos_max;
    damage / 2.0 * weapon.attack_rate_base
}

/// The level of `base` and the numbers that compare it with the other bases of its group.
fn detail(base: &BaseItemOption, def: Option<&BaseItemDef>) -> String {
    let number = |value: f64| localize_number(&format!("{value:.0}"));
    let mut parts = vec![format!("Level {}", base.req_level.max(1))];
    if let Some(armor) = def.and_then(|def| def.armor.as_ref()) {
        let defences = defences(armor).into_iter();
        let defences = defences.filter(|(_, value)| *value > 0.0);
        parts.extend(defences.map(|(name, value)| format!("{name} {}", number(value))));
    }
    if let Some(weapon) = def.and_then(|def| def.weapon.as_ref()) {
        let damage = damage_per_second(weapon);
        if damage > 0.0 {
            parts.push(format!("DPS {}", number(damage)));
        }
    }
    parts.join(", ")
}

const fn defences(armor: &ArmorStats) -> [(&'static str, f64); 4] {
    [
        ("Armour", armor.armor_max),
        ("Evasion", armor.evasion_max),
        ("ES", armor.energy_shield_max),
        ("Ward", armor.ward_max),
    ]
}

fn entry(game_data: &GameData, base: BaseItemOption, def: Option<&BaseItemDef>) -> DatabaseEntry {
    let group = group_name(&base.item_type, base.sub_type.as_deref());
    DatabaseEntry {
        key: base_key(base.base_id.as_deref(), &base.name),
        detail: detail(&base, def),
        lines: std::iter::once(base.search_text)
            .chain(base.sub_type)
            .chain(charms::empowerment(game_data, &base.name))
            .chain(enchantments::search_lines(game_data, &base.name))
            .collect(),
        name: base.label,
        group: Some(group),
        level: Some(base.req_level),
        filters: vec![EntryFilter::Kind(base.item_type)],
        legacy_lines: Vec::new(),
        art: base.base_id.map_or(EntryArt::None, EntryArt::Base),
    }
}
