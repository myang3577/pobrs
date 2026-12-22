//! Brands: activation rate and the number of attached Brands.

use super::SkillFunc;
use pob_core::breakdown::lua_format::{d, ne};
use pob_core::mod_db::{ModStore, ModType};

/// Number of Brands attached to the enemy: the configured number, up to the limits
/// (`CalcPerform.lua:1399`).
pub(in crate::calc::offense) fn attached(
    configured: f64,
    db: &dyn ModStore,
    cfg: &pob_core::mod_db::EvalConfig,
) -> f64 {
    let sum = |name: &str| db.sum(ModType::Base, &[name], cfg);
    let limit = sum("BrandsAttachedLimit").min(sum("ActiveBrandLimit"));
    if configured > 0.0 {
        configured.min(limit)
    } else {
        limit
    }
}

/// Sets the Brand outputs, the activation rate, and the damage of the attached Brands.
pub(super) fn set_attached(func: &mut SkillFunc<'_, '_>) {
    if !func.skill.has_type("Brand") {
        return;
    }
    let configured = func
        .env
        .config
        .input_number("BrandsAttachedToEnemy")
        .unwrap_or(0.0);
    let count = attached(configured, func.db, func.cfg);
    let range = func.env.constants.misc.brand_attachment_range_base
        * crate::calc::modlib::modifier(func.db, func.cfg, &["BrandAttachmentRange"]);
    func.out.set("BrandAttachmentRange", range);
    func.out.set("BrandAttachmentRangeMetre", range / 10.0);
    if let Some(b) = func.out.skill_breakdown() {
        crate::calc::breakdown::calcs::offense::skill_stats::radius_only(
            b,
            "BrandAttachmentRange",
            range,
        );
    }
    func.out
        .set("ActiveBrandLimit", func.base("ActiveBrandLimit"));
    func.out.set("AttachedBrandCount", count);
    set_activation_time(func);
    // Wintertide Brand adds the damage of its attached Brands to its stages.
    let label = if func.id() == "WintertideBrand" && func.part() == 1 {
        func.set("countsAttachedBrandsInDamage", 1.0);
        wintertide(func, count);
        "Average Damage"
    } else {
        func.scale_shown_dps(count);
        "DPS"
    };
    // `CalcOffence.lua:1932-1935`
    func.out.skill.info_message = Some(format!("{label} for {}", attached_text(count)));
}

/// "N attached Brands" of `infoMessage`, for the number `count`.
pub(in crate::calc::offense) fn attached_text(count: f64) -> String {
    let plural = if ne(count, 1.0) { "s" } else { "" };
    format!("{} attached Brand{plural}", d(count))
}

fn set_activation_time(func: &mut SkillFunc<'_, '_>) {
    let energy = match func.id() {
        "PenanceBrand" => func.multiplier("PenanceBrandMaxEnergy"),
        "BrandSupport"
        | "ArmageddonBrand"
        | "ArmageddonBrandAltY"
        | "PenanceBrandAltX"
        | "PenanceBrandAltY"
        | "StormBrand"
        | "StormBrandAltX"
        | "WintertideBrand" => 1.0,
        _ => return,
    };
    let seconds = func.data("repeatFrequency") * energy
        / (1.0 + func.inc(&["Speed", "BrandActivationFrequency"]))
        / func.more("BrandActivationFrequency");
    func.set("hitTimeOverride", seconds);
}

/// Average damage of the stages of Wintertide Brand and of the damage at its end.
fn wintertide(func: &mut SkillFunc<'_, '_>, attached: f64) {
    use crate::calc::offense::timing;
    let interval = func.data("hitTimeOverride");
    let debuff = timing::debuff_duration_mult(func.env, func.cfg);
    let duration = (func.data("duration")
        + func
            .db
            .sum(ModType::Base, &["Duration", "PrimaryDuration"], func.cfg))
        * crate::calc::modlib::modifier(func.db, func.cfg, &["Duration", "PrimaryDuration"])
            .max(0.0)
        * debuff;
    if interval <= 0.0 || duration <= 0.0 {
        return;
    }
    let per_stage = func.multiplier("WintertideBrandDamagePerStage");
    let stages = (duration / interval)
        .floor()
        .min(func.multiplier("WintertideBrandMaxStages"));
    let at_max = (duration - stages * interval).max(0.0);
    let average = (stages * (stages - 1.0) / 2.0 * interval + stages * at_max) / duration;
    let end_base = func.data("durationTertiary")
        + func
            .db
            .sum(ModType::Base, &["Duration", "TertiaryDuration"], func.cfg);
    let end_mod =
        crate::calc::modlib::modifier(func.db, func.cfg, &["Duration", "TertiaryDuration"])
            .max(0.0);
    let end = timing::tick_round(
        end_base * end_mod * debuff,
        func.env.constants.misc.server_tick_rate,
    );
    let end_uptime = (end / duration).min(1.0);
    let more = attached * (100.0 + average * per_stage) + end_uptime * (100.0 + stages * per_stage)
        - 100.0;
    func.add("Damage", ModType::More, more);
}
