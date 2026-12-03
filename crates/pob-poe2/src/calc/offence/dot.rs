//! Generic skill `DoT`, culling, combined DPS, and ailment output aggregation (`CalcOffence.lua`).

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModFlags, ModStore, ModType, ModValue};
use pob_data_gen::constants::GameConstantsBundle;

use super::super::damage::{Enemy, TYPES, is_elemental};
use super::super::output::CalcOutput;
use super::super::setup::Env;
use super::super::skill::{SkillSetup, totems};
use super::HandResult;
use super::ailments::{
    AilmentEnv, BLEED_SPEC, DOT_DPS_CAP, DamagingAilmentOut, IGNITE_SPEC, POISON_SPEC,
    calc_damaging_ailment, dmg_dot_keyword, enemy_dot_eff_mult, flat_ailment_chances, mod_mult,
    resolve_dmg_type, threshold_ailment_chances,
};
use super::non_damaging::{NonDamagingAilments, eval_shock_and_chill};

/// Aggregated offence output of one skill (used for both main skill output and `FullDPS`).
#[derive(Debug, Clone, Default)]
pub(super) struct SkillSummary {
    /// Hit DPS (`TotalDPS`).
    pub total_dps: f64,
    /// Bleed DPS (total if stacking, single strongest otherwise).
    pub bleed_dps: f64,
    /// Ignite DPS.
    pub ignite_dps: f64,
    /// Burning ground DPS converted from Ignite.
    pub burning_ground_dps: f64,
    /// Poison DPS (total if stacking).
    pub poison_dps: f64,
    /// Caustic ground DPS converted from Poison.
    pub caustic_ground_dps: f64,
    /// Generic skill `DoT` DPS (`TotalDot`).
    pub total_dot: f64,
    /// Whether the skill's own generic `DoT` stacks across casts/attacks.
    pub dot_can_stack: bool,
    /// Culling strike DPS multiplier (`>= 1.0`).
    pub cull_multiplier: f64,
}

/// Inputs from hit passes needed to calculate ailments, `DoTs`, and `CombinedDPS`.
pub(super) struct DotPassInputs<'a> {
    pub env: &'a Env,
    pub db: &'a dyn ModStore,
    pub cfg: &'a EvalConfig,
    pub setup: &'a SkillSetup,
    pub enemy: &'a Enemy<'a>,
    pub constants: Option<&'a GameConstantsBundle>,
    pub passes: &'a [HandResult],
    pub combines_hits: bool,
    pub show_average: bool,
    pub average_damage: f64,
    pub total_dps: f64,
    pub cull_mult: f64,
    /// Culling strike threshold in percent (`CullPercent`).
    pub cull_percent: f64,
}

fn eval_dot_type(
    idx: usize,
    kind: &str,
    dot_cfg: &EvalConfig,
    dot_taken_cfg: &EvalConfig,
    inputs: &DotPassInputs<'_>,
) -> Option<f64> {
    if inputs.db.flag(&[&format!("DealNo{kind}")], inputs.cfg) {
        return None;
    }
    let base_val = inputs
        .setup
        .data
        .get(&format!("{kind}Dot"))
        .copied()
        .unwrap_or(0.0);
    if base_val <= 0.0 {
        return None;
    }
    let mut type_cfg = dot_cfg.clone();
    type_cfg.keyword_flags |= dmg_dot_keyword(idx);
    let eff_mult = enemy_dot_eff_mult(inputs.enemy, dot_taken_cfg, idx);
    let mut dmg_keys = vec!["Damage".to_owned(), format!("{kind}Damage")];
    if is_elemental(idx) {
        dmg_keys.push("ElementalDamage".to_owned());
    }
    let dmg_strs: Vec<&str> = dmg_keys.iter().map(String::as_str).collect();
    let scale = mod_mult(inputs.db, &type_cfg, &dmg_strs);
    let mult_key = format!("{kind}DotMultiplier");
    let dot_mult = match inputs.db.override_val(&["DotMultiplier"], &type_cfg) {
        Some(ModValue::Number(n)) => n,
        _ => inputs
            .db
            .sum(ModType::Base, &["DotMultiplier", &mult_key], &type_cfg),
    };
    let aura = if inputs.setup.types.contains("Aura") {
        mod_mult(inputs.db, &type_cfg, &["AuraEffect"])
            * mod_mult(inputs.db, inputs.cfg, &["Magnitude"])
    } else {
        1.0
    };
    Some(base_val * scale * (1.0 + dot_mult / 100.0) * aura * eff_mult)
}

