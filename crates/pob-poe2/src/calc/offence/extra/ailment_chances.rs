//! Ailment chances, ailment source damage, knockback, and stun outputs of spell hits.

use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use super::ExtraOffenceInput;
use crate::calc::damage::TYPES;
use crate::calc::offence::HandResult;
use crate::calc::offence::ailments::{
    AilmentEnv, buildup_more_and_hit_override, can_do_ailment, flat_ailment_chances, mod_mult,
    threshold_ailment_chances, threshold_source_mult,
};
use crate::calc::output::CalcOutput;

/// Threshold ailments with the damage types they scale from and the default chance multiplier.
const THRESHOLD_AILMENTS: [(&str, [bool; 5], &str, f64); 2] = [
    (
        "Ignite",
        [false, false, false, true, false],
        "IgniteChanceMultiplier",
        20.0,
    ),
    (
        "Shock",
        [false, true, false, false, false],
        "ShockChanceMultiplier",
        25.0,
    ),
];

/// Writes the chance on hit and on crit of an ailment. Crit-only mode zeroes the hit chance.
fn set_chances(out: &mut CalcOutput, ailment: &str, chances: (f64, f64), crit_only: bool) {
    let (on_hit, on_crit) = chances;
    out.set(
        &format!("{ailment}ChanceOnHit"),
        if crit_only { 0.0 } else { on_hit },
    );
    out.set(&format!("{ailment}ChanceOnCrit"), on_crit);
}

pub(super) fn record_spell_ailments_and_stun(inp: &ExtraOffenceInput<'_>, out: &mut CalcOutput) {
    let pass = &inp.passes[0];
    let cfg = &pass.cfg;
    let crit_only = inp.env.config.text("ailmentMode") == Some("CRIT");

    for name in [
        "ImpaleChanceOnCrit",
        "ScorchChance",
        "BrittleChance",
        "SappedChance",
        "ChaosPoisonChance",
    ] {
        out.set(name, 0.0);
    }
    record_knockback(inp, pass, out);

    let threshold_base = inp
        .constants
        .and_then(|c| c.monster_stat_at_level("monsterAilmentThresholdTable", inp.env.enemy_level))
        .unwrap_or(0.0);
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
        summoned_totems: None,
    };

    for ailment in ["Bleed", "Poison"] {
        let chances = flat_ailment_chances(inp.env, inp.db, cfg, ailment, ailment_env.is_hit);
        set_chances(out, ailment, chances, crit_only);
    }
    for (ailment, scales_from, const_key, default_mult) in THRESHOLD_AILMENTS {
        let mult = inp.env.game_const(const_key, default_mult);
        let chances = threshold_ailment_chances(&ailment_env, pass, ailment, scales_from, mult);
        set_chances(out, ailment, chances, crit_only);
        record_ailment_source_damage(inp, pass, ailment, scales_from, out);
    }
    record_chill(inp, pass, enemy_threshold, crit_only, out);
    out.set("FreezeChanceOnHit", 0.0);
    out.set("FreezeChanceOnCrit", 0.0);
    record_stun(inp, pass, out);
}

/// Writes `FreezeDurationMod`, the average of the hands for an attack.
pub(super) fn record_freeze_duration(inp: &ExtraOffenceInput<'_>, out: &mut CalcOutput) {
    let enemy_inc = inp.env.enemy_db.sum(
        ModType::Inc,
        &[
            "SelfFreezeDuration",
            "SelfElementalAilmentDuration",
            "SelfAilmentDuration",
            "HoarfrostFreezeDuration",
        ],
        &EvalConfig::default(),
    );
    let names = [
        "EnemyFreezeDuration",
        "EnemyAilmentDuration",
        "EnemyElementalAilmentDuration",
    ];
    let (mut total, mut count) = (0.0, 0.0);
    for pass in inp.passes {
        total += inp.db.sum(ModType::Inc, &names, &pass.cfg);
        count += 1.0;
    }
    if count > 0.0 {
        out.set(
            "FreezeDurationMod",
            1.0 + (total / count + enemy_inc) / 100.0,
        );
    }
}

