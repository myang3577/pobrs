//! Whole-line specials for recovery and loss on kill (`ModParser.lua:4802`).

use pob_core::mod_db::{Mod, ModTag, ModType, PercentStatTag};

use super::super::scan::Captures;
use super::super::special::{Build, num};

/// The kinds of extra condition that a kill recovery line can have.
enum Extra {
    None,
    /// One per different mastery type allocated.
    MasteryTypes,
    /// While a tincture is active.
    Tincture,
    /// While any flask is active (`Condition:UsingFlask`).
    UsingFlask,
}

/// A percentage of `stat` recovered (`sign` 1) or lost (`sign` -1) on kill.
fn on_kill(name: &str, stat: &str, sign: f64, extra: &Extra, caps: &Captures) -> Vec<Mod> {
    let percent = ModTag::PercentStat(PercentStatTag {
        stat: stat.to_owned(),
        percent: Some(num(caps)),
        ..PercentStatTag::default()
    });
    let kill = Mod::number(name, ModType::Base, sign).with_tag(percent);
    vec![match extra {
        Extra::None => kill,
        Extra::MasteryTypes => kill.with_tag(ModTag::multiplier("AllocatedMasteryType")),
        Extra::Tincture => kill.with_tag(ModTag::condition("UsingTincture")),
        Extra::UsingFlask => kill.with_tag(ModTag::condition("UsingFlask")),
    }]
}

/// Mana and energy shield on kill lines, and the life lines that the utility table lacks.
pub(in crate::mod_parser) const KILL_RECOVERY_SPECIALS: &[(&str, Build)] = &[
    ("recover #% of mana on kill", |c| {
        on_kill("ManaOnKill", "Mana", 1.0, &Extra::None, c)
    }),
    (
        "recover #% of mana on kill while you have a tincture active",
        |c| on_kill("ManaOnKill", "Mana", 1.0, &Extra::Tincture, c),
    ),
    (
        "recover #% of mana on kill for each different type of mastery you have allocated",
        |c| on_kill("ManaOnKill", "Mana", 1.0, &Extra::MasteryTypes, c),
    ),
    ("lose #% of mana on kill", |c| {
        on_kill("ManaOnKill", "Mana", -1.0, &Extra::None, c)
    }),
    ("recover #% of energy shield on kill", |c| {
        on_kill("EnergyShieldOnKill", "EnergyShield", 1.0, &Extra::None, c)
    }),
    (
        "recover #% of energy shield on kill for each different type of mastery you have allocated",
        |c| {
            on_kill(
                "EnergyShieldOnKill",
                "EnergyShield",
                1.0,
                &Extra::MasteryTypes,
                c,
            )
        },
    ),
    ("lose #% of energy shield on kill", |c| {
        on_kill("EnergyShieldOnKill", "EnergyShield", -1.0, &Extra::None, c)
    }),
    (
        "recover #% of life on kill for each different type of mastery you have allocated",
        |c| on_kill("LifeOnKill", "Life", 1.0, &Extra::MasteryTypes, c),
    ),
    ("lose #% of life on kill", |c| {
        on_kill("LifeOnKill", "Life", -1.0, &Extra::None, c)
    }),
    // Flask kill recovery lines (`ModParser.lua:5243-5245`).
    (
        "recover #% of life when you kill an enemy during effect",
        |c| on_kill("LifeOnKill", "Life", 1.0, &Extra::UsingFlask, c),
    ),
    (
        "recover #% of life when you kill an enemy during flask effect",
        |c| on_kill("LifeOnKill", "Life", 1.0, &Extra::UsingFlask, c),
    ),
    (
        "recover #% of mana when you kill an enemy during effect",
        |c| on_kill("ManaOnKill", "Mana", 1.0, &Extra::UsingFlask, c),
    ),
    (
        "recover #% of mana when you kill an enemy during flask effect",
        |c| on_kill("ManaOnKill", "Mana", 1.0, &Extra::UsingFlask, c),
    ),
    (
        "recover #% of energy shield when you kill an enemy during effect",
        |c| {
            on_kill(
                "EnergyShieldOnKill",
                "EnergyShield",
                1.0,
                &Extra::UsingFlask,
                c,
            )
        },
    ),
    (
        "recover #% of energy shield when you kill an enemy during flask effect",
        |c| {
            on_kill(
                "EnergyShieldOnKill",
                "EnergyShield",
                1.0,
                &Extra::UsingFlask,
                c,
            )
        },
    ),
];
