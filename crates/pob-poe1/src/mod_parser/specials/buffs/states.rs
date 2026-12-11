//! Buffs with a name.

use crate::mod_parser::modifier::{ModFields, aura, base, enemy, flag, inc, over};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    any_cond, any_enemy_cond, cond, enemy_cond, mult, mult_at_least, percent_stat,
    stat_at_least_stat,
};
use crate::mod_parser::text::title;

pub(super) static STATES: &[Special] = &[
    // Buffs/debuffs
    ("phasing", |_| vec![flag("Condition:Phasing")]),
    ("onslaught", |_| vec![flag("Condition:Onslaught")]),
    ("rampage", |_| vec![flag("Condition:Rampage")]),
    ("soul eater", |_| vec![flag("Condition:CanHaveSoulEater")]),
    ("unholy might", |_| {
        vec![flag("Condition:UnholyMight"), flag("Condition:CanWither")]
    }),
    ("chaotic might", |_| vec![flag("Condition:ChaoticMight")]),
    ("elusive", |_| vec![flag("Condition:CanBeElusive")]),
    ("adrenaline", |_| vec![flag("Condition:Adrenaline")]),
    ("arcane surge", |_| vec![flag("Condition:ArcaneSurge")]),
    ("your aura buffs do not affect allies", |_| {
        vec![flag("SelfAurasCannotAffectAllies")]
    }),
    (
        "cold damage with hits is lucky if you[' ]h?a?ve suppressed spell damage recently",
        |_| vec![flag("ColdLuckyHits").tag(cond("SuppressedRecently"))],
    ),
    (
        "fire damage with hits is lucky if you[' ]h?a?ve blocked an attack recently",
        |_| vec![flag("FireLuckyHits").tag(cond("BlockedAttackRecently"))],
    ),
    (
        "consecrated ground created during effect applies (%d+)%% increased damage taken to enemies",
        |c| {
            vec![
                enemy(
                    inc("DamageTakenConsecratedGround", c.num(1)).tag(cond("OnConsecratedGround")),
                )
                .tag(cond("UsingFlask")),
            ]
        },
    ),
    (
        "consecrated ground you create while affected by zealotry causes enemies to take (%d+)%% increased damage",
        |c| {
            vec![
                enemy(inc("DamageTakenConsecratedGround", c.num(1)))
                    .tag(enemy_cond("OnConsecratedGround"))
                    .tag(cond("AffectedByZealotry")),
            ]
        },
    ),
    (
        "gain arcane surge after spending a total of (%d+) mana",
        |c| {
            vec![
                aura(flag("Condition:ArcaneSurge"))
                    .tag(mult_at_least("ManaSpentRecently", c.num(1))),
            ]
        },
    ),
    (
        "gain arcane surge after spending a total of (%d+) life",
        |c| {
            vec![
                aura(flag("Condition:ArcaneSurge"))
                    .tag(mult_at_least("LifeSpentRecently", c.num(1))),
            ]
        },
    ),
    (
        "gain onslaught for (%d+) seconds on hit while at maximum frenzy charges",
        |_| {
            vec![
                flag("Onslaught")
                    .tag(stat_at_least_stat("FrenzyCharges", "FrenzyChargesMax"))
                    .tag(cond("HitRecently")),
            ]
        },
    ),
    (
        "enemies in your chilling areas take (%d+)%% increased lightning damage",
        |c| vec![enemy(inc("LightningDamageTaken", c.num(1))).tag(enemy_cond("InChillingArea"))],
    ),
    (
        "while in her embrace, take ([%d%.]+)%% of your total maximum life and energy shield as fire damage per second per level",
        |c| {
            vec![
                base("FireDegen", 1.0)
                    .tag(percent_stat("Life", c.num(1)))
                    .tag(mult("Level"))
                    .tag(cond("HerEmbrace")),
                base("FireDegen", 1.0)
                    .tag(percent_stat("EnergyShield", c.num(1)))
                    .tag(mult("Level"))
                    .tag(cond("HerEmbrace")),
            ]
        },
    ),
    (
        "gain her embrace for %d+ seconds when you ignite an enemy",
        |_| vec![flag("Condition:CanGainHerEmbrace")],
    ),
    (
        "every 16 seconds you gain iron reflexes for 8 seconds",
        |_| vec![flag("Condition:HaveArborix")],
    ),
    (
        "every 16 seconds you gain elemental overload for 8 seconds",
        |_| vec![flag("Condition:HaveAugyre")],
    ),
    ("every 8 seconds, gain avatar of fire for 4 seconds", |_| {
        vec![flag("Condition:HaveVulconus")]
    }),
    (
        "when hit, gain a random movement speed modifier from 40%% reduced to 100%% increased,? until hit again",
        |_| vec![flag("Condition:HaveGamblesprint")],
    ),
    ("you have fungal ground around you while stationary", |_| {
        vec![
            aura(base("ChaosResist", 25.0)).tag(any_cond(&["OnFungalGround", "Stationary"])),
            enemy(base("ChaosResist", -10.0))
                .tag(any_enemy_cond(&["OnFungalGround", "Stationary"])),
            enemy(base("ElementalResist", -10.0))
                .tag(any_enemy_cond(&["OnFungalGround", "Stationary"])),
        ]
    }),
    ("create fungal ground instead of consecrated ground", |_| {
        vec![flag("Condition:CreateFungalGround")]
    }),
    (
        "create profane ground instead of consecrated ground",
        |_| vec![flag("Condition:CreateProfaneGround")],
    ),
    (
        "(%d+)%% chance to create profane ground on critical strike if intelligence is your highest attribute",
        |_| vec![flag("Condition:CreateProfaneGround").tag(cond("IntHighestAttribute"))],
    ),
    (
        "consecrated path and purifying flame create profane ground instead of consecrated ground",
        |_| vec![flag("Condition:CreateProfaneGround")],
    ),
    (
        "you have consecrated ground around you while stationary if strength is your highest attribute",
        |_| {
            vec![
                flag("Condition:OnConsecratedGround")
                    .tag(cond("StrHighestAttribute"))
                    .tag(cond("Stationary")),
            ]
        },
    ),
    (
        "consecrated ground around you while stationary if (%d+) (%a+) items are equipped",
        |c| {
            vec![flag("Condition:OnConsecratedGround").tag(mult_at_least(
                &format!("{}Item", title(c.text(2))),
                c.num(1),
            ))]
        },
    ),
    (
        "you count as dual wielding while you are unencumbered",
        |_| vec![flag("Condition:DualWielding").tag(cond("Unencumbered"))],
    ),
    (
        "dual wielding does not inherently grant chance to block attack damage",
        |_| vec![flag("Condition:NoInherentBlock")],
    ),
    (
        "inherent attack speed bonus from dual wielding is doubled while wielding two claws",
        |_| vec![flag("Condition:DoubledInherentDualWieldingSpeed").tag(cond("DualWieldingClaws"))],
    ),
    ("inherent bonuses from dual wielding are doubled", |_| {
        vec![
            flag("Condition:DoubledInherentDualWieldingSpeed"),
            flag("Condition:DoubledInherentDualWieldingBlock"),
        ]
    }),
    (
        "you do not inherently take less damage for having fortification",
        |_| vec![flag("Condition:NoFortificationMitigation")],
    ),
    ("gain elusive on critical strike", |_| {
        vec![flag("Condition:CanBeElusive")]
    }),
    ("gain a random shrine buff every (%d+) seconds", |_| {
        vec![flag("Condition:CanHaveRegularShrines")]
    }),
    (
        "gain a random shrine buff for (%d+) seconds when you kill a rare or unique enemy",
        |_| vec![flag("Condition:CanHaveRegularShrines")],
    ),
    (
        "gain a random shrine buff for (%d+) seconds when you blind a non%-blinded rare or unique enemy",
        |_| vec![flag("Condition:CanHaveRegularShrines")],
    ),
    (
        "gain a random blood shrine buff every (%d+) seconds",
        |_| vec![flag("Condition:CanHaveBloodShrines")],
    ),
    (
        "(%d+)%% chance to gain elusive when you block while dual wielding",
        |_| vec![flag("Condition:CanBeElusive").tag(cond("DualWielding"))],
    ),
    ("elusive on you reduces in effect (%d+)%% slower", |c| {
        vec![inc("ElusiveEffectLossSlower", c.num(1))]
    }),
    (
        "elusive's effect on you is increased instead for the first (%d+) seconds",
        |c| vec![base("ElusiveEffectIncreaseDuration", c.num(1))],
    ),
    ("elusive is removed from you at (%d+)%% effect", |c| {
        vec![over("ElusiveEffectMinThreshold", c.num(1))]
    }),
    ("nearby enemies have (%a+) resistance equal to yours", |c| {
        vec![flag(&format!(
            "Enemy{}ResistEqualToYours",
            title(c.text(1))
        ))]
    }),
    (
        "gain sacrificial zeal when you use a skill, dealing you %d+%% of the skill's mana cost as physical damage per second",
        |_| vec![flag("SacrificialZeal")],
    ),
    (
        "the stars are aligned if you have 6 influence types among other equipped items",
        |_| {
            vec![
                flag("Condition:StarsAreAligned")
                    .tag(mult_at_least("ShaperItem", 2.0))
                    .tag(mult_at_least("ElderItem", 2.0))
                    .tag(mult_at_least("WarlordItem", 2.0))
                    .tag(mult_at_least("HunterItem", 2.0))
                    .tag(mult_at_least("CrusaderItem", 2.0))
                    .tag(mult_at_least("RedeemerItem", 2.0)),
            ]
        },
    ),
    (
        "elusive also grants %+(%d+)%% to critical strike multiplier for skills supported by nightblade",
        |c| vec![base("NightbladeElusiveCritMultiplier", c.num(1))],
    ),
    (
        "skills supported by nightblade have (%d+)%% increased effect of elusive",
        |c| vec![inc("NightbladeSupportedElusiveEffect", c.num(1))],
    ),
];
