//! Jewels.

use pob_core::mod_db::ModValue;

use crate::mod_parser::modifier::{
    ModFields, base, flag, inc, jewel_data, list, minion, more, skill_data,
};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{actor, cond, enemy_cond, mult, mults_at_least, not_cond, skill};
use crate::mod_parser::text::title;

pub(super) static JEWELS: &[Special] = &[
    // The radius jewels add these. Without an entry, the line would grant a skill.
    (
        "grants all bonuses of unallocated %a+ passive skills in radius",
        |_| Vec::new(),
    ),
    (
        "passives? ?s?k?i?l?l?s? in radius of ([%a%s']+) can be allocated without being connected to your tree",
        |c| {
            vec![
                jewel_data("impossibleEscapeKeystone", ModValue::from(c.text(1))),
                list(
                    "ImpossibleEscapeKeystones",
                    &[
                        ("key", ModValue::from(c.text(1))),
                        ("value", ModValue::Bool(true)),
                    ],
                ),
            ]
        },
    ),
    (
        "passives? ?s?k?i?l?l?s? in radius can be allocated without being connected to your tree",
        |_| vec![jewel_data("intuitiveLeapLike", ModValue::Bool(true))],
    ),
    (
        "keystone passive skills in radius can be allocated without being connected to your tree",
        |_| {
            vec![
                jewel_data("intuitiveLeapLike", ModValue::Bool(true)),
                jewel_data("intuitiveLeapKeystoneOnly", ModValue::Bool(true)),
            ]
        },
    ),
    ("affects passives in small ring", |_| {
        vec![jewel_data("radiusIndex", ModValue::Number(6.0))]
    }),
    ("affects passives in medium ring", |_| {
        vec![jewel_data("radiusIndex", ModValue::Number(7.0))]
    }),
    ("affects passives in large ring", |_| {
        vec![jewel_data("radiusIndex", ModValue::Number(8.0))]
    }),
    ("affects passives in very large ring", |_| {
        vec![jewel_data("radiusIndex", ModValue::Number(9.0))]
    }),
    ("affects passives in massive ring", |_| {
        vec![jewel_data("radiusIndex", ModValue::Number(10.0))]
    }),
    ("only affects passives in small ring", |_| {
        vec![jewel_data("radiusIndex", ModValue::Number(6.0))]
    }),
    ("only affects passives in medium ring", |_| {
        vec![jewel_data("radiusIndex", ModValue::Number(7.0))]
    }),
    ("only affects passives in large ring", |_| {
        vec![jewel_data("radiusIndex", ModValue::Number(8.0))]
    }),
    ("only affects passives in very large ring", |_| {
        vec![jewel_data("radiusIndex", ModValue::Number(9.0))]
    }),
    ("only affects passives in massive ring", |_| {
        vec![jewel_data("radiusIndex", ModValue::Number(10.0))]
    }),
    ("primordial", |_| {
        vec![base("Multiplier:PrimordialItem", 1.0)]
    }),
    ("spectres have a base duration of (%d+) seconds", |_| {
        vec![skill_data("duration", ModValue::Number(6.0)).tag(skill("Raise Spectre"))]
    }),
    (
        "iron flasks applied to you have (%d+)%% increased effect",
        |c| vec![inc("IronFlaskEffect", c.num(1)).tag(actor("player"))],
    ),
    (
        "granite flasks applied to you have (%d+)%% increased effect",
        |c| vec![inc("GraniteFlaskEffect", c.num(1)).tag(actor("player"))],
    ),
    (
        "ruby flasks applied to you have (%d+)%% increased effect",
        |c| vec![inc("RubyFlaskEffect", c.num(1)).tag(actor("player"))],
    ),
    (
        "sapphire flasks applied to you have (%d+)%% increased effect",
        |c| vec![inc("SapphireFlaskEffect", c.num(1)).tag(actor("player"))],
    ),
    (
        "topaz flasks applied to you have (%d+)%% increased effect",
        |c| vec![inc("TopazFlaskEffect", c.num(1)).tag(actor("player"))],
    ),
    ("flasks applied to you have (%d+)%% increased effect", |c| {
        vec![inc("FlaskEffect", c.num(1)).tag(actor("player"))]
    }),
    (
        "flasks applied to you have (%d+)%% increased effect per level",
        |c| {
            vec![
                inc("FlaskEffect", c.num(1))
                    .tag(actor("player"))
                    .tag(mult("Level")),
            ]
        },
    ),
    (
        "equipped magic flasks have (%d+)%% increased effect on you if no flasks are adjacent to them",
        |c| vec![inc("MagicFlaskNoAdjacentEffect", c.num(1))],
    ),
    (
        "while a unique enemy is in your presence, flasks applied to you have (%d+)%% increased effect",
        |c| {
            vec![
                inc("FlaskEffect", c.num(1))
                    .tag(enemy_cond("RareOrUnique"))
                    .tag(actor("player")),
            ]
        },
    ),
    (
        "while a pinnacle atlas boss is in your presence, flasks applied to you have (%d+)%% increased effect",
        |c| {
            vec![
                inc("FlaskEffect", c.num(1))
                    .tag(enemy_cond("PinnacleBoss"))
                    .tag(actor("player")),
            ]
        },
    ),
    (
        "magic utility flasks applied to you have (%d+)%% increased effect",
        |c| vec![inc("MagicUtilityFlaskEffect", c.num(1)).tag(actor("player"))],
    ),
    ("flasks applied to you have (%d+)%% reduced effect", |c| {
        vec![inc("FlaskEffect", -c.num(1)).tag(actor("player"))]
    }),
    (
        "tinctures applied to you have (%d+)%% increased effect",
        |c| vec![inc("TinctureEffect", c.num(1)).tag(actor("player"))],
    ),
    (
        "tinctures applied to you have (%d+)%% increased effect if you've used a life flask recently",
        |c| {
            vec![
                inc("TinctureEffect", c.num(1))
                    .tag(actor("player"))
                    .tag(cond("UsingLifeFlask")),
            ]
        },
    ),
    (
        "tinctures applied to you have (%d+)%% increased effect while affected by no flasks",
        |c| {
            vec![
                inc("TinctureEffect", c.num(1))
                    .tag(actor("player"))
                    .tag(not_cond("UsingFlask")),
            ]
        },
    ),
    (
        "tinctures have (%d+)%% increased effect while at or above (%d+) stacks of mana burn",
        |c| {
            vec![inc("TinctureEffect", c.num(1)).tag(mults_at_least(
                &["ManaBurnStacks", "WeepingWoundsStacks"],
                c.num(2),
            ))]
        },
    ),
    (
        "tinctures applied to you have (%d+)%% reduced mana burn rate",
        |c| vec![inc("TinctureManaBurnRate", -c.num(1)).tag(actor("player"))],
    ),
    (
        "tinctures applied to you have (%d+)%% less mana burn rate",
        |c| vec![more("TinctureManaBurnRate", -c.num(1)).tag(actor("player"))],
    ),
    (
        "the first (%d+) mana burn applied to you have no effect",
        |c| vec![base("EffectiveManaBurnStacks", -c.num(1)).tag(actor("player"))],
    ),
    (
        "tinctures deactivate when you have (%d+) or more mana burn",
        |c| vec![base("MaxManaBurnStacks", c.num(1))],
    ),
    (
        "tinctures inflict weeping wounds instead of mana burn",
        |_| vec![flag("Condition:WeepingWoundsInsteadOfManaBurn")],
    ),
    ("tincture effects also apply to ranged weapons", |_| {
        vec![flag("TinctureRangedWeapons")]
    }),
    ("you can have an additional tincture active", |_| {
        vec![base("TinctureLimit", 1.0)]
    }),
    ("you can have (%d+) additional tinctures active", |c| {
        vec![base("TinctureLimit", c.num(1))]
    }),
    ("(%d+)%% increased tincture cooldown recovery rate", |c| {
        vec![inc("TinctureCooldownRecovery", c.num(1))]
    }),
    ("adds (%d+) passive skills", |c| {
        vec![jewel_data(
            "clusterJewelNodeCount",
            ModValue::Number(c.num(1)),
        )]
    }),
    ("grows four random passive skills when anointed", |_| {
        Vec::new()
    }),
    (
        "passive skills grown are influenced by oils used when anointing",
        |_| Vec::new(),
    ),
    ("1 added passive skill is a jewel socket", |_| {
        vec![jewel_data("clusterJewelSocketCount", ModValue::Number(1.0))]
    }),
    ("(%d+) added passive skills are jewel sockets", |c| {
        vec![jewel_data(
            "clusterJewelSocketCount",
            ModValue::Number(c.num(1)),
        )]
    }),
    ("adds (%d+) jewel socket passive skills", |c| {
        vec![jewel_data(
            "clusterJewelSocketCountOverride",
            ModValue::Number(c.num(1)),
        )]
    }),
    (
        "adds (%d+) small passive skills? which grants? nothing",
        |c| {
            vec![jewel_data(
                "clusterJewelNothingnessCount",
                ModValue::Number(c.num(1)),
            )]
        },
    ),
    ("added small passive skills grant nothing", |_| {
        vec![jewel_data(
            "clusterJewelSmallsAreNothingness",
            ModValue::Bool(true),
        )]
    }),
    (
        "added small passive skills have (%d+)%% increased effect",
        |c| {
            vec![jewel_data(
                "clusterJewelIncEffect",
                ModValue::Number(c.num(1)),
            )]
        },
    ),
    (
        "this jewel's socket has (%d+)%% increased effect per allocated passive skill between it and your class' starting location",
        |c| {
            vec![jewel_data(
                "jewelIncEffectFromClassStart",
                ModValue::Number(c.num(1)),
            )]
        },
    ),
    (
        "(%d+)%% increased effect of jewel socket passive skills containing corrupted (m?r?ag?r?i?e?c?) jewels, if not from cluster jewels",
        |c| {
            vec![jewel_data(
                &format!("corrupted{}JewelIncEffect", title(c.text(2))),
                ModValue::Number(c.num(1)),
            )]
        },
    ),
    (
        "(%d+)%% increased effect of jewel socket passive skills containing corrupted (m?r?ag?r?i?e?c?) jewels",
        |c| {
            vec![jewel_data(
                &format!("corrupted{}JewelIncEffect", title(c.text(2))),
                ModValue::Number(c.num(1)),
            )]
        },
    ),
    (
        "with a ghastly eye jewel socketed, minions have %+(%d+) to accuracy rating",
        |c| vec![minion(base("Accuracy", c.num(1))).tag(cond("HaveGhastlyEyeJewelIn{SlotName}"))],
    ),
    (
        "with a ghastly eye jewel socketed, minions have (%d+)%% chance to gain unholy might on hit with spells",
        |_| {
            vec![
                minion(flag("Condition:UnholyMight").tag(cond("HitSpellRecently")))
                    .tag(cond("HaveGhastlyEyeJewelIn{SlotName}")),
            ]
        },
    ),
    (
        "with a hypnotic eye jewel socketed, gain arcane surge on hit with spells",
        |_| {
            vec![
                flag("Condition:ArcaneSurge")
                    .tag(cond("HitSpellRecently"))
                    .tag(cond("HaveHypnoticEyeJewelIn{SlotName}")),
            ]
        },
    ),
];
