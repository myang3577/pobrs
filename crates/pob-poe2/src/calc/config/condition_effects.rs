//! Effects of conditions that the player and the enemy share (`calcs.initModDB`), and Blind.

use pob_core::mod_db::{
    EvalConfig, Mod, ModDB, ModFlags, ModStore, ModTag, ModType, ModValue, MultiplierTag,
};

fn while_condition(name: &str, kind: ModType, value: f64, condition: &str) -> Mod {
    Mod::number(name, kind, value)
        .with_source("Base")
        .with_tag(ModTag::condition(condition))
}

/// Adds the effects of the conditions of an actor.
pub(in crate::calc) fn add_effects(db: &mut ModDB<'_>) {
    db.add_list(&[
        while_condition("MovementSpeed", ModType::Inc, -30.0, "Maimed"),
        while_condition("Evasion", ModType::Inc, -15.0, "Maimed"),
        while_condition("MovementSpeed", ModType::Inc, -30.0, "Hindered"),
        while_condition("DamageTaken", ModType::Inc, 10.0, "Intimidated"),
        while_condition("Damage", ModType::Inc, -10.0, "Intimidated"),
        while_condition("DamageTaken", ModType::Inc, 10.0, "Unnerved").with_flags(ModFlags::SPELL),
        while_condition("Damage", ModType::More, -10.0, "Debilitated"),
        while_condition("PhysicalDamageReduction", ModType::Base, -15.0, "Crushed"),
        while_condition("HeavyStunBuildup", ModType::More, 50.0, "Dazed"),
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
}

/// Adds the penalty of Blind to the accuracy and evasion of an actor, which scales with its
/// `BlindEffect` (`CalcPerform.lua:813-825`).
pub(super) fn apply_blind(db: &mut ModDB<'_>) {
    let cfg = EvalConfig::default();
    if db.flag(&["CannotBeBlinded", "IgnoreBlindHitChance"], &cfg) {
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
        db.add_mod(
            Mod::number(stat, ModType::More, penalty)
                .with_source("Blind")
                .with_tag(ModTag::condition("Blinded")),
        );
    }
}
