//! Ailment chances, ailment source damage, knockback, and stun outputs of spell hits.

use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use super::ExtraOffenseInput;
use crate::calc::breakdown::calcs;
use crate::calc::breakdown::calcs::offense::stun::StunDuration;
use crate::calc::damage::TYPES;
use crate::calc::defense::action_speed_mod;
use crate::calc::offense::HandResult;
use crate::calc::offense::ailments::threshold::{
    IGNITE_THRESHOLD, SHOCK_THRESHOLD, threshold_ailment_chances,
};
use crate::calc::offense::ailments::{
    AilmentEnv, BLEED_SPEC, POISON_SPEC, buildup_more_and_hit_override, can_do_ailment,
    flat_ailment_chances, mod_mult,
};
use crate::calc::offense::skill_cfg::allows_ailment;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;

/// Writes the chance on hit and on crit of an ailment. Crit-only mode zeroes the hit chance.
fn set_chances(out: &mut CalcOutput, ailment: &str, chances: (f64, f64), crit_only: bool) {
    let (on_hit, on_crit) = chances;
    out.set(
        &format!("{ailment}ChanceOnHit"),
        if crit_only { 0.0 } else { on_hit },
    );
    out.set(&format!("{ailment}ChanceOnCrit"), on_crit);
}

/// Writes the ailment chances and source damages, knockback, and the chill threshold of the hits
/// of `pass` in the output table `prefix`.
pub(super) fn record_pass_ailments(
    inp: &ExtraOffenseInput<'_>,
    pass: &HandResult,
    prefix: &str,
    out: &mut CalcOutput,
) {
    let cfg = &pass.cfg;
    let crit_only = inp.env.config.text("ailmentMode") == Some("CRIT");

    for name in [
        "ImpaleChanceOnCrit",
        "ScorchChance",
        "BrittleChance",
        "SappedChance",
        "ChaosPoisonChance",
    ] {
        out.set(&format!("{prefix}{name}"), 0.0);
    }
    record_knockback(inp, pass, prefix, out);

    let threshold_base = inp
        .constants
        .monster_tables
        .ailment_threshold
        .at_level(inp.env.enemy_level);
    let enemy_threshold =
        threshold_base * mod_mult(&inp.env.enemy_db, cfg, &["EnemyAilmentThreshold"]);
    let ailment_env = AilmentEnv {
        env: inp.env,
        db: inp.db,
        enemy: inp.enemy,
        enemy_threshold,
        debuff_dur_mult: 1.0,
        is_hit: cfg.flags.contains(ModFlags::HIT),
        ailment_mode_crit: crit_only,
        hit_speed: inp.comb.hit_speed.unwrap_or(inp.comb.speed),
        summoned_totems: None,
        setup: inp.setup,
    };

    for spec in [&BLEED_SPEC, &POISON_SPEC] {
        let ailment = spec.name;
        let hits = ailment_env.is_hit && allows_ailment(inp.setup, cfg, ailment);
        let chances = flat_ailment_chances(inp.env, inp.db, cfg, ailment, hits);
        set_chances(out, &format!("{prefix}{ailment}"), chances, crit_only);
    }
    for ailment in [&IGNITE_THRESHOLD, &SHOCK_THRESHOLD] {
        let chances = threshold_ailment_chances(&ailment_env, pass, ailment);
        set_chances(
            out,
            &format!("{prefix}{}", ailment.name),
            chances,
            crit_only,
        );
    }
    record_source_damages(inp, pass, prefix, out);
    record_chill(inp, pass, (prefix, enemy_threshold), crit_only, out);
    out.set(&format!("{prefix}FreezeChanceOnHit"), 0.0);
    out.set(&format!("{prefix}FreezeChanceOnCrit"), 0.0);
}

