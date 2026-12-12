//! Lines of the Elementalist.

use pob_core::mod_db::{KeywordFlags as KF, Mod};

use crate::mod_parser::modifier::{ModFields, base, flag, inc, max, minion, more, over};
use crate::mod_parser::skill_type::{AEGIS, GOLEM};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    buff_unscalable, cond, global_unscalable, mult, not_cond, per_stat, skill_type,
};

pub(super) static ELEMENTALIST: &[Special] = &[
    (
        "gain (%d+)%% increased area of effect for %d+ seconds",
        |c| vec![inc("AreaOfEffect", c.num(1)).tag(cond("PendulumOfDestructionAreaOfEffect"))],
    ),
    (
        "gain (%d+)%% increased elemental damage for %d+ seconds",
        |c| {
            vec![inc("ElementalDamage", c.num(1)).tag(cond("PendulumOfDestructionElementalDamage"))]
        },
    ),
    (
        "for each element you've been hit by damage of recently, (%d+)%% increased damage of that element",
        |c| {
            vec![
                inc("FireDamage", c.num(1)).tag(cond("HitByFireDamageRecently")),
                inc("ColdDamage", c.num(1)).tag(cond("HitByColdDamageRecently")),
                inc("LightningDamage", c.num(1)).tag(cond("HitByLightningDamageRecently")),
            ]
        },
    ),
    (
        "for each element you've been hit by damage of recently, (%d+)%% reduced damage taken of that element",
        |c| {
            vec![
                inc("FireDamageTaken", -c.num(1)).tag(cond("HitByFireDamageRecently")),
                inc("ColdDamageTaken", -c.num(1)).tag(cond("HitByColdDamageRecently")),
                inc("LightningDamageTaken", -c.num(1)).tag(cond("HitByLightningDamageRecently")),
            ]
        },
    ),
    (
        "gain convergence when you hit a unique enemy, no more than once every %d+ seconds",
        |_| vec![flag("Condition:CanGainConvergence")],
    ),
    (
        "(%d+)%% increased area of effect while you don't have convergence",
        |c| vec![inc("AreaOfEffect", c.num(1)).tag(not_cond("Convergence"))],
    ),
    (
        "exposure you inflict applies an extra (%-?%d+)%% to the affected resistance",
        |c| vec![base("ExtraExposure", c.num(1))],
    ),
    ("cannot take reflected elemental damage", |_| {
        vec![more("ElementalReflectedDamageTaken", -100.0).tag(global_unscalable())]
    }),
    ("every %d+ seconds:", |_| Vec::new()),
    ("gain chilling conflux for %d seconds", |_| {
        chilling_conflux("ChillingConflux")
    }),
    ("gain shocking conflux for %d seconds", |_| {
        shocking_conflux("ShockingConflux")
    }),
    ("gain igniting conflux for %d seconds", |_| {
        igniting_conflux("IgnitingConflux")
    }),
    (
        "(%d+)%% chance to gain elemental conflux for %d seconds when you kill an enemy",
        |_| {
            [
                chilling_conflux("ChillingConflux"),
                shocking_conflux("ShockingConflux"),
                igniting_conflux("IgnitingConflux"),
            ]
            .concat()
        },
    ),
    (
        "you have elemental conflux if the stars are aligned",
        |_| every_conflux("StarsAreAligned"),
    ),
    (
        "gain chilling, shocking and igniting conflux for %d seconds",
        |_| Vec::new(),
    ),
    (
        "you have igniting, chilling and shocking conflux while affected by glorious madness",
        |_| every_conflux("AffectedByGloriousMadness"),
    ),
    (
        "all damage from critical strikes can apply lightning ailments during effect",
        |_| {
            vec![
                flag("PhysicalCanShock")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
                flag("ColdCanShock")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
                flag("FireCanShock")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
                flag("ChaosCanShock")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
                flag("PhysicalCanSap")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
                flag("ColdCanSap")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
                flag("FireCanSap")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
                flag("ChaosCanSap")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
            ]
        },
    ),
    (
        "all damage from critical strikes can apply cold ailments during effect",
        |_| {
            vec![
                flag("PhysicalCanChill")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
                flag("LightningCanChill")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
                flag("FireCanChill")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
                flag("ChaosCanChill")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
                flag("PhysicalCanFreeze")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
                flag("LightningCanFreeze")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
                flag("FireCanFreeze")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
                flag("ChaosCanFreeze")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
                flag("PhysicalCanBrittle")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
                flag("LightningCanBrittle")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
                flag("FireCanBrittle")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
                flag("ChaosCanBrittle")
                    .tag(cond("UsingFlask"))
                    .tag(not_cond("NeverCrit")),
            ]
        },
    ),
    (
        "immun[ei]t?y? to elemental ailments while affected by glorious madness",
        |_| vec![flag("ElementalAilmentImmune").tag(cond("AffectedByGloriousMadness"))],
    ),
    (
        "immun[ei]t?y? to elemental ailments while focus?sed",
        |_| vec![flag("ElementalAilmentImmune").tag(cond("Focused"))],
    ),
    ("summoned golems are immune to elemental damage", |_| {
        vec![
            minion(flag("Elemancer")).tag(skill_type(GOLEM)),
            minion(more("ElementalDamageTaken", -100.0)).tag(skill_type(GOLEM)),
        ]
    }),
    ("(%d+)%% increased golem damage per summoned golem", |c| {
        vec![
            minion(inc("Damage", c.num(1)))
                .tag(skill_type(GOLEM))
                .tag(per_stat("ActiveGolemLimit")),
        ]
    }),
    (
        "shocks from your hits always increase damage taken by at least (%d+)%%",
        |c| vec![base("ShockMinimum", c.num(1))],
    ),
    (
        "chills from your hits always reduce action speed by at least (%d+)%%",
        |c| vec![base("ChillBase", c.num(1))],
    ),
    (
        "(%d+)%% more damage with ignites you inflict with hits for which the highest damage type is fire",
        |c| {
            vec![
                more("Damage", c.num(1))
                    .keywords(KF::IGNITE)
                    .tag(cond("FireIsHighestDamageType")),
                flag("ChecksHighestDamage"),
            ]
        },
    ),
    (
        "(%d+)%% more effect of cold ailments you inflict with hits for which the highest damage type is cold",
        |c| {
            vec![
                more("EnemyChillEffect", c.num(1)).tag(cond("ColdIsHighestDamageType")),
                more("EnemyBrittleEffect", c.num(1)).tag(cond("ColdIsHighestDamageType")),
                flag("ChecksHighestDamage"),
            ]
        },
    ),
    (
        "(%d+)%% more effect of lightning ailments you inflict with hits if the highest damage type is lightning",
        |c| {
            vec![
                more("EnemyShockEffect", c.num(1)).tag(cond("LightningIsHighestDamageType")),
                more("EnemySapEffect", c.num(1)).tag(cond("LightningIsHighestDamageType")),
                flag("ChecksHighestDamage"),
            ]
        },
    ),
    ("%+(%d+)%% to maximum effect of chill", |c| {
        vec![base("ChillMax", c.num(1))]
    }),
    (
        "your chills can reduce action speed by up to a maximum of (%d+)%%",
        |c| vec![over("ChillMax", c.num(1))],
    ),
    ("your hits always ignite", |_| {
        vec![base("EnemyIgniteChance", 100.0)]
    }),
    ("hits always ignite", |_| {
        vec![base("EnemyIgniteChance", 100.0)]
    }),
    ("your hits always shock", |_| {
        vec![base("EnemyShockChance", 100.0)]
    }),
    ("hits always shock", |_| {
        vec![base("EnemyShockChance", 100.0)]
    }),
    ("always freeze, shock and ignite", |_| {
        vec![
            base("EnemyFreezeChance", 100.0),
            base("EnemyShockChance", 100.0),
            base("EnemyIgniteChance", 100.0),
        ]
    }),
    ("all damage with hits can ignite", |_| {
        vec![
            flag("PhysicalCanIgnite"),
            flag("ColdCanIgnite"),
            flag("LightningCanIgnite"),
            flag("ChaosCanIgnite"),
        ]
    }),
    ("all damage can ignite", |_| {
        vec![
            flag("PhysicalCanIgnite"),
            flag("ColdCanIgnite"),
            flag("LightningCanIgnite"),
            flag("ChaosCanIgnite"),
        ]
    }),
    ("all damage with hits can chill", |_| {
        vec![
            flag("PhysicalCanChill"),
            flag("FireCanChill"),
            flag("LightningCanChill"),
            flag("ChaosCanChill"),
        ]
    }),
    ("all damage with hits can shock", |_| {
        vec![
            flag("PhysicalCanShock"),
            flag("FireCanShock"),
            flag("ColdCanShock"),
            flag("ChaosCanShock"),
        ]
    }),
    ("all damage can shock", |_| {
        vec![
            flag("PhysicalCanShock"),
            flag("FireCanShock"),
            flag("ColdCanShock"),
            flag("ChaosCanShock"),
        ]
    }),
    // Upstream also gives `EnableSkill` with a `SkillName` tag that has a `skillId` and no
    // `skillName`. That tag never matches, so Primal Aegis stays disabled too.
    ("other aegis skills are disabled", |_| {
        vec![flag("DisableSkill").tag(skill_type(AEGIS))]
    }),
    (
        "primal aegis can take (%d+) elemental damage per allocated notable passive skill",
        |c| {
            vec![
                max("ElementalAegisValue", c.num(1))
                    .tag(mult("AllocatedNotable"))
                    .tag(buff_unscalable()),
            ]
        },
    ),
    (
        "enemies chilled by your hits lessen their damage dealt by half of chill effect",
        |_| vec![flag("ChillEffectLessDamageDealt")],
    ),
];

