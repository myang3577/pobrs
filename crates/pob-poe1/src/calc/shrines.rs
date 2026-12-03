//! Shrine buffs on the player (`doActorShrineBuffs` in `Modules/CalcPerform.lua`).
//!
//! A shrine is active when its condition is set, by the config or by an item line such as
//! `You have Acceleration Shrine Buff`. Lesser shrines only apply without their regular shrine.

use std::collections::BTreeMap;

use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType, ModValue};

use super::setup::Env;

/// How the base amount of an effect grows with the effect of shrine buffs.
#[derive(Clone, Copy)]
enum Scale {
    /// `floor(amount * effect)`.
    Floor,
    /// `amount * effect`.
    Exact,
    /// The amount does not change.
    Fixed,
}

/// One modifier that a shrine grants.
struct Effect {
    name: &'static str,
    mod_type: ModType,
    amount: f64,
    scale: Scale,
    flags: ModFlags,
}

const fn effect(name: &'static str, mod_type: ModType, amount: f64, scale: Scale) -> Effect {
    Effect {
        name,
        mod_type,
        amount,
        scale,
        flags: ModFlags::NONE,
    }
}

const fn floor(name: &'static str, mod_type: ModType, amount: f64) -> Effect {
    effect(name, mod_type, amount, Scale::Floor)
}

struct Shrine {
    /// Condition name, for example `AccelerationShrine`.
    condition: &'static str,
    /// Display name, used as the modifier source.
    source: &'static str,
    /// Regular shrine that replaces this lesser shrine when both are active.
    replaced_by: Option<&'static str>,
    effects: &'static [Effect],
}

const BASE: ModType = ModType::Base;
const INC: ModType = ModType::Inc;
const MORE: ModType = ModType::More;

static SHRINES: &[Shrine] = &[
    Shrine {
        condition: "MassiveShrine",
        source: "Massive Shrine",
        replaced_by: None,
        effects: &[floor("Life", INC, 40.0), floor("AreaOfEffect", INC, 40.0)],
    },
    Shrine {
        condition: "LesserMassiveShrine",
        source: "Lesser Massive Shrine",
        replaced_by: Some("MassiveShrine"),
        effects: &[floor("Life", INC, 20.0), floor("AreaOfEffect", INC, 20.0)],
    },
    Shrine {
        condition: "AccelerationShrine",
        source: "Acceleration Shrine",
        replaced_by: None,
        effects: &[
            floor("ActionSpeed", INC, 50.0),
            floor("ProjectileSpeed", INC, 80.0),
        ],
    },
    Shrine {
        condition: "LesserAccelerationShrine",
        source: "Lesser Acceleration Shrine",
        replaced_by: Some("AccelerationShrine"),
        effects: &[
            floor("ActionSpeed", INC, 10.0),
            floor("ProjectileSpeed", INC, 30.0),
        ],
    },
    Shrine {
        condition: "BrutalShrine",
        source: "Brutal Shrine",
        replaced_by: None,
        effects: &[
            floor("Damage", INC, 50.0),
            floor("EnemyStunDuration", INC, 30.0),
            effect("EnemyKnockbackChance", INC, 100.0, Scale::Fixed),
        ],
    },
    Shrine {
        condition: "LesserBrutalShrine",
        source: "Lesser Brutal Shrine",
        replaced_by: Some("BrutalShrine"),
        effects: &[
            floor("Damage", INC, 20.0),
            floor("EnemyStunDuration", INC, 20.0),
            effect("EnemyKnockbackChance", INC, 100.0, Scale::Fixed),
        ],
    },
    Shrine {
        condition: "DiamondShrine",
        source: "Diamond Shrine",
        replaced_by: None,
        effects: &[effect("CritChance", ModType::Override, 100.0, Scale::Fixed)],
    },
    Shrine {
        condition: "DivineShrine",
        source: "Divine Shrine",
        replaced_by: None,
        effects: &[effect("DamageTaken", MORE, -100.0, Scale::Fixed)],
    },
    Shrine {
        condition: "GloomShrine",
        source: "Gloom Shrine",
        replaced_by: None,
        effects: &[floor("NonChaosDamageGainAsChaos", BASE, 10.0)],
    },
    Shrine {
        condition: "GreaterFreezingShrine",
        source: "Greater Freezing Shrine",
        replaced_by: None,
        effects: &[floor("PhysicalDamageGainAsCold", BASE, 30.0)],
    },
    Shrine {
        condition: "GreaterShockingShrine",
        source: "Greater Shocking Shrine",
        replaced_by: None,
        effects: &[floor("PhysicalDamageGainAsLightning", BASE, 30.0)],
    },
    Shrine {
        condition: "GreaterSkeletalShrine",
        source: "Greater Skeletal Shrine",
        replaced_by: None,
        effects: &[floor("PhysicalDamageGainAsChaos", BASE, 30.0)],
    },
    Shrine {
        condition: "ImpenetrableShrine",
        source: "Impenetrable Shrine",
        replaced_by: None,
        effects: &[
            floor("Armour", INC, 100.0),
            floor("Evasion", INC, 100.0),
            floor("EnergyShield", INC, 100.0),
        ],
    },
    Shrine {
        condition: "LesserImpenetrableShrine",
        source: "Lesser Impenetrable Shrine",
        replaced_by: Some("ImpenetrableShrine"),
        effects: &[
            floor("Armour", INC, 50.0),
            floor("Evasion", INC, 50.0),
            floor("EnergyShield", INC, 50.0),
        ],
    },
    Shrine {
        condition: "ReplenishingShrine",
        source: "Replenishing Shrine",
        replaced_by: None,
        effects: &[
            effect("ManaRegen", INC, 200.0, Scale::Exact),
            effect("LifeRegenPercent", BASE, 6.7, Scale::Exact),
        ],
    },
    Shrine {
        condition: "LesserReplenishingShrine",
        source: "Lesser Replenishing Shrine",
        replaced_by: Some("ReplenishingShrine"),
        effects: &[
            effect("ManaRegen", INC, 100.0, Scale::Exact),
            effect("LifeRegenPercent", BASE, 3.3, Scale::Exact),
        ],
    },
    Shrine {
        condition: "ResistanceShrine",
        source: "Resistance Shrine",
        replaced_by: None,
        effects: &[
            floor("ElementalResist", BASE, 50.0),
            floor("ElementalResistMax", BASE, 10.0),
            floor("ChaosResistMax", BASE, 10.0),
        ],
    },
    Shrine {
        condition: "LesserResistanceShrine",
        source: "Lesser Resistance Shrine",
        replaced_by: Some("ResistanceShrine"),
        effects: &[
            floor("ElementalResist", BASE, 25.0),
            floor("ElementalResistMax", BASE, 2.0),
            floor("ChaosResistMax", BASE, 2.0),
        ],
    },
    Shrine {
        condition: "ResonatingShrine",
        source: "Resonating Shrine",
        replaced_by: None,
        effects: &[
            floor("PowerChargesMax", BASE, 1.0),
            floor("FrenzyChargesMax", BASE, 1.0),
            floor("EnduranceChargesMax", BASE, 1.0),
        ],
    },
    Shrine {
        condition: "BloodShrineOfRats",
        source: "Blood Shrine of Rats",
        replaced_by: None,
        effects: &[floor("ElementalDamageGainAsChaos", BASE, 30.0)],
    },
    Shrine {
        condition: "BloodShrineOfLocusts",
        source: "Blood Shrine of Locusts",
        replaced_by: None,
        effects: &[floor("DotMultiplier", BASE, 30.0)],
    },
    Shrine {
        condition: "BloodShrineOfToads",
        source: "Blood Shrine of Toads",
        replaced_by: None,
        effects: &[floor("BloodShrineExplodingToadTriggerChance", BASE, 25.0)],
    },
    Shrine {
        condition: "BloodShrineOfBats",
        source: "Blood Shrine of Bats",
        replaced_by: None,
        effects: &[floor("EnemyCurseLimit", BASE, 1.0)],
    },
    Shrine {
        condition: "BloodShrineOfCrows",
        source: "Blood Shrine of Crows",
        replaced_by: None,
        effects: &[
            floor("ChaosResist", BASE, 50.0),
            floor("ElementalDamageFromHitsTakenAsChaos", BASE, 10.0),
            floor("PhysicalDamageFromHitsTakenAsChaos", BASE, 10.0),
        ],
    },
];

