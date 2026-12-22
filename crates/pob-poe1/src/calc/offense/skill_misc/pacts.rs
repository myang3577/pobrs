//! Empowerment of eligible spells by pacts (`CalcOffence.lua:2920`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

use super::super::skill::MainSkill;
use super::super::timing;
use super::{enabled_skills_where, is_chaining, stored_cooldown_uses};
use crate::calc::breakdown::calcs::pacts::{self as breakdown, PactUptime};
use crate::calc::modlib::modifier;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

fn eligible_pact(skill: &MainSkill<'_>, pact: &str) -> bool {
    if !skill.has_type("Spell") || skill.has_type("Brand") {
        return false;
    }
    // Pact of K'Tash is for Vaal skills, and the other pacts are for other skills.
    if skill.has_type("Vaal") != (pact == "PactOfKtash") {
        return false;
    }
    match pact {
        "PactOfGhorr" => skill.has_type("DamageOverTime"),
        "PactOfKtash" => skill.has_type("Damage") || skill.has_type("DamageOverTime"),
        "PactOfLycia" => {
            skill.has_type("Channel") && !skill.is_ground_skill() && !skill.has_type("Triggered")
        }
        "PactOfBeidat" => {
            !skill.has_type("Channel")
                && (skill.is_projectile() || skill.has_type("Cascadable") || is_chaining(skill))
        }
        _ => false,
    }
}

/// Empowers eligible spells with an enabled pact. Runs after the projectile count, because Pact
/// of Beidat adds to it.
pub(in crate::calc::offense) fn apply_pacts(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    for (id, key) in [
        ("PactOfLycia", "Lycia"),
        ("PactOfBeidat", "Beidat"),
        ("PactOfGhorr", "Ghorr"),
        ("PactOfKtash", "Ktash"),
    ] {
        if eligible_pact(skill, id)
            && let Some((pact, _)) = enabled_skills_where(env, |pact| pact.id == id).next()
        {
            apply_pact(env, (skill, &pact), key, db, cfg, out);
        }
    }
}

fn apply_pact(
    env: &Env<'_>,
    (skill, pact): (&MainSkill<'_>, &MainSkill<'_>),
    key: &str,
    db: &mut ModDB<'_>,
    skill_cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let pact_db = pact.mod_db(env);
    let cfg = pact.config();
    if pact_db.flag(&["DisableSkill"], &cfg) && !pact_db.flag(&["EnableSkill"], &cfg) {
        return;
    }
    let Some(cooldown) =
        timing::calc_cooldown(pact, &pact_db, &cfg, env.constants.misc.server_tick_rate)
    else {
        return;
    };
    let cast_rate = modifier(&pact_db, &cfg, &["Speed"]) * out.stat("ActionSpeedMod")
        / pact.base_time(&pact_db, &cfg);
    let cast_time = 1.0 / cast_rate.min(env.constants.misc.server_tick_rate);
    let count = pact_db.sum(ModType::Base, &[&format!("{key}EmpoweredSpells")], &cfg);
    let stored = stored_cooldown_uses(pact, &pact_db, &cfg);
    let use_rate = out.stat("Speed") / out.stat("Repeats");
    let uptime = if use_rate == 0.0 {
        1.0
    } else {
        ((count / use_rate / (cooldown + cast_time)).min(1.0) * stored).min(1.0)
    };
    let effect = if env.config.text("pactMode") == Some("MAX") {
        1.0
    } else {
        uptime
    };
    out.set_flag("CreatePactOffensiveCalcSection", true);
    out.set_flag(&format!("PactOf{key}Calculated"), true);
    out.set(&format!("PactOf{key}Cooldown"), cooldown);
    out.set(&format!("PactOf{key}CastTime"), cast_time);
    out.set(&format!("{key}EmpoweredCount"), count);
    out.set(&format!("{key}UpTimeRatio"), uptime * 100.0);
    if let Some(b) = out.skill_breakdown() {
        let values = PactUptime {
            count,
            use_rate,
            cooldown,
            cast_time,
            stored_uses: stored,
            uptime: uptime * 100.0,
        };
        breakdown::uptime(b, key, &values);
    }
    let values = pact_db.list(&[&format!("{key}PactDamage")], &cfg);
    if let Some(ModValue::ListEntry(entry)) = values.first()
        && let Some(ModValue::Text(json)) = entry.get("mod")
        && let Ok(mut damage) = serde_json::from_str::<Mod>(json)
        && let ModValue::Number(value) = &mut damage.value
    {
        *value *= effect;
        db.add_mod(damage.with_source(&pact.skill.name));
    }
    let pact_sum = |name: &str| pact_db.sum(ModType::Base, &[name], &cfg) * effect;
    if key == "Beidat" {
        let coverage = BeidatCoverage {
            projectiles: pact_sum("BeidatAdditionalProjectiles"),
            beam_chains: pact_sum("BeidatAdditionalBeamChains"),
            cascades: pact_sum("BeidatAdditionalCascades"),
        };
        apply_beidat_coverage(skill, db, skill_cfg, &coverage, out);
    }
    if key == "Ktash" {
        out.set(
            "KtashSoulRefundChance",
            pact_sum("KtashPactSoulRefundChance"),
        );
        if let Some(&duration) = out.stats.get("SoulGainPreventionDuration") {
            let scale = 1.0 + pact_sum("KtashPactSoulGainPrevention") / 100.0;
            let duration =
                timing::tick_round(duration * scale, env.constants.misc.server_tick_rate)
                    .max(1.0 / env.constants.misc.server_tick_rate);
            out.set("SoulGainPreventionDuration", duration);
        }
    }
}

/// Pact of Beidat coverage bonuses, already scaled by the pact uptime.
struct BeidatCoverage {
    projectiles: f64,
    beam_chains: f64,
    cascades: f64,
}

/// Adds the Pact of Beidat projectiles, beam chains, and cascades (`CalcOffence.lua:2971`).
fn apply_beidat_coverage(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    coverage: &BeidatCoverage,
    out: &mut Poe1CalcOutput,
) {
    if skill.is_projectile() && !db.flag(&["NoAdditionalProjectiles", "SingleProjectile"], cfg) {
        out.set("BeidatAdditionalProjectiles", coverage.projectiles);
        out.set(
            "ProjectileCount",
            out.stat("ProjectileCount") + coverage.projectiles,
        );
    }
    if !skill.is_projectile() && out.stats.contains_key("ChainMax") {
        let extra = coverage.beam_chains * db.more(&["ChainCountMax"], cfg);
        let chain_max = out.stat("ChainMax") + extra;
        out.set("BeidatAdditionalBeamChains", extra);
        out.set("ChainMax", chain_max);
        out.set("ChainMaxString", chain_max);
        out.set("ChainRemaining", (chain_max - out.stat("Chain")).max(0.0));
    }
    if skill.has_type("Cascadable") {
        out.set("BeidatAdditionalCascades", coverage.cascades);
    }
}