fn record_knockback(inp: &ExtraOffenceInput<'_>, pass: &HandResult, out: &mut CalcOutput) {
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
    out.set("KnockbackChanceOnHit", kb);
    out.set("KnockbackChanceOnCrit", kb);
    out.set("KnockbackChance", kb_chance);
}

/// Minimum and maximum hit damage that can inflict `ailment`, per damage type.
fn record_ailment_source_damage(
    inp: &ExtraOffenceInput<'_>,
    pass: &HandResult,
    ailment: &str,
    scales_from: [bool; 5],
    out: &mut CalcOutput,
) {
    let (db, cfg) = (inp.db, &pass.cfg);
    let type_mult = threshold_source_mult(&pass.hits, ailment);
    for (idx, kind) in TYPES.iter().enumerate() {
        if !can_do_ailment(db, cfg, pass.hits.can_deal, ailment, idx, scales_from) {
            continue;
        }
        let (buildup, ov_hit) = buildup_more_and_hit_override(db, cfg, ailment, kind);
        let more = buildup * type_mult[idx];
        let hit_min = ov_hit.unwrap_or(pass.hits.stored_hit_min[idx]);
        let hit_max = ov_hit.unwrap_or(pass.hits.stored_hit_max[idx]);
        out.set(&format!("{ailment}{kind}Min"), hit_min * more);
        out.set(&format!("{ailment}{kind}Max"), hit_max * more);
    }
}

fn record_chill(
    inp: &ExtraOffenceInput<'_>,
    pass: &HandResult,
    enemy_threshold: f64,
    crit_only: bool,
    out: &mut CalcOutput,
) {
    let chill_thresh = enemy_threshold / inp.env.game_const("ChillEffectMultiplier", 100.0);
    out.set("chillMinimumThreshold", chill_thresh);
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
    let chill_chance = if chill_dmg > chill_thresh { 100.0 } else { 0.0 };
    set_chances(out, "Chill", (chill_chance, chill_chance), crit_only);
}

fn record_stun(inp: &ExtraOffenceInput<'_>, pass: &HandResult, out: &mut CalcOutput) {
    let (db, cfg) = (inp.db, &pass.cfg);
    let stun_red = -db.sum(ModType::Inc, &["EnemyStunThreshold"], cfg);
    let stun_thresh_mod = if stun_red > 75.0 {
        1.0 - (75.0 + (stun_red - 75.0) * 25.0 / (stun_red - 50.0)) / 100.0
    } else {
        1.0 - stun_red / 100.0
    };
    out.set("EnemyStunThresholdMod", stun_thresh_mod);

    let base_stun = inp
        .setup
        .data
        .get("baseStunDuration")
        .copied()
        .unwrap_or(0.35);
    let inc_dur = db.sum(ModType::Inc, &["EnemyStunDuration"], cfg);
    let inc_dur_crit = db.sum(ModType::Inc, &["EnemyStunDurationOnCrit"], cfg);
    let more_dur = db.more(&["EnemyStunDuration"], cfg);
    let double_chance = (db.sum(ModType::Base, &["DoubleEnemyStunDurationChance"], cfg)
        + inp
            .env
            .enemy_db
            .sum(ModType::Base, &["SelfDoubleStunDurationChance"], cfg))
    .min(100.0);
    let inc_recov = inp
        .env
        .enemy_db
        .sum(ModType::Inc, &["StunRecovery"], &EvalConfig::default());
    let denom = 1.0 + inc_recov / 100.0;
    let mut stun_dur = if denom > 0.0 {
        base_stun * more_dur / denom
    } else {
        0.0
    };
    if inc_dur_crit != 0.0 && pass.crit_chance != 0.0 {
        stun_dur *= 1.0 + (inc_dur + inc_dur_crit * pass.crit_chance / 100.0) / 100.0;
    } else {
        stun_dur *= 1.0 + inc_dur / 100.0;
    }
    if double_chance != 0.0 {
        stun_dur *= 1.0 + double_chance / 100.0;
    }
    out.set("EnemyStunDuration", stun_dur);
}
