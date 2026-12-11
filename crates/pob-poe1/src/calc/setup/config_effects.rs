//! Modifiers of the config options (`ConfigTab:BuildModList`).

use std::sync::Arc;

use pob_core::build_xml::{BuildDocument, ConfigSet};
use pob_data_gen::game_data::{
    ConfigMods, ConfigSection, GameDataBundle, ResolvedConfig, config_mods,
};

use crate::calc::buffs::stat_map::template_mod;

/// Options that the engine calculates: the boss presets set their defaults, or other stages read
/// the input.
const CALCULATED_OPTIONS: [&str; 7] = [
    "enemyArmour",
    "enemyChaosResist",
    "enemyColdResist",
    "enemyEvasion",
    "enemyFireResist",
    "enemyLightningResist",
    "multiplierImpalesOnEnemy",
];

/// Returns the active config set of `doc` with its defaults and modifiers.
pub(super) fn resolve(doc: &BuildDocument, data: &GameDataBundle) -> Arc<ResolvedConfig> {
    data.resolved_config(doc.active_config(), |set| mods(set, &data.config_options))
}

/// Returns the modifiers of a config set that has the defaults.
fn mods(set: &ConfigSet, sections: &[ConfigSection]) -> ConfigMods {
    config_mods(
        set,
        sections,
        |option| CALCULATED_OPTIONS.contains(&option),
        |template, value| template_mod(template, value).map(|(modifier, _)| modifier),
    )
}
