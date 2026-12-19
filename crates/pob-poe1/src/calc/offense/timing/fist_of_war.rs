//! Fist of War, which boosts some slams (`CalcOffence.lua:3027-3060`).

use pob_core::breakdown::warcry as breakdown;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

use super::super::skill::MainSkill;
use super::warcry::{max_hit, scale};
use crate::calc::output::Poe1CalcOutput;

/// Boosts a slam with Fist of War (`CalcOffence.lua:3027-3060`).
pub(super) fn boost(
    skill: &MainSkill<'_>,
    db: &ModDB<'_>,
    cfg: &EvalConfig,
    speed: f64,
    out: &mut Poe1CalcOutput,
) -> Option<Mod> {
    let cooldown = db.sum(ModType::Base, &["FistOfWarCooldown"], cfg);
    out.set("FistOfWarCooldown", cooldown);
    if cooldown == 0.0
        || !skill.has_type("Slam")
        || skill.has_type("Vaal")
        || skill.has_type("OtherThingUsesSkill")
    {
        return None;
    }
    let global = EvalConfig::default();
    let damage = db.sum(ModType::Base, &["FistOfWarDamageMultiplier"], &global) / 100.0;
    let uptime = (1.0 / speed / cooldown).min(1.0) * 100.0;
    let (average, max) = (1.0 + damage * uptime / 100.0, 1.0 + damage);
    out.set("FistOfWarDamageMultiplier", damage);
    out.set("FistOfWarUptimeRatio", uptime);
    out.set("AvgFistOfWarDamage", damage);
    out.set("AvgFistOfWarDamageEffect", average);
    out.set("MaxFistOfWarDamageEffect", max);
    if let Some(b) = out.skill_breakdown() {
        breakdown::fist_of_war(b, (speed, cooldown, uptime), (damage, average));
    }
    scale(out, "TheoreticalOffensiveWarcryEffect", average);
    scale(out, "TheoreticalMaxOffensiveWarcryEffect", max);
    let area = db.sum(ModType::Base, &["FistOfWarIncAoE"], &global);
    let area = if max_hit(db) {
        area
    } else {
        (area / 100.0 * uptime).floor()
    };
    Some(Mod::number("AreaOfEffect", ModType::Inc, area).with_source("Fist of War Boosted AoE"))
}
