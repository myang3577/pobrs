//! Damaging ailments (`Bleed`, `Poison`, `Ignite`), `Impale`, `TotalDot`, and `CombinedDPS`
//! (`Modules/CalcOffence.lua`).

use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, KeywordFlags, ModFlags, ModStore, ModType};

use super::conversion::ConversionTable;
use super::damage::{DamageCalc, base_range};
use super::dot::{
    calc_bleed, calc_ignite, calc_poison, calc_skill_dot, finalize_combined_dps, impale_hand,
    impale_hit, show_average,
};
use super::hit::ailment_effects::{self, EnemyAilments};
use super::hit::hit_pass::quantity_multiplier;
use super::hit::misc::read_chances;
use super::hit::ruthless::RuthlessBlows;
use super::skill::MainSkill;
use super::timing;
use crate::calc::breakdown::calcs::offense::ailments::bleed::AilmentEffects;
use crate::calc::breakdown::calcs::offense::ailments::{self as ailment_breakdown, AilmentPass};
use crate::calc::breakdown::calcs::offense::impale::{
    self as impale_breakdown, ImpaleDps, ImpaleHand, ImpaleHands,
};
use crate::calc::breakdown::offense::AilmentOutput;
use crate::calc::modlib::{skill_data_flag, skill_data_num};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use crate::mod_parser::weapons::WEAPON_1H;

/// Ailment damage per second of one hand, or of both.
#[derive(Clone, Copy, Default)]
pub(super) struct HandAilments {
    pub(super) bleed_dps: f64,
    pub(super) ignite_dps: f64,
    pub(super) total_poison_dps: f64,
    /// Damage that a hit adds to the impales on the enemy.
    pub(super) impale_hit: f64,
    /// The impales of each weapon of a skill that hits with both at once.
    pub(super) impale_hands: Option<[ImpaleHand; 2]>,
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct AilmentSummary {
    pub(super) bleed_dps: f64,
    pub(super) ignite_dps: f64,
    pub(super) total_poison_dps: f64,
    pub(super) impale_dps: f64,
    pub(super) total_dot: f64,
    pub(super) decay_dps: f64,
    /// Whether the `DoT` of several gems stacks (`skillFlags.DotCanStack`).
    pub(super) dot_can_stack: bool,
    /// `CullMultiplier` of the skill.
    pub(super) cull_multiplier: f64,
}

pub(super) struct HitState<'a> {
    /// Hits per second of the skill.
    pub(super) hits: f64,
    /// Hits per second, with the DPS multiplier.
    pub(super) speed: f64,
    pub(super) dps_multiplier: f64,
    /// Average damage multiplier of ruthless blows, warcries, and Fist of War.
    pub(super) ailment_effect: f64,
    pub(super) hit_chance: f64,
    pub(super) crit_chance: f64,
    /// Number of copies of the skill that hit at the same time.
    pub(super) quantity: f64,
    /// The skill triggers when the player dies.
    pub(super) on_death: bool,
    /// Cooldown that limits the ignites.
    pub(super) ignite_cooldown: Option<f64>,
    /// The skill shows the damage of one use instead of its DPS.
    pub(super) show_average: bool,
    /// The pass, for its breakdowns.
    pub(super) pass: AilmentPass,
    /// Critical strike chance of the skill (upstream's `globalOutput.CritChance`).
    pub(super) skill_crit_chance: f64,
    /// The factors of `ailment_effect`.
    pub(super) effects: AilmentEffects,
    table: &'a ConversionTable,
    base: [(f64, f64); 5],
}

impl HitState<'_> {
    /// Number of hits of which an ailment with the duration is active. A skill without a cast
    /// time, attack time, or cooldown is used once.
    pub(super) fn active(&self, duration: f64) -> f64 {
        if self.speed > 0.0 {
            duration * self.speed
        } else {
            self.dps_multiplier
        }
    }
}

