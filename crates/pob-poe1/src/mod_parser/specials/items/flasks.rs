//! Flasks and tinctures.

use pob_core::mod_db::ModValue;

use crate::mod_parser::modifier::{
    ModFields, aura, base, enemy, flag, inc, list, max, more, text_list,
};
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::beast_presence;
use crate::mod_parser::tag::{
    TagFields, cond, enemy_cond, not_cond, per_stat, percent_stat, skills, stat_at_least_stat,
    stat_at_most_stat,
};

pub(super) static FLASKS: &[Special] = &[
    // Flasks
    ("flasks do not apply to you", |_| {
        vec![flag("FlasksDoNotApplyToPlayer")]
    }),
    ("flasks apply to your zombies and spectres", |_| {
        vec![flag("FlasksApplyToMinion").tag(skills(&["Raise Zombie", "Raise Spectre"]))]
    }),
    ("flasks apply to your raised zombies and spectres", |_| {
        vec![flag("FlasksApplyToMinion").tag(skills(&["Raise Zombie", "Raise Spectre"]))]
    }),
    (
        "flasks you use apply to your raised zombies and spectres",
        |_| vec![flag("FlasksApplyToMinion").tag(skills(&["Raise Zombie", "Raise Spectre"]))],
    ),
    ("your minions use your flasks when summoned", |_| {
        vec![flag("FlasksApplyToMinion")]
    }),
    (
        "recover an additional (%d+)%% of flask's life recovery amount over 10 seconds if used while not on full life",
        |c| vec![base("FlaskAdditionalLifeRecovery", c.num(1))],
    ),
    ("creates a smoke cloud on use", |_| Vec::new()),
    ("creates chilled ground on use", |_| Vec::new()),
    ("creates consecrated ground on use", |_| Vec::new()),
    ("removes bleeding on use", |_| Vec::new()),
    ("removes burning on use", |_| Vec::new()),
    ("removes all burning when used", |_| Vec::new()),
    ("removes curses on use", |_| Vec::new()),
    ("removes freeze and chill on use", |_| Vec::new()),
    ("removes poison on use", |_| Vec::new()),
    ("removes shock on use", |_| Vec::new()),
    ("g?a?i?n? ?unholy might during f?l?a?s?k? ?effect", |_| {
        vec![
            flag("Condition:UnholyMight").tag(cond("UsingFlask")),
            flag("Condition:CanWither").tag(cond("UsingFlask")),
        ]
    }),
    ("zealot's oath during f?l?a?s?k? ?effect", |_| {
        vec![flag("ZealotsOath").tag(cond("UsingFlask"))]
    }),
    (
        "grants level (%d+) (.+) curse aura during f?l?a?s?k? ?effect",
        |c| {
            vec![
                list(
                    "ExtraCurse",
                    &[
                        ("skillName", ModValue::from(c.text(2))),
                        ("level", ModValue::Number(c.num(1))),
                    ],
                )
                .tag(cond("UsingFlask")),
            ]
        },
    ),
    (
        "shocks nearby enemies during f?l?a?s?k? ?effect, causing (%d+)%% increased damage taken",
        |c| vec![base("ShockOverride", c.num(1)).tag(cond("UsingFlask"))],
    ),
    (
        "during f?l?a?s?k? ?effect, (%d+)%% reduced damage taken of each element for which your uncapped elemental resistance is lowest",
        |c| {
            vec![
                inc("LightningDamageTaken", -c.num(1))
                    .tag(stat_at_most_stat("LightningResistTotal", "ColdResistTotal"))
                    .tag(stat_at_most_stat("LightningResistTotal", "FireResistTotal")),
                inc("ColdDamageTaken", -c.num(1))
                    .tag(stat_at_most_stat("ColdResistTotal", "LightningResistTotal"))
                    .tag(stat_at_most_stat("ColdResistTotal", "FireResistTotal")),
                inc("FireDamageTaken", -c.num(1))
                    .tag(stat_at_most_stat("FireResistTotal", "LightningResistTotal"))
                    .tag(stat_at_most_stat("FireResistTotal", "ColdResistTotal")),
            ]
        },
    ),
    (
        "during f?l?a?s?k? ?effect, damage penetrates (%d+)%% o?f? ?resistance of each element for which your uncapped elemental resistance is highest",
        |c| {
            vec![
                base("LightningPenetration", c.num(1))
                    .tag(stat_at_least_stat(
                        "LightningResistTotal",
                        "ColdResistTotal",
                    ))
                    .tag(stat_at_least_stat(
                        "LightningResistTotal",
                        "FireResistTotal",
                    )),
                base("ColdPenetration", c.num(1))
                    .tag(stat_at_least_stat(
                        "ColdResistTotal",
                        "LightningResistTotal",
                    ))
                    .tag(stat_at_least_stat("ColdResistTotal", "FireResistTotal")),
                base("FirePenetration", c.num(1))
                    .tag(stat_at_least_stat(
                        "FireResistTotal",
                        "LightningResistTotal",
                    ))
                    .tag(stat_at_least_stat("FireResistTotal", "ColdResistTotal")),
            ]
        },
    ),
    (
        "damage penetrates fire resistance equal to your overcapped fire resistance",
        |_| vec![flag("FirePenIncreasedByUncappedFireRes")],
    ),
    (
        "damage penetrates fire resistance equal to your overcapped fire resistance, up to a maximum of (%d+)%%",
        |c| {
            vec![
                base("FirePenetration", 1.0)
                    .tag(per_stat("FireResistOverCap").limit(c.num(1)).limit_total()),
            ]
        },
    ),
    (
        "recover (%d+)%% of life when you kill an enemy during f?l?a?s?k? ?effect",
        |c| {
            vec![
                base("LifeOnKill", 1.0)
                    .tag(percent_stat("Life", c.num(1)))
                    .tag(cond("UsingFlask")),
            ]
        },
    ),
    (
        "recover (%d+)%% of mana when you kill an enemy during f?l?a?s?k? ?effect",
        |c| {
            vec![
                base("ManaOnKill", 1.0)
                    .tag(percent_stat("Mana", c.num(1)))
                    .tag(cond("UsingFlask")),
            ]
        },
    ),
    (
        "recover (%d+)%% of energy shield when you kill an enemy during f?l?a?s?k? ?effect",
        |c| {
            vec![
                base("EnergyShieldOnKill", 1.0)
                    .tag(percent_stat("EnergyShield", c.num(1)))
                    .tag(cond("UsingFlask")),
            ]
        },
    ),
    (
        "(%d+)%% of maximum life taken as chaos damage per second",
        |c| vec![base("ChaosDegen", 1.0).tag(percent_stat("Life", c.num(1)))],
    ),
    (
        "your critical strikes do not deal extra damage during f?l?a?s?k? ?effect",
        |_| vec![flag("NoCritMultiplier").tag(cond("UsingFlask"))],
    ),
    ("grants perfect agony during f?l?a?s?k? ?effect", |_| {
        vec![text_list("Keystone", "Perfect Agony").tag(cond("UsingFlask"))]
    }),
    ("grants eldritch battery during f?l?a?s?k? ?effect", |_| {
        vec![text_list("Keystone", "Eldritch Battery").tag(cond("UsingFlask"))]
    }),
    ("eldritch battery during f?l?a?s?k? ?effect", |_| {
        vec![text_list("Keystone", "Eldritch Battery").tag(cond("UsingFlask"))]
    }),
    (
        "chaos damage t?a?k?e?n? ?does not bypass energy shield during effect",
        |_| vec![flag("ChaosNotBypassEnergyShield")],
    ),
    (
        "when hit during effect, (%d+)%% of life loss from damage taken occurs over 4 seconds instead",
        |c| vec![base("LifeLossPrevented", c.num(1)).tag(cond("UsingFlask"))],
    ),
    (
        "y?o?u?r? ?skills [ch][oa][sv][te] no mana c?o?s?t? ?during f?l?a?s?k? ?effect",
        |_| vec![more("ManaCost", -100.0).tag(cond("UsingFlask"))],
    ),
    (
        "life recovery from flasks also applies to energy shield during f?l?a?s?k? ?effect",
        |_| vec![flag("LifeFlaskAppliesToEnergyShield").tag(cond("UsingFlask"))],
    ),
    (
        "profane ground you create inflicts malediction on enemies",
        |_| vec![enemy(flag("HasMalediction").tag(cond("OnProfaneGround")))],
    ),
    (
        "profane ground you create also affects you and your allies, granting chaotic might",
        |_| {
            vec![aura(
                flag("Condition:ChaoticMight").tag(cond("OnProfaneGround")),
            )]
        },
    ),
    (
        "raised beast spectres have farrul's farric presence",
        |_| {
            beast_presence([
                inc("Accuracy", 80.0),
                inc("CritChance", 120.0),
                base("ReduceCritExtraDamage", 100.0),
            ])
        },
    ),
    (
        "raised beast spectres have farrul's fertile presence",
        |_| {
            beast_presence([
                inc("Damage", 100.0),
                base("LifeRegenPercent", 3.0),
                flag("StunImmune"),
            ])
        },
    ),
    ("raised beast spectres have farrul's wild presence", |_| {
        beast_presence([
            inc("Speed", 20.0),
            inc("MovementSpeed", 20.0),
            max("MinimumActionSpeed", 100.0),
        ])
    }),
    ("gain alchemist's genius when you use a flask", |_| {
        vec![flag("Condition:CanHaveAlchemistGenius")]
    }),
    (
        "(%d+)%% chance to gain alchemist's genius when you use a flask",
        |_| vec![flag("Condition:CanHaveAlchemistGenius")],
    ),
    ("(%d+)%% less flask charges gained from kills", |c| {
        vec![more("FlaskChargesGained", -c.num(1))]
    }),
    ("flasks gain (%d+) charges? every (%d+) seconds", |c| {
        vec![base("FlaskChargesGenerated", c.num(1) / c.num(2))]
    }),
    ("flasks gain a charge every (%d+) seconds", |c| {
        vec![base("FlaskChargesGenerated", 1.0 / c.num(1))]
    }),
    (
        "while a unique enemy is in your presence, flasks gain a charge every (%d+) seconds",
        |c| vec![base("FlaskChargesGenerated", 1.0 / c.num(1)).tag(enemy_cond("RareOrUnique"))],
    ),
    (
        "while a pinnacle atlas boss is in your presence, flasks gain a charge every (%d+) seconds",
        |c| vec![base("FlaskChargesGenerated", 1.0 / c.num(1)).tag(enemy_cond("PinnacleBoss"))],
    ),
    (
        "utility flasks gain (%d+) charges? every (%d+) seconds",
        |c| vec![base("UtilityFlaskChargesGenerated", c.num(1) / c.num(2))],
    ),
    (
        "iron flasks gain (%d+) charges? when your ward breaks",
        |c| vec![base("IronFlaskChargesGeneratedOnWardBreak", c.num(1))],
    ),
    ("life flasks gain (%d+) charges? every (%d+) seconds", |c| {
        vec![base("LifeFlaskChargesGenerated", c.num(1) / c.num(2))]
    }),
    (
        "while on low life, life flasks gain (%d+) charges? every (%d+) seconds",
        |c| vec![base("LifeFlaskChargesGenerated", c.num(1) / c.num(2)).tag(cond("LowLife"))],
    ),
    ("mana flasks gain (%d+) charges? every (%d+) seconds", |c| {
        vec![base("ManaFlaskChargesGenerated", c.num(1) / c.num(2))]
    }),
    (
        "flasks gain (%d+) charges? per empty flask slot every (%d+) seconds",
        |c| {
            vec![base(
                "FlaskChargesGeneratedPerEmptyFlask",
                c.num(1) / c.num(2),
            )]
        },
    ),
    (
        "flasks gain (%d+) charges? per second if you've hit a unique enemy recently",
        |c| {
            vec![
                base("FlaskChargesGenerated", c.num(1))
                    .tag(cond("HitRecently"))
                    .tag(enemy_cond("RareOrUnique")),
            ]
        },
    ),
    (
        "effect is not removed when unreserved mana is filled",
        |_| vec![flag("ManaFlaskEffectNotRemoved")],
    ),
    (
        "life flask effects are not removed when unreserved life is filled",
        |_| vec![flag("LifeFlaskEffectNotRemoved")],
    ),
    (
        "mana flask effects are not removed when unreserved mana is filled",
        |_| vec![flag("ManaFlaskEffectNotRemoved")],
    ),
    (
        "leftmost (%d+) magic utility flasks constantly apply their flask effects to you",
        |c| vec![base("LeftActiveMagicUtilityFlasks", c.num(1))],
    ),
    (
        "rightmost (%d+) magic utility flasks constantly apply their flask effects to you",
        |c| vec![base("RightActiveMagicUtilityFlasks", c.num(1))],
    ),
    // Pantheon: Soul of Ryslatha support
    (
        "life flasks gain (%d+) charges? every (%d+) seconds if you haven't used a life flask recently",
        |c| {
            vec![
                base("LifeFlaskChargesGenerated", c.num(1) / c.num(2))
                    .tag(not_cond("UsingLifeFlask")),
            ]
        },
    ),
];
