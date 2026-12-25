//! The buffs, combat effects, and curses that the Calcs tab lists (`Calcs.lua` in `CALCS` mode).

use pob_core::build_xml::BuildDocument;
use pob_core::calc_mode::{ConditionFlags, PlayerCombat};
use pob_core::mod_db::{EvalConfig, ModDB, ModStore};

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
    let mut flags = CONDITION_FLAGS.player_labels(&env.db, SHRINE_FLAGS);
    if env.db.flag(&["Bloodwell"], &EvalConfig::default()) {
        // Upstream inserts Bloodwell between Chaotic Might and Tailwind (`Calcs.lua:808`).
        let pos = flags
            .iter()
            .position(|label| {
                !matches!(
                    label.as_str(),
                    "Fortify" | "Onslaught" | "Unholy Might" | "Chaotic Might"
                )
            })
            .unwrap_or(flags.len());
        flags.insert(pos, "Bloodwell".to_owned());
    }
    let combat = PlayerCombat {
        stat: &|name| out.number(name).unwrap_or(0.0),
        used: &used,
        skill: Vec::new(),
        flags,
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

#[cfg(test)]
mod tests {
    use pob_core::build_xml::BuildDocument;
    use pob_core::mod_db::{Mod, ModStore};

    use super::add_player_lists;
    use crate::calc::Poe2GameData;
    use crate::calc::output::CalcOutput;
    use crate::calc::setup::Env;
    use crate::calc::tests::{constants, game_data, ranger_tree};

    #[test]
    fn bloodwell_appears_between_chaotic_might_and_tailwind_in_combat_list() -> Result<(), String> {
        let tree = ranger_tree(&[])?;
        let data = game_data(r#"{"game":"poe2","upstream_commit":"t"}"#)?;
        let constants = constants()?;
        let parser = crate::mod_parser::ModParser::empty();
        let game = Poe2GameData::new(&tree, &data, &constants, &parser);
        let doc = BuildDocument::parse(
            r#"<PathOfBuilding2><Build level="1" className="Ranger"/></PathOfBuilding2>"#,
        )
        .map_err(|e| e.to_string())?;
        let mut env = Env::new(&constants, &parser);
        env.db.add_list(&[
            Mod::flag("ChaoticMight"),
            Mod::flag("Bloodwell"),
            Mod::flag("Tailwind"),
        ]);
        let mut out = CalcOutput::default();
        add_player_lists(&env, &doc, game, &mut out);
        assert_eq!(
            out.strings.get("CombatList").map(String::as_str),
            Some("Chaotic Might, Bloodwell, Tailwind")
        );
        Ok(())
    }
}
