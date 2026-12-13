//! The hit passes of a skill, with one pass for each weapon of a dual wielded attack.

use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

use super::super::ailments::{self, Hand, HandAilments};
use super::super::crit::Crit;
use super::super::dot;
use super::super::skill::MainSkill;
use super::super::{seed_offence_pools, timing};
use super::ailment_effects::EnemyAilments;
use super::breakdown::SkillStage;
use super::hit_pass::{HitPass, MAIN_HAND_ACCURACY, hit_pass, record_pass_dps, record_total_dps};
use super::misc::{self, PassExtras};
use super::weapons::{self, pass_speed::BranchStats};
use crate::calc::breakdown::calcs::offence::{
    crit as crit_breakdown, damage as damage_breakdown, hands as breakdown, hit as hit_breakdown,
};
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
    pub(in crate::calc::offence) branch_stats: BranchStats,
}

/// Results of the hit passes of a skill.
pub(in crate::calc::offence) struct Passes<'a, 'e> {
    pub(in crate::calc::offence) timing: timing::Timing,
    /// Whether the skill hits with both weapons at once.
    pub(in crate::calc::offence) double_hits: bool,
    /// Outputs of the main hand and the off hand pass of a dual wielded attack.
    pub(in crate::calc::offence) hands: Option<(Poe1CalcOutput, OffHand<'a, 'e>)>,
    /// Stats that the first pass has apart from its output.
    pub(in crate::calc::offence) branch_stats: BranchStats,
}

