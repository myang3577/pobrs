//! Whole-line specials for critical strike chance, enemy critical strikes, and minion critical
//! strikes and attack time from the player's main hand weapon.

use pob_core::mod_db::{Mod, ModFlags, ModTag, ModType, MultiplierTag, PerStatTag};

use super::super::pipeline::wrap_aura_mod;
use super::super::scan::Captures;
use super::super::special::{Build, num};

fn per_attribute(attribute: &str) -> ModTag {
    ModTag::PerStat(PerStatTag {
        stat: attribute.to_owned(),
        ..PerStatTag::default()
    })
}

/// The lower of Strength and Intelligence scales the chance (`ModParser.lua:2962`).
fn per_lowest_of_strength_and_intelligence(c: &Captures) -> Vec<Mod> {
    vec![
        Mod::number("CritChance", ModType::Inc, num(c))
            .with_tag(per_attribute("Str"))
            .with_tag(ModTag::condition("IntHigherThanStr")),
        Mod::number("CritChance", ModType::Inc, num(c))
            .with_tag(per_attribute("Int"))
            .with_tag(ModTag::not_condition("IntHigherThanStr")),
    ]
}

/// Minions gain speed, damage, and a life degeneration after a critical strike, as global skill
/// effects that only reach minions (`ModParser.lua:4630-4634`).
fn minions_hear_the_whispers(_: &Captures) -> Vec<Mod> {
    let tags = || {
        [
            ModTag::GlobalEffect {
                effect_type: "Global".to_owned(),
                effect_name: String::new(),
            },
            ModTag::not_condition("NeverCrit"),
        ]
    };
    let degen = Mod::number("ChaosDegen", ModType::Base, 1.0).with_tag(ModTag::PercentStat(
        pob_core::mod_db::PercentStatTag {
            stat: "Life".to_owned(),
            percent: Some(20.0),
            ..pob_core::mod_db::PercentStatTag::default()
        },
    ));
    [
        Mod::number("Speed", ModType::Inc, 50.0),
        Mod::number("Damage", ModType::Inc, 50.0),
        degen,
    ]
    .into_iter()
    .map(|mut inner| {
        inner.tags.extend(tags());
        wrap_aura_mod(inner, "ExtraSkillMod", false, Vec::new())
    })
    .collect()
}

fn enemies_never_crit(_: &Captures) -> Vec<Mod> {
    ["NeverCrit", "Condition:NeverCrit"]
        .iter()
        .map(|name| wrap_aura_mod(Mod::flag(name), "EnemyModifier", false, Vec::new()))
        .collect()
}

/// Enemies with `condition` never crit, as an `EnemyModifier` (`ModParser.lua:3660`).
fn enemies_never_crit_when(condition: &str) -> Vec<Mod> {
    ["NeverCrit", "Condition:NeverCrit"]
        .iter()
        .map(|name| {
            let inner = Mod::flag(name).with_tag(ModTag::condition(condition));
            wrap_aura_mod(inner, "EnemyModifier", false, Vec::new())
        })
        .collect()
}

pub(in crate::mod_parser) static CRITICAL_STRIKE_SPECIALS: &[(&str, Build)] = &[
    ("your hits are always critical strikes", |_| {
        vec![Mod::number("CritChance", ModType::Override, 100.0)]
    }),
    (
        "#% increased critical strike chance per point of strength or intelligence, whichever is lower",
        per_lowest_of_strength_and_intelligence,
    ),
    (
        "hits have #% increased critical strike chance against you",
        |c| vec![Mod::number("EnemyCritChance", ModType::Inc, num(c))],
    ),
    (
        "nearby enemies cannot deal critical strikes",
        enemies_never_crit,
    ),
    (
        "nearby enemies never deal critical strikes",
        enemies_never_crit,
    ),
    (
        "enemies poisoned by you cannot deal critical strikes",
        |_| enemies_never_crit_when("Poisoned"),
    ),
    ("marked enemy cannot deal critical strikes", |_| {
        enemies_never_crit_when("Marked")
    }),
    (
        "critical strikes penetrate #% of enemy elemental resistances while affected by zealotry",
        |c| {
            vec![
                Mod::number("ElementalPenetration", ModType::Base, num(c))
                    .with_tag(ModTag::condition("CriticalStrike"))
                    .with_tag(ModTag::condition("AffectedByZealotry")),
            ]
        },
    ),
    (
        "critical strikes ignore enemy monster elemental resistances",
        |_| {
            vec![
                Mod::flag("IgnoreElementalResistances")
                    .with_tag(ModTag::condition("CriticalStrike")),
            ]
        },
    ),
    (
        "minions have #% increased critical strike chance per maximum power charge you have",
        |c| {
            let inner = Mod::number("CritChance", ModType::Inc, num(c)).with_tag(
                ModTag::Multiplier(MultiplierTag {
                    var: "PowerChargeMax".to_owned(),
                    actor: Some("parent".to_owned()),
                    ..MultiplierTag::default()
                }),
            );
            vec![wrap_aura_mod(inner, "MinionModifier", false, Vec::new())]
        },
    ),
    (
        "minions can hear the whispers for 5 seconds after they deal a critical strike",
        minions_hear_the_whispers,
    ),
    (
        "minions' base attack critical strike chance is equal to the critical strike chance of your main hand weapon",
        |_| {
            let inner = Mod::flag("AttackCritIsEqualToParentMainHand").with_flags(ModFlags::ATTACK);
            vec![wrap_aura_mod(inner, "MinionModifier", false, Vec::new())]
        },
    ),
    (
        "non-spectre minions' base attack time is equal to the attack time of your main hand weapon",
        |_| vec![Mod::flag("NonSpectreMinionsUseParentMainHandAttackTime")],
    ),
    (
        "non-critical strikes penetrate #% of enemy elemental resistances",
        |c| {
            vec![
                Mod::number("ElementalPenetration", ModType::Base, num(c))
                    .with_tag(ModTag::not_condition("CriticalStrike")),
            ]
        },
    ),
];
