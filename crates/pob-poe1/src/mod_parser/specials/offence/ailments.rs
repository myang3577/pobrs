//! Ailments.

use pob_core::mod_db::{KeywordFlags as KF, ModFlags as MF};

use crate::mod_parser::modifier::{ModFields, base, enemy, flag, inc, minion, more, over};
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::ailment_duration;
use crate::mod_parser::tag::{cond, enemy_cond, skills, stat_at_least};
use crate::mod_parser::text::title;

pub(super) static AILMENTS: &[Special] = &[
    // Generic Ailments
    (
        "enemies take (%d+)%% increased damage for each type of ailment you have inflicted on them",
        |c| {
            vec![
                enemy(inc("DamageTaken", c.num(1))).tag(enemy_cond("Frozen")),
                enemy(inc("DamageTaken", c.num(1))).tag(enemy_cond("Chilled")),
                enemy(inc("DamageTaken", c.num(1))).tag(enemy_cond("Ignited")),
                enemy(inc("DamageTaken", c.num(1))).tag(enemy_cond("Shocked")),
                enemy(inc("DamageTaken", c.num(1))).tag(enemy_cond("Scorched")),
                enemy(inc("DamageTaken", c.num(1))).tag(enemy_cond("Brittle")),
                enemy(inc("DamageTaken", c.num(1))).tag(enemy_cond("Sapped")),
                enemy(inc("DamageTaken", c.num(1))).tag(enemy_cond("Bleeding")),
                enemy(inc("DamageTaken", c.num(1))).tag(enemy_cond("Poisoned")),
            ]
        },
    ),
    (
        "(%d+)%% chance to deal double damage against enemies for each type of ailment you have inflicted on them",
        |c| {
            vec![
                base("DoubleDamageChance", c.num(1)).tag(enemy_cond("Frozen")),
                base("DoubleDamageChance", c.num(1)).tag(enemy_cond("Chilled")),
                base("DoubleDamageChance", c.num(1)).tag(enemy_cond("Ignited")),
                base("DoubleDamageChance", c.num(1)).tag(enemy_cond("Shocked")),
                base("DoubleDamageChance", c.num(1)).tag(enemy_cond("Scorched")),
                base("DoubleDamageChance", c.num(1)).tag(enemy_cond("Brittle")),
                base("DoubleDamageChance", c.num(1)).tag(enemy_cond("Sapped")),
                base("DoubleDamageChance", c.num(1)).tag(enemy_cond("Bleeding")),
                base("DoubleDamageChance", c.num(1)).tag(enemy_cond("Poisoned")),
            ]
        },
    ),
    // Elemental Ailments
    (
        "(%d+)%% increased elemental damage with hits and ailments for each type of elemental ailment on enemy",
        |c| {
            vec![
                inc("ElementalDamage", c.num(1))
                    .keywords(KF::HIT | KF::AILMENT)
                    .tag(enemy_cond("Frozen")),
                inc("ElementalDamage", c.num(1))
                    .keywords(KF::HIT | KF::AILMENT)
                    .tag(enemy_cond("Chilled")),
                inc("ElementalDamage", c.num(1))
                    .keywords(KF::HIT | KF::AILMENT)
                    .tag(enemy_cond("Ignited")),
                inc("ElementalDamage", c.num(1))
                    .keywords(KF::HIT | KF::AILMENT)
                    .tag(enemy_cond("Shocked")),
                inc("ElementalDamage", c.num(1))
                    .keywords(KF::HIT | KF::AILMENT)
                    .tag(enemy_cond("Scorched")),
                inc("ElementalDamage", c.num(1))
                    .keywords(KF::HIT | KF::AILMENT)
                    .tag(enemy_cond("Brittle")),
                inc("ElementalDamage", c.num(1))
                    .keywords(KF::HIT | KF::AILMENT)
                    .tag(enemy_cond("Sapped")),
            ]
        },
    ),
    (
        "your shocks can increase damage taken by up to a maximum of (%d+)%%",
        |c| vec![over("ShockMax", c.num(1))],
    ),
    ("%+(%d+)%% to maximum effect of shock", |c| {
        vec![base("ShockMax", c.num(1))]
    }),
    ("your (%w+) damage can (%w+)", |c| {
        vec![flag(&format!(
            "{}Can{}",
            title(c.text(1)),
            title(c.text(2))
        ))]
    }),
    ("your (%w+) damage cannot (%w+)", |c| {
        vec![flag(&format!(
            "{}Cannot{}",
            title(c.text(1)),
            title(c.text(2))
        ))]
    }),
    ("your elemental damage can shock", |_| {
        vec![flag("ColdCanShock"), flag("FireCanShock")]
    }),
    ("all y?o?u?r? ?damage can freeze", |_| {
        vec![
            flag("PhysicalCanFreeze"),
            flag("LightningCanFreeze"),
            flag("FireCanFreeze"),
            flag("ChaosCanFreeze"),
        ]
    }),
    ("all damage with maces and sceptres inflicts chill", |_| {
        vec![
            flag("PhysicalCanChill").tag(cond("UsingMace")),
            flag("LightningCanChill").tag(cond("UsingMace")),
            flag("FireCanChill").tag(cond("UsingMace")),
            flag("ChaosCanChill").tag(cond("UsingMace")),
        ]
    }),
    (
        "all damage from lightning strike and frost blades hits can ignite",
        |_| {
            vec![
                flag("PhysicalCanIgnite").tag(skills(&["Lightning Strike", "Frost Blades"])),
                flag("ColdCanIgnite").tag(skills(&["Lightning Strike", "Frost Blades"])),
                flag("LightningCanIgnite").tag(skills(&["Lightning Strike", "Frost Blades"])),
                flag("ChaosCanIgnite").tag(skills(&["Lightning Strike", "Frost Blades"])),
            ]
        },
    ),
    (
        "all damage from lightning arrow and ice shot hits can ignite",
        |_| {
            vec![
                flag("PhysicalCanIgnite").tag(skills(&["Lightning Arrow", "Ice Shot"])),
                flag("ColdCanIgnite").tag(skills(&["Lightning Arrow", "Ice Shot"])),
                flag("LightningCanIgnite").tag(skills(&["Lightning Arrow", "Ice Shot"])),
                flag("ChaosCanIgnite").tag(skills(&["Lightning Arrow", "Ice Shot"])),
            ]
        },
    ),
    (
        "all damage from shock nova and storm call hits can ignite",
        |_| {
            vec![
                flag("PhysicalCanIgnite").tag(skills(&["Shock Nova", "Storm Call"])),
                flag("ColdCanIgnite").tag(skills(&["Shock Nova", "Storm Call"])),
                flag("LightningCanIgnite").tag(skills(&["Shock Nova", "Storm Call"])),
                flag("ChaosCanIgnite").tag(skills(&["Shock Nova", "Storm Call"])),
            ]
        },
    ),
    ("your fire damage can shock but not ignite", |_| {
        vec![flag("FireCanShock"), flag("FireCannotIgnite")]
    }),
    (
        "your cold damage can ignite but not freeze or chill",
        |_| {
            vec![
                flag("ColdCanIgnite"),
                flag("ColdCannotFreeze"),
                flag("ColdCannotChill"),
            ]
        },
    ),
    ("your lightning damage can freeze but not shock", |_| {
        vec![flag("LightningCanFreeze"), flag("LightningCannotShock")]
    }),
    ("your physical damage can ignite during effect", |_| {
        vec![flag("PhysicalCanIgnite")]
    }),
    ("chaos damage can ignite, chill and shock", |_| {
        vec![
            flag("ChaosCanIgnite"),
            flag("ChaosCanChill"),
            flag("ChaosCanShock"),
        ]
    }),
    ("you always ignite while burning", |_| {
        vec![base("EnemyIgniteChance", 100.0).tag(cond("Burning"))]
    }),
    (
        "critical strikes do not a?l?w?a?y?s?i?n?h?e?r?e?n?t?l?y? freeze",
        |_| vec![flag("CritsDontAlwaysFreeze")],
    ),
    ("cannot inflict elemental ailments", |_| {
        vec![
            flag("CannotIgnite"),
            flag("CannotChill"),
            flag("CannotFreeze"),
            flag("CannotShock"),
            flag("CannotScorch"),
            flag("CannotBrittle"),
            flag("CannotSap"),
        ]
    }),
    ("non%-critical strikes cannot inflict ailments", |_| {
        vec![flag("AilmentsOnlyFromCrit")]
    }),
    (
        "flameblast and incinerate cannot inflict elemental ailments",
        |_| {
            vec![
                flag("CannotIgnite").tag(skills(&["Flameblast", "Incinerate"])),
                flag("CannotChill").tag(skills(&["Flameblast", "Incinerate"])),
                flag("CannotFreeze").tag(skills(&["Flameblast", "Incinerate"])),
                flag("CannotShock").tag(skills(&["Flameblast", "Incinerate"])),
                flag("CannotScorch").tag(skills(&["Flameblast", "Incinerate"])),
                flag("CannotBrittle").tag(skills(&["Flameblast", "Incinerate"])),
                flag("CannotSap").tag(skills(&["Flameblast", "Incinerate"])),
            ]
        },
    ),
    ("you can inflict up to (%d+) ignites on an enemy", |c| {
        vec![flag("IgniteCanStack"), over("IgniteStacks", c.num(1))]
    }),
    (
        "you can inflict an additional ignite on [ea][an]c?h? enemy",
        |_| vec![flag("IgniteCanStack"), base("IgniteStacks", 1.0)],
    ),
    (
        "enemies chilled by you take (%d+)%% increased burning damage",
        |c| vec![enemy(inc("FireDamageTakenOverTime", c.num(1))).tag(enemy_cond("Chilled"))],
    ),
    (
        "damaging ailments inflicted by minions deal damage (%d+)%% faster",
        |c| {
            vec![
                minion(inc("IgniteBurnFaster", c.num(1))),
                minion(inc("BleedFaster", c.num(1))),
                minion(inc("PoisonFaster", c.num(1))),
            ]
        },
    ),
    ("damaging ailments deal damage (%d+)%% faster", |c| {
        vec![
            inc("IgniteBurnFaster", c.num(1)),
            inc("BleedFaster", c.num(1)),
            inc("PoisonFaster", c.num(1)),
        ]
    }),
    (
        "damaging ailments you inflict deal damage (%d+)%% faster while affected by malevolence",
        |c| {
            vec![
                inc("IgniteBurnFaster", c.num(1)).tag(cond("AffectedByMalevolence")),
                inc("BleedFaster", c.num(1)).tag(cond("AffectedByMalevolence")),
                inc("PoisonFaster", c.num(1)).tag(cond("AffectedByMalevolence")),
            ]
        },
    ),
    (
        "(%d+)%% increased damage with damaging ailments you inflict while you are affected by the same ailment",
        |c| {
            vec![
                inc("Damage", c.num(1))
                    .keywords(KF::BLEED)
                    .tag(enemy_cond("Bleeding"))
                    .tag(cond("Bleeding")),
                inc("Damage", c.num(1))
                    .keywords(KF::IGNITE)
                    .tag(enemy_cond("Ignited"))
                    .tag(cond("Ignited")),
                inc("Damage", c.num(1))
                    .keywords(KF::POISON)
                    .tag(enemy_cond("Poisoned"))
                    .tag(cond("Poisoned")),
            ]
        },
    ),
    ("ignited enemies burn (%d+)%% faster", |c| {
        vec![inc("IgniteBurnFaster", c.num(1))]
    }),
    ("base (%a+) duration is ([%d%.]+) seconds?", |c| {
        ailment_duration(c.text(1), c.num(2))
    }),
    ("ignited enemies burn (%d+)%% slower", |c| {
        vec![inc("IgniteBurnSlower", c.num(1))]
    }),
    ("enemies ignited by an attack burn (%d+)%% faster", |c| {
        vec![inc("IgniteBurnFaster", c.num(1)).flags(MF::ATTACK)]
    }),
    (
        "ignites you inflict with attacks deal damage (%d+)%% faster",
        |c| vec![inc("IgniteBurnFaster", c.num(1)).flags(MF::ATTACK)],
    ),
    ("ignites you inflict deal damage (%d+)%% faster", |c| {
        vec![inc("IgniteBurnFaster", c.num(1))]
    }),
    (
        "(%d+)%% chance for ignites inflicted with lightning strike or frost blades to deal (%d+)%% more damage",
        |c| {
            vec![
                more("Damage", c.num(2) * c.num(1) / 100.0)
                    .keywords(KF::IGNITE)
                    .tag(skills(&["Lightning Strike", "Frost Blades"])),
            ]
        },
    ),
    (
        "(%d+)%% chance for ignites inflicted with lightning arrow or ice shot to deal (%d+)%% more damage",
        |c| {
            vec![
                more("Damage", c.num(2) * c.num(1) / 100.0)
                    .keywords(KF::IGNITE)
                    .tag(skills(&["Lightning Arrow", "Ice Shot"])),
            ]
        },
    ),
    (
        "(%d+)%% chance for ignites inflicted with shock nova or storm call to deal (%d+)%% more damage",
        |c| {
            vec![
                more("Damage", c.num(2) * c.num(1) / 100.0)
                    .keywords(KF::IGNITE)
                    .tag(skills(&["Shock Nova", "Storm Call"])),
            ]
        },
    ),
    (
        "enemies ignited by you during f?l?a?s?k? ?effect take (%d+)%% increased damage",
        |c| vec![enemy(inc("DamageTaken", c.num(1))).tag(enemy_cond("Ignited"))],
    ),
    (
        "enemies ignited by you take chaos damage instead of fire damage from ignite",
        |_| vec![flag("IgniteToChaos")],
    ),
    ("enemies chilled by your hits are shocked", |_| {
        vec![
            base("ShockBase", 15.0).tag(enemy_cond("ChilledByYourHits")),
            enemy(flag("Condition:Shocked").tag(cond("ChilledByYourHits"))),
        ]
    }),
    ("cannot inflict ignite", |_| vec![flag("CannotIgnite")]),
    ("cannot inflict freeze or chill", |_| {
        vec![flag("CannotFreeze"), flag("CannotChill")]
    }),
    ("cannot inflict shock", |_| vec![flag("CannotShock")]),
    ("cannot ignite, chill, freeze or shock", |_| {
        vec![
            flag("CannotIgnite"),
            flag("CannotChill"),
            flag("CannotFreeze"),
            flag("CannotShock"),
        ]
    }),
    ("shock enemies as though dealing (%d+)%% more damage", |c| {
        vec![more("ShockAsThoughDealing", c.num(1))]
    }),
    ("chill enemies as though dealing (%d+)%% more damage", |c| {
        vec![more("ChillAsThoughDealing", c.num(1))]
    }),
    (
        "inflict non%-damaging ailments as though dealing (%d+)%% more damage",
        |c| {
            vec![
                more("ShockAsThoughDealing", c.num(1)),
                more("ChillAsThoughDealing", c.num(1)),
                more("FreezeAsThoughDealing", c.num(1)),
                more("ScorchAsThoughDealing", c.num(1)),
                more("BrittleAsThoughDealing", c.num(1)),
                more("SapAsThoughDealing", c.num(1)),
            ]
        },
    ),
    (
        "non%-damaging elemental ailments you inflict have (%d+)%% more effect",
        |c| {
            vec![
                more("EnemyShockEffect", c.num(1)),
                more("EnemyChillEffect", c.num(1)),
                more("EnemyFreezeEffect", c.num(1)),
                more("EnemyScorchEffect", c.num(1)),
                more("EnemyBrittleEffect", c.num(1)),
                more("EnemySapEffect", c.num(1)),
            ]
        },
    ),
    (
        "immun[ei]t?y? to elemental ailments while on consecrated ground if you have at least (%d+) devotion",
        |c| {
            vec![
                flag("ElementalAilmentImmune")
                    .tag(cond("OnConsecratedGround"))
                    .tag(stat_at_least("Devotion", c.num(1))),
            ]
        },
    ),
    (
        "freeze enemies as though dealing (%d+)%% more damage",
        |c| vec![more("FreezeAsThoughDealing", c.num(1))],
    ),
    (
        "freeze chilled enemies as though dealing (%d+)%% more damage",
        |c| vec![more("FreezeAsThoughDealing", c.num(1)).tag(enemy_cond("Chilled"))],
    ),
    (
        "manabond and stormbind freeze enemies as though dealing (%d+)%% more damage",
        |c| vec![more("FreezeAsThoughDealing", c.num(1)).tag(skills(&["Manabond", "Stormbind"]))],
    ),
    (
        "(%d+)%% chance to inflict brittle on enemies when you block their damage",
        |c| vec![base("EnemyBrittleChance", c.num(1))],
    ),
    (
        "(%d+)%% chance to inflict sap on enemies when you block their damage",
        |c| vec![base("EnemySapChance", c.num(1))],
    ),
    (
        "(%d+)%% chance to inflict scorch on enemies when you block their damage",
        |c| vec![base("EnemyScorchChance", c.num(1))],
    ),
    ("scorch enemies in close range when you block", |_| {
        vec![base("EnemyScorchChance", 100.0)]
    }),
    (
        "(%d+)%% chance to shock attackers for (%d+) seconds on block",
        |_| vec![base("ShockBase", 15.0)],
    ),
    ("shock attackers for (%d+) seconds on block", |_| {
        vec![
            base("ShockBase", 15.0).tag(cond("BlockedRecently")),
            enemy(flag("Condition:Shocked")).tag(cond("BlockedRecently")),
        ]
    }),
    (
        "shock nearby enemies for (%d+) seconds when you focus",
        |_| {
            vec![
                base("ShockBase", 15.0).tag(cond("Focused")),
                enemy(flag("Condition:Shocked")).tag(cond("Focused")),
            ]
        },
    ),
    ("shock yourself for (%d+) seconds when you focus", |_| {
        vec![
            base("ShockBase", 15.0).tag(cond("Focused")),
            flag("Condition:Shocked").tag(cond("Focused")),
        ]
    }),
];