pub(in crate::calc) fn dot_cfg_for(
    cfg: &EvalConfig,
    kw: KeywordFlags,
    is_crit: bool,
) -> EvalConfig {
    let melee_hit = if cfg.flags.contains(ModFlags::MELEE) {
        ModFlags::MELEE_HIT
    } else {
        ModFlags::NONE
    };
    let mut dot_cfg = cfg.clone();
    let weapon = ModFlags::POE1_WEAPON_MASK | WEAPON_1H;
    dot_cfg.flags = ModFlags::DOT | ModFlags::AILMENT | (cfg.flags & weapon) | melee_hit;
    let base_kw = KeywordFlags::from_bits(cfg.keyword_flags.bits() & !KeywordFlags::HIT.bits());
    dot_cfg.keyword_flags = base_kw | kw | KeywordFlags::AILMENT;
    dot_cfg
        .conditions
        .insert("CriticalStrike".to_owned(), is_crit);
    dot_cfg
}

pub(super) fn source_range(
    db: &dyn ModStore,
    dot_cfg: &EvalConfig,
    state: &HitState<'_>,
    kind_idx: usize,
    extra_flags: u8,
) -> (f64, f64) {
    let calc = DamageCalc {
        db,
        cfg: dot_cfg,
        table: state.table,
        base: state.base,
    };
    let (min, max) = calc.damage(kind_idx, extra_flags, false);
    let kept = state.table.kept[kind_idx];
    (min * kept, max * kept)
}

/// [`source_range`] with the lines and the rows of `breakdown.damageTypes` of the source damage
/// (`calcAilmentSourceDamage`).
pub(super) fn traced_source_range(
    db: &dyn ModStore,
    dot_cfg: &EvalConfig,
    state: &HitState<'_>,
    kind_idx: usize,
    extra_flags: u8,
) -> ((f64, f64), Vec<String>, Vec<Vec<String>>) {
    let calc = DamageCalc {
        db,
        cfg: dot_cfg,
        table: state.table,
        base: state.base,
    };
    let mut rows = Vec::new();
    let (min, max) = calc.traced(kind_idx, extra_flags, None, Some(&mut rows));
    let kept = state.table.kept[kind_idx];
    let lines = ailment_breakdown::converted_source((min, max), kept);
    ((min * kept, max * kept), lines, rows)
}

pub(super) fn weight_ailment(
    crit_chance_pct: f64,
    on_hit: f64,
    on_crit: f64,
    hit_val: f64,
    crit_val: f64,
) -> (f64, f64) {
    let cfh = on_hit * (1.0 - crit_chance_pct / 100.0);
    let cfc = on_crit * crit_chance_pct / 100.0;
    let sum = cfh + cfc;
    if sum <= 0.0 {
        return (0.0, 0.0);
    }
    (sum, (hit_val * cfh + crit_val * cfc) / sum)
}

/// Weights the non-crit and crit `DoT` multipliers of bleeding or ignite with the chances of the
/// ailment on hit and on crit. `crit_chance` is the one of the skill, and `ailment_crit` the one
/// of the ailment (`CalcOffence.lua:4653-4659,5346-5352`).
pub(super) fn weighted_dot_multi(
    (hit_multi, crit_multi): (f64, f64),
    on_hit: f64,
    on_crit: f64,
    crit_chance: f64,
    ailment_crit: f64,
) -> f64 {
    if (crit_multi - hit_multi).abs() <= f64::EPSILON {
        return hit_multi;
    }
    let from_hit = on_hit / 100.0 * (1.0 - crit_chance);
    let from_crit = on_crit / 100.0 * ailment_crit;
    let total = from_hit + from_crit;
    if total <= 0.0 {
        return hit_multi;
    }
    (hit_multi * from_hit + crit_multi * from_crit) / total
}

/// The base duration of an ailment, or the duration of a skill that sets it.
pub(super) fn skill_duration(db: &dyn ModStore, cfg: &EvalConfig, ailment: &str, base: f64) -> f64 {
    let flag = format!("{ailment}DurationIsSkillDuration");
    skill_data_num(db, cfg, "duration")
        .filter(|_| skill_data_flag(db, cfg, &flag))
        .unwrap_or(base)
}

/// The base duration of an ailment, unless a modifier overrides it.
pub(super) fn duration_base(db: &dyn ModStore, name: &str, base: f64, cfg: &EvalConfig) -> f64 {
    db.override_val(&[name], cfg)
        .and_then(|v| v.as_number())
        .unwrap_or(base)
}

