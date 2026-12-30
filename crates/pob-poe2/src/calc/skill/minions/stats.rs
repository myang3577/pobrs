//! Base stats of a minion before modifiers from the skill, the player, or items.

use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::MinionDef;

/// The minion level that the skill gives before any overrides.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "The minion level is clamped to 1..=100."
)]
pub fn summoned_minion_level(skill_level: u32, constants: &Poe2Constants) -> u32 {
    constants
        .monster_tables
        .minion_level
        .at_level(skill_level)
        .clamp(1.0, 100.0) as u32
}

/// Life before modifiers and conversion to Energy Shield.
#[must_use]
pub fn minion_base_life(def: &MinionDef, level: u32, constants: &Poe2Constants) -> f64 {
    constants.monster_tables.ally_life.at_level(level) * def.life
}

/// The physical damage range of a minion's own weapon.
#[must_use]
pub fn minion_base_damage(
    def: &MinionDef,
    level: u32,
    is_monster: bool,
    constants: &Poe2Constants,
) -> (f64, f64) {
    let tables = &constants.monster_tables;
    let table = if is_monster {
        &tables.damage
    } else {
        &tables.ally_damage
    };
    let mut damage = table.at_level(level).floor() * def.damage;
    if !def.base_damage_ignores_attack_speed {
        damage *= def.attack_time;
    }
    (
        (damage * (1.0 - def.damage_spread)).floor(),
        (damage * (1.0 + def.damage_spread)).floor(),
    )
}