fn record_knockback(
    inp: &ExtraOffenseInput<'_>,
    pass: &HandResult,
    prefix: &str,
    out: &mut CalcOutput,
) {
    let kb = if inp.db.flag(&["Knockback"], &pass.cfg) {
        100.0
    } else {
        0.0
    };
    let self_chance = inp.env.enemy_db.sum(
        ModType::Base,
        &["SelfKnockbackChance"],
        &EvalConfig::default(),
    );
    let kb_chance =
        (kb * (1.0 - pass.crit_chance / 100.0) + kb * pass.crit_chance / 100.0 + self_chance)
            .min(100.0);
    out.set(&format!("{prefix}KnockbackChanceOnHit"), kb);
    out.set(&format!("{prefix}KnockbackChanceOnCrit"), kb);
    out.set(&format!("{prefix}KnockbackChance"), kb_chance);
    if kb_chance > 0.0 {
        let distance = (4.0 * mod_mult(inp.db, &pass.cfg, &["EnemyKnockbackDistance"])).round();
        out.set(&format!("{prefix}KnockbackDistance"), distance);
        if let Some(b) = out.breakdown() {
            calcs::offense::stun::knockback_distance(
                b,
                &format!("{prefix}KnockbackDistance"),
                distance,
            );
        }
    }
}

/// Writes the source damage of bleeding and poison when the hits can inflict them, and of
/// ignite and shock. `prefix` is the output prefix of a weapon, or empty for a spell.
fn record_source_damages(
    inp: &ExtraOffenseInput<'_>,
    pass: &HandResult,
    prefix: &str,
    out: &mut CalcOutput,
) {
    let is_hit = pass.cfg.flags.contains(ModFlags::HIT);
    for spec in [&BLEED_SPEC, &POISON_SPEC] {
        let ailment = spec.name;
        let hits = is_hit && allows_ailment(inp.setup, &pass.cfg, ailment);
        let chances = flat_ailment_chances(inp.env, inp.db, &pass.cfg, ailment, hits);
        if chances.0 + chances.1 > 0.0 && pass.hits.can_deal[spec.default_dmg_type] {
            let source = (prefix, ailment, spec.scales_from);
            record_ailment_source_damage(inp, pass, source, |_| 1.0, out);
        }
    }
    for ailment in [&IGNITE_THRESHOLD, &SHOCK_THRESHOLD] {
        let source = (prefix, ailment.name, ailment.scales_from);
        let mitigation = |index| ailment.mitigation(&pass.hits, index);
        record_ailment_source_damage(inp, pass, source, mitigation, out);
    }
}

/// Minimum and maximum hit damage that can inflict an ailment, per damage type.
fn record_ailment_source_damage(
    inp: &ExtraOffenseInput<'_>,
    pass: &HandResult,
    (prefix, ailment, scales_from): (&str, &str, [bool; 5]),
    mitigation: impl Fn(usize) -> f64,
    out: &mut CalcOutput,
) {
    let (db, cfg) = (inp.db, &pass.cfg);
    if !allows_ailment(inp.setup, cfg, ailment) {
        return;
    }
    for (idx, kind) in TYPES.iter().enumerate() {
        if !can_do_ailment(db, cfg, pass.hits.can_deal, ailment, idx, scales_from) {
            continue;
        }
        let (more, ov_hit) = buildup_more_and_hit_override(db, cfg, ailment, kind);
        let more = more * mitigation(idx);
        let hit_min = ov_hit.unwrap_or(pass.hits.stored_hit_min[idx]);
        let hit_max = ov_hit.unwrap_or(pass.hits.stored_hit_max[idx]);
        out.set(&format!("{prefix}{ailment}{kind}Min"), hit_min * more);
        out.set(&format!("{prefix}{ailment}{kind}Max"), hit_max * more);
    }
}

fn record_chill(
    inp: &ExtraOffenseInput<'_>,
    pass: &HandResult,
    (prefix, enemy_threshold): (&str, f64),
    crit_only: bool,
    out: &mut CalcOutput,
) {
    let chill_thresh = enemy_threshold / inp.env.game_constants.chill_effect_multiplier;
    out.set(&format!("{prefix}chillMinimumThreshold"), chill_thresh);
    let scales_from = [false, false, true, false, false];
    let chill_dmg: f64 = (0..TYPES.len())
        .filter(|&idx| {
            can_do_ailment(
                inp.db,
                &pass.cfg,
                pass.hits.can_deal,
                "Chill",
                idx,
                scales_from,
            )
        })
        .map(|idx| pass.hits.stored_hit_avg[idx] * pass.hits.normal_mult[idx])
        .sum();
    let chill_chance = if allows_ailment(inp.setup, &pass.cfg, "Chill") && chill_dmg > chill_thresh
    {
        100.0
    } else {
        0.0
    };
    let chances = (chill_chance, chill_chance);
    set_chances(out, &format!("{prefix}Chill"), chances, crit_only);
}