fn build_dot_configs(inputs: &DotPassInputs<'_>) -> (EvalConfig, EvalConfig) {
    let mut dot_cfg = inputs.cfg.clone();
    let mut strip = ModFlags::NONE;
    for (flag, key) in [
        (ModFlags::AREA, "dotIsArea"),
        (ModFlags::PROJECTILE, "dotIsProjectile"),
        (ModFlags::SPELL, "dotIsSpell"),
        (ModFlags::ATTACK, "dotIsAttack"),
        (ModFlags::HIT, "dotIsHit"),
    ] {
        if inputs.setup.data.get(key).copied().unwrap_or(0.0) == 0.0 {
            strip |= flag;
        }
    }
    dot_cfg.flags = ModFlags::from_bits(dot_cfg.flags.bits() & !strip.bits()) | ModFlags::DOT;
    dot_cfg.keyword_flags =
        KeywordFlags::from_bits(dot_cfg.keyword_flags.bits() & !KeywordFlags::HIT.bits());
    let mut dot_taken_cfg = dot_cfg.clone();
    dot_taken_cfg.flags = ModFlags::from_bits(dot_taken_cfg.flags.bits() & !ModFlags::SPELL.bits());
    (dot_cfg, dot_taken_cfg)
}

fn generic_skill_dot(
    inputs: &DotPassInputs<'_>,
    debuff_dur_mult: f64,
    out: &mut Option<&mut CalcOutput>,
) -> f64 {
    let dot_cap = inputs
        .constants
        .and_then(|c| c.misc_constants.get("DotDpsCap").copied())
        .unwrap_or(DOT_DPS_CAP);
    let (dot_cfg, dot_taken_cfg) = build_dot_configs(inputs);
    let mut total_instance = 0.0;
    for (idx, kind) in TYPES.iter().enumerate() {
        let Some(total) = eval_dot_type(idx, kind, &dot_cfg, &dot_taken_cfg, inputs) else {
            continue;
        };
        total_instance = (total_instance + total).min(dot_cap);
        if let Some(o) = out.as_deref_mut() {
            o.set(&format!("{kind}Dot"), total);
        }
    }
    let can_stack = inputs.db.flag(&["DotCanStack"], inputs.cfg);
    let speed = inputs.passes.first().map_or(0.0, |p| p.speed);
    let dps_mult = inputs.passes.first().map_or(1.0, |p| p.dps_multiplier);
    let base_dur = inputs.setup.data.get("duration").copied().unwrap_or(0.0)
        + inputs
            .db
            .sum(ModType::Base, &["Duration", "PrimaryDuration"], inputs.cfg);
    let dur_mod = mod_mult(
        inputs.db,
        inputs.cfg,
        &["Duration", "PrimaryDuration", "DamagingAilmentDuration"],
    );
    let tick_rate = inputs.env.misc("ServerTickRate", super::SERVER_TICK_RATE);
    let duration = if base_dur > 0.0 {
        let mut dur = base_dur * dur_mod;
        if inputs.setup.data.get("debuff").copied().unwrap_or(0.0) != 0.0 {
            dur *= debuff_dur_mult;
        }
        (dur * tick_rate).ceil() / tick_rate
    } else {
        0.0
    };
    let total_dot = if can_stack {
        (total_instance * speed * duration * dps_mult).min(dot_cap)
    } else {
        total_instance
    };
    if let Some(o) = out.as_deref_mut() {
        o.set("TotalDotInstance", total_instance);
        o.set("TotalDot", total_dot);
        o.set("TotalDotCalcSection", total_dot);
    }
    total_dot
}

fn emit_damaging_ailment(o: &mut CalcOutput, name: &str, d: &DamagingAilmentOut) {
    o.set(&format!("{name}Chance"), d.chance);
    o.set(&format!("{name}ChanceOnHit"), d.chance_on_hit);
    o.set(&format!("{name}ChanceOnCrit"), d.chance_on_crit);
    o.set(&format!("{name}ChancePerHit"), d.chance_per_hit);
    o.set(&format!("{name}Duration"), d.duration);
    o.set(&format!("{name}StacksMax"), d.stacks_max);
    o.set(&format!("{name}StackPotential"), d.stack_potential);
    o.set(
        &format!("{name}StackPotentialPercent"),
        d.stack_potential * 100.0,
    );
    o.set(&format!("{name}RollAverage"), d.roll_average);
    o.set(&format!("{name}MagnitudeEffect"), d.magnitude_effect);
    o.set(&format!("{name}EffMult"), d.eff_mult);
    o.set(&format!("{name}DPS"), d.dps);
    o.set(&format!("{name}Damage"), d.damage);
    if d.can_stack {
        o.set(&format!("Total{name}DPS"), d.dps);
    }
    if d.ground_dps > 0.0 {
        let key = if name == "Ignite" {
            "BurningGroundDPS"
        } else {
            "CausticGroundDPS"
        };
        o.set(key, d.ground_dps);
    }
}