fn chilling_conflux(condition: &str) -> Vec<Mod> {
    vec![
        flag("PhysicalCanChill").tag(cond(condition)),
        flag("LightningCanChill").tag(cond(condition)),
        flag("FireCanChill").tag(cond(condition)),
        flag("ChaosCanChill").tag(cond(condition)),
    ]
}

fn shocking_conflux(condition: &str) -> Vec<Mod> {
    vec![
        base("EnemyShockChance", 100.0).tag(cond(condition)),
        flag("PhysicalCanShock").tag(cond(condition)),
        flag("ColdCanShock").tag(cond(condition)),
        flag("FireCanShock").tag(cond(condition)),
        flag("ChaosCanShock").tag(cond(condition)),
    ]
}

fn igniting_conflux(condition: &str) -> Vec<Mod> {
    vec![
        base("EnemyIgniteChance", 100.0).tag(cond(condition)),
        flag("PhysicalCanIgnite").tag(cond(condition)),
        flag("LightningCanIgnite").tag(cond(condition)),
        flag("ColdCanIgnite").tag(cond(condition)),
        flag("ChaosCanIgnite").tag(cond(condition)),
    ]
}

/// All three confluxes under one condition.
fn every_conflux(condition: &str) -> Vec<Mod> {
    [
        chilling_conflux(condition),
        shocking_conflux(condition),
        igniting_conflux(condition),
    ]
    .concat()
}
