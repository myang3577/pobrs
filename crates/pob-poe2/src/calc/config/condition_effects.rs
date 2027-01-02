//! Effects of conditions that the player and the enemy share (`calcs.initModDB`), and Blind.

use pob_core::mod_db::{
    EvalConfig, Mod, ModDB, ModFlags, ModStore, ModTag, ModType, ModValue, MultiplierTag,
    MultiplierThresholdTag,
};
use pob_data_gen::constants::Poe2GameConstants;

/// Adds the effects of the conditions of an actor.
pub(in crate::calc) fn add_effects(db: &mut ModDB<'_>, game: &Poe2GameConstants) {
    db.add_list(&[
        Mod::while_condition("MovementSpeed", ModType::Inc, -30.0, "Maimed"),
        Mod::while_condition("Evasion", ModType::Inc, -15.0, "Maimed"),
        Mod::while_condition("MovementSpeed", ModType::Inc, -30.0, "Hindered"),
        Mod::while_condition("DamageTaken", ModType::Inc, 10.0, "Intimidated"),
        Mod::while_condition("Damage", ModType::Inc, -10.0, "Intimidated"),
        Mod::while_condition("DamageTaken", ModType::Inc, 10.0, "Unnerved")
            .with_flags(ModFlags::SPELL),
        Mod::while_condition("Damage", ModType::More, -10.0, "Debilitated"),
        Mod::while_condition("PhysicalDamageReduction", ModType::Base, -15.0, "Crushed"),
        Mod::while_condition("HeavyStunBuildup", ModType::More, 50.0, "Dazed"),
        Mod::number(
            "SelfIgniteChance",
            ModType::Inc,
            game.covered_in_ash_flammability_on_self_to_apply,
        )
        .with_source("Covered in Ash")
        .with_tag(ModTag::condition("CoveredInAsh")),
        Mod::flag("Blind")
            .with_source("Base")
            .with_tag(ModTag::condition("Blinded")),
        Mod::number("DamageGainAsRandom", ModType::Base, 2.0)
            .with_source("Faerie Fire")
            .with_tag(ModTag::Multiplier(MultiplierTag {
                var: "FaerieFireStack".to_owned(),
                actor: Some("enemy".to_owned()),
                limit: Some(10.0),
                ..MultiplierTag::default()
            })),
    ]);
    add_party_effects(db);
}

/// Intimidate and Unnerve of a party member apply when the actor does not have them already.
fn add_party_effects(db: &mut ModDB<'_>) {
    let effects = [
        ("Intimidated", "DamageTaken", 10.0, ModFlags::NONE),
        ("Intimidated", "Damage", -10.0, ModFlags::NONE),
        ("Unnerved", "DamageTaken", 10.0, ModFlags::SPELL),
    ];
    for (condition, name, value, flags) in effects {
        let party = ModTag::condition(&format!("Party:{condition}"));
        let own = ModTag::not_condition(condition);
        let m = Mod::number(name, ModType::Inc, value).with_flags(flags);
        db.add_mod(m.with_source("Base").with_tag(own).with_tag(party));
    }
}

/// Conditions of an actor that its ailments imply.
pub(in crate::calc) fn implied_conditions() -> [Mod; 2] {
    [
        Mod::flag("Condition:Burning")
            .with_source("Base")
            .with_tag(ModTag::condition("Ignited")),
        Mod::flag("Condition:Poisoned")
            .with_source("Base")
            .with_tag(ModTag::MultiplierThreshold(MultiplierThresholdTag {
                var: "PoisonStacks".to_owned(),
                threshold: Some(1.0),
                ..MultiplierThresholdTag::default()
            })),
    ]
}

/// Adds the penalty of Blind to the accuracy and evasion of an actor, which scales with its
/// `BlindEffect` (`CalcPerform.lua:813-825`).
pub(super) fn apply_blind(db: &mut ModDB<'_>) {
    let cfg = EvalConfig::default();
    if !db.flag(&["Blind"], &cfg) || db.flag(&["CannotBeBlinded", "IgnoreBlindHitChance"], &cfg) {
        return;
    }
    let mut effect = 1.0 + db.sum(ModType::Inc, &["BlindEffect", "BuffEffectOnSelf"], &cfg) / 100.0;
    if let Some(ModValue::Number(value)) = db.override_val(&["BlindEffect"], &cfg) {
        effect = effect.min(value / 100.0);
    }
    let base = if db.flag(&["BlindEffectReversed"], &cfg) {
        20.0
    } else {
        -20.0
    };
    let penalty = (base * effect).floor();
    for stat in ["Accuracy", "Evasion"] {
        db.add_mod(Mod::number(stat, ModType::More, penalty).with_source("Blind"));
    }
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

    use super::implied_conditions;

    #[test]
    fn poison_stacks_multiplier_implies_poisoned_condition() {
        let cfg = EvalConfig::default();
        let mut db = ModDB::new();
        db.add_list(&implied_conditions());
        assert!(!db.get_condition("Poisoned", &cfg));

        db.add_mod(Mod::number("Multiplier:PoisonStacks", ModType::Base, 1.0));
        assert!(db.get_condition("Poisoned", &cfg));
    }
}
