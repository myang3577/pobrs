//! Exposure and withered.

use pob_core::mod_db::Mod;

use crate::mod_parser::modifier::{ModFields, base, enemy, flag, inc, minion, over};
use crate::mod_parser::scan::Captures;
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::curse_exposure;
use crate::mod_parser::tag::{TagFields, cond, enemy_cond, mult, mult_at_least};
use crate::mod_parser::text::{pascal, title};

pub(super) static EXPOSURE: &[Special] = &[
    (
        "(%d+)%% chance to inflict withered for (%d+) seconds on hit",
        |_| vec![flag("Condition:CanWither")],
    ),
    (
        "melee weapon hits inflict (%d+) withered debuffs for (%d+) seconds",
        |_| vec![flag("Condition:CanWither")],
    ),
    (
        "inflict withered for (%d+) seconds on hit if you've cast (.-) in the past (%d+) seconds",
        |c| vec![flag("Condition:CanWither").tag(cond(&format!("SelfCast{}", pascal(c.text(2)))))],
    ),
    (
        "(%d+)%% chance to inflict withered for (%d+) seconds on hit with this weapon",
        |_| vec![flag("Condition:CanWither")],
    ),
    (
        "(%d+)%% chance to inflict withered for (%d+) seconds on hit against cursed enemies",
        |_| vec![flag("Condition:CanWither").tag(enemy_cond("Cursed"))],
    ),
    (
        "(%d+)%% chance to inflict withered for two seconds on hit if there are (%d+) or fewer withered debuffs on enemy",
        |_| vec![flag("Condition:CanWither")],
    ),
    (
        "inflict withered for (%d+) seconds on hit with this weapon",
        |_| vec![flag("Condition:CanWither")],
    ),
    (
        "chaos skills inflict up to (%d+) withered debuffs on hit for (%d+) seconds",
        |_| vec![flag("Condition:CanWither")],
    ),
    (
        "minions have (%d+)%% chance to inflict withered on hit",
        |_| vec![minion(flag("Condition:CanWither"))],
    ),
    (
        "enemies take (%d+)%% increased elemental damage from your hits for each withered you have inflicted on them",
        |c| {
            vec![enemy(
                inc("ElementalDamageTaken", c.num(1)).tag(mult("WitheredStack").limit(15.0)),
            )]
        },
    ),
    (
        "cold skills have a (%d+)%% chance to apply cold exposure on hit",
        |c| vec![base("ColdExposureChance", c.num(1))],
    ),
    (
        "lightning skills have a (%d+)%% chance to apply lightning exposure on hit",
        |c| vec![base("LightningExposureChance", c.num(1))],
    ),
    (
        "(%d+)%% chance to inflict cold exposure on hit with cold damage",
        |c| vec![base("ColdExposureChance", c.num(1))],
    ),
    (
        "socketed skills apply fire, cold and lightning exposure on hit",
        every_exposure_on_hit,
    ),
    (
        "inflict fire, cold, and lightning exposure on hit",
        every_exposure_on_hit,
    ),
    ("inflict fire exposure on hit", |_| {
        vec![base("FireExposureChance", 100.0).tag(cond("Effective"))]
    }),
    ("inflict cold exposure on hit", |_| {
        vec![base("ColdExposureChance", 100.0).tag(cond("Effective"))]
    }),
    ("inflict lightning exposure on hit", |_| {
        vec![base("LightningExposureChance", 100.0).tag(cond("Effective"))]
    }),
    ("nearby enemies have fire exposure", |_| {
        vec![enemy(base("FireExposure", -10.0)).tag(cond("Effective"))]
    }),
    ("nearby enemies have cold exposure", |_| {
        vec![enemy(base("ColdExposure", -10.0)).tag(cond("Effective"))]
    }),
    ("nearby enemies have lightning exposure", |_| {
        vec![enemy(base("LightningExposure", -10.0)).tag(cond("Effective"))]
    }),
    (
        "nearby enemies have fire exposure while at maximum rage",
        |_| {
            vec![
                enemy(base("FireExposure", -10.0))
                    .tag(cond("Effective"))
                    .tag(cond("HaveMaximumRage")),
            ]
        },
    ),
    (
        "nearby enemies have fire exposure while you are affected by herald of ash",
        |_| {
            vec![
                enemy(base("FireExposure", -10.0))
                    .tag(cond("Effective"))
                    .tag(cond("AffectedByHeraldofAsh")),
            ]
        },
    ),
    (
        "nearby enemies have cold exposure while you are affected by herald of ice",
        |_| {
            vec![
                enemy(base("ColdExposure", -10.0))
                    .tag(cond("Effective"))
                    .tag(cond("AffectedByHeraldofIce")),
            ]
        },
    ),
    (
        "nearby enemies have lightning exposure while you are affected by herald of thunder",
        |_| {
            vec![
                enemy(base("LightningExposure", -10.0))
                    .tag(cond("Effective"))
                    .tag(cond("AffectedByHeraldofThunder")),
            ]
        },
    ),
    (
        "(%a+) exposure on hit if you've cast (.-) in the past (%d+) seconds",
        |c| vec![curse_exposure(c.text(1), c.text(2))],
    ),
    (
        "inflict (%a+) exposure on hit if you've cast (.-) in the past (%d+) seconds",
        |c| vec![curse_exposure(c.text(1), c.text(2))],
    ),
    (
        "inflict fire, cold and lightning exposure on nearby enemies when used",
        |_| {
            vec![
                enemy(base("FireExposure", -10.0))
                    .tag(cond("Effective"))
                    .tag(cond("UsingFlask")),
                enemy(base("ColdExposure", -10.0))
                    .tag(cond("Effective"))
                    .tag(cond("UsingFlask")),
                enemy(base("LightningExposure", -10.0))
                    .tag(cond("Effective"))
                    .tag(cond("UsingFlask")),
            ]
        },
    ),
    (
        "enemies near your linked targets have fire, cold and lightning exposure",
        |_| {
            vec![
                enemy(base("FireExposure", -10.0).tag(cond("NearLinkedTarget")))
                    .tag(cond("Effective")),
                enemy(base("ColdExposure", -10.0).tag(cond("NearLinkedTarget")))
                    .tag(cond("Effective")),
                enemy(base("LightningExposure", -10.0).tag(cond("NearLinkedTarget")))
                    .tag(cond("Effective")),
            ]
        },
    ),
    (
        "inflict (%w+) exposure on hit, applying %-(%d+)%% to (%w+) resistance",
        |c| {
            vec![
                base(&format!("{}ExposureChance", title(c.text(1))), 100.0).tag(cond("Effective")),
                enemy(base(&format!("{}Exposure", title(c.text(3))), -c.num(2)))
                    .tag(cond("Effective")),
            ]
        },
    ),
    (
        "while a unique enemy is in your presence, inflict (%w+) exposure on hit, applying %-(%d+)%% to (%w+) resistance",
        |c| {
            vec![
                base(&format!("{}ExposureChance", title(c.text(1))), 100.0)
                    .tag(enemy_cond("RareOrUnique"))
                    .tag(cond("Effective")),
                enemy(
                    base(&format!("{}Exposure", title(c.text(3))), -c.num(2))
                        .tag(cond("RareOrUnique")),
                )
                .tag(cond("Effective")),
            ]
        },
    ),
    (
        "while a pinnacle atlas boss is in your presence, inflict (%w+) exposure on hit, applying %-(%d+)%% to (%w+) resistance",
        |c| {
            vec![
                base(&format!("{}ExposureChance", title(c.text(1))), 100.0)
                    .tag(enemy_cond("PinnacleBoss"))
                    .tag(cond("Effective")),
                enemy(
                    base(&format!("{}Exposure", title(c.text(3))), -c.num(2))
                        .tag(cond("PinnacleBoss")),
                )
                .tag(cond("Effective")),
            ]
        },
    ),
    (
        "inflict fire exposure on hit against enemies with (%d+) cinderflame, applying %-(%d+)%% to (%w+) resistance",
        |c| {
            vec![
                base("FireExposureChance", 100.0)
                    .tag(cond("Effective"))
                    .tag(mult_at_least("CinderflameStacks", c.num(1))),
                enemy(base(&format!("{}Exposure", title(c.text(3))), -c.num(2)))
                    .tag(cond("Effective"))
                    .tag(mult_at_least("CinderflameStacks", c.num(1))),
            ]
        },
    ),
    (
        "fire exposure you inflict applies an extra (%-?%d+)%% to fire resistance",
        |c| vec![base("ExtraFireExposure", c.num(1))],
    ),
    (
        "cold exposure you inflict applies an extra (%-?%d+)%% to cold resistance",
        |c| vec![base("ExtraColdExposure", c.num(1))],
    ),
    (
        "lightning exposure you inflict applies an extra (%-?%d+)%% to lightning resistance",
        |c| vec![base("ExtraLightningExposure", c.num(1))],
    ),
    (
        "exposure you inflict applies at least (%-%d+)%% to the affected resistance",
        |c| vec![over("ExposureMin", c.num(1))],
    ),
    (
        "modifiers to minimum endurance charges instead apply to minimum brutal charges",
        |_| vec![flag("MinimumEnduranceChargesEqualsMinimumBrutalCharges")],
    ),
];

fn every_exposure_on_hit(_: &Captures) -> Vec<Mod> {
    vec![
        base("FireExposureChance", 100.0).tag(cond("Effective")),
        base("ColdExposureChance", 100.0).tag(cond("Effective")),
        base("LightningExposureChance", 100.0).tag(cond("Effective")),
    ]
}