/// The stack potential of an ailment, and the roll of its damage in percent. The option
/// `<ailment>StackPotentialOverride` replaces the potential only.
pub(super) fn stack_potential(
    db: &dyn ModStore,
    ailment: &str,
    stacks: f64,
    max_stacks: f64,
) -> (f64, f64) {
    let name = format!("{ailment}StackPotentialOverride");
    let potential = db
        .override_val(&[&name], &EvalConfig::default())
        .and_then(|v| v.as_number())
        .unwrap_or(stacks)
        / max_stacks;
    let roll = if potential > 1.0 {
        (stacks - (max_stacks - 1.0) / 2.0) / (stacks + 1.0) * 100.0
    } else {
        50.0
    };
    (potential, roll)
}

/// Cooldown that limits the ignites of a skill. Upstream does not see the one of a triggered
/// attack.
fn ignite_cooldown(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &Poe1CalcOutput,
) -> Option<f64> {
    if skill.is_attack() && timing::triggers::triggered_speed(db, cfg).is_some() {
        return None;
    }
    out.stats.get("Cooldown").copied()
}

/// The pass of one weapon, or of a skill without a weapon.
pub(super) struct Hand<'a, 'e> {
    pub(super) skill: &'a MainSkill<'e>,
    pub(super) db: &'a dyn ModStore,
    pub(super) cfg: EvalConfig,
}

/// Damage conversion of the source damage of ailments. Upstream takes the one of the skill for
/// both hands, and not the one of the hand (`CalcOffence.lua:77`).
pub(super) fn conversion(main: &Hand<'_, '_>) -> ConversionTable {
    let mut cfg = main.cfg.clone();
    for hand in ["MainHandAttack", "OffHandAttack"] {
        cfg.conditions.remove(hand);
    }
    ConversionTable::build(main.db, &cfg)
}

/// What the ailment passes of the hands share: the number of hits per second of the skill, the
/// damage conversion, the critical strike chance of the skill, and the ailments on the enemy.
pub(super) type SkillPass<'t> = (f64, &'t ConversionTable, f64, EnemyAilments);

/// Runs the ailment pass of one hand.
pub(super) fn run_hand(
    env: &Env<'_>,
    hand: &mut Hand<'_, '_>,
    (hits, table, skill_crit_chance, enemy): SkillPass<'_>,
    out: &mut Poe1CalcOutput,
    breakdown: Option<&mut StatBreakdown>,
) -> HandAilments {
    let Hand { skill, db, cfg } = hand;
    let (skill, db) = (*skill, *db);
    let crit_chance = out.stat("CritChance");
    let dps_multiplier = timing::dps_multiplier(db, cfg);
    let mut base = [(0.0, 0.0); 5];
    for (idx, slot) in base.iter_mut().enumerate() {
        *slot = base_range(env, skill, db, cfg, idx);
    }
    let effects = AilmentEffects {
        ruthless: RuthlessBlows::new(env, db, cfg).ailment_effect(),
        fist_of_war: timing::warcry::fist_of_war_effect(db, out),
        warcry: timing::warcry::ailment_warcry_effect(out),
    };
    let pass = AilmentPass {
        label: skill.is_attack().then_some(if skill.is_off_hand() {
            "Off Hand"
        } else {
            "Main Hand"
        }),
        crit_chance,
        crits_only: env.config.text("ailmentMode") == Some("CRIT"),
    };
    let state = HitState {
        hits,
        speed: hits * dps_multiplier,
        dps_multiplier,
        ailment_effect: effects.ruthless * timing::warcry::ailment_multiplier(db, out),
        hit_chance: out.stat("HitChance"),
        crit_chance,
        quantity: quantity_multiplier(db, cfg, out),
        on_death: skill_data_flag(db, cfg, "triggeredOnDeath"),
        ignite_cooldown: ignite_cooldown(skill, db, cfg, out),
        show_average: show_average(skill, db, cfg, out),
        pass,
        skill_crit_chance,
        effects,
        table,
        base,
    };
    let chances = read_chances(env, skill, db, cfg, out);
    let totems = if skill.has_flag("totem") {
        Some(totem_limit(env, db, cfg))
    } else {
        None
    };
    let mut output = AilmentOutput { out, breakdown };
    let bleed_dps = calc_bleed(
        env,
        (db, cfg),
        chances,
        &state,
        totems,
        output.for_stat("BleedDPS"),
    );
    let total_poison_dps = calc_poison(
        env,
        (db, cfg),
        chances,
        &state,
        output.for_stat("PoisonDPS"),
    );
    let ignite_dps = calc_ignite(env, db, cfg, chances, &state, output.for_stat("IgniteDPS"));
    let out = output.out;
    if out.breakdown().is_some() {
        ailment_effects::record(env, (skill, db, cfg), (&state, enemy), out);
        super::hit::stun::record_stun(env, db, cfg, out);
    }
    let impale_hit = impale_hit(env, db, cfg, (chances.impale_hit, chances.impale_crit), out);
    HandAilments {
        bleed_dps,
        ignite_dps,
        total_poison_dps,
        impale_hit,
        impale_hands: None,
    }
}

