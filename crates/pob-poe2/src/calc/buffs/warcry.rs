//! The warcry buffs of the player (`CalcPerform.lua:2261-2310`).

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};
use pob_data_gen::game_data::SkillLevelDef;

use super::{BuffCollector, merge_mod, scale_one};
use crate::calc::offense::mechanics::skill_cooldown;
use crate::calc::offense::skill_stats::primary_duration;
use crate::calc::setup::Env;
use crate::calc::skill::{GlobalMod, SkillSetup};

/// A warcry skill, whose duration and cooldown give its uptime.
pub(super) struct WarcrySkill<'a> {
    pub(super) db: &'a ModDB<'a>,
    pub(super) cfg: &'a EvalConfig,
    pub(super) setup: &'a SkillSetup,
    pub(super) level_def: Option<&'a SkillLevelDef>,
}

/// The part of the time that the warcry is active (`CalcPerform.lua:2289-2291`).
pub(super) fn uptime(env: &Env, skill: &WarcrySkill<'_>) -> f64 {
    if env
        .db
        .flag(&["Condition:WarcryMaxHit"], &EvalConfig::default())
    {
        return 1.0;
    }
    let duration = primary_duration(env, skill.db, skill.setup, skill.cfg);
    let tick_rate = env.misc.server_tick_rate;
    let cooldown = skill_cooldown(skill.db, skill.cfg, skill.setup, skill.level_def, tick_rate)
        .map_or(0.0, |cooldown| cooldown.value);
    (duration / cooldown).min(1.0)
}

/// Scales a `Warcry` effect of the warcry `skill` for the player by the buff effect and the
/// uptime of the warcry (`CalcPerform.lua:2297-2305`). The `Warcry` effects of the data have no
/// `div`, so the power does not scale them.
pub(super) fn scaled(env: &Env, skill: &WarcrySkill<'_>, mut gm: GlobalMod) -> GlobalMod {
    let (db, cfg) = (skill.db, skill.cfg);
    let inc = db.sum(
        ModType::Inc,
        &["BuffEffect", "BuffEffectOnSelf", "BuffEffectOnPlayer"],
        cfg,
    );
    let magnitude =
        (1.0 + db.sum(ModType::Inc, &["Magnitude"], cfg) / 100.0) * db.more(&["Magnitude"], cfg);
    let more = db.more(&["BuffEffect", "BuffEffectOnSelf"], cfg) * magnitude;
    let mult = (1.0 + inc / 100.0) * more * uptime(env, skill);
    gm.modifier = scale_one(env, gm.modifier, mult);
    gm
}

/// Adds the `Warcry` effect `gm` of a warcry to the buffs of the player, and makes the player
/// affected by the warcry.
pub(super) fn apply(env: &Env, skill_db: &ModDB<'_>, gm: GlobalMod, collector: &mut BuffCollector) {
    let global = EvalConfig::default();
    if skill_db.flag(&["CannotShareWarcryBuffs"], &global)
        || env.db.flag(&["CannotGainWarcryBuffs"], &global)
        || gm.scope.not_player
    {
        return;
    }
    collector.affected.insert(affected_name(&gm.effect_name));
    let entry = collector.by_name.entry(gm.effect_name).or_default();
    merge_mod(entry, gm.modifier);
}

/// The name of the `AffectedBy` condition of a warcry: `Infernal` for Infernal Cry.
fn affected_name(warcry: &str) -> String {
    warcry
        .replace(" Cry", "")
        .replace("'s", "")
        .replace(' ', "")
}
