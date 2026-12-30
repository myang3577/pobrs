//! The stats of a minion that only its gem changes.

use pob_core::build_xml::GemSpec;
use pob_core::mod_db::{EvalConfig, ModDB, ModStore};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use super::super::{MainSkill, build};
use super::base::{base_mods, minion_level, minion_weapon};
use super::{minion_kinds, minion_modifiers};
use crate::calc::defense;
use crate::calc::setup::Env;
use crate::mod_parser::ModParser;

/// The level, the life, and the weapon damage of the minion `id` that `skill` summons. The life is
/// `None` for a minion with a fixed life, which enemies cannot damage.
#[must_use]
pub fn gem_minion_stats(
    skill: &SkillDef,
    (gem_level, quality): (u32, u32),
    id: &str,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> Option<(u32, Option<f64>, (f64, f64))> {
    let parser = ModParser::empty();
    let player = Env::new(constants, &parser);
    let kind = minion_kinds(&player, skill, data)
        .into_iter()
        .find(|kind| kind.id == id)?;
    let gem = GemSpec {
        level: Some(gem_level),
        quality: Some(quality),
        ..GemSpec::default()
    };
    let summon = MainSkill {
        skill,
        gem: Some(&gem),
        default_level: gem_level,
        group_gems: &[],
        minion: None,
        granted_by_support: false,
        from_item: false,
        use_default_curse_stats: false,
    };
    let setup = build(&summon, data, constants, 0.0, false, &ModDB::new());
    let level = minion_level(&player, &setup, gem_level, constants);
    let cfg = EvalConfig::default();
    let mut minion = Env::new(constants, &parser);
    let db = &mut minion.db;
    db.add_list(&base_mods(&player, &kind, skill, level, constants));
    db.add_list(&minion_modifiers(&player, id, &setup, &cfg));
    let is_fixed = db.override_val(&["Life"], &cfg).is_some();
    let life = (!is_fixed).then(|| defense::life(&mut minion));
    let weapon = minion_weapon(&kind, level, constants);
    Some((level, life, weapon.damage[0]))
}
