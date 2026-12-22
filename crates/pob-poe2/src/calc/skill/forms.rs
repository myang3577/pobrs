//! Shapeshift forms of the main skill (`CalcPerform.lua:397-415`).
//!
//! Inherent stat magnitudes come from `constants.shapeshift_forms` (`ShapeShiftForms.datc64`).

use std::collections::BTreeSet;

use pob_core::mod_db::{Mod, ModStore, ModTag, ModType, MultiplierTag};

use crate::calc::setup::Env;

/// Sets the `Shapeshifted` and form conditions and adds the inherent modifiers of the form that
/// the main skill takes.
pub(in crate::calc) fn apply_form(env: &mut Env, types: &BTreeSet<String>) {
    let forms = env.shapeshift_forms;
    if types.contains("Bear") {
        let source = "Bear Form";
        env.db.state.set_condition("Shapeshifted", true);
        env.db.state.set_condition("BearForm", true);
        let elem = forms.bear.armour_applies_to_elemental_damage;
        let per_level = forms.bear.physical_damage_reduction_rating_per_level;
        env.db.add_list(&[
            Mod::number("ArmourAppliesToFireDamageTaken", ModType::Base, elem).with_source(source),
            Mod::number("ArmourAppliesToColdDamageTaken", ModType::Base, elem).with_source(source),
            Mod::number("ArmourAppliesToLightningDamageTaken", ModType::Base, elem)
                .with_source(source),
            // `per_level + per_level * Level` Armor (`CalcPerform.lua:604`).
            Mod::number("Armour", ModType::Base, per_level)
                .with_source(source)
                .with_tag(ModTag::Multiplier(MultiplierTag {
                    var: "Level".to_owned(),
                    base: per_level,
                    ..MultiplierTag::default()
                })),
        ]);
    }
    if types.contains("Wolf") {
        let source = "Wolf Form";
        env.db.state.set_condition("Shapeshifted", true);
        env.db.state.set_condition("WolfForm", true);
        env.db.add_mod(
            Mod::number("MovementSpeed", ModType::Inc, forms.wolf.movement_speed)
                .with_source(source),
        );
    }
    if types.contains("Wyvern") {
        let source = "Wyvern Form";
        env.db.state.set_condition("Shapeshifted", true);
        env.db.state.set_condition("WyvernForm", true);
        env.db.add_list(&[
            Mod::number(
                "EnergyShieldRechargeFaster",
                ModType::Inc,
                forms.wyvern.energy_shield_recharge_faster,
            )
            .with_source(source),
            Mod::number("StunThreshold", ModType::Inc, forms.wyvern.stun_threshold)
                .with_source(source),
            Mod::number(
                "AilmentThreshold",
                ModType::Inc,
                forms.wyvern.ailment_threshold,
            )
            .with_source(source),
        ]);
    }
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{EvalConfig, ModStore, ModType};
    use serde_json::json;

    use super::*;

    #[test]
    fn forms_read_magnitudes_from_exported_shapeshift_forms() -> Result<(), String> {
        let constants = pob_fixtures::poe2_constants_with(json!({
            "shapeshift_forms": {
                "WereBear": {
                    "physical_damage_reduction_rating_per_level": 15,
                    "armour_%_applies_to_fire_cold_lightning_damage": 42
                },
                "Wolf": {
                    "wolf_movement_velocity_+%_when_not_sprinting": 45
                },
                "Wyvern": {
                    "energy_shield_delay_-%": 60,
                    "stun_threshold_+%": 65,
                    "ailment_threshold_+%": 70
                }
            }
        }))
        .map_err(|err| err.to_string())?;
        let parser = crate::mod_parser::ModParser::empty();
        let cfg = EvalConfig::default();

        let mut env = Env::new(&constants, &parser);
        env.db.state.set_multiplier("Level", 10.0);
        apply_form(&mut env, &BTreeSet::from(["Bear".to_owned()]));
        assert_eq!(
            env.db
                .sum(ModType::Base, &["ArmourAppliesToFireDamageTaken"], &cfg),
            42.0
        );
        assert_eq!(env.db.sum(ModType::Base, &["Armour"], &cfg), 165.0);

        let mut env = Env::new(&constants, &parser);
        apply_form(&mut env, &BTreeSet::from(["Wolf".to_owned()]));
        assert_eq!(env.db.sum(ModType::Inc, &["MovementSpeed"], &cfg), 45.0);

        let mut env = Env::new(&constants, &parser);
        apply_form(&mut env, &BTreeSet::from(["Wyvern".to_owned()]));
        assert_eq!(
            env.db
                .sum(ModType::Inc, &["EnergyShieldRechargeFaster"], &cfg),
            60.0
        );
        assert_eq!(env.db.sum(ModType::Inc, &["StunThreshold"], &cfg), 65.0);
        assert_eq!(env.db.sum(ModType::Inc, &["AilmentThreshold"], &cfg), 70.0);
        Ok(())
    }
}
