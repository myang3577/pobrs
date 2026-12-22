//! Modifiers of the config options (`ConfigTab:BuildModList`).

#[cfg(test)]
mod tests;

use std::sync::Arc;

use pob_core::build_xml::{BuildDocument, ConfigSet};
use pob_core::mod_db::{Mod, ModDB, ModStore};
use pob_data_gen::game_data::{
    ConfigMods, ConfigSection, GameDataBundle, ResolvedConfig, config_mods,
};

use crate::calc::buffs::enemy::modifiers as enemy_modifiers;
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

/// Whether a modifier of the enemy reads the player.
pub(super) fn reads_player(m: &Mod) -> bool {
    m.tags.iter().any(enemy_modifiers::reads_player)
}

/// Adds the modifiers of the enemy that read the player, whose items and passives are known.
pub(super) fn add_conditional_enemy_config(
    db: &mut ModDB<'_>,
    enemy_db: &mut ModDB<'_>,
    enemy_mods: &[Mod],
) {
    let met: Vec<Mod> = enemy_mods
        .iter()
        .filter(|m| reads_player(m))
        .filter_map(|m| enemy_modifiers::resolve_player_tags(m.clone(), db))
        .collect();
    add_enemy_config(db, enemy_db, met.iter());
}

/// Adds modifiers of the options to the enemy, and its conditions also to the player.
pub(super) fn add_enemy_config<'m>(
    db: &mut ModDB<'_>,
    enemy_db: &mut ModDB<'_>,
    mods: impl Iterator<Item = &'m Mod>,
) {
    for m in mods {
        if let Some(condition) = m.name.strip_prefix("Condition:") {
            let mut own = m.clone();
            own.name = format!("Condition:Enemy{condition}");
            db.add_mod(own);
        }
        enemy_db.add_mod(m.clone());
    }
}