/// Computes culling multiplier from player skill and enemy rarity.
pub(super) fn cull_multiplier(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    crit_chance: f64,
    hit_rate: f64,
    constants: Option<&GameConstantsBundle>,
) -> (f64, f64) {
    let rarity = if env.enemy_db.state.conditions.get("Unique") == Some(&true)
        || env.enemy_db.flag(&["Condition:Unique"], cfg)
    {
        "Unique"
    } else if env.enemy_db.state.conditions.get("RareOrUnique") == Some(&true)
        || env.enemy_db.flag(&["Condition:RareOrUnique"], cfg)
    {
        "Rare"
    } else {
        "Normal"
    };
    let key = format!("CullingStrike{rarity}Threshold");
    let thresh = constants
        .and_then(|c| c.game_constants.get(&key).copied())
        .unwrap_or(match rarity {
            "Unique" => 5.0,
            "Rare" => 10.0,
            _ => 35.0,
        });
    let raw_crit_cull = match db.override_val(&["CriticalCullPercent"], cfg) {
        Some(ModValue::Number(n)) => n,
        _ if db.flag(&["CritCanCull"], cfg) => thresh,
        _ => 0.0,
    };
    let crit_cull = if raw_crit_cull > 0.0 {
        let scaled =
            raw_crit_cull * (1.0 - (1.0 - crit_chance / 100.0).clamp(0.0, 1.0).powf(hit_rate));
        raw_crit_cull.min(scaled)
    } else {
        0.0
    };
    let reg_cull = match db.override_val(&["CullPercent"], cfg) {
        Some(ModValue::Number(n)) => n,
        _ if db.flag(&["CanCull"], cfg) => thresh,
        _ => 0.0,
    };
    let inc = 1.0 + db.sum(ModType::Inc, &["CullPercent"], cfg) / 100.0;
    let pct = crit_cull.max(reg_cull) * inc;
    if pct >= 100.0 || pct <= 0.0 {
        (pct.max(0.0), 1.0)
    } else {
        (pct, 100.0 / (100.0 - pct))
    }
}

#[derive(Default)]
struct CollectedAilments {
    best_bleed: Option<DamagingAilmentOut>,
    best_poison: Option<DamagingAilmentOut>,
    best_ignite: Option<DamagingAilmentOut>,
    sum_bleed_dps: f64,
    sum_poison_dps: f64,
    sum_ignite_dps: f64,
}

fn keep_stronger(slot: &mut Option<DamagingAilmentOut>, candidate: DamagingAilmentOut) {
    if slot.as_ref().is_none_or(|b| candidate.dps > b.dps) {
        *slot = Some(candidate);
    }
}

fn record_ailment_result(
    acc: &mut CollectedAilments,
    name: &str,
    res: DamagingAilmentOut,
    pass_div: f64,
) {
    let add_dps = if res.can_stack {
        res.dps / pass_div
    } else {
        0.0
    };
    let (sum_slot, best_slot) = match name {
        "Bleed" => (&mut acc.sum_bleed_dps, &mut acc.best_bleed),
        "Poison" => (&mut acc.sum_poison_dps, &mut acc.best_poison),
        _ => (&mut acc.sum_ignite_dps, &mut acc.best_ignite),
    };
    *sum_slot += add_dps;
    keep_stronger(best_slot, res);
}

