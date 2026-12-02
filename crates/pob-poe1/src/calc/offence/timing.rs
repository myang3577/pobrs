//! Skill timing and area: `Repeats`, `Cooldown`, `StoredUses`, `Duration`, `DurationMod`,
//! `AreaOfEffectMod`, `AreaOfEffectRadius`, and `AreaOfEffectRadiusMetres`.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::SERVER_TICK_RATE;
use super::skill::MainSkill;
use super::skill_data;
use crate::calc::modlib::{modifier, skill_data_flag, skill_data_num};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const BUFF_EXPIRATION_SLOW_CAP: f64 = 0.25;

/// Timing values that the cost per second needs.
pub(super) struct Timing {
    pub(super) repeats: f64,
    pub(super) cooldown: Option<f64>,
}

/// `calcAreaMod`: the area modifier in whole percent steps.
fn area_mod(inc: f64, more: f64) -> f64 {
    let base = (inc * 100.0).round();
    let finished = (more.max(0.0) * 100.0).round();
    let percent = base * finished / 100.0;
    let percent = if percent >= 0.0 {
        percent.floor()
    } else {
        percent.ceil()
    };
    percent.max(0.0) / 100.0
}

fn calc_radius(base_radius: f64, area_mod: f64, radius_mod: f64) -> f64 {
    let radius_pct = ((100.0 * area_mod.sqrt()).floor() * radius_mod).floor();
    (base_radius * radius_pct / 100.0).floor()
}

fn can_repeat(skill: &MainSkill<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> bool {
    const EXCLUDE: [&str; 5] = [
        "Instant",
        "Channel",
        "Triggered",
        "Retaliation",
        "NonRepeatable",
    ];
    !db.flag(&["CannotRepeat"], cfg)
        && (skill.is_attack() || skill.has_type("Spell"))
        && !EXCLUDE.iter().any(|t| skill.has_type(t))
}

fn calc_duration(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    base_meta: Option<&skill_data::SkillBaseData>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let duration_mod = modifier(db, cfg, &["Duration", "PrimaryDuration"]).max(0.0);
    out.set("DurationMod", duration_mod);
    let duration_base = skill_data_num(db, cfg, "duration")
        .or_else(|| base_meta.and_then(|d| d.duration))
        .unwrap_or(0.0)
        + db.sum(ModType::Base, &["Duration", "PrimaryDuration"], cfg);
    if duration_base <= 0.0 {
        return;
    }
    let _ = skill;
    let debuff = skill_data_flag(db, cfg, "debuff") || base_meta.is_some_and(|d| d.debuff);
    let debuff_mult = if debuff {
        1.0 / modifier(&env.enemy_db, cfg, &["BuffExpireFaster"]).max(BUFF_EXPIRATION_SLOW_CAP)
    } else {
        1.0
    };
    let dur = duration_base * duration_mod * debuff_mult;
    out.set(
        "Duration",
        (dur * SERVER_TICK_RATE).ceil() / SERVER_TICK_RATE,
    );
}

fn calc_area(
    skill: &MainSkill<'_>,
    base_meta: Option<&skill_data::SkillBaseData>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let radius_base =
        skill_data_num(db, cfg, "radius").or_else(|| base_meta.and_then(|d| d.radius));
    if !(skill.has_type("Area") || radius_base.is_some()) {
        return;
    }
    let inc = 1.0 + db.sum(ModType::Inc, &["AreaOfEffect", "AreaOfEffectPrimary"], cfg) / 100.0;
    let more = db.more(&["AreaOfEffect", "AreaOfEffectPrimary"], cfg);
    let aoe_mod = area_mod(inc, more);
    out.set("AreaOfEffectMod", aoe_mod);
    if let Some(radius) = radius_base {
        let extra = skill_data_num(db, cfg, "radiusExtra").unwrap_or(0.0);
        let total_base = radius + extra + db.sum(ModType::Base, &["AreaOfEffect"], cfg);
        let radius_mod = modifier(db, cfg, &["AreaOfEffectRadius"]);
        let final_radius = calc_radius(total_base, aoe_mod, radius_mod);
        out.set("AreaOfEffectRadius", final_radius);
        out.set("AreaOfEffectRadiusMetres", final_radius / 10.0);
    }
}

fn calc_cooldown(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> Option<f64> {
    let added = db.sum(ModType::Base, &["CooldownRecovery"], cfg);
    let base = skill.level.and_then(|l| l.cooldown);
    if base.is_none() && added == 0.0 {
        return None;
    }
    let overridden = db
        .override_val(&["CooldownRecovery"], cfg)
        .and_then(|v| v.as_number());
    let value = overridden.unwrap_or_else(|| {
        let recovery = modifier(db, cfg, &["CooldownRecovery"]);
        if recovery <= 0.0 {
            return f64::INFINITY;
        }
        let raw = (base.unwrap_or(0.0) + added) / recovery;
        (raw * SERVER_TICK_RATE).ceil() / SERVER_TICK_RATE
    });
    out.set("Cooldown", value);
    Some(value)
}

pub(super) fn calculate(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> Timing {
    let repeat_bonus = if can_repeat(skill, db, cfg) {
        db.sum(ModType::Base, &["RepeatCount"], cfg)
    } else {
        0.0
    };
    let repeats = 1.0 + repeat_bonus;
    out.set("Repeats", repeats);
    if repeats > 1.0 {
        out.set("RepeatCount", repeats);
    }
    let base_meta = skill_data::get(&skill.skill.id);
    calc_duration(env, skill, base_meta.as_ref(), db, cfg, out);
    calc_area(skill, base_meta.as_ref(), db, cfg, out);
    let cooldown = calc_cooldown(skill, db, cfg, out);
    if let Some(base_uses) = skill.level.and_then(|l| l.stored_uses) {
        let additional = db.sum(
            ModType::Base,
            &["AdditionalCooldownUses", "AdditionalUses"],
            cfg,
        );
        out.set("StoredUses", f64::from(base_uses) + additional);
    }
    Timing { repeats, cooldown }
}
