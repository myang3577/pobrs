//! The buffs, combat effects, and curses that the Calcs tab lists (`Calcs.lua` in `CALCS` mode).

use pob_core::build_xml::BuildDocument;
use pob_core::calc_mode::{ConditionFlags, PlayerCombat};
use pob_core::mod_db::{ModDB, ModStore};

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

/// Sets the `BuffList`, `CombatList`, and `CurseList` texts of the player and their
/// breakdowns (`Calcs.lua:781-828`), and the `Minion.CurseList` text when the output has a
/// minion. `PoE` 2 has no Cruelty.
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
    let effects = &env.effects;
    out.strings
        .insert("BuffList".to_owned(), effects.buff_list());
    out.strings.insert("CombatList".to_owned(), combat);
    let curses = effects.curse_list();
    let has_minion = out.strings.contains_key("Minion.BuffList");
    if has_minion {
        out.strings
            .insert("Minion.CurseList".to_owned(), curses.clone());
    }
    out.strings.insert("CurseList".to_owned(), curses);
    if let Some(b) = out.breakdowns.as_mut() {
        // The enemy reads `actor = "player"` tags from the player (`CalcSetup.lua:905`), such as
        // the minion count of Predator's Mark.
        let mut enemy = ModDB::with_parent(&env.enemy_db);
        enemy.state.actors.insert("player".to_owned(), &env.db);
        let actors: (&dyn ModStore, &dyn ModStore) = (&env.db, &enemy);
        effects.record_player(b, actors, &out.numbers, has_minion);
    }
}

/// Sets the `BuffList` and `CombatList` texts of a minion, and its `SkillBuffs` breakdown.
pub(in crate::calc) fn add_minion_lists(env: &Env, out: &mut CalcOutput) {
    let combat = CONDITION_FLAGS.minion_list(|name| out.number(name).unwrap_or(0.0), &env.db);
    out.strings
        .insert("BuffList".to_owned(), env.effects.buff_list());
    out.strings.insert("CombatList".to_owned(), combat);
    if let Some(b) = out.breakdowns.as_mut() {
        let buffs = env.effects.skill_buffs(&env.db, &out.numbers);
        b.set_breakdown("SkillBuffs", buffs);
    }
}
