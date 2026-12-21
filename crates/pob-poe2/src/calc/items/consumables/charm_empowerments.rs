//! Wildwood Empowerments of the equipped charms (`CalcSetup.lua:1806-1830`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};
use pob_data_gen::game_data::GameDataBundle;

use crate::calc::setup::Env;
use crate::mod_parser::parse_mod;

const FLAG: &str = "WildwoodEmpowermentsFromCharms";

/// With `WildwoodEmpowermentsFromCharms`, adds the Wildwood Empowerment lines of every equipped
/// charm. The mods get the source of the flag, so that they show as bonuses of the thing that
/// grants the flag.
pub(in crate::calc::items) fn apply(env: &mut Env, data: &GameDataBundle) {
    let flags = env
        .db
        .tabulate(Some(ModType::Flag), &[FLAG], &EvalConfig::default());
    // Upstream reads the item mods before the other mods.
    let Some(flag) = flags
        .iter()
        .find(|row| {
            row.source_mod
                .source
                .as_deref()
                .is_some_and(|s| s.starts_with("Item:"))
        })
        .or_else(|| flags.first())
    else {
        return;
    };
    let source = flag.source_mod.source.clone();
    let lines = env
        .gear
        .charm_empowerments
        .keys()
        .filter_map(|name| data.charm_empowerments.get(name))
        .flatten();
    let mut mods = Vec::new();
    for line in lines {
        let result = parse_mod(line);
        if result.is_complete() {
            mods.extend(result.mods.into_iter().map(|mut m| {
                m.source.clone_from(&source);
                m
            }));
        }
    }
    env.db.add_list(&mods);
}