/// Totems that use the skill (`CalcOffence.lua:4502`).
fn totem_limit(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    env.db
        .override_val(&["TotemsSummoned"], &EvalConfig::default())
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| {
            db.sum(
                ModType::Base,
                &["ActiveTotemLimit", "ActiveBallistaLimit"],
                cfg,
            )
        })
}

/// `breakdown.ImpaleDPS`.
fn impale_dps_breakdown(
    (skill, db, cfg): (&MainSkill<'_>, &dyn ModStore, &EvalConfig),
    ailments: &HandAilments,
    (show_avg, impale_dps): (bool, f64),
    out: &mut Poe1CalcOutput,
) {
    let rate = (!show_avg).then(|| match out.stats.get("HitSpeed") {
        Some(speed) => (*speed, "hit rate"),
        None if skill.is_attack() => (out.stat("Speed"), "attack rate"),
        None => (out.stat("Speed"), "cast rate"),
    });
    let steps = ImpaleDps {
        hands: match ailments.impale_hands {
            Some(hands) => ImpaleHands::Both(hands),
            None => ImpaleHands::One(impale_hand(out)),
        },
        rate,
        dps_multiplier: timing::dps_multiplier(db, cfg),
        quantity: quantity_multiplier(db, cfg, out),
        no_duration: out.stat("ImpaleDuration") <= 0.0,
        total: impale_dps,
    };
    if let Some(b) = out.breakdown() {
        impale_breakdown::dps(b, &steps);
    }
}

/// Sets Impale, `TotalDot`, `TotalDotDPS`, and `CombinedDPS` after the ailment passes.
pub(super) fn finish(
    env: &Env<'_>,
    hand: &Hand<'_, '_>,
    ailments: HandAilments,
    out: &mut Poe1CalcOutput,
) -> AilmentSummary {
    let Hand { skill, db, cfg } = hand;
    let (skill, db) = (*skill, *db);
    let dps_multiplier = timing::dps_multiplier(db, cfg);
    let speed = timing::hit_rate(out) * dps_multiplier;
    let show_avg = show_average(skill, db, cfg, out);
    let uses = quantity_multiplier(db, cfg, out) * if show_avg { dps_multiplier } else { speed };
    let impale_dps = ailments.impale_hit * uses;
    // The impale calculation sets the modifier (`skillFlags.impale`, `CalcOffence.lua:6210`).
    let impales = out.stats.contains_key("ImpaleModifier");
    if impales {
        out.set("ImpaleDPS", impale_dps);
        if out.breakdown().is_some() {
            impale_dps_breakdown((skill, db, cfg), &ailments, (show_avg, impale_dps), out);
        }
    }
    let total_dot = calc_skill_dot(env, skill, db, cfg, out);
    if show_avg {
        super::leech::set_gain_per_hit(out);
    }
    let cull = finalize_combined_dps(
        env.constants.misc.dot_dps_cap,
        db,
        cfg,
        out.stat("TotalDPS"),
        ailments.bleed_dps,
        ailments.total_poison_dps,
        ailments.ignite_dps,
        impales.then_some(impale_dps),
        total_dot,
        speed,
        show_avg,
        out,
    );
    super::skill_funcs::record_explosion_combined(env, skill, (db, cfg), out);
    AilmentSummary {
        bleed_dps: ailments.bleed_dps,
        ignite_dps: ailments.ignite_dps,
        total_poison_dps: ailments.total_poison_dps,
        impale_dps,
        total_dot,
        decay_dps: out.stat("DecayDPS"),
        dot_can_stack: db.flag(&["DotCanStack"], &EvalConfig::default()),
        cull_multiplier: cull,
    }
}
