//! Conditions of enemies.

use pob_core::mod_db::ModFlags as MF;

use crate::mod_parser::modifier::{ModFields, base, enemy, flag, inc};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{cond, enemy_cond, mult_at_least, not_cond, skill_exact, slot_number};

pub(super) static ENEMIES: &[Special] = &[
    (
        "right ring slot: cover enemies in frost for (%d+) seconds when you freeze them",
        |_| {
            vec![
                base("CoveredInFrostEffect", 20.0)
                    .tag(slot_number(2))
                    .tag(enemy_cond("Frozen")),
            ]
        },
    ),
    (
        "cover enemies in ash for (%d+) seconds when you ignite them",
        |_| vec![base("CoveredInAshEffect", 20.0).tag(enemy_cond("Ignited"))],
    ),
    (
        "cover enemies in frost for (%d+) seconds when you freeze them",
        |_| vec![base("CoveredInFrostEffect", 20.0).tag(enemy_cond("Frozen"))],
    ),
    ("nearby enemies are covered in ash", |_| {
        vec![base("CoveredInAshEffect", 20.0)]
    }),
    (
        "nearby enemies are covered in ash if you haven't moved in the past (%d+) seconds",
        |c| {
            vec![
                base("CoveredInAshEffect", 20.0)
                    .tag(mult_at_least("StationarySeconds", c.num(1)))
                    .tag(cond("Stationary")),
            ]
        },
    ),
    (
        "your warcries cover enemies in ash for (%d+) seconds",
        |_| vec![base("CoveredInAshEffect", 20.0).tag(cond("UsedWarcryRecently"))],
    ),
    (
        "enemies near targets you shatter have (%d+)%% chance to be covered in frost for (%d+) seconds",
        |_| vec![base("CoveredInFrostEffect", 20.0).tag(cond("ShatteredEnemyRecently"))],
    ),
    ("([%a%s]+) has (%d+)%% increased effect", |c| {
        vec![inc("BuffEffect", c.num(2)).tag(skill_exact(c.text(1)))]
    }),
    ("debuffs on you expire (%d+)%% faster", |c| {
        vec![base("SelfDebuffExpirationRate", c.num(1))]
    }),
    ("debuffs on you expire (%d+)%% slower", |c| {
        vec![base("SelfDebuffExpirationRate", -c.num(1))]
    }),
    (
        "debuffs on you expire (%d+)%% faster while affected by haste",
        |c| vec![base("SelfDebuffExpirationRate", c.num(1)).tag(cond("AffectedByHaste"))],
    ),
    ("warcries debilitate enemies for (%d+) seconds?", |_| {
        vec![base("DebilitateChance", 100.0)]
    }),
    (
        "debilitate enemies for (%d+) seconds? when you suppress their spell damage",
        |_| vec![base("DebilitateChance", 100.0)],
    ),
    (
        "debilitate nearby enemies for (%d+) seconds? when f?l?a?s?k? ?effect ends",
        |_| vec![base("DebilitateChance", 100.0)],
    ),
    (
        "counterattacks have a (%d+)%% chance to debilitate on hit for (%d+) seconds?",
        |c| vec![base("DebilitateChance", c.num(1))],
    ),
    (
        "retaliation skills debilitate enemies for (%d+) seconds on hit",
        |_| vec![base("DebilitateChance", 100.0)],
    ),
    (
        "with a searching eye jewel socketed, blind enemies for (%d) seconds on hit with attacks",
        |_| {
            vec![
                enemy(flag("Condition:Blinded").flags(MF::ATTACK))
                    .tag(cond("HaveSearchingEyeJewelIn{SlotName}")),
            ]
        },
    ),
    (
        "enemies maimed by you take (%d+)%% increased damage over time",
        |c| vec![enemy(inc("DamageTakenOverTime", c.num(1))).tag(enemy_cond("Maimed"))],
    ),
    (
        "enemies blinded by you while you are blinded have malediction",
        |_| {
            vec![
                enemy(flag("HasMalediction").tag(cond("Blinded")))
                    .tag(cond("Blinded"))
                    .tag(not_cond("CannotBeBlinded")),
            ]
        },
    ),
    ("enemies blinded by you have malediction", |_| {
        vec![enemy(flag("HasMalediction").tag(cond("Blinded")))]
    }),
    (
        "enemies ignited by you during effect have malediction",
        |_| vec![enemy(flag("HasMalediction").tag(cond("Ignited")))],
    ),
    // Use the existing nearby-enemy model; distance is not checked.
    ("enemies within ([%d%.]+) metres are scorched", |_| {
        vec![enemy(flag("Condition:Scorched")), base("ScorchBase", 10.0)]
    }),
    (
        "enemies you blind while in sand stance take (%d+)%% increased damage",
        |c| vec![enemy(inc("DamageTaken", c.num(1)).tag(cond("Blinded"))).tag(cond("SandStance"))],
    ),
    ("nearby enemies are scorched", |_| {
        vec![enemy(flag("Condition:Scorched")), base("ScorchBase", 10.0)]
    }),
    (
        "when an enemy hit deals elemental damage to you, their resistance to those elements becomes zero for (%d+) seconds",
        |_| vec![flag("Condition:HaveTrickstersSmile")],
    ),
];