fn collect_pass_ailments(
    ctx: &AilmentEnv<'_>,
    pass: &HandResult,
    pass_count: usize,
    combines_hits: bool,
    acc: &mut CollectedAilments,
) {
    let pcfg = &pass.cfg;
    let (b_hit, b_crit) = flat_ailment_chances(ctx.env, ctx.db, pcfg, "Bleed", ctx.is_hit);
    let (p_hit, p_crit) = flat_ailment_chances(ctx.env, ctx.db, pcfg, "Poison", ctx.is_hit);
    let ignite_mult = ctx.env.game_const("IgniteChanceMultiplier", 20.0);
    let (ignite_hit, ignite_crit) = threshold_ailment_chances(
        ctx,
        pcfg,
        &pass.hits,
        "Ignite",
        IGNITE_SPEC.scales_from,
        ignite_mult,
    );
    let pass_div = if combines_hits || pass_count <= 1 {
        1.0
    } else {
        f64::from(u8::try_from(pass_count).unwrap_or(2))
    };
    for (spec, oh, oc) in [
        (&BLEED_SPEC, b_hit, b_crit),
        (&POISON_SPEC, p_hit, p_crit),
        (&IGNITE_SPEC, ignite_hit, ignite_crit),
    ] {
        let Some(dmg_idx) = resolve_dmg_type(ctx.db, pcfg, pass.hits.can_deal, spec) else {
            continue;
        };
        if let Some(res) = calc_damaging_ailment(ctx, pass, spec, dmg_idx, oh, oc) {
            record_ailment_result(acc, spec.name, res, pass_div);
        }
    }
}

/// Values of the combined DPS outputs.
struct CombinedStats {
    base_dps: f64,
    total_dot_dps: f64,
    combined_avg: f64,
    combined_dps: f64,
    /// `CombinedDPS` before the culling and reservation multipliers.
    plain_dps: f64,
    cull_percent: f64,
    cull_mult: f64,
    reservation_mult: f64,
    show_average: bool,
}

/// `With<Ailment>DPS`: the base DPS and the DPS of the ailment, when the skill applies it.
fn emit_with_ailment(
    o: &mut CalcOutput,
    name: &str,
    res: Option<&DamagingAilmentOut>,
    stacked: f64,
    stats: &CombinedStats,
) {
    let base = stats.base_dps;
    let value = match res {
        None => base,
        Some(d) if d.can_stack && !stats.show_average => base + stacked,
        Some(d) if stats.show_average => base + d.damage,
        Some(d) => base + d.dps,
    };
    o.set(&format!("With{name}DPS"), value);
}

fn emit_combined_outputs(
    o: &mut CalcOutput,
    acc: &CollectedAilments,
    stacked_dps: [f64; 3],
    stats: &CombinedStats,
) {
    for ((name, res), stacked) in [
        ("Bleed", acc.best_bleed.as_ref()),
        ("Poison", acc.best_poison.as_ref()),
        ("Ignite", acc.best_ignite.as_ref()),
    ]
    .into_iter()
    .zip(stacked_dps)
    {
        emit_with_ailment(o, name, res, stacked, stats);
        if let Some(d) = res {
            emit_damaging_ailment(o, name, d);
            if stacked > 0.0 && d.can_stack {
                o.set(&format!("Total{name}DPS"), stacked);
                o.set(&format!("{name}DPS"), stacked);
            }
        }
    }
    o.set("TotalDotDPS", stats.total_dot_dps);
    o.set("CombinedAvg", stats.combined_avg);
    o.set("CombinedDPS", stats.combined_dps);
    o.set("CullPercent", stats.cull_percent);
    o.set("CullMultiplier", stats.cull_mult);
    o.set("CullingDPS", stats.plain_dps * (stats.cull_mult - 1.0));
    o.set(
        "ReservationDPS",
        stats.plain_dps * (stats.reservation_mult - 1.0),
    );
    o.set("ReservationDpsMultiplier", stats.reservation_mult);
}

fn resolve_ailment_dps(best: Option<&DamagingAilmentOut>, sum_dps: f64, dot_cap: f64) -> f64 {
    if sum_dps > 0.0 && best.is_some_and(|d| d.can_stack) {
        sum_dps.min(dot_cap)
    } else {
        best.map_or(0.0, |d| d.dps)
    }
}

