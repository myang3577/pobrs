//! Immunity to ailments and stun.

use crate::mod_parser::modifier::{ModFields, ally_aura, flag, more};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    cond, global_unscalable, mult_at_least, not_cond, stat_at_least, stat_at_least_stat,
};
use crate::mod_parser::text::{pascal, title};

pub(super) static IMMUNITY: &[Special] = &[
    ("cannot be stunned while bleeding", |_| {
        vec![flag("StunImmune").tag(cond("Bleeding"))]
    }),
    ("cannot be stunned when on low life", |_| {
        vec![flag("StunImmune").tag(cond("LowLife"))]
    }),
    ("cannot be stunned if you haven't been hit recently", |_| {
        vec![flag("StunImmune").tag(not_cond("BeenHitRecently"))]
    }),
    (
        "cannot be stunned if you have at least (%d+) crab barriers",
        |c| vec![flag("StunImmune").tag(stat_at_least("CrabBarriers", c.num(1)))],
    ),
    ("cannot be stunned if (%d+) (%a+) items are equipped", |c| {
        vec![flag("StunImmune").tag(mult_at_least(
            &format!("{}Item", title(c.text(2))),
            c.num(1),
        ))]
    }),
    ("cannot be blinded", |_| {
        vec![flag("Condition:CannotBeBlinded"), flag("BlindImmune")]
    }),
    ("cannot be blinded while affected by precision", |_| {
        vec![
            flag("Condition:CannotBeBlinded").tag(cond("AffectedByPrecision")),
            flag("BlindImmune").tag(cond("AffectedByPrecision")),
        ]
    }),
    ("cannot be knocked back", |_| vec![flag("KnockbackImmune")]),
    ("cannot be shocked", |_| vec![flag("ShockImmune")]),
    ("immun[ei]t?y? to shock", |_| vec![flag("ShockImmune")]),
    ("cannot be frozen", |_| vec![flag("FreezeImmune")]),
    ("cannot be frozen if (%d+) (%a+) items are equipped", |c| {
        vec![flag("FreezeImmune").tag(mult_at_least(
            &format!("{}Item", title(c.text(2))),
            c.num(1),
        ))]
    }),
    ("immun[ei]t?y? to freeze", |_| vec![flag("FreezeImmune")]),
    ("cannot be chilled", |_| vec![flag("ChillImmune")]),
    ("immun[ei]t?y? to chill", |_| vec![flag("ChillImmune")]),
    ("cannot be ignited", |_| vec![flag("IgniteImmune")]),
    ("immun[ei]t?y? to ignite", |_| vec![flag("IgniteImmune")]),
    ("immune to ignite while affected by purity of fire", |_| {
        vec![flag("IgniteImmune").tag(cond("AffectedByPurityofFire"))]
    }),
    ("immune to freeze while affected by purity of ice", |_| {
        vec![flag("FreezeImmune").tag(cond("AffectedByPurityofIce"))]
    }),
    (
        "immune to shock while affected by purity of lightning",
        |_| vec![flag("ShockImmune").tag(cond("AffectedByPurityofLightning"))],
    ),
    (
        "critical strikes against you do not inherently inflict elemental ailments",
        |_| vec![flag("CritsOnYouDontAlwaysApplyElementalAilments")],
    ),
    (
        "cannot be ignited while at maximum endurance charges",
        |_| {
            vec![
                flag("IgniteImmune")
                    .tag(stat_at_least_stat(
                        "EnduranceCharges",
                        "EnduranceChargesMax",
                    ))
                    .tag(global_unscalable()),
            ]
        },
    ),
    (
        "grants immunity to ignite for (%d+) seconds if used while ignited",
        |_| vec![flag("IgniteImmune").tag(cond("UsingFlask"))],
    ),
    (
        "grants immunity to bleeding for (%d+) seconds if used while bleeding",
        |_| vec![flag("BleedImmune").tag(cond("UsingFlask"))],
    ),
    (
        "grants immunity to corrupted blood for (%d+) seconds if used while affected by corrupted blood",
        |_| vec![flag("CorruptedBloodImmune").tag(cond("UsingFlask"))],
    ),
    (
        "grants immunity to poison for (%d+) seconds if used while poisoned",
        |_| vec![flag("PoisonImmune").tag(cond("UsingFlask"))],
    ),
    (
        "grants immunity to freeze for (%d+) seconds if used while frozen",
        |_| vec![flag("FreezeImmune").tag(cond("UsingFlask"))],
    ),
    (
        "grants immunity to chill for (%d+) seconds if used while chilled",
        |_| vec![flag("ChillImmune").tag(cond("UsingFlask"))],
    ),
    (
        "grants immunity to shock for (%d+) seconds if used while shocked",
        |_| vec![flag("ShockImmune").tag(cond("UsingFlask"))],
    ),
    ("cannot be chilled while at maximum frenzy charges", |_| {
        vec![flag("ChillImmune").tag(stat_at_least_stat("FrenzyCharges", "FrenzyChargesMax"))]
    }),
    ("cannot be shocked while at maximum power charges", |_| {
        vec![flag("ShockImmune").tag(stat_at_least_stat("PowerCharges", "PowerChargesMax"))]
    }),
    (
        "you cannot be shocked while at maximum endurance charges",
        |_| {
            vec![flag("ShockImmune").tag(stat_at_least_stat(
                "EnduranceCharges",
                "EnduranceChargesMax",
            ))]
        },
    ),
    ("you cannot be shocked while chilled", |_| {
        vec![flag("ShockImmune").tag(cond("Chilled"))]
    }),
    ("you cannot be shocked while frozen", |_| {
        vec![flag("ShockImmune").tag(cond("Frozen"))]
    }),
    ("cannot be shocked while chilled", |_| {
        vec![flag("ShockImmune").tag(cond("Chilled"))]
    }),
    (
        "cannot be shocked if intelligence is higher than strength",
        |_| vec![flag("ShockImmune").tag(cond("IntHigherThanStr"))],
    ),
    (
        "cannot be frozen if dexterity is higher than intelligence",
        |_| vec![flag("FreezeImmune").tag(cond("DexHigherThanInt"))],
    ),
    (
        "cannot be frozen if energy shield recharge has started recently",
        |_| vec![flag("FreezeImmune").tag(cond("EnergyShieldRechargeRecently"))],
    ),
    (
        "cannot be ignited if strength is higher than dexterity",
        |_| vec![flag("IgniteImmune").tag(cond("StrHigherThanDex"))],
    ),
    ("cannot be chilled while burning", |_| {
        vec![flag("ChillImmune").tag(cond("Burning"))]
    }),
    ("cannot be chilled while you have onslaught", |_| {
        vec![flag("ChillImmune").tag(cond("Onslaught"))]
    }),
    ("cannot be chilled during onslaught", |_| {
        vec![flag("ChillImmune").tag(cond("Onslaught"))]
    }),
    (
        "cannot be frozen or chilled if you've used a fire skill recently",
        |_| {
            vec![
                flag("FreezeImmune").tag(cond("UsedFireSkillRecently")),
                flag("ChillImmune").tag(cond("UsedFireSkillRecently")),
            ]
        },
    ),
    ("cannot be inflicted with bleeding", |_| {
        vec![flag("BleedImmune")]
    }),
    ("bleeding cannot be inflicted on you", |_| {
        vec![flag("BleedImmune")]
    }),
    ("you are immune to bleeding", |_| vec![flag("BleedImmune")]),
    (
        "immune to bleeding if equipped helmet has higher armour than evasion rating",
        |_| vec![flag("BleedImmune").tag(cond("HelmetArmourHigherThanEvasion"))],
    ),
    (
        "immune to poison if equipped helmet has higher evasion rating than armour",
        |_| vec![flag("PoisonImmune").tag(cond("HelmetEvasionHigherThanArmour"))],
    ),
    (
        "immun[ei]t?y? to bleeding and corrupted blood during f?l?a?s?k? ?effect",
        |_| {
            vec![
                flag("BleedImmune").tag(cond("UsingFlask")),
                flag("CorruptedBloodImmune").tag(cond("UsingFlask")),
            ]
        },
    ),
    ("immun[ei]t?y? to poison", |_| vec![flag("PoisonImmune")]),
    ("cannot be poisoned", |_| vec![flag("PoisonImmune")]),
    ("cannot be poisoned while bleeding", |_| {
        vec![flag("PoisonImmune").tag(cond("Bleeding"))]
    }),
    ("immun[ei]t?y? to poison during f?l?a?s?k? ?effect", |_| {
        vec![flag("PoisonImmune").tag(cond("UsingFlask"))]
    }),
    ("immun[ei]t?y? to shock during f?l?a?s?k? ?effect", |_| {
        vec![flag("ShockImmune").tag(cond("UsingFlask"))]
    }),
    (
        "immun[ei]t?y? to freeze and chill during f?l?a?s?k? ?effect",
        |_| {
            vec![
                flag("FreezeImmune").tag(cond("UsingFlask")),
                flag("ChillImmune").tag(cond("UsingFlask")),
            ]
        },
    ),
    ("immun[ei]t?y? to freeze and chill while ignited", |_| {
        vec![
            flag("FreezeImmune").tag(cond("Ignited")),
            flag("ChillImmune").tag(cond("Ignited")),
        ]
    }),
    ("immun[ei]t?y? to ignite during f?l?a?s?k? ?effect", |_| {
        vec![flag("IgniteImmune").tag(cond("UsingFlask"))]
    }),
    (
        "immun[ei]t?y? to bleeding during f?l?a?s?k? ?effect",
        |_| vec![flag("BleedImmune").tag(cond("UsingFlask"))],
    ),
    ("immun[ei]t?y? to curses during f?l?a?s?k? ?effect", |_| {
        vec![flag("CurseImmune").tag(cond("UsingFlask"))]
    }),
    ("immun[ei]t?y? to curses while channelling", |_| {
        vec![flag("CurseImmune").tag(cond("Channelling"))]
    }),
    (
        "you are unaffected by (.+) if you've cast (.-) in the past (%d+) seconds",
        |c| {
            vec![
                more(&format!("Self{}Effect", title(c.text(1))), -100.0)
                    .tag(cond(&format!("SelfCast{}", pascal(c.text(2)))))
                    .tag(global_unscalable()),
            ]
        },
    ),
    (
        "immun[ei]t?y? to (%a-)s? if you've cast (.-) in the past (%d+) seconds",
        |c| {
            vec![
                flag(&format!("{}Immune", title(c.text(1))))
                    .tag(cond(&format!("SelfCast{}", pascal(c.text(2))))),
            ]
        },
    ),
    (
        "when you kill an enemy affected by a non%-aura hex, become immune to curses for remaining hex duration",
        |_| vec![flag("Condition:CanBeCurseImmune")],
    ),
    (
        "when you kill an enemy cursed with a non%-aura hex, become immune to curses for remaining hex duration",
        |_| vec![flag("Condition:CanBeCurseImmune")],
    ),
    (
        "immun[ei]t?y? to freeze, chill, curses and stuns during f?l?a?s?k? ?effect",
        |_| {
            vec![
                flag("FreezeImmune").tag(cond("UsingFlask")),
                flag("ChillImmune").tag(cond("UsingFlask")),
                flag("CurseImmune").tag(cond("UsingFlask")),
                flag("StunImmune").tag(cond("UsingFlask")),
            ]
        },
    ),
    (
        "enemies inflict elemental ailments on you instead of nearby allies",
        |_| vec![ally_aura(flag("ElementalAilmentImmune"))],
    ),
    ("unaffected by curses", |_| {
        vec![more("CurseEffectOnSelf", -100.0).tag(global_unscalable())]
    }),
    ("you are immune to curses", |_| vec![flag("CurseImmune")]),
];
