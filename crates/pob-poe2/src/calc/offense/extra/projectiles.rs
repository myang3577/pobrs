//! Chain, projectile, split, fork, and pierce counts, and movement speed while using a skill.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModTag, ModType, ModValue};

use super::{ExtraOffenseInput, mod_mult_full};
use crate::calc::breakdown::calcs;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;

fn additional_projectile_bonus(db: &ModDB<'_>, cfg: &EvalConfig) -> f64 {
    (projectile_base(db, cfg) - 1.0) * db.more(&["ProjectileCount"], cfg)
}

fn projectile_base(db: &ModDB<'_>, cfg: &EvalConfig) -> f64 {
    db.sum(ModType::Base, &["ProjectileCount"], cfg)
        + 2.0 * db.sum(ModType::Base, &["TwoAdditionalProjectilesChance"], cfg) / 100.0
        + db.sum(ModType::Base, &["SurpassingProjectileChance"], cfg) / 100.0
}

/// Number of projectiles of a skill (`output.ProjectileCount`).
pub(super) fn projectile_count(db: &ModDB<'_>, cfg: &EvalConfig, setup: &SkillSetup) -> f64 {
    if db.flag(&["NoAdditionalProjectiles"], cfg) {
        let extra = setup
            .data
            .get("fixedProjectileCount")
            .filter(|&&fixed| fixed != 0.0)
            .and_then(|_| setup.data.get("extraBaseProjectiles"));
        1.0 + extra.copied().unwrap_or(0.0)
    } else {
        projectile_base(db, cfg) * db.more(&["ProjectileCount"], cfg)
    }
}

/// A skill and the modifiers that its projectiles read.
pub(super) struct ProjectileInput<'a> {
    pub db: &'a ModDB<'a>,
    pub cfg: &'a EvalConfig,
    pub setup: &'a SkillSetup,
    pub enemy_db: &'a ModDB<'a>,
}

/// Publishes the chain, fork, split, pierce, and projectile outputs as stats. Upstream calculates
/// them before the damage, so `PerStat` tags see them (`CalcOffence.lua:1560-1660`).
pub(in crate::calc::offense) fn publish_projectiles(
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    setup: &SkillSetup,
    env: &Env,
) {
    let mut scratch = CalcOutput::default();
    let input = ProjectileInput {
        db,
        cfg,
        setup,
        enemy_db: &env.enemy_db,
    };
    record_projectile_and_chaining(&input, &mut scratch);
    for (stat, value) in &scratch.numbers {
        db.state.set_stat(stat, *value);
    }
}

pub(super) fn record_projectile_and_chaining(inp: &ProjectileInput<'_>, out: &mut CalcOutput) {
    let is_proj = inp.setup.skill_flags.contains("projectile");
    let is_chain = inp.setup.skill_flags.contains("chaining") || is_proj;
    if is_chain {
        record_chaining(inp, is_proj, out);
    }
    if is_proj {
        record_projectile_counts(inp, out);
        record_split(inp, out);
        record_fork(inp, out);
        record_pierce(inp, out);
    }
}

fn record_chaining(inp: &ProjectileInput<'_>, is_proj: bool, out: &mut CalcOutput) {
    let db = inp.db;
    let cfg = inp.cfg;
    if db.flag(&["CannotChain", "NoAdditionalChains"], cfg) {
        out.set_text("ChainMaxString", "Cannot chain");
        return;
    }
    let mut chain_names = vec!["ChainCountMax"];
    if !is_proj {
        chain_names.push("BeamChainCountMax");
    }
    let base = db.sum(ModType::Base, &chain_names, cfg)
        + db.sum(ModType::Base, &["ChainChance"], cfg) / 100.0;
    let mut chain_max = base * db.more(&chain_names, cfg);
    if db.flag(&["AdditionalProjectilesAddChainsInstead"], cfg) {
        chain_max += additional_projectile_bonus(db, cfg);
    }
    let terrain = db
        .sum(ModType::Base, &["TerrainChainChance"], cfg)
        .min(100.0);
    let chain = chain_max.min(db.sum(ModType::Base, &["ChainCount"], cfg));
    out.set("ChainMax", chain_max);
    out.set("TerrainChain", terrain);
    out.set("ChainMaxString", chain_max);
    out.set("Chain", chain);
    out.set("ChainRemaining", (chain_max - chain).max(0.0));
}

fn record_projectile_counts(inp: &ProjectileInput<'_>, out: &mut CalcOutput) {
    let db = inp.db;
    let cfg = inp.cfg;
    out.set("ProjectileCount", projectile_count(db, cfg, inp.setup));
    out.set(
        "ProjectileSpeedMod",
        mod_mult_full(db, cfg, &["ProjectileSpeed"]),
    );
    if let Some(b) = out.breakdown() {
        calcs::offense::skill_kinds::modifiers(
            b,
            (db, cfg),
            "ProjectileSpeedMod",
            &["ProjectileSpeed"],
        );
    }
    out.set(
        "TwoAdditionalProjectiles",
        db.sum(ModType::Base, &["TwoAdditionalProjectilesChance"], cfg)
            .min(100.0),
    );
}