/// Runs the hit passes of a skill. `off_hand` has the base modifiers of the off hand pass.
pub(in crate::calc::offence) fn run<'a, 'e>(
    env: &'a Env<'e>,
    (skill, db, cfg): (&MainSkill<'e>, &mut ModDB<'_>, &EvalConfig),
    off_hand: Option<(&'a MainSkill<'e>, &'a ModDB<'a>)>,
    hand_tables: bool,
    out: &mut Poe1CalcOutput,
    capture: &mut impl FnMut(SkillStage<'_>, &MainSkill<'_>, &ModDB<'_>, &EvalConfig),
) -> Passes<'a, 'e> {
    let pass = off_hand.map_or(HitPass::Only, |(off, off_db)| HitPass::First(off, off_db));
    let prefix = skill
        .is_attack()
        .then(|| breakdown::prefix(skill.is_off_hand()));
    let first = breakdown::weapon_pass(out, prefix, |out| {
        hit_pass(env, (skill, pass, hand_tables), db, cfg, out, capture)
    });
    let double_hits = modlib::skill_data_flag(db, cfg, "doubleHitsWhenDualWielding");
    let hands = off_hand.map(|off_hand| {
        let mut main = out.clone();
        let empty = out.child();
        main.breakdowns = empty.breakdowns;
        main.skill_breakdowns = empty.skill_breakdowns;
        let mut off =
            off_hand_hit_pass(env, off_hand, db, out, first.exerted, hand_tables, capture);
        breakdown::add_weapon(out, &mut off.out, true);
        record_hand("MainHand", &main, out);
        record_hand("OffHand", &off.out, out);
        let off_hand_speed = db.flag(&["UseOffhandAttackSpeed"], cfg);
        combine_hands(out, &off.out, double_hits, off_hand_speed);
        record_total_dps(db, cfg, out);
        record_pass_dps(db, cfg, out, &mut main);
        record_pass_dps(db, cfg, out, &mut off.out);
        timing::warcry::reset_effects(out);
        if out.breakdowns.is_some() {
            combined_breakdowns(out, (&main, &off.out), (double_hits, off_hand_speed));
        }
        (main, off)
    });
    if let (Some(prefix), None) = (prefix, &hands)
        && let Some(b) = out.breakdown()
    {
        hit_breakdown::combine_speed(b, prefix, &no_hands());
        crit_breakdown::combine(b, prefix, None, (0.0, 0.0));
    }
    total_dps_breakdown(skill, db, cfg, out);
    Passes {
        timing: first.timing,
        double_hits,
        hands,
        branch_stats: first.branch_stats,
    }
}

/// The combined breakdowns of an attack with one weapon.
fn no_hands() -> hit_breakdown::BothWeapons {
    hit_breakdown::BothWeapons {
        hands: None,
        off_hand_speed: false,
        speed: 0.0,
        hit_chance: 0.0,
    }
}

/// Breakdowns of an attack with both weapons after their passes (`CalcOffence.lua:2554-2598`,
/// `:4042-4091`).
fn combined_breakdowns(
    out: &mut Poe1CalcOutput,
    (main, off): (&Poe1CalcOutput, &Poe1CalcOutput),
    (double_hits, off_hand_speed): (bool, bool),
) {
    let stat = |hand: &Poe1CalcOutput, name: &str| hand.stat(name);
    let both = hit_breakdown::BothWeapons {
        hands: Some([main, off].map(|hand| (stat(hand, "Speed"), stat(hand, "HitChance")))),
        off_hand_speed,
        speed: out.stat("Speed"),
        hit_chance: out.stat("HitChance"),
    };
    let crit = [main, off].map(|hand| {
        (
            stat(hand, "PreEffectiveCritChance"),
            stat(hand, "CritChance"),
        )
    });
    let averages = (out.stat("PreEffectiveCritChance"), out.stat("CritChance"));
    let damage = (stat(main, "AverageDamage"), stat(off, "AverageDamage"));
    let average = out.stat("AverageDamage");
    if let Some(b) = out.breakdown() {
        hit_breakdown::combine_speed(b, "", &both);
        crit_breakdown::combine(b, "", Some(crit), averages);
        damage_breakdown::both_average_damage(b, damage, double_hits, average);
    }
}

/// `breakdown.TotalDPS` (`CalcOffence.lua:4100-4114`).
fn total_dps_breakdown(
    skill: &MainSkill<'_>,
    db: &ModDB<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    if out.breakdowns.is_none() {
        return;
    }
    let dps = hit_breakdown::TotalDps {
        attack: skill.is_attack(),
        triggered: modlib::skill_data_flag(db, cfg, "triggered"),
        average_damage: out.stat("AverageDamage"),
        hit_speed: out.stats.get("HitSpeed").copied(),
        speed: out.stat("Speed"),
        dps_multiplier: timing::dps_multiplier(db, cfg),
        quantity: db.sum(ModType::Base, &["QuantityMultiplier"], cfg).max(1.0),
        total: out.stat("TotalDPS"),
    };
    if let Some(b) = out.breakdown() {
        hit_breakdown::total_dps(b, &dps);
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
    hand_tables: bool,
    capture: &mut impl FnMut(SkillStage<'_>, &MainSkill<'_>, &ModDB<'_>, &EvalConfig),
) -> OffHand<'a, 'e> {
    let mut off = out.child();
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
    let pass = (off_skill, HitPass::Second, hand_tables);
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

/// `breakdown.Speed` and `breakdown.Time` of a skill that the player uses.
pub(super) fn speed_breakdown(
    skill: &MainSkill<'_>,
    (db, cfg): (&ModDB<'_>, &EvalConfig),
    (action_speed, totem_action, cast_rate): (f64, Option<f64>, f64),
    timing: &timing::Timing,
    (speed, time): (f64, f64),
    out: &mut Poe1CalcOutput,
) {
    let Some(b) = out.breakdown() else {
        return;
    };
    let self_cast = !skill.is_ground_skill() && !skill.has_type("Triggered");
    let action = if self_cast {
        action_speed
    } else {
        totem_action.unwrap_or(1.0)
    };
    let steps = hit_breakdown::SpeedSteps {
        base_time: skill.base_time(db, cfg),
        inc: db.sum(ModType::Inc, &["Speed"], cfg),
        more: db.more(&["Speed"], cfg),
        action,
        cast_rate,
        cooldown: timing.cooldown.filter(|cooldown| *cooldown > 0.0),
        repeats: timing.repeats,
        speed,
        time,
        attack_time_mod: modlib::modifier(db, cfg, &["SkillAttackTime"]),
    };
    hit_breakdown::speed(b, &steps);
}

/// `breakdown.AverageDamage` of one pass.
pub(super) fn average_damage_breakdown(
    skill: &MainSkill<'_>,
    average_hit: f64,
    out: &mut Poe1CalcOutput,
) {
    let (hit_chance, average) = (out.stat("HitChance"), out.stat("AverageDamage"));
    let Some(b) = out.breakdown() else {
        return;
    };
    let label = match (skill.is_attack(), skill.is_off_hand()) {
        (false, _) => "Skill",
        (true, false) => "Main Hand",
        (true, true) => "Off Hand",
    };
    damage_breakdown::average_damage(b, label, (average_hit, hit_chance, average));
}

/// Breakdowns of the critical strikes of one pass.
pub(super) fn crit_breakdowns(crit: &Crit, out: &mut Poe1CalcOutput) {
    let Some(b) = out.breakdown() else {
        return;
    };
    crit_breakdown::chance(b, &crit.steps);
    if let Some((added, enemy_inc, extra)) = crit.enemy_extra {
        crit_breakdown::multiplier(b, added, enemy_inc, extra);
    }
    if let (Some(rolls), Some(bifurcates)) = (crit.bifurcate_rolls, crit.bifurcates) {
        crit_breakdown::bifurcates(b, rolls, crit.chance, bifurcates);
    }
    let chance = crit.chance / 100.0;
    let effect = 1.0 - chance + chance * crit.multiplier;
    crit_breakdown::effect(b, crit.chance, crit.multiplier, effect);
}

/// Runs the ailment passes of a skill, with one pass for each weapon of a dual wielded attack.
pub(in crate::calc::offence) fn run_ailments(
    env: &Env<'_>,
    main: &mut Hand<'_, '_>,
    passes: Passes<'_, '_>,
    hand_tables: bool,
    out: &mut Poe1CalcOutput,
    mut breakdown: Option<&mut StatBreakdown>,
) -> HandAilments {
    let table = ailments::conversion(main);
    let enemy = EnemyAilments::read(out);
    let hits = (timing::hit_rate(out), &table, out.stat("CritChance"), enemy);
    let main_branch = passes.branch_stats;
    let Some((mut main_out, mut off)) = passes.hands else {
        let prefix = main
            .skill
            .is_attack()
            .then(|| breakdown::prefix(main.skill.is_off_hand()));
        return breakdown::weapon_pass(out, prefix, |out| {
            ailments::run_hand(env, main, hits, out, breakdown)
        });
    };
    let extras = PassExtras {
        ruthless_and_knockback: hand_tables || out.breakdowns.is_some(),
        chilling_area: true,
    };
    misc::calculate(env, main.skill, main.db, &main.cfg, extras, &mut main_out);
    let main_ailments =
        ailments::run_hand(env, main, hits, &mut main_out, breakdown.as_deref_mut());
    let mut off_hand = Hand {
        skill: off.skill,
        db: &off.db,
        cfg: off.cfg,
    };
    // Both hands share the conditions that an ailment sets.
    for condition in ["SingleBleed", "NonPoisonedOnly"] {
        if let Some(active) = main.cfg.conditions.get(condition) {
            off_hand
                .cfg
                .conditions
                .insert(condition.to_owned(), *active);
        }
    }
    misc::calculate(env, off.skill, &off.db, &off_hand.cfg, extras, &mut off.out);
    let breakdown = breakdown.filter(|b| b.components.is_empty());
    let off_ailments = ailments::run_hand(env, &mut off_hand, hits, &mut off.out, breakdown);
    breakdown::add_weapon(out, &mut main_out, false);
    breakdown::add_weapon(out, &mut off.out, true);
    if hand_tables {
        weapons::record("MainHand", &main_out, &main_branch, out);
        weapons::record("OffHand", &off.out, &off.branch_stats, out);
    }
    let show_average = dot::show_average(main.skill, main.db, &main.cfg, out);
    let ignites_stack = main.db.flag(&["IgniteCanStack"], &main.cfg);
    dot::combine_hands(
        (&main_out, main_ailments),
        (&off.out, off_ailments),
        passes.double_hits,
        (show_average, ignites_stack),
        out,
    )
}
