//! What a warcry exports (`CalcPerform.lua:2261-2350`). Upstream writes the power bonus of a
//! modifier into its `GlobalEffect` tag, so the exported tag has `warcryPowerBonus`.

use pob_core::mod_db::{EvalConfig, ModStore, ModType, ModValue};
use pob_data_gen::constants::StatTag;

use super::lines::tags_text;
use super::rules::{SkillContext, calc_mod};
use super::skill_buffs::SkillBuff;
use super::{Exported, SkillExports};
use crate::calc::offence::mechanics::skill_cooldown;
use crate::calc::offence::skill_stats::primary_duration;

/// Warcry power: its override, or its base with its increase, at least the minimum.
fn warcry_power(ctx: &SkillContext<'_>) -> f64 {
    let db = &ctx.env.db;
    let cfg = EvalConfig::default();
    if let Some(ModValue::Number(power)) = db.override_val(&["WarcryPower"], &cfg) {
        return power;
    }
    let base = db.sum(ModType::Base, &["WarcryPower"], &cfg)
        * (1.0 + db.sum(ModType::Inc, &["WarcryPower"], &cfg) / 100.0);
    base.max(db.sum(ModType::Base, &["MinimumWarcryPower"], &cfg))
}

/// The part of the time that the warcry is active.
fn uptime(ctx: &SkillContext<'_>) -> f64 {
    if ctx
        .env
        .db
        .flag(&["Condition:WarcryMaxHit"], &EvalConfig::default())
    {
        return 1.0;
    }
    let duration = primary_duration(ctx.env, ctx.skill_db, ctx.setup, ctx.cfg);
    let tick_rate = ctx.env.misc.server_tick_rate;
    let cooldown = skill_cooldown(ctx.skill_db, ctx.cfg, ctx.setup, ctx.level_def, tick_rate)
        .map_or(0.0, |cooldown| cooldown.value);
    (duration / cooldown).min(1.0)
}

pub(super) fn export(exports: &mut SkillExports, ctx: &SkillContext<'_>, buff: &SkillBuff<'_>) {
    if !ctx.env.mode.buffs()
        || ctx
            .skill_db
            .flag(&["CannotShareWarcryBuffs"], &EvalConfig::default())
    {
        return;
    }
    let power = warcry_power(ctx);
    let mut mods = buff.mods.clone();
    for (m, tags) in mods.iter_mut().zip(&buff.raw_tags) {
        let Some(first) = tags.first().filter(|tag| is_warcry(tag)) else {
            continue;
        };
        let field = |name: &str| first.fields.get(name).and_then(serde_json::Value::as_f64);
        let Some(div) = field("div") else {
            continue;
        };
        let limited = field("limit").map_or(power, |limit| power.min(limit));
        let mut tags = tags.to_vec();
        tags[0].fields.insert(
            "warcryPowerBonus".to_owned(),
            (limited / div).floor().into(),
        );
        m.tags = Some(tags_text(&tags));
    }
    let mult = calc_mod(ctx.skill_db, ctx.cfg, &["BuffEffect"])
        * calc_mod(ctx.skill_db, ctx.cfg, &["Magnitude"])
        * uptime(ctx);
    exports
        .warcries
        .insert(buff.name.to_owned(), Exported::new(mult, mods));
}

fn is_warcry(tag: &StatTag) -> bool {
    tag.tag_type == "GlobalEffect"
        && tag
            .fields
            .get("effectType")
            .and_then(serde_json::Value::as_str)
            == Some("Warcry")
}
