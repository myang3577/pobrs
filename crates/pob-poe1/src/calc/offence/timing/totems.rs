//! Totem placement speed/time, life, defences, and action speed
//! (`CalcOffence.lua:338-341, 1420-1449, 2445-2455`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use crate::calc::{
    modlib::{modifier, round, skill_data_flag, skill_data_num},
    offence::skill::MainSkill,
    output::Poe1CalcOutput,
    setup::Env,
};

/// `data.totemLifeMult[activeSkill.skillTotemId]` (`Data/Misc.lua:216`).
/// Every default totem ID (`1`, `2`, `3`) and unlisted skill has a multiplier of `1.0`.
fn totem_life_mult(skill_id: &str) -> f64 {
    match skill_id {
        "DecoyTotem"
        | "DevouringTotem"
        | "HolyFlameTotem"
        | "HolyFlameTotemAltX"
        | "RejuvenationTotem"
        | "VaalRejuvenationTotem"
        | "FireElementalFlameRedSummoned"
        | "FlamebearerFlameBlue"
        | "MonsterFlameRedCannibal" => 1.2,
        _ => 1.0,
    }
}

fn totem_level(skill: &MainSkill<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> u32 {
    if let Some(level) = skill_data_num(db, cfg, "totemLevel") {
        let clamped = level.clamp(1.0, f64::from(u32::MAX)).round();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "value is clamped to [1, u32::MAX] and rounded"
        )]
        return clamped as u32;
    }
    skill.level.map_or(1, |l| l.level_requirement.max(1))
}

/// Maximum life of the totems of a skill (`calcs.calcTotemLife`).
pub(in super::super) fn life(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> f64 {
    let level = totem_level(skill, db, cfg);
    let base = env.constants.monster_tables.ally_life.at_level(level);
    let base = (base * totem_life_mult(&skill.skill.id)).floor();
    round(base * modifier(db, cfg, &["TotemLife"]))
}

/// Computes and writes totem placement, life, defence, and action speed outputs for totem skills.
/// Returns `Some(totem_action_speed)` when the skill summons a totem, else `None`.
pub(in super::super) fn calculate(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    action_speed: f64,
    out: &mut Poe1CalcOutput,
) -> Option<f64> {
    if !skill.has_flag("totem") {
        return None;
    }
    let is_ballista = skill.has_flag("ballista");
    let time_stat = if is_ballista {
        "BallistaPlacementTime"
    } else {
        "TotemPlacementTime"
    };
    let placement_base = db.sum(ModType::Base, &[time_stat], cfg);
    if placement_base > 0.0 {
        let base_speed = 1.0 / placement_base;
        let speed = base_speed * modifier(db, cfg, &["TotemPlacementSpeed"]) * action_speed;
        out.set("TotemPlacementSpeed", speed);
        if speed > 0.0 {
            out.set("TotemPlacementTime", 1.0 / speed);
        }
    }
    out.set("TotemLife", life(env, skill, db, cfg));
    out.set("TotemLifeMod", modifier(db, cfg, &["TotemLife"]));
    out.set(
        "TotemEnergyShield",
        db.sum(ModType::Base, &["TotemEnergyShield"], cfg),
    );
    out.set(
        "TotemBlockChance",
        db.sum(ModType::Base, &["TotemBlockChance"], cfg),
    );
    out.set("TotemArmour", db.sum(ModType::Base, &["TotemArmour"], cfg));

    let totem_action_speed = 1.0
        + env
            .db
            .sum(ModType::Inc, &["TotemActionSpeed"], &EvalConfig::default())
            / 100.0;
    out.set("TotemActionSpeed", totem_action_speed);
    Some(totem_action_speed)
}

/// Applies `totemFireOnce` hit timing after final `Speed` is known (`CalcOffence.lua:2451-2454`).
pub(in super::super) fn apply_fire_once(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    speed: f64,
    out: &mut Poe1CalcOutput,
) {
    if skill.has_flag("totem") && skill_data_flag(db, cfg, "totemFireOnce") && speed > 0.0 {
        let hit_time = 1.0 / speed + out.stat("TotemPlacementTime");
        if hit_time > 0.0 {
            out.set("HitTime", hit_time);
            out.set("HitSpeed", 1.0 / hit_time);
        }
    }
}
