//! The costs and reservations of a skill level as gem tooltips show them (`Data/Costs.lua`).

use pob_core::breakdown::lua_format;
use pob_data_gen::game_data::{CostDef, SkillLevelDef};
use pob_data_gen::stat_descriptions::round_places;

/// The `PoE` 1 reservations (`reservationMap` of `GemTooltip.lua`) and their cost resources.
const POE1_RESERVATIONS: &[(&str, &str)] = &[
    ("manaReservationFlat", "Mana"),
    ("manaReservationPercent", "ManaPercent"),
    ("lifeReservationFlat", "Life"),
    ("lifeReservationPercent", "LifePercent"),
];

/// The costs of a skill use in the order of `costs`, for example `6 Mana, 10 Life`. `None`
/// without a cost.
pub(super) fn cost_text(costs: &[CostDef], row: &SkillLevelDef) -> Option<String> {
    let parts: Vec<String> = costs
        .iter()
        .filter_map(|cost| {
            let amount = row.cost.get(&cost.resource)?;
            let amount = lua_format::g(round_places(amount / cost.divisor, 2));
            Some(cost.text.replace("{0}", &amount))
        })
        .collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// The `PoE` 1 reservations of a skill level, for example `50% Mana`. `None` without one.
pub(super) fn poe1_reservation_text(costs: &[CostDef], row: &SkillLevelDef) -> Option<String> {
    let parts: Vec<String> = POE1_RESERVATIONS
        .iter()
        .filter_map(|(key, resource)| {
            let amount = row.reservation.get(*key)?;
            let cost = costs.iter().find(|cost| cost.resource == *resource)?;
            Some(cost.text.replace("{0}", &lua_format::d(*amount)))
        })
        .collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// The `PoE` 2 Spirit reservations of a skill level, for example `30 Spirit`. `None` without one.
pub(super) fn poe2_reservation_text(row: &SkillLevelDef) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(spirit) = row.reservation.get("spiritReservationFlat") {
        parts.push(format!("{} Spirit", lua_format::d(*spirit)));
    }
    if let Some(spirit) = row.reservation.get("spiritReservationPercent") {
        parts.push(format!("{}% Spirit", lua_format::f(*spirit, 1)));
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}
