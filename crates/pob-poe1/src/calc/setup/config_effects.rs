//! Modifiers of the config options (`ConfigTab:BuildModList`).

use std::sync::Arc;

use pob_core::build_xml::{BuildDocument, ConfigSet};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag};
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

/// The condition of the player that a modifier of the enemy needs.
pub(super) fn player_condition(m: &Mod) -> Option<&str> {
    m.tags.iter().find_map(|tag| match tag {
        ModTag::ActorCondition {
            actor: Some(actor),
            var: Some(var),
            neg: false,
        } if actor == "enemy" => Some(var.as_str()),
        _ => None,
    })
}

/// Adds the options that need a condition of the player, which its items and passives give.
pub(super) fn add_conditional_enemy_config(
    db: &mut ModDB<'_>,
    enemy_db: &mut ModDB<'_>,
    config_mods: &ConfigMods,
) {
    let cfg = EvalConfig::default();
    let met: Vec<Mod> = config_mods
        .enemy
        .iter()
        .filter(|m| player_condition(m).is_some_and(|name| db.get_condition(name, &cfg)))
        .cloned()
        .map(|mut m| {
            m.tags
                .retain(|tag| !matches!(tag, ModTag::ActorCondition { .. }));
            m
        })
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