/// Stun threshold modifier and stun duration of the enemy for the hits of `pass`.
pub(in crate::calc::offense) struct EnemyStun {
    pub threshold_mod: f64,
    pub duration: f64,
    /// The parts of the duration, for the breakdowns.
    pub parts: StunDuration,
}

/// The stun of the enemy for the hits of `pass` (`CalcOffence.lua`, in the loop of the passes).
pub(in crate::calc::offense) fn enemy_stun(
    env: &Env,
    db: &dyn ModStore,
    setup: &SkillSetup,
    pass: &HandResult,
) -> EnemyStun {
    let cfg = &pass.cfg;
    let stun_red = -db.sum(ModType::Inc, &["EnemyStunThreshold"], cfg);
    let stun_thresh_mod = if stun_red > 75.0 {
        1.0 - (75.0 + (stun_red - 75.0) * 25.0 / (stun_red - 50.0)) / 100.0
    } else {
        1.0 - stun_red / 100.0
    };

    let base_stun = setup
        .data
        .get("baseStunDuration")
        .copied()
        .unwrap_or_else(|| {
            // Upstream uses 0.35 s (`CalcOffence.lua:6337`). The enemy is a monster: the client
            // gives its base stun duration.
            env.monster_constants.stun_base_duration_override_ms / 1000.0
        });
    let inc_dur = db.sum(ModType::Inc, &["EnemyStunDuration"], cfg);
    let inc_dur_crit = db.sum(ModType::Inc, &["EnemyStunDurationOnCrit"], cfg);
    let more_dur = db.more(&["EnemyStunDuration"], cfg);
    let enemy = &env.enemy_db;
    let double_chance = (db.sum(ModType::Base, &["DoubleEnemyStunDurationChance"], cfg)
        + enemy.sum(ModType::Base, &["SelfDoubleStunDurationChance"], cfg))
    .min(100.0);
    let inc_recov = enemy.sum(ModType::Inc, &["StunRecovery"], &EvalConfig::default());
    let denom = 1.0 + inc_recov / 100.0;
    let mut stun_dur = if denom > 0.0 {
        base_stun * more_dur / denom
    } else {
        0.0
    };
    let (mut min, mut max) = (stun_dur, stun_dur);
    let crit = pass.crit_chance;
    if inc_dur_crit != 0.0 && crit != 0.0 {
        stun_dur *= 1.0 + (inc_dur + inc_dur_crit * crit / 100.0) / 100.0;
        let min_inc = if crit >= 100.0 {
            inc_dur + inc_dur_crit
        } else {
            inc_dur
        };
        min *= 1.0 + min_inc / 100.0;
        max *= 1.0 + (inc_dur + inc_dur_crit) / 100.0;
    } else {
        stun_dur *= 1.0 + inc_dur / 100.0;
        min *= 1.0 + inc_dur / 100.0;
        max = min;
    }
    if double_chance != 0.0 {
        stun_dur *= 1.0 + double_chance / 100.0;
        if double_chance >= 100.0 {
            min *= 2.0;
        }
        max *= 2.0;
    }
    EnemyStun {
        threshold_mod: stun_thresh_mod,
        duration: stun_dur,
        parts: StunDuration {
            base: base_stun,
            inc: (inc_dur, inc_dur_crit),
            more: more_dur,
            double_chance,
            recovery: inc_recov,
            crit_chance: crit,
            duration: stun_dur,
            range: (min, max),
            enemy_action_speed: action_speed_mod(
                &env.enemy_db,
                env.misc.temporal_chains_effect_cap,
            ),
        },
    }
}
