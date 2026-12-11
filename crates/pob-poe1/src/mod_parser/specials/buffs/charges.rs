//! Charges and souls.

use pob_core::mod_db::ModFlags as MF;

use crate::mod_parser::modifier::{ModFields, aura, base, enemy, flag, inc, more, over};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{cond, enemy_cond, mult_at_least, not_cond, slot_number};
use crate::mod_parser::text::title;

pub(super) static CHARGES: &[Special] = &[
    (
        "you gain divinity for %d+ seconds on reaching maximum divine charges",
        |_| {
            vec![
                more("ElementalDamage", 75.0).tag(cond("Divinity")),
                more("ElementalDamageTaken", -25.0).tag(cond("Divinity")),
            ]
        },
    ),
    (
        "your nearby party members maximum endurance charges is equal to yours",
        |_| vec![flag("PartyMemberMaximumEnduranceChargesEqualToYours")],
    ),
    (
        "your maximum endurance charges is equal to your maximum frenzy charges",
        |_| vec![flag("MaximumEnduranceChargesIsMaximumFrenzyCharges")],
    ),
    (
        "your maximum frenzy charges is equal to your maximum power charges",
        |_| vec![flag("MaximumFrenzyChargesIsMaximumPowerCharges")],
    ),
    (
        "your curse limit is equal to your maximum power charges",
        |_| vec![flag("CurseLimitIsMaximumPowerCharges")],
    ),
    (
        "consecrated ground you create grants (%d+)%% increased accuracy rating to you and allies",
        |c| {
            vec![aura(
                inc("ConsecratedGroundAlsoAccuracy", c.num(1)).tag(cond("OnConsecratedGround")),
            )]
        },
    ),
    (
        "modifiers to minimum frenzy charges instead apply to minimum affliction charges",
        |_| vec![flag("MinimumFrenzyChargesEqualsMinimumAfflictionCharges")],
    ),
    (
        "modifiers to minimum power charges instead apply to minimum absorption charges",
        |_| vec![flag("MinimumPowerChargesEqualsMinimumAbsorptionCharges")],
    ),
    (
        "maximum brutal charges is equal to maximum endurance charges",
        |_| vec![flag("MaximumEnduranceChargesEqualsMaximumBrutalCharges")],
    ),
    (
        "maximum affliction charges is equal to maximum frenzy charges",
        |_| vec![flag("MaximumFrenzyChargesEqualsMaximumAfflictionCharges")],
    ),
    (
        "maximum absorption charges is equal to maximum power charges",
        |_| vec![flag("MaximumPowerChargesEqualsMaximumAbsorptionCharges")],
    ),
    (
        "(%d+)%% chance to gain a brine charge instead of an endurance charge",
        |c| {
            vec![
                flag("CanGainBrineCharges"),
                base("BrineChargeGainChance", c.num(1)),
            ]
        },
    ),
    ("gain brutal charges instead of endurance charges", |_| {
        vec![flag("EnduranceChargesConvertToBrutalCharges")]
    }),
    ("gain affliction charges instead of frenzy charges", |_| {
        vec![flag("FrenzyChargesConvertToAfflictionCharges")]
    }),
    ("gain absorption charges instead of power charges", |_| {
        vec![flag("PowerChargesConvertToAbsorptionCharges")]
    }),
    (
        "regenerate (%d+)%% life over one second when hit while sane",
        |c| {
            vec![
                base("LifeRegenPercent", c.num(1))
                    .tag(not_cond("Insane"))
                    .tag(cond("BeenHitRecently")),
            ]
        },
    ),
    (
        "you count as on low (%a+) while at (%d+)%% of maximum (%a+) or below",
        |c| {
            vec![base(
                &format!("Low{}Percentage", title(c.text(1))),
                c.num(2) / 100.0,
            )]
        },
    ),
    (
        "you count as on full (%a+) while at (%d+)%% of maximum (%a+) or above",
        |c| {
            vec![base(
                &format!("Full{}Percentage", title(c.text(1))),
                c.num(2) / 100.0,
            )]
        },
    ),
    (
        "(%d+)%% more maximum life if you have at least (%d+) life masteries allocated",
        |c| vec![more("Life", c.num(1)).tag(mult_at_least("AllocatedLifeMastery", c.num(2)))],
    ),
    (
        "left ring slot: cover enemies in ash for (%d+) seconds when you ignite them",
        |_| {
            vec![
                base("CoveredInAshEffect", 20.0)
                    .tag(slot_number(1))
                    .tag(enemy_cond("Ignited")),
            ]
        },
    ),
    (
        "eat a soul when you hit a unique enemy, no more than once every second",
        |_| vec![flag("Condition:CanHaveSoulEater")],
    ),
    (
        "eat a soul when you hit a rare or unique enemy, no more than once every [%d%.]+ seconds",
        |_| vec![flag("Condition:CanHaveSoulEater")],
    ),
    (
        "(%d+)%% chance to gain soul eater for (%d+) seconds on killing blow against rare and unique enemies with double strike or dual strike",
        |_| vec![flag("Condition:CanHaveSoulEater")],
    ),
    (
        "when (%d+)%% of your hex's duration expires on an enemy, eat (%d+) soul per enemy power",
        |_| vec![flag("Condition:CanHaveSoulEater")],
    ),
    (
        "eat (%d+) souls when you kill a rare or unique enemy with this weapon",
        |_| vec![flag("Condition:CanHaveSoulEater")],
    ),
    ("maximum (%d+) eaten souls", |c| {
        vec![over("SoulEaterMax", c.num(1))]
    }),
    ("([%+%-]%d+) to maximum number of eaten souls", |c| {
        vec![base("SoulEaterMax", c.num(1))]
    }),
    (
        "(%d+)%% increased attack and cast speed if you've killed recently",
        |c| {
            vec![
                inc("Speed", c.num(1))
                    .flags(MF::CAST)
                    .tag(cond("KilledRecently")),
                inc("Speed", c.num(1))
                    .flags(MF::ATTACK)
                    .tag(cond("KilledRecently")),
            ]
        },
    ),
    (
        "your minimum frenzy, endurance and power charges are equal to your maximum while you are stationary",
        |_| {
            vec![
                flag("MinimumFrenzyChargesIsMaximumFrenzyCharges").tag(cond("Stationary")),
                flag("MinimumEnduranceChargesIsMaximumEnduranceCharges").tag(cond("Stationary")),
                flag("MinimumPowerChargesIsMaximumPowerCharges").tag(cond("Stationary")),
            ]
        },
    ),
    (
        "minimum power charges equal to maximum while stationary",
        |_| vec![flag("MinimumPowerChargesIsMaximumPowerCharges").tag(cond("Stationary"))],
    ),
    (
        "minimum frenzy charges equal to maximum while stationary",
        |_| vec![flag("MinimumFrenzyChargesIsMaximumFrenzyCharges").tag(cond("Stationary"))],
    ),
    (
        "minimum endurance charges equal to maximum while stationary",
        |_| vec![flag("MinimumEnduranceChargesIsMaximumEnduranceCharges").tag(cond("Stationary"))],
    ),
    ("count as having maximum number of power charges", |_| {
        vec![flag("HaveMaximumPowerCharges")]
    }),
    ("count as having maximum number of frenzy charges", |_| {
        vec![flag("HaveMaximumFrenzyCharges")]
    }),
    (
        "count as having maximum number of endurance charges",
        |_| vec![flag("HaveMaximumEnduranceCharges")],
    ),
    (
        "gain adrenaline for 1 second when you change stance",
        |_| vec![flag("Condition:Adrenaline").tag(cond("StanceChangeLastSecond"))],
    ),
    (
        "with a searching eye jewel socketed, maim enemies for (%d) seconds on hit with attacks",
        |_| {
            vec![
                enemy(flag("Condition:Maimed").flags(MF::ATTACK))
                    .tag(cond("HaveSearchingEyeJewelIn{SlotName}")),
            ]
        },
    ),
];
