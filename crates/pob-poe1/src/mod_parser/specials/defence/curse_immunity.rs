//! Curses and debuffs that do not affect the player.

use crate::mod_parser::modifier::{ModFields, ally_aura, base, flag, inc, max, more, over};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    TagFields, cond, global, global_unscalable, mult, mult_at_least, per_stat, skill_exact,
    stat_at_most,
};
use crate::mod_parser::text::{pascal, title};

pub(super) static CURSE_IMMUNITY: &[Special] = &[
    ("unaffected by curses while affected by zealotry", |_| {
        vec![
            more("CurseEffectOnSelf", -100.0)
                .tag(cond("AffectedByZealotry"))
                .tag(global_unscalable()),
        ]
    }),
    (
        "unaffected by vulnerability while affected by determination",
        |_| {
            vec![
                more("CurseEffectOnSelf", -100.0)
                    .tag(skill_exact("Vulnerability"))
                    .tag(cond("AffectedByDetermination"))
                    .tag(global_unscalable()),
            ]
        },
    ),
    ("unaffected by enfeeble while affected by grace", |_| {
        vec![
            more("CurseEffectOnSelf", -100.0)
                .tag(skill_exact("Enfeeble"))
                .tag(cond("AffectedByGrace"))
                .tag(global_unscalable()),
        ]
    }),
    (
        "unaffected by temporal chains while affected by haste",
        |_| {
            vec![
                more("CurseEffectOnSelf", -100.0)
                    .tag(skill_exact("Temporal Chains"))
                    .tag(cond("AffectedByHaste"))
                    .tag(global_unscalable()),
            ]
        },
    ),
    (
        "unaffected by elemental weakness while affected by purity of elements",
        |_| {
            vec![
                more("CurseEffectOnSelf", -100.0)
                    .tag(skill_exact("Elemental Weakness"))
                    .tag(cond("AffectedByPurityofElements"))
                    .tag(global_unscalable()),
            ]
        },
    ),
    (
        "unaffected by flammability while affected by purity of fire",
        |_| {
            vec![
                more("CurseEffectOnSelf", -100.0)
                    .tag(skill_exact("Flammability"))
                    .tag(cond("AffectedByPurityofFire"))
                    .tag(global_unscalable()),
            ]
        },
    ),
    (
        "unaffected by frostbite while affected by purity of ice",
        |_| {
            vec![
                more("CurseEffectOnSelf", -100.0)
                    .tag(skill_exact("Frostbite"))
                    .tag(cond("AffectedByPurityofIce"))
                    .tag(global_unscalable()),
            ]
        },
    ),
    (
        "unaffected by conductivity while affected by purity of lightning",
        |_| {
            vec![
                more("CurseEffectOnSelf", -100.0)
                    .tag(skill_exact("Conductivity"))
                    .tag(cond("AffectedByPurityofLightning"))
                    .tag(global_unscalable()),
            ]
        },
    ),
    (
        "immun[ei]t?y? to curses while you have at least (%d+) rage",
        |c| vec![flag("CurseImmune").tag(mult_at_least("Rage", c.num(1)))],
    ),
    ("you cannot be cursed with silence", |_| {
        vec![flag("SilenceImmune")]
    }),
    ("unaffected by ignite", |_| {
        vec![more("SelfIgniteEffect", -100.0)]
    }),
    (
        "unaffected by ignite or shock if maximum life and maximum mana are within (%d+)",
        |c| {
            vec![
                more("SelfIgniteEffect", -100.0)
                    .tag(stat_at_most("MaximumLifeManaDifference", c.num(1))),
                more("SelfShockEffect", -100.0)
                    .tag(stat_at_most("MaximumLifeManaDifference", c.num(1))),
            ]
        },
    ),
    ("unaffected by chill", |_| {
        vec![more("SelfChillEffect", -100.0)]
    }),
    ("unaffected by chill while leeching mana", |_| {
        vec![more("SelfChillEffect", -100.0).tag(cond("LeechingMana"))]
    }),
    ("unaffected by chill while channelling", |_| {
        vec![more("SelfChillEffect", -100.0).tag(cond("Channelling"))]
    }),
    ("unaffected by freeze", |_| {
        vec![more("SelfFreezeEffect", -100.0)]
    }),
    ("unaffected by shock", |_| {
        vec![more("SelfShockEffect", -100.0)]
    }),
    ("unaffected by shock while leeching energy shield", |_| {
        vec![more("SelfShockEffect", -100.0).tag(cond("LeechingEnergyShield"))]
    }),
    ("unaffected by shock while channelling", |_| {
        vec![more("SelfShockEffect", -100.0).tag(cond("Channelling"))]
    }),
    ("unaffected by scorch", |_| {
        vec![more("SelfScorchEffect", -100.0)]
    }),
    ("unaffected by brittle", |_| {
        vec![more("SelfBrittleEffect", -100.0)]
    }),
    ("unaffected by sap", |_| vec![more("SelfSapEffect", -100.0)]),
    ("unaffected by damaging ailments", |_| {
        vec![
            more("SelfBleedEffect", -100.0),
            more("SelfIgniteEffect", -100.0),
            more("SelfPoisonEffect", -100.0),
        ]
    }),
    (
        "unaffected by bleeding while affected by malevolence",
        |_| {
            vec![
                more("SelfBleedEffect", -100.0)
                    .tag(cond("AffectedByMalevolence"))
                    .tag(global_unscalable()),
            ]
        },
    ),
    ("unaffected by poison while affected by malevolence", |_| {
        vec![
            more("SelfPoisonEffect", -100.0)
                .tag(cond("AffectedByMalevolence"))
                .tag(global_unscalable()),
        ]
    }),
    (
        "unaffected by (.+) if (%d+) (%a+) items are equipped",
        |c| {
            vec![
                more(&format!("Self{}Effect", title(c.text(1))), -100.0).tag(mult_at_least(
                    &format!("{}Item", title(c.text(3))),
                    c.num(2),
                )),
            ]
        },
    ),
    ("the effect of chill on you is reversed", |_| {
        vec![flag("SelfChillEffectIsReversed")]
    }),
    ("your movement speed is (%d+)%% of its base value", |c| {
        vec![over("MovementSpeed", c.num(1) / 100.0)]
    }),
    (
        "action speed cannot be modified to below (%d+)%% base value",
        |c| vec![max("MinimumActionSpeed", c.num(1))],
    ),
    (
        "action speed cannot be slowed below base value if you've cast (.-) in the past (%d+) seconds",
        |c| {
            vec![
                max("MinimumActionSpeed", 100.0)
                    .tag(cond(&format!("SelfCast{}", pascal(c.text(1))))),
            ]
        },
    ),
    (
        "action speed cannot be modified to below base value if you've cast (.-) in the past (%d+) seconds",
        |c| {
            vec![
                max("MinimumActionSpeed", 100.0)
                    .tag(cond(&format!("SelfCast{}", pascal(c.text(1))))),
            ]
        },
    ),
    (
        "action speed cannot be modified to below base value while ignited",
        |_| vec![max("MinimumActionSpeed", 100.0).tag(cond("Ignited"))],
    ),
    (
        "nearby allies' action speed cannot be modified to below base value",
        |_| {
            vec![ally_aura(
                max("MinimumActionSpeed", 100.0).tag(global_unscalable()),
            )]
        },
    ),
    (
        "armour also applies to lightning damage taken from hits",
        |_| vec![base("ArmourAppliesToLightningDamageTaken", 100.0)],
    ),
    (
        "lightning resistance does not affect lightning damage taken",
        |_| vec![flag("SelfIgnoreLightningResistance")],
    ),
    (
        "(%d+)%% increased maximum life and reduced fire resistance",
        |c| vec![inc("Life", c.num(1)), inc("FireResist", -c.num(1))],
    ),
    (
        "(%d+)%% increased maximum mana and reduced cold resistance",
        |c| vec![inc("Mana", c.num(1)), inc("ColdResist", -c.num(1))],
    ),
    (
        "(%d+)%% increased global maximum energy shield and reduced lightning resistance",
        |c| {
            vec![
                inc("EnergyShield", c.num(1)).tag(global()),
                inc("LightningResist", -c.num(1)),
            ]
        },
    ),
    ("phasing while on low life", |_| {
        vec![flag("Condition:Phasing").tag(cond("LowLife"))]
    }),
    ("cannot be ignited while on low life", |_| {
        vec![flag("IgniteImmune").tag(cond("LowLife"))]
    }),
    ("ward does not break during f?l?a?s?k? ?effect", |_| {
        vec![
            flag("Condition:WardNotBreak").tag(cond("UsingFlask")),
            flag("Condition:UnbrokenWard").tag(cond("UsingFlask")),
        ]
    }),
    (
        "stun threshold is based on energy shield instead of life",
        |_| {
            vec![
                flag("StunThresholdBasedOnEnergyShieldInsteadOfLife"),
                base("StunThresholdEnergyShieldPercent", 100.0),
            ]
        },
    ),
    (
        "stun threshold is based on (%d+)%% of your energy shield instead of life",
        |c| {
            vec![
                flag("StunThresholdBasedOnEnergyShieldInsteadOfLife"),
                base("StunThresholdEnergyShieldPercent", c.num(1)),
            ]
        },
    ),
    (
        "stun threshold is based on (%d+)%% of your mana instead of life",
        |c| {
            vec![
                flag("StunThresholdBasedOnManaInsteadOfLife"),
                base("StunThresholdManaPercent", c.num(1)),
            ]
        },
    ),
    (
        "(%d+)%% of your energy shield is added to your stun threshold",
        |c| {
            vec![
                flag("AddESToStunThreshold"),
                base("ESToStunThresholdPercent", c.num(1)),
            ]
        },
    ),
    (
        "(%d+)%% increased armour per second you've been stationary, up to a maximum of (%d+)%%",
        |c| {
            vec![
                inc("Armour", c.num(1))
                    .tag(mult("StationarySeconds").limit(c.num(2) / c.num(1)))
                    .tag(cond("Stationary")),
            ]
        },
    ),
    (
        "(%d+)%% of damage from hits is taken from your r?a?i?s?e?d? ?spectres' life before you",
        |c| vec![base("takenFromSpectresBeforeYou", c.num(1))],
    ),
    (
        "(%d+)%% of damage from hits is taken from your nearest totem's life before you",
        |c| vec![base("takenFromTotemsBeforeYou", c.num(1)).tag(cond("HaveTotem"))],
    ),
    (
        "(%d+)%% of damage from hits is taken from void spawns' life before you per void spawn",
        |c| {
            vec![
                base("takenFromVoidSpawnBeforeYou", c.num(1)).tag(per_stat("ActiveVoidSpawnLimit")),
            ]
        },
    ),
    ("(%a+) resistance cannot be penetrated", |c| {
        vec![flag(&format!(
            "EnemyCannotPen{}Resistance",
            title(c.text(1))
        ))]
    }),
    ("elemental resistances cannot be penetrated", |_| {
        vec![
            flag("EnemyCannotPenFireResistance"),
            flag("EnemyCannotPenColdResistance"),
            flag("EnemyCannotPenLightningResistance"),
        ]
    }),
];