fn record_split(inp: &ProjectileInput<'_>, out: &mut CalcOutput) {
    let db = inp.db;
    let cfg = inp.cfg;
    if db.flag(&["CannotSplit"], cfg) || inp.setup.types.contains("ProjectileNumber") {
        return;
    }
    let mut split = db.sum(ModType::Base, &["SplitCount"], cfg)
        + inp.enemy_db.sum(ModType::Base, &["SelfSplitCount"], cfg);
    if db.flag(&["AdditionalProjectilesAddSplitsInstead"], cfg) {
        split += additional_projectile_bonus(db, cfg);
    }
    if db.flag(&["AdditionalChainsAddSplitsInstead"], cfg) {
        split += db.sum(ModType::Base, &["ChainCountMax"], cfg);
    }
    out.set("SplitCount", split);
    out.set("SplitCountString", split);
}

fn record_fork(inp: &ProjectileInput<'_>, out: &mut CalcOutput) {
    let db = inp.db;
    let cfg = inp.cfg;
    if db.flag(&["CannotFork"], cfg) {
        out.set_text("ForkCountString", "Cannot fork");
    } else if db.flag(&["ForkOnce"], cfg) {
        let cap = if db.flag(&["ForkTwice"], cfg) {
            2.0
        } else {
            1.0
        };
        let max_fork = db.sum(ModType::Base, &["ForkCountMax"], cfg).min(cap);
        let forked = max_fork.min(db.sum(ModType::Base, &["ForkedCount"], cfg));
        out.set("ForkCountMax", max_fork);
        out.set("ForkedCount", forked);
        out.set("ForkCountString", max_fork);
        out.set("ForkRemaining", (max_fork - forked).max(0.0));
    } else {
        out.set_text("ForkCountString", "0");
    }
}

fn record_pierce(inp: &ProjectileInput<'_>, out: &mut CalcOutput) {
    let db = inp.db;
    let cfg = inp.cfg;
    if db.flag(&["CannotPierce"], cfg) {
        out.set("PierceCount", 0.0);
        out.set_text("PierceCountString", "Cannot pierce");
        out.set("PiercedCount", 0.0);
        return;
    }
    let always_pierce = inp
        .enemy_db
        .flag(&["AlwaysPierceSelf"], &EvalConfig::default());
    let pierced = db.sum(ModType::Base, &["PiercedCount"], cfg);
    if db.flag(&["PierceAllTargets"], cfg) || always_pierce {
        out.set("PierceCount", 100.0);
        out.set_text("PierceCountString", "All targets");
        out.set("PiercedCount", 100.0_f64.min(pierced));
    } else {
        let pierce = db.sum(ModType::Base, &["PierceCount"], cfg)
            + db.sum(ModType::Base, &["PierceChance"], cfg) / 100.0;
        out.set("PierceCount", pierce);
        out.set("PierceCountString", pierce);
        out.set("PiercedCount", pierce.min(pierced));
    }
}

pub(super) fn record_movement_while_using(inp: &ExtraOffenseInput<'_>, out: &mut CalcOutput) {
    if !inp.setup.types.contains("UsableWhileMoving") {
        return;
    }
    let cfg = &inp.passes[0].cfg;
    let penalty_mod = match inp.db.override_val(&["MovementSpeedPenalty"], cfg) {
        Some(ModValue::Number(v)) => v.max(0.0),
        _ => mod_mult_full(inp.db, cfg, &["MovementSpeedPenalty"]).max(0.0),
    };
    let base = mod_mult_full(inp.db, cfg, &["SkillMovementSpeed"]);
    let total = (1.0 - base) * penalty_mod;
    let move_mod = out.number("MovementSpeedMod").unwrap_or(1.0);
    out.set("MovementSpeedWhileUsingSkill", (1.0 - total) * move_mod);
    out.set("MovementSpeedWhileUsingSkillPercent", (1.0 - total) * 100.0);
    if let Some(b) = out.breakdown() {
        let inc = inp.db.sum(ModType::Inc, &["MovementSpeedPenalty"], cfg);
        let more = inp.db.more(&["MovementSpeedPenalty"], cfg);
        calcs::offense::skill_types::movement_while_using(
            b,
            base,
            (inc, more),
            (1.0 - total) * 100.0,
        );
    }
}

/// Adds the modifier of Far Shot to a projectile skill (`CalcOffence.lua:1591`).
pub(in crate::calc::offense) fn apply_far_shot(db: &mut ModDB<'_>, setup: &SkillSetup) {
    let has_flag = db.flag(&["FarShot"], &EvalConfig::default());
    if has_flag && setup.skill_flags.contains("projectile") {
        db.add_mod(
            Mod::number("Damage", ModType::More, 100.0)
                .with_source("Far Shot")
                .with_flags(ModFlags::ATTACK | ModFlags::PROJECTILE)
                .with_tag(ModTag::DistanceRamp {
                    ramp: vec![(10.0, -0.2), (25.0, 0.0), (70.0, 0.6)],
                }),
        );
    }
}
