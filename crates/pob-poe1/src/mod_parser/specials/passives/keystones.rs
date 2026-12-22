//! Stat lines of keystones.

use pob_core::mod_db::{KeywordFlags as KF, ModFlags as MF, ModValue};

use crate::mod_parser::modifier::{ModFields, base, enemy, flag, inc, list, minion, more, over};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    TagFields, any_cond, cond, not_cond, not_skill_type, per_stat, percent_stat, skill_type, skills,
};
use crate::mod_parser::text::title;

pub(super) static KEYSTONES: &[Special] = &[
    (
        "(%d+) rage regenerated for every (%d+) mana regeneration per second",
        |c| {
            vec![
                base("RageRegen", c.num(1)).tag(per_stat("ManaRegen").div(c.num(2))),
                flag("Condition:CanGainRage"),
            ]
        },
    ),
    ("(%w+) recovery from regeneration is not applied", |c| {
        vec![flag(&format!("UnaffectedBy{}Regen", title(c.text(1))))]
    }),
    (
        "(%d+)%% less damage taken for every (%d+)%% life recovery per second from leech",
        |c| {
            vec![
                more("DamageTaken", -c.num(1))
                    .tag(per_stat("MaxLifeLeechRatePercent").div(c.num(2))),
            ]
        },
    ),
    (
        "(%w+) recovery from non%-instant leech is not applied",
        |c| {
            vec![flag(&format!(
                "UnaffectedByNonInstant{}Leech",
                title(c.text(1))
            ))]
        },
    ),
    (
        "(%d+)%% additional physical damage reduction for every (%d+)%% life recovery per second from leech",
        |c| {
            vec![
                base("PhysicalDamageReduction", c.num(1))
                    .tag(per_stat("MaxLifeLeechRatePercent").div(c.num(2)))
                    .tag(cond("Leeching")),
            ]
        },
    ),
    (
        "modifiers to chance to suppress spell damage instead apply to chance to dodge spell hits at 50%% of their value",
        |_| {
            vec![
                flag("ConvertSpellSuppressionToSpellDodge"),
                over("SpellSuppressionChance", 0.0),
            ]
        },
    ),
    (
        "chance to evade hits is based off of (%d+)%% of your ward instead of your evasion rating",
        |c| {
            vec![
                flag("EvadeChanceBasedOnWard"),
                over("EvadeChanceBasedOnWardPercent", c.num(1)),
            ]
        },
    ),
    (
        "physical damage reduction from hits is based off of (%d+)%% of your ward instead of your armour",
        |c| {
            vec![
                flag("PhysicalReductionBasedOnWard"),
                over("PhysicalReductionBasedOnWardPercent", c.num(1)),
            ]
        },
    ),
    ("maximum chance to dodge spell hits is (%d+)%%", |c| {
        vec![over("SpellDodgeChanceMax", c.num(1))]
    }),
    ("dexterity provides no bonus to evasion rating", |_| {
        vec![flag("NoDexBonusToEvasion")]
    }),
    (
        "dexterity provides no inherent bonus to evasion rating",
        |_| vec![flag("NoDexBonusToEvasion")],
    ),
    (
        "strength's damage bonus applies to all spell damage as well",
        |_| vec![flag("IronWill")],
    ),
    ("your hits can't be evaded", |_| {
        vec![flag("CannotBeEvaded")]
    }),
    (
        "your melee hits can't be evaded while wielding a sword",
        |_| {
            vec![
                flag("CannotBeEvaded")
                    .flags(MF::MELEE | MF::HIT)
                    .tag(cond("UsingSword")),
            ]
        },
    ),
    ("minion hits can't be evaded", |_| {
        vec![minion(flag("CannotBeEvaded"))]
    }),
    ("never deal critical strikes", |_| {
        vec![flag("NeverCrit"), flag("Condition:NeverCrit")]
    }),
    ("minions never deal critical strikes", |_| {
        vec![
            minion(flag("NeverCrit")),
            minion(flag("Condition:NeverCrit")),
        ]
    }),
    ("never deal critical strikes with spells", |_| {
        vec![
            flag("NeverCrit").flags(MF::SPELL),
            flag("Condition:NeverCrit").flags(MF::SPELL),
        ]
    }),
    ("never deal critical strikes with attacks", |_| {
        vec![
            flag("NeverCrit").flags(MF::ATTACK),
            flag("Condition:NeverCrit").flags(MF::ATTACK),
        ]
    }),
    ("cannot deal critical strikes", |_| {
        vec![flag("NeverCrit"), flag("Condition:NeverCrit")]
    }),
    ("cannot deal critical strikes with spells", |_| {
        vec![
            flag("NeverCrit").flags(MF::SPELL),
            flag("Condition:NeverCrit").flags(MF::SPELL),
        ]
    }),
    ("cannot deal critical strikes with attacks", |_| {
        vec![
            flag("NeverCrit").flags(MF::ATTACK),
            flag("Condition:NeverCrit").flags(MF::ATTACK),
        ]
    }),
    ("no critical strike multiplier", |_| {
        vec![flag("NoCritMultiplier")]
    }),
    (
        "ailments never count as being from critical strikes",
        |_| vec![flag("AilmentsAreNeverFromCrit")],
    ),
    (
        "the increase to physical damage from strength applies to projectile attacks as well as melee attacks",
        |_| vec![flag("IronGrip")],
    ),
    (
        "strength%'s damage bonus applies to projectile attack damage as well as melee damage",
        |_| vec![flag("IronGrip")],
    ),
    (
        "converts all evasion rating to armour%. dexterity provides no bonus to evasion rating",
        |_| vec![flag("NoDexBonusToEvasion"), flag("IronReflexes")],
    ),
    (
        "30%% chance to dodge attack hits%. 50%% less armour, 30%% less energy shield, 30%% less chance to block spell and attack damage",
        |_| {
            vec![
                base("AttackDodgeChance", 30.0),
                more("Armour", -50.0),
                more("EnergyShield", -30.0),
                more("BlockChance", -30.0),
                more("SpellBlockChance", -30.0),
            ]
        },
    ),
    ("(%d+)%% increased blind effect", |c| {
        vec![enemy(inc("BlindEffect", c.num(1)))]
    }),
    (
        "(%d+)%% increased effect of blind from melee weapons",
        |c| vec![enemy(inc("BlindEffect", c.num(1)))],
    ),
    ("blind enemies on hit", |_| {
        vec![enemy(flag("Condition:Blinded")).tag(cond("HitRecently"))]
    }),
    (
        "%+(%d+)%% chance to block spell damage for each (%d+)%% overcapped chance to block attack damage",
        |c| {
            vec![
                base("SpellBlockChance", c.num(1))
                    .tag(per_stat("BlockChanceOverCap").div(c.num(2))),
            ]
        },
    ),
    ("maximum life becomes 1, immune to chaos damage", |_| {
        vec![flag("ChaosInoculation"), more("ChaosDamageTaken", -100.0)]
    }),
    (
        "life regeneration is applied to energy shield instead",
        |_| vec![flag("ZealotsOath")],
    ),
    ("life leeched per second is doubled", |_| {
        vec![more("LifeLeechRate", 100.0)]
    }),
    ("life regeneration has no effect", |_| {
        vec![flag("NoLifeRegen")]
    }),
    ("energy shield recharge instead applies to life", |_| {
        vec![flag("EnergyShieldRechargeAppliesToLife")]
    }),
    (
        "blade vortex and blade blast deal no non%-physical damage",
        |_| {
            vec![
                flag("DealNoLightning").tag(skills(&["Blade Vortex", "Blade Blast"])),
                flag("DealNoCold").tag(skills(&["Blade Vortex", "Blade Blast"])),
                flag("DealNoFire").tag(skills(&["Blade Vortex", "Blade Blast"])),
                flag("DealNoChaos").tag(skills(&["Blade Vortex", "Blade Blast"])),
            ]
        },
    ),
    (
        "(%d+)%% of physical, cold and lightning damage converted to fire damage",
        |c| {
            vec![
                base("PhysicalDamageConvertToFire", c.num(1)),
                base("LightningDamageConvertToFire", c.num(1)),
                base("ColdDamageConvertToFire", c.num(1)),
            ]
        },
    ),
    ("all elemental damage converted to chaos damage", |_| {
        vec![
            base("ColdDamageConvertToChaos", 100.0),
            base("FireDamageConvertToChaos", 100.0),
            base("LightningDamageConvertToChaos", 100.0),
        ]
    }),
    (
        "removes all mana%. spend life instead of mana for skills",
        |_| vec![more("Mana", -100.0), flag("CostLifeInsteadOfMana")],
    ),
    ("removes all mana", |_| vec![more("Mana", -100.0)]),
    ("removes all energy shield", |_| {
        vec![more("EnergyShield", -100.0)]
    }),
    ("skills cost life instead of mana", |_| {
        vec![flag("CostLifeInsteadOfMana")]
    }),
    ("skills reserve life instead of mana", |_| {
        vec![flag("BloodMagicReserved")]
    }),
    (
        "your skills that throw mines reserve life instead of mana",
        |_| vec![flag("BloodMagicReserved").keywords(KF::MINE)],
    ),
    ("curse skills cost life instead of mana", |_| {
        vec![flag("CostLifeInsteadOfMana").keywords(KF::CURSE)]
    }),
    ("curse aura skills reserve life instead of mana", |_| {
        vec![
            flag("BloodMagicReserved")
                .keywords(KF::CURSE)
                .tag(skill_type("Aura")),
        ]
    }),
    (
        "your travel skills critically strike once every 3 uses",
        |_| vec![flag("Every3UseCrit").tag(skill_type("Travel"))],
    ),
    (
        "every second time you cast each spell, gain mana equal to its upfront cost",
        |_| {
            vec![
                flag("Every2UseManaCostRefund")
                    .tag(skill_type("Spell"))
                    .tag([
                        not_skill_type("HasReservation"),
                        not_skill_type("Duration"),
                        not_skill_type("Channel"),
                    ]),
            ]
        },
    ),
    (
        "every fourth time you cast each spell, damage of its hits is lucky",
        |_| {
            vec![base("LuckyHitsChance", 25.0).tag(skill_type("Spell")).tag([
                not_skill_type("HasReservation"),
                not_skill_type("Duration"),
                not_skill_type("Channel"),
            ])]
        },
    ),
    (
        "every sixth time you cast each spell, all hits are critically strikes these effects do not apply to reservation, duration or channelling spells",
        |_| {
            vec![flag("Every6UseCrit").tag(skill_type("Spell")).tag([
                not_skill_type("HasReservation"),
                not_skill_type("Duration"),
                not_skill_type("Channel"),
            ])]
        },
    ),
    (
        "non%-aura skills cost no mana or life while focus?sed",
        |_| {
            vec![
                more("ManaCost", -100.0)
                    .tag(cond("Focused"))
                    .tag(not_skill_type("Aura")),
                more("LifeCost", -100.0)
                    .tag(cond("Focused"))
                    .tag(not_skill_type("Aura")),
            ]
        },
    ),
    ("spend life instead of mana for effects of skills", |_| {
        Vec::new()
    }),
    ("skills cost %+(%d+) rage", |c| {
        vec![base("RageCostBase", c.num(1))]
    }),
    ("warcries cost %+(%d+)%% of life", |c| {
        vec![
            base("LifeCostBase", 1.0)
                .keywords(KF::WARCRY)
                .tag(percent_stat("Life", c.num(1)).floor()),
        ]
    }),
    (
        "vaal skills used during effect have (%d+)%% reduced soul gain prevention duration",
        |c| {
            vec![
                inc("SoulGainPreventionDuration", -c.num(1))
                    .tag(cond("UsingFlask"))
                    .tag(skill_type("Vaal")),
            ]
        },
    ),
    (
        "vaal volcanic fissure and vaal molten strike have (%d+)%% reduced soul gain prevention duration",
        |c| {
            vec![
                inc("SoulGainPreventionDuration", -c.num(1))
                    .tag(skills(&["Volcanic Fissure", "Molten Strike"]))
                    .tag(skill_type("Vaal")),
            ]
        },
    ),
    ("vaal skills can store %+(%d+) uses?", |c| {
        vec![base("AdditionalUses", c.num(1)).tag(skill_type("Vaal"))]
    }),
    (
        "vaal attack skills cost rage instead of requiring souls to use",
        |_| {
            vec![
                flag("CostRageInsteadOfSouls")
                    .flags(MF::ATTACK)
                    .tag(skill_type("Vaal")),
            ]
        },
    ),
    (
        "vaal attack skills you use yourself cost rage instead of requiring souls",
        |_| {
            vec![
                flag("CostRageInsteadOfSouls")
                    .flags(MF::ATTACK)
                    .tag(skill_type("Vaal")),
            ]
        },
    ),
    ("you cannot gain rage during soul gain prevention", |_| {
        vec![more("RageRegen", -100.0).tag(cond("SoulGainPrevention"))]
    }),
    (
        "hits that deal elemental damage remove exposure to those elements and inflict exposure to other elements exposure inflicted this way applies (%-%d+)%% to resistances",
        |c| {
            vec![
                flag("ElementalEquilibrium"),
                enemy(
                    base("FireExposure", c.num(1))
                        .tag(any_cond(&["HitByColdDamage", "HitByLightningDamage"])),
                ),
                enemy(
                    base("ColdExposure", c.num(1))
                        .tag(any_cond(&["HitByFireDamage", "HitByLightningDamage"])),
                ),
                enemy(
                    base("LightningExposure", c.num(1))
                        .tag(any_cond(&["HitByFireDamage", "HitByColdDamage"])),
                ),
            ]
        },
    ),
    (
        "enemies you hit with elemental damage temporarily get (%+%d+)%% resistance to those elements and (%-%d+)%% resistance to other elements",
        |c| {
            vec![
                flag("ElementalEquilibrium"),
                flag("ElementalEquilibriumLegacy"),
                enemy(base("FireResist", c.num(1)).tag(cond("HitByFireDamage"))),
                enemy(base("FireResist", c.num(2)).tag([
                    not_cond("HitByFireDamage"),
                    any_cond(&["HitByColdDamage", "HitByLightningDamage"]),
                ])),
                enemy(base("ColdResist", c.num(1)).tag(cond("HitByColdDamage"))),
                enemy(base("ColdResist", c.num(2)).tag([
                    not_cond("HitByColdDamage"),
                    any_cond(&["HitByFireDamage", "HitByLightningDamage"]),
                ])),
                enemy(base("LightningResist", c.num(1)).tag(cond("HitByLightningDamage"))),
                enemy(base("LightningResist", c.num(2)).tag([
                    not_cond("HitByLightningDamage"),
                    any_cond(&["HitByFireDamage", "HitByColdDamage"]),
                ])),
            ]
        },
    ),
    (
        "projectile attack hits deal up to 30%% more damage to targets at the start of their movement, dealing less damage to targets as the projectile travels farther",
        |_| vec![flag("PointBlank")],
    ),
    ("leech energy shield instead of life", |_| {
        vec![flag("GhostReaver")]
    }),
    (
        "minions explode when reduced to low life, dealing 33%% of their maximum life as fire damage to surrounding enemies",
        |_| {
            vec![list(
                "ExtraMinionSkill",
                &[("skillId", ModValue::from("MinionInstability"))],
            )]
        },
    ),
    (
        "minions explode when reduced to low life, dealing 33%% of their life as fire damage to surrounding enemies",
        |_| {
            vec![list(
                "ExtraMinionSkill",
                &[("skillId", ModValue::from("MinionInstability"))],
            )]
        },
    ),
    (
        "all bonuses from an equipped shield apply to your minions instead of you",
        |_| Vec::new(),
    ),
];