/// Echoing Shrine grants speed to attacks and casts and an extra repeat.
const ECHOING: &str = "EchoingShrine";

fn active(env: &Env<'_>, condition: &str) -> bool {
    env.db.state.conditions.get(condition) == Some(&true)
        || env
            .db
            .flag(&[&format!("Condition:{condition}")], &EvalConfig::default())
}

/// Adds the modifiers of the active shrine buffs. Massive shrines add Life, so this runs before
/// the life pool is calculated.
pub(super) fn apply(env: &mut Env<'_>) {
    let inc = env.db.sum(
        ModType::Inc,
        &["BuffEffectOnSelf", "ShrineBuffEffect"],
        &EvalConfig::default(),
    );
    let shrine_effect = 1.0 + inc / 100.0;
    let mut mods = Vec::new();
    for shrine in SHRINES {
        let replaced = shrine
            .replaced_by
            .is_some_and(|regular| active(env, regular));
        if !active(env, shrine.condition) || replaced {
            continue;
        }
        for e in shrine.effects {
            let value = match e.scale {
                Scale::Floor => (e.amount * shrine_effect).floor(),
                Scale::Exact => e.amount * shrine_effect,
                Scale::Fixed => e.amount,
            };
            mods.push(
                Mod::number(e.name, e.mod_type, value)
                    .with_flags(e.flags)
                    .with_source(shrine.source),
            );
        }
    }
    if active(env, ECHOING) {
        let speed = (100.0 * shrine_effect).floor();
        for flags in [ModFlags::ATTACK, ModFlags::CAST] {
            mods.push(
                Mod::number("Speed", MORE, speed)
                    .with_flags(flags)
                    .with_source("Echoing Shrine"),
            );
        }
        mods.push(
            Mod::number("RepeatCount", BASE, (shrine_effect).floor()).with_source("Echoing Shrine"),
        );
    }
    if active(env, "BloodShrineOfBats") {
        // Enfeeble is the extra curse that the shrine applies.
        let enfeeble = BTreeMap::from([
            ("skillId".to_owned(), ModValue::Text("Enfeeble".to_owned())),
            ("level".to_owned(), ModValue::Number(1.0)),
        ]);
        mods.push(
            Mod::new("ExtraCurse", ModType::List, ModValue::ListEntry(enfeeble))
                .with_source("Blood Shrine of Bats"),
        );
    }
    for m in mods {
        env.db.add_mod(m);
    }
}