fn record_combined_outputs(
    inputs: &DotPassInputs<'_>,
    acc: &CollectedAilments,
    total_dot: f64,
    dot_cap: f64,
    out: Option<&mut CalcOutput>,
) -> SkillSummary {
    let bleed_dps = resolve_ailment_dps(acc.best_bleed.as_ref(), acc.sum_bleed_dps, dot_cap);
    let poison_dps = resolve_ailment_dps(acc.best_poison.as_ref(), acc.sum_poison_dps, dot_cap);
    let ignite_dps = resolve_ailment_dps(acc.best_ignite.as_ref(), acc.sum_ignite_dps, dot_cap);
    let burning_ground_dps = acc.best_ignite.as_ref().map_or(0.0, |d| d.ground_dps);
    let caustic_ground_dps = acc.best_poison.as_ref().map_or(0.0, |d| d.ground_dps);
    let total_dot_dps =
        (total_dot + bleed_dps + poison_dps + ignite_dps + burning_ground_dps + caustic_ground_dps)
            .min(dot_cap);
    let base_dps = if inputs.show_average {
        inputs.average_damage
    } else {
        inputs.total_dps
    };
    let mut combined_avg = base_dps;
    if inputs.show_average {
        for res in [&acc.best_bleed, &acc.best_poison, &acc.best_ignite]
            .into_iter()
            .flatten()
        {
            combined_avg += res.damage;
        }
    }
    let dot_portion = if inputs.show_average {
        0.0
    } else {
        total_dot_dps
    };
    let res_pct = inputs.env.enemy_db.sum(
        ModType::Base,
        &["LifeReservationPercent"],
        &EvalConfig::default(),
    );
    let reservation_mult = if res_pct >= 100.0 {
        1.0
    } else {
        100.0 / (100.0 - res_pct)
    };
    let plain_dps = base_dps + dot_portion;
    let combined_dps = plain_dps * inputs.cull_mult * reservation_mult;

    if let Some(o) = out {
        let stats = CombinedStats {
            base_dps,
            total_dot_dps,
            combined_avg,
            combined_dps,
            plain_dps,
            cull_percent: inputs.cull_percent,
            cull_mult: inputs.cull_mult,
            reservation_mult,
            show_average: inputs.show_average,
        };
        emit_combined_outputs(o, acc, [bleed_dps, poison_dps, ignite_dps], &stats);
    }

    SkillSummary {
        total_dps: inputs.total_dps,
        bleed_dps,
        ignite_dps,
        burning_ground_dps,
        poison_dps,
        caustic_ground_dps,
        total_dot,
        dot_can_stack: inputs.db.flag(&["DotCanStack"], inputs.cfg),
        cull_multiplier: inputs.cull_mult,
    }
}

/// Evaluates ailments, generic skill `DoTs`, `TotalDotDPS`, `CombinedAvg`, and `CombinedDPS`.
pub(super) fn calculate_ailments_and_dots(
    inputs: &DotPassInputs<'_>,
    mut out: Option<&mut CalcOutput>,
) -> SkillSummary {
    let dot_cap = inputs.env.misc("DotDpsCap", DOT_DPS_CAP);
    let debuff_dur_mult = 1.0
        / mod_mult(&inputs.env.enemy_db, inputs.cfg, &["BuffExpireFaster"])
            .max(inputs.env.misc("BuffExpirationSlowCap", 0.25));
    let total_dot = generic_skill_dot(inputs, debuff_dur_mult, &mut out);

    let threshold_base = inputs
        .constants
        .and_then(|c| {
            c.monster_stat_at_level("monsterAilmentThresholdTable", inputs.env.enemy_level)
        })
        .unwrap_or(0.0);
    let enemy_threshold =
        threshold_base * mod_mult(&inputs.env.enemy_db, inputs.cfg, &["EnemyAilmentThreshold"]);
    if let Some(o) = out.as_deref_mut()
        && enemy_threshold > 0.0
    {
        o.set("EnemyAilmentThreshold", enemy_threshold);
    }

    let ailment_env = AilmentEnv {
        env: inputs.env,
        db: inputs.db,
        enemy: inputs.enemy,
        enemy_threshold,
        debuff_dur_mult,
        is_hit: inputs.cfg.flags.contains(ModFlags::HIT),
        ailment_mode_crit: inputs.env.config.text("ailmentMode") == Some("CRIT"),
        summoned_totems: totems::active_count(inputs.env, inputs.setup, inputs.db, inputs.cfg),
    };
    let mut acc = CollectedAilments::default();
    let mut non_dmg = NonDamagingAilments::default();
    for pass in inputs.passes {
        let pass_and = eval_shock_and_chill(&ailment_env, inputs.setup, pass);
        non_dmg.add(&pass_and);
        collect_pass_ailments(
            &ailment_env,
            pass,
            inputs.passes.len(),
            inputs.combines_hits,
            &mut acc,
        );
    }
    if let Some(o) = out.as_deref_mut() {
        non_dmg.emit(o, inputs.passes.len());
    }
    record_combined_outputs(inputs, &acc, total_dot, dot_cap, out)
}
