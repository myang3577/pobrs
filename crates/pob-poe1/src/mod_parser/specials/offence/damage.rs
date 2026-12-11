//! Damage that depends on pools and costs, and damage types that are not dealt.

use pob_core::mod_db::{KeywordFlags as KF, Mod, ModFlags as MF};

use crate::mod_parser::modifier::{ModFields, aura, base, flag, inc, more};
use crate::mod_parser::scan::Captures;
use crate::mod_parser::skill_type::{
    ATTACK, CHANNEL, COLD, FIRE, LIGHTNING, REMOTE_MINED, SPELL, SUMMONS_TOTEM, TRAPPED, TRAVEL,
};
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::deal_only;
use crate::mod_parser::tag::{
    TagFields, any_cond, any_skill_type, cond, mult, not_cond, not_skill_type, per_stat,
    percent_stat, skill, skill_type, skills, stat_at_least, stat_at_least_stat,
};

pub(super) static DAMAGE: &[Special] = &[
    ("deal no physical damage", |_| vec![flag("DealNoPhysical")]),
    ("deal no cold damage", |_| vec![flag("DealNoCold")]),
    ("deal no fire damage", |_| vec![flag("DealNoFire")]),
    ("deal no lightning damage", |_| {
        vec![flag("DealNoLightning")]
    }),
    ("deal no elemental damage", |_| {
        vec![
            flag("DealNoLightning"),
            flag("DealNoCold"),
            flag("DealNoFire"),
        ]
    }),
    ("deal no chaos damage", |_| vec![flag("DealNoChaos")]),
    ("deal no damage", |_| vec![flag("DealNoDamage")]),
    ("you can't deal damage with skills yourself", |_| {
        vec![
            flag("DealNoDamage")
                .tag([
                    not_skill_type(SUMMONS_TOTEM),
                    not_skill_type(REMOTE_MINED),
                    not_skill_type(TRAPPED),
                ])
                .tag(not_cond("usedByMirage")),
        ]
    }),
    ("deal no non%-elemental damage", |_| {
        vec![flag("DealNoPhysical"), flag("DealNoChaos")]
    }),
    ("deal no non%-(%a+) damage", |c| deal_only(c.text(1), false)),
    ("cannot deal non%-(%a+) damage", |c| {
        deal_only(c.text(1), false)
    }),
    ("deal no physical or elemental damage", |_| {
        vec![
            flag("DealNoPhysical"),
            flag("DealNoCold"),
            flag("DealNoFire"),
            flag("DealNoLightning"),
        ]
    }),
    ("deal no damage when not on low life", |_| {
        vec![flag("DealNoDamage").tag(not_cond("LowLife"))]
    }),
    ("spell skills deal no damage", |_| {
        vec![flag("DealNoDamage").tag(skill_type(SPELL))]
    }),
    (
        "when you cast a spell, sacrifice all mana to gain added maximum lightning damage equal to (%d+)%% of sacrificed mana for 4 seconds",
        |c| {
            vec![
                flag("Condition:HaveManaStorm"),
                base("LightningMax", 1.0)
                    .tag(percent_stat("ManaUnreserved", c.num(1)))
                    .tag(cond("SacrificeManaForLightning")),
            ]
        },
    ),
    (
        "attacks with this weapon have added maximum lightning damage equal to (%d+)%% of your energy shield",
        lightning_from_energy_shield,
    ),
    (
        "attacks with this weapon have added maximum lightning damage equal to (%d+)%% of your maximum energy shield",
        lightning_from_energy_shield,
    ),
    (
        "attacks with this weapon have added fire damage equal to (%d+)%% of player's maximum life",
        |c| {
            vec![
                base("FireMin", 1.0)
                    .tag(percent_stat("Life", c.num(1)).actor("parent"))
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
                base("FireMax", 1.0)
                    .tag(percent_stat("Life", c.num(1)).actor("parent"))
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    (
        "adds (%d+)%% of your maximum energy shield as cold damage to attacks with this weapon",
        |c| {
            vec![
                base("ColdMin", 1.0)
                    .tag(percent_stat("EnergyShield", c.num(1)))
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
                base("ColdMax", 1.0)
                    .tag(percent_stat("EnergyShield", c.num(1)))
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    (
        "attacks with this weapon have added maximum lightning damage equal to (%d+)%% of player'?s? maximum energy shield",
        |c| {
            vec![
                base("LightningMax", 1.0)
                    .tag(percent_stat("EnergyShield", c.num(1)).actor("parent"))
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    (
        "adds (%d+)%% of your maximum mana as fire damage to attacks with this weapon",
        |c| {
            vec![
                base("FireMin", 1.0)
                    .tag(percent_stat("Mana", c.num(1)))
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
                base("FireMax", 1.0)
                    .tag(percent_stat("Mana", c.num(1)))
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    ("gain added chaos damage equal to (%d+)%% of ward", |c| {
        vec![
            base("ChaosMin", 1.0).tag(percent_stat("Ward", c.num(1))),
            base("ChaosMax", 1.0).tag(percent_stat("Ward", c.num(1))),
        ]
    }),
    (
        "while you have unbroken ward, your next non%-channelling attack you use yourself breaks your ward to gain added cold damage equal to (%d+)%% of ward",
        cold_from_broken_ward,
    ),
    (
        "spells deal added chaos damage equal to (%d+)%% of your maximum life",
        |c| {
            vec![
                base("ChaosMin", 1.0)
                    .tag(percent_stat("Life", c.num(1)))
                    .tag(skill_type(SPELL)),
                base("ChaosMax", 1.0)
                    .tag(percent_stat("Life", c.num(1)))
                    .tag(skill_type(SPELL)),
            ]
        },
    ),
    (
        "you gain added cold damage instead of added damage of other types if dexterity exceeds both other attributes",
        |_| vec![flag("AllAddedDamageAsCold").tag(cond("DexSingleHighestAttribute"))],
    ),
    (
        "you gain added lightn?ing damage instead of added damage of other types if intelligence exceeds both other attributes",
        |_| vec![flag("AllAddedDamageAsLightning").tag(cond("IntSingleHighestAttribute"))],
    ),
    (
        "elemental hit's added damage cannot be replaced this way",
        |_| Vec::new(),
    ),
    (
        "attack skills have added lightning damage equal to (%d+)%% of maximum mana",
        |c| {
            vec![
                base("LightningMin", 1.0)
                    .flags(MF::ATTACK)
                    .tag(percent_stat("Mana", c.num(1))),
                base("LightningMax", 1.0)
                    .flags(MF::ATTACK)
                    .tag(percent_stat("Mana", c.num(1))),
            ]
        },
    ),
    (
        "arc and crackling lance gains added cold damage equal to (%d+)%% of mana cost, if mana cost is not higher than the maximum you could spend",
        |c| {
            vec![
                base("ColdMin", 1.0)
                    .tag(percent_stat("ManaCost", c.num(1)).floor())
                    .tag(stat_at_least_stat("ManaCostPayablePool", "ManaCost"))
                    .tag(skills(&["Arc", "Crackling Lance"])),
                base("ColdMax", 1.0)
                    .tag(percent_stat("ManaCost", c.num(1)).floor())
                    .tag(stat_at_least_stat("ManaCostPayablePool", "ManaCost"))
                    .tag(skills(&["Arc", "Crackling Lance"])),
            ]
        },
    ),
    (
        "forbidden rite and dark pact gains added chaos damage equal to (%d+)%% of mana cost, if mana cost is not higher than the maximum you could spend",
        |c| {
            vec![
                base("ChaosMin", 1.0)
                    .tag(percent_stat("ManaCost", c.num(1)).floor())
                    .tag(stat_at_least_stat("ManaCostPayablePool", "ManaCost"))
                    .tag(skills(&["Forbidden Rite", "Dark Bargain"])),
                base("ChaosMax", 1.0)
                    .tag(percent_stat("ManaCost", c.num(1)).floor())
                    .tag(stat_at_least_stat("ManaCostPayablePool", "ManaCost"))
                    .tag(skills(&["Forbidden Rite", "Dark Bargain"])),
            ]
        },
    ),
    (
        "skills gain added chaos damage equal to (%d+)%% of mana cost, if mana cost is not higher than the maximum you could spend",
        |c| {
            vec![
                base("ChaosMin", 1.0)
                    .tag(percent_stat("ManaCost", c.num(1)).floor())
                    .tag(stat_at_least_stat("ManaCostPayablePool", "ManaCost")),
                base("ChaosMax", 1.0)
                    .tag(percent_stat("ManaCost", c.num(1)).floor())
                    .tag(stat_at_least_stat("ManaCostPayablePool", "ManaCost")),
            ]
        },
    ),
    ("elemental skills deal triple damage", |_| {
        vec![base("TripleDamageChance", 100.0).tag(any_skill_type(&[COLD, FIRE, LIGHTNING]))]
    }),
    ("deal triple damage with elemental skills", |_| {
        vec![base("TripleDamageChance", 100.0).tag(any_skill_type(&[COLD, FIRE, LIGHTNING]))]
    }),
    (
        "(%d+)%% chance to deal double damage with attacks if attack time is longer than 1 second",
        |c| vec![base("DoubleDamageChance", c.num(1)).tag(cond("OneSecondAttackTime"))],
    ),
    (
        "you and allies within ([%d%.]+) metres deal (%d+) to (%d+) additional cold damage",
        |c| {
            vec![
                aura(base("ColdMin", c.num(2))),
                aura(base("ColdMax", c.num(3))),
            ]
        },
    ),
    (
        "skills that cost life have (%d+)%% chance to deal double damage",
        |c| vec![base("DoubleDamageChance", c.num(1)).tag(stat_at_least("LifeCost", 1.0))],
    ),
    (
        "final repeat of attack skills deals (%d+)%% more damage",
        |c| vec![more("RepeatFinalDamage", c.num(1)).keywords(KF::ATTACK)],
    ),
    (
        "non%-travel attack skills repeat an additional time",
        |_| {
            vec![
                base("RepeatCount", 1.0)
                    .keywords(KF::ATTACK)
                    .tag(not_skill_type(TRAVEL))
                    .tag(any_cond(&["averageRepeat", "alwaysFinalRepeat"])),
            ]
        },
    ),
    (
        "viper strike and pestilent strike deal (%d+)%% increased attack damage per frenzy charge",
        |c| {
            vec![
                inc("Damage", c.num(1))
                    .flags(MF::ATTACK)
                    .tag(mult("FrenzyCharge"))
                    .tag(skills(&["Viper Strike", "Pestilent Strike"])),
            ]
        },
    ),
    (
        "shield charge and chain hook have (%d+)%% increased attack speed per (%d+) rampage kills",
        |c| {
            vec![
                inc("Speed", c.num(1))
                    .flags(MF::ATTACK)
                    .tag(
                        mult("Rampage")
                            .div(c.num(2))
                            .limit(1000.0 / c.num(2))
                            .limit_total(),
                    )
                    .tag(skills(&["Shield Charge", "Chain Hook"])),
            ]
        },
    ),
    (
        "tectonic slam and infernal blow deal (%d+)%% increased attack damage per (%d+) armour",
        |c| {
            vec![
                inc("Damage", c.num(1))
                    .flags(MF::ATTACK)
                    .tag(per_stat("Armour").div(c.num(2)))
                    .tag(skills(&["Tectonic Slam", "Infernal Blow"])),
            ]
        },
    ),
    ("frozen sweep deals (%d+)%% less damage", |c| {
        vec![more("Damage", -c.num(1)).tag(skill("Frozen Sweep"))]
    }),
    (
        "ice trap and lightning trap damage penetrates (%d+)%% of enemy elemental resistances",
        |c| {
            vec![
                base("LightningPenetration", c.num(1)).tag(skills(&["Ice Trap", "Lightning Trap"])),
                base("ColdPenetration", c.num(1)).tag(skills(&["Ice Trap", "Lightning Trap"])),
                base("FirePenetration", c.num(1)).tag(skills(&["Ice Trap", "Lightning Trap"])),
            ]
        },
    ),
    (
        "volatile dead and cremation penetrate (%d+)%% fire resistance per (%d+) dexterity",
        |c| {
            vec![
                base("FirePenetration", c.num(1))
                    .tag(per_stat("Dex").div(c.num(2)))
                    .tag(skills(&["Volatile Dead", "Cremation"])),
            ]
        },
    ),
];

fn lightning_from_energy_shield(c: &Captures) -> Vec<Mod> {
    vec![
        base("LightningMax", 1.0)
            .tag(percent_stat("EnergyShield", c.num(1)))
            .tag(cond("{Hand}Attack"))
            .tag(skill_type(ATTACK)),
    ]
}

fn cold_from_broken_ward(c: &Captures) -> Vec<Mod> {
    let added = |name| {
        base(name, 1.0).tag([
            percent_stat("Ward", c.num(1)),
            not_skill_type(CHANNEL),
            skill_type(ATTACK),
            not_cond("WardNotBreak"),
            cond("UnbrokenWard"),
        ])
    };
    vec![added("ColdMin"), added("ColdMax")]
}
