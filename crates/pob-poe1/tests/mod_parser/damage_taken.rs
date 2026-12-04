//! Damage taken lines: armour and resistance of Lightning damage, and the `Nearby Enemies have`
//! prefix.

use pob_core::mod_db::ModType::{Base, List, More};

use crate::support::{assert_mod, parse_complete};

#[test]
fn armour_also_applies_to_lightning_damage_taken() {
    assert_mod(
        "Armour also applies to Lightning Damage taken from Hits",
        "ArmourAppliesToLightningDamageTaken",
        Base,
        100.0,
    );
}

#[test]
fn lightning_resistance_does_not_affect_lightning_damage_taken() {
    let result = parse_complete("Lightning Resistance does not affect Lightning Damage taken");
    let names: Vec<_> = result.mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["SelfIgnoreLightningResistance"]);
}

#[test]
fn nearby_enemies_have_wraps_the_modifier_for_the_enemy() {
    let result = parse_complete("Nearby Enemies have 18% increased Effect of Curses on them");
    assert_eq!(result.mods.len(), 1);
    assert_eq!(result.mods[0].name, "EnemyModifier");
    assert_eq!(result.mods[0].mod_type, List);
}

#[test]
fn ignited_enemies_convert_physical_damage_to_fire() {
    let result = parse_complete(
        "Enemies Ignited by you have 40% of Physical Damage they deal Converted to Fire",
    );
    assert_eq!(result.mods.len(), 1);
    assert_eq!(result.mods[0].name, "EnemyModifier");
    assert_eq!(result.mods[0].mod_type, List);
    assert_ne!(result.mods[0].tags, [] as [pob_core::mod_db::ModTag; 0]);
}

#[test]
fn unaffected_by_ailment_lines_remove_the_effect_on_the_player() {
    assert_mod("Unaffected by Ignite", "SelfIgniteEffect", More, -100.0);
    assert_mod("Unaffected by Shock", "SelfShockEffect", More, -100.0);
    let both = parse_complete(
        "Unaffected by Ignite or Shock if Maximum Life and Maximum Mana are within 500",
    );
    assert_eq!(both.mods.len(), 2);
}

#[test]
fn two_damage_types_from_hits_taken_as_a_third() {
    let result = pob_poe1::mod_parser::parse_mod(
        "100% of Cold and Lightning Damage from Hits taken as Fire Damage",
    );
    assert!(result.is_complete());
    let names: Vec<_> = result.mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "ColdDamageFromHitsTakenAsFire",
            "LightningDamageFromHitsTakenAsFire"
        ]
    );
    assert!(
        result
            .mods
            .iter()
            .all(|m| m.value.as_number() == Some(100.0))
    );
}
