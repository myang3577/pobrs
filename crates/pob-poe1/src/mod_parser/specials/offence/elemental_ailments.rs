//! Elemental ailments.

use pob_core::mod_db::ModFlags as MF;

use crate::mod_parser::modifier::{ModFields, base, enemy, flag, inc, max};
use crate::mod_parser::skill_type::RANDOM_ELEMENT;
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    TagFields, cond, enemy_cond, mult, not_cond, skill_type, skills, slot_number,
};
use crate::mod_parser::text::title;

pub(super) static ELEMENTAL_AILMENTS: &[Special] = &[
    (
        "drops shocked ground while moving, lasting (%d+) seconds",
        |_| vec![base("ShockBase", 15.0).tag(enemy_cond("OnShockedGround"))],
    ),
    (
        "drops scorched ground while moving, lasting (%d+) seconds",
        |_| vec![base("ScorchBase", 10.0).tag(enemy_cond("OnScorchedGround"))],
    ),
    (
        "drops brittle ground while moving, lasting (%d+) seconds",
        |_| vec![base("BrittleBase", 2.0).tag(enemy_cond("OnBrittleGround"))],
    ),
    (
        "drops sapped ground while moving, lasting (%d+) seconds",
        |_| vec![base("SapBase", 6.0).tag(enemy_cond("OnSappedGround"))],
    ),
    (
        "while a unique enemy is in your presence, drops shocked ground while moving, lasting (%d+) seconds",
        |_| {
            vec![
                base("ShockBase", 15.0)
                    .tag([enemy_cond("OnShockedGround"), enemy_cond("RareOrUnique")]),
            ]
        },
    ),
    (
        "while a unique enemy is in your presence, drops scorched ground while moving, lasting (%d+) seconds",
        |_| {
            vec![
                base("ScorchBase", 10.0)
                    .tag([enemy_cond("OnScorchedGround"), enemy_cond("RareOrUnique")]),
            ]
        },
    ),
    (
        "while a unique enemy is in your presence, drops brittle ground while moving, lasting (%d+) seconds",
        |_| {
            vec![
                base("BrittleBase", 2.0)
                    .tag([enemy_cond("OnBrittleGround"), enemy_cond("RareOrUnique")]),
            ]
        },
    ),
    (
        "while a unique enemy is in your presence, drops sapped ground while moving, lasting (%d+) seconds",
        |_| {
            vec![
                base("SapBase", 6.0)
                    .tag([enemy_cond("OnSappedGround"), enemy_cond("RareOrUnique")]),
            ]
        },
    ),
    (
        "while a pinnacle atlas boss is in your presence, drops shocked ground while moving, lasting (%d+) seconds",
        |_| {
            vec![
                base("ShockBase", 15.0)
                    .tag([enemy_cond("OnShockedGround"), enemy_cond("PinnacleBoss")]),
            ]
        },
    ),
    (
        "while a pinnacle atlas boss is in your presence, drops scorched ground while moving, lasting (%d+) seconds",
        |_| {
            vec![
                base("ScorchBase", 10.0)
                    .tag([enemy_cond("OnScorchedGround"), enemy_cond("PinnacleBoss")]),
            ]
        },
    ),
    (
        "while a pinnacle atlas boss is in your presence, drops brittle ground while moving, lasting (%d+) seconds",
        |_| {
            vec![
                base("BrittleBase", 2.0)
                    .tag([enemy_cond("OnBrittleGround"), enemy_cond("PinnacleBoss")]),
            ]
        },
    ),
    (
        "while a pinnacle atlas boss is in your presence, drops sapped ground while moving, lasting (%d+) seconds",
        |_| {
            vec![
                base("SapBase", 6.0)
                    .tag([enemy_cond("OnSappedGround"), enemy_cond("PinnacleBoss")]),
            ]
        },
    ),
    (
        "%+(%d+)%% chance to ignite, freeze, shock, and poison cursed enemies",
        |c| {
            vec![
                base("EnemyIgniteChance", c.num(1)).tag(enemy_cond("Cursed")),
                base("EnemyFreezeChance", c.num(1)).tag(enemy_cond("Cursed")),
                base("EnemyShockChance", c.num(1)).tag(enemy_cond("Cursed")),
                base("PoisonChance", c.num(1)).tag(enemy_cond("Cursed")),
            ]
        },
    ),
    (
        "you have scorching conflux, brittle conflux and sapping conflux while your two highest attributes are equal",
        |_| {
            vec![
                base("EnemyScorchChance", 100.0).tag(cond("TwoHighestAttributesEqual")),
                base("EnemyBrittleChance", 100.0).tag(cond("TwoHighestAttributesEqual")),
                base("EnemySapChance", 100.0).tag(cond("TwoHighestAttributesEqual")),
                flag("PhysicalCanScorch").tag(cond("TwoHighestAttributesEqual")),
                flag("LightningCanScorch").tag(cond("TwoHighestAttributesEqual")),
                flag("ColdCanScorch").tag(cond("TwoHighestAttributesEqual")),
                flag("ChaosCanScorch").tag(cond("TwoHighestAttributesEqual")),
                flag("PhysicalCanBrittle").tag(cond("TwoHighestAttributesEqual")),
                flag("LightningCanBrittle").tag(cond("TwoHighestAttributesEqual")),
                flag("FireCanBrittle").tag(cond("TwoHighestAttributesEqual")),
                flag("ChaosCanBrittle").tag(cond("TwoHighestAttributesEqual")),
                flag("PhysicalCanSap").tag(cond("TwoHighestAttributesEqual")),
                flag("ColdCanSap").tag(cond("TwoHighestAttributesEqual")),
                flag("FireCanSap").tag(cond("TwoHighestAttributesEqual")),
                flag("ChaosCanSap").tag(cond("TwoHighestAttributesEqual")),
            ]
        },
    ),
    (
        "all damage from cold snap and creeping frost can sap",
        |_| {
            vec![
                flag("PhysicalCanSap").tag(skills(&["Cold Snap", "Creeping Frost"])),
                flag("ColdCanSap").tag(skills(&["Cold Snap", "Creeping Frost"])),
                flag("FireCanSap").tag(skills(&["Cold Snap", "Creeping Frost"])),
                flag("ChaosCanSap").tag(skills(&["Cold Snap", "Creeping Frost"])),
            ]
        },
    ),
    (
        "always inflict scorch, brittle and sapped with elemental hit and wild strike hits",
        |_| {
            vec![
                base("EnemyScorchChance", 100.0).tag(skills(&["Elemental Hit", "Wild Strike"])),
                base("EnemyBrittleChance", 100.0).tag(skills(&["Elemental Hit", "Wild Strike"])),
                base("EnemySapChance", 100.0).tag(skills(&["Elemental Hit", "Wild Strike"])),
            ]
        },
    ),
    (
        "hits with prismatic skills always ?i?n?f?l?i?c?t? (%w+)",
        |c| {
            vec![
                base(&format!("Enemy{}Chance", title(c.text(1))), 100.0)
                    .flags(MF::HIT)
                    .tag(skill_type(RANDOM_ELEMENT)),
            ]
        },
    ),
    (
        "critical strikes do not inherently [ia][np][fp]l[yi]c?t? non%-damaging ailments",
        |_| {
            vec![
                flag("CritsDontAlwaysChill"),
                flag("CritsDontAlwaysFreeze"),
                flag("CritsDontAlwaysShock"),
            ]
        },
    ),
    ("critical strikes do not inherently ignite", |_| {
        vec![flag("CritsDontAlwaysIgnite")]
    }),
    ("always scorch while affected by anger", |_| {
        vec![base("EnemyScorchChance", 100.0).tag(cond("AffectedByAnger"))]
    }),
    ("always inflict brittle while affected by hatred", |_| {
        vec![base("EnemyBrittleChance", 100.0).tag(cond("AffectedByHatred"))]
    }),
    ("always sap while affected by wrath", |_| {
        vec![base("EnemySapChance", 100.0).tag(cond("AffectedByWrath"))]
    }),
    ("(%d+)%% chance to sap enemies in chilling areas", |c| {
        vec![base("EnemySapChance", c.num(1)).tag(enemy_cond("InChillingArea"))]
    }),
    (
        "(%d+)%% chance for cold snap and creeping frost to sap enemies in chilling areas",
        |c| {
            vec![
                base("EnemySapChance", c.num(1))
                    .tag(skills(&["Cold Snap", "Creeping Frost"]))
                    .tag(enemy_cond("InChillingArea")),
            ]
        },
    ),
    (
        "drops burning ground while moving, dealing (%d+) fire damage per second for %d+ seconds",
        |c| vec![base("DropsBurningGround", c.num(1))],
    ),
    (
        "take (%d+) fire damage per second while flame%-touched",
        |c| vec![base("FireDegen", c.num(1)).tag(cond("AffectedByApproachingFlames"))],
    ),
    ("gain adrenaline when you become flame%-touched", |_| {
        vec![flag("Condition:Adrenaline").tag(cond("AffectedByApproachingFlames"))]
    }),
    (
        "lose adrenaline when you cease to be flame%-touched",
        |_| Vec::new(),
    ),
    (
        "modifiers to ignite duration on you apply to all elemental ailments",
        |_| vec![flag("IgniteDurationAppliesToElementalAilments")],
    ),
    (
        "(%d+)%% increased duration of ailments of types you haven't inflicted recently",
        |c| {
            vec![
                inc("EnemyFreezeDuration", c.num(1)).tag(not_cond("FrozenEnemyRecently")),
                inc("EnemyChillDuration", c.num(1)).tag(not_cond("FrozenEnemyRecently")),
                inc("EnemyIgniteDuration", c.num(1)).tag(not_cond("IgnitedEnemyRecently")),
                inc("EnemyShockDuration", c.num(1)).tag(not_cond("ShockedEnemyRecently")),
                inc("EnemyBleedDuration", c.num(1)).tag(not_cond("CausedBleedingRecently")),
                inc("EnemyPoisonDuration", c.num(1)).tag(not_cond("PoisonedEnemyRecently")),
            ]
        },
    ),
    (
        "chance to avoid being shocked applies to all elemental ailments",
        |_| vec![flag("ShockAvoidAppliesToElementalAilments")],
    ),
    // typo / old wording change
    (
        "modifiers to chance to avoid being shocked apply to all elemental ailments",
        |_| vec![flag("ShockAvoidAppliesToElementalAilments")],
    ),
    (
        "enemies permanently take (%d+)%% increased damage for each second they've ever been frozen by you, up to a maximum of (%d+)%%",
        |c| {
            vec![enemy(
                inc("DamageTaken", c.num(1))
                    .tag(cond("FrozenByYou"))
                    .tag(mult("FrozenByYouSeconds").limit(c.num(2) / c.num(1))),
            )]
        },
    ),
    (
        "enemies permanently take (%d+)%% increased damage for each second they've ever been chilled by you, up to a maximum of (%d+)%%",
        |c| {
            vec![enemy(
                inc("DamageTaken", c.num(1))
                    .tag(cond("ChilledByYou"))
                    .tag(mult("ChilledByYouSeconds").limit(c.num(2) / c.num(1))),
            )]
        },
    ),
    (
        "modifiers to chance to suppress spell damage also apply to chance to avoid elemental ailments at (%d+)%% of their value",
        |c| {
            vec![
                base("SpellSuppressionAppliesToAilmentAvoidancePercent", c.num(1)),
                flag("SpellSuppressionAppliesToAilmentAvoidance"),
            ]
        },
    ),
    (
        "modifiers to chance to suppress spell damage also apply to chance to defend with (%d+)%% of armour at (%d+)%% of their value",
        |c| {
            vec![
                max(
                    "SpellSuppressionAppliesToChanceToDefendWithArmourPercentArmour",
                    c.num(1),
                ),
                max(
                    "SpellSuppressionAppliesToChanceToDefendWithArmourPercent",
                    c.num(2),
                ),
                flag("SpellSuppressionAppliesToChanceToDefendWithArmour"),
            ]
        },
    ),
    (
        "enemies chilled by your hits have damage taken increased by chill effect",
        |_| vec![flag("ChillEffectIncDamageTaken")],
    ),
    (
        "enemies chilled by your hits have cold damage taken increased by chill effect",
        |_| vec![flag("ChillEffectIncColdDamageTaken")],
    ),
    (
        "enemies in your chilling areas have cold damage taken increased by chill effect",
        |_| vec![flag("ChillingAreaIncColdDamageTaken").tag(enemy_cond("InChillingArea"))],
    ),
    (
        "left ring slot: your chilling skitterbot's aura applies socketed h?e?x? ?curse instead",
        |_| vec![flag("SkitterbotsCannotChill").tag(slot_number(1))],
    ),
    (
        "right ring slot: your shocking skitterbot's aura applies socketed h?e?x? ?curse instead",
        |_| vec![flag("SkitterbotsCannotShock").tag(slot_number(2))],
    ),
    (
        "summon skitterbots also summons a scorching skitterbot",
        |_| vec![flag("ScorchingSkitterbot")],
    ),
    (
        "summoned skitterbots' auras affect you as well as enemies",
        |_| vec![flag("SkitterbotAffectPlayer")],
    ),
    (
        "(%d+)%% increased effect of non%-damaging ailments inflicted by summoned skitterbots",
        |c| vec![inc("SkitterbotAilmentEffect", c.num(1))],
    ),
];
