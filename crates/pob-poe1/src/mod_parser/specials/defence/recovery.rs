//! Leech, and gain on hit or kill.

use pob_core::mod_db::{Mod, ModFlags as MF};

use crate::mod_parser::modifier::{ModFields, aura, base, flag, inc, minion, text_list};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    TagFields, cond, enemy_cond, mult, mult_at_least, per_stat, percent_stat, stat_at_least_stat,
};

use crate::mod_parser::scan::Captures;
pub(super) static RECOVERY: &[Special] = &[
    // Leech/Gain on Hit/Kill
    ("cannot leech life", |_| vec![flag("CannotLeechLife")]),
    ("cannot leech mana", |_| vec![flag("CannotLeechMana")]),
    ("cannot leech when on low life", |_| {
        vec![
            flag("CannotLeechLife").tag(cond("LowLife")),
            flag("CannotLeechMana").tag(cond("LowLife")),
        ]
    }),
    ("cannot leech life from critical strikes", |_| {
        vec![flag("CannotLeechLife").tag(cond("CriticalStrike"))]
    }),
    (
        "leech applies instantly on critical strike",
        instant_leech_on_crit,
    ),
    (
        "gain life and mana from leech instantly on critical strike",
        instant_leech_on_crit,
    ),
    ("leech applies instantly during f?l?a?s?k? ?effect", |_| {
        vec![
            base("InstantLifeLeech", 100.0).tag(cond("UsingFlask")),
            base("InstantManaLeech", 100.0).tag(cond("UsingFlask")),
            base("InstantEnergyShieldLeech", 100.0).tag(cond("UsingFlask")),
        ]
    }),
    (
        "gain life and mana from leech instantly during f?l?a?s?k? ?effect",
        |_| {
            vec![
                base("InstantLifeLeech", 100.0).tag(cond("UsingFlask")),
                base("InstantManaLeech", 100.0).tag(cond("UsingFlask")),
            ]
        },
    ),
    (
        "life and mana leech are instant during f?l?a?s?k? ?effect",
        |_| {
            vec![
                base("InstantLifeLeech", 100.0).tag(cond("UsingFlask")),
                base("InstantManaLeech", 100.0).tag(cond("UsingFlask")),
            ]
        },
    ),
    (
        "life and mana leech from critical strikes are instant",
        |_| {
            vec![
                base("InstantLifeLeech", 100.0).tag(cond("CriticalStrike")),
                base("InstantManaLeech", 100.0).tag(cond("CriticalStrike")),
            ]
        },
    ),
    ("life leech from critical strikes is instant", |_| {
        vec![base("InstantLifeLeech", 100.0).tag(cond("CriticalStrike"))]
    }),
    ("you cannot regenerate or recoup life", |_| {
        vec![flag("NoLifeRegen"), flag("CannotRecoupLife")]
    }),
    (
        "with 5 corrupted items equipped: life leech recovers based on your chaos damage instead",
        |_| vec![flag("LifeLeechBasedOnChaosDamage").tag(mult_at_least("CorruptedItem", 5.0))],
    ),
    (
        "you have vaal pact if you've dealt a critical strike recently",
        |_| vec![text_list("Keystone", "Vaal Pact").tag(cond("CritRecently"))],
    ),
    (
        "you have vaal pact while at maximum endurance charges",
        |_| {
            vec![text_list("Keystone", "Vaal Pact").tag(stat_at_least_stat(
                "EnduranceCharges",
                "EnduranceChargesMax",
            ))]
        },
    ),
    ("you have vaal pact while focus?sed", |_| {
        vec![text_list("Keystone", "Vaal Pact").tag(cond("Focused"))]
    }),
    (
        "gain (%d+) energy shield for each enemy you hit which is affected by a spider's web",
        |c| {
            vec![
                base("EnergyShieldOnHit", c.num(1))
                    .flags(MF::HIT)
                    .tag(mult_at_least("Spider's WebStack", 1.0).actor("enemy")),
            ]
        },
    ),
    (
        "(%d+)%% chance to gain (%d+) life on hit with attacks",
        |c| {
            vec![
                base("LifeOnHit", c.num(2) * c.num(1) / 100.0)
                    .flags(MF::ATTACK | MF::HIT)
                    .tag(cond("AverageResourceGain")),
                base("LifeOnHit", c.num(2))
                    .flags(MF::ATTACK | MF::HIT)
                    .tag(cond("MaxResourceGain")),
            ]
        },
    ),
    (
        "(%d+) life gained for each cursed enemy hit by your attacks",
        |c| {
            vec![
                base("LifeOnHit", c.num(1))
                    .flags(MF::ATTACK | MF::HIT)
                    .tag(enemy_cond("Cursed")),
            ]
        },
    ),
    ("gain (%d+) life per cursed enemy hit with attacks", |c| {
        vec![
            base("LifeOnHit", c.num(1))
                .flags(MF::ATTACK | MF::HIT)
                .tag(enemy_cond("Cursed")),
        ]
    }),
    (
        "gain (%d+) life for each ignited enemy hit with attacks",
        |c| {
            vec![
                base("LifeOnHit", c.num(1))
                    .flags(MF::ATTACK | MF::HIT)
                    .tag(enemy_cond("Ignited")),
            ]
        },
    ),
    (
        "(%d+) mana gained for each cursed enemy hit by your attacks",
        |c| {
            vec![
                base("ManaOnHit", c.num(1))
                    .flags(MF::ATTACK | MF::HIT)
                    .tag(enemy_cond("Cursed")),
            ]
        },
    ),
    ("gain (%d+) mana per cursed enemy hit with attacks", |c| {
        vec![
            base("ManaOnHit", c.num(1))
                .flags(MF::ATTACK | MF::HIT)
                .tag(enemy_cond("Cursed")),
        ]
    }),
    (
        "gain (%d+) life per blinded enemy hit with this weapon",
        |c| {
            vec![
                base("LifeOnHit", c.num(1))
                    .flags(MF::HIT)
                    .tag(enemy_cond("Blinded"))
                    .tag(cond("{Hand}Attack")),
            ]
        },
    ),
    ("recover (%d+)%% of life on kill", |c| {
        vec![base("LifeOnKill", 1.0).tag(percent_stat("Life", c.num(1)))]
    }),
    (
        "recover (%d+)%% of life on kill for each different type of mastery you have allocated",
        |c| {
            vec![
                base("LifeOnKill", 1.0)
                    .tag(percent_stat("Life", c.num(1)))
                    .tag(mult("AllocatedMasteryType")),
            ]
        },
    ),
    ("recover (%d+)%% of life on killing a poisoned enemy", |c| {
        vec![
            base("LifeOnKill", 1.0)
                .tag(percent_stat("Life", c.num(1)))
                .tag(mult_at_least("PoisonStack", 1.0).actor("enemy")),
        ]
    }),
    ("recover (%d+)%% of life on killing a chilled enemy", |c| {
        vec![
            base("LifeOnKill", 1.0)
                .tag(percent_stat("Life", c.num(1)))
                .tag(enemy_cond("Chilled")),
        ]
    }),
    (
        "recover (%d+)%% of life when you kill a cursed enemy",
        |c| {
            vec![
                base("LifeOnKill", 1.0)
                    .tag(percent_stat("Life", c.num(1)))
                    .tag(enemy_cond("Cursed")),
            ]
        },
    ),
    (
        "recover (%d+)%% of life per withered debuff on each enemy you kill",
        |c| {
            vec![
                base("LifeOnKill", 1.0)
                    .tag(percent_stat("Life", c.num(1)))
                    .tag(mult("WitheredStack").actor("enemy").limit(15.0)),
            ]
        },
    ),
    (
        "minions recover (%d+)%% of life on killing a poisoned enemy",
        |c| {
            vec![minion(
                base("LifeOnKill", 1.0)
                    .tag(percent_stat("Life", c.num(1)))
                    .tag(mult_at_least("PoisonStack", 1.0).actor("enemy")),
            )]
        },
    ),
    (
        "minions recover (%d+)%% of their life when they block",
        |c| {
            vec![minion(
                base("LifeOnBlock", 1.0).tag(percent_stat("Life", c.num(1))),
            )]
        },
    ),
    (
        "recover (%d+)%% of mana when you kill a cursed enemy",
        |c| {
            vec![
                base("ManaOnKill", 1.0)
                    .tag(percent_stat("Mana", c.num(1)))
                    .tag(enemy_cond("Cursed")),
            ]
        },
    ),
    (
        "recover (%d+)%% of energy shield when you kill a cursed enemy",
        |c| {
            vec![
                base("EnergyShieldOnKill", 1.0)
                    .tag(percent_stat("EnergyShield", c.num(1)))
                    .tag(enemy_cond("Cursed")),
            ]
        },
    ),
    (
        "recover (%d+)%% of life on kill if you've spent life recently",
        |c| {
            vec![
                base("LifeOnKill", 1.0)
                    .tag(percent_stat("Life", c.num(1)))
                    .tag(mult_at_least("LifeSpentRecently", 1.0)),
            ]
        },
    ),
    (
        "(%d+)%% chance to recover all life when you kill an enemy",
        |c| {
            vec![
                base("LifeOnKill", 1.0)
                    .tag(percent_stat("Life", c.num(1)))
                    .tag(cond("AverageResourceGain")),
                base("LifeOnKill", 1.0)
                    .tag(percent_stat("Life", 100.0))
                    .tag(cond("MaxResourceGain")),
            ]
        },
    ),
    ("lose (%d+)%% of life on kill", |c| {
        vec![base("LifeOnKill", -1.0).tag(percent_stat("Life", c.num(1)))]
    }),
    ("%+(%d+) life gained on killing ignited enemies", |c| {
        vec![base("LifeOnKill", c.num(1)).tag(enemy_cond("Ignited"))]
    }),
    ("gain (%d+) life per ignited enemy killed", |c| {
        vec![base("LifeOnKill", c.num(1)).tag(enemy_cond("Ignited"))]
    }),
    ("recover (%d+)%% of mana on kill", |c| {
        vec![base("ManaOnKill", 1.0).tag(percent_stat("Mana", c.num(1)))]
    }),
    (
        "recover (%d+)%% of mana on kill while you have a tincture active",
        |c| {
            vec![
                base("ManaOnKill", 1.0)
                    .tag(percent_stat("Mana", c.num(1)))
                    .tag(cond("UsingTincture")),
            ]
        },
    ),
    (
        "recover (%d+)%% of mana on kill for each different type of mastery you have allocated",
        |c| {
            vec![
                base("ManaOnKill", 1.0)
                    .tag(percent_stat("Mana", c.num(1)))
                    .tag(mult("AllocatedMasteryType")),
            ]
        },
    ),
    ("lose (%d+)%% of mana on kill", |c| {
        vec![base("ManaOnKill", -1.0).tag(percent_stat("Mana", c.num(1)))]
    }),
    ("%+(%d+) mana gained on killing a frozen enemy", |c| {
        vec![base("ManaOnKill", c.num(1)).tag(enemy_cond("Frozen"))]
    }),
    ("recover (%d+)%% of energy shield on kill", |c| {
        vec![base("EnergyShieldOnKill", 1.0).tag(percent_stat("EnergyShield", c.num(1)))]
    }),
    (
        "recover (%d+)%% of energy shield on kill for each different type of mastery you have allocated",
        |c| {
            vec![
                base("EnergyShieldOnKill", 1.0)
                    .tag(percent_stat("EnergyShield", c.num(1)))
                    .tag(mult("AllocatedMasteryType")),
            ]
        },
    ),
    ("lose (%d+)%% of energy shield on kill", |c| {
        vec![base("EnergyShieldOnKill", -1.0).tag(percent_stat("EnergyShield", c.num(1)))]
    }),
    (
        "%+(%d+) energy shield gained on killing a shocked enemy",
        |c| vec![base("EnergyShieldOnKill", c.num(1)).tag(enemy_cond("Shocked"))],
    ),
    ("%+(%d+) energy shield gained on kill per level", |c| {
        vec![base("EnergyShieldOnKill", c.num(1)).tag(mult("Level"))]
    }),
    ("cannot recover energy shield to above armour", |_| {
        vec![flag("ArmourESRecoveryCap")]
    }),
    (
        "cannot recover energy shield to above evasion rating",
        |_| vec![flag("EvasionESRecoveryCap")],
    ),
    (
        "regenerate (%d+) life per second for each (%d+)%% uncapped fire resistance",
        |c| vec![base("LifeRegen", c.num(1)).tag(per_stat("FireResistTotal").div(1.0 / c.num(2)))],
    ),
    (
        "regenerate (%d+) life over 1 second for each spell you cast",
        |c| vec![base("LifeRegen", c.num(1)).tag(cond("CastLast1Seconds"))],
    ),
    ("and nearby allies regenerate (%d+) life per second", |c| {
        vec![aura(base("LifeRegen", c.num(1))).tag(cond("KilledPoisonedLast2Seconds"))]
    }),
    ("(%d+)%% increased life regeneration rate", |c| {
        vec![inc("LifeRegen", c.num(1))]
    }),
    (
        "every (%d+) seconds, regenerate life equal to (%d+)%% of armour and evasion rating over (%d+) second",
        |c| {
            vec![
                base("LifeRegen", 1.0)
                    .tag(cond("LifeRegenBurstFull"))
                    .tag(percent_stat("Armour", c.num(2))),
                base("LifeRegen", 1.0 / c.num(1) * c.num(3))
                    .tag(cond("LifeRegenBurstAvg"))
                    .tag(percent_stat("Armour", c.num(2))),
                base("LifeRegen", 1.0)
                    .tag(cond("LifeRegenBurstFull"))
                    .tag(percent_stat("Evasion", c.num(2))),
                base("LifeRegen", 1.0 / c.num(1) * c.num(3))
                    .tag(cond("LifeRegenBurstAvg"))
                    .tag(percent_stat("Evasion", c.num(2))),
            ]
        },
    ),
    (
        "every (%d+) seconds, regenerate energy shield equal to (%d+)%% of evasion rating over (%d+) second",
        |c| {
            vec![
                base("EnergyShieldRegen", 1.0)
                    .tag(cond("LifeRegenBurstFull"))
                    .tag(percent_stat("Evasion", c.num(2))),
                base("EnergyShieldRegen", 1.0 / c.num(1) * c.num(3))
                    .tag(cond("LifeRegenBurstAvg"))
                    .tag(percent_stat("Evasion", c.num(2))),
            ]
        },
    ),
    (
        "regenerate (%d+)%% of life per second for each different ailment affecting you",
        |c| {
            vec![
                base("LifeRegenPercent", c.num(1)).tag(cond("Bleeding")),
                base("LifeRegenPercent", c.num(1)).tag(cond("Ignited")),
                base("LifeRegenPercent", c.num(1)).tag(cond("Scorched")),
                base("LifeRegenPercent", c.num(1)).tag(cond("Chilled")),
                base("LifeRegenPercent", c.num(1)).tag(cond("Frozen")),
                base("LifeRegenPercent", c.num(1)).tag(cond("Brittle")),
                base("LifeRegenPercent", c.num(1)).tag(cond("Shocked")),
                base("LifeRegenPercent", c.num(1)).tag(cond("Sapped")),
                base("LifeRegenPercent", c.num(1)).tag(cond("Poisoned")),
            ]
        },
    ),
    (
        "fire skills have a (%d+)%% chance to apply fire exposure on hit",
        |c| vec![base("FireExposureChance", c.num(1))],
    ),
    (
        "for each nearby corpse, regenerate ([%d%.]+)%% life per second, up to ([%d%.]+)%%",
        |c| {
            vec![
                base("LifeRegenPercent", c.num(1))
                    .tag(mult("NearbyCorpse").limit(c.num(2)).limit_total()),
            ]
        },
    ),
    (
        "regenerate (%d+) mana per second while any enemy is in your righteous fire or scorching ray",
        |c| vec![base("ManaRegen", c.num(1)).tag(cond("InRFOrScorchingRay"))],
    ),
    // Pantheon: Soul of Tukohama support
    (
        "while stationary, gain ([%d%.]+)%% of life regenerated per second every second, up to a maximum of (%d+)%%",
        |c| {
            vec![
                base("LifeRegenPercent", c.num(1))
                    .tag(mult("StationarySeconds").limit(c.num(2)).limit_total())
                    .tag(cond("Stationary")),
            ]
        },
    ),
];

fn instant_leech_on_crit(_: &Captures) -> Vec<Mod> {
    vec![
        base("InstantLifeLeech", 100.0).tag(cond("CriticalStrike")),
        base("InstantManaLeech", 100.0).tag(cond("CriticalStrike")),
        base("InstantEnergyShieldLeech", 100.0).tag(cond("CriticalStrike")),
    ]
}
