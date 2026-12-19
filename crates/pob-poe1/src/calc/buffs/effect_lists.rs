//! The buffs, combat effects, and curses that the Calcs tab lists (`Calcs.lua` in `CALCS` mode).

use pob_core::calc_mode::{ConditionFlags, PlayerCombat};
use pob_core::mod_db::ModStore;

use crate::calc::config::usage::used_multipliers;
use crate::calc::offense::skill::MainSkill;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Shrines of the player and their names in the combat list.
const SHRINE_FLAGS: &[(&str, &str)] = &[
    ("AccelerationShrine", "Acceleration Shrine"),
    ("BrutalShrine", "Brutal Shrine"),
    ("DiamondShrine", "Diamond Shrine"),
    ("DivineShrine", "Divine Shrine"),
    ("EchoingShrine", "Echoing Shrine"),
    ("GloomShrine", "Gloom Shrine"),
    ("GreaterFreezingShrine", "Greater Freezing Shrine"),
    ("GreaterShockingShrine", "Greater Shocking Shrine"),
    ("GreaterSkeletalShrine", "Greater Skeletal Shrine"),
    ("ImpenetrableShrine", "Impenetrable Shrine"),
    ("MassiveShrine", "Massive Shrine"),
    ("ReplenishingShrine", "Replenishing Shrine"),
    ("ResistanceShrine", "Resistance Shrine"),
    ("ResonatingShrine", "Resonating Shrine"),
    ("LesserAccelerationShrine", "Lesser Acceleration Shrine"),
    ("LesserBrutalShrine", "Lesser Brutal Shrine"),
    ("LesserImpenetrableShrine", "Lesser Impenetrable Shrine"),
    ("LesserMassiveShrine", "Lesser Massive Shrine"),
    ("LesserReplenishingShrine", "Lesser Replenishing Shrine"),
    ("LesserResistanceShrine", "Lesser Resistance Shrine"),
    ("BloodShrineOfRats", "Blood Shrine of Rats"),
    ("BloodShrineOfLocusts", "Blood Shrine of Locusts"),
    ("BloodShrineOfToads", "Blood Shrine of Toads"),
    ("BloodShrineOfCrows", "Blood Shrine of Crows"),
    ("BloodShrineOfBats", "Blood Shrine of Bats"),
];

/// Flags with a modifier of the condition of the same name (`CalcSetup.lua:93-127`): all of
/// the flags of the combat list but Her Embrace and Elusive.
const CONDITION_FLAGS: ConditionFlags<'static> = ConditionFlags {
    names: &[
        "Fortify",
        "Onslaught",
        "UnholyMight",
        "ChaoticMight",
        "Tailwind",
        "Adrenaline",
        "AlchemistsGenius",
        "AccelerationShrine",
        "BrutalShrine",
        "DiamondShrine",
        "DivineShrine",
        "EchoingShrine",
        "GloomShrine",
        "GreaterFreezingShrine",
        "GreaterShockingShrine",
        "GreaterSkeletalShrine",
        "ImpenetrableShrine",
        "MassiveShrine",
        "ReplenishingShrine",
        "ResistanceShrine",
        "ResonatingShrine",
        "LesserAccelerationShrine",
        "LesserBrutalShrine",
        "LesserImpenetrableShrine",
        "LesserMassiveShrine",
        "LesserReplenishingShrine",
        "LesserResistanceShrine",
        "BloodShrineOfRats",
        "BloodShrineOfLocusts",
        "BloodShrineOfToads",
        "BloodShrineOfCrows",
        "BloodShrineOfBats",
    ],
    lesser_needs_shrine_off: true,
};

/// Sets the `BuffList`, `CombatList`, and `CurseList` texts of the player and their
/// breakdowns (`Calcs.lua:781-828`), and the `Minion.CurseList` text when the output has a
/// minion.
pub(in crate::calc) fn add_player_lists(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let used = used_multipliers(env, &PlayerCombat::multipliers());
    let cruelty = MainSkill::resolve(env)
        .is_some_and(|main| main.mod_db(env).flag(&["Cruelty"], &main.config()));
    let combat = PlayerCombat {
        stat: &|name| out.stat(name),
        used: &used,
        skill: cruelty.then(|| "Cruelty".to_owned()).into_iter().collect(),
        flags: CONDITION_FLAGS.player_labels(&env.db, SHRINE_FLAGS),
    }
    .list();
    let effects = &env.effects;
    out.text.insert("BuffList".to_owned(), effects.buff_list());
    out.text.insert("CombatList".to_owned(), combat);
    let curses = effects.curse_list();
    let has_minion = out.text.contains_key("Minion.BuffList");
    if has_minion {
        out.text
            .insert("Minion.CurseList".to_owned(), curses.clone());
    }
    out.text.insert("CurseList".to_owned(), curses);
    if let Some(b) = out.breakdowns.as_mut() {
        let actors: (&dyn ModStore, &dyn ModStore) = (&env.db, &env.enemy_db);
        effects.record_player(b, actors, &out.stats, has_minion);
    }
}

/// Sets the `BuffList` and `CombatList` texts of a minion, and its `SkillBuffs` breakdown.
pub(in crate::calc) fn add_minion_lists(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let combat = CONDITION_FLAGS.minion_list(|name| out.stat(name), &env.db);
    out.text
        .insert("BuffList".to_owned(), env.effects.buff_list());
    out.text.insert("CombatList".to_owned(), combat);
    if let Some(b) = out.breakdowns.as_mut() {
        let buffs = env.effects.skill_buffs(&env.db, &out.stats);
        b.set_breakdown("SkillBuffs", buffs);
    }
}
