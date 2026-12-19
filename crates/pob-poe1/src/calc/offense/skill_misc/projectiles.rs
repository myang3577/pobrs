//! Projectile, chain, split, fork, and pierce counts of a skill (`CalcOffence.lua:1060-1160`).

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

use super::super::skill::MainSkill;
use crate::calc::breakdown::calcs::offense::skill_stats;
use crate::calc::modlib::{modifier, set_skill_data};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

fn proj_delta(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    if db.flag(&["SingleProjectile"], cfg) {
        0.0
    } else {
        ((db.sum(ModType::Base, &["ProjectileCount"], cfg) - 1.0)
            * db.more(&["ProjectileCount"], cfg))
        .floor()
    }
}

/// `skillFlags.chaining`: chaining skills and projectile skills.
pub(in crate::calc::offense) fn is_chaining(skill: &MainSkill<'_>) -> bool {
    skill.has_flag("chaining")
}

/// Maximum chains of a chaining skill, or `None` when the skill cannot chain
/// (`CalcOffence.lua:1074`).
fn chain_max(skill: &MainSkill<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> Option<f64> {
    if !is_chaining(skill) || db.flag(&["CannotChain", "NoAdditionalChains"], cfg) {
        return None;
    }
    let names: &[&str] = if skill.is_projectile() {
        &["ChainCountMax"]
    } else {
        &["ChainCountMax", "BeamChainCountMax"]
    };
    let mut chain_max = db.sum(ModType::Base, names, cfg);
    if db.flag(&["AdditionalProjectilesAddChainsInstead"], cfg) {
        chain_max += proj_delta(db, cfg);
    }
    Some(chain_max * db.more(&["ChainCountMax"], cfg))
}

/// Sets the chain and projectile outputs, and the chain stats that skill modifiers read.
pub(in crate::calc::offense) fn calc_projectiles_and_chains(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    if is_chaining(skill) {
        calc_chaining(skill, db, cfg, out);
    }
    if skill.is_projectile() {
        calc_projectile(env, skill, db, cfg, out);
        let count = out.stat("ProjectileCount");
        db.state.set_stat("ProjectileCount", count);
        // Projectiles that fire one after the other all hit the same target.
        let sequential = db.flag(&["SequentialProjectiles"], cfg)
            && !db.flag(
                &[
                    "OneShotProj",
                    "NoAdditionalProjectiles",
                    "SingleProjectile",
                    "TriggeredBySnipe",
                ],
                cfg,
            );
        if sequential {
            let count = db.sum(ModType::Base, &["ProjectileCount"], cfg);
            set_skill_data(db, "dpsMultiplier", count);
        }
    }
}

fn calc_chaining(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let Some(chain_max) = chain_max(skill, db, cfg) else {
        out.text
            .insert("ChainMaxString".to_owned(), "Cannot chain".to_owned());
        return;
    };
    let chain = chain_max.min(db.sum(ModType::Base, &["ChainCount"], cfg));
    out.set("ChainMax", chain_max);
    out.set("ChainMaxString", chain_max);
    out.set("Chain", chain);
    out.set("ChainRemaining", (chain_max - chain).max(0.0));
}

fn calc_split(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let base = db.sum(ModType::Base, &["SplitCount"], cfg)
        + env.enemy_db.sum(ModType::Base, &["SelfSplitCount"], cfg);
    if db.flag(&["CannotSplit"], cfg) || skill.has_type("ProjectileNumber") {
        // Upstream writes it with the breakdown of the main output (`CalcOffence.lua:1108`).
        if base > 0.0 {
            out.text
                .insert("SplitCountString".to_owned(), "Cannot split".to_owned());
        }
        return;
    }
    let split = [
        base,
        if db.flag(&["AdditionalProjectilesAddSplitsInstead"], cfg) {
            proj_delta(db, cfg)
        } else {
            0.0
        },
        if db.flag(&["AdditionalChainsAddSplitsInstead"], cfg) {
            db.sum(ModType::Base, &["ChainCountMax"], cfg)
        } else {
            0.0
        },
    ]
    .into_iter()
    .sum::<f64>();
    out.set("SplitCount", split);
    out.set("SplitCountString", split);
}

fn calc_fork(db: &dyn ModStore, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    if db.flag(&["CannotFork"], cfg) {
        out.text
            .insert("ForkCountString".to_owned(), "Cannot fork".to_owned());
    } else if db.flag(&["ForkOnce"], cfg) {
        let cap = if db.flag(&["ForkTwice"], cfg) {
            2.0
        } else {
            1.0
        };
        let fork_max = db.sum(ModType::Base, &["ForkCountMax"], cfg).min(cap);
        let forked = fork_max.min(db.sum(ModType::Base, &["ForkedCount"], cfg));
        out.set("ForkCountMax", fork_max);
        out.set("ForkedCount", forked);
        out.set("ForkCountString", fork_max);
        out.set("ForkRemaining", (fork_max - forked).max(0.0));
    } else {
        out.text
            .insert("ForkCountString".to_owned(), "0".to_owned());
    }
}

fn calc_pierce(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    if db.flag(&["CannotPierce"], cfg) {
        out.set("PierceCount", 0.0);
        out.text
            .insert("PierceCountString".to_owned(), "Cannot pierce".to_owned());
        return;
    }
    if db.flag(&["PierceAllTargets"], cfg)
        || env
            .enemy_db
            .flag(&["AlwaysPierceSelf"], &EvalConfig::default())
    {
        out.set("PierceCount", 100.0);
        out.text
            .insert("PierceCountString".to_owned(), "All targets".to_owned());
    } else {
        let pierce = db.sum(ModType::Base, &["PierceCount"], cfg);
        out.set("PierceCount", pierce);
        out.set("PierceCountString", pierce);
    }
    let pierced = out
        .stat("PierceCount")
        .min(db.sum(ModType::Base, &["PiercedCount"], cfg));
    out.set("PiercedCount", pierced);
}

fn calc_projectile(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let proj_count = if db.flag(&["NoAdditionalProjectiles", "SingleProjectile"], cfg) {
        1.0
    } else {
        let proj_min = db.sum(ModType::Base, &["ProjectileCountMinimum"], cfg);
        let proj_max = db
            .override_val(&["ProjectileCountMaximum"], cfg)
            .and_then(|v| v.as_number())
            .unwrap_or(f64::INFINITY);
        let proj = (db.sum(ModType::Base, &["ProjectileCount"], cfg)
            * db.more(&["ProjectileCount"], cfg))
        .floor();
        proj.min(proj_max).max(proj_min)
    };
    out.set("ProjectileCount", proj_count);
    if db.flag(&["AdditionalProjectilesAddBouncesInstead"], cfg) {
        let sum = |name: &str| db.sum(ModType::Base, &[name], cfg);
        let bounces = if db.flag(&["SingleProjectile"], cfg) {
            0.0
        } else {
            sum("ProjectileCount") + sum("BounceCount") - 1.0
        };
        let more = db.more(&["ProjectileCount"], cfg);
        out.set("BounceCount", (bounces * more).floor());
    }
    calc_split(env, skill, db, cfg, out);
    calc_fork(db, cfg, out);
    calc_pierce(env, db, cfg, out);
    out.set(
        "ProjectileSpeedMod",
        modifier(db, cfg, &["ProjectileSpeed"]),
    );
    if let Some(b) = out.skill_breakdown() {
        skill_stats::set_mod(b, "ProjectileSpeedMod", (db, cfg), &["ProjectileSpeed"]);
    }
}
