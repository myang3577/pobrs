//! Shapeshift forms of the main skill (`CalcPerform.lua:397-415`).

use std::collections::BTreeSet;

use pob_core::mod_db::{Mod, ModStore, ModTag, ModType, MultiplierTag};

use crate::calc::setup::Env;

/// Inherent modifiers of a form: name, type, and value.
type FormMods = &'static [(&'static str, ModType, f64)];

/// Skill type, form condition, and inherent modifiers of each form.
const FORMS: [(&str, &str, FormMods); 3] = [
    (
        "Bear",
        "BearForm",
        &[
            ("ArmourAppliesToFireDamageTaken", ModType::Base, 30.0),
            ("ArmourAppliesToColdDamageTaken", ModType::Base, 30.0),
            ("ArmourAppliesToLightningDamageTaken", ModType::Base, 30.0),
        ],
    ),
    ("Wolf", "WolfForm", &[("MovementSpeed", ModType::Inc, 30.0)]),
    (
        "Wyvern",
        "WyvernForm",
        &[
            ("EnergyShieldRechargeFaster", ModType::Inc, 50.0),
            ("StunThreshold", ModType::Inc, 50.0),
            ("AilmentThreshold", ModType::Inc, 50.0),
        ],
    ),
];

/// Sets the `Shapeshifted` and form conditions and adds the inherent modifiers of the form that
/// the main skill takes.
pub(in crate::calc) fn apply_form(env: &mut Env, types: &BTreeSet<String>) {
    for (skill_type, condition, mods) in FORMS {
        if !types.contains(skill_type) {
            continue;
        }
        let source = format!("{skill_type} Form");
        env.db.state.set_condition("Shapeshifted", true);
        env.db.state.set_condition(condition, true);
        let mut list: Vec<Mod> = mods
            .iter()
            .map(|(name, kind, value)| Mod::number(name, *kind, *value).with_source(&source))
            .collect();
        if skill_type == "Bear" {
            // `10 + 10 * Level` Armour.
            list.push(
                Mod::number("Armour", ModType::Base, 10.0)
                    .with_source(&source)
                    .with_tag(ModTag::Multiplier(MultiplierTag {
                        var: "Level".to_owned(),
                        base: 10.0,
                        ..MultiplierTag::default()
                    })),
            );
        }
        env.db.add_list(&list);
    }
}
