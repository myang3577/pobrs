//! The buffs, combat effects, and curses that the Calcs tab lists (`Calcs.lua` in `CALCS` mode).

use pob_core::build_xml::BuildDocument;
use pob_core::calc_mode::{ConditionFlags, PlayerCombat};

use crate::calc::Poe2GameData;
use crate::calc::config::usage::used_multipliers;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

/// Shrines of the player and their names in the combat list.
const SHRINE_FLAGS: &[(&str, &str)] = &[
    ("LesserMassiveShrine", "Lesser Massive Shrine"),
    ("LesserBrutalShrine", "Lesser Brutal Shrine"),
    ("DiamondShrine", "Diamond Shrine"),
    ("MassiveShrine", "Massive Shrine"),
];

/// Flags with a modifier of the condition of the same name (`CalcSetup.lua:87-98`).
const CONDITION_FLAGS: ConditionFlags<'static> = ConditionFlags {
    names: &[
        "Fortify",
        "Onslaught",
        "UnholyMight",
        "ChaoticMight",
        "Adrenaline",
        "LesserMassiveShrine",
        "LesserBrutalShrine",
        "DiamondShrine",
        "MassiveShrine",
        "AlchemistsGenius",
    ],
    lesser_needs_shrine_off: false,
};

/// Sets the `BuffList`, `CombatList`, and `CurseList` texts of the player, and the
/// `Minion.CurseList` text when the output has a minion. `PoE` 2 has no Cruelty.
pub(in crate::calc) fn add_player_lists(
    env: &Env,
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    out: &mut CalcOutput,
) {
    let used = used_multipliers(env, doc, game, out, &PlayerCombat::multipliers());
    let combat = PlayerCombat {
        stat: &|name| out.number(name).unwrap_or(0.0),
        used: &used,
        skill: Vec::new(),
        flags: CONDITION_FLAGS.player_labels(&env.db, SHRINE_FLAGS),
    }
    .list();
    let names = &env.effect_names;
    out.strings.insert("BuffList".to_owned(), names.buff_list());
    out.strings.insert("CombatList".to_owned(), combat);
    let curses = names.curse_list();
    if out.strings.contains_key("Minion.BuffList") {
        out.strings
            .insert("Minion.CurseList".to_owned(), curses.clone());
    }
    out.strings.insert("CurseList".to_owned(), curses);
}

/// Sets the `BuffList` and `CombatList` texts of a minion.
pub(in crate::calc) fn add_minion_lists(env: &Env, out: &mut CalcOutput) {
    let combat = CONDITION_FLAGS.minion_list(|name| out.number(name).unwrap_or(0.0), &env.db);
    out.strings
        .insert("BuffList".to_owned(), env.effect_names.buff_list());
    out.strings.insert("CombatList".to_owned(), combat);
}
