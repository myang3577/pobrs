//! The hit passes of a skill, with one pass for each weapon of a dual wielded attack.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore};

use super::super::skill::MainSkill;
use super::super::{seed_offence_pools, timing};
use super::breakdown::SkillStage;
use super::hit_pass::{HitPass, MAIN_HAND_ACCURACY, hit_pass, record_total_dps};
use crate::calc::modlib;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// The off hand pass of a dual wielded attack.
pub(in crate::calc::offence) struct OffHand<'a, 'e> {
    pub(in crate::calc::offence) skill: &'a MainSkill<'e>,
    pub(in crate::calc::offence) out: Poe1CalcOutput,
    pub(in crate::calc::offence) db: ModDB<'a>,
    pub(in crate::calc::offence) cfg: EvalConfig,
    /// Stats that the pass has apart from its output, which upstream sets only in some branches.
    pub(in crate::calc::offence) branch_stats: Poe1CalcOutput,
}

/// Results of the hit passes of a skill.
pub(in crate::calc::offence) struct Passes<'a, 'e> {
    pub(in crate::calc::offence) timing: timing::Timing,
    /// Whether the skill hits with both weapons at once.
    pub(in crate::calc::offence) double_hits: bool,
    /// Outputs of the main hand and the off hand pass of a dual wielded attack.
    pub(in crate::calc::offence) hands: Option<(Poe1CalcOutput, OffHand<'a, 'e>)>,
    /// Stats that the first pass has apart from its output.
    pub(in crate::calc::offence) branch_stats: Poe1CalcOutput,
}

/// Runs the hit passes of a skill. `off_hand` has the base modifiers of the off hand pass.
pub(in crate::calc::offence) fn run<'a, 'e>(
    env: &'a Env<'e>,
    (skill, db, cfg): (&MainSkill<'e>, &mut ModDB<'_>, &EvalConfig),
    off_hand: Option<(&'a MainSkill<'e>, &'a ModDB<'a>)>,
    out: &mut Poe1CalcOutput,
    capture: &mut impl FnMut(SkillStage<'_>, &MainSkill<'_>, &ModDB<'_>, &EvalConfig),
) -> Passes<'a, 'e> {
    let pass = off_hand.map_or(HitPass::Only, |(off, off_db)| HitPass::First(off, off_db));
    let first = hit_pass(env, (skill, pass), db, cfg, out, capture);
    let double_hits = modlib::skill_data_flag(db, cfg, "doubleHitsWhenDualWielding");
    let hands = off_hand.map(|off_hand| {
        let main = out.clone();
        let off = off_hand_hit_pass(env, off_hand, db, out, first.exerted, capture);
        record_hand("MainHand", &main, out);
        record_hand("OffHand", &off.out, out);
        let off_hand_speed = db.flag(&["UseOffhandAttackSpeed"], cfg);
        combine_hands(out, &off.out, double_hits, off_hand_speed);
        record_total_dps(db, cfg, out);
        timing::warcry::reset_effects(out);
        (main, off)
    });
    Passes {
        timing: first.timing,
        double_hits,
        hands,
        branch_stats: first.branch_stats,
    }
}

/// Effects of warcries and Fist of War on the hits of both hands. Upstream applies the damage of
/// Rallying Cry to the main hand only (`CalcOffence.lua:2649`).
const SHARED_EFFECTS: &[&str] = &[
    "AvgFistOfWarDamageEffect",
    "MaxFistOfWarDamageEffect",
    "IntimidatingUpTimeRatio",
];

/// Runs the off-hand hit pass of a dual-wielded attack on its own output.
fn off_hand_hit_pass<'a, 'e>(
    env: &'a Env<'e>,
    (off_skill, off_base): (&'a MainSkill<'e>, &'a ModDB<'a>),
    main_db: &ModDB<'_>,
    out: &Poe1CalcOutput,
    shared_mods: Vec<Mod>,
    capture: &mut impl FnMut(SkillStage<'_>, &MainSkill<'_>, &ModDB<'_>, &EvalConfig),
) -> OffHand<'a, 'e> {
    let mut off = Poe1CalcOutput::default();
    // Both hands share the player output upstream (`ModStore:GetStat`), so the off hand needs
    // the pools that the cost checks read.
    seed_offence_pools(&mut off, out);
    for key in SHARED_EFFECTS {
        if let Some(effect) = out.stats.get(*key) {
            off.set(key, *effect);
        }
    }
    let mut off_db = ModDB::with_parent(off_base);
    for m in shared_mods {
        off_db.add_mod(m);
    }
    off_db
        .state
        .actors
        .insert("enemy".to_owned(), &env.enemy_db);
    if main_db
        .state
        .conditions
        .get("CritInPast8Sec")
        .copied()
        .unwrap_or(false)
    {
        off_db.state.set_condition("CritInPast8Sec", true);
    }
    for name in MAIN_HAND_ACCURACY {
        if let Some(accuracy) = main_db.state.stats.get(name) {
            off_db.state.set_stat(name, *accuracy);
        }
    }
    let mut off_cfg = off_skill.config();
    off_cfg.distance = off_skill.skill_distance(env);
    let pass = (off_skill, HitPass::Second);
    let result = hit_pass(env, pass, &mut off_db, &off_cfg, &mut off, capture);
    OffHand {
        skill: off_skill,
        out: off,
        db: off_db,
        cfg: off_cfg,
        branch_stats: result.branch_stats,
    }
}

/// Keeps the hit and critical strike chance of one hand, for the skills that it triggers.
fn record_hand(hand: &str, hand_out: &Poe1CalcOutput, out: &mut Poe1CalcOutput) {
    for stat in ["HitChance", "CritChance"] {
        out.set(&format!("{hand}.{stat}"), hand_out.stat(stat));
    }
}

/// Combines the off hand pass into the main hand stats (`combineStat` in `CalcOffence`): hit and
/// critical stats average, speed is the harmonic mean, and damage alternates between the hands
/// unless the skill hits with both at once.
fn combine_hands(
    out: &mut Poe1CalcOutput,
    off: &Poe1CalcOutput,
    double_hits: bool,
    off_hand_speed: bool,
) {
    for stat in [
        "AccuracyHitChance",
        "HitChance",
        "PreEffectiveCritChance",
        "CritChance",
        "CritMultiplier",
    ] {
        out.set(stat, f64::midpoint(out.stat(stat), off.stat(stat)));
    }
    let (main_speed, off_speed) = (out.stat("Speed"), off.stat("Speed"));
    let speed = if off_hand_speed {
        off_speed
    } else if main_speed == 0.0 || off_speed == 0.0 {
        0.0
    } else {
        2.0 / (1.0 / main_speed + 1.0 / off_speed)
    };
    out.set("Speed", speed);
    out.set("Time", if speed == 0.0 { 0.0 } else { 1.0 / speed });
    let total = out.stat("AverageDamage") + off.stat("AverageDamage");
    let average = if double_hits { total } else { total / 2.0 };
    out.set("AverageDamage", average);
    let impale_total = out.stat("impaleStoredHitAvg") + off.stat("impaleStoredHitAvg");
    out.set(
        "impaleStoredHitAvg",
        if double_hits {
            impale_total
        } else {
            impale_total / 2.0
        },
    );
}
