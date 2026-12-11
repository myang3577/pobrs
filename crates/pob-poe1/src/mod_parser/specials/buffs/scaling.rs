//! Buffs that scale with another value, and luck.

use pob_core::mod_db::ModFlags as MF;

use crate::mod_parser::modifier::{ModFields, ally_aura, base, flag, inc, minion};
use crate::mod_parser::skill_type::{APPLIES_CURSE, AURA};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    TagFields, cond, global_limit, mult, not_skill_type, per_stat, skill_exact, skill_type,
};

pub(super) static SCALING: &[Special] = &[
    (
        "aura buffs from skills have (%d+)%% increased effect on you for each herald affecting you, up to (%d+)%%",
        |c| {
            vec![inc("SkillAuraEffectOnSelf", c.num(1)).tag([
                mult("Herald"),
                global_limit(c.num(2), "PurposefulHarbinger"),
            ])]
        },
    ),
    (
        "auras from your skills have (%d+)%% increased effect on you for each herald affecting you, up to (%d+)%%",
        |c| {
            vec![inc("SkillAuraEffectOnSelf", c.num(1)).tag([
                mult("Herald"),
                global_limit(c.num(2), "PurposefulHarbinger"),
            ])]
        },
    ),
    (
        "(%d+)%% increased area of effect per power charge, up to a maximum of (%d+)%%",
        |c| {
            vec![
                inc("AreaOfEffect", c.num(1))
                    .tag([mult("PowerCharge"), global_limit(c.num(2), "VastPower")]),
            ]
        },
    ),
    (
        "(%d+)%% increased area of effect per second you've been stationary, up to a maximum of (%d+)%%",
        |c| {
            vec![inc("AreaOfEffect", c.num(1)).tag([
                mult("StationarySeconds").limit_total(),
                global_limit(c.num(2), "ExpansiveMight"),
            ])]
        },
    ),
    (
        "(%d+)%% increased chaos damage per (%d+) maximum mana, up to a maximum of (%d+)%%",
        |c| {
            vec![inc("ChaosDamage", c.num(1)).tag([
                per_stat("Mana").div(c.num(2)),
                global_limit(c.num(3), "DarkIdeation"),
            ])]
        },
    ),
    (
        "minions have %+(%d+)%% to damage over time multiplier per ghastly eye jewel affecting you, up to a maximum of %+(%d+)%%",
        |c| {
            vec![minion(base("DotMultiplier", c.num(1)).tag([
                mult("GhastlyEyeJewel").actor("parent"),
                global_limit(c.num(2), "AmanamuGaze"),
            ]))]
        },
    ),
    (
        "(%d+)%% increased effect of arcane surge on you per hypnotic eye jewel affecting you, up to a maximum of (%d+)%%",
        |c| {
            vec![inc("ArcaneSurgeEffect", c.num(1)).tag([
                mult("HypnoticEyeJewel"),
                global_limit(c.num(2), "KurgalGaze"),
            ])]
        },
    ),
    (
        "(%d+)%% increased main hand critical strike chance per murderous eye jewel affecting you, up to a maximum of (%d+)%%",
        |c| {
            vec![
                inc("CritChance", c.num(1))
                    .tag([
                        mult("MurderousEyeJewel"),
                        global_limit(c.num(2), "TecrodGazeMainHand"),
                    ])
                    .tag(cond("MainHandAttack")),
            ]
        },
    ),
    (
        "%+(%d+)%% to off hand critical strike multiplier per murderous eye jewel affecting you, up to a maximum of %+(%d+)%%",
        |c| {
            vec![
                base("CritMultiplier", c.num(1))
                    .tag([
                        mult("MurderousEyeJewel"),
                        global_limit(c.num(2), "TecrodGazeOffHand"),
                    ])
                    .tag(cond("OffHandAttack")),
            ]
        },
    ),
    ("nearby allies' damage with hits is lucky", |_| {
        vec![ally_aura(flag("LuckyHits"))]
    }),
    ("your damage with hits is lucky", |_| {
        vec![flag("LuckyHits")]
    }),
    ("your damage with hits is lucky while on low life", |_| {
        vec![flag("LuckyHits").tag(cond("LowLife"))]
    }),
    (
        "damage with hits is lucky while your offhand is magic",
        |_| vec![flag("LuckyHits").tag(cond("MagicItemInWeapon 2"))],
    ),
    ("damage with hits is unlucky", |_| vec![flag("UnluckyHits")]),
    ("chaos damage with hits is lucky", |_| {
        vec![flag("ChaosLuckyHits")]
    }),
    (
        "lightning damage with hits is lucky if you[' ]h?a?ve blocked spell damage recently",
        |_| vec![flag("LightningLuckHits").tag(cond("BlockedSpellRecently"))],
    ),
    (
        "elemental damage with hits is lucky while you are shocked",
        |_| vec![flag("ElementalLuckHits").tag(cond("Shocked"))],
    ),
    (
        "your lucky or unlucky effects are instead unexciting",
        |_| vec![flag("Unexciting")],
    ),
    ("allies' aura buffs do not affect you", |_| {
        vec![flag("AlliesAurasCannotAffectSelf")]
    }),
    (
        "(%d+)%% increased effect of non%-curse auras from your skills on enemies",
        |c| {
            vec![
                inc("DebuffEffect", c.num(1))
                    .tag(skill_type(AURA))
                    .tag(not_skill_type(APPLIES_CURSE)),
                inc("AuraEffect", c.num(1)).tag(skill_exact("Death Aura")),
            ]
        },
    ),
    (
        "nearby allies have (%d+)%% increased defences per (%d+) strength you have",
        |c| vec![ally_aura(inc("Defences", c.num(1))).tag(per_stat("Str").div(c.num(2)))],
    ),
    (
        "nearby allies have %+(%d+)%% to critical strike multiplier per (%d+) dexterity you have",
        |c| vec![ally_aura(base("CritMultiplier", c.num(1))).tag(per_stat("Dex").div(c.num(2)))],
    ),
    (
        "nearby allies have (%d+)%% increased cast speed per (%d+) intelligence you have",
        |c| {
            vec![
                ally_aura(inc("Speed", c.num(1)).flags(MF::CAST))
                    .tag(per_stat("Int").div(c.num(2))),
            ]
        },
    ),
    (
        "quicksilver flasks you use also apply to nearby allies",
        |_| vec![flag("QuickSilverAppliesToAllies")],
    ),
    // Conditional Player Quantity / Rarity
    (
        "(%d+)%% increased quantity of items dropped by slain normal enemies",
        |c| vec![inc("LootQuantityNormalEnemies", c.num(1))],
    ),
    (
        "(%d+)%% increased rarity of items dropped by slain magic enemies",
        |c| vec![inc("LootRarityMagicEnemies", c.num(1))],
    ),
];
