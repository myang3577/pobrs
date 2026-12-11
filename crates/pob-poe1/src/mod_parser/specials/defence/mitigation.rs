//! Damage taken, block, and resistances.

use crate::mod_parser::modifier::{
    ModFields, base, enemy, flag, inc, minion, more, over, text_list,
};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    TagFields, cond, global_unscalable, mult_at_least, no_cond, not_cond, per_stat, percent_stat,
    slot_number, stat_at_least_stat,
};
use crate::mod_parser::text::title;

pub(super) static MITIGATION: &[Special] = &[
    // Defences
    (
        "chaos damage t?a?k?e?n? ?does not bypass energy shield",
        |_| vec![flag("ChaosNotBypassEnergyShield")],
    ),
    (
        "(%d+)%% of chaos damage t?a?k?e?n? ?does not bypass energy shield",
        |c| vec![base("ChaosEnergyShieldBypass", -c.num(1))],
    ),
    (
        "chaos damage t?a?k?e?n? ?does not bypass energy shield while not on low life",
        |_| vec![flag("ChaosNotBypassEnergyShield").tag(no_cond(&["LowLife"]))],
    ),
    (
        "chaos damage t?a?k?e?n? ?does not bypass energy shield while not on low life or low mana",
        |_| vec![flag("ChaosNotBypassEnergyShield").tag(no_cond(&["LowLife", "LowMana"]))],
    ),
    (
        "chaos damage t?a?k?e?n? ?does not bypass energy shield while not on low mana",
        |_| vec![flag("ChaosNotBypassEnergyShield").tag(no_cond(&["LowMana"]))],
    ),
    ("chaos damage is taken from mana before life", |_| {
        vec![base("ChaosDamageTakenFromManaBeforeLife", 100.0)]
    }),
    (
        "(%d+)%% of physical damage is taken from mana before life",
        |c| vec![base("PhysicalDamageTakenFromManaBeforeLife", c.num(1))],
    ),
    ("minions take (%d+)%% increased damage", |c| {
        vec![minion(inc("DamageTaken", c.num(1)))]
    }),
    ("minions take (%d+)%% reduced damage", |c| {
        vec![minion(inc("DamageTaken", -c.num(1)))]
    }),
    (
        "you and your minions take (%d+)%% reduced reflected (%w+) damage",
        |c| {
            vec![
                inc(
                    &format!("{}ReflectedDamageTaken", title(c.text(2))),
                    -c.num(1),
                )
                .tag(global_unscalable()),
                minion(
                    inc(
                        &format!("{}ReflectedDamageTaken", title(c.text(2))),
                        -c.num(1),
                    )
                    .tag(global_unscalable()),
                ),
            ]
        },
    ),
    (
        "(%d+)%% reduced reflected damage taken during effect",
        |c| vec![inc("ReflectedDamageTaken", -c.num(1)).tag(global_unscalable())],
    ),
    (
        "you and your minions take (%d+)%% reduced reflected damage",
        |c| {
            vec![
                inc("ReflectedDamageTaken", -c.num(1)).tag(global_unscalable()),
                minion(inc("ReflectedDamageTaken", -c.num(1)).tag(global_unscalable())),
            ]
        },
    ),
    ("damage cannot be reflected", |_| {
        vec![more("ReflectedDamageTaken", -100.0).tag(global_unscalable())]
    }),
    ("immune to reflected damage", |_| {
        vec![more("ReflectedDamageTaken", -100.0).tag(global_unscalable())]
    }),
    (
        "cannot take reflected (%a+) damage if (%d+) (%a+) items are equipped",
        |c| {
            vec![
                more(&format!("{}ReflectedDamageTaken", title(c.text(1))), -100.0).tag(
                    mult_at_least(&format!("{}Item", title(c.text(3))), c.num(2)),
                ),
            ]
        },
    ),
    (
        "you have mind over matter while at maximum power charges",
        |_| {
            vec![
                text_list("Keystone", "Mind Over Matter")
                    .tag(stat_at_least_stat("PowerCharges", "PowerChargesMax")),
            ]
        },
    ),
    ("cannot evade enemy attacks", |_| vec![flag("CannotEvade")]),
    ("attacks cannot hit you", |_| vec![flag("AlwaysEvade")]),
    ("attacks against you always hit", |_| {
        vec![flag("CannotEvade")]
    }),
    ("cannot block", |_| {
        vec![flag("CannotBlockAttacks"), flag("CannotBlockSpells")]
    }),
    ("cannot block while you have no energy shield", |_| {
        vec![
            flag("CannotBlockAttacks").tag(not_cond("HaveEnergyShield")),
            flag("CannotBlockSpells").tag(not_cond("HaveEnergyShield")),
        ]
    }),
    ("cannot block attacks", |_| vec![flag("CannotBlockAttacks")]),
    ("cannot block attack damage", |_| {
        vec![flag("CannotBlockAttacks")]
    }),
    ("cannot block spells", |_| vec![flag("CannotBlockSpells")]),
    ("cannot block spell damage", |_| {
        vec![flag("CannotBlockSpells")]
    }),
    ("monsters cannot block your attacks", |_| {
        vec![enemy(flag("CannotBlockAttacks"))]
    }),
    (
        "damage t?a?k?e?n? from blocked hits cannot bypass energy shield",
        |_| vec![flag("BlockedDamageDoesntBypassES").tag(not_cond("EVBypass"))],
    ),
    (
        "damage t?a?k?e?n? from unblocked hits always bypasses energy shield",
        |_| vec![flag("UnblockedDamageDoesBypassES").tag(not_cond("EVBypass"))],
    ),
    ("recover (%d+) life when you block", |c| {
        vec![base("LifeOnBlock", c.num(1))]
    }),
    (
        "recover (%d+) energy shield when you block spell damage",
        |c| vec![base("EnergyShieldOnSpellBlock", c.num(1))],
    ),
    (
        "recover (%d+) energy shield when you suppress spell damage",
        |c| vec![base("EnergyShieldOnSuppress", c.num(1))],
    ),
    ("recover (%d+) life when you suppress spell damage", |c| {
        vec![base("LifeOnSuppress", c.num(1))]
    }),
    ("recover (%d+)%% of life when you block", |c| {
        vec![base("LifeOnBlock", 1.0).tag(percent_stat("Life", c.num(1)))]
    }),
    (
        "recover (%d+)%% of life when you block attack damage while wielding a staff",
        |c| {
            vec![
                base("LifeOnBlock", 1.0)
                    .tag(percent_stat("Life", c.num(1)))
                    .tag(cond("UsingStaff")),
            ]
        },
    ),
    ("recover (%d+)%% of your maximum mana when you block", |c| {
        vec![base("ManaOnBlock", 1.0).tag(percent_stat("Mana", c.num(1)))]
    }),
    ("recover (%d+)%% of energy shield when you block", |c| {
        vec![base("EnergyShieldOnBlock", 1.0).tag(percent_stat("EnergyShield", c.num(1)))]
    }),
    (
        "recover (%d+)%% of energy shield when you block spell damage while wielding a staff",
        |c| {
            vec![
                base("EnergyShieldOnSpellBlock", 1.0)
                    .tag(percent_stat("EnergyShield", c.num(1)))
                    .tag(cond("UsingStaff")),
            ]
        },
    ),
    (
        "replenishes energy shield by (%d+)%% of armour when you block",
        |c| vec![base("EnergyShieldOnBlock", 1.0).tag(percent_stat("Armour", c.num(1)))],
    ),
    (
        "recover energy shield equal to (%d+)%% of armour when you block",
        |c| vec![base("EnergyShieldOnBlock", 1.0).tag(percent_stat("Armour", c.num(1)))],
    ),
    (
        "recover energy shield equal to (%d+)%% of evasion rating when you block",
        |c| vec![base("EnergyShieldOnBlock", 1.0).tag(percent_stat("Evasion", c.num(1)))],
    ),
    (
        "(%d+)%% of damage taken while affected by clarity recouped as mana",
        |c| vec![base("ManaRecoup", c.num(1)).tag(cond("AffectedByClarity"))],
    ),
    (
        "(%d+)%% of damage taken while frozen recouped as life",
        |c| vec![base("LifeRecoup", c.num(1)).tag(cond("Frozen"))],
    ),
    ("recoup effects instead occur over 3 seconds", |_| {
        vec![flag("3SecondRecoup")]
    }),
    ("life recoup effects instead occur over 3 seconds", |_| {
        vec![flag("3SecondLifeRecoup")]
    }),
    ("recoup energy shield instead of life", |_| {
        vec![flag("EnergyShieldRecoupInsteadOfLife")]
    }),
    ("life recoup also recovers mana", |_| {
        vec![flag("AddLifeRecoupToManaRecoup")]
    }),
    (
        "damage taken recouped as (%a+) is also recouped as energy shield",
        |c| {
            vec![flag(&format!(
                "Add{}RecoupToEnergyShieldRecoup",
                title(c.text(1))
            ))]
        },
    ),
    (
        "([%d%.]+)%% of physical damage prevented from hits in the past (%d+) seconds is regenerated as life per second",
        |c| {
            vec![
                base(
                    "PhysicalDamageMitigatedLifePseudoRecoup",
                    c.num(1) * c.num(2),
                ),
                base("PhysicalDamageMitigatedLifePseudoRecoupDuration", c.num(2)),
            ]
        },
    ),
    (
        "([%d%.]+)%% of physical damage prevented from hits recently is regenerated as energy shield per second",
        |c| {
            vec![base(
                "PhysicalDamageMitigatedEnergyShieldPseudoRecoup",
                c.num(1) * 4.0,
            )]
        },
    ),
    (
        "([%d%.]+)%% of physical damage prevented recently is regenerated as energy shield per second if (%d+) (%a+) items are equipped",
        |c| {
            vec![
                base(
                    "PhysicalDamageMitigatedEnergyShieldPseudoRecoup",
                    c.num(1) * 4.0,
                )
                .tag(mult_at_least(
                    &format!("{}Item", title(c.text(3))),
                    c.num(2),
                )),
            ]
        },
    ),
    ("cannot leech or regenerate mana", |_| {
        vec![flag("NoManaRegen"), flag("CannotLeechMana")]
    }),
    ("right ring slot: you cannot regenerate mana", |_| {
        vec![flag("NoManaRegen").tag(slot_number(2))]
    }),
    ("y?o?u? ?cannot recharge energy shield", |_| {
        vec![flag("NoEnergyShieldRecharge")]
    }),
    ("you cannot regenerate energy shield", |_| {
        vec![flag("NoEnergyShieldRegen")]
    }),
    ("cannot recharge or regenerate energy shield", |_| {
        vec![flag("NoEnergyShieldRecharge"), flag("NoEnergyShieldRegen")]
    }),
    (
        "left ring slot: you cannot recharge or regenerate energy shield",
        |_| {
            vec![
                flag("NoEnergyShieldRecharge").tag(slot_number(1)),
                flag("NoEnergyShieldRegen").tag(slot_number(1)),
            ]
        },
    ),
    ("cannot gain energy shield", |_| {
        vec![flag("CannotGainEnergyShield")]
    }),
    ("cannot gain life", |_| vec![flag("CannotGainLife")]),
    ("cannot gain mana", |_| vec![flag("CannotGainMana")]),
    ("cannot recover life other than from leech", |_| {
        vec![flag("CannotRecoverLifeOutsideLeech"), flag("NoLifeRegen")]
    }),
    (
        "cannot gain energy shield during f?l?a?s?k? ?effect",
        |_| vec![flag("CannotGainEnergyShield").tag(cond("UsingFlask"))],
    ),
    ("cannot gain life during f?l?a?s?k? ?effect", |_| {
        vec![flag("CannotGainLife").tag(cond("UsingFlask"))]
    }),
    ("cannot gain mana during f?l?a?s?k? ?effect", |_| {
        vec![flag("CannotGainMana").tag(cond("UsingFlask"))]
    }),
    (
        "life that would be lost by taking damage is instead reserved",
        |_| vec![flag("DamageInsteadReservesLife")],
    ),
    ("you have no armour or energy shield", |_| {
        vec![more("Armour", -100.0), more("EnergyShield", -100.0)]
    }),
    ("you have no armour or maximum energy shield", |_| {
        vec![more("Armour", -100.0), more("EnergyShield", -100.0)]
    }),
    ("defences are zero", |_| {
        vec![
            more("Armour", -100.0),
            more("EnergyShield", -100.0),
            more("Evasion", -100.0),
            more("Ward", -100.0),
        ]
    }),
    ("you have no intelligence", |_| vec![more("Int", -100.0)]),
    ("you have no dexterity", |_| vec![more("Dex", -100.0)]),
    ("you have no strength", |_| vec![more("Str", -100.0)]),
    ("physical damage reduction is zero", |_| {
        vec![
            over("PhysicalDamageReduction", 0.0),
            flag("ArmourDoesNotApplyToPhysicalDamageTaken"),
        ]
    }),
    ("elemental resistances are zero", |_| {
        vec![
            over("FireResist", 0.0),
            over("ColdResist", 0.0),
            over("LightningResist", 0.0),
        ]
    }),
    ("chaos resistance is zero", |_| {
        vec![over("ChaosResist", 0.0)]
    }),
    ("nearby enemies' chaos resistance is (%d+)", |c| {
        vec![enemy(over("ChaosResist", c.num(1)))]
    }),
    ("your maximum resistances are (%d+)%%", |c| {
        vec![
            over("FireResistMax", c.num(1)),
            over("ColdResistMax", c.num(1)),
            over("LightningResistMax", c.num(1)),
            over("ChaosResistMax", c.num(1)),
        ]
    }),
    ("fire resistance is (%d+)%%", |c| {
        vec![over("FireResist", c.num(1))]
    }),
    ("cold resistance is (%d+)%%", |c| {
        vec![over("ColdResist", c.num(1))]
    }),
    ("lightning resistance is (%d+)%%", |c| {
        vec![over("LightningResist", c.num(1))]
    }),
    (
        "elemental resistances are capped by your highest maximum elemental resistance instead",
        |_| vec![flag("ElementalResistMaxIsHighestResistMax")],
    ),
    (
        "nearby enemies have (%d+)%% increased fire and cold resistances",
        |c| {
            vec![
                enemy(inc("FireResist", c.num(1))),
                enemy(inc("ColdResist", c.num(1))),
            ]
        },
    ),
    (
        "nearby enemies are blinded while physical aegis is not depleted",
        |_| vec![enemy(flag("Condition:Blinded")).tag(not_cond("PhysicalAegisDepleted"))],
    ),
    (
        "maximum energy shield is increased by chance to block spell damage",
        |_| vec![flag("EnergyShieldIncreasedByChanceToBlockSpellDamage")],
    ),
    (
        "maximum energy shield is increased by chaos resistance",
        |_| vec![flag("EnergyShieldIncreasedByChaosResistance")],
    ),
    ("armour is increased by uncapped fire resistance", |_| {
        vec![flag("ArmourIncreasedByUncappedFireRes")]
    }),
    ("armour is increased by overcapped fire resistance", |_| {
        vec![flag("ArmourIncreasedByOvercappedFireRes")]
    }),
    (
        "minion life is increased by t?h?e?i?r? ?overcapped fire resistance",
        |_| {
            vec![minion(
                inc("Life", 1.0).tag(per_stat("FireResistOverCap").div(1.0)),
            )]
        },
    ),
    (
        "totem life is increased by t?h?e?i?r? ?overcapped fire resistance",
        |_| vec![inc("TotemLife", 1.0).tag(per_stat("TotemFireResistOverCap").div(1.0))],
    ),
    (
        "evasion rating is increased by uncapped cold resistance",
        |_| vec![flag("EvasionRatingIncreasedByUncappedColdRes")],
    ),
    (
        "evasion rating is increased by overcapped cold resistance",
        |_| vec![flag("EvasionRatingIncreasedByOvercappedColdRes")],
    ),
    ("reflects (%d+) physical damage to melee attackers", |_| {
        Vec::new()
    }),
    ("ignore all movement penalties from armour", |_| {
        vec![flag("Condition:IgnoreMovementPenalties")]
    }),
    ("gain armour equal to your reserved mana", |_| {
        vec![base("Armour", 1.0).tag(per_stat("ManaReserved").div(1.0))]
    }),
    (
        "gain ward instead of (%d+)%% of armour and evasion rating from equipped body armour",
        |c| {
            vec![
                flag("ConvertBodyArmourArmourEvasionToWard"),
                base("BodyArmourArmourEvasionToWardPercent", c.num(1)),
            ]
        },
    ),
    ("(%d+)%% increased armour per (%d+) reserved mana", |c| {
        vec![inc("Armour", c.num(1)).tag(per_stat("ManaReserved").div(c.num(2)))]
    }),
    ("cannot be stunned", |_| vec![flag("StunImmune")]),
    ("(%d+)%% of cold damage taken as lightning", |c| {
        vec![base("ColdDamageTakenAsLightning", c.num(1))]
    }),
    ("(%d+)%% of fire damage taken as lightning", |c| {
        vec![base("FireDamageTakenAsLightning", c.num(1))]
    }),
    (
        "(%d+)%% of fire and lightning damage from hits taken as cold damage during effect",
        |c| {
            vec![
                base("FireDamageFromHitsTakenAsCold", c.num(1)).tag(cond("UsingFlask")),
                base("LightningDamageFromHitsTakenAsCold", c.num(1)).tag(cond("UsingFlask")),
            ]
        },
    ),
    (
        "(%d+)%% of (%a+) and (%a+) damage from hits taken as (%a+) damage",
        |c| {
            [2, 3]
                .iter()
                .map(|&from| {
                    base(
                        &format!(
                            "{}DamageFromHitsTakenAs{}",
                            title(c.text(from)),
                            title(c.text(4))
                        ),
                        c.num(1),
                    )
                })
                .collect()
        },
    ),
];
