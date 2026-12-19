//! Strikes, knockback, culling, and intimidation.

use pob_core::mod_db::ModFlags as MF;

use crate::mod_parser::modifier::{ModFields, ally_aura, base, enemy, flag, inc, max, more};
use crate::mod_parser::skill_type::{MELEE_SINGLE_TARGET, VAAL};
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::used_by_player;
use crate::mod_parser::tag::{
    any_cond, cond, enemy_cond, global_unscalable, mult_at_least, not_cond, not_skill_type,
    skill_type, stat_at_least_stat,
};
use crate::mod_parser::text::pascal;
use crate::mod_parser::weapons::WEAPON_MELEE;

pub(super) static CONTROL: &[Special] = &[
    // Strike Skills
    (
        "non%-vaal strike skills target (%d+) additional nearby enem[yi]e?s?",
        |c| {
            vec![
                base("AdditionalStrikeTarget", c.num(1))
                    .tag(skill_type(MELEE_SINGLE_TARGET))
                    .tag(not_skill_type(VAAL)),
            ]
        },
    ),
    // Knockback
    ("cannot knock enemies back", |_| {
        vec![flag("CannotKnockback")]
    }),
    (
        "knocks back enemies if you get a critical strike with a staff",
        |_| {
            vec![
                base("EnemyKnockbackChance", 100.0)
                    .flags(MF::STAFF)
                    .tag(cond("CriticalStrike")),
            ]
        },
    ),
    (
        "knocks back enemies if you get a critical strike with a bow",
        |_| {
            vec![
                base("EnemyKnockbackChance", 100.0)
                    .flags(MF::BOW)
                    .tag(cond("CriticalStrike")),
            ]
        },
    ),
    ("bow knockback at close range", |_| {
        vec![
            base("EnemyKnockbackChance", 100.0)
                .flags(MF::BOW)
                .tag(cond("AtCloseRange")),
        ]
    }),
    ("adds knockback during f?l?a?s?k? ?effect", |_| {
        vec![base("EnemyKnockbackChance", 100.0).tag(cond("UsingFlask"))]
    }),
    (
        "adds knockback to melee attacks during f?l?a?s?k? ?effect",
        |_| {
            vec![
                base("EnemyKnockbackChance", 100.0)
                    .flags(MF::MELEE)
                    .tag(cond("UsingFlask")),
            ]
        },
    ),
    ("knockback direction is reversed", |_| {
        vec![more("EnemyKnockbackDistance", -200.0)]
    }),
    // Culling
    ("culling strike", |_| {
        vec![max("CullPercent", 10.0).tag(global_unscalable())]
    }),
    ("culling strike with melee weapons", |_| {
        vec![
            max("CullPercent", 10.0)
                .flags(WEAPON_MELEE)
                .tag(global_unscalable()),
        ]
    }),
    ("melee weapon attacks have culling strike", |_| {
        vec![
            max("CullPercent", 10.0)
                .flags(MF::ATTACK | WEAPON_MELEE)
                .tag(global_unscalable()),
        ]
    }),
    ("culling strike during f?l?a?s?k? ?effect", |_| {
        vec![
            max("CullPercent", 10.0)
                .tag(cond("UsingFlask"))
                .tag(global_unscalable()),
        ]
    }),
    (
        "hits with this weapon have culling strike against bleeding enemies",
        |_| vec![max("CullPercent", 10.0).tag(enemy_cond("Bleeding"))],
    ),
    ("you have culling strike against cursed enemies", |_| {
        vec![max("CullPercent", 10.0).tag(enemy_cond("Cursed"))]
    }),
    ("critical strikes have culling strike", |_| {
        vec![max("CriticalCullPercent", 10.0)]
    }),
    ("your critical strikes have culling strike", |_| {
        vec![max("CriticalCullPercent", 10.0)]
    }),
    ("your spells have culling strike", |_| {
        vec![max("CullPercent", 10.0).flags(MF::SPELL)]
    }),
    ("bow attacks have culling strike", |_| {
        vec![max("CullPercent", 10.0).flags(MF::ATTACK | MF::BOW)]
    }),
    ("culling strike against burning enemies", |_| {
        vec![max("CullPercent", 10.0).tag(enemy_cond("Burning"))]
    }),
    ("culling strike against frozen enemies", |_| {
        vec![max("CullPercent", 10.0).tag(enemy_cond("Frozen"))]
    }),
    ("culling strike against marked enemy", |_| {
        vec![max("CullPercent", 10.0).tag(enemy_cond("Marked"))]
    }),
    ("nearby allies have culling strike", |_| {
        vec![ally_aura(max("CullPercent", 10.0))]
    }),
    ("hits that stun enemies have culling strike", |_| {
        vec![flag("Condition:maceMasteryStunCullSpecced")]
    }),
    // Intimidate
    ("permanently intimidate enemies on block", |_| {
        vec![enemy(flag("Condition:Intimidated")).tag(cond("BlockedRecently"))]
    }),
    (
        "with a murderous eye jewel socketed, intimidate enemies for (%d) seconds on hit with attacks",
        |_| {
            vec![
                enemy(flag("Condition:Intimidated")).tag(cond("HaveMurderousEyeJewelIn{SlotName}")),
            ]
        },
    ),
    ("enemies taunted by your warcries are intimidated", |_| {
        vec![
            enemy(flag("Condition:Intimidated").tag(cond("Taunted")))
                .tag(cond("UsedWarcryRecently")),
        ]
    }),
    (
        "intimidate enemies for (%d+) seconds on block while holding a shield",
        |_| {
            vec![
                enemy(flag("Condition:Intimidated"))
                    .tag(cond("BlockedRecently"))
                    .tag(cond("UsingShield")),
            ]
        },
    ),
    (
        "intimidate enemies on hit if you've cast (.-) in the past (%d+) seconds",
        |c| {
            vec![
                enemy(flag("Condition:Intimidated"))
                    .flags(MF::HIT)
                    .tag(cond(&format!("SelfCast{}", pascal(c.text(1))))),
            ]
        },
    ),
    (
        "intimidate enemies for (%d+) seconds on hit with attacks while at maximum endurance charges",
        |_| {
            vec![
                enemy(flag("Condition:Intimidated"))
                    .tag(stat_at_least_stat(
                        "EnduranceCharges",
                        "EnduranceChargesMax",
                    ))
                    .tag(cond("HitRecently")),
            ]
        },
    ),
    ("nearby enemies are intimidated while you have rage", |_| {
        vec![enemy(flag("Condition:Intimidated")).tag(mult_at_least("RageStack", 1.0))]
    }),
    (
        "your hits intimidate enemies for (%d+) seconds while you are using pride",
        |_| vec![enemy(flag("Condition:Intimidated")).tag(cond("AffectedByPride"))],
    ),
    (
        "skills supported by intensify have %+(%d) to maximum intensity",
        |c| vec![base("Multiplier:IntensityLimit", c.num(1))],
    ),
    (
        "spells which can gain intensity have %+(%d) to maximum intensity",
        |c| vec![base("Multiplier:IntensityLimit", c.num(1))],
    ),
    (
        "final repeat of spells has (%d+)%% increased area of effect",
        |c| {
            vec![
                inc("RepeatFinalAreaOfEffect", c.num(1))
                    .flags(MF::SPELL)
                    .tag(not_cond("CastOnFrostbolt"))
                    .tag(any_cond(&["averageRepeat", "alwaysFinalRepeat"])),
            ]
        },
    ),
    (
        "attacks you use yourself have (%d+)%% more attack speed",
        |c| {
            vec![
                more("Speed", c.num(1))
                    .flags(MF::ATTACK)
                    .tag(used_by_player()),
            ]
        },
    ),
    ("attacks you use yourself repeat an additional time", |_| {
        vec![
            base("RepeatCount", 1.0)
                .flags(MF::ATTACK)
                .tag(used_by_player())
                .tag(any_cond(&["averageRepeat", "alwaysFinalRepeat"])),
        ]
    }),
];
