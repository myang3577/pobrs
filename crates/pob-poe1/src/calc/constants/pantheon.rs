//! Pantheon powers and their modifiers.

use pob_core::mod_db::{ModDB, ModStore};

use super::Config;
use crate::mod_parser::ModParser;

/// A pantheon god: config value, name of the first soul (the mod source), and every soul mod line.
type God = (&'static str, &'static str, &'static [&'static str]);

const GODS: &[God] = &[
    (
        "TheBrineKing",
        "Soul of the Brine King",
        &[
            "You cannot be Stunned if you've been Stunned or Blocked a Stunning Hit in the past 2 seconds",
            "30% increased Stun and Block Recovery",
            "100% chance to Avoid being Frozen",
            "50% reduced Effect of Chill on you",
        ],
    ),
    (
        "Arakaali",
        "Soul of Arakaali",
        &[
            "10% reduced Damage taken from Damage Over Time",
            "20% increased Recovery rate of Life and Energy Shield if you've stopped taking Damage Over Time Recently",
            "Debuffs on you expire 20% faster",
            "+40% Chaos Resistance against Damage Over Time",
        ],
    ),
    (
        "Solaris",
        "Soul of Solaris",
        &[
            "6% additional Physical Damage Reduction while there is only one Enemy within 6 metres",
            "20% chance to take 50% less Area Damage from Hits",
            "8% reduced Elemental Damage taken if you haven't been Hit Recently",
            "Take no Extra Damage from Critical Strikes if you have taken a Critical Strike Recently",
            "50% chance to avoid Ailments from Critical Strikes",
        ],
    ),
    (
        "Lunaris",
        "Soul of Lunaris",
        &[
            "1% additional Physical Damage Reduction for each Enemy within 6 metres, up to 8%",
            "1% increased Movement Speed for each Enemy within 6 metres, up to 8%",
            "10% chance to avoid Projectiles",
            "6% reduced Elemental Damage taken if you have been Hit Recently",
            "Avoid Projectiles that have Chained",
        ],
    ),
    (
        "Abberath",
        "Soul of Abberath",
        &[
            "60% less Duration of Ignite on You",
            "Unaffected by Burning Ground",
            "10% increased Movement Speed while on Burning Ground",
        ],
    ),
    (
        "Gruthkul",
        "Soul of Gruthkul",
        &[
            "1% additional Physical Damage Reduction for each Hit you've taken Recently up to a maximum of 5%",
            "Enemies that have Hit you with an Attack Recently have 8% reduced Attack Speed",
        ],
    ),
    (
        "Yugul",
        "Soul of Yugul",
        &[
            "You and your Minions prevent +50% of Reflected Damage",
            "50% chance to Reflect Hexes",
            "30% reduced Effect of Curses on you",
        ],
    ),
    (
        "Shakari",
        "Soul of Shakari",
        &[
            "50% less Duration of Poisons on You",
            "You cannot be Poisoned while there are at least 3 Poisons on you",
            "5% reduced Chaos Damage taken",
            "25% reduced Chaos Damage over Time taken while on Caustic Ground",
        ],
    ),
    (
        "Tukohama",
        "Soul of Tukohama",
        &[
            "3% additional Physical Damage Reduction per second you've been stationary, up to a maximum of 9%",
            "Regenerate 2% of Life per second while stationary",
        ],
    ),
    (
        "Ralakesh",
        "Soul of Ralakesh",
        &[
            "25% reduced Physical Damage over Time taken while moving",
            "Moving while Bleeding doesn't cause you to take extra Damage",
            "Corrupted Blood cannot be inflicted on you if you have at least 5 Corrupted Blood Debuffs on you",
        ],
    ),
    (
        "Garukhan",
        "Soul of Garukhan",
        &[
            "60% reduced Effect of Shock on you",
            "Cannot be Blinded",
            "You cannot be Maimed",
        ],
    ),
    (
        "Ryslatha",
        "Soul of Ryslatha",
        &[
            "Life Flasks gain 3 Charges every 3 seconds if you haven't used a Life Flask Recently",
            "60% increased Life Recovery from Flasks used when on Low Life",
            "Enemies you've Hit Recently have 50% reduced Life Regeneration rate",
        ],
    ),
];

/// Adds the mods of the selected major and minor pantheon gods.
pub(in crate::calc) fn add_pantheons(
    db: &mut ModDB<'_>,
    config: &Config,
    major: Option<&str>,
    minor: Option<&str>,
    parser: &ModParser,
) {
    for (key, fallback) in [("pantheonMajorGod", major), ("pantheonMinorGod", minor)] {
        let selected = config.text(key).or(fallback).unwrap_or("None");
        let Some((_, soul, lines)) = GODS.iter().find(|(name, _, _)| *name == selected) else {
            continue;
        };
        let source = format!("Pantheon:{soul}");
        for line in *lines {
            let result = parser.parse_line(line).with_source(&source);
            if result.is_complete() {
                for m in result.mods {
                    db.add_mod(m);
                }
            }
        }
    }
}
