//! Modifiers of the config options (`ConfigTab:BuildModList`).

use pob_core::build_xml::ConfigSet;
use pob_data_gen::game_data::{ConfigMods, ConfigSection, config_mods};

use crate::calc::buffs::stat_map::template_mod;

/// Options that the engine calculates: the boss presets set their defaults, or other stages read
/// the input.
const CALCULATED_OPTIONS: [&str; 8] = [
    "enemyArmour",
    "enemyBlockChance",
    "enemyChaosResist",
    "enemyColdResist",
    "enemyEvasion",
    "enemyFireResist",
    "enemyLightningResist",
    "multiplierImpalesOnEnemy",
];

/// Returns the modifiers of the active config set with its defaults.
pub(super) fn mods(set: Option<&ConfigSet>, sections: &[ConfigSection]) -> ConfigMods {
    set.map_or_default(|set| {
        config_mods(
            set,
            sections,
            |option| CALCULATED_OPTIONS.contains(&option),
            |template, value| template_mod(template, value).map(|(modifier, _)| modifier),
        )
    })
}
