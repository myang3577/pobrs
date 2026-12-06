//! Damage taken lines: armour and resistance of Lightning damage, and the `Nearby Enemies have`
//! prefix.

use pob_core::mod_db::ModType::{Base, List, More};
use pob_core::mod_db::{Mod, ModTag, ModValue};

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
fn ailment_gates_enemy_physical_damage_conversion() -> Result<(), Box<dyn std::error::Error>> {
    for (condition, kind, amount) in [("Ignited", "Fire", 40.0), ("Shocked", "Lightning", 30.0)] {
        let result = parse_complete(&format!(
            "Enemies {condition} by you have {amount}% of Physical Damage they deal Converted to {kind}"
        ));
        let [outer] = result.mods.as_slice() else {
            return Err("expected one enemy modifier".into());
        };
        assert_eq!(outer.name, "EnemyModifier");
        assert_eq!(outer.mod_type, List);
        assert_eq!(outer.tags, [] as [ModTag; 0]);
        let ModValue::ListEntry(entry) = &outer.value else {
            return Err("expected an enemy modifier entry".into());
        };
        let Some(ModValue::Text(inner)) = entry.get("mod") else {
            return Err("expected a wrapped modifier".into());
        };
        let inner: Mod = serde_json::from_str(inner)?;
        assert_eq!(inner.name, format!("PhysicalDamageConvertTo{kind}"));
        assert_eq!(inner.mod_type, Base);
        assert_eq!(inner.value.as_number(), Some(amount));
        // The enemy evaluates its own condition, so skill-applied ailments also count.
        assert_eq!(inner.tags, [ModTag::condition(condition)]);
    }
    Ok(())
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

#[test]
fn certain_non_damaging_ailment_lines() {
    let block = assert_mod(
        "Scorch Enemies in Close Range when you Block",
        "EnemyScorchChance",
        Base,
        100.0,
    );
    assert_eq!(block.tags, [] as [ModTag; 0]);
    for (line, name, aura) in [
        (
            "Always Scorch while affected by Anger",
            "EnemyScorchChance",
            "AffectedByAnger",
        ),
        (
            "Always inflict Brittle while affected by Hatred",
            "EnemyBrittleChance",
            "AffectedByHatred",
        ),
        (
            "Always Sap while affected by Wrath",
            "EnemySapChance",
            "AffectedByWrath",
        ),
    ] {
        let m = assert_mod(line, name, Base, 100.0);
        assert_eq!(m.tags, [ModTag::condition(aura)]);
    }
}

#[test]
fn maximum_effect_of_shock_adds_to_the_shock_limit() {
    assert_mod("+40% to Maximum Effect of Shock", "ShockMax", Base, 40.0);
}
