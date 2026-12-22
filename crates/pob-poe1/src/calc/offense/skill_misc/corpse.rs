//! Life of the corpse that a skill creates (`CalcOffence.lua:1478`).

use pob_core::breakdown::lua_format::{d, f};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::skill::MainSkill;
use crate::calc::modlib::skill_data_text;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Life multiplier of a monster (`data.monsterVarietyLifeMult`).
fn variety_life(monster: &str) -> f64 {
    match monster {
        "Bone Archer" => 1.4,
        _ => 1.0,
    }
}

/// Level of a monster table. The modifiers give a small whole number.
fn table_level(level: f64) -> u32 {
    (1..=100)
        .find(|candidate| f64::from(*candidate) >= level)
        .unwrap_or(100)
}

pub(super) fn calculate(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    if !skill.has_flag("corpse") {
        return;
    }
    let level = db.sum(ModType::Base, &["CorpseLevel"], cfg);
    let monster = skill_data_text(db, cfg, "corpseMonsterVariety").unwrap_or_default();
    let table = &env.constants.monster_tables.life;
    let table_life = table.at_level(table_level(level));
    let map_life = env
        .constants
        .map_level_multipliers
        .life
        .at_level(env.enemy_level);
    let base = table_life * variety_life(&monster) * map_life;
    let scale = 1.0 + db.sum(ModType::Inc, &["CorpseLife"], cfg) / 100.0;
    out.set("CorpseLevel", level);
    out.set("BaseCorpseLife", base);
    out.set("CorpseLifeInc", scale);
    out.set("CorpseLife", base * scale);
    if let Some(b) = out.skill_breakdown() {
        let lines = vec![
            format!(
                "{} ^8(base life of a level {} monster)",
                d(table_life),
                d(level)
            ),
            format!(
                "x {} ^8({monster} variety multiplier)",
                f(variety_life(&monster), 2)
            ),
            format!(
                "x {} ^8(map level {} monster life multiplier from config)",
                f(map_life, 2),
                env.enemy_level
            ),
            format!(" = {} ^8(base corpse life)", d(base)),
            String::new(),
            format!("x {} ^8(corpse maximum life increases)", f(scale, 2)),
            format!(" = {}", d(base * scale)),
        ];
        b.set("CorpseLife", lines);
    }
}
