//! Breakdowns of the stats that the display lists name.

use pob_core::Game;

use crate::evaluate::supported_breakdown_stats;

/// Names of upstream whose breakdown has the name of another output.
const ALIASES: &[(&str, &str)] = &[
    ("PreEffectiveCritChance", "CritChance"),
    ("EffectiveBlockChance", "BlockChance"),
    ("EffectiveSpellBlockChance", "SpellBlockChance"),
    ("EffectiveSpellSuppressionChance", "SpellSuppressionChance"),
    ("LifeRegenRecovery", "LifeRegen"),
    ("ManaRegenRecovery", "ManaRegen"),
    ("EnergyShieldRegenRecovery", "EnergyShieldRegen"),
];

/// The output whose breakdown explains the upstream breakdown `name`. The breakdown of an output
/// shows the main hand.
pub(super) fn supported_breakdown(game: Game, name: &str) -> Option<&'static str> {
    let name = name.strip_prefix("MainHand.").unwrap_or(name);
    let stat = ALIASES
        .iter()
        .find(|(alias, _)| *alias == name)
        .map_or(name, |(_, stat)| stat);
    supported_breakdown_stats(game)
        .iter()
        .find(|supported| **supported == stat)
        .copied()
}
