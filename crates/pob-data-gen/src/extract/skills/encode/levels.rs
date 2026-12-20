//! Level tables can have sparse keys. Fields that use ipairs stop at the first hole.

use std::collections::BTreeMap;

use serde_json::{Value as Json, json};

use super::super::syntax::{Key, Table, Value};
use super::{number, optional_table};

pub(super) fn rows(
    value: &Value,
) -> Result<impl Iterator<Item = Result<(i64, &Table), String>>, String> {
    Ok(optional_table(value)?
        .into_iter()
        .flat_map(Table::entries)
        .filter_map(|(key, value)| match key {
            Key::Index(level) => Some(value.table().map(|row| (*level, row))),
            Key::Name(_) => None,
        }))
}

pub(super) fn skill_level(level: i64, row: &Table) -> Result<Json, String> {
    let mut reservation = BTreeMap::new();
    for name in [
        "manaReservationFlat",
        "manaReservationPercent",
        "lifeReservationPercent",
        "spiritReservationFlat",
        "reservationMultiplier",
    ] {
        if let Some(value) = number(row.get(name))? {
            reservation.insert(name, value);
        }
    }
    let mut cost = BTreeMap::new();
    for (key, value) in optional_table(row.get("cost"))?
        .into_iter()
        .flat_map(Table::entries)
    {
        if let Key::Name(name) = key {
            cost.insert(name, value.number()?);
        }
    }
    let mut result = json!({
        "level": level,
        "level_requirement": number(row.get("levelRequirement"))?.unwrap_or(0.0),
        "crit_chance": number(row.get("critChance"))?,
        "damage_effectiveness": number(row.get("damageEffectiveness"))?,
        "base_multiplier": number(row.get("baseMultiplier"))?,
        "attack_speed_multiplier": number(row.get("attackSpeedMultiplier"))?,
        "additional_attack_time": number(row.get("additionalAttackTime"))?,
        "pvp_damage_multiplier": number(row.get("PvPDamageMultiplier"))?,
        "cooldown": number(row.get("cooldown"))?,
        "stored_uses": number(row.get("storedUses"))?,
        "vaal_stored_uses": number(row.get("vaalStoredUses"))?,
        "soul_prevention_duration": number(row.get("soulPreventionDuration"))?,
        "mana_multiplier": number(row.get("manaMultiplier"))?,
        "stat_interpolation": number_list(row.get("statInterpolation"))?,
        "cost": cost,
        "reservation": reservation,
    });
    if let Some(attack_time) = number(row.get("attackTime"))? {
        result["attack_time"] = json!(attack_time);
    }
    Ok(result)
}

pub(super) fn stat_level(level: i64, row: &Table, stat_count: i64) -> Result<Json, String> {
    let values = (1..=stat_count)
        .map(|index| number(row.at(index)).map(|value| value.unwrap_or(1.0)))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!({
        "level": level,
        "actor_level": number(row.get("actorLevel"))?,
        "crit_chance": number(row.get("critChance"))?,
        "base_multiplier": number(row.get("baseMultiplier"))?,
        "stat_interpolation": number_list(row.get("statInterpolation"))?,
        "values": values,
    }))
}

pub(super) fn number_list(value: &Value) -> Result<Vec<f64>, String> {
    optional_table(value)?
        .into_iter()
        .flat_map(Table::ipairs)
        .map(Value::number)
        .collect()
}
